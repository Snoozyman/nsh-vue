//! `<script setup>` and `<script>`: what their top-level names are, and the
//! code they become.
//!
//! `<script setup>` is the component's body: its imports and types go to the
//! top of the module and the rest into the component function, with its
//! macros (`defineProps`, `defineEmits`, `defineModel`, `withDefaults`)
//! replaced by what they are at run time. Its top-level names are what the
//! template can read, each a [`Kind`] that says how the template reads it.
//! A plain `<script>` is the module's own code, kept as it is.

use std::collections::{BTreeSet, HashMap};

use oxc::{
    allocator::Allocator,
    ast::ast::{
        Argument, BindingPattern, Declaration, Expression, ImportDeclarationSpecifier,
        ModuleExportName, Statement, VariableDeclarationKind,
    },
    parser::Parser,
    span::{GetSpan, SourceType, Span},
};

use crate::{Diagnostic, sfc::Block};

/// How the template reads a top-level name of the script, as Vue's
/// compiler tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Made by `ref`, `computed`, `shallowRef`, `toRef` or `defineModel`:
    /// read as `name.value`.
    Ref,
    /// A `let`, or a `const` some other call returns: read as
    /// `__unref(name)`, which reads a ref and leaves anything else.
    MaybeRef,
    /// Anything else (a function, an import, a `reactive` object, a
    /// literal): read as it is.
    Plain,
}

/// A piece of generated code and the offset in the `.vue` file it comes
/// from (`None`: made by the compiler).
pub(crate) type Piece = (Option<usize>, String);

/// What a script block gives the component.
#[derive(Debug, Default)]
pub(crate) struct Script {
    /// Imports and types, for the top of the module.
    pub hoisted: Vec<Piece>,
    /// The rest: the component's body (`<script setup>`) or the module's
    /// code (`<script>`).
    pub body: Vec<Piece>,
    pub bindings: HashMap<String, Kind>,
    /// The module each imported name comes from, to tell NSH's controls
    /// from other components (`v-model`).
    pub imports: HashMap<String, String>,
    /// The props' type, from `defineProps<T>()`.
    pub props_type: Option<String>,
    /// The props' defaults, from `withDefaults(defineProps(), defaults)`.
    pub defaults: Option<String>,
    /// Its models, from `defineModel<T>("name")`: the prop and `T`.
    pub models: Vec<(String, Option<String>)>,
    /// Its events, from `defineEmits`.
    pub emits: Emits,
    /// The `nsh-vue` helpers the code calls.
    pub helpers: BTreeSet<&'static str>,
    /// The props `defineProps` declares, for telling them from the
    /// attributes a parent passes (`$attrs`); `None` without `defineProps`.
    pub props_shape: Option<Shape>,
    /// The object types the script declares (`interface Props`, `type Props
    /// = { … }`), to read the props of `defineProps<Props>()`.
    pub types: HashMap<String, Shape>,
    /// `defineOptions({ inheritAttrs: false })`.
    pub inherit_attrs: Option<bool>,
    /// It imports `useAttrs`.
    pub uses_attrs: bool,
    /// It imports `onUpdated`: the template's values tell when it shows a change.
    pub uses_updated: bool,
    /// The setup awaits at its top level: the component is async (`__asyncComponent`).
    pub is_async: bool,
    /// The refs `useTemplateRef("key")` makes, by key: `ref="key"` in the
    /// template fills the ref.
    pub template_refs: HashMap<String, String>,
    /// The names `const { title: heading } = defineProps()` gives props
    /// under another name, by name: the template reads `__props.title`.
    pub prop_aliases: HashMap<String, String>,
}

/// The keys of an object type as the script declares it: its own, and the
/// types it extends or intersects. `open`: it has keys nsh-vue cannot name
/// (an index signature, a mapped or imported type).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Shape {
    pub names: Vec<String>,
    pub refs: Vec<String>,
    pub open: bool,
}

impl Shape {
    /// Its keys, the types it refers to (in `types`) resolved; `None` when
    /// one of them cannot be named.
    pub(crate) fn resolve(&self, types: &HashMap<String, Shape>) -> Option<Vec<String>> {
        fn walk(
            shape: &Shape,
            types: &HashMap<String, Shape>,
            seen: &mut Vec<String>,
            out: &mut Vec<String>,
        ) -> Option<()> {
            if shape.open {
                return None;
            }
            out.extend(shape.names.iter().cloned());
            for name in &shape.refs {
                if seen.contains(name) {
                    continue;
                }
                seen.push(name.clone());
                walk(types.get(name)?, types, seen, out)?;
            }
            Some(())
        }
        let mut out = Vec::new();
        walk(self, types, &mut Vec::new(), &mut out)?;
        out.sort();
        out.dedup();
        Some(out)
    }

    fn of_type(t: &oxc::ast::ast::TSType) -> Shape {
        use oxc::ast::ast::TSType;
        let mut shape = Shape::default();
        match t {
            TSType::TSTypeLiteral(l) => shape.members(&l.members),
            TSType::TSTypeReference(r) => match (&r.type_name, &r.type_arguments) {
                (oxc::ast::ast::TSTypeName::IdentifierReference(id), None) => {
                    shape.refs.push(id.name.to_string())
                }
                _ => shape.open = true,
            },
            TSType::TSIntersectionType(i) => {
                for part in &i.types {
                    shape.merge(Shape::of_type(part));
                }
            }
            TSType::TSParenthesizedType(p) => shape = Shape::of_type(&p.type_annotation),
            _ => shape.open = true,
        }
        shape
    }

    fn of_interface(d: &oxc::ast::ast::TSInterfaceDeclaration) -> Shape {
        let mut shape = Shape::default();
        shape.members(&d.body.body);
        for heritage in &d.extends {
            match (&heritage.type_name, &heritage.type_arguments) {
                (oxc::ast::ast::TSTypeName::IdentifierReference(id), None) => {
                    shape.refs.push(id.name.to_string())
                }
                _ => shape.open = true,
            }
        }
        shape
    }

    fn members(&mut self, members: &[oxc::ast::ast::TSSignature]) {
        use oxc::ast::ast::TSSignature;
        for member in members {
            let key = match member {
                TSSignature::TSPropertySignature(p) if !p.computed => p.key.static_name(),
                TSSignature::TSMethodSignature(m) if !m.computed => m.key.static_name(),
                TSSignature::TSCallSignatureDeclaration(_)
                | TSSignature::TSConstructSignatureDeclaration(_) => continue,
                _ => None,
            };
            match key {
                Some(key) => self.names.push(key.to_string()),
                None => self.open = true,
            }
        }
    }

    fn merge(&mut self, other: Shape) {
        self.names.extend(other.names);
        self.refs.extend(other.refs);
        self.open |= other.open;
    }
}

