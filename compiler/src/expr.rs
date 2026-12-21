//! The template's expressions, rewritten to read what their names are.
//!
//! An expression is parsed and its free names (the ones it does not
//! declare, such as an arrow function's parameters) are rewritten by what
//! they name: a ref of the script is read as `name.value`, a name that may
//! be a ref as `__unref(name)`, a `v-for` item as `item()` (NSH's `Each`
//! hands rows accessors), a prop as `__props.name`. JavaScript's globals
//! stay. Everything else of the expression is kept as written.

use std::collections::{BTreeSet, HashMap};

use oxc::{
    allocator::Allocator,
    ast::{AstKind, ast::Statement},
    parser::Parser,
    semantic::SemanticBuilder,
    span::{GetSpan, SourceType},
};

use crate::{Diagnostic, script::Kind};

/// A name the template itself declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Local {
    /// A `v-for` item or index: an NSH accessor, read as `name()`.
    Accessor,
    /// A scoped slot's parameter, or a `v-for` item in its `:key`: as it is.
    Plain,
    /// A name a `v-for` item's pattern takes out of the item
    /// (`({ id }) in users`), read where it is used, so the row follows the
    /// item: `__item0().id`.
    Path(String),
    /// A name a `v-if` tests, in its branch: read through `<If>`'s accessor
    /// of its value (`__v1()`), so its type has no null or undefined. An
    /// assignment still goes to the name itself.
    Narrowed(String),
}

/// What the names of an expression can be.
pub(crate) struct Scope<'a> {
    pub bindings: &'a HashMap<String, Kind>,
    /// The template's own names, innermost last.
    pub locals: &'a [(String, Local)],
    /// The props the script takes apart under another name (`label` for
    /// `aria-label`), by name.
    pub props: &'a HashMap<String, String>,
}

impl Scope<'_> {
    fn local(&self, name: &str, write: bool) -> Option<Local> {
        self.locals
            .iter()
            .rev()
            .find(|(n, l)| n == name && !(write && matches!(l, Local::Narrowed(_))))
            .map(|(_, l)| l.clone())
    }
}

/// An expression rewritten.
#[derive(Debug, Default)]
pub(crate) struct Rewritten {
    pub code: String,
    /// Where the expression's own text starts: bytes into `code` (after a
    /// handler's `() => { `), and bytes into the expression (after the
    /// whitespace a value's trimming dropped).
    pub code_start: usize,
    pub expr_start: usize,
    /// (offset in `code` where a rewrite ends, how many bytes longer it
    /// made the code): `count` read as `count.value` is 6.
    pub shifts: Vec<(usize, isize)>,
    /// The `nsh-vue` helpers it calls.
    pub helpers: BTreeSet<&'static str>,
    /// It calls `$emit`.
    pub emits: bool,
    /// The slots it asks about with `$slots.name`, as their props
    /// (`children` for the default slot).
    pub slots: Vec<String>,
    /// It reads `$attrs`.
    pub attrs: bool,
}

/// What an expression is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A value (`:title`, `{{ }}`, `v-if`).
    Value,
    /// An event handler (`@press`): a function (`add`, `() => add(1)`,
    /// `store.add`) is the handler; statements (`count++`) become one that
    /// takes the event as `$event`.
    Handler,
}

/// The globals a template may read, as in Vue's templates (and `console`).
const GLOBALS: &[&str] = &[
    "Infinity",
    "undefined",
    "NaN",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "Math",
    "Number",
    "Date",
    "Array",
    "Object",
    "Boolean",
    "String",
    "RegExp",
    "Map",
    "Set",
    "JSON",
    "Intl",
    "BigInt",
    "console",
    "Error",
    "Symbol",
    "Promise",
];

/// Whether `expr` names `$event` (as a whole word).
fn uses_event(expr: &str) -> bool {
    expr.match_indices("$event").any(|(at, _)| {
        let after = expr[at + "$event".len()..].chars().next();
        let before = expr[..at].chars().next_back();
        !after.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$')
            && !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$')
    })
}

