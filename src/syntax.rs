#[derive(Clone, Debug)]
pub enum Node {
    List(Vec<Node>),
    And(Box<Node>, Box<Node>, bool),
    Pipe(Vec<Node>, bool),
    Simple(Vec<String>),
    Array(String, Vec<String>),
    Redirect(Box<Node>, Vec<Redirect>),
    Group(Box<Node>, bool),
    If(Box<Node>, Box<Node>, Option<Box<Node>>),
    While(Box<Node>, Box<Node>, bool),
    For(String, Option<Vec<String>>, Box<Node>),
    Function(String, Box<Node>),
    Case(String, Vec<(Vec<String>, Node)>),
    Conditional(Condition),
    Background(Box<Node>),
}
#[derive(Clone, Debug)]
pub struct Redirect {
    pub fd: i32,
    pub op: String,
    pub word: String,
}
#[derive(Clone, Debug)]
pub enum Condition {
    Test(Vec<String>),
    Not(Box<Condition>),
    And(Box<Condition>, Box<Condition>),
    Or(Box<Condition>, Box<Condition>),
}
pub type Result<T> = std::result::Result<T, String>;

pub fn balanced(chars: &[char], start: usize, open: char, close: char) -> Result<usize> {
    let mut depth = 1;
    let mut quote = None;
    let mut i = start;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && quote != Some('\'') {
            i += 2;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Ok(i);
            }
        }
        i += 1;
    }
    Err("incomplete substitution".into())
}

