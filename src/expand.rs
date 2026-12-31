use crate::{
    environment::Value,
    shell::Shell,
    syntax::{Result, balanced},
    system,
};
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Normal,
    Single,
    Pattern,
}
#[derive(Default)]
struct Field {
    chars: Vec<(char, bool, bool)>,
    keep: bool,
}
impl Field {
    fn push(&mut self, s: &str, quoted: bool, split: bool) {
        self.chars.extend(s.chars().map(|c| (c, quoted, split)));
        if quoted {
            self.keep = true;
        }
    }
}
impl Shell {
    pub fn expand(&mut self, raw: &str, mode: Mode) -> Result<Vec<String>> {
        self.expansion_depth += 1;
        if self.expansion_depth > 64 {
            self.expansion_depth -= 1;
            return Err("expansion nesting limit exceeded".into());
        }
        let result = self.expand_inner(raw, mode);
        self.expansion_depth -= 1;
        result
    }
    fn expand_inner(&mut self, raw: &str, mode: Mode) -> Result<Vec<String>> {
        let chars: Vec<char> = raw.chars().collect();
        let mut fields = vec![Field::default()];
        let mut i = 0;
        let mut quote = None;
        while i < chars.len() {
            let c = chars[i];
            if c == '\'' && quote != Some('"') {
                if quote == Some('\'') {
                    quote = None;
                } else {
                    quote = Some('\'');
                }
                fields.last_mut().unwrap().keep = true;
                i += 1;
                continue;
            }
            if c == '"' && quote != Some('\'') {
                if quote == Some('"') {
                    quote = None;
                } else {
                    quote = Some('"');
                    fields.last_mut().unwrap().keep = true;
                }
                i += 1;
                continue;
            }
            if c == '\\' && quote != Some('\'') {
                let next = *chars.get(i + 1).ok_or("incomplete escape")?;
                if quote == Some('"') && !matches!(next, '$' | '`' | '"' | '\\' | '\n') {
                    fields.last_mut().unwrap().push("\\", true, false);
                    i += 1;
                    continue;
                }
                if next != '\n' {
                    fields
                        .last_mut()
                        .unwrap()
                        .push(&next.to_string(), true, false);
                }
                i += 2;
                continue;
            }
            if c == '~' && i == 0 && matches!(chars.get(1), None | Some('/')) {
                fields
                    .last_mut()
                    .unwrap()
                    .push(&self.env.text("HOME"), true, false);
                i += 1;
                continue;
            }
            if c != '$' || quote == Some('\'') {
                fields
                    .last_mut()
                    .unwrap()
                    .push(&c.to_string(), quote.is_some(), false);
                i += 1;
                continue;
            }
            let mut many = false;
            let mut star = false;
            let values;
            if chars.get(i + 1) == Some(&'(') {
                let end = balanced(&chars, i + 2, '(', ')')?;
                let body: String = chars[i + 2..end].iter().collect();
                let value = if body.starts_with('(') && body.ends_with(')') {
                    self.arithmetic(&body[1..body.len() - 1])?.to_string()
                } else {
                    self.capture(&body)?
                };
                values = vec![value];
                i = end + 1;
            } else {
                let name = if chars.get(i + 1) == Some(&'{') {
                    let end = balanced(&chars, i + 2, '{', '}')?;
                    let name = chars[i + 2..end].iter().collect::<String>();
                    i = end + 1;
                    name
                } else {
                    let start = i + 1;
                    i = start;
                    if chars
                        .get(i)
                        .is_some_and(|c| "?@$#*!-0123456789".contains(*c))
                    {
                        i += 1;
                    } else {
                        while chars
                            .get(i)
                            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
                        {
                            i += 1;
                        }
                    }
                    if i > start && chars.get(i) == Some(&'[') {
                        let end = balanced(&chars, i + 1, '[', ']')?;
                        i = end + 1;
                    }
                    if i == start {
                        fields.last_mut().unwrap().push("$", quote.is_some(), false);
                        continue;
                    }
                    chars[start..i].iter().collect()
                };
                star = name != "@" && !name.ends_with("[@]");
                let (v, m) = self.parameter(&name)?;
                values = v;
                many = m;
            }
            let quoted = quote.is_some();
            if star && quoted {
                let sep = self
                    .env
                    .get("IFS")
                    .map(|v| {
                        v.scalar()
                            .chars()
                            .next()
                            .map(|x| x.to_string())
                            .unwrap_or_default()
                    })
                    .unwrap_or_else(|| " ".into());
                fields
                    .last_mut()
                    .unwrap()
                    .push(&values.join(&sep), true, false);
            } else if many {
                if values.is_empty() && fields.last().is_some_and(|f| f.chars.is_empty()) {
                    fields.last_mut().unwrap().keep = false;
                }
                for (j, value) in values.iter().enumerate() {
                    if j > 0 {
                        fields.push(Field::default());
                    }
                    fields.last_mut().unwrap().push(value, quoted, false);
                    if !quoted && !value.is_empty() {
                        fields.last_mut().unwrap().keep = true;
                    }
                }
            } else {
                fields.last_mut().unwrap().push(
                    &values.join(" "),
                    quoted,
                    mode == Mode::Normal && !quoted,
                );
            }
        }
        if quote.is_some() {
            return Err("incomplete quote".into());
        }
        let ifs = self
            .env
            .get("IFS")
            .map(Value::scalar)
            .unwrap_or_else(|| " \t\n".into());
        let mut output = Vec::new();
        for field in fields {
            let mut parts = vec![Vec::new()];
            let mut kept = field.keep;
            for (c, q, split) in field.chars {
                if mode == Mode::Normal && split && ifs.contains(c) {
                    if !parts.last().unwrap().is_empty() || !c.is_whitespace() {
                        parts.push(Vec::new());
                    }
                    kept = false;
                } else {
                    parts.last_mut().unwrap().push((c, q));
                }
            }
            for part in parts {
                if part.is_empty() && !kept && mode == Mode::Normal {
                    continue;
                }
                let literal: String = part.iter().map(|(c, _)| c).collect();
                let mut pattern = String::new();
                let mut has_glob = false;
                for (c, q) in &part {
                    if *q && "*?[]\\".contains(*c) {
                        pattern.push('\\');
                    }
                    if !*q && "*?[".contains(*c) {
                        has_glob = true;
                    }
                    pattern.push(*c);
                }
                if mode == Mode::Pattern {
                    output.push(pattern);
                } else if mode == Mode::Normal && has_glob && !self.noglob {
                    output.extend(system::glob(&pattern));
                } else {
                    output.push(literal);
                }
            }
        }
        Ok(output)
    }
    pub fn one(&mut self, raw: &str) -> Result<String> {
        Ok(self.expand(raw, Mode::Single)?.join(" "))
    }
    fn parameter(&mut self, name: &str) -> Result<(Vec<String>, bool)> {
        if name == "@" || name == "*" {
            return Ok((self.args.clone(), true));
        }
        let scalar = match name {
            "?" => Some(self.status.to_string()),
            "$" => Some(self.pid.to_string()),
            "#" => Some(self.args.len().to_string()),
            "0" => Some(self.name.clone()),
            "!" => Some(
                self.last_background
                    .map(|x| x.to_string())
                    .unwrap_or_default(),
            ),
            "-" => Some(String::new()),
            _ => None,
        };
        if let Some(s) = scalar {
            return Ok((vec![s], false));
        }
        if let Ok(n) = name.parse::<usize>() {
            return Ok((
                vec![
                    n.checked_sub(1)
                        .and_then(|i| self.args.get(i))
                        .cloned()
                        .unwrap_or_default(),
                ],
                false,
            ));
        }
        if let Some(rest) = name.strip_prefix('#') {
            let (v, m) = self.parameter(rest)?;
            return Ok((
                vec![
                    if m {
                        v.len()
                    } else {
                        v.first().map(|s| s.chars().count()).unwrap_or(0)
                    }
                    .to_string(),
                ],
                false,
            ));
        }
        for op in ["##", "%%", "#", "%"] {
            if let Some((key, word)) = name.split_once(op) {
                if !crate::syntax::valid_name(key) && key.parse::<usize>().is_err() {
                    continue;
                }
                let (values, _) = self.parameter(key)?;
                let value = values.first().cloned().unwrap_or_default();
                let pattern = self.expand(word, Mode::Pattern)?.join(" ");
                let prefix = op.starts_with('#');
                let longest = op.len() == 2;
                let mut boundaries: Vec<_> = value.char_indices().map(|(i, _)| i).collect();
                boundaries.push(value.len());
                if prefix == longest {
                    boundaries.reverse();
                }
                for i in boundaries {
                    let (head, tail) = value.split_at(i);
                    if system::pattern(&pattern, if prefix { head } else { tail }) {
                        return Ok((vec![if prefix { tail } else { head }.into()], false));
                    }
                }
                return Ok((vec![value], false));
            }
        }
        for op in [":-", ":=", ":+", ":?", "-", "=", "+", "?"] {
            if let Some((key, word)) = name.split_once(op) {
                if !crate::syntax::valid_name(key) {
                    continue;
                }
                let exists = self.env.get(key).is_some();
                let empty = self.env.text(key).is_empty();
                let missing = !exists || (op.starts_with(':') && empty);
                let action = op.chars().last().unwrap();
                if action == '+' {
                    return Ok((
                        vec![if missing {
                            String::new()
                        } else {
                            self.one(word)?
                        }],
                        false,
                    ));
                }
                if missing {
                    if action == '?' {
                        return Err("required parameter is unset or empty".into());
                    }
                    let value = self.one(word)?;
                    if action == '=' {
                        self.env
                            .set(key, Value::Scalar(value.clone()), &self.source)?;
                    }
                    return Ok((vec![value], false));
                }
                return Ok((vec![self.env.text(key)], false));
            }
        }
        if let Some((key, index)) = name.split_once('[') {
            let index = index.strip_suffix(']').ok_or("invalid array subscript")?;
            match self.env.get(key).cloned() {
                Some(Value::Array(a)) => {
                    if index == "@" || index == "*" {
                        return Ok((a, true));
                    }
                    if let Some((start, end)) = index.split_once(',') {
                        let s = self.arithmetic(start)?;
                        let e = self.arithmetic(end)?;
                        let mut v = Vec::new();
                        for (i, x) in a.iter().enumerate() {
                            let pos = i as i64 + 1;
                            let norm = |n: i64| if n < 0 { a.len() as i64 + n + 1 } else { n };
                            if pos >= norm(s) && pos <= norm(e) {
                                v.push(x.clone());
                            }
                        }
                        return Ok((v, true));
                    }
                    let n = self.arithmetic(index)?;
                    let p = if n < 0 { a.len() as i64 + n } else { n - 1 };
                    return Ok((
                        vec![if p >= 0 {
                            a.get(p as usize).cloned().unwrap_or_default()
                        } else {
                            String::new()
                        }],
                        false,
                    ));
                }
                Some(Value::Map(m)) => {
                    if index == "@" || index == "*" {
                        return Ok((m.values().cloned().collect(), true));
                    }
                    let key = self.one(index)?;
                    return Ok((vec![m.get(&key).cloned().unwrap_or_default()], false));
                }
                _ => return Ok((vec![String::new()], false)),
            }
        }
        match self.env.get(name) {
            Some(Value::Array(a)) => Ok((a.clone(), true)),
            Some(Value::Map(m)) => Ok((m.values().cloned().collect(), true)),
            Some(v) => Ok((vec![v.scalar()], false)),
            None => {
                if self.nounset {
                    Err("unset parameter".into())
                } else {
                    Ok((vec![String::new()], false))
                }
            }
        }
    }
    pub fn arithmetic(&self, text: &str) -> Result<i64> {
        Arith {
            chars: text.chars().collect(),
            pos: 0,
            shell: self,
            depth: 0,
        }
        .run()
    }
}
struct Arith<'a> {
    chars: Vec<char>,
    pos: usize,
    shell: &'a Shell,
    depth: usize,
}
impl Arith<'_> {
    fn space(&mut self) {
        while self.chars.get(self.pos).is_some_and(|c| c.is_whitespace()) {
            self.pos += 1;
        }
    }
    fn run(&mut self) -> Result<i64> {
        let v = self.expr(0)?;
        self.space();
        if self.pos != self.chars.len() {
            return Err("unsupported arithmetic expression".into());
        }
        Ok(v)
    }
    fn expr(&mut self, min: u8) -> Result<i64> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("arithmetic nesting limit exceeded".into());
        }
        self.space();
        let mut lhs = if self.chars.get(self.pos) == Some(&'(') {
            self.pos += 1;
            let n = self.expr(0)?;
            self.space();
            if self.chars.get(self.pos) != Some(&')') {
                return Err("missing arithmetic parenthesis".into());
            }
            self.pos += 1;
            n
        } else if matches!(self.chars.get(self.pos), Some('+' | '-' | '!')) {
            let c = self.chars[self.pos];
            self.pos += 1;
            let n = self.expr(9)?;
            match c {
                '-' => n.wrapping_neg(),
                '!' => i64::from(n == 0),
                _ => n,
            }
        } else {
            let start = self.pos;
            while self
                .chars
                .get(self.pos)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
            {
                self.pos += 1;
            }
            let word: String = self.chars[start..self.pos].iter().collect();
            if word.is_empty() {
                return Err("expected arithmetic operand".into());
            }
            if crate::syntax::valid_name(&word) {
                self.shell.env.text(&word).parse::<i64>().unwrap_or(0)
            } else if let Some(hex) = word.strip_prefix("0x") {
                i64::from_str_radix(hex, 16).map_err(|_| "invalid integer")?
            } else {
                word.parse::<i64>().map_err(|_| "invalid integer")?
            }
        };
        loop {
            self.space();
            let tail: String = self.chars[self.pos..].iter().collect();
            let Some((op, prec)) = [
                ("||", 1),
                ("&&", 2),
                ("==", 3),
                ("!=", 3),
                ("<=", 4),
                (">=", 4),
                ("<", 4),
                (">", 4),
                ("+", 5),
                ("-", 5),
                ("*", 6),
                ("/", 6),
                ("%", 6),
            ]
            .into_iter()
            .find(|(op, _)| tail.starts_with(op)) else {
                break;
            };
            if prec < min {
                break;
            }
            self.pos += op.len();
            let rhs = self.expr(prec + 1)?;
            lhs = match op {
                "+" => lhs.wrapping_add(rhs),
                "-" => lhs.wrapping_sub(rhs),
                "*" => lhs.wrapping_mul(rhs),
                "/" => lhs.checked_div(rhs).ok_or("invalid division")?,
                "%" => lhs.checked_rem(rhs).ok_or("invalid remainder")?,
                "==" => i64::from(lhs == rhs),
                "!=" => i64::from(lhs != rhs),
                "<" => i64::from(lhs < rhs),
                ">" => i64::from(lhs > rhs),
                "<=" => i64::from(lhs <= rhs),
                ">=" => i64::from(lhs >= rhs),
                "&&" => i64::from(lhs != 0 && rhs != 0),
                "||" => i64::from(lhs != 0 || rhs != 0),
                _ => unreachable!(),
            };
        }
        self.depth -= 1;
        Ok(lhs)
    }
}
