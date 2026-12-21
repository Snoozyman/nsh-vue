//! Compiling an app's `.vue` files to `.tsx` files, beside them
//! (`Counter.vue` → `Counter.tsx`) or in an `outDir` ([`crate::layout`]),
//! which NSH then builds as the app's own TSX. Only files that start with
//! [`crate::HEADER`] are ever overwritten or removed, so a hand-written
//! `Counter.tsx` is never lost.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::layout::{self, Layout};

/// The `.tsx` file a `.vue` file compiles to, beside it.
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

/// Compiles the `.vue` file at `vue` to its `.tsx`, where `layout` puts
/// it. Errors are `file:line:column: message` lines, the file named by
/// `shown`.
pub fn compile_file(
    layout: &Layout,
    vue: &Path,
    shown: &str,
    components: Option<&crate::Components>,
) -> Result<Outcome, String> {
    let source =
        std::fs::read_to_string(vue).map_err(|e| format!("{shown}: cannot read it: {e}\n"))?;
    let back = layout.back(vue);
    let entry = layout.entry_dir(vue);
    let mut compiled = crate::compile_to(
        &source,
        shown,
        components,
        back.as_deref(),
        entry.as_deref(),
    )
    .map_err(|errors| crate::render(&source, shown, &errors))?;
    compiled.code.push_str(layout.tail(vue));
    let out = layout.output_of(vue);
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("{shown}: cannot create {}: {e}\n", dir.display()))?;
    }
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

/// Whether `tsx` is where a `.vue` file that is there compiles to.
fn compiled_from(layout: &Layout, tsx: &Path) -> bool {
    let vue = layout.source_of(tsx);
    vue.exists() && layout.output_of(&vue) == tsx
}

/// The `.vue` files of the app `layout` is of, and the `.tsx` files nsh-vue
/// wrote that it no longer writes: beside a `.vue` file that is gone (or
/// beside any, with an `outDir`), and in the `outDir`, of a `.vue` file
/// that is gone. Hidden directories, `node_modules`, `target` and the
/// `outDir` are not searched for `.vue` files.
pub fn scan(layout: &Layout) -> (Vec<(PathBuf, SystemTime)>, Vec<PathBuf>) {
    let mut vue = Vec::new();
    let mut orphans = Vec::new();
    let mut stack = vec![layout.root().to_path_buf()];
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
                if !(name.starts_with('.')
                    || name == "node_modules"
                    || name == "target"
                    || layout.in_out_dir(&path))
                {
                    stack.push(path);
                }
            } else if name.ends_with(".vue") {
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                vue.push((path, modified));
            } else if name.ends_with(".tsx") && !compiled_from(layout, &path) && is_generated(&path)
            {
                orphans.push(path);
            }
        }
    }
    if let Some(out) = layout.out_dir() {
        let mut stack = vec![layout.root().join(out)];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if entry.file_type().is_ok_and(|k| k.is_dir()) {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "tsx")
                    && !compiled_from(layout, &path)
                    && is_generated(&path)
                {
                    orphans.push(path);
                }
            }
        }
    }
    vue.sort();
    orphans.sort();
    (vue, orphans)
}

