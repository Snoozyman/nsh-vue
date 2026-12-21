//! Where an app's compiled `.tsx` files go.
//!
//! By default beside their `.vue` files: `Counter.vue` → `Counter.tsx`. With
//! an `outDir` in the app's `nsh-vue.json` (`{ "outDir": ".nsh-vue/out" }`),
//! in that directory instead, which mirrors the app's:
//! `screens/Home.vue` → `.nsh-vue/out/screens/Home.tsx`. A compiled file's
//! imports of `.vue` files then stay as they are (their files are mirrored
//! too), and its relative imports of other files go back to the app's
//! (`./store` → `../../store`).
//!
//! With an `outDir`, nsh-vue also keeps an index of the app's components,
//! as Nuxt's `#components`: `.nsh-vue/components.ts` exports each one by its
//! name, and the app imports them from `#components`
//! (`import { Home } from "#components"`). `nsh.json`'s `resolve.alias`
//! points `#components` at the index for NSH's bundler, and
//! `.nsh-vue/components.d.ts` declares it for TypeScript (`nsh check`,
//! editors), which do not read `nsh.json`.
//!
//! `App.vue` beside `nsh.json` is the app itself when nothing else is its
//! entry (no hand-written `App.tsx`, no `nsh.json` `"entry"`): it compiles to
//! `App.tsx`, NSH's entry, beside it in either layout, which mounts it.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

/// nsh-vue's settings, in the app's directory beside `nsh.json` (NSH warns
/// of keys of its own file that it does not know).
pub const CONFIG: &str = "nsh-vue.json";

/// The module the app imports its components from.
pub const ALIAS: &str = "#components";

/// The index of the app's components, for NSH's bundler.
pub const INDEX: &str = ".nsh-vue/components.ts";

/// The index's declaration, for TypeScript.
pub const INDEX_TYPES: &str = ".nsh-vue/components.d.ts";

/// The entry a test opens to show one component alone ([`Layout::mount`]).
pub const MOUNT: &str = ".nsh-vue/mount.tsx";

/// Where the compiled files of the app at `root` go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    root: PathBuf,
    /// The `outDir`, relative to `root` and without `.` or `..`; `None`
    /// for beside the `.vue` files.
    out_dir: Option<PathBuf>,
}

