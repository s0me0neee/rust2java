use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Ident {
    Num(u64),
    Alpha(String),
}

impl Ord for Ident {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Ident::Num(a), Ident::Num(b)) => a.cmp(b),
            (Ident::Alpha(a), Ident::Alpha(b)) => a.cmp(b),
            (Ident::Num(_), Ident::Alpha(_)) => Ordering::Less,
            (Ident::Alpha(_), Ident::Num(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for Ident {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<Ident>,
}

#[derive(Debug, PartialEq)]
enum VersionError {
    Empty,
    BadNumber(String),
    WrongParts(usize),
}

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("empty version"),
            Self::BadNumber(s) => write!(f, "`{}` is not a number", s),
            Self::WrongParts(n) => write!(f, "expected 3 parts, got {}", n),
        }
    }
}

impl FromStr for Version {
    type Err = VersionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            return Err(VersionError::Empty);
        }
        let (core, pre) = match s.find('-') {
            Some(at) => (&s[..at], Some(&s[at + 1..])),
            None => (s, None),
        };
        let nums = core
            .split('.')
            .map(|p| p.parse::<u64>().map_err(|_| VersionError::BadNumber(p.to_string())))
            .collect::<Result<Vec<u64>, VersionError>>()?;
        let [major, minor, patch] = nums[..] else {
            return Err(VersionError::WrongParts(nums.len()));
        };
        let pre = pre
            .map(|p| {
                p.split('.')
                    .map(|part| part.parse().map(Ident::Num).unwrap_or_else(|_| Ident::Alpha(part.into())))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Version { major, minor, patch, pre })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        for (i, id) in self.pre.iter().enumerate() {
            f.write_str(if i == 0 { "-" } else { "." })?;
            match id {
                Ident::Num(n) => write!(f, "{n}")?,
                Ident::Alpha(a) => f.write_str(a)?,
            }
        }
        Ok(())
    }
}

enum Req {
    Caret(Version),
    Tilde(Version),
    AtLeast(Version),
    Below(Version),
    Exact(Version),
}

impl Req {
    fn parse(s: &str) -> Result<Vec<Req>, VersionError> {
        s.split(',')
            .map(str::trim)
            .map(|r| {
                Ok(if let Some(v) = r.strip_prefix('^') {
                    Req::Caret(v.parse()?)
                } else if let Some(v) = r.strip_prefix('~') {
                    Req::Tilde(v.parse()?)
                } else if let Some(v) = r.strip_prefix(">=") {
                    Req::AtLeast(v.trim().parse()?)
                } else if let Some(v) = r.strip_prefix('<') {
                    Req::Below(v.trim().parse()?)
                } else {
                    Req::Exact(r.parse()?)
                })
            })
            .collect()
    }

    fn matches(&self, v: &Version) -> bool {
        match self {
            Req::Caret(r) if r.major == 0 => v >= r && v.major == 0 && v.minor == r.minor,
            Req::Caret(r) => v >= r && v.major == r.major,
            Req::Tilde(r) => v >= r && (v.major, v.minor) == (r.major, r.minor),
            Req::AtLeast(r) => v >= r,
            Req::Below(r) => v < r,
            Req::Exact(r) => v == r,
        }
    }
}

fn main() {
    let mut versions: Vec<Version> = "1.2.3 1.10.0 1.2.3-beta.2 1.2.3-beta.10 1.2.3-alpha 2.0.0-rc.1 0.4.7 2.0.0 1.2.3-1"
        .split(' ')
        .filter_map(|s| s.parse().ok())
        .collect();
    versions.sort();
    let shown: Vec<String> = versions.iter().map(|v| v.to_string()).collect();
    println!("{}", shown.join(" < "));
    for req in ["^1.2.3", "~1.2.0", ">=1.0.0, <2.0.0", "0.4.7", "^0.4.0"] {
        let reqs = Req::parse(req).unwrap();
        let hits: Vec<_> = versions.iter().filter(|v| reqs.iter().all(|r| r.matches(v))).map(Version::to_string).collect();
        println!("{req:<16} {}", if hits.is_empty() { "none".to_string() } else { hits.join(", ") });
    }
    println!("{:?}", versions.iter().max());
    println!("{:?}", versions.iter().rev().find(|v| v.pre.is_empty() && v.major < 2).map(|v| v.minor));
    for bad in ["", "1.2", "1.x.3", "1.2.3.4", "-1.0.0"] {
        match bad.parse::<Version>() {
            Ok(v) => println!("{v}"),
            Err(e) => println!("{bad:?}: {e}"),
        }
    }
}
