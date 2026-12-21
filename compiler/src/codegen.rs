//! The component's TSX: the script's code around the template written as
//! NSH JSX, and its source map.

use std::collections::{BTreeSet, HashMap};

use crate::{
    Compiled, Components, Diagnostic,
    expr::{self, Local, Mode, Scope},
    script::{self, Kind, Script},
    sfc::Sfc,
    template::{self, Element, Node},
};

/// Generated code with marks of where its pieces come from.
#[derive(Debug, Default)]
struct Out {
    code: String,
    marks: Vec<Mark>,
    /// (offset in `code` where a rewrite in an expression ends, how many
    /// bytes longer it made the code than the source).
    shifts: Vec<(usize, isize)>,
}

impl Out {
    fn push(&mut self, text: &str) {
        self.code.push_str(text);
    }

    /// What is written next starts at `source`, on its line.
    fn mark(&mut self, source: usize) {
        self.marks.push(Mark {
            generated: self.code.len(),
            source: Some(source),
            lines: false,
        });
    }

    /// What is written next is the source text at `source` (an expression,
    /// rewritten in place), its line breaks where the source has them.
    fn mark_copy(&mut self, source: usize) {
        self.marks.push(Mark {
            generated: self.code.len(),
            source: Some(source),
            lines: true,
        });
    }

    /// What is written next is the compiler's own, from nowhere in the
    /// source.
    fn end(&mut self) {
        self.marks.push(Mark {
            generated: self.code.len(),
            source: None,
            lines: false,
        });
    }

    /// `text`, copied from `source` (its offset) or made by the compiler
    /// (`None`): each of its lines is marked as the line it comes from.
    fn piece(&mut self, source: Option<usize>, text: &str) {
        let Some(source) = source else {
            self.end();
            self.push(text);
            return;
        };
        self.mark_copy(source);
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            self.push(line);
            at += line.len();
            if at < text.len() {
                self.mark_copy(source + at);
            }
        }
        self.end();
    }

    /// A rewritten expression, marked where its own text starts, followed
    /// by the compiler's own text.
    fn expression(&mut self, e: &Expr) {
        let start = self.code.len();
        self.push(&e.code[..e.code_start]);
        self.mark_copy(e.source);
        self.push(&e.code[e.code_start..]);
        self.end();
        self.shifts
            .extend(e.shifts.iter().map(|(at, delta)| (start + at, *delta)));
    }

    fn append(&mut self, other: Out) {
        let shift = self.code.len();
        self.marks.extend(other.marks.into_iter().map(|m| Mark {
            generated: m.generated + shift,
            ..m
        }));
        self.shifts
            .extend(other.shifts.into_iter().map(|(at, d)| (at + shift, d)));
        self.code.push_str(&other.code);
    }
}

/// The error of a `ref` on a component of a `.vue` file.
const REF_ON_COMPONENT: &str = "`ref` on a .vue component is not supported: nsh-vue gives a parent no handle on a child component; pass props down and emit events up";

/// A template expression, rewritten.
struct Expr {
    code: String,
    /// The offset in the `.vue` file of its first character of its own.
    source: usize,
    /// The byte of `code` that is that character (after a handler's
    /// `() => { `).
    code_start: usize,
    /// Its rewrites, as [`Out::shifts`] counts them in `code`.
    shifts: Vec<(usize, isize)>,
}

/// Where generated code from an offset on comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mark {
    /// The offset in the generated code.
    pub(crate) generated: usize,
    /// The offset in the `.vue` file; `None` for the compiler's own code.
    pub(crate) source: Option<usize>,
    /// Whether the code is copied with its line breaks, so that a line
    /// further on is as many lines further on in the source.
    pub(crate) lines: bool,
}

