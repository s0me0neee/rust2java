use std::process::ExitCode;
fn run(n: i32) -> Result<ExitCode, String> {
    if n > 9 { return Err("too big".to_string()); }
    if n == 0 { return Ok(ExitCode::SUCCESS); }
    Ok(ExitCode::from(n as u8 + 1))
}
fn main() -> Result<ExitCode, String> {
    println!("{}", run(10).is_err());
    let code = run(41 - 38)?;
    println!("done");
    Ok(code)
}