/// Writes, when they changed, the entry a test opens to show one component
/// ([`layout::MOUNT`]) and, when the app has an `outDir`, the index of the
/// components of `vue` and its declaration ([`layout::INDEX`],
/// [`layout::INDEX_TYPES`]). Returns the files written, or why one was not.
pub fn write_index(layout: &Layout, vue: &[PathBuf]) -> Result<Vec<String>, String> {
    let mut files = vec![(layout::MOUNT, layout.mount(vue))];
    if layout.out_dir().is_some() {
        let (index, types) = layout.index(vue);
        files.push((layout::INDEX, index));
        files.push((layout::INDEX_TYPES, types));
    }
    let mut written = Vec::new();
    for (name, content) in files {
        let path = layout.root().join(name);
        if std::fs::read_to_string(&path).ok().as_deref() == Some(content.as_str()) {
            continue;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        std::fs::write(&path, content).map_err(|e| format!("cannot write {name}: {e}"))?;
        written.push(name.to_owned());
    }
    Ok(written)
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
            compile_file(&Layout::beside(&d), &vue, "Row.vue", None),
            Ok(Outcome::Written(d.join("Row.tsx")))
        );
        assert!(is_generated(&d.join("Row.tsx")));
        assert_eq!(
            compile_file(&Layout::beside(&d), &vue, "Row.vue", None),
            Ok(Outcome::Unchanged)
        );

        let other = d.join("Card.vue");
        std::fs::write(&other, ROW).unwrap();
        std::fs::write(d.join("Card.tsx"), "export default 1;\n").unwrap();
        let error = compile_file(&Layout::beside(&d), &other, "Card.vue", None).unwrap_err();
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
        let (vue, orphans) = scan(&Layout::beside(&d));
        let vue: Vec<_> = vue.into_iter().map(|(p, _)| p).collect();
        assert_eq!(vue, [d.join("screens/Home.vue")]);
        assert_eq!(orphans, [d.join("Gone.tsx")]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_out_dir_mirrors_the_app() {
        let d = dir("out");
        std::fs::create_dir_all(d.join("screens")).unwrap();
        std::fs::write(d.join(layout::CONFIG), "{ \"outDir\": \"gen\" }").unwrap();
        let layout = Layout::of_app(&d).unwrap();
        let home = d.join("screens/Home.vue");
        std::fs::write(
            &home,
            "<script setup>\nimport { Text } from 'nsh'\nimport Row from '../Row.vue'\nimport { store } from './store'\n</script>\n<template><Text>Hi</Text></template>\n",
        )
        .unwrap();
        assert_eq!(
            compile_file(&layout, &home, "screens/Home.vue", None),
            Ok(Outcome::Written(d.join("gen/screens/Home.tsx")))
        );
        let code = std::fs::read_to_string(d.join("gen/screens/Home.tsx")).unwrap();
        // `.vue` imports reach the mirrored file; others go back to the app's.
        assert!(code.contains("import Row from \"../Row\";"), "{code}");
        assert!(
            code.contains("import { store } from \"../../screens/store\";"),
            "{code}"
        );
        // `gen/` is not searched for `.vue` files; a file nsh-vue wrote beside
        // a `.vue` file, and one in `gen/` whose `.vue` file is gone, go.
        std::fs::write(d.join("gen/Gone.tsx"), format!("{}\n", crate::HEADER)).unwrap();
        std::fs::write(d.join("gen/Stray.vue"), ROW).unwrap();
        std::fs::write(d.join("screens/Home.tsx"), format!("{}\n", crate::HEADER)).unwrap();
        let (vue, orphans) = scan(&layout);
        let vue: Vec<_> = vue.into_iter().map(|(p, _)| p).collect();
        assert_eq!(vue, std::slice::from_ref(&home));
        assert_eq!(
            orphans,
            [d.join("gen/Gone.tsx"), d.join("screens/Home.tsx")]
        );
        // The index of the components.
        assert_eq!(
            write_index(&layout, &vue),
            Ok(vec![
                layout::MOUNT.to_owned(),
                layout::INDEX.to_owned(),
                layout::INDEX_TYPES.to_owned()
            ])
        );
        let index = std::fs::read_to_string(d.join(layout::INDEX)).unwrap();
        assert!(
            index.contains("export { default as Home } from \"../gen/screens/Home\";"),
            "{index}"
        );
        let mount = std::fs::read_to_string(d.join(layout::MOUNT)).unwrap();
        assert!(
            mount.contains("import Home from \"../gen/screens/Home\";\n\n__mountOne({ Home });"),
            "{mount}"
        );
        assert_eq!(write_index(&layout, &vue), Ok(Vec::new()));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
