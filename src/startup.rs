use crate::{
    shell::{Flow, Shell},
    syntax::Result,
};
use std::path::{Path, PathBuf};

pub enum Input {
    Stdin,
    Command(String),
    File(String),
}
pub struct Options {
    pub login: bool,
    pub interactive: bool,
    pub noprofile: bool,
    pub init: Option<String>,
    pub input: Input,
    pub name: Option<String>,
    pub args: Vec<String>,
}
impl Options {
    pub fn parse(args: &[String], login: bool, tty: bool) -> Result<Self> {
        let mut result = Self {
            login,
            interactive: false,
            noprofile: false,
            init: None,
            input: Input::Stdin,
            name: None,
            args: vec![],
        };
        let mut stdin = false;
        let mut index = 0;
        while index < args.len() {
            let arg = &args[index];
            index += 1;
            match arg.as_str() {
                "--login" => result.login = true,
                "--noprofile" => result.noprofile = true,
                "--init-plugin" => {
                    if result.init.is_some() {
                        return Err("duplicate --init-plugin".into());
                    }
                    result.init = Some(
                        args.get(index)
                            .ok_or("--init-plugin requires a path")?
                            .clone(),
                    );
                    index += 1;
                }
                "--" | "-" => {
                    if arg == "-" {
                        stdin = true;
                    }
                    if !stdin && index < args.len() {
                        result.input = Input::File(args[index].clone());
                        result.name = Some(args[index].clone());
                        index += 1;
                    }
                    result.args = args[index..].to_vec();
                    break;
                }
                _ if arg.starts_with('-') => {
                    for flag in arg[1..].chars() {
                        match flag {
                            'l' => result.login = true,
                            'i' => result.interactive = true,
                            's' => {
                                if matches!(result.input, Input::Command(_)) {
                                    return Err("conflicting input options".into());
                                }
                                stdin = true;
                            }
                            'c' => {
                                if !matches!(result.input, Input::Stdin) || stdin {
                                    return Err("conflicting input options".into());
                                }
                                result.input = Input::Command(
                                    args.get(index).ok_or("-c requires a command")?.clone(),
                                );
                                index += 1;
                            }
                            _ => return Err("unsupported option".into()),
                        }
                    }
                    if stdin {
                        if args.get(index).is_some_and(|s| s == "--") {
                            index += 1;
                        }
                        result.args = args[index..].to_vec();
                        break;
                    }
                    if matches!(result.input, Input::Command(_)) {
                        result.name = args.get(index).cloned();
                        result.args = args.get(index + 1..).unwrap_or_default().to_vec();
                        break;
                    }
                }
                _ => {
                    if stdin {
                        result.args = args[index - 1..].to_vec();
                    } else {
                        result.input = Input::File(arg.clone());
                        result.name = Some(arg.clone());
                        result.args = args[index..].to_vec();
                    }
                    break;
                }
            }
        }
        result.interactive |= tty && matches!(result.input, Input::Stdin);
        if result.init.is_some() && !result.interactive {
            return Err("--init-plugin requires interactive mode".into());
        }
        Ok(result)
    }
}

fn optional_plugin(shell: &mut Shell, path: &Path) -> Result<i32> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(_) => return Err("cannot inspect startup configuration".into()),
        Ok(_) => {}
    }
    shell.plugin_command(&[
        "bosh-plugin".into(),
        "load".into(),
        path.to_str()
            .ok_or("startup configuration path must be UTF-8")?
            .into(),
    ])
}

pub fn initialize(shell: &mut Shell, options: &Options) -> Result<i32> {
    if !options.noprofile && (options.login || (options.interactive && options.init.is_none())) {
        let xdg = shell.env.text("XDG_CONFIG_HOME");
        let home = shell.env.text("HOME");
        let root = if !xdg.is_empty() {
            Some(PathBuf::from(xdg))
        } else if !home.is_empty() {
            Some(PathBuf::from(&home).join(".config"))
        } else {
            None
        };
        if root.as_ref().is_some_and(|p| !p.is_absolute()) {
            return Err("startup configuration root must be absolute".into());
        }
        let mut paths = Vec::new();
        if options.login {
            paths.push(PathBuf::from("/etc/bosh/login.bosh"));
            if let Some(root) = &root {
                paths.push(root.join("bosh/login.bosh"));
            }
        }
        if options.interactive
            && options.init.is_none()
            && let Some(root) = &root
        {
            paths.push(root.join("bosh/init.bosh"));
        }
        if options.interactive && options.init.is_none() && !home.is_empty() {
            let home = PathBuf::from(home);
            if !home.is_absolute() {
                return Err("startup home must be absolute".into());
            }
            paths.push(home.join(".boshrc"));
        }
        for path in paths {
            let code = optional_plugin(shell, &path)?;
            if code != 0 || shell.flow != Flow::None {
                return Ok(code);
            }
        }
    }
    if let Some(path) = &options.init {
        return shell.plugin_command(&["bosh-plugin".into(), "load".into(), path.clone()]);
    }
    Ok(0)
}
