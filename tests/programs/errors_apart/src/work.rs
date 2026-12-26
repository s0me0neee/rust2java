use crate::errors::AppError;
pub fn check(v: &[i32]) -> Result<i32, AppError> {
    if v.is_empty() { return Err(AppError::Empty); }
    let mut sum = 0;
    for &n in v { if n < 0 { return Err(AppError::Bad(n)); } sum += n; }
    Ok(sum)
}
pub fn twice(v: &[i32]) -> Result<i32, AppError> { let n = check(v)?; Ok(n * 2) }
