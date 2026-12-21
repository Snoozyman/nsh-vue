//! Editor support: what VS Code's and Zed's Vue language server (Volar)
//! needs to type an app's `.vue` files, as NSH's `.nsh/tsconfig.json` sets
//! up its `.tsx` files.
//!
//! nsh-vue keeps `.nsh-vue/volar.d.ts` in the app (the directory ignores
//! itself in git). It declares the modules Volar and `.vue` files import
//! that resolve to no file:
//!
//! - `nsh-vue/volar`, the Vue Volar types `.vue` files with (its
//!   `vueCompilerOptions.lib`): nsh-vue's API, its macros and the type-only
//!   names Volar's generated code uses.
//! - The aliases of `nsh.json`'s `resolve.alias`, such as `"vue": "nsh-vue"`.
//!
//! The app's `tsconfig.json` includes `.vue` files and that declaration
//! file, and sets `vueCompilerOptions`. nsh-vue adds what is missing,
//! leaving everything the app set; when there is no `tsconfig.json` it
//! writes NSH's stock one with them. It names no file NSH or git lacks, so
//! `nsh` itself runs as before without `.nsh-vue/`.

use std::path::Path;

use serde_json::Value;

use crate::layout::{self, Layout};

/// The directory nsh-vue keeps editor files in, in the app's.
pub const DIR: &str = ".nsh-vue";

const VOLAR: &str = include_str!("volar.d.ts");

/// The declaration file, as the app's `tsconfig.json` includes it.
const DECLARATIONS: &str = "\".nsh-vue/volar.d.ts\"";

/// The `vueCompilerOptions` nsh-vue adds to an app's `tsconfig.json`: the
/// Vue to type with, and the script only. Volar would type a template as
/// Vue's, where `:class` takes an array and `v-model` on `<Input>` binds
/// `modelValue`; nsh-vue compiles them to NSH's props, and `nsh check`
/// types the compiled `.tsx`.
const VUE_COMPILER_OPTIONS: &str = r#""vueCompilerOptions": {
    "lib": "nsh-vue/volar",
    "skipTemplateCodegen": true
  }"#;

/// What [`sync`] did, for the user to read.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Files written, relative to the app.
    pub written: Vec<String>,
    /// What the user should change by hand.
    pub notes: Vec<String>,
}

/// Writes `.nsh-vue/` in the app at `root` (a directory with `nsh.json`),
/// and adds to its `tsconfig.json` what Volar needs. Writes only what
/// changed.
pub fn sync(root: &Path) -> Report {
    let mut report = Report::default();
    let dir = root.join(DIR);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        report.notes.push(format!("cannot create {DIR}/: {e}"));
        return report;
    }
    let files = [
        (".gitignore", "*\n".to_owned()),
        ("volar.d.ts", declarations(root)),
    ];
    for (name, content) in files {
        let path = dir.join(name);
        if std::fs::read_to_string(&path).ok().as_deref() == Some(content.as_str()) {
            continue;
        }
        match std::fs::write(&path, content) {
            Ok(()) => report.written.push(format!("{DIR}/{name}")),
            Err(e) => report.notes.push(format!("cannot write {DIR}/{name}: {e}")),
        }
    }
    // With an `outDir`, the app imports its components from `#components`:
    // NSH's bundler finds it through `nsh.json`, TypeScript through the
    // index's declaration.
    let index = match Layout::of_app(root) {
        Ok(layout) => layout.out_dir().is_some(),
        Err(note) => {
            report.notes.push(note);
            false
        }
    };
    app_tsconfig(root, index, &mut report);
    if index {
        nsh_json_alias(root, &mut report);
    }
    report
}

/// The `#components` alias, as `nsh.json` gives it.
const ALIAS_ENTRY: &str = "\"#components\": \"./.nsh-vue/components.ts\"";

/// Adds the `#components` alias to the app's `nsh.json` when it has none.
fn nsh_json_alias(root: &Path, report: &mut Report) {
    let path = root.join("nsh.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    match with_alias(&text) {
        Ok(changed) if changed == text => {}
        Ok(changed) => match std::fs::write(&path, changed) {
            Ok(()) => report
                .written
                .push(format!("nsh.json (added the {} alias)", layout::ALIAS)),
            Err(e) => report.notes.push(format!("cannot write nsh.json: {e}")),
        },
        Err(note) => report.notes.push(note),
    }
}

