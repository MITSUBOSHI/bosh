use rustyline::{
    Context, Helper,
    completion::{Completer, FilenameCompleter, Pair},
    highlight::{CmdKind, Highlighter},
    hint::{Hint, Hinter},
    validate::Validator,
};

use std::{borrow::Cow, cell::Cell};
use unicode_width::UnicodeWidthStr;

pub struct InputHelper {
    files: FilenameCompleter,
    pub path: String,
    pub home: String,
    pub commands: Vec<String>,
    left_width: usize,
    right: (String, String),
    default_prompt: Cell<bool>,
}
impl InputHelper {
    pub fn new(path: String) -> Self {
        Self {
            files: FilenameCompleter::new(),
            path,
            home: String::new(),
            commands: Vec::new(),
            left_width: 0,
            right: (String::new(), String::new()),
            default_prompt: Cell::new(true),
        }
    }
}
impl InputHelper {
    pub fn set_prompt(&mut self, left: &str, right: (String, String)) {
        self.left_width = left.width();
        self.right = right;
        self.default_prompt.set(true);
    }
}
impl Helper for InputHelper {}
pub struct RightPromptHint(String);
impl Hint for RightPromptHint {
    fn display(&self) -> &str {
        &self.0
    }
    fn completion(&self) -> Option<&str> {
        None
    }
}
impl Hinter for InputHelper {
    type Hint = RightPromptHint;
    fn hint(&self, line: &str, _pos: usize, _ctx: &Context<'_>) -> Option<Self::Hint> {
        let mut size: libc::winsize = unsafe { std::mem::zeroed() };
        if unsafe { libc::ioctl(libc::STDIN_FILENO, libc::TIOCGWINSZ, &mut size) } != 0 {
            return None;
        }
        right_hint(line, self.left_width, &self.right.0, size.ws_col as usize)
    }
}
impl Highlighter for InputHelper {
    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        default: bool,
    ) -> Cow<'b, str> {
        self.default_prompt.set(default);
        Cow::Borrowed(prompt)
    }
    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        if !self.default_prompt.get() {
            return Cow::Owned(" ".repeat(hint.width()));
        }
        match hint.strip_suffix(&self.right.0) {
            Some(padding) => Cow::Owned(format!("{padding}{}", self.right.1)),
            None => Cow::Borrowed(hint),
        }
    }
    fn highlight_char(&self, _line: &str, _pos: usize, _kind: CmdKind) -> bool {
        !self.right.0.is_empty()
    }
}
fn right_hint(line: &str, left: usize, right: &str, cols: usize) -> Option<RightPromptHint> {
    let width = right.width();
    let used = left
        .saturating_add(line.width())
        .saturating_add(width)
        .saturating_add(1);
    if width == 0 || line.chars().any(char::is_control) || used >= cols {
        return None;
    }
    Some(RightPromptHint(format!(
        "{}{right}",
        " ".repeat(cols - used)
    )))
}
impl Validator for InputHelper {}
impl Completer for InputHelper {
    type Candidate = Pair;
    fn complete(
        &self,
        line: &str,
        pos: usize,
        ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let (start, mut pairs) = self.files.complete(line, pos, ctx)?;
        let word = &line[start..pos];
        let quote = quote_context(&line[..start]);
        if quote == Some('\'') {
            pairs.retain(|p| !p.replacement.contains('\''));
        } else if quote.is_none() {
            for pair in &mut pairs {
                pair.replacement = escape_word(&rustyline::completion::unescape(
                    &pair.replacement,
                    Some('\\'),
                ));
            }
        }
        if word.starts_with("~/") && quote.is_none() {
            pairs = home_candidates(word, &self.home);
        }
        if line[..start].split_whitespace().next() == Some("cd") {
            pairs.retain(|p| p.replacement.ends_with('/'));
        }
        let prefix = word;
        if line[..start].trim().is_empty() && !prefix.contains('/') {
            let mut names = std::collections::BTreeSet::new();
            for dir in self.path.split(':') {
                let Ok(entries) = std::fs::read_dir(if dir.is_empty() { "." } else { dir }) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with(prefix)
                        && !name.chars().any(|c| {
                            c.is_control() || c.is_whitespace() || "'\"\\$`;&|()<>".contains(c)
                        })
                        && crate::system::readable(&entry.path().to_string_lossy(), libc::X_OK)
                    {
                        names.insert(name);
                    }
                }
            }
            for name in [
                "cd",
                "pwd",
                "exit",
                "export",
                "readonly",
                "unset",
                "bosh-env",
                "bosh-credential",
                "jobs",
                "fg",
                "bg",
                "typeset",
                "bosh-plugin",
                "bosh-hook",
                "bosh-bind",
                "bosh-widget",
                "bosh-history",
                "bosh-prompt",
            ] {
                if name.starts_with(prefix) {
                    names.insert(name.into());
                }
            }
            names.extend(
                self.commands
                    .iter()
                    .filter(|name| name.starts_with(prefix) && safe(name) == **name)
                    .cloned(),
            );
            pairs.extend(names.into_iter().map(|name| Pair {
                display: name.clone(),
                replacement: escape_word(&name),
            }));
        }
        pairs.retain(|p| safe(&p.display) == p.display);
        pairs.sort_by(|a, b| a.replacement.cmp(&b.replacement));
        pairs.dedup_by(|a, b| a.replacement == b.replacement);
        Ok((start, pairs))
    }
}