/// One thing a list of children shows: a node, or a `v-if` chain.
enum Unit<'a> {
    Node(&'a Node),
    Chain(Vec<&'a Element>),
}

struct Gen {
    bindings: HashMap<String, Kind>,
    imports: HashMap<String, String>,
    locals: Vec<(String, Local)>,
    helpers: BTreeSet<&'static str>,
    emits: bool,
    /// The props its `<slot>` outlets render (`children`, `header`).
    slots: BTreeSet<String>,
    out: Out,
    errors: Vec<Diagnostic>,
    /// The components the app can import, when NSH has declared them.
    components: Option<Components>,
    /// The `v-for` rows with a pattern so far, which name their items `__item1`, ….
    rows: usize,
    /// The `v-once` (`None`) and `v-memo` (its memo's accessor, `__m1`) elements the
    /// template is in, innermost last.
    frozen: Vec<Option<String>>,
    /// Where the elements the parent's attributes fall through to start.
    root: Vec<usize>,
    /// The template reads `$attrs`.
    reads_attrs: bool,
    /// A root element takes the attributes.
    spreads_attrs: bool,
    /// The children of `<Transition>`s: where each starts, the row it moves
    /// with (`__t1`), and whether its `v-show` is the transition's.
    moving: Vec<(usize, String, bool)>,
    /// The script imports `onUpdated`: each template value tells `__u` it was read again.
    updated: bool,
    /// The value being written is a prop of a .vue component, the child's to
    /// show: no update of this component's (`onUpdated`).
    component_prop: bool,
    /// The refs `useTemplateRef("key")` makes, by key.
    template_refs: HashMap<String, String>,
    /// The props the script takes apart under another name, by name.
    prop_aliases: HashMap<String, String>,
    /// How many `v-for` rows the element being written is in: a `ref` there
    /// collects the rows' elements in an array, as in Vue.
    in_rows: usize,
}

/// The type of the component's props, as the parent's TSX checks them:
/// `defineProps<T>()`'s `T`, with what Vue gives a component beside it, its
/// slots (`children`, named slots), its models (`open` of
/// `defineModel("open")`) and the listeners of its events (`onClose` of
/// `defineEmits<{ close: [] }>()`). Without a `T`, any props, and none needed.
fn props_signature(
    props_type: Option<&str>,
    models: &[(String, Option<String>)],
    slots: &BTreeSet<String>,
    emits: &script::Emits,
    root: Option<&str>,
) -> String {
    let Some(props_type) = props_type else {
        return "any = {}".to_owned();
    };
    // The attributes every component takes, which fall through to its root.
    let mut extra = String::from("{ class?: string; style?: unknown; ");
    for slot in slots {
        extra.push_str(&format!("{slot}?: any; "));
    }
    for (prop, model_type) in models {
        extra.push_str(&format!(
            "{prop}?: {}; ",
            model_type.as_deref().unwrap_or("any")
        ));
    }
    match emits {
        script::Emits::None => {}
        script::Emits::Known(events) => {
            for (event, args) in events {
                extra.push_str(&format!(
                    "{}?: (...args: {}) => void; ",
                    handler_name(event),
                    args.as_deref().unwrap_or("any[]")
                ));
            }
        }
        // Events nsh-vue can't name: any `on…` prop. An interface
        // (`RichNodeViewProps`) has no index signature, so such a component
        // doesn't fit `(props: P) => JSX.Element`.
        script::Emits::Unknown => {
            extra.push_str("[listener: `on${string}`]: ((...args: any[]) => void) | undefined; ")
        }
    }
    extra.push('}');
    match root {
        // The other attributes, typed as the root element's props: they fall
        // through to it.
        Some(root) => format!(
            "({props_type}) & {extra} & Partial<Omit<Parameters<typeof {root}>[0], keyof ({props_type}) | keyof {extra}>>"
        ),
        None => format!("({props_type}) & {extra}"),
    }
}

pub(crate) fn generate(
    source: &str,
    filename: &str,
    name: &str,
    sfc: &Sfc,
    components: Option<&Components>,
    back: Option<&str>,
    entry: Option<&str>,
) -> Result<Compiled, Vec<Diagnostic>> {
    let vue_dir = entry.filter(|dir| !dir.is_empty());
    let module = match &sfc.script {
        Some(block) => Some(script::read(source, block, false, back, vue_dir)?),
        None => None,
    };
    let setup = match &sfc.script_setup {
        Some(block) => script::read(source, block, true, back, vue_dir)?,
        None => Script::default(),
    };
    let mut bindings = HashMap::new();
    let mut imports = HashMap::new();
    let mut helpers = BTreeSet::new();
    for s in module.iter().chain([&setup]) {
        bindings.extend(s.bindings.iter().map(|(k, v)| (k.clone(), *v)));
        imports.extend(s.imports.iter().map(|(k, v)| (k.clone(), v.clone())));
        helpers.extend(s.helpers.iter().copied());
    }
    for reserved in ["__props", "__emit", "__attrs", "__u"] {
        if bindings.contains_key(reserved) {
            let block = sfc.script_setup.as_ref().or(sfc.script.as_ref());
            return Err(vec![Diagnostic::new(
                block.map_or(0, |b| b.start),
                format!("`{reserved}` is the compiler's name: name yours otherwise"),
            )]);
        }
    }
    // A component renders itself by its file's name, as in Vue (a tree's
    // item): the tag names the function this module declares.
    bindings.entry(name.to_owned()).or_insert(Kind::Plain);
    let nodes = match &sfc.template {
        Some(t) => template::parse(source, t.start, t.end)?,
        None => Vec::new(),
    };
    let mut g = Gen {
        bindings,
        imports,
        locals: Vec::new(),
        helpers,
        emits: false,
        slots: BTreeSet::new(),
        out: Out::default(),
        errors: Vec::new(),
        components: components.cloned(),
        rows: 0,
        frozen: Vec::new(),
        moving: Vec::new(),
        root: Vec::new(),
        reads_attrs: false,
        spreads_attrs: false,
        updated: setup.uses_updated,
        component_prop: false,
        template_refs: setup.template_refs.clone(),
        prop_aliases: setup.prop_aliases.clone(),
        in_rows: 0,
    };
    let units = g.units(&nodes);
    // The element the parent's attributes fall through to, as in Vue: the
    // template's one root element (each of a `v-if` chain's), unless
    // `defineOptions({ inheritAttrs: false })`, or the app itself, which nothing passes any.
    let roots = if setup.inherit_attrs != Some(false) && entry.is_none() {
        root_elements(&units)
    } else {
        Vec::new()
    };
    g.root = roots.iter().map(|e| e.offset).collect();
    // The tag of the root element, the same in each branch, whose props type
    // the attributes in the parent's TSX.
    let root_tag = roots
        .first()
        .map(|e| pascal(&e.tag))
        .filter(|tag| roots.iter().all(|e| pascal(&e.tag) == *tag))
        .filter(|tag| tag != name && !tag.contains('.') && g.bindings.contains_key(tag));
    g.expression(&units, "    ");
    if !g.errors.is_empty() {
        return Err(g.errors);
    }
    let template = std::mem::take(&mut g.out);

    let mut out = Out::default();
    out.push(crate::HEADER);
    out.push("\n");
    // A JavaScript component (no `lang="ts"`) is not type-checked, as in
    // Vue: its compiled TSX would fail strict checks it was never written for.
    let typescript = [&sfc.script_setup, &sfc.script]
        .into_iter()
        .flatten()
        .any(|b| {
            b.attrs
                .iter()
                .any(|a| a.name == "lang" && matches!(a.value.as_deref(), Some("ts" | "tsx")))
        });
    if !typescript {
        out.push("// @ts-nocheck: a JavaScript component\n");
    }
    for (at, text) in &setup.hoisted {
        out.piece(*at, text);
        out.push("\n");
    }
    if let Some(module) = &module {
        for (at, text) in module.hoisted.iter().chain(&module.body) {
            out.piece(*at, text);
            out.push("\n");
        }
    }
    // `$emit` in the template without a `defineEmits`: events it can't name.
    let emits = match (&setup.emits, g.emits) {
        (script::Emits::None, true) => script::Emits::Unknown,
        (emits, _) => emits.clone(),
    };
    if g.emits {
        g.helpers.insert("__emits");
    }
    // Setup runs untracked, as Vue's does: what it reads is read once, so a
    // parent that calls the component inside a binding (`{Counter}`) does not
    // make it again when that changes.
    g.helpers.insert(if setup.is_async {
        "__asyncComponent"
    } else {
        "__component"
    });
    if g.updated {
        g.helpers.insert("__updates");
    }
    if g.spreads_attrs || g.reads_attrs || setup.uses_attrs {
        g.helpers.insert("__attrsOf");
    }
    // `<RouterView>` and `<RouterLink>` come from the router's module, so a
    // component without them does not import it.
    let (router, core): (Vec<&str>, Vec<&str>) = g
        .helpers
        .iter()
        .copied()
        .partition(|h| h.starts_with("__Router"));
    for (list, module) in [(core, script::RUNTIME), (router, script::RUNTIME_ROUTER)] {
        if !list.is_empty() {
            out.push(&format!(
                "import {{ {} }} from {module:?};\n",
                list.join(", ")
            ));
        }
    }
    // Its name, which `<KeepAlive include>` reads, kept from a minifier.
    out.push(&format!("\n{name}.__name = {name:?};"));
    out.push(&format!(
        "\nexport default function {name}(__props: {}) {{\n",
        props_signature(
            setup.props_type.as_deref(),
            &setup.models,
            &g.slots,
            &emits,
            root_tag.as_deref()
        )
    ));
    // The setup returns its template as a function, which `__component`
    // calls under what the setup provided (`provide`). (`__setup`, the
    // runtime's older helper, stays for files compiled before.)
    // An async setup (it awaits at its top) resolves to its template, and
    // gets its frame back after each `await` from `__f`.
    out.push(if setup.is_async {
        "return __asyncComponent(__props, async (__f) => {\n"
    } else {
        "return __component(__props, () => {\n"
    });
    if g.updated {
        // Before the setup's code, whose `onUpdated` hooks go here.
        out.push("const __u = __updates();\n");
    }
    if let Some(defaults) = &setup.defaults {
        out.push(&format!("__props = __defaults(__props, {defaults});\n"));
    }
    if g.emits {
        out.push("const __emit = __emits(__props);\n");
    }
    if g.spreads_attrs || g.reads_attrs || setup.uses_attrs {
        // What the component declares, which are not attributes: its props,
        // slots, models and the listeners of its events.
        let types: HashMap<String, script::Shape> = module
            .iter()
            .chain([&setup])
            .flat_map(|s| s.types.clone())
            .collect();
        let props = match &setup.props_shape {
            None => Some(Vec::new()),
            Some(shape) => shape.resolve(&types),
        };
        let declared = match (props, &emits) {
            (Some(mut names), script::Emits::None | script::Emits::Known(_)) => {
                names.extend(g.slots.iter().cloned());
                names.push("children".to_owned());
                for (prop, _) in &setup.models {
                    names.push(prop.clone());
                    names.push(handler_name(&format!("update:{prop}")));
                }
                if let script::Emits::Known(events) = &emits {
                    names.extend(events.iter().map(|(e, _)| handler_name(e)));
                }
                names.sort();
                names.dedup();
                let names: Vec<String> = names.iter().map(|n| json(n)).collect();
                format!("[{}]", names.join(", "))
            }
            _ if g.reads_attrs || setup.uses_attrs => {
                let what = setup
                    .props_type
                    .as_deref()
                    .unwrap_or("defineProps()'s argument");
                let block = sfc.script_setup.as_ref().map_or(0, |b| b.start);
                return Err(vec![Diagnostic::new(
                    block,
                    format!(
                        "$attrs needs the props this component declares, and nsh-vue cannot name the keys of `{what}`: declare its type in this file (an interface or an object type), or list the props"
                    ),
                )]);
            }
            // Keys it cannot name: only `class` and `style` fall through.
            _ => "null".to_owned(),
        };
        out.push(&format!(
            "const __attrs = __attrsOf(__props, {declared});\n"
        ));
    }
    for (at, text) in &setup.body {
        out.piece(*at, text);
    }
    out.push("\n  return () => (\n");
    out.append(template);
    out.end();
    out.push("\n  );\n});\n}\n");

    let map = source_map(source, filename, &out);
    Ok(Compiled {
        code: out.code,
        map,
        marks: out.marks,
        shifts: out.shifts,
    })
}

impl Gen {
    /// What to say of the tag `tag` (`root`, PascalCase), which names
    /// nothing in scope: the import that brings it, or what it is a typo of.
    fn unknown_tag(&self, tag: &str, root: &str) -> String {
        let Some(components) = &self.components else {
            return format!(
                "<{tag}> is not imported: import {root} in <script setup> (View and Text come from \"nsh\", controls from \"nsh/base\", components from their .vue files)"
            );
        };
        if let Some(import) = components.import_line(root) {
            return format!("<{tag}> is not imported: add {import} to <script setup>");
        }
        // A typo of something in scope, or of a component to import.
        let in_scope = self
            .bindings
            .keys()
            .map(String::as_str)
            .filter(|n| n.starts_with(|c: char| c.is_ascii_uppercase()));
        if let Some(near) = crate::components::nearest(root, in_scope) {
            return format!("<{tag}> names nothing: did you mean <{near}>?");
        }
        if let Some(near) = components.nearest(root) {
            let import = components.import_line(near).unwrap_or_default();
            return format!("<{tag}> names nothing: did you mean <{near}>? ({import})");
        }
        format!(
            "<{tag}> names nothing: no NSH component has that name; import a component of your own from its .vue file"
        )
    }

    fn error(&mut self, offset: usize, message: impl Into<String>) {
        self.errors.push(Diagnostic::new(offset, message));
    }

    fn scope_rewrite(&mut self, expr: &str, offset: usize, mode: Mode) -> Option<String> {
        self.rewrite_at(expr, offset, mode).map(|e| e.code)
    }

    /// `expr` (at `offset` of the `.vue` file) rewritten, with where its
    /// own text starts, to write it with [`Out::expression`].
    fn rewrite_at(&mut self, expr: &str, offset: usize, mode: Mode) -> Option<Expr> {
        let scope = Scope {
            bindings: &self.bindings,
            locals: &self.locals,
            props: &self.prop_aliases,
        };
        match expr::rewrite(expr, offset, &scope, mode) {
            Ok(r) => {
                self.helpers.extend(r.helpers);
                self.emits |= r.emits;
                self.slots.extend(r.slots);
                self.reads_attrs |= r.attrs;
                let mut e = Expr {
                    source: offset + r.expr_start,
                    code_start: r.code_start,
                    code: r.code,
                    shifts: r.shifts,
                };
                // Under `v-once` or `v-memo`, a value is read untracked: once,
                // or again only when the memo's dependencies change.
                if mode == Mode::Value
                    && let Some(frozen) = self.frozen.last()
                {
                    let prefix = match frozen {
                        None => {
                            self.helpers.insert("__once");
                            "__once(() => (".to_owned()
                        }
                        Some(memo) => {
                            self.helpers.insert("__memo");
                            format!("__memo({memo}, () => (")
                        }
                    };
                    e.code = format!("{prefix}{}))", e.code);
                    e.code_start += prefix.len();
                    for (at, _) in &mut e.shifts {
                        *at += prefix.len();
                    }
                }
                // A component that imports `onUpdated`: reading the value again
                // is a change its template shows.
                // A prop of a .vue component is the child's to show (and its own
                // `onUpdated`'s); the child also reads it untracked, in handlers.
                if mode == Mode::Value && self.updated && !self.component_prop {
                    self.helpers.insert("__updated");
                    let prefix = "__updated(__u, (";
                    e.code = format!("{prefix}{}))", e.code);
                    e.code_start += prefix.len();
                    for (at, _) in &mut e.shifts {
                        *at += prefix.len();
                    }
                }
                Some(e)
            }
            Err(e) => {
                self.errors.push(e);
                None
            }
        }
    }

    /// `expr` of the attribute `attr`, rewritten.
    fn attr_expr(&mut self, attr: &template::Attr, mode: Mode) -> Option<String> {
        self.attr_expr_at(attr, mode).map(|e| e.code)
    }

    /// `expr` of the attribute `attr`, rewritten, with where it comes from.
    fn attr_expr_at(&mut self, attr: &template::Attr, mode: Mode) -> Option<Expr> {
        let Some(value) = &attr.value else {
            self.error(attr.name_offset, format!("`{}` needs a value", attr.name));
            return None;
        };
        self.rewrite_at(value, attr.value_offset, mode)
    }

    /// The children of a list, `v-if` chains gathered.
    fn units<'n>(&mut self, nodes: &'n [Node]) -> Vec<Unit<'n>> {
        let mut units = Vec::new();
        let mut i = 0;
        while i < nodes.len() {
            let node = &nodes[i];
            i += 1;
            let Node::Element(e) = node else {
                units.push(Unit::Node(node));
                continue;
            };
            if let Some(attr) = e.directive("else-if").or_else(|| e.directive("else")) {
                self.error(
                    attr.name_offset,
                    format!("`{}` follows no v-if or v-else-if", attr.name),
                );
                continue;
            }
            if e.directive("if").is_none() {
                units.push(Unit::Node(node));
                continue;
            }
            let mut chain = vec![e];
            while i < nodes.len() {
                match &nodes[i] {
                    Node::Text { text, .. } if text.trim().is_empty() => {
                        i += 1;
                    }
                    Node::Element(next)
                        if next.directive("else-if").is_some()
                            || next.directive("else").is_some() =>
                    {
                        chain.push(next);
                        i += 1;
                        if next.directive("else").is_some() {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            units.push(Unit::Chain(chain));
        }
        units
    }

    /// Writes `units` as one JSX expression: the element when there is one,
    /// else a fragment (`null` when there is nothing).
    fn expression(&mut self, units: &[Unit], indent: &str) {
        match units {
            [] => self.out.push("null"),
            [Unit::Chain(chain)] => self.chain(chain, indent),
            [Unit::Node(Node::Element(e))] if !is_outlet(e) => self.element(e, indent),
            _ => {
                self.out.push("<>");
                self.children(units, indent);
                self.out.push("</>");
            }
        }
    }

    /// Writes `units` as an element's children: one per line when they are
    /// all elements, else on one line, since JSX drops the whitespace of a
    /// line break next to text (`{{ n }} left` would read "3left").
    fn children(&mut self, units: &[Unit], indent: &str) {
        let inline = units.iter().any(|u| match u {
            Unit::Node(Node::Text { .. } | Node::Interpolation { .. }) => true,
            Unit::Node(Node::Element(_)) => false,
            Unit::Chain(_) => false,
        });
        let inner = format!("{indent}  ");
        for unit in units {
            if !inline {
                self.out.push("\n");
                self.out.push(&inner);
            }
            self.child(unit, &inner);
        }
        if !inline {
            self.out.push("\n");
            self.out.push(indent);
        }
    }

    /// Writes `unit` as a JSX child.
    fn child(&mut self, unit: &Unit, indent: &str) {
        match unit {
            Unit::Chain(chain) => self.chain(chain, indent),
            Unit::Node(Node::Element(e)) => self.element(e, indent),
            Unit::Node(Node::Text { text, offset }) => {
                self.out.mark(*offset);
                if text.contains(['{', '}', '<', '>', '&']) {
                    self.out.push(&format!("{{{}}}", json(text)));
                } else {
                    self.out.push(text);
                }
            }
            Unit::Node(Node::Interpolation { expr, offset }) => {
                if let Some(e) = self.rewrite_at(expr, *offset, Mode::Value) {
                    // Shown as Vue shows it: `true`, a list or an object as JSON,
                    // nothing for null.
                    self.helpers.insert("__str");
                    self.out.mark(*offset);
                    self.out.push("{__str(");
                    self.out.expression(&e);
                    self.out.push(")}");
                }
            }
        }
    }

    /// `v-if` / `v-else-if` / `v-else`: NSH's `<If when else>`.
    fn chain(&mut self, chain: &[&Element], indent: &str) {
        let (first, rest) = chain.split_first().expect("a chain has its v-if");
        let condition = first
            .directive("if")
            .or_else(|| first.directive("else-if"))
            .expect("a chain starts with a condition");
        let Some(when) = self.attr_expr_at(condition, Mode::Value) else {
            return;
        };
        self.out.mark(first.offset);
        self.out.push("<If when={");
        self.out.expression(&when);
        self.out.push("}");
        if let Some(next) = rest.first() {
            self.out.push(" else={");
            if next.directive("else").is_some() {
                self.branch(next, indent);
            } else {
                self.chain(rest, indent);
            }
            self.out.push("}");
        }
        // `v-if="user"`: the branch reads `user` through `<If>`'s accessor of
        // its value, typed without null, so `user.name` checks as in Vue.
        let tested = condition
            .value
            .as_deref()
            .map(str::trim)
            .filter(|name| is_identifier(name) && !name.starts_with('$'));
        if let Some(name) = tested {
            self.rows += 1;
            let value = format!("__v{}", self.rows);
            self.out.push(&format!(">{{({value}) => ("));
            self.locals
                .push((name.to_owned(), Local::Narrowed(format!("{value}()"))));
            self.branch(first, indent);
            self.locals.pop();
            self.out.push(")}</If>");
        } else {
            self.out.push(">");
            self.branch(first, indent);
            self.out.push("</If>");
        }
    }

    /// The element of a branch, as a JSX expression (a `<template>`'s
    /// children as a fragment).
    fn branch(&mut self, e: &Element, indent: &str) {
        if e.tag == "template" && e.directive("for").is_none() {
            self.no_show(e);
            let units = self.units(&e.children);
            self.expression(&units, indent);
        } else {
            self.element(e, indent);
        }
    }

    /// `v-show` on a `<template>`, which makes no element to hide.
    fn no_show(&mut self, e: &Element) {
        if let Some(attr) = e.directive("show") {
            self.error(
                attr.name_offset,
                "v-show on a <template> is not supported: it makes no element to hide; use v-if, or put v-show on a <View>",
            );
        }
    }

    fn element(&mut self, e: &Element, indent: &str) {
        if let Some(attr) = e.directive("for") {
            return self.each(e, attr, None, indent);
        }
        if let Some(key) = e
            .attrs
            .iter()
            .find(|a| a.name == ":key" || a.name == "v-bind:key")
        {
            return self.keyed(e, key, indent);
        }
        self.element_inner(e, false, indent);
    }

    /// `:key` outside a `v-for`: the element is made again when the key
    /// changes, as Vue replaces it. It is the one row of an `<Each>` over
    /// `[key]`, so a new key is a new row.
    fn keyed(&mut self, e: &Element, key: &template::Attr, indent: &str) {
        let Some(value) = self.attr_expr(key, Mode::Value) else {
            return;
        };
        self.rows += 1;
        let k = format!("__k{}", self.rows);
        self.out.mark(e.offset);
        self.out.push(&format!(
            "<Each of={{[{value}]}} key={{({k}) => {k}}}>{{() => ("
        ));
        self.element_inner(e, true, &format!("{indent}  "));
        self.out.push(")}</Each>");
    }

    /// `v-for`: NSH's `<Each>`, whose row gets accessors of the item and
    /// its index. Under a `<TransitionGroup>` (`group`, the name of its row's
    /// motion) the caller has opened `<__TransitionGroup` and its props; the
    /// row also gets the motion, whose style the element takes last.
    fn each(&mut self, e: &Element, attr: &template::Attr, group: Option<&str>, indent: &str) {
        let Some(value) = &attr.value else {
            return self.error(attr.name_offset, "v-for needs `item in items`");
        };
        let Some((alias, index, list, list_at)) = split_for(value) else {
            return self.error(
                attr.value_offset,
                "v-for is `item in items` or `(item, index) in items`",
            );
        };
        if let Some(index) = index
            && !is_identifier(index)
        {
            return self.error(
                attr.value_offset,
                format!("`{index}`: a v-for index is a name"),
            );
        }
        // A pattern (`{ id, name }`, `[a, b]`): the row gets the item as
        // `__itemN`, and each name reads its part where it is used.
        let pattern = if is_identifier(alias) {
            None
        } else {
            match pattern_names(alias) {
                Ok(bound) => Some(bound),
                Err(message) => return self.error(attr.value_offset, message),
            }
        };
        let pattern_at = attr.value_offset + (alias.as_ptr() as usize - value.as_ptr() as usize);
        let alias = if pattern.is_some() {
            self.rows += 1;
            format!("__item{}", self.rows)
        } else {
            alias.to_owned()
        };
        let alias = alias.as_str();
        let Some(list) = self.rewrite_at(list, attr.value_offset + list_at, Mode::Value) else {
            return;
        };
        self.helpers.insert("__list");
        if group.is_some() {
            self.out.push(" of={__list(");
        } else {
            self.out.mark(e.offset);
            self.out.push("<Each of={__list(");
        }
        self.out.expression(&list);
        self.out.push(")}");
        if let Some(key) = e
            .attrs
            .iter()
            .find(|a| a.name == ":key" || a.name == "v-bind:key")
        {
            let before = self.locals.len();
            match &pattern {
                Some(bound) => {
                    let Some(locals) = self.pattern_locals(bound, alias, pattern_at) else {
                        return;
                    };
                    self.locals.extend(locals);
                }
                None => self.locals.push((alias.to_owned(), Local::Plain)),
            }
            let key = self.attr_expr(key, Mode::Value);
            self.locals.truncate(before);
            if let Some(key) = key {
                self.out.push(&format!(" key={{({alias}) => {key}}}"));
            }
        }
        let params = match (index, group) {
            (Some(index), Some(row)) => format!("{alias}, {index}, {row}"),
            (None, Some(row)) => {
                // A name of the compiler's, so no binding of the script's is hidden.
                self.rows += 1;
                format!("{alias}, __i{}, {row}", self.rows)
            }
            (Some(index), None) => format!("{alias}, {index}"),
            (None, None) => alias.to_owned(),
        };
        self.out.push(&format!(">{{({params}) => ("));
        let before = self.locals.len();
        match &pattern {
            Some(bound) => {
                let Some(locals) = self.pattern_locals(bound, &format!("{alias}()"), pattern_at)
                else {
                    return;
                };
                self.locals.extend(locals);
            }
            None => self.locals.push((alias.to_owned(), Local::Accessor)),
        }
        if let Some(index) = index {
            self.locals.push((index.to_owned(), Local::Accessor));
        }
        let inner = format!("{indent}  ");
        self.in_rows += 1;
        if e.tag == "template" {
            let units = self.units(&e.children);
            self.expression(&units, &inner);
        } else if let Some(row) = group {
            self.moving.push((e.offset, row.to_owned(), false));
            self.element_inner(e, true, &inner);
            self.moving.pop();
        } else {
            self.element_inner(e, true, &inner);
        }
        self.in_rows -= 1;
        self.locals.truncate(before);
        self.out.push(if group.is_some() {
            ")}</__TransitionGroup>"
        } else {
            ")}</Each>"
        });
    }

    /// The names a `v-for` pattern binds, each read from `item` (`__item1()`,
    /// or `__item1` in the row's key) where it is used. Defaults are the
    /// template's expressions, read in the scope around the `v-for`.
    fn pattern_locals(
        &mut self,
        bound: &[Bound],
        item: &str,
        pattern_at: usize,
    ) -> Option<Vec<(String, Local)>> {
        let mut locals = Vec::new();
        for b in bound {
            let mut value = item.to_owned();
            let mut covered = 0;
            for (prefix, default, at) in &b.defaults {
                let default = self.scope_rewrite(default, pattern_at + at, Mode::Value)?;
                self.helpers.insert("__fallback");
                value = format!(
                    "__fallback({value}{}, () => ({default}))",
                    &prefix[covered..]
                );
                covered = prefix.len();
            }
            value.push_str(&b.path[covered..]);
            let value = match &b.rest {
                None => value,
                Some(Rest::From(n)) => format!("{value}.slice({n})"),
                Some(Rest::Keys(keys)) => {
                    self.helpers.insert("__omit");
                    let keys: Vec<String> = keys.iter().map(|k| json(k)).collect();
                    format!("__omit({value}, [{}])", keys.join(", "))
                }
            };
            locals.push((b.name.clone(), Local::Path(value)));
        }
        Some(locals)
    }

    /// The element itself: its tag, props and children.
    fn element_inner(&mut self, e: &Element, in_for: bool, indent: &str) {
        // `v-once` and `v-memo`: the element and what is in it read their
        // values untracked ([`Gen::rewrite_at`]).
        let frozen = if e.directive("once").is_some() {
            Some(None)
        } else if let Some(attr) = e.directive("memo") {
            // The dependencies, compared by value as Vue does: `__Memo` gives
            // the element an accessor of them that changes only when one does.
            let Some(deps) = self.attr_expr(attr, Mode::Value) else {
                return;
            };
            self.rows += 1;
            let memo = format!("__m{}", self.rows);
            self.helpers.insert("__Memo");
            self.out.mark(e.offset);
            self.out
                .push(&format!("<__Memo deps={{() => {deps}}}>{{({memo}) => ("));
            Some(Some(memo))
        } else {
            None
        };
        let depth = self.frozen.len();
        let memo = matches!(frozen, Some(Some(_)));
        if let Some(frozen) = frozen {
            self.frozen.push(frozen);
        }
        self.element_body(e, in_for, indent);
        self.frozen.truncate(depth);
        if memo {
            self.out.push(")}</__Memo>");
        }
    }

    fn element_body(&mut self, e: &Element, in_for: bool, indent: &str) {
        // `<View id="modals">`: NSH's views have no id, so it names a target
        // for `<Teleport to="#modals">`, whose children show at its end.
        // nsh/base's controls draw nothing without their parts' classes; a
        // browser's range input or progress bar has a look. Each part the
        // element gives no class takes a default, before the element's own
        // props, so a `v-bind` object replaces it too.
        if let Some(parts) = default_parts(&e.tag)
            && self.imports.get(&e.tag).is_some_and(|m| m == "nsh/base")
        {
            let missing: Vec<&(&str, &str)> = parts
                .iter()
                .filter(|(part, _)| !gives_prop(e, part))
                .collect();
            if !missing.is_empty() {
                let mut element = e.clone();
                let defaults = missing.into_iter().map(|(part, class)| template::Attr {
                    name: (*part).to_owned(),
                    name_offset: e.offset,
                    value: Some((*class).to_owned()),
                    value_offset: e.offset,
                });
                element.attrs.splice(0..0, defaults);
                return self.element_body(&element, in_for, indent);
            }
        }
        let nsh_view = matches!(e.tag.as_str(), "View" | "ScrollView")
            && self.imports.get(&e.tag).is_some_and(|m| m == "nsh");
        if nsh_view
            && let Some(bound) = e
                .attrs
                .iter()
                .find(|a| matches!(a.split(), Some(("bind", Some("id"), _))))
        {
            return self.error(
                bound.name_offset,
                format!("<{}> has no id: `id=\"notes\"`, written as it is, names a target for `<Teleport to=\"#notes\">`", e.tag),
            );
        }
        if nsh_view && let Some(id) = e.attr("id").filter(|a| a.value.is_some()) {
            let mut element = e.clone();
            element.attrs.retain(|a| a.name != "id");
            element.children.push(Node::Element(Element {
                tag: "__TeleportTarget".to_owned(),
                offset: id.name_offset,
                attrs: vec![id.clone()],
                children: Vec::new(),
            }));
            self.helpers.insert("__TeleportTarget");
            return self.element_body(&element, in_for, indent);
        }
        let moving = self.moving.iter().find(|m| m.0 == e.offset).cloned();
        let lower = e.tag.to_ascii_lowercase();
        match lower.as_str() {
            "template" => {
                self.no_show(e);
                let units = self.units(&e.children);
                return self.expression(&units, indent);
            }
            "slot" => {
                self.out.push("<>");
                self.outlet(e, indent);
                self.out.push("</>");
                return;
            }
            "component" if !self.bindings.contains_key(&pascal(&e.tag)) => {
                return self.dynamic(e, in_for, indent);
            }
            "teleport" if !self.bindings.contains_key("Teleport") => {
                return self.teleport(e, in_for, indent);
            }
            "transition" if !self.bindings.contains_key("Transition") => {
                return self.transition(e, indent);
            }
            "transition-group" | "transitiongroup"
                if !self.bindings.contains_key("TransitionGroup") =>
            {
                return self.transition_group(e, indent);
            }
            "router-view" | "routerview" if !self.bindings.contains_key("RouterView") => {
                return self.router_tag(e, "__RouterView", in_for, indent);
            }
            "router-link" | "routerlink" if !self.bindings.contains_key("RouterLink") => {
                return self.router_tag(e, "__RouterLink", in_for, indent);
            }
            "keep-alive" | "keepalive" if !self.bindings.contains_key("KeepAlive") => {
                return self.keep_alive(e, in_for, indent);
            }
            "suspense" if !self.bindings.contains_key("Suspense") => {
                // The runtime's `__Suspense`: its default slot is the content,
                // `#fallback` a prop, and its events (`@resolve`) props too.
                let mut element = e.clone();
                element.tag = "__Suspense".to_owned();
                if let Some(attr) = e.attrs.iter().find(|a| {
                    matches!(
                        a.name.as_str(),
                        "timeout" | ":timeout" | "suspensible" | ":suspensible"
                    )
                }) {
                    return self.error(attr.name_offset, "<Suspense> shows its fallback at once and takes no `timeout` or `suspensible`");
                }
                self.helpers.insert("__Suspense");
                return self.element_body(&element, in_for, indent);
            }
            _ => {}
        }
        // The runtime's own tags (`__Dynamic`) keep their name.
        let tag = if e.tag.starts_with("__") {
            e.tag.clone()
        } else {
            pascal(&e.tag)
        };
        let root = tag.split('.').next().unwrap_or_default();
        if !self.bindings.contains_key(root)
            && !matches!(
                root,
                "If" | "Each"
                    | "__Dynamic"
                    | "__KeepAlive"
                    | "__Suspense"
                    | "__Teleport"
                    | "__TeleportTarget"
                    | "__Transition"
                    | "__TransitionGroup"
                    | "__RouterView"
                    | "__RouterLink"
            )
        {
            let message =
                match html_element(&e.tag, e.attr("type").and_then(|a| a.value.as_deref())) {
                    Some(instead) => format!(
                        "<{}> is a browser element, which NSH does not have: {instead}",
                        e.tag
                    ),
                    None => self.unknown_tag(&e.tag, root),
                };
            self.error(e.offset + 1, message);
            return;
        }
        let nsh_control = self
            .imports
            .get(root)
            .is_some_and(|m| m == "nsh" || m.starts_with("nsh/"));
        // A component of a .vue file takes no `ref`: it would be a prop the
        // component never reads, and the parent's ref would stay empty.
        let vue_component = self.imports.get(root).is_some_and(|m| m.ends_with(".vue"));
        self.out.mark(e.offset);
        self.out.push(&format!("<{tag}"));
        let mut static_class: Option<String> = None;
        let mut dynamic_class: Option<Expr> = None;
        let mut text_child: Option<Expr> = None;
        let mut slot_params: Option<(&template::Attr, Option<&str>)> = None;
        let mut show: Option<Expr> = None;
        // `v-html`: the HTML as the element's content, in NSH's `TextView`.
        let mut html: Option<(Expr, usize)> = None;
        let mut root_style: Option<Expr> = None;
        // `style="..."`, as an object literal; a `:style` beside it merges after it.
        let mut static_style: Option<String> = None;
        let has_static_style = e.attrs.iter().any(|a| a.name == "style");
        // A checkbox or radio with a `value` and a v-model binds as Vue's do: a
        // checkbox, whether an array holds the value; a radio, whether the
        // model is it. Its `value` is then the model's, not a prop.
        let choice = if nsh_control
            && matches!(tag.as_str(), "Checkbox" | "Radio")
            && e.attrs
                .iter()
                .any(|a| matches!(a.split(), Some(("model", None, _))))
        {
            e.attrs.iter().find_map(|a| match (a.split(), &a.value) {
                (None, Some(v)) if a.name == "value" => Some(json(v)),
                (Some(("bind", Some("value"), _)), Some(v)) => Some(format!("({v})")),
                _ => None,
            })
        } else {
            None
        };
        // Listeners of one event, which Vue runs each of (`@key-down.enter` and
        // `@key-down.esc`): one prop that calls them in turn.
        let mut listeners: HashMap<String, usize> = HashMap::new();
        for attr in &e.attrs {
            if let Some(("on", Some(event), modifiers)) = attr.split() {
                *listeners
                    .entry(handler_name(dom_event(event, nsh_control, &modifiers)))
                    .or_default() += 1;
            }
        }
        let mut merged: Vec<(String, Vec<Out>)> = Vec::new();
        for attr in &e.attrs {
            match attr.split() {
                _ if choice.is_some()
                    && matches!(attr.name.as_str(), "value" | ":value" | "v-bind:value") => {}
                None => match attr.name.as_str() {
                    "class" => static_class = attr.value.clone(),
                    "style" => match style_object(attr.value.as_deref().unwrap_or("")) {
                        Ok(object) => static_style = Some(object),
                        Err(message) => self.error(attr.name_offset, message),
                    },
                    "ref" if vue_component => self.error(attr.name_offset, REF_ON_COMPONENT),
                    "ref" => self.template_ref(attr),
                    "key" | "is" => self.error(
                        attr.name_offset,
                        format!("`{}` is not supported here", attr.name),
                    ),
                    name => {
                        self.out.push(" ");
                        self.out.mark(attr.prop_offset());
                        match &attr.value {
                            Some(v) => self.out.push(&format!("{}={{{}}}", camel(name), json(v))),
                            None => self.out.push(&camel(name)),
                        }
                        self.out.end();
                    }
                },
                Some(("if" | "else-if" | "else" | "for", None, _)) => {}
                Some(("bind", Some("key"), _)) => {
                    if !in_for {
                        self.error(
                            attr.name_offset,
                            "`:key` is for v-for rows: NSH keeps other elements as they are",
                        );
                    }
                }
                Some(("bind", Some(arg), modifiers)) => {
                    if let Some(m) = modifiers.first() {
                        self.error(
                            attr.name_offset,
                            format!("the modifier `.{m}` is not supported"),
                        );
                        continue;
                    }
                    if arg.starts_with('[') {
                        self.error(attr.name_offset, "dynamic prop names are not supported");
                        continue;
                    }
                    if arg == "ref" && vue_component {
                        self.error(attr.name_offset, REF_ON_COMPONENT);
                        continue;
                    }
                    self.component_prop = vue_component;
                    let value = self.attr_expr_at(attr, Mode::Value);
                    self.component_prop = false;
                    let Some(value) = value else {
                        continue;
                    };
                    let prop = match arg {
                        "class" => {
                            dynamic_class = Some(value);
                            continue;
                        }
                        "style"
                            if self.root.contains(&e.offset)
                                || moving.is_some()
                                || has_static_style =>
                        {
                            root_style = Some(value);
                            continue;
                        }
                        "ref" => "ref".to_owned(),
                        _ => camel(arg),
                    };
                    self.out.push(" ");
                    self.out.mark(attr.prop_offset());
                    self.out.push(&format!("{prop}={{"));
                    self.out.expression(&value);
                    self.out.push("}");
                }
                Some(("bind", None, _)) => {
                    self.component_prop = vue_component;
                    let value = self.attr_expr_at(attr, Mode::Value);
                    self.component_prop = false;
                    if let Some(value) = value {
                        self.out.push(" ");
                        self.out.mark(attr.name_offset);
                        self.out.push("{...");
                        self.out.expression(&value);
                        self.out.push("}");
                    }
                }
                Some(("on", Some(event), modifiers)) => {
                    let event = dom_event(event, nsh_control, &modifiers);
                    let spec = match listener_modifiers(event, &modifiers) {
                        Ok(spec) => spec,
                        Err(message) => {
                            self.error(attr.name_offset, message);
                            continue;
                        }
                    };
                    if event == "click" && nsh_control {
                        self.error(
                            attr.name_offset,
                            "NSH's controls are pressed, not clicked: write @press",
                        );
                        continue;
                    }
                    // `@press.stop` with no handler, as Vue's `@click.stop`: the
                    // element takes the press, so the views around it do not.
                    if attr.value.is_none() {
                        let prop = handler_name(event);
                        if !listeners.get(&prop).is_some_and(|n| *n > 1) {
                            self.out.push(" ");
                            self.out.mark(attr.prop_offset());
                            self.out.push(&format!("{prop}={{() => {{}}}}"));
                            self.out.end();
                        }
                        continue;
                    }
                    if let Some(handler) = self.attr_expr_at(attr, Mode::Handler) {
                        let prop = handler_name(event);
                        let shared = listeners.get(&prop).is_some_and(|n| *n > 1);
                        if spec.is_none() && !shared {
                            self.out.push(" ");
                            self.out.mark(attr.prop_offset());
                            self.out.push(&format!("{prop}={{"));
                            self.out.expression(&handler);
                            self.out.push("}");
                            continue;
                        }
                        // A listener with modifiers, or one of several: a call of
                        // `__fire` in the element's own listener function (below).
                        let outer = std::mem::take(&mut self.out);
                        let index = merged
                            .iter()
                            .find(|(p, _)| *p == prop)
                            .map_or(0, |(_, pieces)| pieces.len());
                        self.out.push(&format!("__fire(__l, {index}, "));
                        self.out.expression(&handler);
                        self.out
                            .push(&format!(", {}, __args); ", spec.as_deref().unwrap_or("{}")));
                        let piece = std::mem::replace(&mut self.out, outer);
                        match merged.iter_mut().find(|(p, _)| *p == prop) {
                            Some((_, pieces)) => pieces.push(piece),
                            None => merged.push((prop, vec![piece])),
                        }
                    }
                }
                Some(("on", None, _)) => self.error(
                    attr.name_offset,
                    "`v-on` with an object is not supported: name each event",
                ),
                Some(("model", arg, modifiers)) => {
                    self.out.mark(attr.name_offset);
                    self.model(attr, arg, &modifiers, &tag, nsh_control, choice.as_deref());
                    self.out.end();
                }
                Some(("slot", arg, _)) => slot_params = Some((attr, arg)),
                Some(("text", None, _)) => text_child = self.attr_expr_at(attr, Mode::Value),
                // `v-show`: the element stays made and is hidden while the
                // condition is false (`display: none`, NSH's `hidden` class).
                // A .vue component takes no `class` it did not declare.
                // On a .vue component, the class falls through to its root
                // element.
                Some(("show", None, _)) => show = self.attr_expr_at(attr, Mode::Value),
                // Read by `element_inner`.
                Some(("once" | "memo", None, m)) if m.is_empty() => {}
                Some(("html", None, modifiers)) if modifiers.is_empty() => {
                    if vue_component {
                        self.error(attr.name_offset, "v-html on a .vue component is not supported: put it on a <View> in the component");
                    } else if tag == "Text" {
                        self.error(attr.name_offset, "v-html on a <Text> is not supported: the HTML is blocks of text of its own; put v-html on a <View>");
                    } else if let Some(value) = self.attr_expr_at(attr, Mode::Value) {
                        html = Some((value, attr.name_offset));
                    }
                }
                Some((kind @ ("show" | "html" | "once" | "memo" | "pre" | "cloak"), _, _)) => {
                    let hint = match kind {
                        "show" => ": v-show takes no argument or modifier",
                        "html" => ": v-html takes no argument or modifier",
                        _ => "",
                    };
                    self.error(attr.name_offset, format!("v-{kind} is not supported{hint}"));
                }
                Some((other, ..)) => self.error(
                    attr.name_offset,
                    format!("the directive v-{other} is not supported"),
                ),
            }
        }
        // A function literal, which NSH reads once per element (a call would be
        // a getter, made again at each read), so `.once` keeps its state on it.
        for (prop, pieces) in merged {
            self.helpers.insert("__fire");
            self.out
                .push(&format!(" {prop}={{function __l(...__args: any[]) {{ "));
            for piece in pieces {
                self.out.append(piece);
            }
            self.out.push("}}");
        }
        // The root element takes the attributes the parent passed that the
        // component does not declare, after its own props (as Vue merges
        // them); their `class` and `style` join its own.
        let root = self.root.contains(&e.offset);
        if root {
            self.spreads_attrs = true;
            self.out.push(" {...__attrs}");
        }
        // The child of a `<Transition>` takes its motion's style last.
        let mut styles: Vec<&str> = Vec::new();
        if root {
            styles.push("__attrs.style");
        }
        let motion_style = moving.as_ref().map(|(_, row, _)| format!("{row}.style"));
        styles.extend(motion_style.as_deref());
        if static_style.is_some() && root_style.is_none() && styles.is_empty() {
            self.out.push(&format!(
                " style={{{}}}",
                static_style.as_deref().unwrap_or_default()
            ));
        } else if static_style.is_some() || root_style.is_some() || moving.is_some() {
            self.out.push(" style={[");
            if let Some(style) = &static_style {
                self.out.push(style);
                self.out.push(", ");
            }
            if let Some(style) = &root_style {
                self.out.expression(style);
                self.out.push(", ");
            }
            self.out.push(&styles.join(", "));
            self.out.push("]}");
        }
        let hide = moving
            .as_ref()
            .filter(|(_, _, show)| *show)
            .map(|(_, row, _)| row.clone());
        // `v-show` under a `<Transition>` hides it once it has left.
        let show = if hide.is_some() { None } else { show };
        match (static_class, dynamic_class, show) {
            (Some(s), None, None) if !root && hide.is_none() => {
                self.out.push(&format!(" class={}", json(&s)))
            }
            (None, None, None) if !root && hide.is_none() => {}
            (s, d, show) => {
                // `hidden` comes last, so it wins over a `flex` before it.
                self.helpers.insert("__class");
                self.out.push(" class={__class(");
                let mut first = true;
                let mut sep = |out: &mut Out| {
                    if !std::mem::take(&mut first) {
                        out.push(", ");
                    }
                };
                if let Some(s) = s {
                    sep(&mut self.out);
                    self.out.push(&json(&s));
                }
                if let Some(d) = d {
                    sep(&mut self.out);
                    self.out.expression(&d);
                }
                if root {
                    sep(&mut self.out);
                    self.out.push("__attrs.class");
                }
                if let Some(show) = show {
                    sep(&mut self.out);
                    self.out.push("!(");
                    self.out.expression(&show);
                    self.out.push(") && \"hidden\"");
                }
                if let Some(row) = &hide {
                    sep(&mut self.out);
                    self.out.push(&format!("!{row}.shown() && \"hidden\""));
                }
                self.out.push(")}");
            }
        }
        if let Some((value, at)) = html {
            // As in Vue, the HTML replaces what the element holds.
            if e.children
                .iter()
                .any(|n| !matches!(n, Node::Text { text, .. } if text.trim().is_empty()))
            {
                return self.error(
                    at,
                    "v-html replaces the element's content: give the element none",
                );
            }
            self.helpers.insert("__Html");
            self.out.push("><__Html html={");
            self.out.expression(&value);
            self.out.push(&format!("}} /></{tag}>"));
            return;
        }
        // Named slots: `<template #header>` children become props.
        let mut default_children: Vec<&Node> = Vec::new();
        let mut default_slot: Option<(&template::Attr, &Element)> = None;
        for child in &e.children {
            if let Node::Element(t) = child
                && t.tag == "template"
                && let Some(attr) = t
                    .attrs
                    .iter()
                    .find(|a| matches!(a.split(), Some(("slot", ..))))
            {
                let name = attr
                    .split()
                    .and_then(|(_, arg, _)| arg)
                    .unwrap_or("default");
                if name == "default" {
                    default_slot = Some((attr, t));
                    continue;
                }
                self.out.push(&format!(" {}={{", camel(name)));
                self.slot_function(attr, &t.children, indent);
                self.out.push("}");
            } else {
                default_children.push(child);
            }
        }
        let has_default = !default_children
            .iter()
            .all(|n| matches!(n, Node::Text { text, .. } if text.trim().is_empty()));
        if text_child.is_none() && !has_default && default_slot.is_none() && slot_params.is_none() {
            self.out.push(" />");
            return;
        }
        self.out.push(">");
        if let Some(text) = text_child {
            self.out.push("{");
            self.out.expression(&text);
            self.out.push("}");
        } else if let Some((attr, t)) = default_slot {
            self.out.push("{");
            self.slot_function(attr, &t.children, indent);
            self.out.push("}");
        } else if let Some((attr, _)) = slot_params {
            let children: Vec<Node> = default_children.into_iter().cloned().collect();
            self.out.push("{");
            self.slot_function(attr, &children, indent);
            self.out.push("}");
        } else {
            let children: Vec<Node> = default_children.into_iter().cloned().collect();
            let units = self.units(&children);
            self.children(&units, indent);
        }
        self.out.push(&format!("</{tag}>"));
    }

    /// `<RouterView>` and `<RouterLink>`, which a template has without importing
    /// them, as in Vue with vue-router: the runtime's. `<RouterView>` shows the
    /// route's page itself, so it takes no slot; `<RouterLink>` takes its
    /// content, not a scoped slot (`custom`).
    fn router_tag(&mut self, e: &Element, helper: &'static str, in_for: bool, indent: &str) {
        let name = &helper[2..];
        if let Some(attr) = e
            .attrs
            .iter()
            .find(|a| a.name.starts_with("v-slot") || a.name.starts_with('#'))
        {
            return self.error(
                attr.name_offset,
                format!(
                    "<{name}> takes no scoped slot: {}",
                    if helper == "__RouterView" {
                        "it shows the route's page, a `<NavPage>` for its header"
                    } else {
                        "its content is the link's"
                    }
                ),
            );
        }
        if let Some(attr) = e
            .attrs
            .iter()
            .find(|a| a.name == "custom" || a.name == "name")
        {
            return self.error(attr.name_offset, format!("<{name}> has no `{}`", attr.name));
        }
        if helper == "__RouterView"
            && e.children
                .iter()
                .any(|c| !matches!(c, Node::Text { text, .. } if text.trim().is_empty()))
        {
            return self.error(
                e.offset,
                "<RouterView> shows the route's page: it takes no content",
            );
        }
        let mut element = e.clone();
        element.tag = helper.to_owned();
        self.helpers.insert(helper);
        self.element_body(&element, in_for, indent);
    }

    /// `<Teleport to="body">`: the runtime's `__Teleport`, its children on NSH's
    /// layer above the page; `to="#id"`, at the end of the `<View id>` with that id.
    fn teleport(&mut self, e: &Element, in_for: bool, indent: &str) {
        let mut element = e.clone();
        element.tag = "__Teleport".to_owned();
        element.attrs.clear();
        let mut to = false;
        for attr in &e.attrs {
            match (attr.name.as_str(), attr.value.as_deref()) {
                ("to", Some(target)) if teleport_target(target) => {
                    to = true;
                    element.attrs.push(attr.clone());
                }
                ("to", _) => {
                    return self.error(
                        attr.value_offset,
                        "<Teleport> goes to `body`, NSH's layer above the page, or to `#id`, the end of the <View id=\"id\"> with that id: NSH has no other selectors",
                    );
                }
                // A bound target is checked as it changes.
                (":to" | "v-bind:to", _) => {
                    to = true;
                    element.attrs.push(attr.clone());
                }
                // Vue's `defer` waits for a target made later; a target here
                // takes what goes to it whenever it is made.
                ("defer", _) => {}
                _ => element.attrs.push(attr.clone()),
            }
        }
        if !to {
            return self.error(
                e.offset,
                "<Teleport> needs `to`: `to=\"body\"` or `to=\"#id\"`",
            );
        }
        self.helpers.insert("__Teleport");
        self.element_body(&element, in_for, indent);
    }

    /// `name="fade"` on `<Transition>` or `<TransitionGroup>`: the NSH motions
    /// that play what the CSS of Vue's guide does for that name, as `enter`
    /// and `leave`. An `enter` or `leave` of its own wins.
    fn transition_name(&mut self, e: &Element, attr: &template::Attr) {
        let tag = if e.tag.to_ascii_lowercase().contains("group") {
            "TransitionGroup"
        } else {
            "Transition"
        };
        let Some((enter, leave)) = attr.value.as_deref().and_then(named_motions) else {
            let names: Vec<&str> = NAMED_MOTIONS.iter().map(|(name, ..)| *name).collect();
            return self.error(
                attr.value_offset,
                format!(
                    "<{tag}> plays NSH's motions, not CSS classes: `name` is one of {}, or give `enter=\"fadeIn\" leave=\"fadeOut\"`",
                    names.join(", ")
                ),
            );
        };
        let given = |prop: &str| {
            e.attrs.iter().any(|a| {
                a.name == prop || matches!(a.split(), Some(("bind", Some(p), _)) if p == prop)
            })
        };
        if !given("enter") {
            self.out.push(&format!(" enter={}", json(enter)));
        }
        if !given("leave") {
            self.out.push(&format!(" leave={}", json(leave)));
        }
    }

    /// `<Transition>`: the runtime's `__Transition`, which takes over its
    /// child's condition (`v-if` chain, `v-show`) as `when`, so the child stays
    /// while its `leave` motion plays. The child's style takes the motion's.
    fn transition(&mut self, e: &Element, indent: &str) {
        self.out.mark(e.offset);
        self.out.push("<__Transition");
        let mut out_in = false;
        for attr in &e.attrs {
            let split = attr.split();
            match (attr.name.as_str(), split) {
                ("enter" | "leave", _) => {
                    let value = attr.value.as_deref().unwrap_or_default();
                    self.out.push(&format!(" {}={}", attr.name, json(value)));
                }
                ("appear", _) => self.out.push(" appear"),
                ("mode", _) => match attr.value.as_deref() {
                    Some("out-in") => {
                        out_in = true;
                        self.out.push(" mode=\"out-in\"");
                    }
                    Some("default") => {}
                    _ => self.error(
                        attr.value_offset,
                        "<Transition> takes `mode=\"out-in\"`, or no mode (both at once); nsh-vue has no `in-out`",
                    ),
                },
                ("name", _) => self.transition_name(e, attr),
                (_, Some(("bind", Some(prop @ ("enter" | "leave" | "appear")), m))) if m.is_empty() => {
                    if let Some(value) = self.attr_expr_at(attr, Mode::Value) {
                        self.out.push(&format!(" {prop}={{"));
                        self.out.expression(&value);
                        self.out.push("}");
                    }
                }
                (_, Some(("on", Some("after-leave" | "afterLeave"), m))) if m.is_empty() => {
                    if let Some(handler) = self.attr_expr_at(attr, Mode::Handler) {
                        self.out.push(" onAfterLeave={");
                        self.out.expression(&handler);
                        self.out.push("}");
                    }
                }
                (_, Some(("on", Some(event), _))) => self.error(
                    attr.name_offset,
                    format!("<Transition> has no `{event}` event in nsh-vue: it plays NSH's motions, and tells when one has left (`@after-leave`)"),
                ),
                _ => self.error(
                    attr.name_offset,
                    format!("`{}` on <Transition> is not supported: it takes `enter`, `leave`, `appear`, `mode=\"out-in\"` and `@after-leave`", attr.name),
                ),
            }
        }
        // Its one child: a `v-if` chain, a `v-show` element, or an element.
        let units = self.units(&e.children);
        let units: Vec<&Unit> = units
            .iter()
            .filter(|u| !matches!(u, Unit::Node(Node::Text { text, .. }) if text.trim().is_empty()))
            .collect();
        let branches: Vec<&Element> = match units.as_slice() {
            [Unit::Chain(chain)] => chain.clone(),
            [Unit::Node(Node::Element(child))] => vec![child],
            _ => {
                return self.error(
                    e.offset,
                    "<Transition> moves one element: put one element (with `v-if` or `v-show`) or one `v-if` chain in it",
                );
            }
        };
        for child in &branches {
            let lower = child.tag.to_ascii_lowercase();
            let why = if matches!(lower.as_str(), "template" | "slot") {
                Some(format!(
                    "a <{}> makes no element to move: put one element in it",
                    child.tag
                ))
            } else if lower == "component" {
                Some("<component :is> under <Transition> is not supported: put the <Transition> in the components it shows".to_owned())
            } else if child.directive("for").is_some() {
                Some("v-for under <Transition> moves each row: use <TransitionGroup>".to_owned())
            } else if branches.len() == 1
                && child.directive("if").is_none()
                && child
                    .attrs
                    .iter()
                    .any(|a| matches!(a.split(), Some(("bind", Some("key"), _))))
            {
                Some("a `:key` change under <Transition> is not supported: show the element with `v-if`".to_owned())
            } else {
                None
            };
            if let Some(why) = why {
                return self.error(child.offset, why);
            }
        }
        if branches.len() > 1 && !out_in {
            return self.error(
                e.offset,
                "a `v-if`/`v-else` chain under <Transition> needs `mode=\"out-in\"`: nsh-vue lets the next one in once the last has left",
            );
        }
        // `when`: which branch shows.
        let first = branches[0];
        let show = first
            .directive("show")
            .filter(|_| first.directive("if").is_none());
        self.out.push(" when={() => ");
        if let Some(attr) = show {
            let Some(cond) = self.attr_expr_at(attr, Mode::Value) else {
                return;
            };
            self.out.push("(");
            self.out.expression(&cond);
            self.out.push(") ? 0 : null");
            self.out.push("} keep");
        } else if first.directive("if").is_some() {
            for (i, branch) in branches.iter().enumerate() {
                let cond = branch
                    .directive("if")
                    .or_else(|| branch.directive("else-if"));
                match cond {
                    Some(attr) => {
                        let Some(cond) = self.attr_expr_at(attr, Mode::Value) else {
                            return;
                        };
                        self.out.push("(");
                        self.out.expression(&cond);
                        self.out.push(&format!(") ? {i} : "));
                    }
                    None => self.out.push(&format!("{i}")),
                }
            }
            if branches
                .last()
                .is_some_and(|b| b.directive("else").is_none())
            {
                self.out.push("null");
            }
            self.out.push("}");
        } else {
            self.out.push("0}");
        }
        self.rows += 1;
        let row = format!("__t{}", self.rows);
        self.helpers.insert("__Transition");
        self.out.push(&format!(">{{({row}) => "));
        let inner = format!("{indent}  ");
        let last = branches.len() - 1;
        for (i, branch) in branches.iter().enumerate() {
            if i < last {
                self.out.push(&format!("{row}.branch === {i} ? ("));
            } else if last > 0 {
                self.out.push("(");
            }
            self.moving
                .push((branch.offset, row.clone(), show.is_some()));
            self.element_inner(branch, false, &inner);
            self.moving.pop();
            if i < last {
                self.out.push(") : ");
            } else if last > 0 {
                self.out.push(")");
            }
        }
        self.out.push("}</__Transition>");
    }

    /// `<TransitionGroup>`: the runtime's `__TransitionGroup` around its one
    /// `v-for` element, whose rows enter and leave with NSH's motions and
    /// slide to their places with a layout animation.
    fn transition_group(&mut self, e: &Element, indent: &str) {
        // `tag="View"`: the element the rows go in, which takes the group's
        // other attributes (`class`, `:style`), as Vue's element does.
        if let Some(tag) = e.attr("tag").and_then(|a| a.value.clone()) {
            let own = |a: &&template::Attr| {
                matches!(
                    a.name.as_str(),
                    "tag" | "enter" | "leave" | "move" | "appear" | "name" | "move-class"
                ) || matches!(a.split(), Some(("on", _, _)))
                    || matches!(
                        a.split(),
                        Some((
                            "bind",
                            Some(
                                "tag"
                                    | "enter"
                                    | "leave"
                                    | "appear"
                                    | "move"
                                    | "name"
                                    | "move-class"
                            ),
                            _
                        ))
                    )
            };
            let group = Element {
                tag: e.tag.clone(),
                offset: e.offset,
                attrs: e
                    .attrs
                    .iter()
                    .filter(|a| own(a) && a.name != "tag")
                    .cloned()
                    .collect(),
                children: e.children.clone(),
            };
            let wrapper = Element {
                tag,
                offset: e.offset,
                attrs: e.attrs.iter().filter(|a| !own(a)).cloned().collect(),
                children: vec![Node::Element(group)],
            };
            return self.element_body(&wrapper, false, indent);
        }
        // Its one child: an element with `v-for` and `:key`.
        let units = self.units(&e.children);
        let units: Vec<&Unit> = units
            .iter()
            .filter(|u| !matches!(u, Unit::Node(Node::Text { text, .. }) if text.trim().is_empty()))
            .collect();
        let (child, attr) = match units.as_slice() {
            [Unit::Node(Node::Element(child))] if child.directive("for").is_some() => {
                (child, child.directive("for").expect("matched"))
            }
            _ => {
                return self.error(
                    e.offset,
                    "<TransitionGroup> moves the rows of one `v-for`: put one element with `v-for` and `:key` in it",
                );
            }
        };
        let lower = child.tag.to_ascii_lowercase();
        if matches!(lower.as_str(), "template" | "slot" | "component") {
            return self.error(
                child.offset,
                format!("a `v-for` <{}> under <TransitionGroup> makes no one element to move per row: put the `v-for` on one element", child.tag),
            );
        }
        if !child
            .attrs
            .iter()
            .any(|a| matches!(a.split(), Some(("bind", Some("key"), _))))
        {
            return self.error(
                attr.name_offset,
                "the `v-for` of a <TransitionGroup> needs a `:key`: it tells which row came, went or moved",
            );
        }
        self.out.mark(e.offset);
        self.out.push("<__TransitionGroup");
        for attr in &e.attrs {
            match (attr.name.as_str(), attr.split()) {
                ("enter" | "leave" | "move", _) => {
                    let value = attr.value.as_deref().unwrap_or_default();
                    if attr.name == "move" && !matches!(value, "easeInEaseOut" | "linear" | "spring") {
                        self.error(
                            attr.value_offset,
                            "`move` is a layout animation: `easeInEaseOut` (the default), `linear` or `spring`; `:move` a `LayoutAnimationConfig`, or `:move=\"false\"` for none",
                        );
                        continue;
                    }
                    self.out.push(&format!(" {}={}", attr.name, json(value)));
                }
                ("appear", _) => self.out.push(" appear"),
                ("tag", _) => self.error(
                    attr.name_offset,
                    "`tag` names the element the rows go in: `tag=\"View\"`",
                ),
                ("name", _) => self.transition_name(e, attr),
                ("move-class", _) => self.error(
                    attr.name_offset,
                    "<TransitionGroup> moves its rows with a layout animation, not a CSS class: `move=\"spring\"`, or `:move` a `LayoutAnimationConfig`",
                ),
                (_, Some(("bind", Some(prop @ ("enter" | "leave" | "appear" | "move")), m))) if m.is_empty() => {
                    if let Some(value) = self.attr_expr_at(attr, Mode::Value) {
                        self.out.push(&format!(" {prop}={{"));
                        self.out.expression(&value);
                        self.out.push("}");
                    }
                }
                (_, Some(("on", Some("after-leave" | "afterLeave"), m))) if m.is_empty() => {
                    if let Some(handler) = self.attr_expr_at(attr, Mode::Handler) {
                        self.out.push(" onAfterLeave={");
                        self.out.expression(&handler);
                        self.out.push("}");
                    }
                }
                (_, Some(("on", Some(event), _))) => self.error(
                    attr.name_offset,
                    format!("<TransitionGroup> has no `{event}` event in nsh-vue: it plays NSH's motions, and tells when a row has left (`@after-leave`)"),
                ),
                _ => self.error(
                    attr.name_offset,
                    format!("`{}` on <TransitionGroup> is not supported: it takes `tag`, `enter`, `leave`, `appear`, `move` and `@after-leave`", attr.name),
                ),
            }
        }
        self.rows += 1;
        let row = format!("__g{}", self.rows);
        self.helpers.insert("__TransitionGroup");
        self.each(child, attr, Some(&row), indent);
    }

    /// `<component :is="current">`: the runtime's `__Dynamic`, which makes the
    /// component `current` names, again when it changes. `is="Row"` names a
    /// component in scope, and is that component's tag.
    fn dynamic(&mut self, e: &Element, in_for: bool, indent: &str) {
        let is = e
            .attrs
            .iter()
            .find(|a| a.name == "is" || matches!(a.split(), Some(("bind", Some("is"), _))));
        let Some(is) = is else {
            return self.error(
                e.offset,
                "<component> needs `:is`, the component to show: `<component :is=\"current\" />`",
            );
        };
        let mut element = e.clone();
        if is.name == "is" {
            let Some(name) = is.value.as_deref().map(str::trim).filter(|n| !n.is_empty()) else {
                return self.error(is.name_offset, "`is` names a component");
            };
            element.tag = name.to_owned();
            element.attrs.retain(|a| a.name != "is");
        } else {
            self.name_components(&mut element, is.name_offset);
            self.helpers.insert("__Dynamic");
            element.tag = "__Dynamic".to_owned();
        }
        self.element_body(&element, in_for, indent);
    }

    /// What a string in `:is` names: the components of the setup (imported or
    /// made there), by name, as `__named`; `:is="'Row'"` and `:is="'my-row'"` find `Row`.
    fn name_components(&self, element: &mut Element, offset: usize) {
        // Not a ref: a component it holds is bound as itself, `:is="current"`.
        let mut names: Vec<&str> = self
            .bindings
            .iter()
            .filter(|(n, kind)| {
                n.starts_with(|c: char| c.is_ascii_uppercase()) && !matches!(kind, Kind::Ref)
            })
            .map(|(n, _)| n.as_str())
            .collect();
        if names.is_empty() {
            return;
        }
        names.sort_unstable();
        element.attrs.push(template::Attr {
            name: ":__named".to_owned(),
            name_offset: offset,
            value: Some(format!("{{ {} }}", names.join(", "))),
            value_offset: offset,
        });
    }

    /// `<KeepAlive>` around `<component :is="current">`: the runtime's
    /// `__KeepAlive`, which keeps each component it showed made (hidden while
    /// another shows), as `include`, `exclude` and `max` say.
    fn keep_alive(&mut self, e: &Element, in_for: bool, indent: &str) {
        const ONE: &str = "<KeepAlive> keeps the components of one <component :is>: `<KeepAlive><component :is=\"current\" /></KeepAlive>`";
        let mut options = Vec::new();
        for attr in &e.attrs {
            let name = match attr.split() {
                Some(("bind", Some(arg), _)) => arg,
                None => attr.name.as_str(),
                Some(_) => {
                    return self.error(
                        attr.name_offset,
                        "<KeepAlive> takes `include`, `exclude` and `max`",
                    );
                }
            };
            if !matches!(name, "include" | "exclude" | "max") {
                return self.error(
                    attr.name_offset,
                    format!("<KeepAlive> takes `include`, `exclude` and `max`, not `{name}`"),
                );
            }
            options.push(attr.clone());
        }
        let mut inner = e.children.iter().filter(|n| match n {
            Node::Text { text, .. } => !text.trim().is_empty(),
            Node::Element(_) | Node::Interpolation { .. } => true,
        });
        let child = match (inner.next(), inner.next()) {
            (Some(Node::Element(child)), None)
                if child.tag.eq_ignore_ascii_case("component")
                    && !self.bindings.contains_key("Component") =>
            {
                child
            }
            _ => return self.error(e.offset, ONE),
        };
        let bound = child
            .attrs
            .iter()
            .any(|a| matches!(a.split(), Some(("bind", Some("is"), _))));
        if !bound || child.directive("if").is_some() || child.directive("for").is_some() {
            return self.error(child.offset, ONE);
        }
        let mut element = child.clone();
        if let Some(is) = child
            .attrs
            .iter()
            .find(|a| matches!(a.split(), Some(("bind", Some("is"), _))))
        {
            self.name_components(&mut element, is.name_offset);
        }
        element.tag = "__KeepAlive".to_owned();
        element.attrs.extend(options);
        self.helpers.insert("__KeepAlive");
        self.element_body(&element, in_for, indent);
    }

    /// A slot's content as a prop's value: a function of the slot's
    /// parameters when it has some (`#default="row"`), else the content.
    fn slot_function(&mut self, attr: &template::Attr, children: &[Node], indent: &str) {
        let units = self.units(children);
        match attr
            .value
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            Some(params) => {
                let names = param_names(params);
                let Some(names) = names else {
                    return self.error(attr.value_offset, "these slot parameters do not parse");
                };
                let count = names.len();
                self.locals
                    .extend(names.into_iter().map(|n| (n, Local::Plain)));
                // The slot's props, typed `any` unless written: a slot prop of
                // the component is `any`, which gives its function no types.
                let params = if has_top_level(params, &[',', ':', '=']) {
                    params.to_owned()
                } else {
                    format!("{params}: any")
                };
                self.out.push(&format!("({params}) => ("));
                self.expression(&units, indent);
                self.out.push(")");
                self.locals.truncate(self.locals.len() - count);
            }
            None => self.expression(&units, indent),
        }
    }

    /// `<slot>`: what the parent passed for it (`props.children` for the
    /// default slot), else its fallback content.
    fn outlet(&mut self, e: &Element, indent: &str) {
        let name = e
            .attr("name")
            .and_then(|a| a.value.clone())
            .unwrap_or_else(|| "default".into());
        let prop = if name == "default" {
            "children".to_owned()
        } else {
            camel(&name)
        };
        self.slots.insert(prop.clone());
        let mut args = Vec::new();
        let mut spread: Option<String> = None;
        for attr in &e.attrs {
            match attr.split() {
                None if attr.name == "name" => {}
                // `v-if` and `v-for` on a `<slot>`, which the chain and the row
                // around it already wrote (`<slot v-if="open" />`).
                Some(("if" | "else-if" | "else" | "for", None, _)) => {}
                Some(("bind", Some("key"), _)) if e.directive("for").is_some() => {}
                // `v-bind="row"`: the object's props passed to a scoped slot.
                Some(("bind", None, _)) => spread = self.attr_expr(attr, Mode::Value),
                None => {
                    if let Some(v) = &attr.value {
                        args.push(format!("{}: {}", camel(&attr.name), json(v)));
                    }
                }
                Some(("bind", Some(arg), _)) => {
                    if let Some(value) = self.attr_expr(attr, Mode::Value) {
                        args.push(format!("{}: {value}", camel(arg)));
                    }
                }
                Some(_) => self.error(attr.name_offset, "only props can be passed to a <slot>"),
            }
        }
        if let Some(spread) = spread {
            args.insert(0, format!("...{spread}"));
        }
        let units = self.units(&e.children);
        self.out.mark(e.offset);
        let slot = format!("__props.{prop}");
        if args.is_empty() {
            if units.is_empty() {
                self.out.push(&format!("{{{slot}}}"));
            } else {
                self.out.push(&format!("{{{slot} ?? ("));
                self.expression(&units, indent);
                self.out.push(")}");
            }
        } else {
            let call = format!("{slot}({{ {} }})", args.join(", "));
            self.out
                .push(&format!("{{typeof {slot} === \"function\" ? {call} : "));
            if units.is_empty() {
                self.out.push(&slot);
            } else {
                self.out.push(&format!("({slot} ?? ("));
                self.expression(&units, indent);
                self.out.push("))");
            }
            self.out.push("}");
        }
    }

    /// `ref="name"`: the element's NSH ref into the script's ref `name`.
    fn template_ref(&mut self, attr: &template::Attr) {
        let Some(key) = attr.value.as_deref().map(str::trim) else {
            return self.error(attr.name_offset, "`ref` names a ref of the script");
        };
        // `useTemplateRef("key")` first, as in Vue, then a ref of that name.
        let name = self
            .template_refs
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_owned());
        match self.bindings.get(&name) {
            // In a `v-for` row, the rows' elements, in an array.
            Some(Kind::Ref) if self.in_rows > 0 => {
                self.helpers.insert("__refInFor");
                self.out.push(&format!(" ref={{(el) => __refInFor({name}, el)}}"));
            }
            Some(Kind::Ref) => self
                .out
                .push(&format!(" ref={{(el) => ({name}.value = el)}}")),
            Some(_) => self.out.push(&format!(" ref={{{name}}}")),
            None => self.error(
                attr.value_offset,
                format!(
                    "`ref=\"{key}\"`: declare `const {key} = useTemplateRef(\"{key}\")` (or `ref()`) in <script setup>"
                ),
            ),
        }
    }

    /// `v-model`: the value and the listener that writes it. NSH's controls
    /// take `value` (`checked` for Switch and Checkbox, `pressed` for
    /// Toggle) and report `onChange({ value })`; other components follow
    /// Vue (`modelValue` and `onUpdateModelValue`).
    fn model(
        &mut self,
        attr: &template::Attr,
        arg: Option<&str>,
        modifiers: &[&str],
        tag: &str,
        nsh_control: bool,
        choice: Option<&str>,
    ) {
        let Some(target) = attr.value.as_deref() else {
            return self.error(attr.name_offset, "v-model names what it binds");
        };
        if let Some(c) = choice {
            let (value, assign) = if tag == "Checkbox" {
                (
                    format!("{target}.includes({c})"),
                    format!(
                        "{target} = $event.checked ? ({target}.includes({c}) ? {target} : [...{target}, {c}]) : {target}.filter((__v: unknown) => __v !== {c})"
                    ),
                )
            } else {
                (
                    format!("{target} === {c}"),
                    format!("if ($event.checked) {target} = {c}"),
                )
            };
            let Some(value) = self.scope_rewrite(&value, attr.value_offset, Mode::Value) else {
                return;
            };
            let Some(handler) = self.scope_rewrite(&assign, attr.value_offset, Mode::Handler)
            else {
                return;
            };
            self.out
                .push(&format!(" checked={{{value}}} onChange={{{handler}}}"));
            return;
        }
        let (prop, event, payload) = if nsh_control {
            let prop = arg.map(str::to_owned).unwrap_or_else(|| {
                match tag {
                    "Switch" | "Checkbox" | "Radio" => "checked",
                    "Toggle" => "pressed",
                    _ => "value",
                }
                .to_owned()
            });
            let payload = format!("$event.{prop}");
            (prop, "onChange".to_owned(), payload)
        } else {
            let prop = arg.unwrap_or("modelValue").to_owned();
            let event = handler_name(&format!("update:{prop}"));
            (prop, event, "$event".to_owned())
        };
        let mut payload = payload;
        for m in modifiers {
            payload = match *m {
                "trim" => format!("{payload}.trim()"),
                "number" => format!("Number({payload})"),
                other => {
                    return self.error(
                        attr.name_offset,
                        format!("the v-model modifier `.{other}` is not supported"),
                    );
                }
            };
        }
        let Some(value) = self.scope_rewrite(target, attr.value_offset, Mode::Value) else {
            return;
        };
        let Some(handler) = self.scope_rewrite(
            &format!("{target} = {payload}"),
            attr.value_offset,
            Mode::Handler,
        ) else {
            return;
        };
        self.out.push(&format!(
            " {}={{{value}}} {event}={{{handler}}}",
            camel(&prop)
        ));
    }
}

/// The NSH event a Vue listener hears: the DOM's names of NSH's key events
/// on its elements (`@keydown` is `@key-down`), and a press with another
/// mouse button, as Vue's `@click.right` and `@click.middle` hear
/// `contextmenu` and a middle click: `@press.right` is `@context-menu`,
/// `@press.middle` is `@aux-click` (for the middle button, in `__fire`).
fn dom_event<'a>(event: &'a str, nsh_control: bool, modifiers: &[&str]) -> &'a str {
    match event {
        "keydown" if nsh_control => "key-down",
        "keyup" if nsh_control => "key-up",
        "press" if modifiers.contains(&"right") => "context-menu",
        "press" if modifiers.contains(&"middle") => "aux-click",
        _ => event,
    }
}

