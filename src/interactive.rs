use crate::{
    environment::Value,
    shell::{Flow, Shell},
    syntax,
};
use rustyline::{
    Cmd, ConditionalEventHandler, Event, EventContext, EventHandler, KeyEvent, Movement,
    RepeatCount,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[derive(Clone, Default)]
pub struct Settings {
    bindings: BTreeMap<String, String>,
    widgets: BTreeMap<String, String>,
}
fn key(text: &str) -> Option<KeyEvent> {
    match text {
        "Enter" => Some(KeyEvent::ctrl('M')),
        "Tab" => Some(KeyEvent::ctrl('I')),
        _ if text.len() == 2 && text.starts_with('^') => {
            let c = text.chars().nth(1)?.to_ascii_uppercase();
            if c.is_ascii_uppercase() || c == ']' {
                Some(KeyEvent::ctrl(c))
            } else {
                None
            }
        }
        _ if text.starts_with("Alt-") => {
            let mut chars = text[4..].chars();
            let c = chars.next()?;
            if chars.next().is_none() && c.is_ascii_graphic() {
                Some(KeyEvent::alt(c))
            } else {
                None
            }
        }
        _ => None,
    }
}
fn canonical_key(text: &str) -> String {
    if text.starts_with('^') {
        match text.to_ascii_uppercase().as_str() {
            "^M" | "^J" => "Enter".into(),
            "^I" => "Tab".into(),
            value => value.into(),
        }
    } else {
        text.into()
    }
}
fn action(name: &str) -> Option<Cmd> {
    Some(match name {
        "accept-line" => Cmd::AcceptLine,
        "complete" => Cmd::Complete,
        "reverse-search-history" => Cmd::ReverseSearchHistory,
        "history-search-backward" => Cmd::HistorySearchBackward,
        "history-search-forward" => Cmd::HistorySearchForward,
        "clear-screen" => Cmd::ClearScreen,
        "beginning-of-line" => Cmd::Move(Movement::BeginningOfLine),
        "end-of-line" => Cmd::Move(Movement::EndOfLine),
        "backward-char" => Cmd::Move(Movement::BackwardChar(1)),
        "forward-char" => Cmd::Move(Movement::ForwardChar(1)),
        _ => return None,
    })
}
impl Shell {
    pub fn interactive_command(&mut self, args: &[String]) -> syntax::Result<i32> {
        let words: Vec<_> = args.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["bosh-widget"] => {
                for (name, function) in &self.ui.widgets {
                    outputln!("{name} {function}");
                }
            }
            ["bosh-widget", name, function]
                if syntax::valid_name(name) && self.functions.contains_key(*function) =>
            {
                self.ui.widgets.insert((*name).into(), (*function).into());
            }
            ["bosh-bind"] => {
                for (key, action) in &self.ui.bindings {
                    outputln!("{key} {action}");
                }
            }
            ["bosh-bind", "--remove", name] if key(name).is_some() => {
                self.ui.bindings.remove(&canonical_key(name));
            }
            ["bosh-bind", name, target] if key(name).is_some() => {
                let widget = target
                    .strip_prefix("widget:")
                    .or_else(|| target.strip_prefix("empty:"));
                if action(target).is_none()
                    && !widget.is_some_and(|name| self.ui.widgets.contains_key(name))
                {
                    return Err("unknown editor action or widget".into());
                }
                self.ui
                    .bindings
                    .insert(canonical_key(name), (*target).into());
            }
            ["bosh-history", "enable", path] => self.history.enable(path, 1000)?,
            ["bosh-history", "enable", path, limit] => self
                .history
                .enable(path, limit.parse().map_err(|_| "invalid history limit")?)?,
            ["bosh-history", "off"] => self.history.path = None,
            ["bosh-history", "clear"] => self.history.clear()?,
            ["bosh-history", "list"] => {
                for (i, entry) in self.history.entries.iter().enumerate() {
                    outputln!("{}: {}", i + 1, crate::prompt::safe(entry));
                }
            }
            ["bosh-prompt"] => {
                outputln!("format: {}", crate::prompt::safe(&self.prompt.format));
                outputln!("right: {}", crate::prompt::safe(&self.prompt.right));
                outputln!(
                    "continuation: {}",
                    crate::prompt::safe(&self.prompt.continuation)
                );
                outputln!(
                    "color: {}",
                    if self.prompt.color { "auto" } else { "never" }
                );
            }
            ["bosh-prompt", "theme", theme] => {
                self.prompt.format = match *theme {
                    "plain" => "bosh$ ",
                    "context" => "[{user}@{host} {cwd}]$ ",
                    "git" => "[{user}@{host} {cwd} {git} {status}]$ ",
                    _ => return Err("unknown prompt theme".into()),
                }
                .into();
            }
            [
                "bosh-prompt",
                which @ ("format" | "continuation" | "right"),
                template,
            ] => {
                crate::prompt::validate(template)?;
                if *which == "format" {
                    self.prompt.format = (*template).into();
                } else if *which == "right" {
                    self.prompt.right = (*template).into();
                } else {
                    self.prompt.continuation = (*template).into();
                }
            }
            ["bosh-prompt", "color", color @ ("auto" | "never")] => {
                self.prompt.color = *color == "auto"
            }
            _ => {
                return Err(
                    "invalid interactive configuration arguments (see docs/interactive.md)".into(),
                );
            }
        }
        Ok(0)
    }
    fn widget(&mut self, name: &str, line: &str, cursor: usize) -> (String, usize) {
        let Some(body) = self
            .ui
            .widgets
            .get(name)
            .and_then(|function| self.functions.get(function))
            .cloned()
        else {
            diagnostic!("bosh: widget function unavailable");
            return (line.into(), cursor);
        };
        let old_status = self.status;
        let old_args = std::mem::replace(&mut self.args, vec![line.into(), cursor.to_string()]);
        let old_flow = std::mem::replace(&mut self.flow, Flow::None);
        let old_errexit = std::mem::replace(&mut self.errexit, false);
        let old_buffer = self.env.vars.get("BOSH_BUFFER").cloned();
        let old_cursor = self.env.vars.get("BOSH_CURSOR").cloned();
        let result = (|| {
            self.env
                .set("BOSH_BUFFER", Value::Scalar(line.into()), "widget")?;
            self.env
                .set("BOSH_CURSOR", Value::Scalar(cursor.to_string()), "widget")?;
            let code = self.eval(&body)?;
            let code = if let Flow::Return(code) = self.flow {
                code
            } else {
                code
            };
            if code != 0 {
                return Err("widget returned failure".to_owned());
            }
            let text = self.env.text("BOSH_BUFFER");
            if text.len() > 65536
                || text
                    .chars()
                    .any(|c| c.is_control() && c != '\n' && c != '\t')
            {
                return Err("invalid widget buffer".into());
            }
            let position = self
                .env
                .text("BOSH_CURSOR")
                .parse::<usize>()
                .map_err(|_| "invalid widget cursor")?
                .min(text.len());
            if !text.is_char_boundary(position) {
                return Err("widget cursor is not a UTF-8 boundary".into());
            }
            Ok((text, position))
        })();
        for (name, value) in [("BOSH_BUFFER", old_buffer), ("BOSH_CURSOR", old_cursor)] {
            if let Some(value) = value {
                self.env.vars.insert(name.into(), value);
            } else {
                self.env.vars.remove(name);
            }
        }
        self.status = old_status;
        self.args = old_args;
        self.flow = old_flow;
        self.errexit = old_errexit;
        match result {
            Ok(value) => value,
            Err(_) => {
                diagnostic!("bosh: widget failed; input restored");
                (line.into(), cursor)
            }
        }
    }
}
struct PendingWidget {
    name: String,
    line: String,
    cursor: usize,
}
struct WidgetHandler {
    name: String,
    empty: bool,
    primary: bool,
    pending: Arc<Mutex<Option<PendingWidget>>>,
}
impl ConditionalEventHandler for WidgetHandler {
    fn handle(&self, _: &Event, _: RepeatCount, _: bool, ctx: &EventContext<'_>) -> Option<Cmd> {
        if self.empty && (!self.primary || !ctx.line().is_empty()) {
            return None;
        }
        *self.pending.lock().ok()? = Some(PendingWidget {
            name: self.name.clone(),
            line: ctx.line().into(),
            cursor: ctx.pos(),
        });
        Some(Cmd::AcceptLine)
    }
}
pub fn run(shell: &mut Shell) -> i32 {
    let config = rustyline::Config::builder()
        .max_history_size(10000)
        .unwrap()
        .completion_type(rustyline::CompletionType::List)
        .history_ignore_space(true)
        .build();
    let mut editor = match rustyline::Editor::<
        crate::terminal::InputHelper,
        rustyline::history::MemHistory,
    >::with_config(config)
    {
        Ok(editor) => editor,
        Err(_) => {
            diagnostic!("bosh: cannot initialize terminal");
            return 2;
        }
    };
    editor.set_helper(Some(crate::terminal::InputHelper::new(
        shell.env.text("PATH"),
    )));
    let pending = Arc::new(Mutex::new(None));
    let mut bound = Vec::new();
    let mut buffer = String::new();
    let mut initial: Option<(String, usize)> = None;
    loop {
        shell.reap_jobs();
        if buffer.is_empty() {
            shell.dispatch_hooks("precmd", None);
            if let Err(error) = shell.history.sync() {
                diagnostic!("bosh: {error}");
            }
            let _ = editor.clear_history();
            for entry in &shell.history.entries {
                let _ = editor.add_history_entry(entry.as_str());
            }
        }
        for key in bound.drain(..) {
            editor.unbind_sequence(key);
        }
        for (name, target) in &shell.ui.bindings {
            let keys = if name == "Enter" {
                vec![KeyEvent::ctrl('M'), KeyEvent::ctrl('J')]
            } else {
                vec![key(name).unwrap()]
            };
            for key in keys {
                if let Some(action) = action(target) {
                    editor.bind_sequence(key, action);
                } else {
                    let (kind, name) = target.split_once(':').unwrap();
                    editor.bind_sequence(
                        key,
                        EventHandler::Conditional(Box::new(WidgetHandler {
                            name: name.into(),
                            empty: kind == "empty",
                            primary: buffer.is_empty(),
                            pending: Arc::clone(&pending),
                        })),
                    );
                }
                bound.push(key);
            }
        }
        let prompt = shell.prompt.display(shell, !buffer.is_empty());
        if let Some(helper) = editor.helper_mut() {
            helper.path = shell.env.text("PATH");
            helper.home = shell.env.text("HOME");
            helper.commands = shell.functions.keys().cloned().collect();
            let right = if buffer.is_empty() && shell.env.text("TERM") != "dumb" {
                shell.prompt.display_right(shell)
            } else {
                (String::new(), String::new())
            };
            helper.set_prompt(&prompt.0, right);
        }
        let input = if let Some((text, cursor)) = initial.take() {
            editor.readline_with_initial(&prompt, (&text[..cursor], &text[cursor..]))
        } else {
            editor.readline(&prompt)
        };
        if let Some(widget) = pending.lock().unwrap().take() {
            initial = Some(shell.widget(&widget.name, &widget.line, widget.cursor));
            continue;
        }
        let line = match input {
            Ok(line) => line,
            Err(rustyline::error::ReadlineError::Interrupted) => {
                buffer.clear();
                shell.status = 130;
                continue;
            }
            Err(rustyline::error::ReadlineError::Eof) => break,
            Err(_) => {
                diagnostic!("bosh: terminal input failed");
                break;
            }
        };
        buffer.push_str(&line);
        buffer.push('\n');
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
                diagnostic!("bosh: {e}");
                shell.status = 2;
            }
            Ok(node) => {
                if let Err(error) = shell.history.remember(&buffer) {
                    diagnostic!("bosh: {error}");
                }
                shell.dispatch_hooks("preexec", Some(&buffer));
                if let Err(e) = shell.eval(&node) {
                    diagnostic!("bosh: {e}");
                    shell.status = 2;
                }
            }
        }
        buffer.clear();
        if let Flow::Exit(code) = shell.flow {
            return code;
        }
        shell.flow = Flow::None;
    }
    shell.status
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widgets_preserve_status_arguments_and_restore_failed_input() {
        let mut shell = Shell::new();
        shell.run("edit() { BOSH_BUFFER='日本語'; BOSH_CURSOR=3; return 0; }; bad() { BOSH_BUFFER=broken; return 1; }; bosh-widget edit edit; bosh-widget bad bad").unwrap();
        shell.status = 7;
        shell.args = vec!["original".into()];
        assert_eq!(shell.widget("edit", "safe", 4), ("日本語".into(), 3));
        assert_eq!(shell.status, 7);
        assert_eq!(shell.args, ["original"]);
        assert!(shell.env.get("BOSH_BUFFER").is_none());
        assert_eq!(shell.widget("bad", "safe", 4), ("safe".into(), 4));
        shell
            .run("invalid() { BOSH_BUFFER='日本語'; BOSH_CURSOR=1; }; bosh-widget invalid invalid")
            .unwrap();
        assert_eq!(shell.widget("invalid", "safe", 4), ("safe".into(), 4));
    }
}
