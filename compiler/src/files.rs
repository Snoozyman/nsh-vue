//! Compiling an app's `.vue` files to `.tsx` files beside them
//! (`Counter.vue` → `Counter.tsx`), which NSH then builds as the app's own
//! TSX. Only files that start with [`crate::HEADER`] are ever overwritten
//! or removed, so a hand-written `Counter.tsx` is never lost.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The `.tsx` file a `.vue` file compiles to.
pub fn output_of(vue: &Path) -> PathBuf {
    vue.with_extension("tsx")
}

/// Whether `path` is a file nsh-vue wrote.
pub fn is_generated(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|s| s.starts_with(crate::HEADER))
}

/// What happened to one `.vue` file.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Its `.tsx` was written.
    Written(PathBuf),
    /// Its `.tsx` already had this content.
    Unchanged,
}

/// Compiles the `.vue` file at `vue` to its `.tsx`. Errors are
/// `file:line:column: message` lines, the file named by `shown`.
pub fn compile_file(
    vue: &Path,
    shown: &str,
    components: Option<&crate::Components>,
) -> Result<Outcome, String> {
    let source =
        std::fs::read_to_string(vue).map_err(|e| format!("{shown}: cannot read it: {e}\n"))?;
    let compiled = crate::compile_with(&source, shown, components)
        .map_err(|errors| crate::render(&source, shown, &errors))?;
    let out = output_of(vue);
    match std::fs::read_to_string(&out) {
        Ok(existing) if existing == compiled.code => return Ok(Outcome::Unchanged),
        Ok(existing) if !existing.starts_with(crate::HEADER) => {
            return Err(format!(
                "{shown}: {} exists and was not written by nsh-vue; rename one of them\n",
                out.display()
            ));
        }
        _ => {}
    }
    std::fs::write(&out, compiled.code)
        .map_err(|e| format!("{shown}: cannot write {}: {e}\n", out.display()))?;
    Ok(Outcome::Written(out))
}

/// The `.vue` files under `dir`, and the `.tsx` files nsh-vue wrote there
/// whose `.vue` file is gone. Hidden directories, `node_modules` and
/// `target` are skipped.
pub fn scan(dir: &Path) -> (Vec<(PathBuf, SystemTime)>, Vec<PathBuf>) {
    let mut vue = Vec::new();
    let mut orphans = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !(name.starts_with('.') || name == "node_modules" || name == "target") {
                    stack.push(path);
                }
            } else if name.ends_with(".vue") {
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                vue.push((path, modified));
            } else if name.ends_with(".tsx")
                && !path.with_extension("vue").exists()
                && is_generated(&path)
            {
                orphans.push(path);
            }
        }
    }
    vue.sort();
    orphans.sort();
    (vue, orphans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nsh-vue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const ROW: &str = "<script setup>\nimport { Text } from 'nsh'\n</script>\n<template><Text>Hi</Text></template>\n";

    #[test]
    fn writes_beside_and_keeps_hand_written_files() {
        let d = dir("write");
        let vue = d.join("Row.vue");
        std::fs::write(&vue, ROW).unwrap();
        assert_eq!(
            compile_file(&vue, "Row.vue", None),
            Ok(Outcome::Written(d.join("Row.tsx")))
        );
        assert!(is_generated(&d.join("Row.tsx")));
        assert_eq!(compile_file(&vue, "Row.vue", None), Ok(Outcome::Unchanged));

        let other = d.join("Card.vue");
        std::fs::write(&other, ROW).unwrap();
        std::fs::write(d.join("Card.tsx"), "export default 1;\n").unwrap();
        let error = compile_file(&other, "Card.vue", None).unwrap_err();
        assert!(error.contains("was not written by nsh-vue"), "{error}");
        assert_eq!(
            std::fs::read_to_string(d.join("Card.tsx")).unwrap(),
            "export default 1;\n"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn scan_finds_vue_files_and_orphans() {
        let d = dir("scan");
        std::fs::create_dir_all(d.join("screens")).unwrap();
        std::fs::create_dir_all(d.join(".nsh")).unwrap();
        std::fs::write(d.join("screens/Home.vue"), ROW).unwrap();
        std::fs::write(d.join(".nsh/Hidden.vue"), ROW).unwrap();
        std::fs::write(d.join("Gone.tsx"), format!("{}\n", crate::HEADER)).unwrap();
        std::fs::write(d.join("Mine.tsx"), "export {};\n").unwrap();
        let (vue, orphans) = scan(&d);
        let vue: Vec<_> = vue.into_iter().map(|(p, _)| p).collect();
        assert_eq!(vue, [d.join("screens/Home.vue")]);
        assert_eq!(orphans, [d.join("Gone.tsx")]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
