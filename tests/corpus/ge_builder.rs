use std::borrow::Cow;
use std::collections::BTreeMap;
use std::convert::TryFrom;
use std::fmt;
use std::marker::PhantomData;

struct NoUrl;
struct HasUrl;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Method {
    #[default]
    Get,
    Post,
    Delete,
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Delete => "DELETE",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Request<'a> {
    method: Method,
    url: Cow<'a, str>,
    headers: BTreeMap<String, String>,
    body: Option<Vec<u8>>,
    retries: u8,
}

struct RequestBuilder<'a, State = NoUrl> {
    method: Method,
    url: Cow<'a, str>,
    headers: BTreeMap<String, String>,
    body: Option<Vec<u8>>,
    retries: u8,
    state: PhantomData<State>,
}

impl<'a> RequestBuilder<'a, NoUrl> {
    fn new() -> Self {
        RequestBuilder {
            method: Method::default(),
            url: Cow::Borrowed(""),
            headers: BTreeMap::new(),
            body: None,
            retries: 3,
            state: PhantomData,
        }
    }

    fn url(self, url: impl Into<Cow<'a, str>>) -> RequestBuilder<'a, HasUrl> {
        let url = url.into();
        let url = if url.contains("://") { url } else { Cow::Owned(format!("https://{url}")) };
        RequestBuilder { method: self.method, url, headers: self.headers, body: self.body, retries: self.retries, state: PhantomData }
    }
}

impl<'a, S> RequestBuilder<'a, S> {
    fn method(mut self, m: Method) -> Self {
        self.method = m;
        self
    }

    fn header<K, V>(mut self, k: K, v: V) -> Self
    where
        K: AsRef<str>,
        V: ToString,
    {
        self.headers.insert(k.as_ref().to_ascii_lowercase(), v.to_string());
        self
    }

    fn body(mut self, text: &str) -> Self {
        self.body = Some(text.as_bytes().to_vec());
        self.header("Content-Length", text.len())
    }

    fn retries(self, retries: u8) -> Self {
        Self { retries, ..self }
    }
}

impl<'a> RequestBuilder<'a, HasUrl> {
    fn build(self) -> Request<'a> {
        let RequestBuilder { method, url, headers, body, retries, .. } = self;
        Request { method, url, headers, body, retries }
    }
}

struct Port(u16);

#[derive(Debug)]
enum PortError {
    Reserved(u16),
    OutOfRange(i64),
}

impl TryFrom<i64> for Port {
    type Error = PortError;
    fn try_from(n: i64) -> Result<Self, PortError> {
        let small = u16::try_from(n).map_err(|_| PortError::OutOfRange(n))?;
        if small < 1024 { Err(PortError::Reserved(small)) } else { Ok(Port(small)) }
    }
}

impl From<Port> for u16 {
    fn from(p: Port) -> u16 {
        p.0
    }
}

fn describe(r: &Request) -> String {
    let headers: String = r.headers.iter().map(|(k, v)| format!("{k}={v};")).collect();
    let body = r.body.as_deref().map(String::from_utf8_lossy).unwrap_or(Cow::Borrowed("-"));
    format!("{:<6} {} [{headers}] {body} x{}", r.method, r.url, r.retries)
}

fn main() {
    let simple = RequestBuilder::new().url("example.org/a").build();
    println!("{}", describe(&simple));
    let host = String::from("http://api.test");
    let post = RequestBuilder::new()
        .method(Method::Post)
        .header("X-Id", 42)
        .url(host.as_str())
        .header(String::from("Accept"), "text/plain")
        .body("hello, world")
        .retries(0)
        .build();
    println!("{}", describe(&post));
    println!("{}", post == post.clone());
    let del = RequestBuilder::new().url(format!("{host}/x")).method(Method::Delete);
    println!("{}", describe(&del.build()));
    for n in [8080, 80, -1, 70000] {
        match Port::try_from(n) {
            Ok(p) => println!("port {}", u16::from(p)),
            Err(PortError::Reserved(p)) => println!("{p} is reserved"),
            Err(e) => println!("{e:?}"),
        }
    }
    let p: Result<Port, _> = 65535i64.try_into();
    println!("{:?}", p.map(u16::from).ok());
    println!("[{:>7}] [{:^7}]", Method::Get, Method::Post);
}