/// The events a component declares with `defineEmits`, for the listener
/// props its parent may pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Emits {
    /// No `defineEmits`.
    #[default]
    None,
    /// Each event, with its arguments' tuple type when the declaration
    /// gives one (`change: [n: number]`, or `(e: "change", n: number): void`).
    Known(Vec<(String, Option<String>)>),
    /// A `defineEmits` whose events nsh-vue can't read (`defineEmits<Emits>()`).
    Unknown,
}

/// The functions whose result is a ref, by the name `nsh-vue` exports them.
const REF_FUNCTIONS: &[&str] = &[
    "ref",
    "shallowRef",
    "computed",
    "toRef",
    "customRef",
    "useTemplateRef",
    "useModel",
];

/// The functions whose result is a reactive object, read as it is.
const REACTIVE_FUNCTIONS: &[&str] = &["reactive", "shallowReactive", "readonly"];

/// Vue's module, which a `.vue` file may import from as it does in Vue:
/// its imports are `nsh-vue`'s.
const VUE: &str = "vue";
const PINIA: &str = "pinia";

/// What `"pinia"` gives in a .vue file: the runtime's stores, not Vue's.
const PINIA_EXPORTS: &[&str] = &["StoreApi", "StoreDefinition", "defineStore", "storeToRefs"];
const VUE_ROUTER: &str = "vue-router";

/// What `"vue-router"` gives in a .vue file: nsh-vue's router, on NSH's navigation stack.
const ROUTER_EXPORTS: &[&str] = &[
    "RouteLocation",
    "RouteLocationNormalizedLoaded",
    "RouteLocationRaw",
    "RouteRecordRaw",
    "Router",
    "RouterLink",
    "RouterView",
    "createRouter",
    "useRoute",
    "useRouter",
];
pub(crate) const RUNTIME: &str = "nsh-vue";
/// The runtime's stores (`runtime/pinia.ts`), what `"pinia"` reads.
pub(crate) const RUNTIME_PINIA: &str = "nsh-vue/pinia";
/// The runtime's router (`runtime/router.ts`), what `"vue-router"` reads.
pub(crate) const RUNTIME_ROUTER: &str = "nsh-vue/router";

/// What `nsh-vue` (`runtime/index.ts`) exports to apps: what an import
/// from `"vue"` can name. A test keeps it the runtime's.
pub(crate) const RUNTIME_EXPORTS: &[&str] = &[
    "DeepReadonly",
    "ComputedRef",
    "InjectionKey",
    "MaybeRefOrGetter",
    "OnCleanup",
    "Ref",
    "RouteLocation",
    "RouteLocationNormalizedLoaded",
    "RouteLocationRaw",
    "RouteRecordRaw",
    "Router",
    "RouterLink",
    "RouterView",
    "Slots",
    "WatchOptions",
    "WatchStopHandle",
    "AsyncComponentOptions",
    "Component",
    "MaybeRef",
    "PropType",
    "Reactive",
    "ShallowRef",
    "ShallowUnwrapRef",
    "ToRefs",
    "UnwrapRef",
    "WatchCallback",
    "WatchEffectOptions",
    "WatchHandle",
    "WatchSource",
    "WritableComputedRef",
    "EffectScope",
    "StoreApi",
    "StoreDefinition",
    "computed",
    "customRef",
    "defineAsyncComponent",
    "createRouter",
    "defineStore",
    "effectScope",
    "getCurrentScope",
    "hasInjectionContext",
    "inject",
    "isProxy",
    "isReactive",
    "isReadonly",
    "isShallow",
    "isRef",
    "markRaw",
    "nextTick",
    "onActivated",
    "onBeforeMount",
    "onBeforeUnmount",
    "onBeforeUpdate",
    "onDeactivated",
    "onErrorCaptured",
    "onMounted",
    "onScopeDispose",
    "onUnmounted",
    "onUpdated",
    "onWatcherCleanup",
    "provide",
    "proxyRefs",
    "reactive",
    "readonly",
    "ref",
    "shallowReactive",
    "shallowReadonly",
    "shallowRef",
    "storeToRefs",
    "toRaw",
    "toRef",
    "toRefs",
    "toValue",
    "triggerRef",
    "unref",
    "useAttrs",
    "useId",
    "useModel",
    "useRoute",
    "useRouter",
    "useSlots",
    "useTemplateRef",
    "watch",
    "watchEffect",
    "watchPostEffect",
    "watchSyncEffect",
];

/// Why a name of Vue's that nsh-vue does not have is not needed, where
/// there is a way without it.
fn missing_hint(name: &str) -> &'static str {
    match name {
        "h" | "defineComponent" | "createApp" => {
            ": write the component as a .vue file, and the app as App.vue"
        }
        "resolveComponent" | "resolveDynamicComponent" => {
            ": import the component, or name it in `<component :is>` in the template"
        }
        "Transition" | "TransitionGroup" | "KeepAlive" | "Teleport" => {
            ": write it as a tag in the template, which knows it without an import"
        }
        "getCurrentInstance" => {
            ": an nsh-vue component has no instance; read its props, `useAttrs()`, `useSlots()` or `inject()`"
        }
        "onRenderTracked" | "onRenderTriggered" => {
            ": NSH does not render a component as a whole; follow the values with `watch` or `watchEffect`"
        }
        "onServerPrefetch"
        | "createSSRApp"
        | "useSSRContext"
        | "hydrateOnIdle"
        | "hydrateOnVisible"
        | "hydrateOnMediaQuery"
        | "hydrateOnInteraction" => {
            ": an NSH app renders on the device, with no server render to hydrate"
        }
        "useCssModule" | "useCssVars" => ": there is no <style>; use classes and `:style`",
        "defineCustomElement" | "useHost" | "useShadowRoot" => {
            ": NSH has no custom elements or shadow DOM; write a .vue component"
        }
        "effect" | "stop" | "ReactiveEffect" | "getCurrentWatcher" => {
            ": use `watchEffect`, whose handle stops, pauses and resumes it"
        }
        _ => "",
    }
}

/// Why a name of vue-router's that nsh-vue does not have is not needed.
fn router_hint(name: &str) -> &'static str {
    match name {
        "createWebHistory" | "createWebHashHistory" | "createMemoryHistory" => {
            ": its history is NSH's navigation stack, so `createRouter` takes no `history`"
        }
        "onBeforeRouteLeave" | "onBeforeRouteUpdate" => {
            ": a native back swipe can't be stopped by a guard; a param change is a new page"
        }
        _ => ": it has `createRouter`, `useRouter`, `useRoute`, `<RouterView>` and `<RouterLink>`",
    }
}

