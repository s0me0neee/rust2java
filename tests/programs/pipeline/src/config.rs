use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum ConfigError {
    NoSection(usize),
    BadLine { line: usize, text: String },
}

impl Display for ConfigError {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        match self {
            ConfigError::NoSection(line) => write!(f, "line {line} is outside a section"),
            ConfigError::BadLine { line, text } => write!(f, "line {line}: cannot read {text:?}"),
        }
    }
}

type Entries = Vec<(String, String)>;

#[derive(Debug, Default)]
pub struct Config {
    sections: Vec<(String, Entries)>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let mut config = Config::default();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                config.sections.push((name.to_string(), vec![]));
            } else if let Some((k, v)) = line.split_once('=') {
                let (_, entries) = config.sections.last_mut().ok_or(ConfigError::NoSection(i + 1))?;
                entries.push((k.trim().to_string(), v.trim().to_string()));
            } else {
                return Err(ConfigError::BadLine { line: i + 1, text: line.to_string() });
            }
        }
        Ok(config)
    }

    pub fn sections(&self) -> impl Iterator<Item = (&str, &[(String, String)])> + '_ {
        self.sections.iter().map(|(n, e)| (n.as_str(), e.as_slice()))
    }
}
