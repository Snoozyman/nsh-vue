//! `nsh-vue`: compiles an NSH app's `.vue` files to `.tsx` files beside
//! them, which NSH builds as the app's own TSX.
//!
//! - `nsh-vue build [dir]` compiles every `.vue` file under `dir` (the
//!   current directory by default) once, and exits with 1 on any error.
//! - `nsh-vue watch [dir]` does the same, then again whenever a `.vue` file
//!   changes, until stopped. Run it beside `nsh dev`.
//! - `nsh-vue compile <file.vue>` prints one file's TSX.
//!
//! A `.tsx` file nsh-vue wrote whose `.vue` file is gone is removed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use nsh_vue::files::{self, Outcome};

const USAGE: &str = "usage: nsh-vue build [dir] | nsh-vue watch [dir] | nsh-vue compile <file.vue>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["build"] => build(Path::new(".")),
        ["build", dir] => build(Path::new(dir)),
        ["watch"] => watch(Path::new(".")),
        ["watch", dir] => watch(Path::new(dir)),
        ["compile", file] => compile(file),
        ["--version" | "-V"] => {
            println!("nsh-vue {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// `path` as the user should read it: relative to `root` when inside it.
fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// Compiles the files of `changed` and removes `orphans`. Returns whether
/// every file compiled.
fn run(root: &Path, changed: &[PathBuf], orphans: &[PathBuf]) -> bool {
    let mut ok = true;
    for vue in changed {
        match files::compile_file(vue, &shown(root, vue)) {
            Ok(Outcome::Written(out)) => println!("wrote {}", shown(root, &out)),
            Ok(Outcome::Unchanged) => {}
            Err(errors) => {
                eprint!("{errors}");
                ok = false;
            }
        }
    }
    for orphan in orphans {
        if std::fs::remove_file(orphan).is_ok() {
            println!("removed {} (its .vue file is gone)", shown(root, orphan));
        }
    }
    ok
}

fn build(root: &Path) -> ExitCode {
    let (vue, orphans) = files::scan(root);
    let vue: Vec<PathBuf> = vue.into_iter().map(|(p, _)| p).collect();
    if run(root, &vue, &orphans) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn watch(root: &Path) -> ExitCode {
    let mut seen: HashMap<PathBuf, SystemTime> = HashMap::new();
    let mut first = true;
    loop {
        let (vue, orphans) = files::scan(root);
        let changed: Vec<PathBuf> = vue
            .iter()
            .filter(|(path, modified)| seen.get(path) != Some(modified))
            .map(|(path, _)| path.clone())
            .collect();
        if !changed.is_empty() || !orphans.is_empty() {
            run(root, &changed, &orphans);
        }
        seen = vue.into_iter().collect();
        if first {
            println!("watching {} for .vue changes", root.display());
            first = false;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn compile(file: &str) -> ExitCode {
    let source = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{file}: cannot read it: {e}");
            return ExitCode::from(1);
        }
    };
    match nsh_vue::compile(&source, file) {
        Ok(compiled) => {
            print!("{}", compiled.code);
            ExitCode::SUCCESS
        }
        Err(errors) => {
            eprint!("{}", nsh_vue::render(&source, file, &errors));
            ExitCode::from(1)
        }
    }
}