/// `text`, an `nsh.json`, with [`ALIAS_ENTRY`] in its `resolve.alias`, the
/// text only added to; an error says what to add by hand when nsh-vue
/// cannot place it.
fn with_alias(text: &str) -> Result<String, String> {
    let manual = || {
        format!(
            "nsh.json: to import components from {}, add {{ {ALIAS_ENTRY} }} to its \"resolve\" \"alias\"",
            layout::ALIAS
        )
    };
    let parsed: Value = serde_json::from_str(text).map_err(|_| manual())?;
    if parsed
        .pointer("/resolve/alias")
        .and_then(|a| a.get(layout::ALIAS))
        .is_some()
    {
        return Ok(text.to_owned());
    }
    // Inserts `entry` as the first member of the object whose key is the
    // first `"key"` in `text`.
    let first_member = |key: &str, entry: &str| -> Option<String> {
        let at = text.find(&format!("\"{key}\""))?;
        let open = at + text[at..].find('{')?;
        let (head, after) = (&text[..=open], &text[open + 1..]);
        let rest = after.trim_start();
        let space = &after[..after.len() - rest.len()];
        Some(if rest.starts_with('}') {
            format!("{head} {entry} {rest}")
        } else if space.contains('\n') {
            // One member a line: the entry takes a line of its own.
            format!("{head}{space}{entry},{after}")
        } else {
            format!("{head} {entry}, {rest}")
        })
    };
    let alias_object = format!("\"alias\": {{ {ALIAS_ENTRY} }}");
    let changed = match parsed.get("resolve") {
        Some(resolve) if resolve.get("alias").is_some() => first_member("alias", ALIAS_ENTRY),
        Some(_) => first_member("resolve", &alias_object),
        None => {
            let end = text.rfind('}');
            end.map(|end| {
                let body = text[..end].trim_end();
                let comma = if body.ends_with('{') { "" } else { "," };
                let (lead, tail) = if text.trim().contains('\n') {
                    ("\n  ", "\n")
                } else {
                    (" ", " ")
                };
                format!(
                    "{body}{comma}{lead}\"resolve\": {{ {alias_object} }}{tail}{}",
                    &text[end..]
                )
            })
        }
    };
    // Kept only when it is still `nsh.json` with the alias in place.
    changed
        .filter(|c| {
            serde_json::from_str::<Value>(c).is_ok_and(|v| {
                v.pointer("/resolve/alias")
                    .and_then(|a| a.get(layout::ALIAS))
                    .is_some()
            })
        })
        .ok_or_else(manual)
}

/// `.nsh-vue/volar.d.ts` for the app at `root`.
fn declarations(root: &Path) -> String {
    let mut out = String::from(
        "// Generated by nsh-vue, which keeps it current: the modules an editor's Vue\n\
         // language server types .vue files with. Run nsh through nsh-vue to update it.\n\n",
    );
    // Aliases of modules (`"vue": "nsh-vue"`). One of a file of the app
    // (`#components`) cannot be re-exported from a declaration: TypeScript
    // takes no relative path there.
    let mut aliases = aliases(root);
    // `.vue` files import `"vue"`, which the compiler reads as `nsh-vue`
    // whether `nsh.json` aliases it or not.
    if !aliases.iter().any(|(alias, _)| alias == "vue") {
        aliases.insert(0, ("vue".to_owned(), "nsh-vue".to_owned()));
    }
    for (alias, module) in aliases
        .into_iter()
        .filter(|(_, m)| !(m.starts_with("./") || m.starts_with("../")))
    {
        out.push_str(&format!(
            "declare module {alias:?} {{\n  export * from {module:?};\n}}\n\n"
        ));
    }
    out.push_str("declare module \"nsh-vue/volar\" {\n");
    for line in VOLAR.lines().filter(|l| !l.starts_with("//")) {
        if line.is_empty() {
            out.push('\n');
        } else {
            out.push_str(&format!("  {line}\n"));
        }
    }
    out.push_str("}\n");
    out
}

/// The module aliases of the app's `nsh.json` (`resolve.alias`).
fn aliases(root: &Path) -> Vec<(String, String)> {
    let Some(manifest) = std::fs::read_to_string(root.join("nsh.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    else {
        return Vec::new();
    };
    manifest
        .pointer("/resolve/alias")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(alias, module)| Some((alias.clone(), module.as_str()?.to_owned())))
        .collect()
}

