use crate::{
    environment::Value,
    shell::Shell,
    syntax::{self, Result},
};

impl Shell {
    pub fn getopts_builtin(&mut self, args: &[String]) -> Result<i32> {
        if args.len() < 3 || !syntax::valid_name(&args[2]) || !args[1].is_ascii() {
            diagnostic!("bosh: usage: getopts ASCII_OPTSTRING NAME [ARG ...]");
            return Ok(2);
        }
        let spec = args[1].as_bytes();
        let silent = spec.first() == Some(&b':');
        let input = if args.len() > 3 {
            args[3..].to_vec()
        } else {
            self.args.clone()
        };
        let mut index = match self.env.get("OPTIND") {
            None => 1,
            Some(value) => match value.scalar().parse::<usize>() {
                Ok(index) if index > 0 => index,
                _ => {
                    diagnostic!("bosh: getopts: OPTIND must be a positive integer");
                    return Ok(2);
                }
            },
        };
        let mut offset = self
            .option_cursor
            .filter(|(revision, _)| *revision == self.env.optind_revision)
            .map_or(1, |(_, offset)| offset);
        let mut option = '?';
        let mut argument = None;
        let mut status = 1;
        if let Some(word) = input.get(index - 1) {
            if word == "--" {
                index += 1;
                offset = 1;
            } else if word.starts_with('-') && word.len() > 1 {
                if offset >= word.len() || !word.as_bytes()[offset].is_ascii() {
                    diagnostic!("bosh: getopts: invalid option word");
                    return Ok(2);
                }
                let letter = word.as_bytes()[offset];
                offset += 1;
                status = 0;
                let position = spec
                    .iter()
                    .position(|c| *c == letter && !matches!(letter, b':' | b'?'));
                if let Some(position) = position {
                    option = letter as char;
                    if spec.get(position + 1) == Some(&b':') {
                        if offset < word.len() {
                            argument = Some(word[offset..].into());
                        } else if let Some(next) = input.get(index) {
                            argument = Some(next.clone());
                            index += 1;
                        } else {
                            option = if silent { ':' } else { '?' };
                            if silent {
                                argument = Some((letter as char).to_string());
                            } else {
                                diagnostic!(
                                    "bosh: getopts: option requires an argument: {}",
                                    letter as char
                                );
                            }
                        }
                        index += 1;
                        offset = 1;
                    } else if offset == word.len() {
                        index += 1;
                        offset = 1;
                    }
                } else {
                    if silent {
                        argument = Some((letter as char).to_string());
                    } else {
                        diagnostic!("bosh: getopts: unknown option: {}", letter as char);
                    }
                    if offset == word.len() {
                        index += 1;
                        offset = 1;
                    }
                }
            }
        }
        for name in [&args[2], "OPTIND", "OPTARG"] {
            if self.env.vars.get(name).is_some_and(|var| var.readonly) {
                diagnostic!("bosh: getopts: cannot modify readonly output variable");
                return Ok(2);
            }
        }
        self.env
            .set(&args[2], Value::Scalar(option.to_string()), &self.source)?;
        self.env
            .set("OPTIND", Value::Scalar(index.to_string()), &self.source)?;
        if let Some(argument) = argument {
            self.env
                .set("OPTARG", Value::Scalar(argument), &self.source)?;
        } else {
            self.env.unset("OPTARG", &self.source)?;
        }
        self.option_cursor = Some((self.env.optind_revision, offset));
        Ok(status)
    }
}
