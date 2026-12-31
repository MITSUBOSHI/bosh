use crate::{
    environment::Value,
    shell::{Shell, io_error},
    syntax::Result,
    system,
};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
#[derive(Clone)]
pub struct EnvFile {
    pub path: PathBuf,
    pub parent: Option<PathBuf>,
    pub modified: Option<std::time::SystemTime>,
}
impl Shell {
    pub fn sync_direnv(&mut self) -> Result<i32> {
        let mut output = system::anonymous_file().map_err(io_error)?;
        let mut command = Command::new("direnv");
        command
            .args(["export", "json"])
            .env_clear()
            .envs(self.env.exports())
            .stdin(Stdio::null())
            .stdout(output.try_clone().map_err(io_error)?)
            .stderr(Stdio::null())
            .process_group(0);
        system::prepare_command(&mut command);
        let mut child = command.spawn().map_err(io_error)?;
        let start = Instant::now();
        let status = loop {
            if output.metadata().map_err(io_error)?.len() > 4 * 1024 * 1024
                || start.elapsed() > Duration::from_secs(30)
            {
                system::terminate_group(child.id() as i32);
                let _ = child.wait();
                return Err("direnv exceeded time or output limit; environment unchanged".into());
            }
            if let Some(status) = child.try_wait().map_err(io_error)? {
                break status;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        if !status.success() {
            diagnostic!("bosh: direnv evaluation failed or is not allowed; environment unchanged");
            return Ok(1);
        }
        output.seek(SeekFrom::Start(0)).map_err(io_error)?;
        let mut bytes = Vec::new();
        output
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err("direnv output limit exceeded".into());
        }
        if bytes.iter().all(u8::is_ascii_whitespace) {
            return Ok(0);
        }
        let data: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| "invalid direnv JSON; environment unchanged")?;
        if data.is_null() {
            return Ok(0);
        }
        let object = data.as_object().ok_or("direnv output must be an object")?;
        let mut next = self.env.clone();
        for (name, value) in object {
            if !crate::syntax::valid_name(name) {
                return Err("invalid environment name from direnv".into());
            }
            if value.is_null() {
                next.unset(name, "direnv")?;
            } else {
                let text = value
                    .as_str()
                    .ok_or("invalid environment value from direnv")?;
                if text.contains('\0') {
                    return Err("NUL in direnv value".into());
                }
                next.set(name, Value::Scalar(text.into()), "direnv")?;
                next.vars.get_mut(name).unwrap().exported = true;
            }
        }
        let mut files = Vec::new();
        if let Some(Value::Scalar(path)) = next.get("DIRENV_FILE")
            && !path.is_empty()
        {
            files.push(file_record(PathBuf::from(path), None));
        }
        if let Some(Value::Scalar(trace)) = next.get("BOSH_DIRENV_TRACE") {
            for entry in trace.lines() {
                let Some((parent, path)) = entry.split_once(':') else {
                    return Err("invalid direnv file metadata".into());
                };
                let parent = decode_path(parent)?;
                let path = decode_path(path)?;
                if !files.iter().any(|f: &EnvFile| f.path == path) {
                    files.push(file_record(path, Some(parent)));
                }
            }
        }
        self.env = next;
        self.env_files = files;
        Ok(0)
    }
    pub fn list_env_files(&self) -> i32 {
        if self.env_files.is_empty() {
            outputln!("no observed files (direnv helper required for nested files)");
        }
        for (i, file) in self.env_files.iter().enumerate() {
            outputln!(
                "{}: {}",
                i + 1,
                crate::builtins::safe(&file.path.to_string_lossy())
            );
            if let Some(parent) = &file.parent {
                outputln!(
                    "  reported by helper; parent: {}",
                    crate::builtins::safe(&parent.to_string_lossy())
                );
            }
        }
        0
    }
    pub fn edit_env_file(&mut self, args: &[String]) -> Result<i32> {
        let index = args
            .get(2)
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|i| i.checked_sub(1))
            .ok_or("file ID required")?;
        let file = self.env_files.get(index).ok_or("unknown file ID")?;
        let path = fs::canonicalize(&file.path).map_err(io_error)?;
        if !fs::metadata(&path).map_err(io_error)?.is_file() {
            return Err("expected regular file".into());
        }
        let editor = ["VISUAL", "EDITOR"]
            .iter()
            .map(|k| self.env.text(k))
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| "vi".into());
        self.external(&[editor, path.to_string_lossy().into_owned()])
    }
    pub fn show_env_file(&self, args: &[String]) -> Result<i32> {
        let index = args
            .get(2)
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|i| i.checked_sub(1))
            .ok_or("file ID required")?;
        let file = self.env_files.get(index).ok_or("unknown file ID")?;
        let opened = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(&file.path)
            .map_err(io_error)?;
        let meta = opened.metadata().map_err(io_error)?;
        if !meta.is_file() || meta.len() > 1024 * 1024 {
            return Err("expected regular file up to 1 MiB".into());
        }
        if meta.modified().ok() != file.modified {
            diagnostic!("bosh: showing current file, changed since observation");
        }
        diagnostic!("bosh: file content may contain secrets; displaying without execution");
        let mut text = String::new();
        opened
            .take(1024 * 1024 + 1)
            .read_to_string(&mut text)
            .map_err(io_error)?;
        if text.len() > 1024 * 1024 {
            return Err("file grew beyond 1 MiB; not displayed".into());
        }
        for line in text.split_inclusive('\n') {
            let line = line.strip_suffix('\n').unwrap_or(line);
            outputln!("{}", crate::builtins::safe(line));
        }
        Ok(0)
    }
}
fn file_record(path: PathBuf, parent: Option<PathBuf>) -> EnvFile {
    let modified = fs::metadata(&path).ok().and_then(|m| m.modified().ok());
    EnvFile {
        path,
        parent,
        modified,
    }
}
fn decode_path(text: &str) -> Result<PathBuf> {
    if !text.len().is_multiple_of(2) || text.len() > 32768 {
        return Err("invalid traced path".into());
    }
    let bytes = (0..text.len())
        .step_by(2)
        .map(|i| {
            text.get(i..i + 2)
                .and_then(|s| u8::from_str_radix(s, 16).ok())
                .ok_or("invalid traced path")
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let path = String::from_utf8(bytes).map_err(|_| "non-UTF-8 traced path")?;
    if path.contains('\0') || !PathBuf::from(&path).is_absolute() {
        return Err("traced path must be absolute".into());
    }
    Ok(path.into())
}