/// Rewrites `expr`, which starts at `offset` of the `.vue` file.
pub(crate) fn rewrite(
    expr: &str,
    offset: usize,
    scope: &Scope,
    mode: Mode,
) -> Result<Rewritten, Diagnostic> {
    if expr.trim().is_empty() {
        return Err(Diagnostic::new(offset, "an empty expression"));
    }
    let statements = mode == Mode::Handler && !is_function_value(expr);
    // A handler's statements start on the line of `=> {`, so its lines stay
    // the template's lines (errors map back by line).
    let (prefix, suffix) = if statements && uses_event(expr) {
        ("($event) => { ", "\n}")
    } else if statements {
        // No `$event` parameter where it is not read, so the handler fits
        // an event that passes none (`onPress: () => void`).
        ("() => { ", "\n}")
    } else {
        ("(", "\n)")
    };
    let wrapped = format!("{prefix}{expr}{suffix}");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &wrapped, SourceType::ts()).parse();
    if let Some(error) = parsed.diagnostics.first() {
        let at = error
            .labels
            .first()
            .map_or(prefix.len(), |l| l.offset() as usize);
        return Err(Diagnostic::new(
            offset + at.saturating_sub(prefix.len()).min(expr.len()),
            format!("in this expression: {}", error.message),
        ));
    }
    let program = &parsed.program;
    if !matches!(program.body.as_slice(), [Statement::ExpressionStatement(_)]) {
        return Err(Diagnostic::new(offset, "this is not one expression"));
    }
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scoping = semantic.scoping();
    let nodes = semantic.nodes();
    let mut out = Rewritten::default();
    // (start, end, replacement), in the wrapped text.
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for (name, references) in scoping.root_unresolved_references() {
        let name: &str = name;
        for &reference in references {
            let reference = scoping.get_reference(reference);
            // A type (`id as CommandId`, `ref<Item>()`) names no value: it
            // stays as written, for the script's imports and types to resolve.
            if !reference.is_value() {
                continue;
            }
            let node = reference.node_id();
            let span = nodes.get_node(node).span();
            let (start, end) = (span.start as usize, span.end as usize);
            let at = offset + start.saturating_sub(prefix.len());
            let write = reference.is_write();
            let replacement = match (scope.local(name, write), scope.bindings.get(name)) {
                (Some(Local::Accessor), _) => {
                    if write {
                        return Err(Diagnostic::new(
                            at,
                            format!("`{name}` is a v-for item: change the list instead"),
                        ));
                    }
                    Some(format!("{name}()"))
                }
                (Some(Local::Plain), _) => None,
                (Some(Local::Narrowed(read)), _) => Some(read),
                (Some(Local::Path(path)), _) => {
                    if write {
                        return Err(Diagnostic::new(
                            at,
                            format!("`{name}` is part of a v-for item: change the list instead"),
                        ));
                    }
                    Some(path)
                }
                (None, Some(Kind::Ref)) => Some(format!("{name}.value")),
                (None, Some(Kind::MaybeRef)) => {
                    if write {
                        return Err(Diagnostic::new(
                            at,
                            format!(
                                "`{name}` is assigned in the template: declare it with ref() so the view follows it"
                            ),
                        ));
                    }
                    out.helpers.insert("__unref");
                    Some(format!("__unref({name})"))
                }
                (None, Some(Kind::Plain)) => None,
                (None, None) => match name {
                    "$props" => Some("__props".to_owned()),
                    "$slots" => {
                        if let AstKind::StaticMemberExpression(m) = nodes.parent_kind(node) {
                            let name = m.property.name.as_str();
                            out.slots.push(if name == "default" {
                                "children".to_owned()
                            } else {
                                crate::codegen::camel(name)
                            });
                        }
                        out.helpers.insert("__slots");
                        Some("__slots(__props)".to_owned())
                    }
                    "$emit" => {
                        out.emits = true;
                        Some("__emit".to_owned())
                    }
                    "$attrs" => {
                        out.attrs = true;
                        Some("__attrs".to_owned())
                    }
                    "$event" => {
                        return Err(Diagnostic::new(
                            at,
                            "`$event` is the event of an event handler (`@press`)",
                        ));
                    }
                    _ if GLOBALS.contains(&name) => None,
                    // Vue's other instance properties: NSH components have no
                    // instance to read them from.
                    _ if name.starts_with('$') => {
                        let instead = match name {
                            "$refs" | "$el" => {
                                ": declare `const el = ref()` and write `ref=\"el\"` on the element"
                            }
                            _ => "",
                        };
                        return Err(Diagnostic::new(
                            at,
                            format!("`{name}` is not supported{instead}"),
                        ));
                    }
                    _ => {
                        if write {
                            return Err(Diagnostic::new(
                                at,
                                format!(
                                    "`{name}` is a prop: props are the parent's, emit a change instead"
                                ),
                            ));
                        }
                        Some(match scope.props.get(name) {
                            Some(key) if crate::codegen::is_identifier(key) => {
                                format!("__props.{key}")
                            }
                            Some(key) => {
                                format!("__props[{}]", serde_json::Value::String(key.clone()))
                            }
                            None => format!("__props.{name}"),
                        })
                    }
                },
            };
            let Some(replacement) = replacement else {
                continue;
            };
            let shorthand = matches!(
                nodes.parent_kind(node),
                AstKind::ObjectProperty(p) if p.shorthand
            );
            let replacement = if shorthand {
                format!("{name}: {replacement}")
            } else {
                replacement
            };
            edits.push((start, end, replacement));
        }
    }
    // Where each edit ends in the rewritten text, and by how much it is
    // longer than what it replaced: what a column after it is off by.
    edits.sort_by_key(|(start, ..)| *start);
    let mut grown = 0isize;
    let mut shifts: Vec<(usize, isize)> = Vec::new();
    for (start, end, replacement) in &edits {
        let delta = replacement.len() as isize - (end - start) as isize;
        grown += delta;
        shifts.push(((*end as isize + grown) as usize, delta));
    }
    let mut code = wrapped;
    for (start, end, replacement) in edits.iter().rev() {
        code.replace_range(*start..*end, replacement);
    }
    if statements {
        out.code = code;
        out.code_start = prefix.len();
        out.shifts = shifts;
    } else {
        // The parentheses go; the line break before the closing one stays
        // out of the way of a `//` comment in the expression.
        let inner = &code[1..code.len() - 2];
        let lead = 1 + inner.len() - inner.trim_start().len();
        out.code = inner.trim().to_owned();
        out.expr_start = expr.len() - expr.trim_start().len();
        out.shifts = shifts
            .into_iter()
            .map(|(at, delta)| (at.saturating_sub(lead), delta))
            .collect();
    }
    Ok(out)
}

