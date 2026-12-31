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
mod getopts;
mod history;
mod interactive;
mod jobs;
mod plugins;
mod prompt;
mod shell;
mod startup;
mod syntax;
mod system;
mod terminal;
mod utility_builtins;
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
    let mut args = match std::env::args_os()
        .map(|s| s.into_string())
        .collect::<std::result::Result<Vec<_>, _>>()
    {
        Ok(args) => args,
        Err(_) => {
            diagnostic!("bosh: non-UTF-8 argument is not supported yet");
            return 2;
        }
    };
    let argv0 = if args.is_empty() {
        String::new()
    } else {
        args.remove(0)
    };
    if args.first().is_some_and(|s| s == "--version") {
        outputln!(
            "bosh {} (experimental; POSIX conformance incomplete)",
            env!("CARGO_PKG_VERSION")
        );
        return 0;
    }
    if args.first().is_some_and(|s| s == "--help") {
        outputln!(
            "usage: bosh [-l|--login] [--noprofile] [-i] [--init-plugin PATH] [-c COMMAND [NAME [ARG...]] | -s [ARG...] | [--] FILE [ARG...]]\nLogin mode loads bosh-specific profiles; ordinary scripts and -c do not load startup files."
        );
        return 0;
    }
    let login = argv0.starts_with('-');
    let options = match startup::Options::parse(&args, login, io::stdin().is_terminal()) {
        Ok(options) => options,
        Err(error) => {
            diagnostic!("bosh: {error}");
            return 2;
        }
    };
    let mut shell = Shell::new();
    if let Some(name) = &options.name {
        shell.name = name.clone();
    } else if login {
        shell.name = argv0;
    }
    shell.args = options.args.clone();
    shell.interactive = options.interactive;
    if shell.interactive {
        system::interactive_signals();
    }
    match startup::initialize(&mut shell, &options) {
        Ok(code) => {
            if let Flow::Exit(status) = shell.flow {
                return status;
            }
            if code != 0 {
                return code;
            }
        }
        Err(error) => {
            diagnostic!("bosh: startup: {error}");
            return 2;
        }
    }
    let input = match options.input {
        startup::Input::Command(code) => Some(code),
        startup::Input::File(file) => {
            shell.source = file.clone();
            match std::fs::read_to_string(file) {
                Ok(text) => Some(text),
                Err(error) => {
                    diagnostic!("bosh: cannot read script ({:?})", error.kind());
                    return 126;
                }
            }
        }
        startup::Input::Stdin if shell.interactive => None,
        startup::Input::Stdin => Some(read_stdin()),
    };
    if let Some(text) = input {
        match shell.run(&text) {
            Ok(code) => match shell.flow {
                Flow::Exit(status) => status,
                _ => code,
            },
            Err(error) => {
                diagnostic!("bosh: {error}");
                2
            }
        }
    } else {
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
