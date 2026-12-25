use std::collections::HashMap;
use std::fmt::Debug;

#[derive(Debug, Clone, Default)]
struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
struct Response {
    status: u16,
    body: String,
}

type Handler = Box<dyn Fn(&Request, &Params) -> Response>;
type Params = HashMap<String, String>;

trait Middleware {
    fn before(&mut self, _req: &mut Request) -> Option<Response> {
        None
    }
    fn after(&mut self, _req: &Request, res: Response) -> Response {
        res
    }
}

struct Auth {
    tokens: Vec<&'static str>,
}

struct Logger {
    lines: Vec<String>,
    prefix: &'static str,
}

struct RateLimit {
    remaining: HashMap<String, u8>,
    limit: u8,
}

impl Middleware for Auth {
    fn before(&mut self, req: &mut Request) -> Option<Response> {
        let token = req.headers.get("authorization").map(String::as_str).unwrap_or("");
        match self.tokens.iter().position(|t| *t == token) {
            Some(user) => {
                req.headers.insert("x-user".into(), format!("user{user}"));
                None
            }
            None if req.path.starts_with("/public") => None,
            None => Some(Response { status: 401, body: "who are you?".into() }),
        }
    }
}

impl Middleware for Logger {
    fn before(&mut self, req: &mut Request) -> Option<Response> {
        self.lines.push(format!("{}{} {}", self.prefix, req.method, req.path));
        None
    }
    fn after(&mut self, req: &Request, res: Response) -> Response {
        if let Some(last) = self.lines.last_mut() {
            last.push_str(&format!(" -> {} for {}", res.status, req.headers.get("x-user").map_or("-", |s| s.as_str())));
        }
        println!("{}", self.lines.last().unwrap());
        res
    }
}

impl Middleware for RateLimit {
    fn before(&mut self, req: &mut Request) -> Option<Response> {
        let user = req.headers.get("x-user").cloned()?;
        let left = self.remaining.entry(user).or_insert(self.limit);
        if *left == 0 {
            return Some(Response { status: 429, body: String::from("slow down") });
        }
        *left -= 1;
        None
    }
}

#[derive(Default)]
struct App {
    routes: Vec<(String, Vec<String>, Handler)>,
    middleware: Vec<Box<dyn Middleware>>,
}

impl App {
    fn route<F>(mut self, method: &str, pattern: &str, handler: F) -> Self
    where
        F: Fn(&Request, &Params) -> Response + 'static,
    {
        let parts = pattern.trim_matches('/').split('/').map(str::to_string).collect();
        self.routes.push((method.to_string(), parts, Box::new(handler)));
        self
    }

    fn with(mut self, m: impl Middleware + 'static) -> Self {
        self.middleware.push(Box::new(m));
        self
    }

    fn matches(pattern: &[String], path: &str) -> Option<Params> {
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        if parts.len() != pattern.len() {
            return None;
        }
        let mut params = Params::new();
        for (p, actual) in pattern.iter().zip(parts) {
            if let Some(name) = p.strip_prefix(':') {
                params.insert(name.to_string(), actual.to_string());
            } else if p != actual {
                return None;
            }
        }
        Some(params)
    }

    fn dispatch(&self, req: &Request) -> Response {
        let mut wrong_method = false;
        for (method, pattern, handler) in &self.routes {
            if let Some(params) = Self::matches(pattern, &req.path) {
                if *method == req.method {
                    return handler(req, &params);
                }
                wrong_method = true;
            }
        }
        if wrong_method { Response { status: 405, body: String::new() } } else { Response { status: 404, body: format!("no {}", req.path) } }
    }

    fn handle(&mut self, mut req: Request) -> Response {
        let mut early = None;
        let mut ran = 0;
        for m in self.middleware.iter_mut() {
            ran += 1;
            if let Some(res) = m.before(&mut req) {
                early = Some(res);
                break;
            }
        }
        let mut res = early.unwrap_or_else(|| self.dispatch(&req));
        for m in self.middleware[..ran].iter_mut().rev() {
            res = m.after(&req, res);
        }
        res
    }
}

fn request(method: &str, path: &str, token: Option<&str>, body: Option<&str>) -> Request {
    let mut req = Request { method: method.into(), path: path.into(), ..Default::default() };
    if let Some(t) = token {
        req.headers.insert("authorization".to_string(), t.to_string());
    }
    req.body = body.map(|b| b.as_bytes().to_vec());
    req
}

fn main() {
    let greeting = String::from("hello");
    let mut app = App::default()
        .with(Logger { lines: vec![], prefix: "> " })
        .with(Auth { tokens: vec!["t0", "t1"] })
        .with(RateLimit { remaining: HashMap::new(), limit: 2 })
        .route("GET", "/public/hi/:name", move |_, p| Response { status: 200, body: format!("{greeting} {}", p["name"]) })
        .route("POST", "/sum", |req, _| {
            let text = req.body.as_deref().map(String::from_utf8_lossy).unwrap_or_default();
            match text.split(',').map(|n| n.trim().parse::<i32>()).sum::<Result<i32, _>>() {
                Ok(n) => Response { status: 200, body: n.to_string() },
                Err(e) => Response { status: 400, body: e.to_string() },
            }
        });
    let requests = vec![
        request("GET", "/public/hi/ann", None, None),
        request("GET", "/sum", Some("t1"), None),
        request("GET", "/secret", None, None),
        request("POST", "/sum", Some("t1"), Some("1, 2,39")),
        request("POST", "/sum/", Some("t0"), Some("1,x")),
        request("POST", "/sum", Some("t1"), Some("5")),
        request("GET", "/nope/", Some("t0"), None),
    ];
    let mut statuses = Vec::new();
    for req in requests {
        let res = app.handle(req);
        println!("{} {:?}", res.status, res.body);
        statuses.push(res.status);
    }
    println!("{statuses:?} ok={}", statuses.iter().filter(|&&s| s < 400).count());
}
