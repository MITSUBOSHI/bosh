use crate::{
    shell::Shell,
    syntax::{self, Result},
    system,
};
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::Read,
    os::unix::{
        fs::{MetadataExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::Path,
    process::Command,
};

const LIMIT: usize = 64 * 1024;

struct Profile {
    command: String,
    inherit: Vec<String>,
    env: BTreeMap<String, Source>,
    op: Option<String>,
}

enum Source {
    File {
        path: String,
        format: String,
        key: Option<String>,
    },
    OnePassword(String),
}

fn object<'a>(value: &'a Value, allowed: &[&str]) -> Result<&'a Map<String, Value>> {
    let obj = value.as_object().ok_or("expected profile object")?;
    if obj.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err("unknown credential profile field".into());
    }
    Ok(obj)
}
fn string<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a str> {
    obj.get(key)
        .and_then(Value::as_str)
        .ok_or("missing or invalid profile string".into())
}
fn absolute(path: &str) -> Result<String> {
    if !Path::new(path).is_absolute() || path.chars().any(char::is_control) {
        return Err("credential paths must be absolute and contain no controls".into());
    }
    Ok(path.into())
}
fn private_text(path: &str) -> Result<String> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC | libc::O_NOFOLLOW)
        .open(path)
        .map_err(|_| "cannot open credential file")?;
    let meta = file
        .metadata()
        .map_err(|_| "cannot inspect credential file")?;
    if !meta.is_file()
        || meta.mode() & 0o077 != 0
        || ![0, unsafe { libc::geteuid() }].contains(&meta.uid())
        || meta.len() > LIMIT as u64
    {
        return Err("credential file must be private, trusted, regular and at most 64 KiB".into());
    }
    let mut text = String::new();
    file.take((LIMIT + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|_| "cannot read UTF-8 credential file")?;
    if text.len() > LIMIT || text.contains('\0') {
        return Err("invalid credential file size or contents".into());
    }
    Ok(text)
}
impl Profile {
    fn load(path: &str) -> Result<Self> {
        let text = private_text(&absolute(path)?)?;
        let value: Value = serde_json::from_str(&text).map_err(|_| "invalid profile JSON")?;
        let obj = object(
            &value,
            &["version", "command", "inherit", "env", "provider", "op"],
        )?;
        if obj.get("version").and_then(Value::as_u64) != Some(1) {
            return Err("unsupported credential profile version".into());
        }
        let command = absolute(string(obj, "command")?)?;
        let op = match obj.get("provider") {
            None => None,
            Some(Value::String(s)) if s == "files" => None,
            Some(Value::String(s)) if s == "onepassword" => Some(absolute(string(obj, "op")?)?),
            _ => return Err("unknown credential provider".into()),
        };
        if op.is_none() && obj.contains_key("op") {
            return Err("op executable requires onepassword provider".into());
        }
        let names = obj
            .get("inherit")
            .and_then(Value::as_array)
            .ok_or("inherit array required")?;
        if names.len() > 64 {
            return Err("too many inherited variables".into());
        }
        let mut inherit = Vec::new();
        for name in names {
            let name = name
                .as_str()
                .filter(|s| syntax::valid_name(s))
                .ok_or("invalid inherited variable name")?;
            if inherit.iter().any(|n| n == name) {
                return Err("duplicate inherited variable".into());
            }
            inherit.push(name.to_owned());
        }
        let mappings = obj
            .get("env")
            .and_then(Value::as_object)
            .ok_or("env object required")?;
        if mappings.is_empty() || mappings.len() > 32 {
            return Err("expected 1 to 32 credential mappings".into());
        }
        let mut env = BTreeMap::new();
        for (name, value) in mappings {
            if !syntax::valid_name(name) || inherit.contains(name) {
                return Err("invalid or overlapping credential variable name".into());
            }
            let source = if op.is_some() {
                let source = object(value, &["op"])?;
                let reference = string(source, "op")?;
                if !reference.starts_with("op://")
                    || reference.len() <= 5
                    || reference.chars().any(|c| c.is_control() || c == '$')
                {
                    return Err("expected literal 1Password reference".into());
                }
                Source::OnePassword(reference.into())
            } else {
                let source = object(value, &["file", "format", "key"])?;
                let path = absolute(string(source, "file")?)?;
                let format = string(source, "format")?.to_owned();
                let key = match format.as_str() {
                    "text" if !source.contains_key("key") => None,
                    "json" | "dotenv" => {
                        let key = string(source, "key")?;
                        if key.is_empty()
                            || key.chars().any(char::is_control)
                            || (format == "dotenv" && !syntax::valid_name(key))
                        {
                            return Err("invalid credential field name".into());
                        }
                        Some(key.into())
                    }
                    _ => return Err("invalid credential format or key".into()),
                };
                Source::File { path, format, key }
            };
            env.insert(name.clone(), source);
        }
        Ok(Self {
            command,
            inherit,
            env,
            op,
        })
    }
    fn inspect(&self) {
        outputln!("command: {}", crate::terminal::safe(&self.command));
        outputln!("inherit: {}", self.inherit.join(", "));
        if let Some(op) = &self.op {
            outputln!("provider: {}", crate::terminal::safe(op));
        }
        for (name, source) in &self.env {
            let description = match source {
                Source::File { path, format, key } => format!(
                    "{format}: {path}{}",
                    key.as_ref()
                        .map(|k| format!(" field={k}"))
                        .unwrap_or_default()
                ),
                Source::OnePassword(reference) => reference.clone(),
            };
            outputln!(
                "{} <- {} (value not read)",
                name,
                crate::terminal::safe(&description)
            );
        }
    }
    fn execute(&self, args: &[String], inherited: &[(String, String)]) -> Result<i32> {
        let mut env = BTreeMap::new();
        for (key, value) in inherited {
            if self.inherit.contains(key) {
                if self.op.is_some() && value.contains("op://") {
                    return Err("inherited 1Password references are not permitted".into());
                }
                env.insert(key.clone(), value.clone());
            }
        }
        let mut total = 0;
        for (name, source) in &self.env {
            let value = source.resolve()?;
            total += value.len();
            if value.is_empty() || value.contains('\0') || total > LIMIT {
                return Err("empty, invalid or oversized credential value".into());
            }
            env.insert(name.clone(), value);
        }
        let mut command = if let Some(op) = &self.op {
            let mut cmd = Command::new(op);
            cmd.args(["run", "--", &self.command]);
            cmd
        } else {
            Command::new(&self.command)
        };
        command.args(args).env_clear().envs(env);
        system::prepare_command(&mut command);
        let error = command.exec();
        diagnostic!("bosh: credential command could not start");
        Ok(if error.kind() == std::io::ErrorKind::NotFound {
            127
        } else {
            126
        })
    }
}
impl Source {
    fn resolve(&self) -> Result<String> {
        let Self::File { path, format, key } = self else {
            let Self::OnePassword(reference) = self else {
                unreachable!()
            };
            return Ok(reference.clone());
        };
        let text = private_text(path)?;
        match format.as_str() {
            "text" => Ok(text
                .strip_suffix("\r\n")
                .or_else(|| text.strip_suffix('\n'))
                .unwrap_or(&text)
                .into()),
            "json" => {
                let json: Value =
                    serde_json::from_str(&text).map_err(|_| "invalid credential JSON")?;
                json.as_object()
                    .and_then(|o| o.get(key.as_ref().unwrap()))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .ok_or("credential JSON string field missing".into())
            }
            "dotenv" => dotenv(&text, key.as_ref().unwrap()),
            _ => unreachable!(),
        }
    }
}
fn dotenv(text: &str, selected: &str) -> Result<String> {
    let mut values = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line.split_once('=').ok_or("invalid literal dotenv entry")?;
        let name = name.trim();
        let value = value.trim();
        if !syntax::valid_name(name) || values.contains_key(name) {
            return Err("invalid or duplicate dotenv name".into());
        }
        let value = if value.starts_with(['\'', '"']) {
            if value.len() < 2 || !value.ends_with(value.chars().next().unwrap()) {
                return Err("unclosed dotenv quote".into());
            }
            &value[1..value.len() - 1]
        } else {
            value
        };
        values.insert(name, value);
    }
    values
        .get(selected)
        .map(|s| (*s).to_owned())
        .ok_or("credential dotenv key missing".into())
}
impl Shell {
    pub fn credential_command(&mut self, args: &[String]) -> Result<i32> {
        let inspect = args.get(1).is_some_and(|s| s == "inspect") && args.len() == 3;
        let run = args.get(1).is_some_and(|s| s == "run") && args.get(3).is_some_and(|s| s == "--");
        if !inspect && !run {
            return Err(
                "usage: bosh-credential inspect /PROFILE | run /PROFILE -- [ARG...]".into(),
            );
        }
        let profile = Profile::load(&args[2])?;
        if inspect {
            profile.inspect();
            return Ok(0);
        }
        let pid = system::fork().map_err(|_| "cannot start credential launcher")?;
        if pid == 0 {
            if self.interactive {
                system::process_group(0, 0);
                system::foreground(system::current_group());
            }
            system::child_signals();
            let code = match profile.execute(&args[4..], &self.env.exports()) {
                Ok(code) => code,
                Err(error) => {
                    diagnostic!("bosh: {error}");
                    1
                }
            };
            system::exit(code);
        }
        if self.interactive {
            system::process_group(pid, pid);
            Ok(self.wait_foreground(crate::jobs::Job {
                group: pid,
                pids: vec![pid],
                stopped: false,
            }))
        } else {
            Ok(system::wait(pid))
        }
    }
}