/// Adds to the app's `tsconfig.json` what Volar needs, or writes NSH's
/// stock one with it.
fn app_tsconfig(root: &Path, index: bool, report: &mut Report) {
    let path = root.join("tsconfig.json");
    let (text, existed) = match std::fs::read_to_string(&path) {
        Ok(text) => (text, true),
        Err(_) => (
            "{\n  \"extends\": \"./.nsh/tsconfig.json\",\n  \"include\": [\"**/*.ts\", \"**/*.tsx\"]\n}\n"
                .to_owned(),
            false,
        ),
    };
    let changed = with_vue(&text).and_then(|t| if index { with_index_types(&t) } else { Ok(t) });
    match changed {
        Ok(changed) if existed && changed == text => {}
        Ok(changed) => match std::fs::write(&path, &changed) {
            Ok(()) if existed && with_vue(&text).is_ok_and(|t| t == text) => report
                .written
                .push(format!("tsconfig.json (added {})", layout::INDEX_TYPES)),
            Ok(()) if existed => report
                .written
                .push("tsconfig.json (added .vue files and vueCompilerOptions)".into()),
            Ok(()) => report.written.push("tsconfig.json".into()),
            Err(e) => report
                .notes
                .push(format!("cannot write tsconfig.json: {e}")),
        },
        Err(note) => report.notes.push(note),
    }
}

/// `text`, a `tsconfig.json` [`with_vue`] gave, with the declaration of
/// the components' index ([`layout::INDEX_TYPES`]) after [`DECLARATIONS`].
fn with_index_types(text: &str) -> Result<String, String> {
    let entry = format!("\"{}\"", layout::INDEX_TYPES);
    if text.contains(&entry) {
        return Ok(text.to_owned());
    }
    let Some(at) = text.find(DECLARATIONS) else {
        return Err(format!(
            "tsconfig.json: to type imports from {}, list {entry} in its include",
            layout::ALIAS
        ));
    };
    let mut out = text.to_owned();
    out.insert_str(at + DECLARATIONS.len(), &format!(", {entry}"));
    Ok(out)
}

