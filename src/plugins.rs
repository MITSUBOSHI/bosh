use crate::{
    shell::{Flow, Shell},
    syntax::{self, Result},
};
use std::{
    collections::BTreeSet,
    fs::OpenOptions,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};

#[derive(Clone, Default)]
pub struct Plugins {
    loaded: BTreeSet<PathBuf>,
    loading: BTreeSet<PathBuf>,
    hooks: Vec<(String, String)>,
    dispatching: bool,
}

impl Shell {
    pub fn plugin_command(&mut self, args: &[String]) -> Result<i32> {
        match args.get(1).map(String::as_str) {
            Some("load") if args.len() == 3 => self.load_plugin(&args[2]),
            Some("list") if args.len() == 2 => {
                for path in &self.plugins.loaded {
                    outputln!("{}", path.to_string_lossy().escape_default());
                }
                Ok(0)
            }
            _ => Err("usage: bosh-plugin load PATH | list".into()),
        }
    }

    fn load_plugin(&mut self, path: &str) -> Result<i32> {
        let path = std::fs::canonicalize(path).map_err(|_| "cannot resolve plugin path")?;
        if self.plugins.loaded.contains(&path) {
            return Ok(0);
        }
        if self.plugins.loading.contains(&path) {
            return Err("recursive plugin load".into());
        }
        let source = path.to_str().ok_or("plugin path must be UTF-8")?.to_owned();
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC | libc::O_NOFOLLOW)
            .open(&path)
            .map_err(|_| "cannot open plugin")?;
        let metadata = file.metadata().map_err(|_| "cannot inspect plugin")?;
        if !metadata.is_file() {
            return Err("plugin must be a regular file".into());
        }
        if metadata.mode() & 0o022 != 0
            || ![0, unsafe { libc::geteuid() }].contains(&metadata.uid())
        {
            return Err("unsafe plugin ownership or permissions".into());
        }
        let mut text = String::new();
        file.take(1024 * 1024 + 1)
            .read_to_string(&mut text)
            .map_err(|_| "cannot read UTF-8 plugin")?;
        if text.len() > 1024 * 1024 {
            return Err("plugin size limit exceeded".into());
        }
        if text.lines().next() != Some("# bosh-plugin v1") {
            return Err("plugin requires a # bosh-plugin v1 header".into());
        }
        let ast = syntax::parse(&text).map_err(|_| "invalid plugin syntax")?;
        self.plugins.loading.insert(path.clone());
        let old_source = std::mem::replace(&mut self.source, source);
        let old_args = self.args.clone();
        let result = self.eval(&ast);
        self.source = old_source;
        self.args = old_args;
        self.plugins.loading.remove(&path);
        let result = if let Flow::Return(code) = self.flow {
            self.flow = Flow::None;
            Ok(code)
        } else {
            result.map_err(|_| "plugin initialization failed".to_string())
        };
        if result == Ok(0) && self.flow == Flow::None {
            self.plugins.loaded.insert(path);
        }
        result
    }

    pub fn hook_command(&mut self, args: &[String]) -> Result<i32> {
        if args.len() == 2 && args[1] == "list" {
            for (event, function) in &self.plugins.hooks {
                outputln!("{event} {function}");
            }
            return Ok(0);
        }
        if args.len() != 4 || !matches!(args[1].as_str(), "add" | "remove") {
            return Err("usage: bosh-hook add|remove EVENT FUNCTION | list".into());
        }
        if !matches!(args[2].as_str(), "precmd" | "preexec") || !syntax::valid_name(&args[3]) {
            return Err("invalid hook event or function name".into());
        }
        let hook = (args[2].clone(), args[3].clone());
        if args[1] == "remove" {
            self.plugins.hooks.retain(|h| h != &hook);
        } else {
            if !self.functions.contains_key(&args[3]) {
                return Err("hook requires an existing shell function".into());
            }
            if !self.plugins.hooks.contains(&hook) {
                self.plugins.hooks.push(hook);
            }
        }
        Ok(0)
    }

    pub fn dispatch_hooks(&mut self, event: &str, input: Option<&str>) {
        if !self.interactive || self.plugins.dispatching {
            return;
        }
        self.plugins.dispatching = true;
        let hooks = self.plugins.hooks.clone();
        let status = self.status;
        let args = self.args.clone();
        let flow = self.flow.clone();
        let errexit = self.errexit;
        for (_, name) in hooks.iter().filter(|(e, _)| e == event) {
            self.status = status;
            self.args = input.map(|s| vec![s.into()]).unwrap_or_default();
            self.flow = Flow::None;
            self.errexit = false;
            let result = match self.functions.get(name).cloned() {
                Some(body) => self.eval(&body),
                None => Err("hook function no longer exists".into()),
            };
            let failed = match self.flow {
                Flow::Return(code) => code != 0,
                Flow::None => result != Ok(0),
                _ => true,
            };
            if failed {
                diagnostic!("bosh: {event} hook {name} failed");
            }
        }
        self.status = status;
        self.args = args;
        self.flow = flow;
        self.errexit = errexit;
        self.plugins.dispatching = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_preserve_caller_state_and_pass_input_as_data() {
        let mut shell = Shell::new();
        shell.run("first() { SEEN=$?; INPUT=$1; ORDER=${ORDER}a; return 3; }; second() { ORDER=${ORDER}b; }; bosh-hook add preexec first; bosh-hook add preexec second").unwrap();
        shell.interactive = true;
        shell.status = 42;
        shell.args = vec!["caller".into()];
        shell.errexit = true;
        shell.dispatch_hooks("preexec", Some("$(touch should-not-exist); literal"));
        assert_eq!(shell.status, 42);
        assert_eq!(shell.args, ["caller"]);
        assert!(shell.errexit);
        assert!(shell.flow == Flow::None);
        assert_eq!(shell.env.text("SEEN"), "42");
        assert_eq!(
            shell.env.text("INPUT"),
            "$(touch should-not-exist); literal"
        );
        assert_eq!(shell.env.text("ORDER"), "ab");
    }

    #[test]
    fn hook_changes_apply_on_next_dispatch_and_errors_do_not_stop_later_hooks() {
        let mut shell = Shell::new();
        shell.run("first() { bosh-hook remove precmd second; X=${BOSH_MISSING_TEST?}; }; second() { ORDER=${ORDER}b; }; bosh-hook add precmd first; bosh-hook add precmd second").unwrap();
        shell.env.vars.remove("BOSH_MISSING_TEST");
        shell.interactive = true;
        shell.dispatch_hooks("precmd", None);
        assert_eq!(shell.env.text("ORDER"), "b");
        shell.dispatch_hooks("precmd", None);
        assert_eq!(shell.env.text("ORDER"), "b");
    }
}
