//! `nsh-vue`: compiles an NSH app's `.vue` files to `.tsx` files beside
//! them, which NSH builds as the app's own TSX.
//!
//! - `nsh-vue build [dir]` compiles every `.vue` file under `dir` (the
//!   current directory by default) once, and exits with 1 on any error.
//! - `nsh-vue watch [dir]` does the same, then again whenever a `.vue` file
//!   changes, until stopped. Run it beside `nsh dev`.
//! - `nsh-vue check [dir]` builds, then runs `nsh check` (`$NSH`, or `nsh`
//!   on the path) and shows its errors in compiled files at their `.vue`
//!   lines.
//! - `nsh-vue compile <file.vue>` prints one file's TSX.
//!
//! A `.tsx` file nsh-vue wrote whose `.vue` file is gone is removed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use nsh_vue::files::{self, Outcome};

const USAGE: &str = "usage: nsh-vue build [dir] | nsh-vue watch [dir] | nsh-vue check [dir] | nsh-vue compile <file.vue>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["build"] => build(Path::new(".")),
        ["build", dir] => build(Path::new(dir)),
        ["watch"] => watch(Path::new(".")),
        ["watch", dir] => watch(Path::new(dir)),
        ["check"] => check(Path::new(".")),
        ["check", dir] => check(Path::new(dir)),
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
    // Read again each time: NSH rewrites the declarations when the app's
    // nsh or nshm change.
    let components = if changed.is_empty() {
        None
    } else {
        nsh_vue::Components::of_app(root)
    };
    for vue in changed {
        match files::compile_file(vue, &shown(root, vue), components.as_ref()) {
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

/// Compiles the app, then runs `nsh check` in it (`$NSH`, or `nsh` on the
/// path), its errors in compiled files shown at their `.vue` lines.
fn check(root: &Path) -> ExitCode {
    let (vue, orphans) = files::scan(root);
    let vue: Vec<PathBuf> = vue.into_iter().map(|(p, _)| p).collect();
    if !run(root, &vue, &orphans) {
        return ExitCode::from(1);
    }
    let nsh = std::env::var_os("NSH").unwrap_or_else(|| "nsh".into());
    let output = match std::process::Command::new(&nsh)
        .arg("check")
        .current_dir(root)
        .output()
    {
        Ok(output) => output,
        Err(e) => {
            eprintln!(
                "cannot run {}: {e} (set NSH to nsh's path)",
                Path::new(&nsh).display()
            );
            return ExitCode::from(1);
        }
    };
    let mut errors = nsh_vue::check::Errors::new(root);
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        println!("{}", errors.line(line));
    }
    for line in String::from_utf8_lossy(&output.stderr).lines() {
        eprintln!("{}", errors.line(line));
    }
    match output.status.code() {
        Some(0) => ExitCode::SUCCESS,
        Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        None => ExitCode::from(1),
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
