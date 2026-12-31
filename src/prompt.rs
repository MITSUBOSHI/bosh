use crate::shell::Shell;
use std::{fs::OpenOptions, io::Read, os::unix::fs::OpenOptionsExt, path::Path};

#[derive(Clone)]
pub struct PromptConfig {
    pub format: String,
    pub continuation: String,
    pub right: String,
    pub color: bool,
}
impl Default for PromptConfig {
    fn default() -> Self {
        Self {
            format: "bosh$ ".into(),
            continuation: "> ".into(),
            right: String::new(),
            color: false,
        }
    }
}
pub use crate::terminal::safe;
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
        if !matches!(name, "user" | "host" | "cwd" | "git" | "status" | "error") {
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
        self.display_template(shell, template)
    }
    pub fn display_right(&self, shell: &Shell) -> (String, String) {
        self.display_template(shell, &self.right)
    }
    fn display_template(&self, shell: &Shell, template: &str) -> (String, String) {
        let branch = if template.contains("{git}") {
            git_branch()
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
            "error" => {
                if shell.status == 0 {
                    String::new()
                } else {
                    format!(" [exit: {}]", shell.status)
                }
            }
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
fn metadata_text(path: &Path) -> Option<String> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC | libc::O_NOFOLLOW)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    let mut text = String::new();
    file.take(4097).read_to_string(&mut text).ok()?;
    (text.len() <= 4096).then_some(text)
}
fn git_branch() -> String {
    std::env::current_dir()
        .ok()
        .map(|path| git_branch_at(&path))
        .unwrap_or_default()
}
fn git_branch_at(start: &Path) -> String {
    for parent in start.ancestors().take(64) {
        let entry = parent.join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&entry) else {
            continue;
        };
        let directory = if meta.is_dir() {
            entry
        } else if meta.is_file() {
            let Some(text) = metadata_text(&entry) else {
                return String::new();
            };
            let Some(path) = text.trim_end_matches(['\r', '\n']).strip_prefix("gitdir: ") else {
                return String::new();
            };
            if path.is_empty() || path.contains(['\n', '\r', '\0']) {
                return String::new();
            }
            parent.join(path)
        } else {
            return String::new();
        };
        let Some(head) = metadata_text(&directory.join("HEAD")) else {
            return String::new();
        };
        let head = head.trim_end_matches(['\r', '\n']);
        if let Some(branch) = head.strip_prefix("ref: refs/heads/") {
            return branch.to_owned();
        }
        return if matches!(head.len(), 40 | 64) && head.bytes().all(|b| b.is_ascii_hexdigit()) {
            "HEAD".into()
        } else {
            String::new()
        };
    }
    String::new()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn git_metadata_handles_worktrees_detached_and_untrusted_files() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("bosh-git-metadata-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let repo = root.join("repo");
        let git = repo.join(".git");
        fs::create_dir_all(&git).unwrap();
        fs::create_dir(repo.join("nested")).unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(git_branch_at(&repo.join("nested")), "main");
        fs::write(git.join("HEAD"), "a".repeat(40)).unwrap();
        assert_eq!(git_branch_at(&repo), "HEAD");
        fs::write(git.join("HEAD"), "private-content").unwrap();
        assert_eq!(git_branch_at(&repo), "");
        fs::write(git.join("HEAD"), "x".repeat(4097)).unwrap();
        assert_eq!(git_branch_at(&repo), "");
        fs::remove_file(git.join("HEAD")).unwrap();
        std::os::unix::fs::symlink("missing", git.join("HEAD")).unwrap();
        assert_eq!(git_branch_at(&repo), "");
        fs::remove_file(git.join("HEAD")).unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/worktree\n").unwrap();
        let worktree = root.join("worktree");
        fs::create_dir(&worktree).unwrap();
        fs::write(worktree.join(".git"), "gitdir: ../repo/.git\n").unwrap();
        assert_eq!(git_branch_at(&worktree), "worktree");
        fs::remove_dir_all(root).unwrap();
    }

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