/// What an event's modifiers ask of its listener, as the runtime's
/// `__on` takes it (`{ once: true, keys: ["Enter"] }`); `None` when they ask
/// nothing of it (none, or `.prevent` and `.stop` where NSH already does it).
fn listener_modifiers(event: &str, modifiers: &[&str]) -> Result<Option<String>, String> {
    let key_event = matches!(event, "key-down" | "key-up" | "keyDown" | "keyUp");
    let touch_event = event.starts_with("touch");
    let mut parts = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut mods = Vec::new();
    let mut button = None;
    for &m in modifiers {
        match m {
            "once" => parts.push("once: true".to_owned()),
            "stop" if key_event => {
                return Err("`.stop` on a key event is not supported: NSH's key events reach every listening view around the focused one, and none can stop them".into());
            }
            "stop" if touch_event => parts.push("stop: true".to_owned()),
            // A press goes to the innermost view that takes it, and NSH's
            // other events go to their listener alone: stopped already.
            "stop" => {}
            "prevent" if key_event => {
                return Err("`.prevent` on a key event is not supported: NSH decides a key's default before listeners run; mount a `captureKeys` policy to keep a key from the platform".into());
            }
            // NSH's events have no default action to prevent (a form's submit).
            "prevent" => {}
            "ctrl" => mods.push("\"control\""),
            "alt" => mods.push("\"alt\""),
            "shift" => mods.push("\"shift\""),
            "meta" => mods.push("\"platform\""),
            "exact" => parts.push("exact: true".to_owned()),
            // A hint that the listener does not prevent scrolling: NSH's never can.
            "passive" => {}
            "self" => {
                return Err("`.self` is not supported: NSH's events do not say which view they began on, and a press on a view inside this one that hears no press reaches this one. Give the inner views a bare `@press.stop` to keep their presses".into());
            }
            "capture" => {
                return Err("`.capture` is not supported: NSH's events reach their listener without a capture phase".into());
            }
            "native" => {
                return Err("`.native` is gone in Vue 3: a component's listeners on its root element fall through without it".into());
            }
            key if key_event => keys.extend(key_names(key)),
            // A press is the primary button's.
            "left" if event == "press" => {}
            // `@press.right` is `@context-menu` (`dom_event`).
            "right" if event == "context-menu" => {}
            "middle" if event == "aux-click" => button = Some("middle"),
            "left" | "right" | "middle" if matches!(event, "mouse-up" | "aux-click") => {
                button = Some(m);
            }
            "left" | "right" | "middle" => {
                return Err(format!(
                    "the mouse button modifier `.{m}` is for @press, @mouse-up and @aux-click, not @{event}"
                ));
            }
            key => {
                return Err(format!(
                    "the key modifier `.{key}` is for @key-down and @key-up, not @{event}"
                ));
            }
        }
    }
    if !keys.is_empty() {
        let keys: Vec<String> = keys.iter().map(|k| json(k)).collect();
        parts.push(format!("keys: [{}]", keys.join(", ")));
    }
    if !mods.is_empty() {
        parts.push(format!("mods: [{}]", mods.join(", ")));
    }
    if let Some(button) = button {
        parts.push(format!("button: {}", json(button)));
    }
    Ok((!parts.is_empty()).then(|| format!("{{ {} }}", parts.join(", "))))
}

