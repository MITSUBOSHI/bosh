mod builtins;
mod direnv;
mod environment;
mod expand;
mod jobs;
mod shell;
mod syntax;
mod system;
use shell::{Flow, Shell};
use std::io::{self, IsTerminal, Read, Write};
fn main() {
    std::process::exit(entry());
}
fn entry() -> i32 {
    if system::privilege_mismatch() {
        eprintln!("bosh: refusing elevated effective credentials");
        return 126;
    }
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|s| s == "--version") {
        println!(
            "bosh {} (development; POSIX conformance incomplete)",
            env!("CARGO_PKG_VERSION")
        );
        return 0;
    }
    if args.first().is_some_and(|s| s == "--help") {
        println!(
            "usage: bosh [-c COMMAND [NAME [ARG...]]] | [FILE [ARG...]] | -i | -s\nDevelopment shell. No startup files or history are loaded automatically."
        );
        return 0;
    }
    let mut shell = Shell::new();
    let input = match args.first().map(String::as_str) {
        Some("-c") => {
            let Some(code) = args.get(1) else {
                eprintln!("bosh: -c requires a command");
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
                    eprintln!("bosh: cannot read script ({:?})", e.kind());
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
            eprintln!("bosh: unsupported option");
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
                eprintln!("bosh: {e}");
                2
            }
        }
    } else {
        shell.interactive = true;
        system::interactive_signals();
        let mut buffer = String::new();
        loop {
            shell.reap_jobs();
            eprint!("{}", if buffer.is_empty() { "bosh$ " } else { "> " });
            let _ = io::stderr().flush();
            let mut line = String::new();
            match io::stdin().read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                    buffer.clear();
                    continue;
                }
                Err(_) => break,
            }
            buffer.push_str(&line);
            match syntax::parse(&buffer) {
                Err(e)
                    if e.starts_with("incomplete")
                        || e.starts_with("expected then")
                        || e.starts_with("expected done")
                        || e.starts_with("expected fi")
                        || e.starts_with("expected }") =>
                {
                    continue;
                }
                Err(e) => {
                    eprintln!("bosh: {e}");
                    shell.status = 2;
                }
                Ok(node) => {
                    if let Err(e) = shell.eval(&node) {
                        eprintln!("bosh: {e}");
                        shell.status = 2;
                    }
                }
            }
            buffer.clear();
            if let Flow::Exit(c) = shell.flow {
                return c;
            }
            shell.flow = Flow::None;
        }
        shell.status
    }
}
fn read_stdin() -> String {
    let mut text = String::new();
    if io::stdin().read_to_string(&mut text).is_err() {
        eprintln!("bosh: cannot read UTF-8 input");
        std::process::exit(2);
    }
    text
}
