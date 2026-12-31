use crate::{shell::Shell, syntax::Result, system};
use std::path::Path;

pub const NAMES: &[&str] = &[
    ":",
    "true",
    "false",
    "exit",
    "return",
    "break",
    "continue",
    "exec",
    "cd",
    "pwd",
    "export",
    "readonly",
    "unset",
    "typeset",
    "set",
    "shift",
    ".",
    "eval",
    "read",
    "wait",
    "jobs",
    "fg",
    "bg",
    "getopts",
    "command",
    "umask",
    "bosh-credential",
    "bosh-env",
    "bosh-plugin",
    "bosh-hook",
    "bosh-bind",
    "bosh-widget",
    "bosh-history",
    "bosh-prompt",
];

fn executable(name: &str, path: &str) -> Option<String> {
    if name.contains('/') {
        return (Path::new(name).is_file() && system::readable(name, libc::X_OK))
            .then(|| name.into());
    }
    path.split(':').find_map(|dir| {
        let candidate = Path::new(if dir.is_empty() { "." } else { dir }).join(name);
        let text = candidate.to_str()?;
        (candidate.is_file() && system::readable(text, libc::X_OK)).then(|| text.into())
    })
}

fn default_path() -> Result<String> {
    let size = unsafe { libc::confstr(libc::_CS_PATH, std::ptr::null_mut(), 0) };
    if size == 0 || size > 65536 {
        return Err("cannot obtain default utility path".into());
    }
    let mut bytes = vec![0u8; size];
    if unsafe { libc::confstr(libc::_CS_PATH, bytes.as_mut_ptr().cast(), size) } != size {
        return Err("cannot obtain default utility path".into());
    }
    bytes.pop();
    String::from_utf8(bytes).map_err(|_| "default utility path must be UTF-8".into())
}

impl Shell {
    pub fn command_builtin(&mut self, args: &[String]) -> Result<i32> {
        let mut index = 1;
        let mut query = None;
        let mut standard_path = false;
        while let Some(arg) = args.get(index) {
            if arg == "--" {
                index += 1;
                break;
            }
            if !arg.starts_with('-') || arg == "-" {
                break;
            }
            for flag in arg[1..].chars() {
                match flag {
                    'p' => standard_path = true,
                    'v' | 'V' => query = Some(flag),
                    _ => {
                        diagnostic!("bosh: command: unsupported option");
                        return Ok(2);
                    }
                }
            }
            index += 1;
        }
        let operands = &args[index..];
        if operands.is_empty() {
            return Ok(0);
        }
        let path = if standard_path {
            default_path()?
        } else {
            self.env.text("PATH")
        };
        if let Some(query) = query {
            let mut found = false;
            for name in operands {
                let kind = if self.functions.contains_key(name) {
                    Some("function")
                } else if NAMES.contains(&name.as_str()) {
                    Some("shell builtin")
                } else {
                    None
                };
                let resolved = if kind.is_some() {
                    Some(name.clone())
                } else {
                    executable(name, &path)
                };
                if let Some(resolved) = resolved {
                    found = true;
                    if query == 'v' {
                        outputln!("{resolved}");
                    } else if let Some(kind) = kind {
                        outputln!("{} is a {}", crate::terminal::safe(name), kind);
                    } else {
                        outputln!(
                            "{} is {}",
                            crate::terminal::safe(name),
                            crate::terminal::safe(&resolved)
                        );
                    }
                }
            }
            return Ok(i32::from(!found));
        }
        if self.depth >= 128 {
            return Err("execution nesting limit exceeded".into());
        }
        self.depth += 1;
        let result = if let Some(result) = self.builtin(operands) {
            result
        } else if standard_path {
            if let Some(path) = executable(&operands[0], &path) {
                let mut resolved = operands.to_vec();
                resolved[0] = path;
                self.external(&resolved)
            } else {
                diagnostic!("bosh: command: executable not found");
                Ok(127)
            }
        } else {
            self.external(operands)
        };
        self.depth -= 1;
        result
    }

    pub fn umask_builtin(&mut self, args: &[String]) -> Result<i32> {
        let mut symbolic = false;
        let mut index = 1;
        if args.get(index).is_some_and(|arg| arg == "-S") {
            symbolic = true;
            index += 1;
        }
        if args.get(index).is_some_and(|arg| arg == "--") {
            index += 1;
        }
        let old = unsafe { libc::umask(0) };
        unsafe { libc::umask(old) };
        if index == args.len() {
            if symbolic {
                let allowed = !old & 0o777;
                let text = [6, 3, 0].map(|shift| {
                    [(4, 'r'), (2, 'w'), (1, 'x')]
                        .into_iter()
                        .filter_map(|(bit, letter)| {
                            ((allowed >> shift) & bit != 0).then_some(letter)
                        })
                        .collect::<String>()
                });
                outputln!("u={},g={},o={}", text[0], text[1], text[2]);
            } else {
                outputln!("{:04o}", old);
            }
            return Ok(0);
        }
        if args.len() != index + 1 {
            diagnostic!("bosh: umask: expected one mode");
            return Ok(2);
        }
        let mode = &args[index];
        let mask = if !mode.is_empty() && mode.bytes().all(|c| (b'0'..=b'7').contains(&c)) {
            u32::from_str_radix(mode, 8).ok().filter(|n| *n <= 0o777)
        } else {
            symbolic_mask(mode, old as u32)
        };
        match mask {
            Some(mask) => {
                unsafe { libc::umask(mask as libc::mode_t) };
                Ok(0)
            }
            None => {
                diagnostic!("bosh: umask: invalid or unsupported mode");
                Ok(2)
            }
        }
    }
}

fn symbolic_mask(text: &str, old: u32) -> Option<u32> {
    let initial = !old & 0o777;
    let mut allowed = initial;
    for clause in text.split(',') {
        let mut chars = clause.chars().peekable();
        let mut who = 0;
        while let Some(c) = chars.peek() {
            who |= match c {
                'u' => 0o700,
                'g' => 0o070,
                'o' => 0o007,
                'a' => 0o777,
                _ => break,
            };
            chars.next();
        }
        if who == 0 {
            who = 0o777;
        }
        let mut actions = 0;
        while let Some(op) = chars.next() {
            if !matches!(op, '+' | '-' | '=') {
                return None;
            }
            actions += 1;
            let mut bits = 0;
            while let Some(c) = chars.peek() {
                bits |= match c {
                    'r' => 0o444,
                    'w' => 0o222,
                    'x' => 0o111,
                    'X' => {
                        if initial & 0o111 != 0 {
                            0o111
                        } else {
                            0
                        }
                    }
                    'u' | 'g' | 'o' => {
                        let shift = match c {
                            'u' => 6,
                            'g' => 3,
                            _ => 0,
                        };
                        let perm = (initial >> shift) & 7;
                        perm * 0o111
                    }
                    '+' | '-' | '=' => break,
                    _ => return None,
                };
                chars.next();
            }
            match op {
                '+' => allowed |= bits & who,
                '-' => allowed &= !(bits & who),
                '=' => allowed = (allowed & !who) | (bits & who),
                _ => unreachable!(),
            }
        }
        if actions == 0 {
            return None;
        }
    }
    Some(!allowed & 0o777)
}
