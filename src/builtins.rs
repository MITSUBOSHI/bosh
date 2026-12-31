use crate::{
    environment::Value,
    shell::{Flow, Shell, io_error},
    syntax::{self, Result},
    system,
};
use std::collections::BTreeMap;
impl Shell {
    pub fn builtin(&mut self, args: &[String]) -> Option<Result<i32>> {
        let result = match args[0].as_str() {
            ":" | "true" => Ok(0),
            "false" => Ok(1),
            "exit" | "return" => {
                let code = match args.get(1) {
                    Some(s) => match s.parse::<i32>() {
                        Ok(n) => n & 255,
                        Err(_) => return Some(Err("numeric exit status required".into())),
                    },
                    None => self.status,
                };
                self.flow = if args[0] == "exit" {
                    Flow::Exit(code)
                } else {
                    Flow::Return(code)
                };
                Ok(code)
            }
            "break" => {
                self.flow = Flow::Break;
                Ok(0)
            }
            "continue" => {
                self.flow = Flow::Continue;
                Ok(0)
            }
            "exec" => {
                if args.len() == 1 {
                    self.retain_redirections = true;
                    Ok(0)
                } else {
                    use std::os::unix::process::CommandExt;
                    let mut command = std::process::Command::new(&args[1]);
                    command
                        .args(&args[2..])
                        .env_clear()
                        .envs(self.env.exports());
                    system::prepare_command(&mut command);
                    let e = command.exec();
                    let code = if e.kind() == std::io::ErrorKind::NotFound {
                        127
                    } else {
                        126
                    };
                    diagnostic!("bosh: exec failed ({:?})", e.kind());
                    self.flow = Flow::Exit(code);
                    Ok(code)
                }
            }
            "getopts" => self.getopts_builtin(args),
            "command" => self.command_builtin(args),
            "umask" => self.umask_builtin(args),
            "cd" => self.cd(args),
            "pwd" => match std::env::current_dir() {
                Ok(p) => {
                    outputln!("{}", p.display());
                    Ok(0)
                }
                Err(e) => Err(io_error(e)),
            },
            "export" | "readonly" => self.attributes(args),
            "unset" => {
                let mut result = Ok(0);
                for name in &args[1..] {
                    if name == "-v" {
                        continue;
                    }
                    if let Err(e) = self.env.unset(name, &self.source) {
                        result = Err(e);
                        break;
                    }
                }
                result
            }
            "typeset" => self.typeset(args),
            "set" => self.set(args),
            "shift" => match args.get(1).map(|s| s.parse::<usize>()).unwrap_or(Ok(1)) {
                Ok(n) if n <= self.args.len() => {
                    self.args.drain(..n);
                    Ok(0)
                }
                _ => Err("invalid shift count".into()),
            },
            "." => self.source_file(args),
            "eval" => self.run(&args[1..].join(" ")),
            "bosh-credential" => match self.credential_command(args) {
                Ok(code) => Ok(code),
                Err(error) => {
                    diagnostic!("bosh: {error}");
                    Ok(1)
                }
            },
            "bosh-env" => match self.inspect_env(args) {
                Ok(code) => Ok(code),
                Err(e) => {
                    diagnostic!("bosh: {e}");
                    Ok(1)
                }
            },
            "bosh-plugin" | "bosh-hook" => {
                let result = if args[0] == "bosh-plugin" {
                    self.plugin_command(args)
                } else {
                    self.hook_command(args)
                };
                match result {
                    Ok(code) => Ok(code),
                    Err(e) => {
                        diagnostic!("bosh: {e}");
                        Ok(1)
                    }
                }
            }
            "bosh-bind" | "bosh-widget" | "bosh-history" | "bosh-prompt" => {
                match self.interactive_command(args) {
                    Ok(code) => Ok(code),
                    Err(e) => {
                        diagnostic!("bosh: {e}");
                        Ok(1)
                    }
                }
            }
            "read" => self.read(args),
            "wait" => {
                let operands = if args.get(1).is_some_and(|arg| arg == "--") {
                    &args[2..]
                } else {
                    &args[1..]
                };
                let all = operands.is_empty();
                let pids = if all {
                    std::mem::take(&mut self.jobs)
                        .into_iter()
                        .flat_map(|j| j.pids)
                        .collect::<Vec<_>>()
                } else {
                    let parsed = operands
                        .iter()
                        .map(|s| s.parse::<i32>())
                        .collect::<std::result::Result<Vec<_>, _>>();
                    match parsed {
                        Ok(pids) if pids.iter().all(|pid| *pid >= 0) => pids,
                        _ => {
                            diagnostic!("bosh: invalid wait operand");
                            return Some(Ok(1));
                        }
                    }
                };
                let mut code = 0;
                for pid in pids {
                    if !all && !self.jobs.iter().any(|job| job.pids.contains(&pid)) {
                        diagnostic!("bosh: wait: pid is not a child of this shell");
                        code = 127;
                        continue;
                    }
                    code = system::wait(pid);
                    for j in &mut self.jobs {
                        j.pids.retain(|p| *p != pid);
                    }
                }
                self.jobs.retain(|j| !j.pids.is_empty());
                Ok(if all { 0 } else { code })
            }
            "jobs" | "fg" | "bg" => self.job_control(args),
            _ => return None,
        };
        Some(result)
    }
    fn cd(&mut self, args: &[String]) -> Result<i32> {
        let arg = args
            .iter()
            .skip(1)
            .find(|s| !matches!(s.as_str(), "--" | "-L" | "-P"));
        let target = match arg.map(String::as_str) {
            None => self.env.text("HOME"),
            Some("-") => self.env.text("OLDPWD"),
            Some(s) => s.into(),
        };
        let old = std::env::current_dir().map_err(io_error)?;
        if let Err(e) = std::env::set_current_dir(&target) {
            diagnostic!("bosh: cd: {:?}", e.kind());
            return Ok(1);
        }
        self.env
            .set("OLDPWD", Value::Scalar(old.to_string_lossy().into()), "cd")?;
        let new = std::env::current_dir()
            .map_err(io_error)?
            .to_string_lossy()
            .into_owned();
        self.env.set("PWD", Value::Scalar(new.clone()), "cd")?;
        for name in ["OLDPWD", "PWD"] {
            if let Some(v) = self.env.vars.get_mut(name) {
                v.exported = true;
            }
        }
        if arg.is_some_and(|s| s == "-") {
            outputln!("{new}");
        }
        Ok(0)
    }
    fn attributes(&mut self, args: &[String]) -> Result<i32> {
        let export = args[0] == "export";
        if args.len() == 1 || args.get(1).is_some_and(|s| s == "-p") {
            for (k, v) in &self.env.vars {
                if (export && v.exported) || (!export && v.readonly) {
                    if matches!(v.value, Value::Unset) {
                        outputln!("{} {}", args[0], k);
                    } else {
                        outputln!("{} {}={}", args[0], k, quote(&v.value.scalar()));
                    }
                }
            }
            return Ok(0);
        }
        for arg in &args[1..] {
            let key = if let Some((key, value)) = arg.split_once('=') {
                self.assign(key, value.into())?;
                key
            } else {
                arg
            };
            if !syntax::valid_name(key) {
                return Err("invalid variable name".into());
            }
            if !self.env.vars.contains_key(key) {
                self.env.set(key, Value::Unset, &self.source)?;
            }
            let v = self.env.vars.get_mut(key).unwrap();
            if export {
                if !matches!(v.value, Value::Scalar(_) | Value::Unset) {
                    return Err("arrays cannot be exported".into());
                }
                v.exported = true;
            } else {
                v.readonly = true;
            }
        }
        Ok(0)
    }
    fn typeset(&mut self, args: &[String]) -> Result<i32> {
        let kind = args.get(1).map(String::as_str).unwrap_or("");
        if !matches!(kind, "-a" | "-A") {
            return Err("supported typeset options: -a, -A".into());
        }
        for name in &args[2..] {
            if !syntax::valid_name(name) {
                return Err("invalid variable name".into());
            }
            self.env.set(
                name,
                if kind == "-a" {
                    Value::Array(Vec::new())
                } else {
                    Value::Map(BTreeMap::new())
                },
                &self.source,
            )?;
        }
        Ok(0)
    }
    fn set(&mut self, args: &[String]) -> Result<i32> {
        if args.len() == 1 {
            for (k, v) in &self.env.vars {
                if !matches!(v.value, Value::Unset) {
                    outputln!("{}={}", k, quote(&v.value.scalar()));
                }
            }
            return Ok(0);
        }
        let mut i = 1;
        while i < args.len() {
            if args[i] == "--" {
                self.args = args[i + 1..].to_vec();
                return Ok(0);
            }
            let on = args[i].starts_with('-');
            if !on && !args[i].starts_with('+') {
                self.args = args[i..].to_vec();
                return Ok(0);
            }
            if args[i] == "-o" || args[i] == "+o" {
                let option = args.get(i + 1).ok_or("set -o requires option")?;
                match option.as_str() {
                    "pipefail" => self.pipefail = on,
                    "errexit" => self.errexit = on,
                    "nounset" => self.nounset = on,
                    "noglob" => self.noglob = on,
                    _ => return Err("unsupported shell option".into()),
                }
                i += 2;
                continue;
            }
            for c in args[i][1..].chars() {
                match c {
                    'u' => self.nounset = on,
                    'e' => self.errexit = on,
                    'f' => self.noglob = on,
                    _ => return Err("unsupported set option".into()),
                }
            }
            i += 1;
        }
        Ok(0)
    }
    fn source_file(&mut self, args: &[String]) -> Result<i32> {
        let path = args.get(1).ok_or("file required")?;
        let path = if path.contains('/') {
            std::path::PathBuf::from(path)
        } else {
            self.env
                .text("PATH")
                .split(':')
                .map(|p| std::path::Path::new(if p.is_empty() { "." } else { p }).join(path))
                .find(|p| p.is_file())
                .ok_or("source file not found")?
        };
        let text = std::fs::read_to_string(&path).map_err(io_error)?;
        let old = std::mem::replace(&mut self.source, path.to_string_lossy().into_owned());
        let result = self.run(&text);
        self.source = old;
        if let Flow::Return(code) = self.flow {
            self.flow = Flow::None;
            Ok(code)
        } else {
            result
        }
    }
    fn inspect_env(&mut self, args: &[String]) -> Result<i32> {
        match args.get(1).map(String::as_str) {
            Some("sync-direnv") => self.sync_direnv(),
            Some("files") => Ok(self.list_env_files()),
            Some("show-file") => self.show_env_file(args),
            Some("edit-file") => self.edit_env_file(args),
            Some("explain") => {
                let key = args.get(2).ok_or("variable name required")?;
                if let Some(v) = self.env.vars.get(key) {
                    outputln!(
                        "name: {}\nvalue: [redacted]\nexported: {}\nreadonly: {}\nsource: {}",
                        safe(key),
                        v.exported,
                        v.readonly,
                        safe(&v.source)
                    );
                    Ok(0)
                } else {
                    outputln!("unset");
                    Ok(1)
                }
            }
            Some("history") => {
                let key = args.get(2).ok_or("variable name required")?;
                for (k, s) in &self.env.history {
                    if k == key {
                        outputln!("{}: {}", safe(k), safe(s));
                    }
                }
                Ok(0)
            }
            Some("list") => {
                for (k, v) in &self.env.vars {
                    outputln!("{}\t{}\t{}", safe(k), v.exported, safe(&v.source));
                }
                Ok(0)
            }
            _ => Err("usage: bosh-env list | explain NAME | history NAME | sync-direnv | files | show-file ID | edit-file ID".into()),
        }
    }
    fn read(&mut self, args: &[String]) -> Result<i32> {
        let raw = args.iter().any(|a| a == "-r");
        let mut bytes = Vec::new();
        let mut escaped = false;
        let mut complete = false;
        while let Some(byte) = system::read_byte(0).map_err(io_error)? {
            if !raw && !escaped && byte == b'\\' {
                escaped = true;
                continue;
            }
            if byte == b'\n' {
                if escaped {
                    escaped = false;
                    continue;
                }
                complete = true;
                break;
            }
            bytes.push(byte);
            escaped = false;
        }
        let line = String::from_utf8(bytes).map_err(|_| "non-UTF-8 input is not supported yet")?;
        let names = args
            .iter()
            .skip(1)
            .filter(|s| s.as_str() != "-r")
            .collect::<Vec<_>>();
        if names.is_empty() {
            return Err("read requires variable names".into());
        }
        let mut words = line.splitn(names.len(), char::is_whitespace);
        for name in names {
            self.assign(name, words.next().unwrap_or("").into())?;
        }
        Ok(if complete { 0 } else { 1 })
    }
}
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
pub fn safe(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            if c.is_control() {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}
