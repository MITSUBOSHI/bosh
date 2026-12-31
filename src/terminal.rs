use rustyline::{
    Context, Helper,
    completion::{Completer, FilenameCompleter, Pair},
    highlight::Highlighter,
    hint::Hinter,
    validate::Validator,
};

pub struct InputHelper {
    files: FilenameCompleter,
    pub path: String,
}
impl InputHelper {
    pub fn new(path: String) -> Self {
        Self {
            files: FilenameCompleter::new(),
            path,
        }
    }
}
impl Helper for InputHelper {}
impl Hinter for InputHelper {
    type Hint = String;
}
impl Highlighter for InputHelper {}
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
        let prefix = &line[..pos];
        if !prefix.contains(char::is_whitespace) && !prefix.contains('/') {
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
            pairs.extend(names.into_iter().map(|name| Pair {
                display: name.clone(),
                replacement: name,
            }));
        }
        pairs.retain(|p| !p.display.chars().any(char::is_control));
        Ok((start, pairs))
    }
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