impl Layout {
    /// Compiled files beside their `.vue` files.
    pub fn beside(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            out_dir: None,
        }
    }

    /// The layout `nsh-vue.json` in `root` sets, or beside without one.
    pub fn of_app(root: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(root.join(CONFIG)) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::beside(root)),
            Err(e) => return Err(format!("{CONFIG}: cannot read it: {e}")),
        };
        Self::parse(root, &text)
    }

    fn parse(root: &Path, text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| format!("{CONFIG}: {e}"))?;
        let Some(settings) = value.as_object() else {
            return Err(format!(
                "{CONFIG}: expected an object, such as {{ \"outDir\": \".nsh-vue/out\" }}"
            ));
        };
        if let Some(key) = settings.keys().find(|k| *k != "outDir") {
            return Err(format!(
                "{CONFIG}: unknown key `{key}` (nsh-vue reads `outDir`)"
            ));
        }
        let out_dir = match settings.get("outDir") {
            None | Some(Value::Null) => None,
            Some(Value::String(dir)) => Some(out_dir(dir)?),
            Some(_) => {
                return Err(format!(
                    "{CONFIG}: `outDir` is a directory's path, a string"
                ));
            }
        };
        Ok(Self {
            root: root.to_path_buf(),
            out_dir,
        })
    }

    /// The app's directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The `outDir`, relative to the app, when the compiled files go there.
    pub fn out_dir(&self) -> Option<&Path> {
        self.out_dir.as_deref()
    }

    /// Whether `vue` is the app itself: `App.vue` beside `nsh.json`, when the
    /// app has no other entry (an `App.tsx` nsh-vue did not write, or an
    /// `nsh.json` `"entry"`). It compiles to NSH's entry, `App.tsx`, which
    /// mounts it.
    pub fn is_entry(&self, vue: &Path) -> bool {
        if vue != self.root.join("App.vue") {
            return false;
        }
        let app = self.root.join("App.tsx");
        let hand_written =
            std::fs::read_to_string(&app).is_ok_and(|s| !s.starts_with(crate::HEADER));
        let named = std::fs::read_to_string(self.root.join("nsh.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .is_some_and(|v| v.get("entry").is_some());
        !hand_written && !named
    }

    /// For the app itself, the way from its compiled file to the compiled
    /// `.vue` files (`./.nsh-vue/out/`, `""` beside them); `None` for a
    /// component ([`crate::compile_to`]'s `entry`).
    pub fn entry_dir(&self, vue: &Path) -> Option<String> {
        if !self.is_entry(vue) {
            return None;
        }
        Some(match &self.out_dir {
            Some(out) => format!("./{}/", normal(out).join("/")),
            None => String::new(),
        })
    }

    /// What the compiled code of `vue` ends with: for the app itself, the
    /// mount that shows it ([`Layout::is_entry`]).
    pub fn tail(&self, vue: &Path) -> &'static str {
        if self.is_entry(vue) {
            "\n// The app's entry: NSH starts the app here, showing App.vue.\nimport { mount as __mount } from \"nsh\";\n__mount(App);\n"
        } else {
            ""
        }
    }

    /// The `.tsx` file the `.vue` file at `vue` (a path in the app) compiles to.
    pub fn output_of(&self, vue: &Path) -> PathBuf {
        if self.is_entry(vue) {
            return self.root.join("App.tsx");
        }
        match &self.out_dir {
            None => vue.with_extension("tsx"),
            Some(out) => self
                .root
                .join(out)
                .join(vue.strip_prefix(&self.root).unwrap_or(vue))
                .with_extension("tsx"),
        }
    }

    /// The `.vue` file a compiled `.tsx` file at `tsx` would come from.
    pub fn source_of(&self, tsx: &Path) -> PathBuf {
        if tsx == self.root.join("App.tsx") {
            return self.root.join("App.vue");
        }
        match &self.out_dir {
            Some(out) => match tsx
                .strip_prefix(&self.root)
                .ok()
                .and_then(|rel| rel.strip_prefix(out).ok())
            {
                Some(rel) => self.root.join(rel).with_extension("vue"),
                None => tsx.with_extension("vue"),
            },
            None => tsx.with_extension("vue"),
        }
    }

    /// Whether `path` is the `outDir`, or in it.
    pub fn in_out_dir(&self, path: &Path) -> bool {
        self.out_dir
            .as_ref()
            .is_some_and(|out| path.starts_with(self.root.join(out)))
    }

    /// The way from the compiled file of `vue` to `vue`'s directory
    /// (`../../`, `../../../screens/`), when it is not beside it.
    pub fn back(&self, vue: &Path) -> Option<String> {
        let out = self.out_dir.as_ref()?;
        if self.is_entry(vue) {
            return None;
        }
        let dir = vue
            .strip_prefix(&self.root)
            .ok()?
            .parent()
            .unwrap_or(Path::new(""));
        let dir: Vec<String> = normal(dir);
        let mut back = "../".repeat(out.components().count() + dir.len());
        for part in dir {
            back.push_str(&part);
            back.push('/');
        }
        Some(back)
    }

    /// The index of the components of `vue`, the app's `.vue` files, and
    /// its declaration: the files at [`INDEX`] and [`INDEX_TYPES`]. Each
    /// component is its file's name (`todo-row.vue` is `TodoRow`); two of
    /// one name are named by their directories too (`screens/Home.vue` is
    /// `ScreensHome`), as Nuxt names them.
    pub fn index(&self, vue: &[PathBuf]) -> (String, String) {
        let entries = self.entries(vue);
        let header = "// Generated by nsh-vue, which keeps it current: the app's components, which\n\
                      // it imports from \"#components\". Run nsh through nsh-vue to update it.\n";
        let mut index = format!("{header}\n");
        let mut types = format!("{header}\ndeclare module {ALIAS:?} {{\n");
        for (name, path) in &entries {
            index.push_str(&format!("export {{ default as {name} }} from {path:?};\n"));
            types.push_str(&format!(
                "  export const {name}: typeof import({path:?}).default;\n"
            ));
        }
        types.push_str("}\n");
        (index, types)
    }

    /// The entry at [`MOUNT`]: it shows the one component a test names, alone,
    /// with the props it gives (`host.params`), and records what it emits.
    pub fn mount(&self, vue: &[PathBuf]) -> String {
        let entries = self.entries(vue);
        let mut out = String::from(
            "// Generated by nsh-vue, which keeps it current: one of the app's components\n\
             // alone, for a test to open: `open(\"./.nsh-vue/mount.tsx\", { host: { params:\n\
             // { component: \"Counter\", props: { start: 3 } } } })`. What it emits is in\n\
             // `app.storage()[\"nsh-vue:emitted\"]`. Run nsh through nsh-vue to update it.\n\n\
             import { __mountOne } from \"nsh-vue\";\n",
        );
        for (name, path) in &entries {
            out.push_str(&format!("import {name} from {path:?};\n"));
        }
        let names: Vec<&str> = entries.keys().map(String::as_str).collect();
        out.push_str(&format!("\n__mountOne({{ {} }});\n", names.join(", ")));
        out
    }

    /// Each component of `vue` by name, and the way from `.nsh-vue/` to its
    /// compiled file.
    fn entries(&self, vue: &[PathBuf]) -> BTreeMap<String, String> {
        let rel: Vec<PathBuf> = vue
            .iter()
            // The app itself is no component to import: importing it mounts it.
            .filter(|v| !self.is_entry(v))
            .filter_map(|v| v.strip_prefix(&self.root).ok().map(Path::to_path_buf))
            .collect();
        let short = |r: &Path| crate::component_name(&r.to_string_lossy());
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for r in &rel {
            *count.entry(short(r)).or_default() += 1;
        }
        let mut entries: BTreeMap<String, String> = BTreeMap::new();
        for r in &rel {
            let mut name = short(r);
            if count[&name] > 1 {
                let dirs: String = normal(r.parent().unwrap_or(Path::new("")))
                    .iter()
                    .map(|d| crate::codegen::pascal(d))
                    .collect();
                name = format!("{dirs}{name}");
            }
            // From `.nsh-vue/` to the compiled file, without its extension.
            let output = self.output_of(&self.root.join(r));
            let output = normal(output.strip_prefix(&self.root).unwrap_or(&output)).join("/");
            let output = output.trim_end_matches(".tsx");
            let path = match output.strip_prefix(".nsh-vue/") {
                Some(inside) => format!("./{inside}"),
                None => format!("../{output}"),
            };
            entries.insert(name, path);
        }
        entries
    }
}