/// `text`, a `tsconfig.json`, with `.vue` files and [`DECLARATIONS`] in
/// its `include` and [`VUE_COMPILER_OPTIONS`] when it has none. Text is
/// only added, after `"**/*.tsx"` and before the last `}`; an error says
/// what to change by hand when there is no such place.
fn with_vue(text: &str) -> Result<String, String> {
    const TSX: &str = "\"**/*.tsx\"";
    let mut out = text.to_owned();
    let mut add = Vec::new();
    if !out.contains("*.vue\"") {
        add.push("\"**/*.vue\"");
    }
    if !out.contains(DECLARATIONS) {
        add.push(DECLARATIONS);
    }
    if !add.is_empty() {
        let Some(at) = out.find(TSX).filter(|_| out.contains("\"include\"")) else {
            return Err(format!(
                "tsconfig.json: for editors to type .vue files, list {} in its include",
                add.join(" and ")
            ));
        };
        out.insert_str(at + TSX.len(), &format!(", {}", add.join(", ")));
    }
    if !out.contains("\"vueCompilerOptions\"") {
        let Some(end) = out.rfind('}') else {
            return Err("tsconfig.json: it is not a JSON object".into());
        };
        let body = out[..end].trim_end();
        let comma = if body.ends_with('{') { "" } else { "," };
        out = format!("{body}{comma}\n  {VUE_COMPILER_OPTIONS}\n{}", &out[end..]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_vue_to_nsh_stock_tsconfig() {
        let stock = "{\n  \"extends\": \"./.nsh/tsconfig.json\",\n  \"include\": [\"**/*.ts\", \"**/*.tsx\"],\n  \"exclude\": [\"x\"]\n}\n";
        let changed = with_vue(stock).unwrap();
        assert!(changed.starts_with(
            "{\n  \"extends\": \"./.nsh/tsconfig.json\",\n  \"include\": [\"**/*.ts\", \"**/*.tsx\", \"**/*.vue\", \".nsh-vue/volar.d.ts\"],\n  \"exclude\": [\"x\"],\n  \"vueCompilerOptions\": {\n    \"lib\": \"nsh-vue/volar\",\n"
        ), "{changed}");
        assert!(changed.ends_with("  }\n}\n"), "{changed}");
        let parsed: Value = serde_json::from_str(&changed).unwrap();
        assert_eq!(parsed["vueCompilerOptions"]["skipTemplateCodegen"], true);
        // Once added, nothing changes; what the app set stays.
        assert_eq!(with_vue(&changed).unwrap(), changed);
        let own = changed.replace("\"lib\": \"nsh-vue/volar\"", "\"lib\": \"mine\"");
        assert_eq!(with_vue(&own).unwrap(), own);
        // No include to add to: the user lists them.
        let error = with_vue("{ \"extends\": \"./.nsh/tsconfig.json\" }").unwrap_err();
        assert!(
            error.contains("\"**/*.vue\" and \".nsh-vue/volar.d.ts\""),
            "{error}"
        );
    }

    #[test]
    fn writes_declarations_and_a_tsconfig() {
        let d = std::env::temp_dir().join(format!("nsh-vue-editor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("nsh.json"),
            "{ \"resolve\": { \"alias\": { \"vue\": \"nsh-vue\" } } }",
        )
        .unwrap();

        let report = sync(&d);
        assert_eq!(
            report.written,
            [
                ".nsh-vue/.gitignore",
                ".nsh-vue/volar.d.ts",
                "tsconfig.json"
            ]
        );
        assert!(report.notes.is_empty());
        let declarations = std::fs::read_to_string(d.join(".nsh-vue/volar.d.ts")).unwrap();
        assert!(declarations.contains("declare module \"vue\" {\n  export * from \"nsh-vue\";\n}"));
        assert!(
            declarations
                .contains("declare module \"nsh-vue/volar\" {\n  export * from \"nsh-vue\";")
        );
        assert!(declarations.contains("  export function defineProps<T>(): Readonly<T>;"));
        // Once only, though `nsh.json` aliases it.
        assert_eq!(declarations.matches("declare module \"vue\"").count(), 1);
        // Without the alias, `.vue` files still import `"vue"` as `nsh-vue`.
        std::fs::write(d.join("nsh.json"), "{}").unwrap();
        assert!(
            super::declarations(&d)
                .contains("declare module \"vue\" {\n  export * from \"nsh-vue\";\n}")
        );
        let tsconfig: Value =
            serde_json::from_str(&std::fs::read_to_string(d.join("tsconfig.json")).unwrap())
                .unwrap();
        assert_eq!(tsconfig["extends"], "./.nsh/tsconfig.json");
        assert_eq!(tsconfig["include"][3], ".nsh-vue/volar.d.ts");
        // Nothing changed, nothing written.
        assert_eq!(sync(&d), Report::default());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn adds_the_components_alias_to_nsh_json() {
        let alias = |text: &str| -> Value {
            let changed = with_alias(text).unwrap();
            assert_eq!(with_alias(&changed).unwrap(), changed, "added twice");
            serde_json::from_str(&changed).unwrap()
        };
        // No `resolve`, on one line.
        let one_line = "{ \"name\": \"a\", \"id\": \"b\" }";
        assert_eq!(
            with_alias(one_line).unwrap(),
            "{ \"name\": \"a\", \"id\": \"b\", \"resolve\": { \"alias\": { \"#components\": \"./.nsh-vue/components.ts\" } } }"
        );
        // A `resolve` without `alias`, an empty `alias`, and one with others.
        let v = alias("{\n  \"resolve\": { \"conditions\": [\"x\"] }\n}\n");
        assert_eq!(v["resolve"]["conditions"][0], "x");
        assert_eq!(
            v["resolve"]["alias"]["#components"],
            "./.nsh-vue/components.ts"
        );
        let v = alias("{ \"resolve\": { \"alias\": {} } }");
        assert_eq!(
            v["resolve"]["alias"]["#components"],
            "./.nsh-vue/components.ts"
        );
        let multi =
            "{\n  \"resolve\": {\n    \"alias\": {\n      \"vue\": \"nsh-vue\"\n    }\n  }\n}\n";
        let changed = with_alias(multi).unwrap();
        assert!(
            changed.contains("\"alias\": {\n      \"#components\": \"./.nsh-vue/components.ts\",\n      \"vue\": \"nsh-vue\""),
            "{changed}"
        );
        // Not JSON: the user adds it.
        assert!(
            with_alias("{ oops")
                .unwrap_err()
                .contains("add { \"#components\"")
        );
    }

    #[test]
    fn an_out_dir_includes_the_index_declaration() {
        let d = std::env::temp_dir().join(format!("nsh-vue-editor-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("nsh.json"), "{ \"name\": \"a\" }").unwrap();
        std::fs::write(d.join(layout::CONFIG), "{ \"outDir\": \".nsh-vue/out\" }").unwrap();
        let report = sync(&d);
        assert!(report.notes.is_empty(), "{report:?}");
        assert!(
            report
                .written
                .contains(&"nsh.json (added the #components alias)".to_owned())
        );
        let tsconfig = std::fs::read_to_string(d.join("tsconfig.json")).unwrap();
        assert!(
            tsconfig.contains("\".nsh-vue/volar.d.ts\", \".nsh-vue/components.d.ts\""),
            "{tsconfig}"
        );
        assert_eq!(sync(&d), Report::default());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