fn quote_context(prefix: &str) -> Option<char> {
    let mut quote = None;
    let mut escaped = false;
    for c in prefix.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if Some(c) == quote {
            quote = None;
        } else if quote.is_none() && matches!(c, '\'' | '"') {
            quote = Some(c);
        }
    }
    quote
}
fn escape_word(raw: &str) -> String {
    raw.chars()
        .flat_map(|c| {
            if c.is_whitespace() || "\\\"'`$;&|()<>[]{}*?!#~".contains(c) {
                vec!['\\', c]
            } else {
                vec![c]
            }
        })
        .collect()
}

fn home_candidates(word: &str, home: &str) -> Vec<Pair> {
    if !std::path::Path::new(home).is_absolute() {
        return vec![];
    }
    let path = rustyline::completion::unescape(&word[2..], Some('\\'));
    let (directory, prefix) = path
        .rsplit_once('/')
        .map_or(("", path.as_ref()), |(dir, name)| {
            (&path[..dir.len() + 1], name)
        });
    let Ok(entries) = std::fs::read_dir(std::path::Path::new(home).join(directory)) else {
        return vec![];
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.starts_with(prefix) || safe(&name) != name {
                return None;
            }
            let suffix = if entry.metadata().ok()?.is_dir() {
                "/"
            } else {
                ""
            };
            let raw = format!("{directory}{name}{suffix}");
            let escaped = escape_word(&raw);
            Some(Pair {
                display: name,
                replacement: format!("~/{escaped}"),
            })
        })
        .collect()
}

pub fn safe(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            if c.is_control() || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn right_prompt_uses_cells_and_hides_on_overlap() {
        let hint = right_hint("echo", 8, "右", 80).unwrap();
        assert_eq!(hint.display().width(), 67);
        assert!(hint.display().ends_with("右"));
        assert!(hint.completion().is_none());
        assert!(right_hint(&"x".repeat(70), 8, "右", 80).is_none());
        assert!(right_hint("a\nb", 8, "右", 80).is_none());
        assert!(right_hint("a\tb", 8, "右", 80).is_none());
        assert!(right_hint("", 8, "右", 0).is_none());
    }
    #[test]
    fn completion_uses_current_home_and_includes_functions() {
        let root = std::env::temp_dir().join(format!("bosh-completion-{}", std::process::id()));
        std::fs::create_dir_all(root.join("sample space")).unwrap();
        std::fs::write(root.join("sample-file"), "").unwrap();
        let mut helper = InputHelper::new(String::new());
        helper.home = root.to_string_lossy().into_owned();
        helper.commands.push("samplecmd".into());
        let history = rustyline::history::MemHistory::new();
        let context = Context::new(&history);
        let (start, candidates) = helper.complete("cd ~/sam", 8, &context).unwrap();
        assert_eq!(start, 3);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].replacement, "~/sample\\ space/");
        let (_, candidates) = helper.complete("sampl", 5, &context).unwrap();
        assert!(candidates.iter().any(|c| c.replacement == "samplecmd"));
        std::fs::write(root.join("literal*name"), "").unwrap();
        std::fs::write(root.join("quote'$(touch marker)"), "").unwrap();
        let line = format!("printf %s {}/literal", root.display());
        let candidates = helper.complete(&line, line.len(), &context).unwrap().1;
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].replacement.ends_with("literal\\*name"));
        let line = format!("printf %s '{}/quote", root.display());
        assert!(
            helper
                .complete(&line, line.len(), &context)
                .unwrap()
                .1
                .is_empty()
        );
        helper.home = root.join("missing").to_string_lossy().into_owned();
        assert!(
            helper
                .complete("cd ~/sam", 8, &context)
                .unwrap()
                .1
                .is_empty()
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
