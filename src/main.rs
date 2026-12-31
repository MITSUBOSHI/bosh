macro_rules! outputln {
    ($($arg:tt)*) => { crate::system::print(1, format_args!($($arg)*), true) };
}
macro_rules! diagnostic {
    ($($arg:tt)*) => { crate::system::print(2, format_args!("{}", crate::terminal::safe(&format!($($arg)*))), true) };
}
mod builtins;
mod credentials;
mod direnv;
mod environment;
mod expand;
mod history;
mod interactive;
mod jobs;
mod plugins;
mod prompt;
mod shell;
mod syntax;
mod system;
mod terminal;
use shell::{Flow, Shell};
use std::io::{self, IsTerminal, Read};
fn main() {
    std::process::exit(entry());
}
fn entry() -> i32 {
    if system::privilege_mismatch() {
        diagnostic!("bosh: refusing elevated effective credentials");
        return 126;
    }
    if std::env::vars_os().any(|(k, v)| k.into_string().is_err() || v.into_string().is_err()) {
        diagnostic!("bosh: non-UTF-8 environment is not supported yet");
        return 2;
    }
    let args = match std::env::args_os()
        .skip(1)
        .map(|s| s.into_string())
        .collect::<std::result::Result<Vec<_>, _>>()
    {
        Ok(args) => args,
        Err(_) => {
            diagnostic!("bosh: non-UTF-8 argument is not supported yet");
            return 2;
        }
    };
    if args.first().is_some_and(|s| s == "--version") {
        outputln!(
            "bosh {} (development; POSIX conformance incomplete)",
            env!("CARGO_PKG_VERSION")
        );
        return 0;
    }
    if args.first().is_some_and(|s| s == "--help") {
        outputln!(
            "usage: bosh [-c COMMAND [NAME [ARG...]]] | [FILE [ARG...]] | -i | --init-plugin PATH -i | -s\nDevelopment shell. No startup files or history are loaded automatically."
        );
        return 0;
    }
    let init_plugin = if args.first().is_some_and(|s| s == "--init-plugin") {
        if args.len() != 3 || args[2] != "-i" {
            diagnostic!("bosh: usage: --init-plugin PATH -i");
            return 2;
        }
        Some(args[1].clone())
    } else {
        None
    };
    let args = if init_plugin.is_some() {
        &args[2..]
    } else {
        &args[..]
    };
    let mut shell = Shell::new();
    let input = match args.first().map(String::as_str) {
        Some("-c") => {
            let Some(code) = args.get(1) else {
                diagnostic!("bosh: -c requires a command");
                return 2;
            };
            if let Some(name) = args.get(2) {
                shell.name = name.clone();
                shell.args = args[3..].to_vec();
            }
            Some(code.clone())
        }
        Some("-i") => None,
        Some("-s") => {
            shell.args = args[1..].to_vec();
            if io::stdin().is_terminal() {
                None
            } else {
                Some(read_stdin())
            }
        }
        Some(file) if !file.starts_with('-') => {
            shell.name = file.into();
            shell.source = file.into();
            shell.args = args[1..].to_vec();
            match std::fs::read_to_string(file) {
                Ok(text) => Some(text),
                Err(e) => {
                    diagnostic!("bosh: cannot read script ({:?})", e.kind());
                    return 126;
                }
            }
        }
        None => {
            if io::stdin().is_terminal() {
                None
            } else {
                Some(read_stdin())
            }
        }
        _ => {
            diagnostic!("bosh: unsupported option");
            return 2;
        }
    };
    if let Some(text) = input {
        match shell.run(&text) {
            Ok(c) => match shell.flow {
                Flow::Exit(code) => code,
                _ => c,
            },
            Err(e) => {
                diagnostic!("bosh: {e}");
                2
            }
        }
    } else {
        shell.interactive = true;
        system::interactive_signals();
        if let Some(path) = init_plugin {
            match shell.plugin_command(&["bosh-plugin".into(), "load".into(), path]) {
                Ok(code) => {
                    if let Flow::Exit(status) = shell.flow {
                        return status;
                    }
                    if code != 0 {
                        return code;
                    }
                }
                Err(e) => {
                    diagnostic!("bosh: startup: {e}");
                    return 2;
                }
            }
        }
        interactive::run(&mut shell)
    }
}
fn read_stdin() -> String {
    let mut text = String::new();
    if io::stdin().read_to_string(&mut text).is_err() {
        diagnostic!("bosh: cannot read UTF-8 input");
        std::process::exit(2);
    }
    text
}

#[cfg(test)]
mod diagnostic_tests {
    #[test]
    fn untrusted_text_is_escaped() {
        if std::env::var_os("BOSH_DIAGNOSTIC_TEST_CHILD").is_some() {
            diagnostic!(
                "bosh: {}",
                "\u{1b}]52;c;data\u{7}\u{61c}\u{200e}\u{200f}\u{202e}\u{2066}"
            );
            return;
        }
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "diagnostic_tests::untrusted_text_is_escaped",
                "--nocapture",
            ])
            .env("BOSH_DIAGNOSTIC_TEST_CHILD", "1")
            .output()
            .unwrap();
        assert!(result.status.success());
        assert_eq!(
            String::from_utf8(result.stderr).unwrap(),
            "bosh: \\u{1b}]52;c;data\\u{7}\\u{61c}\\u{200e}\\u{200f}\\u{202e}\\u{2066}\n"
        );
    }
}
