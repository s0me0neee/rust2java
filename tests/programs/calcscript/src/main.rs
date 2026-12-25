mod ast;
mod interp;
mod lexer;
mod parser;

use interp::{Interp, Value};

const PROGRAM: &str = r#"
fn fib(n) { if n < 2 { return n; } return fib(n - 1) + fib(n - 2); }
fn make_counter() { let n = 0; fn next() { n = n + 1; return n; } return next; }
let i = 0;
while i < 10 { if i % 3 == 0 { print("fib", i, fib(i)); } i = i + 1; }
let c = make_counter();
c(); c();
print("counter", c(), "done" + "!");
let xs = [1, 2.5, "three", [4]];
xs[0] = xs[1] * 2;
print(xs, len(xs), xs[3][0]);
print(1 < 2 and not (2 == 3), nil, "a" == "a");
"#;

fn run(source: &str) -> Result<Value, String> {
    let tokens = lexer::tokenize(source).map_err(|e| format!("lex error: {e}"))?;
    let program = parser::Parser::new(tokens).program().map_err(|e| format!("parse error: {e}"))?;
    let mut interp = Interp::with_builtins();
    let result = interp.run(&program).map_err(|e| format!("runtime error: {e}"));
    for line in interp.take_output() {
        println!("{line}");
    }
    result
}

fn main() {
    if let Err(e) = run(PROGRAM) {
        println!("{e}");
    }
    let snippets = ["1 +", "let x = 1; x();", "print(y);", "let s = \"abc", "[1,2][5];", "1 / 0;", "3 * (4 + 5) - 6 % 4;", "@", "-\"x\";", "fn f(a, b) { return a; } f(1);"];
    for s in snippets {
        match run(s) {
            Ok(v) => println!("{s} => {v}"),
            Err(e) => println!("{s} => {e}"),
        }
    }
}
