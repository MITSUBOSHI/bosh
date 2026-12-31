use crate::syntax::Result;
use std::collections::{BTreeMap, VecDeque};
#[derive(Clone, Debug)]
pub enum Value {
    Unset,
    Scalar(String),
    Array(Vec<String>),
    Map(BTreeMap<String, String>),
}
impl Value {
    pub fn scalar(&self) -> String {
        match self {
            Self::Unset => String::new(),
            Self::Scalar(s) => s.clone(),
            Self::Array(a) => a.join(" "),
            Self::Map(m) => m.values().cloned().collect::<Vec<_>>().join(" "),
        }
    }
}
#[derive(Clone)]
pub struct Variable {
    pub value: Value,
    pub exported: bool,
    pub readonly: bool,
    pub source: String,
}
#[derive(Clone)]
pub struct Environment {
    pub vars: BTreeMap<String, Variable>,
    pub history: VecDeque<(String, String)>,
    pub optind_revision: u64,
}
impl Environment {
    pub fn inherited() -> Self {
        let mut environment = Self {
            vars: std::env::vars()
                .map(|(k, v)| {
                    (
                        k,
                        Variable {
                            value: Value::Scalar(v),
                            exported: true,
                            readonly: false,
                            source: "inherited (earlier origin unknown)".into(),
                        },
                    )
                })
                .collect(),
            history: VecDeque::new(),
            optind_revision: 0,
        };
        environment.vars.insert(
            "OPTIND".into(),
            Variable {
                value: Value::Scalar("1".into()),
                exported: false,
                readonly: false,
                source: "shell default".into(),
            },
        );
        environment
    }
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.vars
            .get(name)
            .filter(|v| !matches!(v.value, Value::Unset))
            .map(|v| &v.value)
    }
    pub fn text(&self, name: &str) -> String {
        self.get(name).map(Value::scalar).unwrap_or_default()
    }
    pub fn set(&mut self, name: &str, value: Value, source: &str) -> Result<()> {
        if self.vars.get(name).is_some_and(|v| v.readonly) {
            return Err("cannot modify readonly variable".into());
        }
        let exported = self.vars.get(name).is_some_and(|v| v.exported);
        self.vars.insert(
            name.into(),
            Variable {
                value,
                exported,
                readonly: false,
                source: source.into(),
            },
        );
        self.record(name, source);
        Ok(())
    }
    pub fn unset(&mut self, name: &str, source: &str) -> Result<()> {
        if self.vars.get(name).is_some_and(|v| v.readonly) {
            return Err("cannot unset readonly variable".into());
        }
        self.vars.remove(name);
        self.record(name, source);
        Ok(())
    }
    pub fn record(&mut self, name: &str, source: &str) {
        if name == "OPTIND" {
            self.optind_revision = self.optind_revision.wrapping_add(1);
        }
        if self.history.len() == 1024 {
            self.history.pop_front();
        }
        self.history.push_back((name.into(), source.into()));
    }
    pub fn exports(&self) -> Vec<(String, String)> {
        self.vars
            .iter()
            .filter_map(|(k, v)| {
                if v.exported {
                    if let Value::Scalar(s) = &v.value {
                        Some((k.clone(), s.clone()))
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect()
    }
}