/// Reads the script `block` of `source`: `<script setup>` when `setup`.
/// `back`: where the compiled file is not beside the `.vue` file (an
/// `outDir`), the way from it to the `.vue` file's directory (`../../`),
/// which relative imports of other files then go through.
/// `vue_dir`: the way from the compiled file to the compiled `.vue` files,
/// when they are not beside it (the app's entry, with an `outDir`).
pub(crate) fn read(
    source: &str,
    block: &Block,
    setup: bool,
    back: Option<&str>,
    vue_dir: Option<&str>,
) -> Result<Script, Vec<Diagnostic>> {
    let base = block.start;
    let content = block.content(source);
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, content, SourceType::ts()).parse();
    if !parsed.diagnostics.is_empty() {
        return Err(parsed
            .diagnostics
            .iter()
            .map(|e| {
                let offset = e.labels.first().map_or(0, |l| l.offset() as usize);
                Diagnostic::new(base + offset, e.message.to_string())
            })
            .collect());
    }
    let mut reader = Reader {
        content,
        base,
        setup,
        back,
        vue_dir,
        script: Script::default(),
        ref_functions: BTreeSet::new(),
        reactive_functions: BTreeSet::new(),
        template_ref_function: None,
        destructured: Vec::new(),
        edits: Vec::new(),
        errors: Vec::new(),
    };
    for statement in &parsed.program.body {
        reader.statement(statement);
    }
    let mut dynamic = DynamicImports::default();
    oxc::ast_visit::Visit::visit_program(&mut dynamic, &parsed.program);
    for (span, spec) in dynamic.sources {
        reader.dynamic_import(span, &spec);
    }
    if !reader.destructured.is_empty() {
        reader.props_reads(&parsed.program);
    }
    if setup {
        // An `await` of the setup itself: the component is async, and the
        // code after each `await` gets the setup's frame back
        // (`__resume(await __settle(x), __f)`), as Vue's `withAsyncContext`
        // does: a rejection too, for the `catch` around it.
        let mut top = TopAwaits::default();
        for statement in &parsed.program.body {
            oxc::ast_visit::Visit::visit_statement(&mut top, statement);
        }
        for span in top.for_awaits {
            reader.error(span, "`for await` at the top of <script setup> is not supported: await each value in a `for` loop, or move the loop into an async function");
        }
        for (span, argument) in &top.awaits {
            reader.edits.push((
                Span::new(span.start, span.start),
                Some("__resume(".to_owned()),
            ));
            reader.edits.push((
                Span::new(argument.start, argument.start),
                Some("__settle(".to_owned()),
            ));
            // The argument ends where the `await` does.
            reader
                .edits
                .push((Span::new(span.end, span.end), Some("), __f)".to_owned())));
        }
        if !top.awaits.is_empty() {
            reader.script.is_async = true;
            reader.script.helpers.insert("__resume");
            reader.script.helpers.insert("__settle");
        }
    }
    if !reader.errors.is_empty() {
        return Err(reader.errors);
    }
    reader.finish();
    Ok(reader.script)
}

/// The `import("…")`s of a program whose source is a string.
#[derive(Default)]
struct DynamicImports {
    /// Each source's span and text.
    sources: Vec<(Span, String)>,
}

impl<'a> oxc::ast_visit::Visit<'a> for DynamicImports {
    fn visit_import_expression(&mut self, it: &oxc::ast::ast::ImportExpression<'a>) {
        if let Expression::StringLiteral(s) = &it.source {
            self.sources.push((s.span, s.value.to_string()));
        }
        oxc::ast_visit::walk::walk_import_expression(self, it);
    }
}

/// The `await`s of a `<script setup>` itself, outside the functions in it:
/// the setup is async. `for await` there is listed apart.
#[derive(Default)]
struct TopAwaits {
    /// Each `await` and its argument.
    awaits: Vec<(Span, Span)>,
    for_awaits: Vec<Span>,
}

impl<'a> oxc::ast_visit::Visit<'a> for TopAwaits {
    fn visit_await_expression(&mut self, it: &oxc::ast::ast::AwaitExpression<'a>) {
        self.awaits
            .push((it.span, oxc::span::GetSpan::span(&it.argument)));
        oxc::ast_visit::walk::walk_await_expression(self, it);
    }

    fn visit_for_of_statement(&mut self, it: &oxc::ast::ast::ForOfStatement<'a>) {
        if it.r#await {
            self.for_awaits.push(it.span);
        }
        oxc::ast_visit::walk::walk_for_of_statement(self, it);
    }

    // What a function awaits is its own.
    fn visit_function(&mut self, _: &oxc::ast::ast::Function<'a>, _: oxc::semantic::ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &oxc::ast::ast::ArrowFunctionExpression<'a>) {}
}

struct Reader<'s> {
    content: &'s str,
    base: usize,
    setup: bool,
    back: Option<&'s str>,
    /// Where the compiled `.vue` files are, when not beside this one.
    vue_dir: Option<&'s str>,
    script: Script,
    /// The local names of `nsh-vue`'s functions that make refs.
    ref_functions: BTreeSet<String>,
    /// The local names of `nsh-vue`'s `reactive`.
    reactive_functions: BTreeSet<String>,
    /// The local name of `useTemplateRef`, when the script imports it.
    template_ref_function: Option<String>,
    /// Replacements in the content, by span: `None` moves the code to the
    /// top of the module.
    edits: Vec<(Span, Option<String>)>,
    /// The names `const { title } = defineProps()` takes apart: each name's
    /// span and the prop it reads.
    destructured: Vec<(Span, String)>,
    errors: Vec<Diagnostic>,
}

