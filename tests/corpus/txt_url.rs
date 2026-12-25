use std::collections::HashMap;
use std::fmt::{self, Display};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Url {
    scheme: String,
    host: String,
    port: Option<u16>,
    path: Vec<String>,
    query: Vec<(String, String)>,
    fragment: Option<String>,
}

#[derive(Debug)]
pub enum UrlError {
    NoScheme,
    EmptyHost,
    Port(std::num::ParseIntError),
    Escape(String),
}

impl From<std::num::ParseIntError> for UrlError {
    fn from(e: std::num::ParseIntError) -> Self {
        UrlError::Port(e)
    }
}

impl Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoScheme => f.write_str("no scheme"),
            Self::EmptyHost => f.write_str("empty host"),
            Self::Port(e) => write!(f, "bad port: {e}"),
            Self::Escape(s) => write!(f, "bad escape {s}"),
        }
    }
}

fn hex_digit(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}

fn percent_decode(s: &str) -> Result<String, UrlError> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let pair = bytes.get(i + 1).zip(bytes.get(i + 2));
                let value = pair.and_then(|(&h, &l)| Some(hex_digit(h)? << 4 | hex_digit(l)?));
                out.push(value.ok_or_else(|| UrlError::Escape(s[i..].chars().take(3).collect()))?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| UrlError::Escape(s.to_string()))
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl Url {
    pub fn parse(input: &str) -> Result<Url, UrlError> {
        let (scheme, rest) = input.split_once("://").ok_or(UrlError::NoScheme)?;
        let (rest, fragment) = match rest.split_once('#') {
            Some((r, f)) => (r, Some(f.to_string())),
            None => (rest, None),
        };
        let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (authority, path) = match rest.find('/') {
            Some(i) => rest.split_at(i),
            None => (rest, "/"),
        };
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p.parse::<u16>()?)),
            None => (authority, None),
        };
        if host.is_empty() {
            return Err(UrlError::EmptyHost);
        }
        let query = query
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (k, v) = p.split_once('=').unwrap_or((p, ""));
                Ok((percent_decode(k)?, percent_decode(v)?))
            })
            .collect::<Result<Vec<_>, UrlError>>()?;
        Ok(Url {
            scheme: scheme.to_ascii_lowercase(),
            host: host.to_ascii_lowercase(),
            port,
            path: path.split('/').filter(|s| !s.is_empty()).map(percent_decode).collect::<Result<_, _>>()?,
            query,
            fragment,
        })
    }

    fn effective_port(&self) -> u16 {
        self.port.unwrap_or_else(|| match self.scheme.as_str() {
            "https" => 443,
            "ftp" => 21,
            _ => 80,
        })
    }

    fn param(&self, name: &str) -> Option<&str> {
        self.query.iter().rev().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    fn join(&self, relative: &str) -> Url {
        let mut next = Url { query: vec![], fragment: None, ..self.clone() };
        if relative.starts_with('/') {
            next.path.clear();
        } else {
            next.path.pop();
        }
        for part in relative.split('/') {
            match part {
                "" | "." => (),
                ".." => {
                    next.path.pop();
                }
                p => next.path.push(p.to_string()),
            }
        }
        next
    }
}

impl Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}://{}", self.scheme, self.host)?;
        if let Some(p) = self.port {
            write!(f, ":{p}")?;
        }
        for part in &self.path {
            write!(f, "/{}", percent_encode(part))?;
        }
        for (i, (k, v)) in self.query.iter().enumerate() {
            let sep = if i == 0 { '?' } else { '&' };
            write!(f, "{sep}{}={}", percent_encode(k), percent_encode(v))?;
        }
        if let Some(frag) = &self.fragment {
            write!(f, "#{frag}")?;
        }
        Ok(())
    }
}

fn main() {
    let inputs = [
        "HTTPS://Example.org:8443/a%20b/c?q=rust+lang&q=java&empty#top",
        "http://host",
        "ftp://files.net/pub/./x",
        "nohost",
        "http://:80/",
        "http://h:99999/",
        "http://h/?x=%zz",
        "http://h:/",
    ];
    let mut hits: HashMap<String, u32> = HashMap::new();
    for input in inputs {
        match Url::parse(input) {
            Ok(u) => {
                println!("{u} port={} q={:?} segments={:?}", u.effective_port(), u.param("q"), u.path);
                *hits.entry(u.host.clone()).or_insert(0) += u.effective_port() as u32;
            }
            Err(e) => println!("{input}: {e}"),
        }
    }
    let mut hosts: Vec<_> = hits.into_iter().collect();
    hosts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    println!("{hosts:?}");
    let base = Url::parse("http://x.y/a/b/c?z=1").unwrap();
    for rel in ["d", "../d", "/root", "../../../up/./e"] {
        println!("{rel:>16} => {}", base.join(rel));
    }
    println!("{:?}", base);
    println!("{}", base == Url::parse("http://X.y/a/b/c?z=1").unwrap());
}
