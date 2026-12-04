//! The components an app can import, read from the declarations NSH writes
//! for it (`.nsh/types`): NSH's own (`View` from `nsh`, `Button` from
//! `nsh/base`, `Window` from `nsh/desktop`) and its nshm's. A template's
//! unknown tag is then named with the import it needs, or the component it
//! is a typo of.
//!
//! NSH writes `.nsh/types` when it builds or checks the app, for the nsh
//! version and the nshm the app has. Before it has, there is no table and
//! the errors say less.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Components by name, each with the modules that export it.
#[derive(Debug, Default, Clone)]
pub struct Components {
    modules: BTreeMap<String, Vec<String>>,
}

impl Components {
    /// The table of the app around `dir`: the nearest directory at or above
    /// it with an `nsh.json`, from its `.nsh/types`. `None` when there is no
    /// app or NSH has not written the declarations yet.
    pub fn of_app(dir: &Path) -> Option<Self> {
        let root = app_root(dir)?;
        let types = root.join(".nsh").join("types");
        let mut files = Vec::new();
        let mut stack = vec![types.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).ok()?.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if let Some(module) = module_of(&types, &path)
                    && let Ok(text) = std::fs::read_to_string(&path)
                {
                    files.push((module, text));
                }
            }
        }
        let table = Self::from_declarations(files.iter().map(|(m, t)| (m.as_str(), t.as_str())));
        (!table.modules.is_empty()).then_some(table)
    }

    /// The table of declaration files, given as (module, text): what each
    /// exports that is a component (a function or value of `JSX.Element`,
    /// or of an interface that is called with props for one, as
    /// `Window`'s).
    pub fn from_declarations<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut table = Self::default();
        for (module, text) in files {
            let callable = callable_interfaces(text);
            for line in text.lines() {
                let Some(rest) = line
                    .strip_prefix("export declare function ")
                    .or_else(|| line.strip_prefix("export declare const "))
                else {
                    continue;
                };
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
                    continue;
                }
                let declared = &rest[name.len()..];
                let named_type = declared
                    .strip_prefix(": ")
                    .and_then(|t| t.strip_suffix(';'))
                    .is_some_and(|t| callable.contains(t));
                if declared.contains("JSX.Element") || named_type {
                    let modules = table.modules.entry(name).or_default();
                    if !modules.iter().any(|m| m == module) {
                        modules.push(module.to_owned());
                    }
                }
            }
        }
        table
    }

    /// The modules that export the component `name`.
    pub fn modules(&self, name: &str) -> Option<&[String]> {
        self.modules.get(name).map(Vec::as_slice)
    }

    /// The component whose name `name` is most likely a typo of.
    pub fn nearest(&self, name: &str) -> Option<&str> {
        nearest(name, self.modules.keys().map(String::as_str))
    }

    /// `import { name } from "module"`, for each module that exports it.
    pub fn import_line(&self, name: &str) -> Option<String> {
        let modules = self.modules(name)?;
        let lines: Vec<String> = modules
            .iter()
            .map(|m| format!("`import {{ {name} }} from \"{m}\"`"))
            .collect();
        Some(lines.join(" or "))
    }
}

/// The name of `candidates` closest to `name`, when it is close enough to be
/// a typo of it: an edit or two apart, or the same but for case.
pub(crate) fn nearest<'a>(
    name: &str,
    candidates: impl Iterator<Item = &'a str>,
) -> Option<&'a str> {
    let lower = name.to_ascii_lowercase();
    let allowed = if name.chars().count() <= 4 { 1 } else { 2 };
    candidates
        .filter(|c| *c != name)
        .map(|c| (distance(&lower, &c.to_ascii_lowercase()), c))
        .filter(|(d, _)| *d <= allowed)
        .min_by_key(|(d, c)| (*d, *c))
        .map(|(_, c)| c)
}

/// Edits from `a` to `b`, in characters: an insertion, a deletion, a
/// change or a swap of two neighbours (`Veiw` → `View`) is one.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let change = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + change);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

