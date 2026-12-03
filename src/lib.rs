//! nsh-vue's compiler: a Vue single-file component (`Counter.vue`) to the
//! TSX of one NSH component, which NSH's own JSX compiler then takes.
//!
//! - [`sfc`] splits the file into its `<template>` and `<script>` blocks.
//! - [`script`] reads `<script setup>`: what each top-level name is (a ref,
//!   maybe a ref, or a plain value, as Vue's compiler tells them apart),
//!   and its macros (`defineProps`, `defineEmits`, `defineModel`).
//! - [`template`] parses the template.
//! - [`codegen`] writes the component: the script's imports and types at
//!   the top of the module, its body in the component function, and the
//!   template as NSH JSX (`v-if` → `<If>`, `v-for` → `<Each>`, refs read as
//!   `.value`, `v-for` items as NSH's accessors), with a source map back
//!   to the `.vue` file.
//!
//! NSH components run once, as `<script setup>` does: the template's
//! expressions become NSH bindings, which run again when the refs they read
//! change. There is no virtual DOM and no Vue runtime; refs are NSH signals
//! (the `nsh-vue` module, `runtime/index.ts`).

mod codegen;
mod expr;
mod script;
mod sfc;
mod template;

/// A compiled component.
#[derive(Debug, Clone)]
pub struct Compiled {
    /// The component's TSX: an ES module whose default export is the
    /// component.
    pub code: String,
    /// The source map of `code` to the `.vue` file, as JSON.
    pub map: String,
}

/// A problem in a `.vue` file, at a byte offset of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub offset: usize,
    pub message: String,
}

impl Diagnostic {
    pub(crate) fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }
}

/// Compiles `source`, the `.vue` file named `filename` (as errors and the
/// source map name it).
pub fn compile(source: &str, filename: &str) -> Result<Compiled, Vec<Diagnostic>> {
    let sfc = sfc::parse(source)?;
    let name = component_name(filename);
    codegen::generate(source, filename, &name, &sfc)
}

/// The errors of `diagnostics` as `file:line:column: message` lines, the
/// columns counted in characters from 1.
pub fn render(source: &str, filename: &str, diagnostics: &[Diagnostic]) -> String {
    let mut out = String::new();
    for d in diagnostics {
        let (line, column) = line_column(source, d.offset);
        out.push_str(&format!(
            "{filename}:{}:{}: {}\n",
            line + 1,
            column + 1,
            d.message
        ));
    }
    out
}

/// The 0-based line and character column of the byte `offset` of `source`.
pub(crate) fn line_column(source: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(source.len());
    let before = &source[..offset];
    let line = before.bytes().filter(|b| *b == b'\n').count();
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |l| l.encode_utf16().count());
    (line as u32, column as u32)
}

/// The component's name: the file's stem in PascalCase (`todo-row.vue` is
/// `TodoRow`), which NSH's hot updates know it by.
fn component_name(filename: &str) -> String {
    let stem = std::path::Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Component");
    let name = codegen::pascal(stem);
    if name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$') {
        name
    } else {
        format!("Component{name}")
    }
}
