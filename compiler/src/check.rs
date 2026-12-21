//! `nsh-vue check`: NSH's type check of the compiled `.tsx` files, its
//! errors moved to the `.vue` files they come from.
//!
//! `nsh check` reports `Counter.tsx(12,5): error TS2322: …`. When
//! `Counter.tsx` is a file nsh-vue wrote, [`Errors::line`] compiles
//! `Counter.vue` again (the same input gives the same code) and asks where
//! that position comes from: `Counter.vue(8,14): error TS2322: …`. A
//! position in code the compiler made itself (the props type, the imports it
//! adds) has no place in the `.vue` file and keeps its `.tsx` one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::layout::Layout;

/// Moves the errors of one `nsh check` run, compiling each `.vue` file once.
pub struct Errors {
    root: PathBuf,
    layout: Layout,
    compiled: HashMap<PathBuf, Option<(String, crate::Compiled)>>,
}

impl Errors {
    /// For an app at `root`, where `nsh check` runs and names files from.
    /// Its compiled files are where its `nsh-vue.json` puts them.
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            layout: Layout::of_app(root).unwrap_or_else(|_| Layout::beside(root)),
            compiled: HashMap::new(),
        }
    }

    /// `line` of `nsh check`'s output, its position moved to the `.vue` file
    /// when it names one nsh-vue compiled.
    pub fn line(&mut self, line: &str) -> String {
        self.moved(line).unwrap_or_else(|| line.to_owned())
    }

    fn moved(&mut self, line: &str) -> Option<String> {
        // `path(line,column): message`, as TypeScript writes it.
        let open = line.find(".tsx(")? + ".tsx".len();
        let close = open + line[open..].find("):")?;
        let (row, column) = line[open + 1..close].split_once(',')?;
        let row: u32 = row.trim().parse().ok()?;
        let column: u32 = column.trim().parse().ok()?;
        let tsx = &line[..open];
        let path = self.root.join(tsx);
        let source = self.layout.source_of(&path);
        // The `.vue` file as the line names files: from where `nsh check` ran.
        let vue = source
            .strip_prefix(&self.root)
            .map_or_else(|_| source.clone(), Path::to_path_buf);
        let back = self.layout.back(&source);
        let entry = self
            .compiled
            .entry(path.clone())
            .or_insert_with(|| compile(&path, &source, back.as_deref(), &self.layout));
        let (source, compiled) = entry.as_ref()?;
        let (row, column) =
            compiled.original(source, row.checked_sub(1)?, column.checked_sub(1)?)?;
        Some(format!(
            "{}({},{}){}",
            vue.display(),
            row + 1,
            column + 1,
            &line[close + 1..]
        ))
    }
}

/// The `.vue` file `vue` of the generated `tsx` and its compiled code, when
/// that code is still what `tsx` holds (nsh-vue wrote it from this `.vue`
/// file, `back` the way from `tsx` to it).
fn compile(
    tsx: &Path,
    vue: &Path,
    back: Option<&str>,
    layout: &Layout,
) -> Option<(String, crate::Compiled)> {
    let written = std::fs::read_to_string(tsx).ok()?;
    if !written.starts_with(crate::HEADER) {
        return None;
    }
    let source = std::fs::read_to_string(vue).ok()?;
    let shown = vue.file_name()?.to_string_lossy().into_owned();
    let entry = layout.entry_dir(vue);
    let mut compiled = crate::compile_to(&source, &shown, None, back, entry.as_deref()).ok()?;
    compiled.code.push_str(layout.tail(vue));
    (compiled.code == written).then_some((source, compiled))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_errors_of_generated_files_only() {
        let dir = std::env::temp_dir().join(format!("nsh-vue-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let vue = "<script setup lang=\"ts\">\nimport { Text } from \"nsh\"\nconst n = 1\n</script>\n\n<template>\n  <Text>{{ n }}</Text>\n</template>\n";
        std::fs::write(dir.join("Count.vue"), vue).unwrap();
        let code = crate::compile(vue, "Count.vue").unwrap().code;
        std::fs::write(dir.join("Count.tsx"), &code).unwrap();
        std::fs::write(dir.join("App.tsx"), "mount()").unwrap();
        // `const n = 1`, line 3 of the .vue file.
        let at = code.lines().position(|l| l == "const n = 1").unwrap() + 1;
        let mut errors = Errors::new(&dir);
        assert_eq!(
            errors.line(&format!("Count.tsx({at},7): error TS1: no")),
            "Count.vue(3,7): error TS1: no"
        );
        // The props type is the compiler's: it stays where it is.
        let signature = code
            .lines()
            .position(|l| l.starts_with("export default"))
            .unwrap()
            + 1;
        let line = format!("Count.tsx({signature},30): error TS2: no");
        assert_eq!(errors.line(&line), line);
        // Hand-written files and other output pass through.
        assert_eq!(
            errors.line("App.tsx(1,1): error TS3: no"),
            "App.tsx(1,1): error TS3: no"
        );
        assert_eq!(
            errors.line("error type check failed"),
            "error type check failed"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