/// The `KeyEvent.key` values a key modifier names: Vue's aliases
/// (`.enter`, `.esc`, `.delete`, `.up`), else the key in the DOM's spelling
/// (`.page-down` is `PageDown`, `.a` is `a`).
fn key_names(modifier: &str) -> Vec<String> {
    let named: &[&str] = match modifier {
        "enter" => &["Enter"],
        "tab" => &["Tab"],
        "delete" => &["Delete", "Backspace"],
        "esc" => &["Escape"],
        "space" => &[" "],
        "up" => &["ArrowUp"],
        "down" => &["ArrowDown"],
        "left" => &["ArrowLeft"],
        "right" => &["ArrowRight"],
        _ if modifier.chars().count() == 1 => return vec![modifier.to_owned()],
        _ => return vec![pascal(modifier)],
    };
    named.iter().map(|k| (*k).to_owned()).collect()
}

/// The elements a component's attributes fall through to, as Vue has it: the
/// template's one root element, or each element of its one `v-if` chain. A
/// fragment (several roots, a `v-for`, a `<template>`, a `<slot>`) takes none.
fn root_elements<'n>(units: &[Unit<'n>]) -> Vec<&'n Element> {
    let element = |e: &'n Element| {
        let fragment = matches!(
            e.tag.to_ascii_lowercase().as_str(),
            "template" | "slot" | "teleport" | "transition"
        );
        (!fragment && e.directive("for").is_none()).then_some(e)
    };
    match units {
        [Unit::Node(Node::Element(e))] => element(e).into_iter().collect(),
        [Unit::Chain(chain)] => chain
            .iter()
            .map(|e| element(e))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Whether `e` is a `<slot>` (written as a child, not an element).
fn is_outlet(e: &Element) -> bool {
    e.tag == "slot"
}

/// `item in items` → (`item`, None, `items`, offset of `items`);
/// `(item, i) in items` → (`item`, Some(`i`), ...).
fn split_for(value: &str) -> Option<(&str, Option<&str>, &str, usize)> {
    let mut depth = 0i32;
    let bytes = value.as_bytes();
    let mut split = None;
    for i in 0..bytes.len() {
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b' ' | b'\t' | b'\n' if depth == 0 => {
                let rest = &value[i + 1..];
                let word = rest.trim_start();
                for keyword in ["in", "of"] {
                    if let Some(after) = word.strip_prefix(keyword)
                        && after.starts_with(|c: char| c.is_ascii_whitespace())
                    {
                        let list_at = value.len() - after.trim_start().len();
                        split = Some((i, list_at));
                    }
                }
                if split.is_some() {
                    break;
                }
            }
            _ => {}
        }
    }
    let (end, list_at) = split?;
    let lhs = value[..end].trim();
    let list = value[list_at..].trim_end();
    let lhs = match lhs.strip_prefix('(').and_then(|l| l.strip_suffix(')')) {
        // `(item, i)`, not a pattern in parentheses of its own.
        Some(inner) if top_level_commas(inner).len() <= 2 => inner,
        _ => lhs,
    };
    let mut parts = top_level_commas(lhs).into_iter().map(str::trim);
    let alias = parts.next().filter(|a| !a.is_empty())?;
    let index = parts.next().filter(|i| !i.is_empty());
    if parts.next().is_some() {
        return None;
    }
    Some((alias, index, list, list_at))
}

