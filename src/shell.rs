use crate::{
    environment::{Environment, Value},
    expand::Mode,
    syntax::{self, Condition, Node, Redirect, Result},
    system,
};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::{fd::FromRawFd, unix::process::ExitStatusExt},
    process::Command,
};

#[derive(Clone, PartialEq)]
pub enum Flow {
    None,
    Exit(i32),
    Return(i32),
    Break,
    Continue,
}
#[derive(Clone)]
pub struct Shell {
    pub ui: crate::interactive::Settings,
    pub history: crate::history::SharedHistory,
    pub prompt: crate::prompt::PromptConfig,
    pub plugins: crate::plugins::Plugins,
    pub env: Environment,
    pub env_files: Vec<crate::direnv::EnvFile>,
    pub status: i32,
    pub args: Vec<String>,
    pub name: String,
    pub pid: u32,
    pub source: String,
    pub flow: Flow,
    pub functions: BTreeMap<String, Node>,
    pub nounset: bool,
    pub errexit: bool,
    pub pipefail: bool,
    pub tested: usize,
    pub retain_redirections: bool,
    pub reserved_fds: Vec<i32>,
    pub expansion_depth: usize,
    pub noglob: bool,
    pub last_background: Option<i32>,
    pub jobs: Vec<crate::jobs::Job>,
    pub depth: usize,
    pub interactive: bool,
    pub option_cursor: Option<(u64, usize)>,
}
impl Shell {
    pub fn new() -> Self {
        Self {
            ui: crate::interactive::Settings::default(),
            history: crate::history::SharedHistory::default(),
            prompt: crate::prompt::PromptConfig::default(),
            plugins: crate::plugins::Plugins::default(),
            env: Environment::inherited(),
            env_files: Vec::new(),
            status: 0,
            args: vec![],
            name: "bosh".into(),
            pid: std::process::id(),
            source: "command".into(),
            flow: Flow::None,
            functions: BTreeMap::new(),
            nounset: false,
            errexit: false,
            pipefail: false,
            tested: 0,
            retain_redirections: false,
            reserved_fds: Vec::new(),
            expansion_depth: 0,
            noglob: false,
            last_background: None,
            jobs: vec![],
            depth: 0,
            interactive: false,
            option_cursor: None,
        }
    }
    pub fn run(&mut self, text: &str) -> Result<i32> {
        if text.len() > 16 * 1024 * 1024 {
            return Err("script size limit exceeded".into());
        }
        let ast = syntax::parse(text)?;
        self.eval(&ast)
    }
    pub fn eval(&mut self, node: &Node) -> Result<i32> {
        self.depth += 1;
        if self.depth > 128 {
            self.depth -= 1;
            return Err("execution nesting limit exceeded".into());
        }
        let mut result = self.eval_inner(node);
        if system::take_output_error() {
            result = Ok(1);
        }
        self.depth -= 1;
        if let Ok(code) = result {
            if code != 0
                && self.errexit
                && self.tested == 0
                && !matches!(
                    node,
                    Node::And(..)
                        | Node::If(..)
                        | Node::While(..)
                        | Node::Pipe(_, true)
                        | Node::List(_)
                )
            {
                self.flow = Flow::Exit(code);
            }
            self.status = code;
        }
        result
    }
    fn eval_inner(&mut self, node: &Node) -> Result<i32> {
        match node {
            Node::List(nodes) => {
                let mut code = 0;
                for n in nodes {
                    if self.flow != Flow::None {
                        break;
                    }
                    code = self.eval(n)?;
                }
                Ok(code)
            }
            Node::And(a, b, and) => {
                self.tested += 1;
                let result = self.eval(a);
                self.tested -= 1;
                let code = result?;
                if self.flow == Flow::None && (code == 0) == *and {
                    self.eval(b)
                } else {
                    Ok(code)
                }
            }
            Node::Pipe(nodes, neg) => {
                if *neg {
                    self.tested += 1;
                }
                let result = self.pipeline(nodes);
                if *neg {
                    self.tested -= 1;
                }
                let c = result?;
                Ok(if *neg { i32::from(c == 0) } else { c })
            }
            Node::Simple(words) => self.simple(words),
            Node::Array(name, words) => {
                let append = name.ends_with('+');
                let name = name.trim_end_matches('+');
                if !syntax::valid_name(name) {
                    return Err("invalid array name".into());
                }
                let mut values = Vec::new();
                for w in words {
                    values.extend(self.expand(w, Mode::Normal)?);
                }
                let value = if matches!(self.env.get(name), Some(Value::Map(_))) {
                    if values.len() % 2 != 0 {
                        return Err("associative array requires key/value pairs".into());
                    }
                    let mut m = if append {
                        match self.env.get(name) {
                            Some(Value::Map(m)) => m.clone(),
                            _ => BTreeMap::new(),
                        }
                    } else {
                        BTreeMap::new()
                    };
                    for pair in values.chunks(2) {
                        m.insert(pair[0].clone(), pair[1].clone());
                    }
                    Value::Map(m)
                } else {
                    if append && let Some(Value::Array(a)) = self.env.get(name) {
                        let mut all = a.clone();
                        all.extend(values);
                        values = all;
                    }
                    Value::Array(values)
                };
                self.env.set(name, value, &self.source)?;
                Ok(0)
            }
            Node::Redirect(node, redirs) => {
                let mut guard = self.redirect(redirs)?;
                let saved_count = self.reserved_fds.len();
                self.reserved_fds
                    .extend(guard.0.iter().filter_map(|(_, fd)| *fd));
                let result = self.eval(node);
                self.reserved_fds.truncate(saved_count);
                if self.retain_redirections {
                    guard.commit();
                    self.retain_redirections = false;
                }
                drop(guard);
                result
            }
            Node::Group(node, false) => self.eval(node),
            Node::Group(node, true) => self.subshell(node),
            Node::If(cond, yes, no) => {
                self.tested += 1;
                let result = self.eval(cond);
                self.tested -= 1;
                if result? == 0 {
                    self.eval(yes)
                } else if let Some(no) = no {
                    self.eval(no)
                } else {
                    Ok(0)
                }
            }
            Node::While(cond, body, until) => {
                let mut c = 0;
                loop {
                    self.tested += 1;
                    let result = self.eval(cond);
                    self.tested -= 1;
                    let test = result?;
                    if (test == 0) == *until || self.flow != Flow::None {
                        break;
                    }
                    c = self.eval(body)?;
                    match self.flow {
                        Flow::Break => {
                            self.flow = Flow::None;
                            break;
                        }
                        Flow::Continue => self.flow = Flow::None,
                        Flow::None => {}
                        _ => break,
                    }
                }
                Ok(c)
            }
            Node::For(name, words, body) => {
                let mut values = Vec::new();
                if let Some(words) = words {
                    for w in words {
                        values.extend(self.expand(w, Mode::Normal)?);
                    }
                } else {
                    values = self.args.clone();
                }
                let mut c = 0;
                for v in values {
                    self.env.set(name, Value::Scalar(v), &self.source)?;
                    c = self.eval(body)?;
                    match self.flow {
                        Flow::Break => {
                            self.flow = Flow::None;
                            break;
                        }
                        Flow::Continue => self.flow = Flow::None,
                        Flow::None => {}
                        _ => break,
                    }
                }
                Ok(c)
            }
            Node::Case(word, arms) => {
                let value = self.one(word)?;
                for (patterns, body) in arms {
                    for p in patterns {
                        let pattern = self.expand(p, Mode::Pattern)?.join(" ");
                        if system::pattern(&pattern, &value) {
                            return self.eval(body);
                        }
                    }
                }
                Ok(0)
            }
            Node::Function(name, body) => {
                self.functions.insert(name.clone(), *body.clone());
                Ok(0)
            }
            Node::Conditional(cond) => Ok(i32::from(!self.condition(cond)?)),
            Node::Background(node) => {
                flush();
                let pid = system::fork().map_err(io_error)?;
                if pid == 0 {
                    system::process_group(0, 0);
                    self.interactive = false;
                    system::child_signals();
                    let c = self.eval(node).unwrap_or(2);
                    flush();
                    system::exit(c);
                }
                system::process_group(pid, pid);
                self.jobs.push(crate::jobs::Job {
                    group: pid,
                    pids: vec![pid],
                    stopped: false,
                });
                self.last_background = Some(pid);
                Ok(0)
            }
        }
    }
    fn subshell(&mut self, node: &Node) -> Result<i32> {
        flush();
        let interactive = self.interactive;
        let pid = system::fork().map_err(io_error)?;
        if pid == 0 {
            if interactive {
                system::process_group(0, 0);
            }
            self.interactive = false;
            system::child_signals();
            let code = match self.eval(node) {
                Ok(c) => c,
                Err(e) => {
                    diagnostic!("bosh: {e}");
                    2
                }
            };
            flush();
            system::exit(code);
        }
        if interactive {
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
    fn pipeline(&mut self, nodes: &[Node]) -> Result<i32> {
        let mut previous = None;
        let mut children = Vec::new();
        let mut group = 0;
        let interactive = self.interactive;
        let setup = (|| -> Result<()> {
            for (i, node) in nodes.iter().enumerate() {
                let next = if i + 1 < nodes.len() {
                    Some(system::pipe().map_err(io_error)?)
                } else {
                    None
                };
                flush();
                let pid = match system::fork() {
                    Ok(p) => p,
                    Err(e) => {
                        if let Some((r, w)) = next {
                            system::close(r);
                            system::close(w);
                        }
                        return Err(io_error(e));
                    }
                };
                if pid == 0 {
                    if interactive {
                        system::process_group(0, group);
                        self.interactive = false;
                    }
                    system::child_signals();
                    if let Some(fd) = previous {
                        if system::dup2(fd, 0).is_err() {
                            system::exit(1);
                        }
                        system::close(fd);
                    }
                    if let Some((r, w)) = next {
                        system::close(r);
                        if system::dup2(w, 1).is_err() {
                            system::exit(1);
                        }
                        system::close(w);
                    }
                    let code = match self.eval(node) {
                        Ok(c) => c,
                        Err(e) => {
                            diagnostic!("bosh: {e}");
                            2
                        }
                    };
                    flush();
                    system::exit(code);
                }
                if interactive {
                    if group == 0 {
                        group = pid;
                    }
                    system::process_group(pid, group);
                    system::foreground(group);
                }
                children.push(pid);
                if let Some(fd) = previous.take() {
                    system::close(fd);
                }
                if let Some((r, w)) = next {
                    system::close(w);
                    previous = Some(r);
                }
            }
            Ok(())
        })();
        if let Some(fd) = previous {
            system::close(fd);
        }
        if interactive {
            let code = self.wait_foreground(crate::jobs::Job {
                group,
                pids: children,
                stopped: false,
            });
            setup?;
            return Ok(code);
        }
        let mut code = 0;
        for pid in children {
            let status = system::wait(pid);
            if !self.pipefail || status != 0 {
                code = status;
            }
        }
        setup?;
        Ok(code)
    }
    pub fn capture(&mut self, text: &str) -> Result<String> {
        let node = syntax::parse(text)?;
        let (r, w) = system::pipe().map_err(io_error)?;
        flush();
        let pid = match system::fork() {
            Ok(p) => p,
            Err(e) => {
                system::close(r);
                system::close(w);
                return Err(io_error(e));
            }
        };
        if pid == 0 {
            self.interactive = false;
            system::child_signals();
            system::close(r);
            if system::dup2(w, 1).is_err() {
                system::exit(1);
            }
            system::close(w);
            let code = match self.eval(&node) {
                Ok(c) => c,
                Err(e) => {
                    diagnostic!("bosh: {e}");
                    2
                }
            };
            flush();
            system::exit(code);
        }
        system::close(w);
        let mut out = Vec::new();
        let mut file = unsafe { File::from_raw_fd(r) };
        let result = file.read_to_end(&mut out);
        self.status = system::wait(pid);
        result.map_err(io_error)?;
        while out.last() == Some(&b'\n') {
            out.pop();
        }
        String::from_utf8(out)
            .map_err(|_| "non-UTF-8 command substitution is not supported yet".into())
    }
    fn redirect(&mut self, redirs: &[Redirect]) -> Result<FdGuard> {
        let mut guard = FdGuard(Vec::new());
        let minimum = redirs
            .iter()
            .map(|r| r.fd)
            .max()
            .unwrap_or(2)
            .saturating_add(1)
            .max(10);
        for redir in redirs {
            if self.reserved_fds.contains(&redir.fd) {
                return Err("file descriptor is internal".into());
            }
            if !(0..=1023).contains(&redir.fd) {
                return Err("file descriptor outside supported range".into());
            }
            let value = if matches!(redir.op.as_str(), "<<" | "<<-") {
                let raw = redir
                    .word
                    .strip_prefix('\0')
                    .ok_or("missing here-document body")?;
                if let Some(body) = raw.strip_prefix('q') {
                    body.to_string()
                } else {
                    let body = raw.strip_prefix('e').ok_or("invalid here-document")?;
                    let escaped = body.replace('"', "\\\"");
                    self.one(&format!("\"{escaped}\""))?
                }
            } else {
                self.one(&redir.word)?
            };
            let old = match system::duplicate(redir.fd, minimum) {
                Ok(fd) => Some(fd),
                Err(e) if e.raw_os_error() == Some(libc::EBADF) => None,
                Err(e) => return Err(io_error(e)),
            };
            guard.0.push((redir.fd, old));
            if matches!(redir.op.as_str(), ">&" | "<&") {
                if value == "-" {
                    system::close(redir.fd);
                } else {
                    let fd = value
                        .parse::<i32>()
                        .map_err(|_| "invalid file descriptor")?;
                    if self.reserved_fds.contains(&fd)
                        || guard.0.iter().any(|(_, saved)| *saved == Some(fd))
                    {
                        return Err("file descriptor is internal".into());
                    }
                    if !(0..=1023).contains(&fd) {
                        return Err("file descriptor outside supported range".into());
                    }
                    system::dup2(fd, redir.fd).map_err(io_error)?;
                }
                continue;
            }
            if matches!(redir.op.as_str(), "<<" | "<<-") {
                let mut file = system::anonymous_file().map_err(io_error)?;
                file.write_all(value.as_bytes()).map_err(io_error)?;
                file.seek(SeekFrom::Start(0)).map_err(io_error)?;
                system::install_file(file, redir.fd).map_err(io_error)?;
                continue;
            }
            let mut opts = OpenOptions::new();
            match redir.op.as_str() {
                "<" => {
                    opts.read(true);
                }
                ">" | ">|" => {
                    opts.write(true).create(true).truncate(true);
                }
                ">>" => {
                    opts.write(true).create(true).append(true);
                }
                "<>" => {
                    opts.read(true).write(true).create(true);
                }
                _ => return Err("unsupported redirection".into()),
            };
            let file = opts.open(value).map_err(io_error)?;
            system::install_file(file, redir.fd).map_err(io_error)?;
        }
        Ok(guard)
    }
    fn simple(&mut self, words: &[String]) -> Result<i32> {
        self.retain_redirections = false;
        let mut assignments = Vec::new();
        let mut start = 0;
        for word in words {
            if let Some((key, raw)) = word.split_once('=') {
                let base = key.split('[').next().unwrap_or(key).trim_end_matches('+');
                if syntax::valid_name(base) {
                    assignments.push((key.to_string(), raw.to_string()));
                    start += 1;
                    continue;
                }
            }
            break;
        }
        let mut args = Vec::new();
        for word in &words[start..] {
            args.extend(self.expand(word, Mode::Normal)?);
        }
        let special = args.first().is_some_and(|s| {
            matches!(
                s.as_str(),
                ":" | "."
                    | "break"
                    | "continue"
                    | "eval"
                    | "exec"
                    | "exit"
                    | "export"
                    | "readonly"
                    | "return"
                    | "set"
                    | "shift"
                    | "times"
                    | "trap"
                    | "unset"
            )
        });
        let saved = if args.is_empty() || special {
            None
        } else {
            Some(
                assignments
                    .iter()
                    .map(|(k, _)| {
                        let name = k.split('[').next().unwrap_or(k).trim_end_matches('+');
                        (name.to_string(), self.env.vars.get(name).cloned())
                    })
                    .collect::<BTreeMap<_, _>>(),
            )
        };
        let result = (|| {
            for (key, raw) in &assignments {
                let value = self.one(raw)?;
                self.assign(key, value)?;
                let name = key.split('[').next().unwrap_or(key).trim_end_matches('+');
                if !args.is_empty()
                    && let Some(v) = self.env.vars.get_mut(name)
                {
                    v.exported = true;
                }
            }
            if args.is_empty() {
                return Ok(self.status_if_substitution(words));
            }
            if let Some(body) = self.functions.get(&args[0]).cloned() {
                let old = std::mem::replace(&mut self.args, args[1..].to_vec());
                let result = self.eval(&body);
                self.args = old;
                if let Flow::Return(c) = self.flow {
                    self.flow = Flow::None;
                    Ok(c)
                } else {
                    result
                }
            } else if let Some(result) = self.builtin(&args) {
                result
            } else {
                self.external(&args)
            }
        })();
        if let Some(saved) = saved {
            for (k, v) in saved {
                if let Some(v) = v {
                    self.env.vars.insert(k, v);
                } else {
                    self.env.vars.remove(&k);
                }
            }
        }
        result
    }
    fn status_if_substitution(&self, words: &[String]) -> i32 {
        if words.iter().any(|w| w.contains("$(")) {
            self.status
        } else {
            0
        }
    }
    pub fn assign(&mut self, key: &str, value: String) -> Result<()> {
        if let Some((name, index)) = key.split_once('[') {
            let index = index.strip_suffix(']').ok_or("invalid array index")?;
            let mut existing = self
                .env
                .get(name)
                .cloned()
                .unwrap_or(Value::Array(Vec::new()));
            match &mut existing {
                Value::Map(m) => {
                    m.insert(self.one(index)?, value);
                }
                Value::Array(a) => {
                    let n = self.arithmetic(index)?;
                    let pos = if n < 0 { a.len() as i64 + n } else { n - 1 };
                    if !(0..1_000_000).contains(&pos) {
                        return Err("array index outside supported range".into());
                    }
                    a.resize(a.len().max(pos as usize + 1), String::new());
                    a[pos as usize] = value;
                }
                _ => return Err("indexed assignment requires an array".into()),
            }
            return self.env.set(name, existing, &self.source);
        }
        let name = key.trim_end_matches('+');
        if !syntax::valid_name(name) {
            return Err("invalid variable name".into());
        }
        let value = if key.ends_with('+') {
            format!("{}{}", self.env.text(name), value)
        } else {
            value
        };
        self.env.set(name, Value::Scalar(value), &self.source)
    }
    pub fn external(&mut self, args: &[String]) -> Result<i32> {
        let mut command = Command::new(&args[0]);
        command
            .args(&args[1..])
            .env_clear()
            .envs(self.env.exports());
        system::prepare_command(&mut command);
        if self.interactive {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        match command.spawn() {
            Ok(mut child) => {
                if self.interactive {
                    let pid = child.id() as i32;
                    system::process_group(pid, pid);
                    Ok(self.wait_foreground(crate::jobs::Job {
                        group: pid,
                        pids: vec![pid],
                        stopped: false,
                    }))
                } else {
                    let status = child.wait().map_err(io_error)?;
                    Ok(status
                        .code()
                        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)))
                }
            }
            Err(e) => {
                diagnostic!("bosh: cannot execute command ({:?})", e.kind());
                Ok(if e.kind() == std::io::ErrorKind::NotFound {
                    127
                } else {
                    126
                })
            }
        }
    }

    fn condition(&mut self, cond: &Condition) -> Result<bool> {
        match cond {
            Condition::Not(c) => Ok(!self.condition(c)?),
            Condition::And(a, b) => Ok(self.condition(a)? && self.condition(b)?),
            Condition::Or(a, b) => Ok(self.condition(a)? || self.condition(b)?),
            Condition::Test(words) => {
                let first = self.one(&words[0])?;
                if words.len() == 1 {
                    return Ok(!first.is_empty());
                }
                if words.len() == 2 {
                    let value = self.one(&words[1])?;
                    let meta = std::fs::metadata(&value).ok();
                    return Ok(match first.as_str() {
                        "-n" => !value.is_empty(),
                        "-z" => value.is_empty(),
                        "-e" => meta.is_some(),
                        "-f" => meta.is_some_and(|m| m.is_file()),
                        "-d" => meta.is_some_and(|m| m.is_dir()),
                        "-s" => meta.is_some_and(|m| m.len() > 0),
                        "-L" | "-h" => {
                            std::fs::symlink_metadata(&value).is_ok_and(|m| m.is_symlink())
                        }
                        "-r" => system::readable(&value, libc::R_OK),
                        "-w" => system::readable(&value, libc::W_OK),
                        "-x" => system::readable(&value, libc::X_OK),
                        "-v" => self.env.get(&value).is_some(),
                        _ => return Err("unsupported conditional operator".into()),
                    });
                }
                let op = &words[1];
                let rhs = if matches!(op.as_str(), "=" | "==" | "!=") {
                    self.expand(&words[2], Mode::Pattern)?.join(" ")
                } else {
                    self.one(&words[2])?
                };
                match op.as_str() {
                    "=" | "==" | "!=" => {
                        let yes = system::pattern(&rhs, &first);
                        Ok(if op == "!=" { !yes } else { yes })
                    }
                    "<" => Ok(first < rhs),
                    ">" => Ok(first > rhs),
                    "=~" => {
                        let regex = rhs;
                        if let Some(matches) = system::regex(&regex, &first)? {
                            let whole = matches.first().copied().flatten().unwrap_or((0, 0));
                            self.env.set(
                                "MATCH",
                                Value::Scalar(first.get(whole.0..whole.1).unwrap_or("").into()),
                                "regex match",
                            )?;
                            self.env.set(
                                "MBEGIN",
                                Value::Scalar(
                                    (first
                                        .get(..whole.0)
                                        .ok_or("regex character boundary mismatch")?
                                        .chars()
                                        .count()
                                        + 1)
                                    .to_string(),
                                ),
                                "regex match",
                            )?;
                            self.env.set(
                                "MEND",
                                Value::Scalar(
                                    first
                                        .get(..whole.1)
                                        .ok_or("regex character boundary mismatch")?
                                        .chars()
                                        .count()
                                        .to_string(),
                                ),
                                "regex match",
                            )?;
                            let captures = matches
                                .iter()
                                .skip(1)
                                .map(|m| {
                                    m.and_then(|(s, e)| first.get(s..e))
                                        .unwrap_or("")
                                        .to_string()
                                })
                                .collect();
                            self.env
                                .set("match", Value::Array(captures), "regex match")?;
                            Ok(true)
                        } else {
                            Ok(false)
                        }
                    }
                    "-eq" | "-ne" | "-lt" | "-gt" | "-le" | "-ge" => {
                        let a = self.arithmetic(&first)?;
                        let b = self.arithmetic(&rhs)?;
                        Ok(match op.as_str() {
                            "-eq" => a == b,
                            "-ne" => a != b,
                            "-lt" => a < b,
                            "-gt" => a > b,
                            "-le" => a <= b,
                            _ => a >= b,
                        })
                    }
                    _ => Err("unsupported binary condition".into()),
                }
            }
        }
    }
}
pub fn io_error(e: std::io::Error) -> String {
    format!("I/O error ({:?})", e.kind())
}
pub fn flush() {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
}
struct FdGuard(Vec<(i32, Option<i32>)>);
impl Drop for FdGuard {
    fn drop(&mut self) {
        flush();
        for (fd, saved) in self.0.iter().rev() {
            if let Some(saved) = saved {
                let _ = system::dup2(*saved, *fd);
                system::close(*saved);
            } else {
                system::close(*fd);
            }
        }
    }
}

impl FdGuard {
    fn commit(&mut self) {
        for (_, saved) in self.0.drain(..) {
            if let Some(fd) = saved {
                system::close(fd);
            }
        }
    }
}

#[cfg(test)]
mod assignment_tests {
    use super::*;

    #[test]
    fn temporary_environment_is_restored_after_assignment_errors() {
        for code in [
            "BOSH_TEST_A=new BOSH_TEST_R=bad true",
            "BOSH_TEST_A=new BOSH_TEST_B=${BOSH_TEST_MISSING?} true",
        ] {
            let mut shell = Shell::new();
            shell.env.vars.clear();
            shell
                .run("BOSH_TEST_A=original; readonly BOSH_TEST_R")
                .unwrap();
            let source = shell.env.vars["BOSH_TEST_A"].source.clone();
            assert!(shell.run(code).is_err());
            assert_eq!(shell.env.text("BOSH_TEST_A"), "original");
            assert!(!shell.env.vars["BOSH_TEST_A"].exported);
            assert_eq!(shell.env.vars["BOSH_TEST_A"].source, source);
            assert!(!shell.env.vars.contains_key("BOSH_TEST_B"));
        }
    }
}