/// The interfaces of `text` that are called with props for an element:
/// one of their members is `(props…): JSX.Element;`.
fn callable_interfaces(text: &str) -> HashSet<&str> {
    let mut found = HashSet::new();
    let mut current: Option<&str> = None;
    for line in text.lines() {
        if let Some(rest) = line
            .strip_prefix("export interface ")
            .or_else(|| line.strip_prefix("interface "))
        {
            current = rest.split([' ', '<', '{']).next();
        } else if line.starts_with('}') {
            current = None;
        } else if let Some(name) = current
            && line.trim_start().starts_with('(')
            && line.contains("): JSX.Element")
        {
            found.insert(name);
        }
    }
    found
}

/// The nearest directory at or above `dir` with an `nsh.json`.
pub fn app_root(dir: &Path) -> Option<PathBuf> {
    let dir = std::fs::canonicalize(dir).ok()?;
    dir.ancestors()
        .find(|d| d.join("nsh.json").is_file())
        .map(Path::to_path_buf)
}

/// The module a declaration file of `types` declares, as NSH's tsconfig
/// maps them: `nsh/index.d.ts` is `nsh`, `nsh/base.d.ts` is `nsh/base`.
fn module_of(types: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(types).ok()?.to_str()?;
    let module = relative.strip_suffix(".d.ts")?.replace('\\', "/");
    Some(match module.strip_suffix("/index") {
        Some(parent) => parent.to_owned(),
        None => module,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_from_declarations() {
        let table = Components::from_declarations([
            (
                "nsh",
                "export declare function View(props: ViewProps): JSX.Element;\n\
                 export declare const Image: ((props: ImageProps) => JSX.Element) & ImageModule;\n\
                 export declare const Clipboard: ClipboardModule;\n\
                 export declare function mount(app: () => JSX.Element): void;\n",
            ),
            (
                "nsh/desktop",
                "export interface WindowComponent {\n  (props: WindowProps): JSX.Element;\n  open(): void;\n}\n\
                 export interface MenuModule {\n  set(items: MenuItem[]): void;\n}\n\
                 export declare const Window: WindowComponent;\n\
                 export declare const Menu: MenuModule;\n",
            ),
            (
                "nsh/base",
                "export declare const Menu: ((props: MenuProps) => JSX.Element);\n",
            ),
        ]);
        assert_eq!(table.modules("View"), Some(&["nsh".to_owned()][..]));
        assert!(table.modules("Image").is_some());
        assert_eq!(
            table.modules("Window"),
            Some(&["nsh/desktop".to_owned()][..])
        );
        // Modules that are not components, and lowercase functions, are not.
        assert_eq!(table.modules("Clipboard"), None);
        assert_eq!(table.modules("mount"), None);
        // `Menu` is a component of nsh/base only; nsh/desktop's is a module.
        assert_eq!(table.modules("Menu"), Some(&["nsh/base".to_owned()][..]));
        assert_eq!(
            table.import_line("Window").as_deref(),
            Some("`import { Window } from \"nsh/desktop\"`")
        );
    }

    #[test]
    fn typos_and_their_components() {
        let names = ["View", "Text", "Button", "Checkbox", "Scroll"];
        assert_eq!(nearest("Buton", names.into_iter()), Some("Button"));
        assert_eq!(nearest("CheckBox", names.into_iter()), Some("Checkbox"));
        assert_eq!(nearest("Veiw", names.into_iter()), Some("View"));
        assert_eq!(nearest("Viw", names.into_iter()), Some("View"));
        assert_eq!(nearest("Sidebar", names.into_iter()), None);
    }

    #[test]
    fn modules_of_declaration_files() {
        let types = Path::new("/app/.nsh/types");
        let of = |p: &str| module_of(types, &types.join(p));
        assert_eq!(of("nsh/index.d.ts").as_deref(), Some("nsh"));
        assert_eq!(of("nsh/base.d.ts").as_deref(), Some("nsh/base"));
        assert_eq!(of("nsh/base/plot.d.ts").as_deref(), Some("nsh/base/plot"));
        assert_eq!(of("nsh-icon.d.ts").as_deref(), Some("nsh-icon"));
        assert_eq!(of("readme.md"), None);
    }
}