/// Whether the handler `expr` is a function to call with the event: a name,
/// a member path (`store.add`), or a function expression.
fn is_function_value(expr: &str) -> bool {
    let trimmed = expr.trim();
    let path = !trimmed.is_empty()
        && trimmed.split('.').all(|part| {
            let part = part.trim();
            part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        });
    if path {
        return true;
    }
    let allocator = Allocator::default();
    let wrapped = format!("({trimmed})");
    let parsed = Parser::new(&allocator, &wrapped, SourceType::ts()).parse();
    parsed.diagnostics.is_empty()
        && matches!(
            parsed.program.body.as_slice(),
            [Statement::ExpressionStatement(s)] if matches!(
                s.expression.without_parentheses(),
                oxc::ast::ast::Expression::ArrowFunctionExpression(_)
                    | oxc::ast::ast::Expression::FunctionExpression(_)
            )
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(expr: &str, mode: Mode) -> String {
        let bindings = HashMap::from([
            ("count".to_owned(), Kind::Ref),
            ("mouse".to_owned(), Kind::MaybeRef),
            ("add".to_owned(), Kind::Plain),
            ("store".to_owned(), Kind::Plain),
        ]);
        let locals = [("todo".to_owned(), Local::Accessor)];
        let scope = Scope {
            bindings: &bindings,
            locals: &locals,
            props: &HashMap::new(),
        };
        rewrite(expr, 0, &scope, mode).unwrap().code
    }

    #[test]
    fn names_are_read_by_what_they_are() {
        assert_eq!(run("count * 2", Mode::Value), "count.value * 2");
        assert_eq!(run("mouse.x", Mode::Value), "__unref(mouse).x");
        assert_eq!(run("todo.title", Mode::Value), "todo().title");
        assert_eq!(run("title ?? 'x'", Mode::Value), "__props.title ?? 'x'");
        assert_eq!(
            run("Math.max(count, 1)", Mode::Value),
            "Math.max(count.value, 1)"
        );
        assert_eq!(
            run("{ count, on: true }", Mode::Value),
            "{ count: count.value, on: true }"
        );
        assert_eq!(
            run("items.map((i) => i + count)", Mode::Value),
            "__props.items.map((i) => i + count.value)"
        );
    }

    #[test]
    fn types_are_left_as_written() {
        assert_eq!(
            run("add(id as CommandId)", Mode::Value),
            "add(__props.id as CommandId)"
        );
        assert_eq!(
            run("(todo as Item<Row>).title", Mode::Value),
            "(todo() as Item<Row>).title"
        );
        assert_eq!(
            run("store.run(count satisfies Ids.One)", Mode::Handler),
            "() => { store.run(count.value satisfies Ids.One)\n}"
        );
    }

    #[test]
    fn handlers_are_functions() {
        assert_eq!(run("add", Mode::Handler), "add");
        assert_eq!(run("store.add", Mode::Handler), "store.add");
        assert_eq!(
            run("() => add(count)", Mode::Handler),
            "() => add(count.value)"
        );
        assert_eq!(run("count++", Mode::Handler), "() => { count.value++\n}");
        assert_eq!(
            run("count = $event.value", Mode::Handler),
            "($event) => { count.value = $event.value\n}"
        );
    }

    #[test]
    fn props_cannot_be_assigned() {
        let bindings = HashMap::new();
        let scope = Scope {
            bindings: &bindings,
            locals: &[],
            props: &HashMap::new(),
        };
        assert!(rewrite("title = 'x'", 0, &scope, Mode::Handler).is_err());
    }
}
