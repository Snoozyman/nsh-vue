//! `nsh-lang-vue`: the compiler NSH runs on each `.vue` file an app
//! imports (a language nshm's binary). `nsh-lang-vue compile <file>` writes
//! `{ "code": <TSX>, "map": <source map> }` to stdout, or the file's errors
//! to stderr (`file:line:column: message`) and exits with 1.

use std::process::ExitCode;

/// The versions of NSH's language protocol this compiler speaks
/// (`NSH_LANGUAGE_PROTOCOL`).
const PROTOCOLS: &[u32] = &[1];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [command, file] = args.as_slice() else {
        eprintln!("usage: nsh-lang-vue compile <file.vue>");
        return ExitCode::from(2);
    };
    if command != "compile" {
        eprintln!(
            "nsh-lang-vue: unknown command {command:?} (usage: nsh-lang-vue compile <file.vue>)"
        );
        return ExitCode::from(2);
    }
    if let Ok(protocol) = std::env::var("NSH_LANGUAGE_PROTOCOL")
        && !protocol.parse().is_ok_and(|p: u32| PROTOCOLS.contains(&p))
    {
        eprintln!(
            "nsh-lang-vue {}: this NSH speaks language protocol {protocol}; update nsh-vue (`nsh update nsh-vue`)",
            env!("CARGO_PKG_VERSION")
        );
        return ExitCode::from(1);
    }
    let source = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{file}: cannot read it: {e}");
            return ExitCode::from(1);
        }
    };
    match nsh_vue::compile(&source, file) {
        Ok(compiled) => {
            let map: serde_json::Value =
                serde_json::from_str(&compiled.map).unwrap_or(serde_json::Value::Null);
            println!(
                "{}",
                serde_json::json!({ "code": compiled.code, "map": map })
            );
            ExitCode::SUCCESS
        }
        Err(errors) => {
            eprint!("{}", nsh_vue::render(&source, file, &errors));
            ExitCode::from(1)
        }
    }
}