/// `dir`, an `outDir` as `nsh-vue.json` gives it, checked: a directory in
/// the app (`.nsh-vue/out`, `generated`).
fn out_dir(dir: &str) -> Result<PathBuf, String> {
    let path = Path::new(dir);
    let bad = path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)));
    let parts = normal(path);
    if bad || parts.is_empty() {
        return Err(format!(
            "{CONFIG}: `outDir` is a directory in the app, such as \".nsh-vue/out\" (not `{dir}`)"
        ));
    }
    Ok(parts.iter().collect())
}

/// The names of `path`'s directories and file, without `.`.
fn normal(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(out: &str) -> Layout {
        Layout::parse(Path::new("."), &format!("{{ \"outDir\": {out:?} }}")).unwrap()
    }

    #[test]
    fn reads_the_out_dir() {
        assert_eq!(
            layout("./.nsh-vue/out/").out_dir(),
            Some(Path::new(".nsh-vue/out"))
        );
        for bad in ["../out", "/tmp/out", ".", ""] {
            let error =
                Layout::parse(Path::new("."), &format!("{{ \"outDir\": {bad:?} }}")).unwrap_err();
            assert!(error.contains("a directory in the app"), "{bad}: {error}");
        }
        let error = Layout::parse(Path::new("."), "{ \"outdir\": \"x\" }").unwrap_err();
        assert!(error.contains("unknown key `outdir`"), "{error}");
        assert_eq!(
            Layout::parse(Path::new("."), "{}").unwrap(),
            Layout::beside(Path::new("."))
        );
    }

    #[test]
    fn mirrors_the_app_and_finds_the_way_back() {
        let beside = Layout::beside(Path::new("."));
        let vue = Path::new("./screens/Home.vue");
        assert_eq!(beside.output_of(vue), Path::new("./screens/Home.tsx"));
        assert_eq!(beside.back(vue), None);

        let out = layout(".nsh-vue/out");
        let tsx = out.output_of(vue);
        assert_eq!(tsx, Path::new("./.nsh-vue/out/screens/Home.tsx"));
        assert_eq!(out.source_of(&tsx), Path::new("./screens/Home.vue"));
        assert!(out.in_out_dir(&tsx));
        assert!(!out.in_out_dir(Path::new("./screens/Home.tsx")));
        assert_eq!(out.back(vue).as_deref(), Some("../../../screens/"));
        assert_eq!(out.back(Path::new("./Main.vue")).as_deref(), Some("../../"));
        assert_eq!(
            layout("gen").back(Path::new("./Main.vue")).as_deref(),
            Some("../")
        );
        // `App.vue` beside `nsh.json`, with no other entry here: it is the app, compiled
        // to NSH's entry beside it, mounted.
        let app = Path::new("./App.vue");
        assert!(out.is_entry(app));
        assert_eq!(out.output_of(app), Path::new("./App.tsx"));
        assert_eq!(out.source_of(Path::new("./App.tsx")), app);
        assert_eq!(out.back(app), None);
        assert!(out.tail(app).ends_with("__mount(App);\n"));
        assert!(!out.is_entry(Path::new("./screens/App.vue")));
        assert_eq!(out.tail(vue), "");
    }

    #[test]
    fn indexes_components_by_name() {
        let out = layout(".nsh-vue/out");
        let (index, types) = out.index(&[
            PathBuf::from("./todo-row.vue"),
            PathBuf::from("./screens/Home.vue"),
            PathBuf::from("./widgets/Home.vue"),
        ]);
        assert!(
            index.contains("export { default as ScreensHome } from \"./out/screens/Home\";\n"),
            "{index}"
        );
        assert!(
            index.contains("export { default as WidgetsHome } from \"./out/widgets/Home\";\n"),
            "{index}"
        );
        assert!(
            index.contains("export { default as TodoRow } from \"./out/todo-row\";\n"),
            "{index}"
        );
        assert!(
            types.contains("declare module \"#components\" {\n"),
            "{types}"
        );
        assert!(
            types.contains("  export const TodoRow: typeof import(\"./out/todo-row\").default;\n"),
            "{types}"
        );
        // An outDir outside `.nsh-vue/`.
        let (index, _) = layout("gen").index(&[PathBuf::from("./Card.vue")]);
        assert!(index.contains("from \"../gen/Card\";"), "{index}");
    }
}
