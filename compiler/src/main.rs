//! `nsh-vue`: compiles an NSH app's `.vue` files to `.tsx` files beside
//! them, which NSH builds as the app's own TSX, and runs `nsh` on the app.
//!
//! - `nsh-vue <nsh command> [args…]` compiles the app's `.vue` files, then
//!   runs `nsh <nsh command> [args…]` (`$NSH`, or `nsh` on the path) and
//!   exits as it does: `nsh-vue dev`, `nsh-vue test`, `nsh-vue build`,
//!   `nsh-vue package`… While `nsh dev` and `nsh run` run, a changed `.vue`
//!   file is compiled again, and NSH's hot reload takes the new `.tsx`.
//! - `nsh-vue init [dir]` creates an app whose app is `App.vue`: `nsh init`,
//!   then the runtime (`nsh add`), then `App.vue` and `App.test.ts` in place
//!   of the `App.tsx` and `App.test.tsx` that `nsh init` wrote.
//! - `nsh-vue check [args…]` runs `nsh check` and shows its errors in
//!   compiled files at their `.vue` lines.
//! - `nsh-vue watch [dir]` compiles, then again on each change, until
//!   stopped, without running `nsh`.
//! - `nsh-vue compile [dir]` compiles once without running `nsh`;
//!   `nsh-vue compile <file.vue>` prints one file's TSX.
//!
//! The `.vue` files compiled are those under the app's directory: the
//! nearest one with `nsh.json` at or above the current directory. A `.tsx`
//! file nsh-vue wrote whose `.vue` file is gone is removed.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};
use std::time::{Duration, SystemTime};

use nsh_vue::files::{self, Outcome};
use nsh_vue::layout::Layout;

const USAGE: &str = "\
usage: nsh-vue <nsh command> [args…]   compile the .vue files, then run `nsh <command>`
                                       (dev and run compile again on each change)
       nsh-vue init [dir] [--name <name>] [--runtime <dir>]
                                       an app of .vue files: `nsh init`, the runtime
                                       (from GitHub, or the checkout at <dir>) and App.vue
       nsh-vue check [args…]           `nsh check`, its errors at their .vue lines
       nsh-vue watch [dir]             compile on each change, without nsh
       nsh-vue compile [dir]           compile once, without nsh
       nsh-vue compile <file.vue>      print one file's TSX";

/// The `nsh` commands that run until stopped, with hot reload: nsh-vue
/// compiles changed `.vue` files while they run.
const LONG_RUNNING: &[&str] = &["dev", "run"];

