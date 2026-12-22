use std::cell::Cell;

thread_local! {
    static FAILS: Cell<u32> = Cell::new(0);
}

macro_rules! log {
    ($level:literal, $($arg:tt)*) => {
        println!("[{}] {}", $level, format!($($arg)*))
    };
}

macro_rules! check {
    ($cond:expr) => {
        check!($cond, stringify!($cond))
    };
    ($cond:expr, $msg:expr) => {
        if $cond {
            log!("ok", "{}", $msg);
        } else {
            FAILS.with(|f| f.set(f.get() + 1));
            log!("FAIL", "{}", $msg);
        }
    };
}

macro_rules! time_it {
    ($label:expr, $body:block) => {{
        let result = $body;
        log!("time", "{} done", $label);
        result
    }};
}

fn fib(n: u64) -> u64 {
    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
}

fn main() {
    log!("info", "starting with {} checks", 4);
    let v = vec![3, 1, 2];
    check!(v.len() == 3);
    check!(v.contains(&5), "five present");
    let total: i32 = time_it!("sum", { v.iter().sum() });
    check!(total == 6, format!("total is {total}"));
    let f = time_it!("fib", { fib(20) });
    check!(f % 2 == 0);
    log!("info", "fib={f} fails={}", FAILS.with(|c| c.get()));
}
