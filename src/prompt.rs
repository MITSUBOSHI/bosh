use crate::shell::Shell;
use std::{
    io::{Read, Seek, SeekFrom},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct PromptConfig {
    pub format: String,
    pub continuation: String,
    pub color: bool,
}
impl Default for PromptConfig {
    fn default() -> Self {
        Self {
            format: "bosh$ ".into(),
            continuation: "> ".into(),
            color: false,
        }
    }
}
pub fn safe(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}
pub fn validate(template: &str) -> Result<(), String> {
    if template.len() > 4096 {
        return Err("prompt template exceeds size limit".into());
    }
    render(template, |_| String::new()).map(|_| ())
}
fn render(template: &str, mut value: impl FnMut(&str) -> String) -> Result<String, String> {
    let mut rest = template;
    let mut output = String::new();
    while let Some(start) = rest.find('{') {
        output.push_str(&safe(&rest[..start]));
        let end = rest[start..].find('}').ok_or("unclosed prompt token")? + start;
        let name = &rest[start + 1..end];
        if !matches!(name, "user" | "host" | "cwd" | "git" | "status") {
            return Err("unknown prompt token".into());
        }
        output.push_str(&safe(&value(name).chars().take(1024).collect::<String>()));
        if output.len() > 8192 {
            let mut end = 8192;
            while !output.is_char_boundary(end) {
                end -= 1;
            }
            output.truncate(end);
            output.push('…');
            return Ok(output);
        }
        rest = &rest[end + 1..];
    }
    output.push_str(&safe(rest));
    Ok(output)
}
impl PromptConfig {
    pub fn display(&self, shell: &Shell, continuation: bool) -> (String, String) {
        let template = if continuation {
            &self.continuation
        } else {
            &self.format
        };
        let branch = if template.contains("{git}") {
            git_branch(shell)
        } else {
            String::new()
        };
        let plain = render(template, |token| match token {
            "user" => shell.env.text("USER"),
            "host" => {
                let mut bytes = [0u8; 256];
                if unsafe { libc::gethostname(bytes.as_mut_ptr().cast(), bytes.len()) } == 0 {
                    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
                    String::from_utf8_lossy(&bytes[..end])
                        .split('.')
                        .next()
                        .unwrap_or("")
                        .to_owned()
                } else {
                    String::new()
                }
            }
            "cwd" => {
                let cwd = std::env::current_dir()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| "?".into());
                let home = shell.env.text("HOME");
                if !home.is_empty() && cwd == home {
                    "~".into()
                } else if !home.is_empty() && cwd.starts_with(&(home.clone() + "/")) {
                    format!("~{}", &cwd[home.len()..])
                } else {
                    cwd
                }
            }
            "git" => branch.clone(),
            "status" => shell.status.to_string(),
            _ => unreachable!(),
        })
        .unwrap_or_else(|_| "bosh$ ".into());
        let colored = if self.color
            && shell.env.get("NO_COLOR").is_none()
            && shell.env.text("TERM") != "dumb"
        {
            format!(
                "\x1b[{}m{plain}\x1b[0m",
                if shell.status == 0 { "36" } else { "31" }
            )
        } else {
            plain.clone()
        };
        (plain, colored)
    }
}
fn git_branch(shell: &Shell) -> String {
    let Ok(mut output) = crate::system::anonymous_file() else {
        return String::new();
    };
    let Ok(stdout) = output.try_clone() else {
        return String::new();
    };
    use std::os::unix::process::CommandExt;
    let mut command = Command::new("git");
    command
        .args(["--no-optional-locks", "rev-parse", "--abbrev-ref", "HEAD"])
        .env_clear()
        .envs(shell.env.exports())
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::null())
        .process_group(0);
    crate::system::prepare_command(&mut command);
    let Ok(mut child) = command.spawn() else {
        return String::new();
    };
    let start = Instant::now();
    let success = loop {
        if start.elapsed() > Duration::from_millis(150)
            || output.metadata().is_ok_and(|m| m.len() > 4096)
        {
            crate::system::terminate_group(child.id() as i32);
            let _ = child.wait();
            break false;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => {
                crate::system::terminate_group(child.id() as i32);
                let _ = child.wait();
                break false;
            }
        }
    };
    if !success || output.seek(SeekFrom::Start(0)).is_err() {
        return String::new();
    }
    let mut text = String::new();
    if output.take(4097).read_to_string(&mut text).is_err() || text.len() > 4096 {
        return String::new();
    }
    text.trim_end_matches('\n').into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompt_data_is_never_reexpanded_or_emitted_as_control_codes() {
        let output = render("{user} {cwd} {status}", |name| match name {
            "user" => "$(touch /tmp/not-executed){cwd}\x1b[2J".into(),
            "cwd" => "日本語\u{202e}path".into(),
            _ => "7".into(),
        })
        .unwrap();
        assert_eq!(
            output,
            "$(touch /tmp/not-executed){cwd}\\u{1b}[2J 日本語\\u{202e}path 7"
        );
        assert!(validate("{unknown}").is_err());
        assert!(validate("{cwd").is_err());
        assert!(validate(&"x".repeat(4097)).is_err());
    }
}