/// The `nsh` commands that need no compiled files.
const NO_COMPILE: &[&str] = &[
    "help",
    "keygen",
    "upgrade",
    "component",
    "certify",
    "verify",
    "revoke",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["--help" | "-h"] => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        ["--version" | "-V"] => {
            println!("nsh-vue {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["watch"] => watch(Path::new(".")),
        ["watch", dir] => watch(Path::new(dir)),
        ["compile"] => compile_dir(Path::new(".")),
        ["compile", file] if file.ends_with(".vue") => compile(file),
        ["compile", dir] => compile_dir(Path::new(dir)),
        ["check", rest @ ..] => check(&app_dir(), rest),
        ["init", rest @ ..] => init(rest),
        [command, rest @ ..] if !command.starts_with('-') => nsh(command, rest),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// The app's directory: the nearest one with `nsh.json` at or above the
/// current directory, else the current directory.
fn app_dir() -> PathBuf {
    nsh_vue::components::app_root(Path::new(".")).unwrap_or_else(|| PathBuf::from("."))
}

/// `path` as the user should read it: relative to `root` when inside it.
fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// Compiles the files of `changed` where `layout` puts them and removes
/// `orphans`. Returns whether every file compiled.
fn run(layout: &Layout, changed: &[PathBuf], orphans: &[PathBuf]) -> bool {
    let root = layout.root();
    let mut ok = true;
    // Read again each time: NSH rewrites the declarations when the app's
    // nsh or nshm change.
    let components = if changed.is_empty() {
        None
    } else {
        nsh_vue::Components::of_app(root)
    };
    for vue in changed {
        match files::compile_file(layout, vue, &shown(root, vue), components.as_ref()) {
            Ok(Outcome::Written(out)) => println!("wrote {}", shown(root, &out)),
            Ok(Outcome::Unchanged) => {}
            Err(errors) => {
                eprint!("{errors}");
                ok = false;
            }
        }
    }
    for orphan in orphans {
        let why = if layout.source_of(orphan).exists() {
            "its .vue file compiles to the outDir"
        } else {
            "its .vue file is gone"
        };
        if std::fs::remove_file(orphan).is_ok() {
            println!("removed {} ({why})", shown(root, orphan));
        }
    }
    ok
}

/// The `.vue` files of an app as last compiled, to compile only those that
/// changed since.
#[derive(Default)]
struct Seen {
    vue: HashMap<PathBuf, SystemTime>,
    /// Where they were compiled to.
    layout: Option<Layout>,
    /// Whether the editor files were written.
    synced: bool,
}

impl Seen {
    /// Compiles the files that changed since the last call (all of them on
    /// the first). Returns whether they all compiled.
    fn compile(&mut self, root: &Path) -> bool {
        self.sync_editor(root);
        self.compile_vue(root)
    }

    /// Writes the editor files (`.nsh-vue/`, and what the app's
    /// `tsconfig.json` lacks) once, when `root` is an app's directory.
    fn sync_editor(&mut self, root: &Path) {
        if std::mem::replace(&mut self.synced, true) || !root.join("nsh.json").is_file() {
            return;
        }
        let report = nsh_vue::editor::sync(root);
        for file in report.written {
            println!("wrote {file}");
        }
        for note in report.notes {
            eprintln!("note: {note}");
        }
    }

    fn compile_vue(&mut self, root: &Path) -> bool {
        // Read again each time, so an edited `nsh-vue.json` takes effect.
        let layout = match Layout::of_app(root) {
            Ok(layout) => layout,
            Err(error) => {
                eprintln!("{error}");
                return false;
            }
        };
        if self.layout.as_ref() != Some(&layout) {
            // Another outDir: every file is written again, to it.
            self.vue.clear();
            self.layout = Some(layout.clone());
        }
        let (vue, orphans) = files::scan(&layout);
        let changed: Vec<PathBuf> = vue
            .iter()
            .filter(|(path, modified)| self.vue.get(path) != Some(modified))
            .map(|(path, _)| path.clone())
            .collect();
        let paths: Vec<PathBuf> = vue.iter().map(|(path, _)| path.clone()).collect();
        self.vue = vue.into_iter().collect();
        let ok = changed.is_empty() && orphans.is_empty() || run(&layout, &changed, &orphans);
        match files::write_index(&layout, &paths) {
            Ok(written) => {
                for file in written {
                    println!("wrote {file}");
                }
                ok
            }
            Err(error) => {
                eprintln!("{error}");
                false
            }
        }
    }
}

fn compile_dir(root: &Path) -> ExitCode {
    if Seen::default().compile(root) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// Compiles `root` again on each change, until `child` (when given) ends,
/// or forever. Returns how the child ended.
fn watch_until(
    root: &Path,
    mut seen: Seen,
    mut child: Option<std::process::Child>,
) -> Option<ExitStatus> {
    loop {
        if let Some(child) = &mut child {
            match child.try_wait() {
                Ok(Some(status)) => return Some(status),
                Ok(None) => {}
                Err(_) => return None,
            }
        }
        seen.compile(root);
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn watch(root: &Path) -> ExitCode {
    let mut seen = Seen::default();
    seen.compile(root);
    println!("watching {} for .vue changes", root.display());
    exit_code(watch_until(root, seen, None))
}

/// The `nsh` to run: `$NSH`, or `nsh` on the path.
fn nsh_program() -> OsString {
    std::env::var_os("NSH").unwrap_or_else(|| "nsh".into())
}

fn cannot_run(e: std::io::Error) -> ExitCode {
    eprintln!(
        "cannot run {}: {e} (set NSH to nsh's path)",
        Path::new(&nsh_program()).display()
    );
    ExitCode::from(1)
}

fn exit_code(status: Option<ExitStatus>) -> ExitCode {
    match status.and_then(|s| s.code()) {
        Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        None => ExitCode::from(1),
    }
}

/// Compiles the app, then runs `nsh <command> <args>`; while a long-running
/// command runs, compiles changed `.vue` files again.
fn nsh(command: &str, args: &[&str]) -> ExitCode {
    let mut seen = Seen::default();
    let root = app_dir();
    let long_running = LONG_RUNNING.contains(&command);
    if !NO_COMPILE.contains(&command) && !seen.compile(&root) && !long_running {
        // `nsh dev` still starts: the next save that compiles reloads it.
        return ExitCode::from(1);
    }
    let child = match Command::new(nsh_program()).arg(command).args(args).spawn() {
        Ok(child) => child,
        Err(e) => return cannot_run(e),
    };
    if long_running {
        exit_code(watch_until(&root, seen, Some(child)))
    } else {
        let mut child = child;
        exit_code(child.wait().ok())
    }
}

/// Compiles the app, then runs `nsh check <args>` in it, its errors in
/// compiled files shown at their `.vue` lines.
fn check(root: &Path, args: &[&str]) -> ExitCode {
    if !Seen::default().compile(root) {
        return ExitCode::from(1);
    }
    let output = match Command::new(nsh_program())
        .arg("check")
        .args(args)
        .current_dir(root)
        .output()
    {
        Ok(output) => output,
        Err(e) => return cannot_run(e),
    };
    let mut errors = nsh_vue::check::Errors::new(root);
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        println!("{}", errors.line(line));
    }
    for line in String::from_utf8_lossy(&output.stderr).lines() {
        eprintln!("{}", errors.line(line));
    }
    exit_code(Some(output.status))
}

/// Where `nsh-vue init` takes the runtime from without `--runtime`, at
/// this compiler's minor version (`@^0.4.0`): the runtime the compiled
/// files are written for.
fn runtime_source() -> String {
    format!("github:Snoozyman/nsh-vue@^{}", env!("CARGO_PKG_VERSION"))
}

/// The app `nsh-vue init` writes: `nsh init`'s counter, as a `.vue` file.
const STARTER_APP: &str = r#"<script setup lang="ts">
import { Text, View } from "nsh";
import { ref } from "vue";

const count = ref(0);
</script>

<template>
  <View
    class="flex-1 pt-[env(safe-area-inset-top)] pr-[env(safe-area-inset-right)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)] items-center justify-center gap-4 bg-background"
  >
    <Text class="text-3xl font-semibold text-foreground">{{ count }}</Text>
    <View role="button" class="rounded-(--radius) bg-primary px-5 py-3 active:bg-primary/90" @press="count++">
      <Text class="text-lg text-primary-foreground">Tap</Text>
    </View>
  </View>
</template>
"#;

const STARTER_TEST: &str = r#"import { expect, open, test } from "nsh/test";

// App.tsx is compiled from App.vue: run the tests with `nsh-vue test`.
test("counts taps", async () => {
  const app = await open("./App.tsx");
  expect(app.texts()).toContain("0");
  await app.press("Tap");
  await app.press("Tap");
  expect(app.texts()).toContain("2");
});
"#;

/// `nsh-vue init [dir] [--name <name>] [--runtime <dir>]`: `nsh init` of a
/// TSX app, the runtime added to it, and `App.vue` and `App.test.ts` in
/// place of the `App.tsx` and `App.test.tsx` that `nsh init` wrote. Files
/// that were there before are kept; a directory that is an app already
/// (`nsh.json`) is refused.
fn init(args: &[&str]) -> ExitCode {
    let mut dir: Option<&str> = None;
    let mut runtime: Option<&str> = None;
    let mut pass: Vec<&str> = Vec::new();
    let mut rest = args.iter().copied();
    while let Some(arg) = rest.next() {
        match arg {
            "--runtime" => match rest.next() {
                Some(path) => runtime = Some(path),
                None => return init_usage("--runtime needs the directory of an nsh-vue checkout"),
            },
            "--name" => match rest.next() {
                Some(name) => pass.extend(["--name", name]),
                None => return init_usage("--name needs a name"),
            },
            _ if arg.starts_with("--name=") => pass.push(arg),
            "-v" | "--verbose" => pass.push(arg),
            "-h" | "--help" => {
                println!("{INIT_USAGE}");
                return ExitCode::SUCCESS;
            }
            _ if arg.starts_with("--template") || arg.starts_with("--nsh-source") => {
                return init_usage(
                    "nsh-vue init makes a TSX app, whose components are .vue files; for a Rust app run `nsh init`",
                );
            }
            _ if arg.starts_with('-') => return init_usage(&format!("unknown option {arg}")),
            _ if dir.is_none() => dir = Some(arg),
            _ => return init_usage(&format!("one directory only, not also {arg}")),
        }
    }
    let dir = PathBuf::from(dir.unwrap_or("."));
    // Relative to where nsh-vue runs, not to the app, where `nsh add` runs.
    let runtime = match runtime.map(std::fs::canonicalize).transpose() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("--runtime {}: {e}", runtime.unwrap_or_default());
            return ExitCode::from(1);
        }
    };
    if dir.join("nsh.json").exists() {
        eprintln!(
            "{} already has an app (nsh.json); to write its components as .vue files, add the runtime: `nsh add {}`",
            dir.display(),
            runtime_source()
        );
        return ExitCode::from(1);
    }
    let had = |name: &str| dir.join(name).exists();
    let (had_tsx, had_test, had_vue) = (had("App.tsx"), had("App.test.tsx"), had("App.vue"));

    let status = Command::new(nsh_program())
        .arg("init")
        .arg(&dir)
        .args(&pass)
        .args(["--template", "ts"])
        .status();
    match status {
        Err(e) => return cannot_run(e),
        Ok(status) if !status.success() => return exit_code(Some(status)),
        Ok(_) => {}
    }

    // Before `nsh add`, which can fail (offline): the app is then whole but
    // for the runtime, and a second `nsh-vue init` would be refused.
    let write = |name: &str, contents: &str| -> bool {
        match std::fs::write(dir.join(name), contents) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("cannot write {name}: {e}");
                false
            }
        }
    };
    // What `nsh init` wrote in this run gives way to the .vue app.
    if !had_tsx {
        let _ = std::fs::remove_file(dir.join("App.tsx"));
        if !had_vue && !write("App.vue", STARTER_APP) {
            return ExitCode::from(1);
        }
        if !ignore_compiled_app(&dir) {
            return ExitCode::from(1);
        }
        // The starter test tests the starter app, not one that was there.
        if !had_test {
            let _ = std::fs::remove_file(dir.join("App.test.tsx"));
            if !had("App.test.ts") && !write("App.test.ts", STARTER_TEST) {
                return ExitCode::from(1);
            }
        }
    } else {
        eprintln!(
            "note: kept the App.tsx that was there, which stays the app; App.vue is the app only without one"
        );
    }

    // Compiled components out of sight, in `.nsh-vue/`, which ignores
    // itself in git (App.tsx still goes beside App.vue: NSH starts there).
    if !had("nsh-vue.json") && !write("nsh-vue.json", "{ \"outDir\": \".nsh-vue/out\" }\n") {
        return ExitCode::from(1);
    }

    let mut add = Command::new(nsh_program());
    add.arg("add").current_dir(&dir);
    let source = match &runtime {
        Some(path) => {
            add.arg("--path").arg(path);
            format!("--path {}", path.display())
        }
        None => {
            add.arg(runtime_source());
            runtime_source()
        }
    };
    match add.status() {
        Err(e) => return cannot_run(e),
        Ok(status) if !status.success() => {
            eprintln!(
                "the app is made, but the runtime could not be added: run `nsh add {source}` in {}, then `nsh-vue dev`",
                dir.display()
            );
            return exit_code(Some(status));
        }
        Ok(_) => {}
    }

    if !Seen::default().compile(&dir) {
        return ExitCode::from(1);
    }
    let cd = if dir == Path::new(".") {
        String::new()
    } else {
        format!("cd {} && ", dir.display())
    };
    println!("→ run it with `{cd}nsh-vue dev`, test it with `nsh-vue test`");
    ExitCode::SUCCESS
}

const INIT_USAGE: &str = "\
usage: nsh-vue init [dir] [--name <name>] [--runtime <dir>]
  Creates an app in <dir> (default: here) whose app is App.vue: `nsh init`
  of a TSX app, the runtime added with `nsh add`, and App.vue and
  App.test.ts in place of nsh init's App.tsx and App.test.tsx.
  --name <name>     the app's display name (passed on to `nsh init`)
  --runtime <dir>   add the nsh-vue checkout at <dir> instead of GitHub's";

fn init_usage(why: &str) -> ExitCode {
    eprintln!("{why}\n{INIT_USAGE}");
    ExitCode::from(2)
}

/// Lists the compiled `App.tsx` in the app's `.gitignore`.
fn ignore_compiled_app(dir: &Path) -> bool {
    let path = dir.join(".gitignore");
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.lines().any(|line| line.trim() == "/App.tsx") {
        return true;
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str("# Compiled from App.vue by nsh-vue.\n/App.tsx\n");
    match std::fs::write(&path, text) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("cannot write .gitignore: {e}");
            false
        }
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
    // As it is written in its app: the way back from an outDir.
    let place = std::fs::canonicalize(file).ok().and_then(|path| {
        let root = nsh_vue::components::app_root(path.parent()?)?;
        Some((Layout::of_app(&root).ok()?, path))
    });
    let back = place.as_ref().and_then(|(layout, path)| layout.back(path));
    let entry = place
        .as_ref()
        .and_then(|(layout, path)| layout.entry_dir(path));
    let tail = place
        .as_ref()
        .map_or("", |(layout, path)| layout.tail(path));
    match nsh_vue::compile_to(&source, file, None, back.as_deref(), entry.as_deref()) {
        Ok(compiled) => {
            print!("{}{tail}", compiled.code);
            ExitCode::SUCCESS
        }
        Err(errors) => {
            eprint!("{}", nsh_vue::render(&source, file, &errors));
            ExitCode::from(1)
        }
    }
}