/// `text` split at its commas outside brackets.
fn top_level_commas(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// A name a `v-for` pattern binds, and how to read it from the item.
#[derive(Debug, PartialEq, Eq)]
struct Bound {
    name: String,
    /// What follows the item: `.id`, `[0]`, `.user.name`.
    path: String,
    /// The defaults on the way to it, outermost first: (the path they
    /// default, the default's text and its offset in the pattern).
    defaults: Vec<(String, String, usize)>,
    /// A rest element: the keys (`Some`) or the count of items (`None`
    /// keys, `Some(n)`) its pattern takes before it.
    rest: Option<Rest>,
}

#[derive(Debug, PartialEq, Eq, Clone)]
enum Rest {
    Keys(Vec<String>),
    From(usize),
}

/// The names the `v-for` pattern `pattern` (`{ id, user: { name } }`,
/// `[first, ...others]`) binds, or why it is not supported.
fn pattern_names(pattern: &str) -> Result<Vec<Bound>, String> {
    use oxc::{
        allocator::Allocator,
        ast::ast::{BindingPattern, Expression, Statement},
        parser::Parser,
        span::{GetSpan, SourceType},
    };
    let allocator = Allocator::default();
    let code = format!("(({pattern}) => 0)");
    let parsed = Parser::new(&allocator, &code, SourceType::ts()).parse();
    let invalid = || "this v-for pattern does not parse".to_owned();
    if !parsed.diagnostics.is_empty() {
        return Err(invalid());
    }
    let [Statement::ExpressionStatement(s)] = parsed.program.body.as_slice() else {
        return Err(invalid());
    };
    let Expression::ArrowFunctionExpression(arrow) = s.expression.without_parentheses() else {
        return Err(invalid());
    };
    let [param] = arrow.params.items.as_slice() else {
        return Err(invalid());
    };
    // The pattern's offset in `code`.
    let base = 2;
    fn walk(
        p: &BindingPattern,
        path: &str,
        defaults: &[(String, String, usize)],
        code: &str,
        base: usize,
        out: &mut Vec<Bound>,
    ) -> Result<(), String> {
        match p {
            BindingPattern::BindingIdentifier(id) => out.push(Bound {
                name: id.name.to_string(),
                path: path.to_owned(),
                defaults: defaults.to_vec(),
                rest: None,
            }),
            BindingPattern::AssignmentPattern(a) => {
                let span = a.right.span();
                let mut defaults = defaults.to_vec();
                defaults.push((
                    path.to_owned(),
                    code[span.start as usize..span.end as usize].to_owned(),
                    span.start as usize - base,
                ));
                walk(&a.left, path, &defaults, code, base, out)?;
            }
            BindingPattern::ObjectPattern(o) => {
                let mut keys = Vec::new();
                for prop in &o.properties {
                    let key = match prop.key.static_name() {
                        Some(key) if !prop.computed => key.to_string(),
                        _ => {
                            return Err("a computed key in a v-for pattern is not supported".into());
                        }
                    };
                    let step = if is_identifier(&key) {
                        format!("{path}.{key}")
                    } else {
                        format!("{path}[{}]", json(&key))
                    };
                    keys.push(key);
                    walk(&prop.value, &step, defaults, code, base, out)?;
                }
                if let Some(rest) = &o.rest {
                    let BindingPattern::BindingIdentifier(id) = &rest.argument else {
                        return Err("a v-for rest element is a name".into());
                    };
                    out.push(Bound {
                        name: id.name.to_string(),
                        path: path.to_owned(),
                        defaults: defaults.to_vec(),
                        rest: Some(Rest::Keys(keys)),
                    });
                }
            }
            BindingPattern::ArrayPattern(a) => {
                for (i, element) in a.elements.iter().enumerate() {
                    if let Some(element) = element {
                        walk(element, &format!("{path}[{i}]"), defaults, code, base, out)?;
                    }
                }
                if let Some(rest) = &a.rest {
                    let BindingPattern::BindingIdentifier(id) = &rest.argument else {
                        return Err("a v-for rest element is a name".into());
                    };
                    out.push(Bound {
                        name: id.name.to_string(),
                        path: path.to_owned(),
                        defaults: defaults.to_vec(),
                        rest: Some(Rest::From(a.elements.len())),
                    });
                }
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(&param.pattern, "", &[], &code, base, &mut out)?;
    Ok(out)
}

/// The names a slot's parameters declare (`row`, `{ item, index }`).
fn param_names(params: &str) -> Option<Vec<String>> {
    use oxc::{
        allocator::Allocator,
        ast::ast::{Expression, Statement},
        parser::Parser,
        span::SourceType,
    };
    let allocator = Allocator::default();
    let code = format!("(({params}) => 0)");
    let parsed = Parser::new(&allocator, &code, SourceType::ts()).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let [Statement::ExpressionStatement(s)] = parsed.program.body.as_slice() else {
        return None;
    };
    let Expression::ArrowFunctionExpression(arrow) = s.expression.without_parentheses() else {
        return None;
    };
    let mut names = Vec::new();
    for param in &arrow.params.items {
        for id in param.pattern.get_binding_identifiers() {
            names.push(id.name.to_string());
        }
    }
    if let Some(rest) = &arrow.params.rest {
        for id in rest.rest.argument.get_binding_identifiers() {
            names.push(id.name.to_string());
        }
    }
    Some(names)
}

pub(crate) fn is_identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// `todo-row` → `TodoRow`, `view` → `View`, `TodoRow` stays.
pub(crate) fn pascal(name: &str) -> String {
    name.split(['-', '_'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// `read-only` → `readOnly`.
/// A static `style="..."` as an NSH style object literal: each `name: value`
/// declaration a camelCase key, with a number (`12`, `12px`, `0.5`) as a
/// number of points and any other value (`red`, `50%`, `1px solid red`) as a
/// string. Whether NSH takes the key and value is the type checker's to say.
fn style_object(css: &str) -> Result<String, String> {
    let mut entries = Vec::new();
    for declaration in css.split(';').map(str::trim).filter(|d| !d.is_empty()) {
        let Some((name, value)) = declaration.split_once(':') else {
            return Err(format!(
                "`{declaration}` in the style string is not a `name: value` declaration"
            ));
        };
        let (name, value) = (name.trim(), value.trim());
        if name.starts_with("--") {
            return Err(format!(
                "the CSS variable `{name}` is not supported: NSH styles have no variables; bind a value with `:style`"
            ));
        }
        if value.ends_with("!important") {
            return Err("`!important` is not supported: NSH has no cascade for it to win".into());
        }
        if name.is_empty() || value.is_empty() {
            return Err(format!(
                "`{declaration}` in the style string is not a `name: value` declaration"
            ));
        }
        let number = value.strip_suffix("px").unwrap_or(value);
        let value = match number.parse::<f64>() {
            Ok(n) if n.is_finite() && !number.starts_with('+') => number.to_owned(),
            _ => json(value),
        };
        entries.push(format!("{}: {value}", camel(name)));
    }
    Ok(format!("{{ {} }}", entries.join(", ")))
}

pub(crate) fn camel(name: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in name.chars() {
        if c == '-' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// The prop of the listener of `event`, as the runtime's `__handler`:
/// `press` → `onPress`, `open-change` → `onOpenChange`,
/// `update:modelValue` → `onUpdateModelValue`.
fn handler_name(event: &str) -> String {
    let mut out = String::from("on");
    for part in event.split(['-', ':']).filter(|p| !p.is_empty()) {
        let mut c = part.chars();
        if let Some(first) = c.next() {
            out.push(first.to_ascii_uppercase());
            out.push_str(c.as_str());
        }
    }
    out
}

fn json(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// The source map of `out` to `source`.
fn source_map(source: &str, filename: &str, out: &Out) -> String {
    let mut builder = oxc_sourcemap::SourceMapBuilder::default();
    let id = builder.add_source_and_content(filename, source);
    let mut marks: Vec<(usize, usize)> = out
        .marks
        .iter()
        .filter_map(|m| Some((m.generated, m.source?)))
        .collect();
    marks.sort_by_key(|(g, _)| *g);
    marks.dedup_by_key(|(g, _)| *g);
    for (generated, original) in marks {
        let (line, column) = crate::line_column(&out.code, generated);
        let (src_line, src_column) = crate::line_column(source, original);
        builder.add_token(line, column, src_line, src_column, Some(id), None);
    }
    builder.into_sourcemap().to_json_string()
}

/// What NSH has instead of the HTML element `tag` (an `<input>` of `type`),
/// for a Vue template written for the browser. `None`: not an HTML element.
fn html_element(tag: &str, input_type: Option<&str>) -> Option<&'static str> {
    Some(match tag {
        "div" | "section" | "article" | "aside" | "header" | "footer" | "main" | "nav" | "form"
        | "ul" | "ol" | "li" | "table" | "thead" | "tbody" | "tr" | "td" | "th" | "fieldset" => {
            "use <View> (from \"nsh\"), with the text inside a <Text>"
        }
        "p" | "span" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "label" | "strong" | "b"
        | "em" | "i" | "small" | "code" | "pre" | "blockquote" | "legend" => {
            "use <Text> (from \"nsh\"); style it with classes such as `text-2xl font-semibold`"
        }
        "a" => "use <Link> (from \"nsh/base\"), or a <Button> for an action",
        "button" => "use <Button> (from \"nsh/base\"), whose event is @press",
        "textarea" => "use <Input multiline> (from \"nsh/base\")",
        "select" | "option" | "optgroup" => {
            "use <Select> (from \"nsh/base\"), which takes its options as :items=\"[{ value, title }]\""
        }
        "img" => "use <Image> (from \"nsh\")",
        "progress" | "meter" => "use <Progress> (from \"nsh/base\")",
        "br" | "hr" => {
            "lay out with <View> and gap or margin classes; a rule is a <View class=\"h-px bg-border\" />"
        }
        "input" => match input_type.unwrap_or("text") {
            "checkbox" => "use <Checkbox> (from \"nsh/base\")",
            "radio" => "use <RadioGroup> and <Radio> (from \"nsh/base\")",
            "range" => "use <Slider> (from \"nsh/base\")",
            "number" => "use <NumberInput> (from \"nsh/base\")",
            "date" | "datetime-local" | "time" => "use <DatePicker> (from \"nsh/base\")",
            _ => "use <Input> (from \"nsh/base\")",
        },
        "svg" | "g" | "path" | "circle" | "rect" | "line" | "polygon" | "polyline" => {
            "draw with <Canvas> (from \"nsh\")"
        }
        _ => return None,
    })
}

/// Whether `text` has one of `chars` outside brackets and strings.
fn has_top_level(text: &str, chars: &[char]) -> bool {
    let mut depth = 0i32;
    let mut quote = None;
    for c in text.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"' | '`') => quote = Some(c),
            (None, '{' | '[' | '(' | '<') => depth += 1,
            (None, '}' | ']' | ')' | '>') => depth -= 1,
            (None, c) if depth == 0 && chars.contains(&c) => return true,
            _ => {}
        }
    }
    false
}

/// The classes nsh/base's headless controls get for each part the element
/// gives none: a look in the app's theme tokens.
fn default_parts(tag: &str) -> Option<&'static [(&'static str, &'static str)]> {
    Some(match tag {
        "Slider" => &[
            ("trackClass", "h-6 justify-center"),
            ("indicatorClass", "h-1.5 rounded-full bg-muted"),
            ("rangeClass", "rounded-full bg-primary"),
            (
                "thumbClass",
                "size-4 rounded-full border border-primary bg-background",
            ),
        ],
        "Progress" => &[
            ("trackClass", "h-2 overflow-hidden rounded-full bg-muted"),
            ("indicatorClass", "h-full bg-primary"),
        ],
        // `class` only when the element has none: the label beside the box.
        "Checkbox" => &[
            ("class", "flex-row items-center gap-2"),
            (
                "indicatorClass",
                "size-4 rounded-sm border border-primary checked:bg-primary",
            ),
        ],
        "Switch" => &[
            ("class", "flex-row items-center gap-2"),
            (
                "trackClass",
                "h-5 w-9 justify-center rounded-full bg-muted px-0.5 checked:bg-primary",
            ),
            (
                "thumbClass",
                "size-4 rounded-full bg-background transition-transform checked:translate-x-4",
            ),
        ],
        _ => return None,
    })
}

/// Whether the element gives the prop `name` (camelCase), as written,
/// bound (`:name`, `v-bind:name`) or in kebab-case.
fn gives_prop(e: &Element, name: &str) -> bool {
    e.attrs.iter().any(|a| {
        let written = a
            .name
            .strip_prefix("v-bind:")
            .or_else(|| a.name.strip_prefix(':'))
            .unwrap_or(&a.name);
        written == name || camel(written) == name
    })
}

/// What `<Teleport to>` can name: `body`, or `#id`, a `<View id>`.
fn teleport_target(to: &str) -> bool {
    to == "body"
        || to.strip_prefix('#').is_some_and(|id| {
            !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// The names Vue's guide gives its transitions, with the NSH motions that
/// move as its CSS for them does: `enter`, then `leave`.
const NAMED_MOTIONS: &[(&str, &str, &str)] = &[
    ("fade", "fadeIn", "fadeOut"),
    // From and to 20px on the right, fading (the guide's `slide-fade`, and `list`).
    ("slide-fade", "fadeInRight", "fadeOutRight"),
    ("list", "fadeInRight", "fadeOutRight"),
    // In from below, out going up (the guide's `slide-up`).
    ("slide-up", "fadeInUp", "fadeOutUp"),
    ("slide-down", "fadeInDown", "fadeOutDown"),
    ("zoom", "zoomIn", "zoomOut"),
    ("scale", "zoomIn", "zoomOut"),
    ("pop", "popIn", "popOut"),
    ("bounce", "bounceIn", "zoomOut"),
];

fn named_motions(name: &str) -> Option<(&'static str, &'static str)> {
    NAMED_MOTIONS
        .iter()
        .find(|(n, ..)| *n == name.trim())
        .map(|(_, enter, leave)| (*enter, *leave))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(pascal("todo-row"), "TodoRow");
        assert_eq!(pascal("view"), "View");
        assert_eq!(pascal("TodoRow"), "TodoRow");
        assert_eq!(camel("read-only"), "readOnly");
        assert_eq!(handler_name("press"), "onPress");
        assert_eq!(handler_name("open-change"), "onOpenChange");
        assert_eq!(handler_name("update:modelValue"), "onUpdateModelValue");
    }

    #[test]
    fn for_expressions_split() {
        assert_eq!(split_for("item in items"), Some(("item", None, "items", 8)));
        assert_eq!(
            split_for("(item, i) of list.filter((x) => x in y)"),
            Some(("item", Some("i"), "list.filter((x) => x in y)", 13))
        );
        assert_eq!(split_for("items"), None);
    }
}