impl Reader<'_> {
    fn text(&self, span: Span) -> &str {
        &self.content[span.start as usize..span.end as usize]
    }

    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.errors
            .push(Diagnostic::new(self.base + span.start as usize, message));
    }

    fn hoist(&mut self, span: Span) {
        self.edits.push((span, None));
    }

    /// Points `source`, a relative import of a file other than a `.vue`
    /// file, through [`Reader::back`] when the compiled file is elsewhere.
    fn relocate(&mut self, source: &oxc::ast::ast::StringLiteral) {
        let spec = source.value.as_str();
        if let Some(back) = self.back
            && (spec.starts_with("./") || spec.starts_with("../"))
            && !spec.ends_with(".vue")
        {
            self.edits
                .push((source.span, Some(format!("{:?}", relocate(back, spec)))));
        }
    }

    /// Where `./Row.vue` (`stem` `./Row`) compiles to: `./Row.tsx`, which NSH
    /// resolves without the extension. (In an `outDir`, it is there too: the
    /// directory mirrors the app's.)
    fn vue_path(&self, stem: &str) -> String {
        match self.vue_dir {
            Some(dir) => relocate(dir, stem),
            None => stem.to_owned(),
        }
    }

    /// `import("./Chart.vue")` (`defineAsyncComponent`'s loader), and a
    /// dynamic import of another relative file, as a static import is.
    fn dynamic_import(&mut self, span: Span, spec: &str) {
        let path = if let Some(stem) = spec.strip_suffix(".vue")
            && spec.starts_with('.')
        {
            self.vue_path(stem)
        } else if let Some(back) = self.back
            && (spec.starts_with("./") || spec.starts_with("../"))
        {
            relocate(back, spec)
        } else {
            return;
        };
        self.edits.push((span, Some(format!("{path:?}"))));
    }

    fn statement(&mut self, statement: &Statement) {
        match statement {
            Statement::ExportAllDeclaration(e) => self.relocate(&e.source),
            Statement::ExportFromDeclaration(e) => self.relocate(&e.source),
            _ => {}
        }
        match statement {
            Statement::ImportDeclaration(import) => {
                let source = import.source.value.as_str();
                let ours = source == VUE || source == PINIA || source == VUE_ROUTER;
                let module = match source {
                    PINIA => RUNTIME_PINIA,
                    VUE_ROUTER => RUNTIME_ROUTER,
                    _ => RUNTIME,
                };
                let from = if ours { module } else { source };
                if ours {
                    // `from "vue"` reads `nsh-vue`'s exports, `"pinia"` and
                    // `"vue-router"` its modules of them.
                    self.edits
                        .push((import.source.span, Some(format!("{module:?}"))));
                } else if let Some(stem) = source.strip_suffix(".vue")
                    && source.starts_with('.')
                {
                    let path = self.vue_path(stem);
                    self.edits
                        .push((import.source.span, Some(format!("{path:?}"))));
                } else {
                    self.relocate(&import.source);
                }
                for specifier in import.specifiers.iter().flatten() {
                    let local = specifier.local().name.to_string();
                    if let ImportDeclarationSpecifier::ImportSpecifier(s) = specifier
                        && [RUNTIME, RUNTIME_PINIA, RUNTIME_ROUTER].contains(&from)
                        && let ModuleExportName::IdentifierName(imported) = &s.imported
                    {
                        let name = imported.name.as_str();
                        if source == PINIA && !PINIA_EXPORTS.contains(&name) {
                            self.error(
                                s.span,
                                format!(
                                    "`{name}` is Pinia's, and nsh-vue does not have it: nsh-vue's stores need no plugin; it has `defineStore` and `storeToRefs`"
                                ),
                            );
                        } else if source == VUE_ROUTER && !ROUTER_EXPORTS.contains(&name) {
                            self.error(
                                s.span,
                                format!(
                                    "`{name}` is vue-router's, and nsh-vue does not have it{}",
                                    router_hint(name)
                                ),
                            );
                        } else if source == VUE && PINIA_EXPORTS.contains(&name) {
                            self.error(
                                s.span,
                                format!("`{name}` is Pinia's: import it from \"pinia\""),
                            );
                        } else if source == VUE && ROUTER_EXPORTS.contains(&name) {
                            self.error(
                                s.span,
                                format!("`{name}` is vue-router's: import it from \"vue-router\""),
                            );
                        } else if !RUNTIME_EXPORTS.contains(&name) {
                            self.error(
                                s.span,
                                format!(
                                    "`{name}` is Vue's, and nsh-vue does not have it{}",
                                    missing_hint(name)
                                ),
                            );
                        }
                        if name == "useAttrs" {
                            self.script.uses_attrs = true;
                        }
                        if name == "onUpdated" || name == "onBeforeUpdate" {
                            self.script.uses_updated = true;
                        }
                        if name == "useTemplateRef" {
                            self.template_ref_function = Some(local.clone());
                        }
                        if REF_FUNCTIONS.contains(&imported.name.as_str()) {
                            self.ref_functions.insert(local.clone());
                        } else if REACTIVE_FUNCTIONS.contains(&imported.name.as_str()) {
                            self.reactive_functions.insert(local.clone());
                        }
                    }
                    // A type (`import type { X }`, `import { type X }`) names no
                    // value: no tag, no `<component :is>` name.
                    let type_only = import.import_kind.is_type()
                        || matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type());
                    if !type_only {
                        self.script.imports.insert(local.clone(), from.to_owned());
                        self.script.bindings.insert(local, Kind::Plain);
                    }
                }
                self.hoist(import.span);
            }
            Statement::TSTypeAliasDeclaration(d) => {
                self.declare_type(d.id.name.as_str(), Shape::of_type(&d.type_annotation));
                if self.setup {
                    self.hoist(d.span);
                }
            }
            Statement::TSInterfaceDeclaration(d) => {
                self.declare_type(d.id.name.as_str(), Shape::of_interface(d));
                if self.setup {
                    self.hoist(d.span);
                }
            }
            _ => {}
        }
        // An exported type is the script's too.
        let exported = match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            _ => None,
        };
        match exported {
            Some(Declaration::TSTypeAliasDeclaration(d)) => {
                self.declare_type(d.id.name.as_str(), Shape::of_type(&d.type_annotation))
            }
            Some(Declaration::TSInterfaceDeclaration(d)) => {
                self.declare_type(d.id.name.as_str(), Shape::of_interface(d))
            }
            _ => {}
        }
        match statement {
            Statement::ImportDeclaration(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_) => {}
            Statement::ExportDeclaration(export) if self.setup => match &export.declaration {
                Declaration::TSTypeAliasDeclaration(_) | Declaration::TSInterfaceDeclaration(_) => {
                    self.hoist(export.span)
                }
                _ => self.error(
                    export.span,
                    "<script setup> cannot export: it is the component's body (export from a <script> block)",
                ),
            },
            Statement::ExportDefaultDeclaration(export) => self.error(
                export.span,
                "the component is the file's default export: export other things by name from a <script> block",
            ),
            Statement::ExportNamedDeclaration(export) if self.setup => {
                if export.export_kind.is_value() {
                    self.error(export.span, "<script setup> cannot export: it is the component's body");
                } else {
                    self.hoist(export.span);
                }
            }
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(v) = &export.declaration {
                    self.variables(v);
                }
            }
            Statement::VariableDeclaration(v) => self.variables(v),
            Statement::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    self.script.bindings.insert(id.name.to_string(), Kind::Plain);
                }
            }
            Statement::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    self.script.bindings.insert(id.name.to_string(), Kind::Plain);
                }
            }
            Statement::TSEnumDeclaration(e) => {
                self.script
                    .bindings
                    .insert(e.id.name.to_string(), Kind::Plain);
            }
            Statement::ExpressionStatement(s) if self.setup => {
                if let Expression::CallExpression(call) = &s.expression
                    && let Some(name) = macro_name(&call.callee)
                {
                    match name {
                        // Props and emits need no name to exist: the props
                        // are the component's argument either way.
                        "defineProps" | "withDefaults" => {
                            self.props_type(call);
                            if name == "withDefaults" {
                                self.defaults(call);
                            }
                            self.edits.push((s.span, Some(String::new())));
                        }
                        "defineEmits" | "defineOptions" | "defineSlots" => {
                            if name == "defineEmits" {
                                self.emits(call);
                            }
                            if name == "defineOptions" {
                                self.options(call);
                            }
                            self.edits.push((s.span, Some(String::new())));
                        }
                        "defineExpose" => self.error(
                            call.span,
                            "defineExpose() is not supported: nsh-vue gives a parent no handle on a child component; pass props down and emit events up",
                        ),
                        "defineModel" => self.error(
                            call.span,
                            "give defineModel() a name: `const model = defineModel()`",
                        ),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn variables(&mut self, v: &oxc::ast::ast::VariableDeclaration) {
        let constant = matches!(v.kind, VariableDeclarationKind::Const);
        for declarator in &v.declarations {
            let macro_call = match &declarator.init {
                Some(Expression::CallExpression(call)) => {
                    macro_name(&call.callee).map(|name| (name, call))
                }
                _ => None,
            };
            if let Some((name, call)) = macro_call {
                if !self.setup {
                    self.error(call.span, format!("{name}() belongs in <script setup>"));
                    continue;
                }
                let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                    if let ("defineProps", BindingPattern::ObjectPattern(pattern)) =
                        (name, &declarator.id)
                    {
                        self.destructure_props(v, call, pattern);
                        continue;
                    }
                    self.error(
                        declarator.id.span(),
                        format!(
                            "do not take apart what {name}() returns: a component runs once, so the \
                             names would keep their first values. Name it (`const props = {name}()`) \
                             and read `props.title`, or `title` in the template"
                        ),
                    );
                    continue;
                };
                let (replacement, kind) = match name {
                    "defineProps" => {
                        self.props_type(call);
                        ("__props".to_owned(), Kind::Plain)
                    }
                    "withDefaults" => {
                        self.props_type(call);
                        self.defaults(call);
                        ("__props".to_owned(), Kind::Plain)
                    }
                    "defineEmits" => {
                        self.emits(call);
                        self.script.helpers.insert("__emits");
                        ("__emits(__props)".to_owned(), Kind::Plain)
                    }
                    "defineModel" => {
                        let (prop, options) = match call.arguments.first() {
                            Some(Argument::StringLiteral(s)) => (
                                s.value.to_string(),
                                call.arguments
                                    .get(1)
                                    .map(|a| self.text(a.span()).to_owned()),
                            ),
                            Some(other) => (
                                "modelValue".to_owned(),
                                Some(self.text(other.span()).to_owned()),
                            ),
                            None => ("modelValue".to_owned(), None),
                        };
                        let model_type = call
                            .type_arguments
                            .as_ref()
                            .and_then(|t| t.params.first())
                            .map(|t| self.text(t.span()).to_owned());
                        self.script.models.push((prop.clone(), model_type));
                        self.script.helpers.insert("__model");
                        let options = options.map_or(String::new(), |o| format!(", {o}"));
                        (format!("__model(__props, {prop:?}{options})"), Kind::Ref)
                    }
                    _ => {
                        self.error(call.span, format!("{name}() is a statement of its own"));
                        continue;
                    }
                };
                self.edits.push((call.span, Some(replacement)));
                self.script.bindings.insert(id.name.to_string(), kind);
                continue;
            }
            let kind = if !constant {
                Kind::MaybeRef
            } else {
                self.kind_of(declarator.init.as_ref())
            };
            match &declarator.id {
                BindingPattern::BindingIdentifier(id) => {
                    if constant && let Some(key) = self.template_ref_key(declarator.init.as_ref()) {
                        self.script.template_refs.insert(key, id.name.to_string());
                    }
                    self.script.bindings.insert(id.name.to_string(), kind);
                }
                pattern => {
                    // A name taken apart from a value may be a ref.
                    for id in pattern.get_binding_identifiers() {
                        self.script
                            .bindings
                            .insert(id.name.to_string(), Kind::MaybeRef);
                    }
                }
            }
        }
    }

    /// `const { title, size = 1, label: text } = defineProps()`, as Vue 3.5
    /// reads it: each name reads its prop where it is used (`__props.title`,
    /// [`Reader::props_reads`]), so it follows the prop; a default is the
    /// prop's default, as `withDefaults` gives it.
    fn destructure_props(
        &mut self,
        v: &oxc::ast::ast::VariableDeclaration,
        call: &oxc::ast::ast::CallExpression,
        pattern: &oxc::ast::ast::ObjectPattern,
    ) {
        if v.declarations.len() != 1 {
            return self.error(v.span, "declare `const { … } = defineProps()` on its own");
        }
        if let Some(rest) = &pattern.rest {
            return self.error(
                rest.span,
                "a rest of the props is not supported: it would keep their first values; read `$attrs`, or name the props (`const props = defineProps()`)",
            );
        }
        self.props_type(call);
        let mut defaults = Vec::new();
        for property in &pattern.properties {
            let Some(key) = property.key.static_name().filter(|_| !property.computed) else {
                self.error(
                    property.key.span(),
                    "name the prop: a computed key is not supported",
                );
                continue;
            };
            let (id, default) = match &property.value {
                BindingPattern::BindingIdentifier(id) => (id, None),
                BindingPattern::AssignmentPattern(a) => {
                    match &a.left {
                        BindingPattern::BindingIdentifier(id) => {
                            (id, Some(self.text(a.right.span()).to_owned()))
                        }
                        other => {
                            self.error(other.span(), "take a prop apart one level only: `const { title } = defineProps()`");
                            continue;
                        }
                    }
                }
                other => {
                    self.error(
                        other.span(),
                        "take a prop apart one level only: `const { title } = defineProps()`",
                    );
                    continue;
                }
            };
            let key = key.to_string();
            if let Some(default) = default {
                defaults.push(format!("{}: {default}", json_key(&key)));
            }
            if id.name.as_str() != key {
                self.script
                    .prop_aliases
                    .insert(id.name.to_string(), key.clone());
            }
            self.destructured.push((id.span, key));
        }
        if !defaults.is_empty() {
            self.script.helpers.insert("__defaults");
            self.script.defaults = Some(format!("{{ {} }}", defaults.join(", ")));
        }
        self.edits.push((v.span, Some(String::new())));
    }

    /// The names taken apart from `defineProps()` read their props where
    /// they are used: `title` is `__props.title`.
    fn props_reads(&mut self, program: &oxc::ast::ast::Program) {
        let semantic = oxc::semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        let scoping = semantic.scoping();
        let nodes = semantic.nodes();
        for symbol in scoping.symbol_ids() {
            let span = scoping.symbol_span(symbol);
            let Some((_, key)) = self.destructured.iter().find(|(s, _)| *s == span).cloned() else {
                continue;
            };
            let name = scoping.symbol_name(symbol).to_owned();
            let read = if is_identifier(&key) {
                format!("__props.{key}")
            } else {
                format!("__props[{}]", json_key(&key))
            };
            for &id in scoping.get_resolved_reference_ids(symbol) {
                let reference = scoping.get_reference(id);
                if !reference.is_value() {
                    continue;
                }
                let node = reference.node_id();
                let span = nodes.get_node(node).span();
                if reference.is_write() {
                    self.error(
                        span,
                        format!(
                            "`{name}` is a prop: props are the parent's, emit a change instead"
                        ),
                    );
                    continue;
                }
                // Code the compiler moves as text (a macro's arguments, the
                // props' defaults) is past reading the props by name.
                if self
                    .edits
                    .iter()
                    .any(|(s, r)| r.is_some() && s.start <= span.start && span.end <= s.end)
                {
                    self.error(span, format!("`{name}` cannot be read here: a macro's arguments and the props' defaults run before the props are taken apart; write the value"));
                    continue;
                }
                match nodes.parent_kind(node) {
                    oxc::ast::AstKind::ObjectProperty(p) if p.shorthand => {
                        self.edits.push((span, Some(format!("{name}: {read}"))));
                    }
                    oxc::ast::AstKind::CallExpression(c)
                        if matches!(&c.callee, Expression::Identifier(f) if f.name == "watch")
                            && c.arguments.first().is_some_and(|a| a.span() == span) =>
                    {
                        self.error(span, format!("`{name}` is a prop's value now, which watch() cannot follow: watch a getter, `() => {name}`"));
                    }
                    _ => self.edits.push((span, Some(read.clone()))),
                }
            }
        }
    }

    /// The key of `useTemplateRef("key")`, when `init` is that call.
    fn template_ref_key(&self, init: Option<&Expression>) -> Option<String> {
        let Expression::CallExpression(call) = init?.without_parentheses() else {
            return None;
        };
        let Expression::Identifier(callee) = &call.callee else {
            return None;
        };
        if self.template_ref_function.as_deref() != Some(callee.name.as_str()) {
            return None;
        }
        match call.arguments.first() {
            Some(oxc::ast::ast::Argument::StringLiteral(s)) => Some(s.value.to_string()),
            _ => None,
        }
    }

    /// What a `const` initialized with `init` is.
    fn kind_of(&self, init: Option<&Expression>) -> Kind {
        let Some(init) = init else {
            return Kind::Plain;
        };
        match init.without_parentheses() {
            Expression::CallExpression(call) => match &call.callee {
                Expression::Identifier(callee)
                    if self.ref_functions.contains(callee.name.as_str()) =>
                {
                    Kind::Ref
                }
                // A reactive object is read as it is, as Vue reads one.
                Expression::Identifier(callee)
                    if self.reactive_functions.contains(callee.name.as_str()) =>
                {
                    Kind::Plain
                }
                // A call of anything else may return a ref (a composable).
                _ => Kind::MaybeRef,
            },
            Expression::AwaitExpression(_)
            | Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::ConditionalExpression(_)
            | Expression::LogicalExpression(_) => Kind::MaybeRef,
            Expression::TSAsExpression(e) => self.kind_of(Some(&e.expression)),
            Expression::TSSatisfiesExpression(e) => self.kind_of(Some(&e.expression)),
            Expression::TSNonNullExpression(e) => self.kind_of(Some(&e.expression)),
            _ => Kind::Plain,
        }
    }

    /// Records the events of `defineEmits`: its type literal's properties
    /// (`{ change: [n: number] }`) or call signatures (`{ (e: "change", n:
    /// number): void }`), or its array of names (`["change"]`).
    fn emits(&mut self, call: &oxc::ast::ast::CallExpression) {
        use oxc::ast::ast::{ArrayExpressionElement, TSLiteral, TSSignature, TSType};
        let mut events = Vec::new();
        let known = if let Some(t) = &call.type_arguments {
            match t.params.first() {
                Some(TSType::TSTypeLiteral(literal)) => {
                    literal.members.iter().all(|member| match member {
                        TSSignature::TSPropertySignature(p) => match p.key.static_name() {
                            Some(name) => {
                                let args = p
                                    .type_annotation
                                    .as_ref()
                                    .map(|a| self.text(a.type_annotation.span()).to_owned());
                                events.push((name.into_owned(), args));
                                true
                            }
                            None => false,
                        },
                        TSSignature::TSCallSignatureDeclaration(c) => {
                            let mut params = c.params.items.iter();
                            let event =
                                params
                                    .next()
                                    .and_then(|p| match p.type_annotation.as_deref() {
                                        Some(a) => match &a.type_annotation {
                                            TSType::TSLiteralType(l) => match &l.literal {
                                                TSLiteral::StringLiteral(s) => {
                                                    Some(s.value.to_string())
                                                }
                                                _ => None,
                                            },
                                            _ => None,
                                        },
                                        None => None,
                                    });
                            let Some(event) = event else { return false };
                            let args: Vec<&str> = params.map(|p| self.text(p.span)).collect();
                            events.push((event, Some(format!("[{}]", args.join(", ")))));
                            true
                        }
                        _ => false,
                    })
                }
                _ => false,
            }
        } else {
            match call.arguments.first() {
                Some(Argument::ArrayExpression(array)) => array.elements.iter().all(|e| match e {
                    ArrayExpressionElement::StringLiteral(s) => {
                        events.push((s.value.to_string(), None));
                        true
                    }
                    _ => false,
                }),
                Some(Argument::ObjectExpression(object)) => {
                    object.properties.iter().all(|p| {
                        match p.as_property().and_then(|p| p.key.static_name()) {
                            Some(name) => {
                                events.push((name.into_owned(), None));
                                true
                            }
                            None => false,
                        }
                    })
                }
                _ => false,
            }
        };
        self.script.emits = if known {
            Emits::Known(events)
        } else {
            Emits::Unknown
        };
    }

    /// Records the props' type of `defineProps<T>()`, inside `withDefaults`
    /// too.
    fn props_type(&mut self, call: &oxc::ast::ast::CallExpression) {
        let call = match (macro_name(&call.callee), call.arguments.first()) {
            (Some("withDefaults"), Some(Argument::CallExpression(inner))) => inner,
            _ => call,
        };
        if let Some(t) = &call.type_arguments
            && let Some(first) = t.params.first()
        {
            self.script.props_type = Some(self.text(first.span()).to_owned());
            self.script.props_shape = Some(Shape::of_type(first));
            return;
        }
        // `defineProps(["title"])`, `defineProps({ title: String })`.
        let mut shape = Shape::default();
        match call.arguments.first() {
            None => {}
            Some(Argument::ArrayExpression(a)) => {
                for element in &a.elements {
                    match element {
                        oxc::ast::ast::ArrayExpressionElement::StringLiteral(s) => {
                            shape.names.push(s.value.to_string())
                        }
                        _ => shape.open = true,
                    }
                }
            }
            Some(Argument::ObjectExpression(o)) => {
                for property in &o.properties {
                    match property {
                        oxc::ast::ast::ObjectPropertyKind::ObjectProperty(p) if !p.computed => {
                            match p.key.static_name() {
                                Some(key) => shape.names.push(key.to_string()),
                                None => shape.open = true,
                            }
                        }
                        _ => shape.open = true,
                    }
                }
            }
            Some(_) => shape.open = true,
        }
        self.script.props_shape = Some(shape);
    }

    /// Records a type the script declares, by its name.
    fn declare_type(&mut self, name: &str, shape: Shape) {
        self.script.types.insert(name.to_owned(), shape);
    }

    /// Reads `defineOptions({ inheritAttrs: false })`; the other options have
    /// no meaning in NSH.
    fn options(&mut self, call: &oxc::ast::ast::CallExpression) {
        let Some(Argument::ObjectExpression(o)) = call.arguments.first() else {
            return;
        };
        for property in &o.properties {
            if let oxc::ast::ast::ObjectPropertyKind::ObjectProperty(p) = property
                && p.key.static_name().as_deref() == Some("inheritAttrs")
            {
                match &p.value {
                    Expression::BooleanLiteral(b) => self.script.inherit_attrs = Some(b.value),
                    other => self.error(
                        other.span(),
                        "inheritAttrs is `true` or `false`, written as it is",
                    ),
                }
            }
        }
    }

    /// Records the defaults of `withDefaults(defineProps(), defaults)`: the
    /// component gives its props them first thing, so the script and the
    /// template read the props with them alike.
    fn defaults(&mut self, call: &oxc::ast::ast::CallExpression) {
        let defaults = call
            .arguments
            .get(1)
            .map_or("{}".to_owned(), |a| self.text(a.span()).to_owned());
        self.script.helpers.insert("__defaults");
        self.script.defaults = Some(defaults);
    }

    /// Applies the edits: the hoisted code and the body, each piece with
    /// where it comes from.
    fn finish(&mut self) {
        let mut edits = std::mem::take(&mut self.edits);
        edits.sort_by_key(|(span, _)| (span.start, std::cmp::Reverse(span.end)));
        let mut pos = 0u32;
        let mut i = 0;
        while i < edits.len() {
            let (span, replacement) = edits[i].clone();
            if span.start < pos {
                // Inside a hoisted statement: applied with it.
                i += 1;
                continue;
            }
            self.body_piece(pos, span.start);
            match replacement {
                Some(text) => {
                    self.script
                        .body
                        .push((Some(self.base + span.start as usize), text));
                }
                None => {
                    // The hoisted statement, with the edits inside it.
                    let mut text = String::new();
                    let mut at = span.start;
                    let mut j = i + 1;
                    while j < edits.len() && edits[j].0.start < span.end {
                        let (inner, replacement) = &edits[j];
                        text.push_str(&self.content[at as usize..inner.start as usize]);
                        text.push_str(replacement.as_deref().unwrap_or_default());
                        at = inner.end;
                        j += 1;
                    }
                    text.push_str(&self.content[at as usize..span.end as usize]);
                    if !text.trim_end().ends_with(';') && !text.trim_end().ends_with('}') {
                        text.push(';');
                    }
                    self.script
                        .hoisted
                        .push((Some(self.base + span.start as usize), text));
                }
            }
            pos = span.end;
            i += 1;
        }
        self.body_piece(pos, self.content.len() as u32);
    }

    fn body_piece(&mut self, from: u32, to: u32) {
        if from < to {
            self.script.body.push((
                Some(self.base + from as usize),
                self.content[from as usize..to as usize].to_owned(),
            ));
        }
    }
}

use crate::codegen::is_identifier;

/// `key` as an object literal's key: as it is when it is a name, else quoted.
fn json_key(key: &str) -> String {
    if is_identifier(key) {
        key.to_owned()
    } else {
        serde_json::Value::String(key.to_owned()).to_string()
    }
}

/// `spec`, a relative import in a `.vue` file, as a file at the end of
/// `back` (`../../`) reaches it: `./probe` is `../../probe`, and the `..`
/// they make are walked (`../../screens/` and `../shared` is `../../shared`).
fn relocate(back: &str, spec: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in back.split('/').chain(spec.split('/')) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    let path = parts.join("/");
    if path.starts_with("..") {
        path
    } else {
        format!("./{path}")
    }
}

/// The compiler macro `callee` names, if any.
fn macro_name<'a>(callee: &'a Expression) -> Option<&'a str> {
    let Expression::Identifier(id) = callee else {
        return None;
    };
    let name = id.name.as_str();
    matches!(
        name,
        "defineProps"
            | "withDefaults"
            | "defineEmits"
            | "defineModel"
            | "defineOptions"
            | "defineExpose"
            | "defineSlots"
    )
    .then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_setup(code: &str) -> Result<Script, Vec<Diagnostic>> {
        let source = format!("<script setup lang=\"ts\">{code}</script>");
        let sfc = crate::sfc::parse(&source).unwrap();
        read(
            &source,
            sfc.script_setup.as_ref().unwrap(),
            true,
            None,
            None,
        )
    }

    fn body(script: &Script) -> String {
        script.body.iter().map(|(_, t)| t.as_str()).collect()
    }

    /// The names a runtime file exports to apps: not the `__` ones, which
    /// are the compiler's and the runtime's own.
    fn exports(source: &str) -> Vec<&str> {
        let mut exported: Vec<&str> = source
            .lines()
            .flat_map(|l| {
                let Some(rest) = l.strip_prefix("export ") else {
                    return Vec::new();
                };
                let rest = rest.strip_prefix("declare ").unwrap_or(rest);
                let rest = rest
                    .strip_prefix("type {")
                    .map_or(rest, |r| &rest[rest.len() - r.len() - 1..]);
                // `export { a, b as c };`, `export type { Component };`: the
                // names it exports, under their new names.
                let names: Vec<&str> = match rest.strip_prefix('{') {
                    Some(list) => list
                        .split('}')
                        .next()
                        .unwrap_or("")
                        .split(',')
                        .map(|n| n.rsplit(" as ").next().unwrap_or(n).trim())
                        .map(|n| n.strip_prefix("type ").unwrap_or(n))
                        .collect(),
                    None => {
                        let Some((_, rest)) = rest.split_once(' ') else {
                            return Vec::new();
                        };
                        rest.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                            .take(1)
                            .collect()
                    }
                };
                names
                    .into_iter()
                    .filter(|n| !n.is_empty() && !n.starts_with("__"))
                    .collect()
            })
            .collect();
        exported.sort_unstable();
        exported.dedup();
        exported
    }

    #[test]
    fn runtime_exports_are_the_runtime_s() {
        let pinia = exports(include_str!("../../runtime/pinia.ts"));
        let router = exports(include_str!("../../runtime/router.ts"));
        let mut all = exports(include_str!("../../runtime/core.ts"));
        all.extend(&pinia);
        all.extend(&router);
        all.sort_unstable();
        // `nsh-vue` is the three files.
        assert_eq!(
            include_str!("../../runtime/index.ts")
                .lines()
                .filter(|l| l.starts_with("export"))
                .collect::<Vec<_>>(),
            [
                "export * from \"./core\";",
                "export * from \"./pinia\";",
                "export * from \"./router\";"
            ]
        );
        let sorted = |names: &[&'static str]| {
            let mut names = names.to_vec();
            names.sort_unstable();
            names
        };
        assert_eq!(sorted(RUNTIME_EXPORTS), all);
        assert_eq!(sorted(PINIA_EXPORTS), pinia);
        assert_eq!(sorted(ROUTER_EXPORTS), router);
    }

    #[test]
    fn what_nsh_vue_does_not_have_is_an_error() {
        let errors =
            read_setup("\nimport { ref, onServerPrefetch, version, h, useAttrs, nextTick, provide, inject } from 'vue'\ndefineExpose({ a: 1 })\n")
                .unwrap_err();
        let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
        assert!(
            messages.contains(&"`version` is Vue's, and nsh-vue does not have it"),
            "{messages:?}"
        );
        assert!(
            messages.contains(&"`onServerPrefetch` is Vue's, and nsh-vue does not have it: an NSH app renders on the device, with no server render to hydrate"),
            "{messages:?}"
        );
        assert!(
            messages.contains(
                &"`h` is Vue's, and nsh-vue does not have it: write the component as a .vue file, and the app as App.vue"
            ),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("defineExpose() is not supported")),
            "{messages:?}"
        );
        assert_eq!(errors.len(), 4, "{messages:?}");
    }

    #[test]
    fn names_are_told_apart() {
        let s = read_setup(
            "import { ref, computed as c, reactive } from 'vue'\n\
             import Row from './Row.vue'\n\
             const count = ref(0)\n\
             const double = c(() => count.value * 2)\n\
             const state = reactive({ a: 1 })\n\
             const mouse = useMouse()\n\
             let total = 0\n\
             const label = 'hi'\n\
             function inc() { count.value++ }\n",
        )
        .unwrap();
        let kind = |n: &str| s.bindings[n];
        assert_eq!(kind("count"), Kind::Ref);
        assert_eq!(kind("double"), Kind::Ref);
        assert_eq!(kind("state"), Kind::Plain);
        assert_eq!(kind("mouse"), Kind::MaybeRef);
        assert_eq!(kind("total"), Kind::MaybeRef);
        assert_eq!(kind("label"), Kind::Plain);
        assert_eq!(kind("inc"), Kind::Plain);
        assert_eq!(kind("Row"), Kind::Plain);
        assert_eq!(s.imports["Row"], "./Row.vue");
        let hoisted: String = s.hoisted.iter().map(|(_, t)| t.as_str()).collect();
        assert!(hoisted.contains("from \"nsh-vue\""), "{hoisted}");
        assert!(!body(&s).contains("import"));
    }

    #[test]
    fn macros_become_their_run_time_values() {
        let s = read_setup(
            "interface Props { title: string; count?: number }\n\
             const props = withDefaults(defineProps<Props>(), { count: 1 })\n\
             const emit = defineEmits<{ change: [n: number] }>()\n\
             const open = defineModel<boolean>('open', { default: false })\n\
             defineOptions({ name: 'X' })\n",
        )
        .unwrap();
        let body = body(&s);
        assert!(body.contains("const props = __props"), "{body}");
        assert_eq!(s.defaults.as_deref(), Some("{ count: 1 }"));
        assert!(body.contains("const emit = __emits(__props)"));
        assert!(body.contains("const open = __model(__props, \"open\", { default: false })"));
        assert!(!body.contains("defineOptions"));
        assert_eq!(s.props_type.as_deref(), Some("Props"));
        assert_eq!(s.bindings["open"], Kind::Ref);
    }

    #[test]
    fn destructured_props_read_their_props_where_used() {
        let s = read_setup(
            "const { title, size = 2, 'aria-label': label } = defineProps<{ title: string; size?: number; 'aria-label'?: string }>()\nconst shout = computed(() => title.toUpperCase() + size)\nconst o = { title, label }\nfunction f(title: string) { return title }",
        )
        .unwrap();
        let body: String = s.body.iter().map(|(_, t)| t.as_str()).collect();
        assert!(!body.contains("defineProps"), "{body}");
        assert!(
            body.contains("computed(() => __props.title.toUpperCase() + __props.size)"),
            "{body}"
        );
        assert!(
            body.contains("{ title: __props.title, label: __props[\"aria-label\"] }"),
            "{body}"
        );
        // A name of its own, in a function, is that name.
        assert!(
            body.contains("function f(title: string) { return title }"),
            "{body}"
        );
        assert_eq!(s.defaults.as_deref(), Some("{ size: 2 }"));
        assert_eq!(s.prop_aliases["label"], "aria-label");
        assert!(!s.bindings.contains_key("title"));

        for (code, message) in [
            (
                "const { title } = defineProps()\ntitle = 'x'",
                "`title` is a prop",
            ),
            (
                "const { title } = defineProps()\nwatch(title, () => {})",
                "watch a getter",
            ),
            (
                "const { a, ...rest } = defineProps()",
                "a rest of the props",
            ),
            ("const { a: { b } } = defineProps()", "one level only"),
            (
                "const { size } = defineProps()\nconst open = defineModel(\"open\", { default: size })",
                "`size` cannot be read here",
            ),
            (
                "const { a, b = a } = defineProps()",
                "`a` cannot be read here",
            ),
        ] {
            let errors = read_setup(code).unwrap_err();
            assert!(
                errors[0].message.contains(message),
                "{code}: {}",
                errors[0].message
            );
        }
    }
}