pub fn lex(input: &str) -> Result<Vec<String>> {
    if input.contains('\0') {
        return Err("NUL in shell input".into());
    }
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut i = 0;
    let mut heredoc_start = 0;
    let mut in_condition = false;
    let mut scanned_tokens = 0;
    let flush = |word: &mut String, tokens: &mut Vec<String>| {
        if !word.is_empty() {
            tokens.push(std::mem::take(word));
        }
    };
    while i < chars.len() {
        for token in &tokens[scanned_tokens..] {
            if token == "[[" {
                in_condition = true;
            } else if token == "]]" {
                in_condition = false;
            }
        }
        scanned_tokens = tokens.len();
        let c = chars[i];
        if c == '\\' && quote != Some('\'') {
            if i + 1 == chars.len() {
                return Err("incomplete escape".into());
            }
            if chars[i + 1] != '\n' {
                word.push(c);
                word.push(chars[i + 1]);
            }
            i += 2;
            continue;
        }
        if c == '$' && quote != Some('\'') && matches!(chars.get(i + 1), Some('(' | '{')) {
            let open = chars[i + 1];
            let close = if open == '(' { ')' } else { '}' };
            let end = balanced(&chars, i + 2, open, close)?;
            word.extend(chars[i..=end].iter());
            i = end + 1;
            continue;
        }
        if let Some(q) = quote {
            word.push(c);
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
            word.push(c);
            i += 1;
            continue;
        }
        if c == '#' && word.is_empty() {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == ' ' || c == '\t' || c == '\r' {
            flush(&mut word, &mut tokens);
            i += 1;
            continue;
        }
        if c == '\n' {
            flush(&mut word, &mut tokens);
            i += 1;
            let end = tokens.len();
            for t in heredoc_start..end {
                let op = tokens[t].trim_start_matches(|c: char| c.is_ascii_digit());
                if !matches!(op, "<<" | "<<-") {
                    continue;
                }
                let strip = op == "<<-";
                let raw = tokens
                    .get(t + 1)
                    .ok_or("missing here-document delimiter")?
                    .clone();
                let quoted = raw.contains(['\'', '"', '\\']);
                let delimiter = raw.replace(['\'', '"', '\\'], "");
                let mut body = String::new();
                let mut found = false;
                while i < chars.len() {
                    let start = i;
                    while i < chars.len() && chars[i] != '\n' {
                        i += 1;
                    }
                    let line: String = chars[start..i].iter().collect();
                    let line = if strip {
                        line.trim_start_matches('\t')
                    } else {
                        &line
                    };
                    let newline = i < chars.len();
                    if newline {
                        i += 1;
                    }
                    if line == delimiter {
                        found = true;
                        break;
                    }
                    body.push_str(line);
                    if newline {
                        body.push('\n');
                    }
                }
                if !found {
                    return Err("incomplete here-document".into());
                }
                tokens[t + 1] = format!("\0{}{}", if quoted { 'q' } else { 'e' }, body);
            }
            heredoc_start = tokens.len();
            tokens.push(";".into());
            continue;
        }
        let condition_rhs = in_condition
            && tokens
                .last()
                .is_some_and(|t| matches!(t.as_str(), "=" | "==" | "!=" | "=~"));
        if condition_rhs && c == '(' {
            let end = balanced(&chars, i + 1, '(', ')')?;
            word.extend(chars[i..=end].iter());
            i = end + 1;
            continue;
        }
        if condition_rhs && matches!(c, '<' | '>') {
            word.push(c);
            i += 1;
            continue;
        }
        if ";&|()< >".contains(c) && c != ' ' {
            let mut op = c.to_string();
            if matches!(
                (c, chars.get(i + 1)),
                ('&', Some('&'))
                    | ('|', Some('|'))
                    | ('>', Some('>' | '&' | '|'))
                    | ('<', Some('<' | '&' | '>'))
                    | (';', Some(';'))
            ) {
                i += 1;
                op.push(chars[i]);
            }
            if op == "<<" && chars.get(i + 1) == Some(&'-') {
                i += 1;
                op.push('-');
            }
            if (c == '>' || c == '<')
                && !word.is_empty()
                && word.chars().all(|x| x.is_ascii_digit())
            {
                op = format!("{}{}", std::mem::take(&mut word), op);
            }
            flush(&mut word, &mut tokens);
            tokens.push(op);
            i += 1;
            continue;
        }
        word.push(c);
        i += 1;
    }
    if quote.is_some() {
        return Err("incomplete quote".into());
    }
    flush(&mut word, &mut tokens);
    Ok(tokens)
}

pub fn parse(input: &str) -> Result<Node> {
    let mut p = Parser {
        tokens: lex(input)?,
        pos: 0,
        depth: 0,
    };
    let node = p.list(&[])?;
    if p.pos != p.tokens.len() {
        return Err("unexpected token".into());
    }
    Ok(node)
}
struct Parser {
    tokens: Vec<String>,
    pos: usize,
    depth: usize,
}
impl Parser {
    fn peek(&self) -> &str {
        self.tokens.get(self.pos).map(String::as_str).unwrap_or("")
    }
    fn take(&mut self) -> Result<String> {
        let s = self
            .tokens
            .get(self.pos)
            .cloned()
            .ok_or("unexpected end of input")?;
        self.pos += 1;
        Ok(s)
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.peek() == s {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(format!("expected {s}"))
        }
    }
    fn separators(&mut self) {
        while self.eat(";") {}
    }
    fn list(&mut self, stop: &[&str]) -> Result<Node> {
        self.depth += 1;
        if self.depth > 128 {
            return Err("syntax nesting limit exceeded".into());
        }
        let mut nodes = Vec::new();
        self.separators();
        while !self.peek().is_empty() && !stop.contains(&self.peek()) {
            let mut node = self.and_or()?;
            if self.eat("&") {
                node = Node::Background(Box::new(node));
                nodes.push(node);
                self.separators();
                continue;
            }
            nodes.push(node);
            if self.eat(";") {
                self.separators();
            } else if !self.peek().is_empty() && !stop.contains(&self.peek()) {
                return Err("expected command separator".into());
            }
        }
        self.depth -= 1;
        Ok(Node::List(nodes))
    }
    fn and_or(&mut self) -> Result<Node> {
        let mut node = self.pipeline()?;
        let mut chain = 0;
        while matches!(self.peek(), "&&" | "||") {
            chain += 1;
            if chain > 128 {
                return Err("logical chain limit exceeded".into());
            }
            let and = self.take()? == "&&";
            self.separators();
            node = Node::And(Box::new(node), Box::new(self.pipeline()?), and);
        }
        Ok(node)
    }
    fn pipeline(&mut self) -> Result<Node> {
        let neg = self.eat("!");
        let mut nodes = vec![self.command()?];
        while self.eat("|") {
            self.separators();
            nodes.push(self.command()?);
        }
        if nodes.len() == 1 && !neg {
            Ok(nodes.remove(0))
        } else {
            Ok(Node::Pipe(nodes, neg))
        }
    }
    fn if_tail(&mut self) -> Result<Node> {
        self.depth += 1;
        if self.depth > 128 {
            return Err("syntax nesting limit exceeded".into());
        }
        let result = self.if_tail_inner();
        self.depth -= 1;
        result
    }
    fn if_tail_inner(&mut self) -> Result<Node> {
        let cond = self.list(&["then"])?;
        self.expect("then")?;
        let yes = self.list(&["else", "elif", "fi"])?;
        let no = if self.eat("else") {
            Some(Box::new(self.list(&["fi"])?))
        } else if self.eat("elif") {
            return Ok(Node::If(
                Box::new(cond),
                Box::new(yes),
                Some(Box::new(self.if_tail()?)),
            ));
        } else {
            None
        };
        self.expect("fi")?;
        Ok(Node::If(Box::new(cond), Box::new(yes), no))
    }
    fn command(&mut self) -> Result<Node> {
        self.depth += 1;
        if self.depth > 128 {
            return Err("syntax nesting limit exceeded".into());
        }
        let result = self.command_inner();
        self.depth -= 1;
        result
    }
    fn command_inner(&mut self) -> Result<Node> {
        let node = match self.peek() {
            "if" => {
                self.take()?;
                self.if_tail()?
            }
            "while" | "until" => {
                let until = self.take()? == "until";
                let cond = self.list(&["do"])?;
                self.expect("do")?;
                let body = self.list(&["done"])?;
                self.expect("done")?;
                Node::While(Box::new(cond), Box::new(body), until)
            }
            "case" => {
                self.take()?;
                let word = self.take()?;
                self.separators();
                self.expect("in")?;
                self.separators();
                let mut arms = Vec::new();
                while !matches!(self.peek(), "esac" | "") {
                    self.eat("(");
                    let mut patterns = vec![self.take()?];
                    while self.eat("|") {
                        patterns.push(self.take()?);
                    }
                    self.expect(")")?;
                    let body = self.list(&[";;", "esac"])?;
                    arms.push((patterns, body));
                    if self.eat(";;") {
                        self.separators();
                    } else {
                        break;
                    }
                }
                self.expect("esac")?;
                Node::Case(word, arms)
            }
            "for" => {
                self.take()?;
                let name = self.take()?;
                if !valid_name(&name) {
                    return Err("invalid loop variable".into());
                }
                let mut words = None;
                if self.eat("in") {
                    let mut w = Vec::new();
                    while !matches!(self.peek(), ";" | "") {
                        w.push(self.take()?);
                    }
                    words = Some(w);
                }
                self.separators();
                self.expect("do")?;
                let body = self.list(&["done"])?;
                self.expect("done")?;
                Node::For(name, words, Box::new(body))
            }
            "{" | "(" => {
                let sub = self.take()? == "(";
                let end = if sub { ")" } else { "}" };
                let body = self.list(&[end])?;
                self.expect(end)?;
                Node::Group(Box::new(body), sub)
            }
            "[[" => {
                self.take()?;
                let c = self.cond_or()?;
                self.expect("]]")?;
                Node::Conditional(c)
            }
            "" | ";" | "&" | "|" | "&&" | "||" | ")" | "}" => return Err("expected command".into()),
            _ => {
                if self.tokens.get(self.pos + 1).is_some_and(|x| x == "(")
                    && self.peek().ends_with('=')
                {
                    let name = self.take()?;
                    self.expect("(")?;
                    let mut words = Vec::new();
                    while !matches!(self.peek(), ")" | "") {
                        if self.eat(";") {
                            continue;
                        }
                        words.push(self.take()?);
                    }
                    self.expect(")")?;
                    Node::Array(name.trim_end_matches('=').into(), words)
                } else if self.tokens.get(self.pos + 1).is_some_and(|x| x == "(")
                    && self.tokens.get(self.pos + 2).is_some_and(|x| x == ")")
                {
                    let name = self.take()?;
                    if !valid_name(&name) {
                        return Err("invalid function name".into());
                    }
                    self.pos += 2;
                    self.separators();
                    Node::Function(name, Box::new(self.command()?))
                } else {
                    let mut words = Vec::new();
                    let mut redirects = Vec::new();
                    while !matches!(
                        self.peek(),
                        "" | ";" | "&" | "|" | "&&" | "||" | ")" | "}" | ";;"
                    ) {
                        if self.redir_start() {
                            redirects.push(self.redirect()?);
                        } else {
                            words.push(self.take()?);
                        }
                    }
                    if words.is_empty() && redirects.is_empty() {
                        return Err("expected command".into());
                    }
                    let simple = Node::Simple(words);
                    return Ok(if redirects.is_empty() {
                        simple
                    } else {
                        Node::Redirect(Box::new(simple), redirects)
                    });
                }
            }
        };
        let mut redirects = Vec::new();
        while self.redir_start() {
            redirects.push(self.redirect()?);
        }
        Ok(if redirects.is_empty() {
            node
        } else {
            Node::Redirect(Box::new(node), redirects)
        })
    }
    fn redir_start(&self) -> bool {
        let op = self.peek().trim_start_matches(|c: char| c.is_ascii_digit());
        matches!(
            op,
            "<" | ">" | ">>" | ">&" | "<&" | ">|" | "<>" | "<<" | "<<-"
        )
    }
    fn redirect(&mut self) -> Result<Redirect> {
        let token = self.take()?;
        let op = token.trim_start_matches(|c: char| c.is_ascii_digit());

        let prefix = &token[..token.len() - op.len()];
        let fd = if prefix.is_empty() {
            if op.starts_with('<') { 0 } else { 1 }
        } else {
            prefix.parse().map_err(|_| "invalid file descriptor")?
        };
        Ok(Redirect {
            fd,
            op: op.into(),
            word: self.take()?,
        })
    }
    fn cond_or(&mut self) -> Result<Condition> {
        let mut c = self.cond_and()?;
        let mut chain = 0;
        while self.eat("||") {
            chain += 1;
            if chain > 128 {
                return Err("logical chain limit exceeded".into());
            }
            c = Condition::Or(Box::new(c), Box::new(self.cond_and()?));
        }
        Ok(c)
    }
    fn cond_and(&mut self) -> Result<Condition> {
        let mut c = self.cond_atom()?;
        let mut chain = 0;
        while self.eat("&&") {
            chain += 1;
            if chain > 128 {
                return Err("logical chain limit exceeded".into());
            }
            c = Condition::And(Box::new(c), Box::new(self.cond_atom()?));
        }
        Ok(c)
    }
    fn cond_atom(&mut self) -> Result<Condition> {
        self.depth += 1;
        if self.depth > 128 {
            return Err("condition nesting limit exceeded".into());
        }
        let c = if self.eat("!") {
            Condition::Not(Box::new(self.cond_atom()?))
        } else if self.eat("(") {
            let c = self.cond_or()?;
            self.expect(")")?;
            c
        } else {
            let mut words = vec![self.take()?];
            if words[0].starts_with('-') && words[0].len() == 2 {
                words.push(self.take()?);
            } else if matches!(
                self.peek(),
                "=" | "=="
                    | "!="
                    | "=~"
                    | "<"
                    | ">"
                    | "-eq"
                    | "-ne"
                    | "-lt"
                    | "-gt"
                    | "-le"
                    | "-ge"
                    | "-nt"
                    | "-ot"
                    | "-ef"
            ) {
                words.push(self.take()?);
                words.push(self.take()?);
            }
            Condition::Test(words)
        };
        self.depth -= 1;
        Ok(c)
    }
}
pub fn valid_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next()
        .is_some_and(|x| x == '_' || x.is_ascii_alphabetic())
        && c.all(|x| x == '_' || x.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    #[test]
    fn malformed_inputs_do_not_panic() {
        let alphabet = b"abc $'\"\\;|&(){}[]<>\n#=";
        let mut state = 42u64;
        for length in 0..160 {
            for _ in 0..40 {
                let input = (0..length)
                    .map(|_| {
                        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                        alphabet[(state as usize) % alphabet.len()] as char
                    })
                    .collect::<String>();
                let _ = super::parse(&input);
            }
        }
    }
}
