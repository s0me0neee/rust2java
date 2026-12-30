// Std integers, floats, Ordering, numeric conversions.

use super::*;

// Hook for std free functions: numeric `From` / `TryFrom`, e.g. `i64::from(x)`, `u8::try_from(y)`.
pub(super) fn fn_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    ret: &Ty,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let owner = key.split("::").next().unwrap_or("");
    let num_owner = Int::from_name(owner).is_some() || matches!(owner, "f32" | "f64" | "char");
    // `?::try_from`: the blanket `impl<T, U: Into<T>> TryFrom<U> for T` (infallible widening).
    let from_call =
        matches!(key, "From::from" | "?::from") || (num_owner && key.ends_with("::from"));
    let try_from_call = matches!(key, "TryFrom::try_from" | "?::try_from")
        || (num_owner && key.ends_with("::try_from"));
    if !from_call && !try_from_call {
        return None;
    }
    let asts = arg_asts(c);
    let from = cx.ty(asts.first()?);
    let big = |t: &Ty| match t.strip_refs() {
        Ty::Result(t, _) => matches!(t.strip_refs(), Ty::Big(_)),
        t => matches!(t, Ty::Big(_)),
    };
    if big(&from) || big(ret) {
        let v = expr::call_args(cx, c, out).into_iter().next()?;
        return super::big::convert(cx, try_from_call, &from, ret, v);
    }
    let conversion = match (from.strip_refs(), ret.strip_refs()) {
        (Ty::Int(_), Ty::Int(_)) => true,
        (Ty::Int(_), Ty::F32 | Ty::F64) => true,
        (Ty::F32, Ty::F64) => true,
        (Ty::Char, Ty::Int(_)) | (Ty::Int(_), Ty::Char) => true,
        (Ty::Bool, Ty::Int(_)) => true,
        _ => false,
    };
    if from_call && !conversion {
        return None;
    }
    if try_from_call {
        let Ty::Result(t, _) = ret.strip_refs() else {
            return None;
        };
        if !matches!(
            (from.strip_refs(), t.strip_refs()),
            (Ty::Int(_), Ty::Int(_))
        ) {
            return None;
        }
    }
    let args = expr::call_args(cx, c, out);
    let v = args.into_iter().next()?;
    if try_from_call {
        try_from_num(cx, &from, ret, v)
    } else {
        num_from(&from, ret, v)
    }
}

// Hook for std methods, before the receiver is lowered (`key` like `RefCell::borrow`).
pub(super) fn method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    // Numeric `into()`: `let x: f64 = n.into();`. rust-analyzer can leave it unresolved.
    if !matches!(key, "Into::into" | "?::into") {
        return None;
    }
    let ret = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
    if let Ty::Big(_) = ret.strip_refs()
        && matches!(
            recv_ty.strip_refs(),
            Ty::Int(_) | Ty::Big(_) | Ty::Char | Ty::Bool
        )
    {
        let recv = expr::lower_expr(cx, &m.receiver()?, out);
        return super::big::cast(cx, recv_ty, &ret, recv);
    }
    let compatible = match (recv_ty.strip_refs(), ret.strip_refs()) {
        (Ty::Int(_), Ty::Int(_) | Ty::F32 | Ty::F64) => true,
        (Ty::F32, Ty::F64) => true,
        (Ty::Char, Ty::Int(_)) => true,
        _ => false,
    };
    if !compatible {
        return None;
    }
    let recv_ast = m.receiver()?;
    let recv = expr::lower_expr(cx, &recv_ast, out);
    num_from(recv_ty, &ret, recv)
}

// ---- numeric conversions ---------------------------------------------------------------------

// The value of an integer/char literal expression, if it is one: plain/underscored numbers with
// an optional Java cast in front, or a char literal.
fn literal_value(e: &Expr) -> Option<i128> {
    let Expr::Raw(text) = e else {
        return None;
    };
    literal_text(text.trim())
}

fn literal_text(s: &str) -> Option<i128> {
    if let Some(rest) = s.strip_prefix('(') {
        // `(int) 65`, `(short) 0x1234`: read the cast, then the literal behind it.
        let end = rest.find(')')?;
        if !matches!(&rest[..end], "int" | "long" | "short" | "byte" | "char") {
            return None;
        }
        return literal_text(rest[end + 1..].trim());
    }
    if let Some(c) = char_literal(s) {
        return Some(c as i128);
    }
    let digits = s.strip_suffix(['L', 'l']).unwrap_or(s).replace('_', "");
    let (radix, body) = if let Some(h) = digits.strip_prefix("0x") {
        (16, h)
    } else if let Some(b) = digits.strip_prefix("0b") {
        (2, b)
    } else if let Some(o) = digits.strip_prefix("0o") {
        (8, o)
    } else {
        // A leading zero is Java's octal only for `0` itself; Rust has no octal prefix.
        (10, digits.as_str())
    };
    i128::from_str_radix(body, radix).ok()
}

fn char_literal(s: &str) -> Option<char> {
    let body = s.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut chars = body.chars();
    match chars.next()? {
        '\\' => match chars.next()? {
            'n' => Some('\n'),
            'r' => Some('\r'),
            't' => Some('\t'),
            '0' => Some('\0'),
            '\'' => Some('\''),
            '\\' => Some('\\'),
            'u' => {
                let hex: String = chars.take(4).collect();
                u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
            }
            _ => None,
        },
        c if chars.next().is_none() => Some(c),
        _ => None,
    }
}

// A mask that cannot change the value: a literal in range, or a value masked at least as far.
fn mask_is_noop(v: &Expr, bits: u32) -> bool {
    let fits = |n: i128| n >= 0 && n < (1i128 << bits);
    match v {
        Expr::Binary(_, "&", m) => literal_value(m).is_some_and(fits),
        _ => literal_value(v).is_some_and(fits),
    }
}

// `v`, computed in Java's int or long, cut back to what an `i` holds.
pub(crate) fn fit(v: Expr, i: Int) -> Expr {
    match i {
        Int::I8 | Int::I16 => {
            let (lo, hi) = int_bounds(i);
            if literal_value(&v).is_some_and(|n| lo <= n && n <= hi) {
                return v;
            }
            let t = if i == Int::I8 { "byte" } else { "short" };
            // The outer cast keeps it an Integer where it gets boxed.
            int_cast(Expr::Cast(t.into(), Box::new(uncut(v, i))))
        }
        Int::U8 => masked(uncut(v, i), "0xFF", 8),
        Int::U16 => masked(uncut(v, i), "0xFFFF", 16),
        Int::U32 => masked(uncut(v, i), "0xFFFFFFFFL", 32),
        _ => v,
    }
}

// An operand of `+`, `-`, `*` or `<<` whose result is cut back needs no cut of its own.
fn uncut(v: Expr, i: Int) -> Expr {
    let ones = (1i128 << i.bits().min(64)) - 1;
    match v {
        Expr::Binary(x, "&", m) if literal_value(&m).is_some_and(|m| m & ones == ones) => *x,
        // What is under a cast may be a `long`; only these cast it again.
        Expr::Cast(t, inner)
            if t == "int"
                && !i.is_unsigned()
                && matches!(&*inner, Expr::Cast(t, _) if t == "byte" && i.bits() == 8 || t == "short" && i.bits() <= 16) =>
        {
            match *inner {
                Expr::Cast(_, x) => *x,
                x => x,
            }
        }
        v => v,
    }
}

// `l op r` on an `i`. `cut`: a result past the type's range wraps, as in Rust.
pub(crate) fn arith(l: Expr, op: &'static str, r: Expr, i: Int, cut: bool) -> Expr {
    if !cut || i.bits() > 32 || !matches!(op, "+" | "-" | "*" | "<<") {
        return Expr::bin(l, op, r);
    }
    let r = if op == "<<" { r } else { uncut(r, i) };
    fit(Expr::bin(uncut(l, i), op, r), i)
}

// Simple mode leaves an overflow, a panic in Rust's debug build, uncut; `<<` drops bits by design.
pub(crate) fn plain_cut(op: &str) -> bool {
    op == "<<" || !crate::mode::simple()
}

// A `u32` count or exponent where Java takes an int.
pub(crate) fn as_int(cx: &Cx, v: Expr) -> Expr {
    match v {
        Expr::Cast(t, x) if t == "long" && is_java_int(&x) => *x,
        Expr::Raw(s) if literal_text(&s).is_some_and(|n| n <= i32::MAX as i128) => {
            Expr::raw(s.trim_end_matches(['L', 'l']).to_string())
        }
        v if is_java_int(&v) => v,
        // A lambda's parameter is a boxed `Long`, which only unboxes to a long.
        Expr::Name(_) if cx.lambda_depth > 0 => int_cast(Expr::Cast("long".into(), Box::new(v))),
        v => int_cast(v),
    }
}

// Calls that give an int whatever they are called on.
fn is_java_int(e: &Expr) -> bool {
    match e {
        Expr::Call { recv, name, .. } => {
            let name = name.rsplit('.').next().unwrap_or(name);
            matches!(
                name,
                "bitCount" | "numberOfLeadingZeros" | "numberOfTrailingZeros" | "bitLength"
            ) || recv.is_some() && matches!(name, "length" | "size" | "digit")
        }
        Expr::Binary(a, "+" | "-", b) => {
            let int =
                |e: &Expr| is_java_int(e) || matches!(e, Expr::Raw(s) if s.parse::<i32>().is_ok());
            int(a) && int(b)
        }
        Expr::Cast(t, _) => t == "int",
        _ => false,
    }
}

// A `u32` result that Java's method gives as an int.
pub(super) fn u32_of_int(v: Expr) -> Expr {
    Expr::Cast("long".into(), Box::new(v))
}

// `v & mask`, unless the operand provably already fits.
fn masked(v: Expr, mask: &'static str, bits: u32) -> Expr {
    if mask_is_noop(&v, bits) {
        v
    } else {
        Expr::bin(v, "&", Expr::raw(mask))
    }
}

pub(super) fn num_from(from: &Ty, to: &Ty, v: Expr) -> Option<Expr> {
    let (from, to) = (from.strip_refs(), to.strip_refs());
    match (from, to) {
        (Ty::Int(a), Ty::Int(b)) => Some(int_convert(*a, *b, v)),
        (Ty::Int(a), Ty::F32) => Some(int_to_float(*a, true, v)),
        (Ty::Int(a), Ty::F64) => Some(int_to_float(*a, false, v)),
        (Ty::F32, Ty::F64) => Some(Expr::Cast("double".into(), Box::new(v))),
        (Ty::Char, Ty::Int(b)) => int_as(Int::U16, *b, v),
        (Ty::Int(a), Ty::Char) => Some(int_to_char(*a, v)),
        (Ty::Bool, Ty::Int(i)) => Some(int_of_bool(*i, v)),
        _ => None,
    }
}

fn int_convert(a: Int, b: Int, v: Expr) -> Expr {
    int_as(a, b, v.clone()).unwrap_or(v)
}

fn int_to_float(a: Int, to_f32: bool, v: Expr) -> Expr {
    let ty = if to_f32 { "float" } else { "double" };
    let cls = if to_f32 { "Float" } else { "Double" };
    match a {
        i if i.wraps() && !never_negative(&v) => {
            // Parsing the unsigned decimal form rounds the same way as Rust's cast.
            let text = Expr::call(Expr::raw("Long"), "toUnsignedString", vec![v]);
            let parse = format!("parse{}", if to_f32 { "Float" } else { "Double" });
            Expr::call(Expr::raw(cls), parse, vec![text])
        }
        _ => Expr::Cast(ty.into(), Box::new(v)),
    }
}

// TryFrom as `Result`: an `Ok` with the (possibly narrowing) cast or a range check.
fn try_from_num(cx: &mut Cx, from: &Ty, ret: &Ty, v: Expr) -> Option<Expr> {
    let Ty::Result(t, e) = ret.strip_refs() else {
        return None;
    };
    let (Ty::Int(a), Ty::Int(b)) = (from.strip_refs(), t.strip_refs()) else {
        return None;
    };
    cx.needs_result = true;
    let args = format!("{}, {}", t.boxed(), e.boxed());
    let sure = e.boxed() == "Void";
    let ok = Expr::New {
        ty: format!("Ok<{args}>"),
        args: vec![int_convert(*a, *b, v.clone())],
    };
    let Some(cond) = range_check(*a, *b, &v).filter(|_| !sure) else {
        return Some(ok);
    };
    // An unsigned value can only be too large; a signed one is too small when negative.
    let negative = (!a.is_unsigned()).then(|| Expr::bin(v.clone(), "<", Expr::raw("0")));
    Some(conditional(cond, ok, try_from_err(&args, negative)))
}

// `TryFromIntError`: Rust's Display text in a NumberFormatException, like the parse errors.
pub(crate) fn try_from_err(args: &str, negative: Option<Expr>) -> Expr {
    let err = |msg: &str| Expr::New {
        ty: format!("Err<{args}>"),
        args: vec![Expr::New {
            ty: "NumberFormatException".into(),
            args: vec![Expr::str_lit(msg)],
        }],
    };
    let large = err("number too large to fit in target type");
    match negative {
        Some(cond) => conditional(cond, err("number too small to fit in target type"), large),
        None => large,
    }
}

pub(crate) fn int_bounds(i: Int) -> (i128, i128) {
    match i {
        Int::I8 => (-128, 127),
        Int::I16 => (-32768, 32767),
        Int::I32 | Int::Isize => (i32::MIN as i128, i32::MAX as i128),
        Int::I64 | Int::I128 => (i64::MIN as i128, i64::MAX as i128),
        Int::U8 => (0, 255),
        Int::U16 => (0, 65535),
        Int::U32 => (0, u32::MAX as i128),
        Int::Usize | Int::Usize64 => (0, i64::MAX as i128),
        Int::U64 | Int::U128 | Int::UsizeWrap => (0, u64::MAX as i128),
    }
}

fn bound_lit(n: i128) -> String {
    match n {
        n if n == i32::MAX as i128 => "Integer.MAX_VALUE".into(),
        n if n == i32::MIN as i128 => "Integer.MIN_VALUE".into(),
        n if n == i64::MAX as i128 => "Long.MAX_VALUE".into(),
        n if n == i64::MIN as i128 => "Long.MIN_VALUE".into(),
        n if n == u64::MAX as i128 => "-1L".into(),
        n if n > i32::MAX as i128 || n < i32::MIN as i128 => format!("{n}L"),
        n => n.to_string(),
    }
}

// A Java condition that the source value fits the target range; None when it always does.
fn range_check(a: Int, b: Int, v: &Expr) -> Option<Expr> {
    let (slo, shi) = int_bounds(a);
    let (tlo, thi) = int_bounds(b);
    // An unsigned long past `i64::MAX` is a negative number.
    let bits = a.wraps() && a.is_long() && !never_negative(v);
    if bits && thi < shi {
        let thi = thi.min(i64::MAX as i128);
        return Some(if thi == i64::MAX as i128 {
            Expr::bin(v.clone(), ">=", Expr::raw("0"))
        } else {
            let cmp = unsigned_compare(a, v.clone(), Expr::raw(bound_lit(thi)));
            Expr::bin(cmp, "<=", Expr::raw("0"))
        });
    }
    // Java's own type already keeps the bound (`usize` is an int here).
    let java_max = if a.is_long() {
        i64::MAX
    } else {
        i32::MAX as i64
    } as i128;
    let lo = (tlo > slo).then(|| Expr::bin(v.clone(), ">=", Expr::raw(bound_lit(tlo))));
    let hi =
        (thi < shi.min(java_max)).then(|| Expr::bin(v.clone(), "<=", Expr::raw(bound_lit(thi))));
    lo.into_iter()
        .chain(hi)
        .reduce(|a, b| Expr::bin(a, "&&", b))
}

// `as` casts: truncation/extension for integers, saturation for float to integer.
pub(crate) fn num_cast(from: &Ty, to: &Ty, v: Expr) -> Option<Expr> {
    match (from.strip_refs(), to.strip_refs()) {
        (Ty::Int(a), Ty::Int(b)) => int_as(*a, *b, v),
        (Ty::Int(a), Ty::F32) => Some(int_to_float(*a, true, v)),
        (Ty::Int(a), Ty::F64) => Some(int_to_float(*a, false, v)),
        (Ty::F32 | Ty::F64, Ty::Int(b)) => Some(float_as(*b, v)),
        (Ty::F32, Ty::F64) => Some(Expr::Cast("double".into(), Box::new(v))),
        (Ty::F64, Ty::F32) => Some(Expr::Cast("float".into(), Box::new(v))),
        (Ty::Char, Ty::Int(b)) => int_as(Int::U16, *b, v),
        (Ty::Int(a), Ty::Char) => Some(int_to_char(*a, v)),
        (Ty::Bool, Ty::Int(i)) => Some(int_of_bool(*i, v)),
        _ => None,
    }
}

fn is_masked(v: &Expr) -> bool {
    matches!(v, Expr::Binary(_, "&", m) if matches!(&**m, Expr::Raw(s) if s.ends_with('L')))
}

fn int_of_bool(i: Int, v: Expr) -> Expr {
    let (one, zero) = if i.is_long() {
        ("1L", "0L")
    } else {
        ("1", "0")
    };
    conditional(v, Expr::raw(one), Expr::raw(zero))
}

fn int_as(a: Int, b: Int, v: Expr) -> Option<Expr> {
    if a == b {
        return None;
    }
    let ((alo, ahi), (blo, bhi)) = (int_bounds(a), int_bounds(b));
    let fits = blo <= alo && ahi <= bhi;
    let v = match v {
        // `count_ones() as usize`: the int it was.
        Expr::Cast(t, x) if t == "long" && !b.is_long() && is_java_int(&x) => {
            return Some(if fits || b.bits() >= 32 {
                *x
            } else {
                fit(*x, b)
            });
        }
        v => v,
    };
    let v = if fits || b.bits() > 32 || b == Int::I32 {
        v
    } else {
        fit(v, b)
    };
    Some(match (a.is_long(), b.is_long()) {
        // `(int) (byte) x` and `x & 0xFFFFFFFFL` have the width already.
        (true, false) if !matches!(&v, Expr::Cast(t, _) if t == "int") => int_cast(char_code(v)),
        // `5isize as u32` is `5L`, where nothing had to be masked.
        (false, true) if fits || !is_masked(&v) => match v {
            v if literal_value(&v).is_some() => crate::lower::wide::as_long(v),
            // `stream.count()` is a `long` already.
            Expr::Cast(t, c)
                if t == "int"
                    && matches!(&*c, Expr::Call { name, args, .. } if name == "count" && args.is_empty()) =>
            {
                *c
            }
            v => Expr::Cast("long".into(), Box::new(v)),
        },
        (false, false) => char_code(v),
        _ => v,
    })
}

// A char literal stays an `int` value even in generic positions.
fn char_code(e: Expr) -> Expr {
    if matches!(&e, Expr::Raw(s) if s.starts_with('\'')) {
        Expr::Cast("int".into(), Box::new(e))
    } else {
        e
    }
}

// `as char` from `u8`: a literal is already the code point; anything else may be a boxed Integer.
fn int_to_char(a: Int, v: Expr) -> Expr {
    if a == Int::U8 && matches!(&v, Expr::Raw(_)) {
        return Expr::Cast("char".into(), Box::new(v));
    }
    Expr::Cast("char".into(), Box::new(masked(v, "0xFF", 8)))
}

// `as` from a float saturates (NaN becomes 0); Java only saturates to the signed bounds.
fn float_as(b: Int, v: Expr) -> Expr {
    let clamp = |lo: &str, hi: &str| {
        Expr::call(
            Expr::raw("Math"),
            "max",
            vec![
                Expr::raw(lo),
                Expr::call(Expr::raw("Math"), "min", vec![Expr::raw(hi), v.clone()]),
            ],
        )
    };
    match b {
        Int::I32 | Int::Isize => Expr::Cast("int".into(), Box::new(v)),
        Int::I64 | Int::I128 => Expr::Cast("long".into(), Box::new(v)),
        Int::U8 => Expr::Cast("int".into(), Box::new(clamp("0.0", "255.0"))),
        Int::U16 => Expr::Cast("int".into(), Box::new(clamp("0.0", "65535.0"))),
        Int::I8 => Expr::Cast("int".into(), Box::new(clamp("-128.0", "127.0"))),
        Int::I16 => Expr::Cast("int".into(), Box::new(clamp("-32768.0", "32767.0"))),
        Int::U32 => Expr::Cast("long".into(), Box::new(clamp("0.0", "4294967295.0"))),
        // Java's cast stops at the largest int itself.
        Int::Usize | Int::UsizeWrap => int_cast(Expr::call(
            Expr::raw("Math"),
            "max",
            vec![Expr::raw("0.0"), v],
        )),
        // From 2^63 up this gives `i64::MAX`.
        Int::U64 | Int::U128 => Expr::Cast(
            "long".into(),
            Box::new(clamp("0.0", "1.8446744073709552E19")),
        ),
        // The cast itself stops at the largest `long`.
        Int::Usize64 => Expr::Cast(
            "long".into(),
            Box::new(Expr::call(
                Expr::raw("Math"),
                "max",
                vec![Expr::raw("0.0"), v],
            )),
        ),
    }
}

// `/` and `%` on unsigned types need Java's unsigned helpers.
pub(crate) fn unsigned_arith(ty: &Ty, op: ast::ArithOp, a: Expr, b: Expr) -> Option<Expr> {
    let Ty::Int(i) = ty.strip_refs() else {
        return None;
    };
    if !i.wraps() {
        return None;
    }
    match op {
        ast::ArithOp::Div => Some(unsigned_div_rem(*i, a, b, false)),
        ast::ArithOp::Rem => Some(unsigned_div_rem(*i, a, b, true)),
        _ => None,
    }
}

// Whether Display/Debug of this integer type differs from Java's signed rendering.
pub(crate) fn unsigned_display(i: Int) -> bool {
    i.wraps()
}

// A `u64` literal above the signed range needs its two's-complement digits.
pub(crate) fn unsigned_literal(i: Int, digits: &str) -> Option<String> {
    let (radix, body) = if let Some(h) = digits.strip_prefix("0x") {
        (16, h)
    } else if let Some(b) = digits.strip_prefix("0b") {
        (2, b)
    } else if let Some(o) = digits.strip_prefix("0o") {
        (8, o)
    } else {
        (10, digits)
    };
    let value = u128::from_str_radix(&body.replace('_', ""), radix).ok()?;
    match i {
        Int::Usize if value > i32::MAX as u128 => Some(format!("(int) {digits}L")),
        Int::U64 | Int::U128 if value > i64::MAX as u128 => Some(format!("{}L", value as i64)),
        _ => None,
    }
}

// Rust formats unsigned types as such; Java's own `toString` prints them signed.
pub(crate) fn unsigned_string(i: Int, v: Expr) -> Option<Expr> {
    if !unsigned_display(i) {
        return None;
    }
    Some(if never_negative(&v) {
        Expr::call(Expr::raw("String"), "valueOf", vec![v])
    } else {
        Expr::call(Expr::raw("Long"), "toUnsignedString", vec![v])
    })
}

// A `u64` whose top bit is clear reads the same signed.
fn never_negative(v: &Expr) -> bool {
    let small = |e: &Expr| literal_value(e).is_some_and(|n| 0 <= n && n <= i64::MAX as i128);
    match v {
        Expr::Binary(_, "&", m) => small(m),
        Expr::Binary(_, ">>>", n) => literal_value(n).is_some_and(|n| 0 < n && n < 64),
        Expr::Binary(a, "%" | "/", b) => never_negative(a) && never_negative(b),
        Expr::Call { name, args, .. } => {
            let name = name.rsplit('.').next().unwrap_or(name);
            matches!(name, "size" | "length") && args.is_empty()
                || name == "remainderUnsigned" && args.get(1).is_some_and(small)
                || name == "divideUnsigned"
                    && args
                        .get(1)
                        .is_some_and(|b| small(b) && literal_value(b) > Some(1))
        }
        v => small(v),
    }
}

// Comparison of two values of an integer or `Ordering` type, as a Java int. `None` when Java's
// own operators already give the right answer.
pub(crate) fn compare_expr(ty: &Ty, a: Expr, b: Expr) -> Option<Expr> {
    match ty.strip_refs() {
        Ty::Ordering => Some(Expr::call(
            Expr::raw("Integer"),
            "compare",
            vec![signum(a), signum(b)],
        )),
        Ty::Int(i) if i.wraps() && !(never_negative(&a) && never_negative(&b)) => {
            Some(unsigned_compare(*i, a, b))
        }
        _ => None,
    }
}

// `Integer.signum`, dropped when the operand already yields only -1/0/1.
pub(crate) fn signum(e: Expr) -> Expr {
    let normalized = match &e {
        Expr::Call {
            recv: Some(recv),
            name,
            ..
        } => {
            matches!(name.as_str(), "compare" | "compareUnsigned" | "signum")
                && matches!(&**recv, Expr::Raw(s) if is_compare_class(s))
        }
        Expr::Call { name, .. } => {
            let (cls, op) = name.split_once('.').unwrap_or(("", name));
            is_compare_class(cls) && matches!(op, "compare" | "compareUnsigned" | "signum")
        }
        _ => false,
    };
    if normalized {
        e
    } else {
        Expr::call(Expr::raw("Integer"), "signum", vec![e])
    }
}

fn is_compare_class(s: &str) -> bool {
    matches!(
        s,
        "Integer" | "Long" | "Short" | "Byte" | "Double" | "Float" | "Boolean" | "Character"
    )
}

fn unsigned_compare(i: Int, a: Expr, b: Expr) -> Expr {
    let cls = if i.is_long() { "Long" } else { "Integer" };
    let bits = i.wraps() && !(never_negative(&a) && never_negative(&b));
    let f = if bits { "compareUnsigned" } else { "compare" };
    Expr::call(Expr::raw(cls), f, vec![a, b])
}

// ---- integers --------------------------------------------------------------------------------

// `a.max(b)` of two `usize`s with different Java types compares as the wider one.
pub(super) fn meeting(i: Int, arg: &Ty, name: &str) -> Int {
    let word = |i: Int| matches!(i, Int::Usize | Int::UsizeWrap | Int::Usize64 | Int::U64);
    let Ty::Int(j) = arg.strip_refs() else {
        return i;
    };
    let compares = matches!(name, "min" | "max" | "clamp" | "abs_diff")
        || name.ends_with("_sub") && !name.starts_with("wrapping_");
    // `len.min(i)`: `i` is cut to an `int` already.
    let limit = i == Int::Usize && !j.is_long() && matches!(name, "min" | "saturating_sub");
    if i == *j || !compares || limit || !(word(i) && word(*j)) || !(i.wraps() || j.wraps()) {
        i
    } else if i.is_long() || j.is_long() {
        Int::U64
    } else {
        Int::UsizeWrap
    }
}

pub(super) fn lower_int_method(
    cx: &mut Cx,
    recv: Expr,
    args: Vec<Expr>,
    i: Int,
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    // Never negative, so it computes like an `i64`, except where Rust stops at zero.
    if i == Int::Usize64 {
        let b0 = args.first().cloned().unwrap_or_else(|| Expr::raw("0"));
        return match name {
            "checked_add_signed" => {
                let recv = simple(cx, recv, &Ty::Int(i), line, out);
                let sum = Expr::bin(recv, "+", simple(cx, b0, &Ty::Int(i), line, out));
                Some(conditional(
                    Expr::bin(sum.clone(), ">=", Expr::raw("0")),
                    opt_of(sum),
                    opt_empty(opt_inner(ret).as_ref()),
                ))
            }
            "checked_sub" => Some(conditional(
                Expr::bin(recv.clone(), ">=", b0.clone()),
                opt_of(Expr::bin(recv, "-", b0)),
                opt_empty(opt_inner(ret).as_ref()),
            )),
            "saturating_sub" => Some(Expr::call(
                Expr::raw("Math"),
                "max",
                vec![Expr::bin(recv, "-", b0), Expr::raw("0")],
            )),
            _ => lower_int_method(cx, recv, args, Int::I64, name, ret, line, out),
        };
    }
    let long = i.is_long();
    let unsigned = i.is_unsigned();
    let mut args = args;
    // `pow`, shifts and rotations take a `u32`, which Java wants as an int.
    if ["pow", "shl", "shr", "rotate_left", "rotate_right"]
        .iter()
        .any(|n| name.ends_with(n))
        && let Some(n) = args.first_mut()
    {
        *n = as_int(cx, n.clone());
    }
    let b0 = args.first().cloned().unwrap_or_else(|| Expr::raw("0"));
    let b1 = args.get(1).cloned().unwrap_or_else(|| Expr::raw("0"));
    let math = |f: &str, a: Vec<Expr>| Expr::call(Expr::raw("Math"), f, a);
    let width = bit_width(i);
    // Java's bit methods work on 32 or 64 bits; a `u32` is the low half of a long.
    let half = i == Int::U32;
    let bits = |f: &str, a: Vec<Expr>| {
        Expr::call(
            Expr::raw(if long || width == 64 {
                "Long"
            } else {
                "Integer"
            }),
            f,
            a,
        )
    };
    let count = |v: Expr| match ret.strip_refs() {
        Ty::Int(r) if r.is_long() => u32_of_int(v),
        _ => v,
    };
    match name {
        "abs" => {
            if unsigned {
                Some(narrow(recv, i))
            } else {
                Some(narrow(math("abs", vec![recv]), i))
            }
        }
        "signum" => Some(if unsigned {
            narrow(
                Expr::Ternary(
                    Box::new(Expr::bin(recv, "==", Expr::raw("0"))),
                    Box::new(Expr::raw("0")),
                    Box::new(Expr::raw("1")),
                ),
                i,
            )
        } else if long {
            u32_of_int(Expr::call(Expr::raw("Long"), "signum", vec![recv]))
        } else {
            Expr::call(Expr::raw("Integer"), "signum", vec![recv])
        }),
        // A double is exact for 32-bit results; 64-bit ones wrap exactly through BigInteger.
        // `x.pow(2)` is `x * x`.
        "pow" | "wrapping_pow"
            if let Some(e @ (2 | 3)) = literal_int(&b0)
                && literal_int(&recv).is_none()
                && let recv = simple(cx, recv.clone(), &Ty::Int(i), line, out)
                && is_simple(&recv) =>
        {
            let cut = name == "wrapping_pow" || plain_cut("*");
            let square = arith(recv.clone(), "*", recv.clone(), i, cut);
            Some(match e {
                2 => square,
                _ => arith(square, "*", recv, i, cut),
            })
        }
        // A double is exact up to 2^53, but its cast to `int` stops at the largest one.
        "pow"
            if let (Some(a), Some(e)) = (literal_int(&recv), literal_int(&b0))
                && !i.is_long()
                && plain_cut("*")
                && !(0..=64)
                    .contains(&e)
                    .then(|| a.checked_pow(e as u32))
                    .flatten()
                    .is_some_and(|v| {
                        let (lo, hi) = int_bounds(i);
                        lo <= v && v <= hi
                    }) =>
        {
            Some(Expr::raw(fold_pow(a, e as u32, i)))
        }
        "pow"
            if !i.is_long()
                && (!plain_cut("*")
                    || matches!(i, Int::Usize | Int::Isize)
                    || literal_int(&recv).is_some() && literal_int(&b0).is_some()) =>
        {
            Some(int_cast(math("pow", vec![recv, b0])))
        }
        "pow" | "wrapping_pow" => Some(match (literal_int(&recv), literal_int(&b0)) {
            (Some(a), Some(e)) if e <= 64 => Expr::raw(fold_pow(a, e as u32, i)),
            _ => narrow(big_pow(cx, recv, b0, i.is_long()), i),
        }),
        "checked_pow" => {
            let width = storage_bits(i);
            let bits = if i.is_unsigned() { width } else { width - 1 };
            let r = big_pow(cx, recv.clone(), b0.clone(), i.is_long());
            let big = if i.wraps() && !never_negative(&recv) {
                let text = Expr::call(Expr::raw("Long"), "toUnsignedString", vec![recv]);
                Expr::New {
                    ty: "BigInteger".into(),
                    args: vec![text],
                }
            } else {
                Expr::call(Expr::raw("BigInteger"), "valueOf", vec![recv])
            };
            let pow = Expr::call(big, "pow", vec![b0]);
            let in_bits = Expr::bin(
                Expr::call(pow.clone(), "bitLength", vec![]),
                "<=",
                Expr::raw(bits.to_string()),
            );
            let fits = if i.is_unsigned() {
                Expr::bin(
                    Expr::bin(Expr::call(pow, "signum", vec![]), ">=", Expr::raw("0")),
                    "&&",
                    in_bits,
                )
            } else {
                in_bits
            };
            Some(conditional(
                fits,
                opt_of(narrow(r, i)),
                opt_empty(opt_inner(ret).as_ref()),
            ))
        }
        "min" | "max" => Some(min_max(cx, recv, b0, i, name == "max", line, out)),
        "is_multiple_of" => {
            let rem = unsigned_div_rem(i, recv.clone(), b0.clone(), true);
            let test = Expr::bin(rem, "==", Expr::raw("0"));
            let nonzero_lit = matches!(&b0, Expr::Raw(t) if t.parse::<u64>().is_ok_and(|v| v != 0));
            Some(if nonzero_lit {
                test
            } else {
                // `x.is_multiple_of(0)` is `x == 0` in Rust; Java's `%` would throw.
                Expr::Ternary(
                    Box::new(Expr::bin(b0, "==", Expr::raw("0"))),
                    Box::new(Expr::bin(recv, "==", Expr::raw("0"))),
                    Box::new(test),
                )
            })
        }
        "clamp" => Some(clamp(cx, recv, b0, b1, i, line, out)),
        "rem_euclid" => Some(if unsigned {
            unsigned_div_rem(i, recv, b0, true)
        } else if literal_int(&b0).is_some_and(|n| n > 0) {
            math("floorMod", vec![recv, b0])
        } else {
            // Wrong only for a divisor of `MIN`, which has no `Math.abs`.
            math("floorMod", vec![recv, math("abs", vec![b0])])
        }),
        "div_euclid" => Some(if unsigned {
            unsigned_div_rem(i, recv, b0, false)
        } else if literal_int(&b0).is_some_and(|n| n > 0) {
            math("floorDiv", vec![recv, b0])
        } else {
            // Rust rounds by the remainder, so a negative divisor differs from `Math.floorDiv`.
            let (a, b) = (
                simple(cx, recv, &Ty::Int(i), line, out),
                simple(cx, b0, &Ty::Int(i), line, out),
            );
            let (ar, br) = (render(&a), render(&b));
            Expr::raw(format!(
                "({ar} % {br} < 0 ? ({br} > 0 ? {ar} / {br} - 1 : {ar} / {br} + 1) : {ar} / {br})"
            ))
        }),
        "div_ceil" => Some(narrow(
            Expr::bin(
                Expr::bin(Expr::bin(recv, "+", b0.clone()), "-", Expr::raw("1")),
                "/",
                b0,
            ),
            i,
        )),
        "count_ones" => Some(count(bits("bitCount", vec![mask_width(i, recv)]))),
        "count_zeros" => Some(count(Expr::bin(
            Expr::raw(width.to_string()),
            "-",
            bits("bitCount", vec![mask_width(i, recv)]),
        ))),
        "leading_zeros" => {
            let zeros = bits("numberOfLeadingZeros", vec![mask_width(i, recv)]);
            Some(count(if !half && (width == 32 || width == 64) {
                zeros
            } else {
                let spare = if half { 32 } else { 32 - width };
                Expr::bin(zeros, "-", Expr::raw(spare.to_string()))
            }))
        }
        "ilog2" => Some(count(Expr::bin(
            Expr::raw((if long || width == 64 { 63 } else { 31 }).to_string()),
            "-",
            bits("numberOfLeadingZeros", vec![mask_width(i, recv)]),
        ))),
        // Digit count, exact where `Math.log10` rounds up just below a power of ten.
        "ilog10" => {
            let text = if i.is_unsigned() && width == 64 {
                Expr::call(Expr::raw("Long"), "toUnsignedString", vec![recv])
            } else {
                Expr::call(Expr::raw("String"), "valueOf", vec![recv])
            };
            Some(count(Expr::bin(
                Expr::call(text, "length", vec![]),
                "-",
                Expr::raw("1"),
            )))
        }
        "trailing_zeros" => {
            let zeros = bits("numberOfTrailingZeros", vec![mask_width(i, recv)]);
            Some(count(if !half && (width == 32 || width == 64) {
                zeros
            } else {
                math("min", vec![zeros, Expr::raw(width.to_string())])
            }))
        }
        "swap_bytes" => Some(match width {
            8 => recv,
            16 => {
                let v = match expr::maybe_boxed(&recv) {
                    true => int_cast(recv),
                    false => recv,
                };
                let v = Expr::Cast("short".into(), Box::new(v));
                let swapped = Expr::call(Expr::raw("Short"), "reverseBytes", vec![v]);
                match i {
                    Int::I16 => int_cast(swapped),
                    _ => narrow(swapped, i),
                }
            }
            _ if half => Expr::bin(bits("reverseBytes", vec![recv]), ">>>", Expr::raw("32")),
            _ => bits("reverseBytes", vec![recv]),
        }),
        "reverse_bits" => Some(narrow(
            match width {
                8 => Expr::bin(bits("reverse", vec![recv]), ">>>", Expr::raw("24")),
                16 => Expr::bin(bits("reverse", vec![recv]), ">>>", Expr::raw("16")),
                _ if half => {
                    return Some(Expr::bin(
                        bits("reverse", vec![recv]),
                        ">>>",
                        Expr::raw("32"),
                    ));
                }
                _ => bits("reverse", vec![recv]),
            },
            i,
        )),
        "rotate_left" | "rotate_right" => Some(rotate(
            cx,
            recv,
            b0,
            i,
            width,
            name == "rotate_left",
            line,
            out,
        )),
        "to_be_bytes" | "to_le_bytes" | "to_ne_bytes" => {
            // `[u8; N]` is a list of 0..=255 ints, most significant first for big-endian.
            let x = super::simple(cx, recv, &Ty::Int(i), line, out);
            let n = width / 8;
            let bytes: Vec<Expr> = (0..n)
                .map(|k| {
                    let shift = if name == "to_be_bytes" {
                        8 * (n - 1 - k)
                    } else {
                        8 * k
                    };
                    let shifted = if shift == 0 {
                        x.clone()
                    } else {
                        Expr::bin(x.clone(), ">>>", Expr::raw(shift.to_string()))
                    };
                    let byte = Expr::bin(shifted, "&", Expr::raw("0xFF"));
                    if long {
                        Expr::Cast("int".into(), Box::new(byte))
                    } else {
                        byte
                    }
                })
                .collect();
            let list = Expr::call(Expr::raw("List"), "of", bytes);
            Some(Expr::New {
                ty: "ArrayList<>".into(),
                args: vec![list],
            })
        }
        "next_power_of_two" => {
            let x = super::simple(cx, recv, &Ty::Int(i), line, out);
            let xs = render(&x);
            Some(narrow(
                Expr::raw(format!(
                    "({xs} <= 1 ? 1 : {}.highestOneBit({xs} - 1) << 1)",
                    if long { "Long" } else { "Integer" }
                )),
                i,
            ))
        }
        "is_power_of_two" => {
            let nonzero = if unsigned {
                Expr::bin(recv.clone(), "!=", Expr::raw("0"))
            } else {
                Expr::bin(recv.clone(), ">", Expr::raw("0"))
            };
            Some(Expr::bin(
                Expr::bin(
                    Expr::bin(recv.clone(), "&", Expr::bin(recv, "-", Expr::raw("1"))),
                    "==",
                    Expr::raw("0"),
                ),
                "&&",
                nonzero,
            ))
        }
        "is_positive" => Some(if unsigned {
            Expr::bin(recv, "!=", Expr::raw("0"))
        } else {
            Expr::bin(recv, ">", Expr::raw("0"))
        }),
        "is_negative" => Some(if unsigned {
            Expr::raw("false")
        } else {
            Expr::bin(recv, "<", Expr::raw("0"))
        }),
        "cmp" => Some(compare_int(recv, b0, i)),
        "partial_cmp" => Some(opt_of(compare_int(recv, b0, i))),
        "to_string" => Some(
            unsigned_string(i, recv.clone())
                .unwrap_or_else(|| Expr::call(Expr::raw("String"), "valueOf", vec![recv])),
        ),
        "clone" | "to_owned" => Some(recv),
        "abs_diff" if i.bits() <= 32 || matches!(i, Int::Usize | Int::Usize64) => {
            let recv = match i {
                Int::I32 => Expr::Cast("long".into(), Box::new(recv)),
                _ => recv,
            };
            Some(math("abs", vec![Expr::bin(recv, "-", b0)]))
        }
        "abs_diff" => {
            let (a, b) = (
                simple(cx, recv, &Ty::Int(i), line, out),
                simple(cx, b0, &Ty::Int(i), line, out),
            );
            let cond = if unsigned {
                Expr::bin(
                    unsigned_compare(i, a.clone(), b.clone()),
                    ">=",
                    Expr::raw("0"),
                )
            } else {
                Expr::bin(a.clone(), ">=", b.clone())
            };
            let diff = Expr::Ternary(
                Box::new(cond),
                Box::new(Expr::bin(a.clone(), "-", b.clone())),
                Box::new(Expr::bin(b, "-", a)),
            );
            Some(diff)
        }
        // `|x|` always fits the unsigned type: Java's `Math.abs(MIN)` is MIN, i.e. 2^(n-1) unsigned.
        "unsigned_abs" => Some(math(
            "abs",
            vec![match i {
                Int::I32 => Expr::Cast("long".into(), Box::new(recv)),
                _ => recv,
            }],
        )),
        // `(wrapped, overflowed)`: the wrapping result, and whether the checked one is None.
        "overflowing_add" | "overflowing_sub" | "overflowing_mul" => {
            let op = &name["overflowing_".len()..];
            let (a, b) = (
                simple(cx, recv, &Ty::Int(i), line, out),
                simple(cx, b0, &Ty::Int(i), line, out),
            );
            let wrapped = wrapping_int(a.clone(), b.clone(), i, &format!("wrapping_{op}"));
            let opt = Ty::Option(Box::new(Ty::Int(i)));
            let checked = checked_int(cx, a, b, b1, i, &format!("checked_{op}"), &opt, line, out);
            Some(Expr::call(
                Expr::raw("Map"),
                "entry",
                vec![wrapped, Expr::call(checked, "isEmpty", vec![])],
            ))
        }
        "wrapping_add_signed" => Some(arith(recv, "+", b0, i, true)),
        "checked_add_signed" | "saturating_add_signed"
            if i.bits() <= 32 || matches!(i, Int::Usize) =>
        {
            let recv = simple(cx, recv, &Ty::Int(i), line, out);
            let b0 = simple(cx, b0, &Ty::Int(i), line, out);
            let sum = Expr::bin(recv, "+", b0);
            let (zero, max) = (Expr::raw("0"), Expr::raw(int_max(i)));
            if name == "saturating_add_signed" {
                let low = math("max", vec![sum, zero]);
                return Some(match i {
                    Int::Usize => low,
                    _ => math("min", vec![low, max]),
                });
            }
            let mut ok = Expr::bin(sum.clone(), ">=", zero);
            if i != Int::Usize {
                ok = Expr::bin(ok, "&&", Expr::bin(sum.clone(), "<=", max));
            }
            Some(conditional(
                ok,
                opt_of(sum),
                opt_empty(opt_inner(ret).as_ref()),
            ))
        }
        // Only the variants these helpers implement; anything else is reported, not guessed.
        "checked_add" | "checked_sub" | "checked_mul" | "checked_div" | "checked_rem"
        | "checked_neg" | "checked_abs"
            if !(unsigned && name == "checked_neg") =>
        {
            // Operands appear more than once in the overflow tests.
            let recv = simple(cx, recv, &Ty::Int(i), line, out);
            let b0 = simple(cx, b0, &Ty::Int(i), line, out);
            Some(checked_int(cx, recv, b0, b1, i, name, ret, line, out))
        }
        "saturating_add" | "saturating_sub" | "saturating_mul" | "saturating_abs"
        | "saturating_neg" => {
            // Operands appear more than once in the overflow tests.
            let recv = simple(cx, recv, &Ty::Int(i), line, out);
            let b0 = simple(cx, b0, &Ty::Int(i), line, out);
            Some(saturating_int(recv, b0, i, name))
        }
        "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "wrapping_div" | "wrapping_rem"
        | "wrapping_neg" | "wrapping_shl" | "wrapping_shr" | "wrapping_abs" => {
            Some(wrapping_int(recv, b0, i, name))
        }
        _ => int_family(cx, recv, args, i, name, ret, line, out),
    }
}

// Exact integer arithmetic for the rarer methods: the operands' Rust values as BigIntegers, and
// the result checked against, wrapped into or clamped to the type's range.
const INT_HELPERS: &str = include_str!("../../support/helpers/int_helpers.java");

// The width a value of `i` really has here (`usize` lives in a Java int).
// Java's width, unlike `bit_width`: isize/usize are stored as `int`.
fn storage_bits(i: Int) -> u32 {
    match i {
        Int::I8 | Int::U8 => 8,
        Int::I16 | Int::U16 => 16,
        Int::I32 | Int::U32 | Int::Isize | Int::Usize | Int::UsizeWrap => 32,
        _ => 64,
    }
}

#[allow(clippy::too_many_arguments)]
fn int_family(
    cx: &mut Cx,
    recv: Expr,
    args: Vec<Expr>,
    i: Int,
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let bits = storage_bits(i);
    let signed = !i.is_unsigned();
    let t = Ty::Int(i);
    let cast_to = |j: Int, e: String| {
        if j.java() == "long" {
            e
        } else {
            format!("({}) {e}", j.java())
        }
    };
    let cast = |e: String| cast_to(i, e);
    // Pure helpers that don't need the operands lowered first.
    match name {
        "to_le" | "from_le" => return Some(recv),
        "to_be" | "from_be" => {
            return lower_int_method(cx, recv, args, i, "swap_bytes", ret, line, out);
        }
        "format_into" => return Some(Expr::call(Expr::raw("String"), "valueOf", vec![recv])),
        _ => {}
    }
    // Nothing is emitted for a name this doesn't handle: the caller tries trait methods next.
    let single = [
        "ilog",
        "ilog2",
        "ilog10",
        "checked_ilog",
        "checked_ilog2",
        "checked_ilog10",
        "isqrt",
        "checked_isqrt",
        "midpoint",
        "next_multiple_of",
        "checked_next_multiple_of",
        "checked_next_power_of_two",
        "bit_width",
        "leading_ones",
        "trailing_ones",
        "highest_one",
        "lowest_one",
        "isolate_highest_one",
        "isolate_lowest_one",
        "cast_signed",
        "cast_unsigned",
        "carrying_add",
        "borrowing_sub",
        "carrying_mul",
        "carrying_mul_add",
        "checked_signed_diff",
    ];
    let family_ops = [
        "add",
        "sub",
        "mul",
        "div",
        "rem",
        "div_euclid",
        "rem_euclid",
        "neg",
        "abs",
        "pow",
        "shl",
        "shr",
        "add_signed",
        "sub_signed",
        "add_unsigned",
        "sub_unsigned",
    ];
    let family = [
        "checked_",
        "overflowing_",
        "saturating_",
        "strict_",
        "wrapping_",
        "unbounded_",
    ]
    .iter()
    .find_map(|p| {
        name.strip_prefix(p)
            .filter(|o| family_ops.contains(o))
            .map(|o| (p.trim_end_matches('_'), o))
    });
    if !single.contains(&name) && family.is_none() {
        return None;
    }
    cx.import("java.math.BigInteger");
    super::super::fmt::file_helper(cx, INT_HELPERS);
    let a = render(&simple(cx, recv, &t, line, out));
    let args: Vec<String> = args
        .into_iter()
        .map(|e| render(&simple(cx, e, &Ty::Other("?".into()), line, out)))
        .collect();
    let b = args.first().cloned().unwrap_or_else(|| "0".into());
    let val = |e: &str, s: bool| format!("int_val({e}, {bits}, {s})");
    let fits = |r: &str, s: bool| format!("int_fits({r}, {bits}, {s})");
    let wrap = |r: &str, s: bool| format!("int_wrap({r}, {bits}, {s})");
    let empty = |ty: &Ty| render(&opt_empty(Some(ty)));
    let opt_u32 = Ty::Int(Int::U32);
    let ternary = |c: String, y: String, n: String| Expr::raw(format!("({c} ? {y} : {n})"));
    let some = |e: String| format!("Optional.of({e})");
    // These helpers count in ints; a Rust count is a `u32`.
    let some_count = |e: String| format!("Optional.of((long) {e})");
    let local = |cx: &mut Cx, out: &mut Vec<Stmt>, e: String| {
        let r = cx.fresh("r");
        push_raw(out, line, format!("BigInteger {r} = {e};"));
        r
    };
    match name {
        "ilog" | "ilog2" | "ilog10" | "checked_ilog" | "checked_ilog2" | "checked_ilog10" => {
            let base = match name.trim_start_matches("checked_") {
                "ilog2" => "2".to_string(),
                "ilog10" => "10".to_string(),
                _ => b.clone(),
            };
            let v = val(&a, signed);
            let log = format!("int_ilog({v}, {base})");
            return Some(if name.starts_with("checked_") {
                ternary(
                    format!("{v}.signum() <= 0"),
                    empty(&opt_u32),
                    some_count(log),
                )
            } else {
                Expr::raw(log)
            });
        }
        "isqrt" | "checked_isqrt" => {
            let v = val(&a, signed);
            let root = cast(format!("int_isqrt({v}).longValue()"));
            return Some(if name == "isqrt" {
                Expr::raw(root)
            } else {
                ternary(format!("{v}.signum() < 0"), empty(&t), some(root))
            });
        }
        "midpoint" => {
            let sum = format!("{}.add({})", val(&a, signed), val(&b, signed));
            return Some(Expr::raw(cast(format!(
                "{sum}.divide(BigInteger.TWO).longValue()"
            ))));
        }
        "next_multiple_of" | "checked_next_multiple_of" => {
            let r = format!(
                "int_next_multiple({}, {})",
                val(&a, signed),
                val(&b, signed)
            );
            if name == "next_multiple_of" {
                return Some(Expr::raw(cast(wrap(&r, signed))));
            }
            let r = local(cx, out, format!("{b} == 0 ? null : {r}"));
            let ok = format!("{r} != null && {}", fits(&r, signed));
            return Some(ternary(ok, some(cast(wrap(&r, signed))), empty(&t)));
        }
        "checked_next_power_of_two" => {
            let r = local(cx, out, format!("int_next_pow2({})", val(&a, signed)));
            return Some(ternary(
                fits(&r, signed),
                some(cast(wrap(&r, signed))),
                empty(&t),
            ));
        }
        "bit_width" => return Some(Expr::raw(format!("{}.bitLength()", val(&a, false)))),
        "leading_ones" => {
            return Some(Expr::raw(format!(
                "({bits} - {}.bitLength())",
                val(&format!("~{a}"), false)
            )));
        }
        "trailing_ones" => {
            return Some(Expr::raw(format!(
                "Math.min({bits}, Long.numberOfTrailingZeros(~(long) {a}))"
            )));
        }
        "highest_one" | "lowest_one" => {
            let at = if name == "highest_one" {
                format!("{}.bitLength() - 1", val(&a, false))
            } else {
                format!("Long.numberOfTrailingZeros({a})")
            };
            return Some(ternary(
                format!("{a} == 0"),
                empty(&opt_u32),
                some_count(format!("({at})")),
            ));
        }
        "isolate_highest_one" => {
            let top = format!(
                "BigInteger.ONE.shiftLeft({}.bitLength() - 1)",
                val(&a, false)
            );
            return Some(Expr::raw(cast(format!(
                "({a} == 0 ? 0 : {})",
                wrap(&top, signed)
            ))));
        }
        "isolate_lowest_one" => return Some(Expr::raw(cast(format!("({a} & -{a})")))),
        "cast_signed" | "cast_unsigned" => {
            let Ty::Int(to) = ret.strip_refs() else {
                return None;
            };
            let r = format!(
                "int_wrap({}, {bits}, {})",
                val(&a, signed),
                name == "cast_signed"
            );
            return Some(Expr::raw(cast_to(*to, r)));
        }
        // `(low, carry)` / `(low, high)`: the exact sum or product split at the type's width.
        "carrying_add" | "borrowing_sub" | "carrying_mul" | "carrying_mul_add" => {
            let c = args.get(1).cloned().unwrap_or_else(|| "false".into());
            let exact = match name {
                "carrying_add" => format!(
                    "{}.add({}).add(BigInteger.valueOf({c} ? 1 : 0))",
                    val(&a, signed),
                    val(&b, signed)
                ),
                "borrowing_sub" => format!(
                    "{}.subtract({}).subtract(BigInteger.valueOf({c} ? 1 : 0))",
                    val(&a, signed),
                    val(&b, signed)
                ),
                "carrying_mul" => format!(
                    "{}.multiply({}).add({})",
                    val(&a, signed),
                    val(&b, signed),
                    val(&c, signed)
                ),
                _ => {
                    let d = args.get(2).cloned().unwrap_or_else(|| "0".into());
                    format!(
                        "{}.multiply({}).add({}).add({})",
                        val(&a, signed),
                        val(&b, signed),
                        val(&c, signed),
                        val(&d, signed)
                    )
                }
            };
            let r = local(cx, out, exact);
            let second = if name.ends_with("mul") || name.ends_with("mul_add") {
                cast(wrap(&format!("{r}.shiftRight({bits})"), signed))
            } else {
                format!("!{}", fits(&r, signed))
            };
            return Some(super::super::expr::tuple_expr(
                cx,
                ret,
                vec![Expr::raw(cast(wrap(&r, signed))), Expr::raw(second)],
            ));
        }
        "checked_signed_diff" => {
            let Ty::Option(to) = ret.strip_refs() else {
                return None;
            };
            let Ty::Int(to) = to.strip_refs() else {
                return None;
            };
            let r = local(
                cx,
                out,
                format!("{}.subtract({})", val(&a, false), val(&b, false)),
            );
            let v = cast_to(*to, format!("int_wrap({r}, {bits}, true)"));
            return Some(ternary(
                format!("int_fits({r}, {bits}, true)"),
                some(v),
                empty(&Ty::Int(*to)),
            ));
        }
        _ => {}
    }
    let (mode, op) = family?;
    // Shifts: the amount, not the value, can overflow.
    if matches!(op, "shl" | "shr") {
        let wrapped = render(&wrapping_int(
            Expr::raw(a.clone()),
            Expr::raw(b.clone()),
            i,
            &format!("wrapping_{op}"),
        ));
        let over = format!("{b} >= {bits}");
        return Some(match mode {
            "checked" => ternary(over, empty(&t), some(wrapped)),
            "overflowing" => {
                super::super::expr::tuple_expr(cx, ret, vec![Expr::raw(wrapped), Expr::raw(over)])
            }
            "strict" => ternary(
                over,
                "int_panic(\"attempt to shift with overflow\")".into(),
                wrapped,
            ),
            "unbounded" => {
                let fill = if op == "shr" && signed {
                    format!("({a} < 0 ? -1 : 0)")
                } else {
                    "0".into()
                };
                Expr::raw(cast(format!("({over} ? {fill} : {wrapped})")))
            }
            _ => return None,
        });
    }
    let x = val(&a, signed);
    let y = |s: bool| val(&b, s);
    let exact = match op {
        "add" => format!("{x}.add({})", y(signed)),
        "sub" => format!("{x}.subtract({})", y(signed)),
        "mul" => format!("{x}.multiply({})", y(signed)),
        "div" => format!("{x}.divide({})", y(signed)),
        "rem" => format!("{x}.remainder({})", y(signed)),
        "div_euclid" => format!("int_div_euclid({x}, {})", y(signed)),
        "rem_euclid" => format!("{x}.mod({}.abs())", y(signed)),
        "neg" => format!("{x}.negate()"),
        "abs" => format!("{x}.abs()"),
        "pow" => format!("{x}.pow({b})"),
        "add_signed" | "add_unsigned" => format!("{x}.add({})", y(op == "add_signed")),
        "sub_signed" | "sub_unsigned" => format!("{x}.subtract({})", y(op == "sub_signed")),
        _ => return None,
    };
    let divides = matches!(op, "div" | "rem" | "div_euclid" | "rem_euclid");
    let guarded = mode == "checked" && divides;
    let r = local(
        cx,
        out,
        if guarded {
            format!("{b} == 0 ? null : {exact}")
        } else {
            exact
        },
    );
    let value = cast(wrap(&r, signed));
    // `MIN % -1` is 0, yet Rust reports it as overflowing (the division would).
    let in_range = if signed && matches!(op, "rem" | "rem_euclid") {
        format!("!({a} == {} && {b} == -1)", int_min(i))
    } else {
        fits(&r, signed)
    };
    Some(match mode {
        "checked" => {
            let ok = if guarded {
                format!("{r} != null && {in_range}")
            } else {
                in_range
            };
            ternary(ok, some(value), empty(&t))
        }
        "overflowing" => {
            let flag = format!("!({in_range})");
            super::super::expr::tuple_expr(cx, ret, vec![Expr::raw(value), Expr::raw(flag)])
        }
        "saturating" => Expr::raw(cast(format!("int_sat({r}, {bits}, {signed})"))),
        "strict" if signed && matches!(op, "rem" | "rem_euclid") => ternary(
            in_range,
            value,
            "int_panic(\"attempt to calculate the remainder with overflow\")".into(),
        ),
        "strict" => Expr::raw(cast(format!("int_strict({r}, {bits}, {signed})"))),
        "wrapping" => Expr::raw(value),
        _ => return None,
    })
}

fn bit_width(i: Int) -> u32 {
    match i {
        Int::I8 | Int::U8 => 8,
        Int::I16 | Int::U16 => 16,
        Int::I32 | Int::U32 => 32,
        _ => 64,
    }
}

// `u32::from_be_bytes(b)`: the list folded most significant byte first.
pub(super) fn from_bytes(cx: &mut Cx, key: &str, bytes: Expr) -> Option<Expr> {
    let (owner, name) = key.split_once("::")?;
    // A float is the integer of its bits.
    match owner {
        "f64" => {
            let bits = from_bytes(cx, &format!("u64::{name}"), bytes)?;
            return Some(Expr::call(
                Expr::raw("Double"),
                "longBitsToDouble",
                vec![bits],
            ));
        }
        "f32" => {
            let bits = from_bytes(cx, &format!("u32::{name}"), bytes)?;
            return Some(Expr::call(
                Expr::raw("Float"),
                "intBitsToFloat",
                vec![int_cast(bits)],
            ));
        }
        _ => {}
    }
    let i = Int::from_name(owner)?;
    // The supported targets are little-endian.
    let src = if name == "from_le_bytes" || name == "from_ne_bytes" {
        Expr::call(bytes, "reversed", vec![])
    } else {
        bytes
    };
    let (map, unit) = if i.is_long() {
        ("mapToLong", "0L")
    } else {
        ("mapToInt", "0")
    };
    lambda_params!(cx; a, b);
    let folded = Expr::raw(format!(
        "{}.stream().{map}({b} -> {b}).reduce({unit}, ({a}, {b}) -> {a} << 8 | {b})",
        render(&src)
    ));
    Some(narrow(folded, i))
}

// Java's bit helpers always work on 32/64 bits; mask narrow values and their sign bits away.
fn mask_width(i: Int, v: Expr) -> Expr {
    match i {
        Int::I8 => masked(v, "0xFF", 8),
        Int::I16 => masked(v, "0xFFFF", 16),
        _ => v,
    }
}

fn mask_for(i: Int) -> &'static str {
    match i {
        Int::I8 | Int::U8 => "0xFF",
        _ => "0xFFFF",
    }
}

fn compare_int(a: Expr, b: Expr, i: Int) -> Expr {
    unsigned_compare(i, a, b)
}

pub(super) fn min_max(
    cx: &mut Cx,
    a: Expr,
    b: Expr,
    i: Int,
    max: bool,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    if i.wraps() && !(never_negative(&a) && never_negative(&b)) {
        let (a, b) = (
            simple(cx, a, &Ty::Int(i), line, out),
            simple(cx, b, &Ty::Int(i), line, out),
        );
        let cond = Expr::bin(
            unsigned_compare(i, a.clone(), b.clone()),
            if max { ">=" } else { "<=" },
            Expr::raw("0"),
        );
        return narrow(conditional(cond, a, b), i);
    }
    narrow(
        Expr::call(
            Expr::raw("Math"),
            if max { "max" } else { "min" },
            vec![a, b],
        ),
        i,
    )
}

// `x.clamp(lo, hi)` is `lo.max(hi.min(x))`.
fn clamp(
    cx: &mut Cx,
    recv: Expr,
    lo: Expr,
    hi: Expr,
    i: Int,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    if i.wraps() {
        let (lo, hi) = (
            simple(cx, lo, &Ty::Int(i), line, out),
            simple(cx, hi, &Ty::Int(i), line, out),
        );
        let x = simple(cx, recv, &Ty::Int(i), line, out);
        let upper = conditional(
            Expr::bin(
                unsigned_compare(i, x.clone(), hi.clone()),
                "<=",
                Expr::raw("0"),
            ),
            x,
            hi,
        );
        let upper = simple(cx, upper, &Ty::Int(i), line, out);
        let lower = conditional(
            Expr::bin(
                unsigned_compare(i, upper.clone(), lo.clone()),
                ">=",
                Expr::raw("0"),
            ),
            upper,
            lo,
        );
        return narrow(lower, i);
    }
    let math = |f: &str, a: Vec<Expr>| Expr::call(Expr::raw("Math"), f, a);
    if !i.is_long() {
        // Java 21's clamp also evaluates the receiver first, like Rust.
        return narrow(math("clamp", vec![recv, lo, hi]), i);
    }
    narrow(math("max", vec![lo, math("min", vec![hi, recv])]), i)
}

// `/` and `%` for unsigned types: a `u64` is its bit pattern in a Java long.
fn unsigned_div_rem(i: Int, a: Expr, b: Expr, rem: bool) -> Expr {
    if !i.wraps() || never_negative(&a) && never_negative(&b) {
        return Expr::bin(a, if rem { "%" } else { "/" }, b);
    }
    // `n % 8` is `n & 7`, `n / 8` is `n >>> 3`, whatever the top bit.
    if let Some(d) = literal_value(&b).filter(|d| *d > 0 && *d & (*d - 1) == 0 && i.is_long()) {
        return if rem {
            Expr::bin(a, "&", Expr::raw(format!("{}L", d - 1)))
        } else {
            Expr::bin(a, ">>>", Expr::raw(d.trailing_zeros().to_string()))
        };
    }
    let f = if rem {
        "remainderUnsigned"
    } else {
        "divideUnsigned"
    };
    let v = Expr::call(Expr::raw("Long"), f, vec![a, b]);
    if i.is_long() { v } else { int_cast(v) }
}

// Rotation is defined on the type's own width; Java's rotates use the Java width.
fn rotate(
    cx: &mut Cx,
    recv: Expr,
    b: Expr,
    i: Int,
    width: u32,
    left: bool,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    if i != Int::U32 && (width == 32 || width == 64) {
        let cls = if width == 64 { "Long" } else { "Integer" };
        let f = if left { "rotateLeft" } else { "rotateRight" };
        return Expr::call(Expr::raw(cls), f, vec![recv, b]);
    }
    let v = simple(cx, recv, &Ty::Int(i), line, out);
    let k = simple(cx, b, &Ty::Int(Int::I32), line, out);
    // `h.rotate_left(5)`: `(h << 5 | h >>> 27) & 0xFFFFFFFFL`.
    if i.is_unsigned() {
        let (k, rest) = match literal_int(&k) {
            Some(n) if 0 <= n && n < width as i128 => (
                Expr::raw(n.to_string()),
                Expr::raw((width as i128 - n).to_string()),
            ),
            _ => {
                let k = Expr::bin(k, "&", Expr::raw((width - 1).to_string()));
                (k.clone(), Expr::bin(Expr::raw(width.to_string()), "-", k))
            }
        };
        let (l, r) = if left { (k, rest) } else { (rest, k) };
        return fit(
            Expr::bin(Expr::bin(v.clone(), "<<", l), "|", Expr::bin(v, ">>>", r)),
            i,
        );
    }
    let mask = mask_for(i);
    let shift = width - 1;
    let vr = render(&v);
    let kr = render(&k);
    let rotated = if left {
        format!(
            "(({vr} & {mask}) << ({kr} & {shift}) | ({vr} & {mask}) >>> ({width} - ({kr} & {shift})))"
        )
    } else {
        format!(
            "(({vr} & {mask}) >>> ({kr} & {shift}) | ({vr} & {mask}) << ({width} - ({kr} & {shift})))"
        )
    };
    narrow(Expr::raw(format!("({rotated} & {mask})")), i)
}

pub(super) fn checked_int(
    cx: &mut Cx,
    recv: Expr,
    b0: Expr,
    _b1: Expr,
    i: Int,
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    let inner = opt_inner(ret);
    let empty = opt_empty(inner.as_ref());
    let yes = |v: Expr| opt_of(narrow(v, i));
    let uint = i.is_unsigned();
    let try_opt = |cx: &mut Cx, out: &mut Vec<Stmt>, v: Expr, exc: &str| {
        let ty = format!(
            "Optional<{}>",
            inner
                .as_ref()
                .map(|t| t.boxed())
                .unwrap_or_else(|| "Integer".into())
        );
        let n = cx.fresh("chk");
        let ex = cx.fresh("ex");
        push_raw(
            out,
            line,
            format!(
                "{ty} {n}; try {{ {n} = Optional.of({}); }} catch ({exc} {ex}) {{ {n} = Optional.empty(); }}",
                render(&v)
            ),
        );
        Expr::name(n)
    };
    // Up to 32 bits the exact result fits Java's type, so it only needs a range test.
    let small = |op: &'static str| {
        let l = match i {
            // `65535 * 65535` is past an int.
            Int::U16 | Int::Usize if op == "*" => Expr::Cast("long".into(), Box::new(recv.clone())),
            Int::Usize if op == "+" => Expr::Cast("long".into(), Box::new(recv.clone())),
            _ => recv.clone(),
        };
        let v = Expr::bin(l, op, b0.clone());
        let max = Expr::raw(int_max(i));
        let ok = match i {
            _ if op == "-" => Expr::bin(recv.clone(), ">=", b0.clone()),
            // The product may pass `i64::MAX`, but not 64 bits.
            Int::U32 if op == "*" => {
                let cmp = Expr::call(Expr::raw("Long"), "compareUnsigned", vec![v.clone(), max]);
                Expr::bin(cmp, "<=", Expr::raw("0"))
            }
            _ => Expr::bin(v.clone(), "<=", max),
        };
        let v = if matches!(i, Int::U16 | Int::Usize) && op != "-" {
            Expr::bin(recv.clone(), op, b0.clone())
        } else {
            v
        };
        conditional(ok, opt_of(v), empty.clone())
    };
    let signed = |op: &'static str| {
        let (lo, hi) = int_bounds(i);
        range_checked(
            recv.clone(),
            b0.clone(),
            op,
            lo as i64,
            hi as i64,
            inner.as_ref(),
        )
    };
    match name {
        "checked_add" | "checked_sub" | "checked_mul"
            if matches!(i, Int::U8 | Int::U16 | Int::U32 | Int::Usize) =>
        {
            small(match name {
                "checked_add" => "+",
                "checked_sub" => "-",
                _ => "*",
            })
        }
        "checked_add" | "checked_sub" | "checked_mul" if matches!(i, Int::I8 | Int::I16) => {
            signed(match name {
                "checked_add" => "+",
                "checked_sub" => "-",
                _ => "*",
            })
        }
        "checked_add" => match i {
            // Unsigned overflow wraps the sum below either operand.
            _ if i.wraps() => conditional(
                Expr::bin(
                    unsigned_compare(i, Expr::bin(recv.clone(), "+", b0.clone()), recv.clone()),
                    ">=",
                    Expr::raw("0"),
                ),
                yes(Expr::bin(recv, "+", b0)),
                empty,
            ),
            _ => try_opt(
                cx,
                out,
                Expr::call(Expr::raw("Math"), "addExact", vec![recv, b0]),
                "ArithmeticException",
            ),
        },
        "checked_sub" => match i {
            _ if i.wraps() => conditional(
                Expr::bin(
                    unsigned_compare(i, recv.clone(), b0.clone()),
                    ">=",
                    Expr::raw("0"),
                ),
                yes(Expr::bin(recv, "-", b0)),
                empty,
            ),
            _ => try_opt(
                cx,
                out,
                Expr::call(Expr::raw("Math"), "subtractExact", vec![recv, b0]),
                "ArithmeticException",
            ),
        },
        "checked_mul" => match i {
            // The unsigned product fits when its high 64 bits are zero.
            _ if i.wraps() => conditional(
                Expr::bin(
                    Expr::call(
                        Expr::raw("Math"),
                        "unsignedMultiplyHigh",
                        vec![recv.clone(), b0.clone()],
                    ),
                    "==",
                    Expr::raw("0"),
                ),
                yes(Expr::bin(recv, "*", b0)),
                empty,
            ),
            _ => try_opt(
                cx,
                out,
                Expr::call(Expr::raw("Math"), "multiplyExact", vec![recv, b0]),
                "ArithmeticException",
            ),
        },
        "checked_div" | "checked_rem" => {
            let minv = int_min(i);
            let cond = if uint {
                Expr::bin(b0.clone(), "!=", Expr::raw("0"))
            } else {
                Expr::bin(
                    Expr::bin(b0.clone(), "!=", Expr::raw("0")),
                    "&&",
                    Expr::Unary(
                        "!",
                        Box::new(Expr::bin(
                            Expr::bin(recv.clone(), "==", Expr::raw(minv)),
                            "&&",
                            Expr::bin(b0.clone(), "==", Expr::raw("-1")),
                        )),
                    ),
                )
            };
            let value = unsigned_div_rem(i, recv, b0, name == "checked_rem");
            conditional(cond, yes(value), empty)
        }
        "checked_neg" => {
            let minv = int_min(i);
            conditional(
                Expr::bin(recv.clone(), "==", Expr::raw(minv)),
                empty,
                yes(Expr::Unary("-", Box::new(recv))),
            )
        }
        "checked_abs" => {
            let minv = int_min(i);
            conditional(
                Expr::bin(recv.clone(), "==", Expr::raw(minv)),
                empty,
                yes(Expr::call(Expr::raw("Math"), "abs", vec![recv])),
            )
        }
        _ => Expr::raw("null"),
    }
}

fn int_cast(v: Expr) -> Expr {
    Expr::Cast("int".into(), Box::new(v))
}

pub(super) fn conditional(cond: Expr, a: Expr, b: Expr) -> Expr {
    Expr::Ternary(Box::new(cond), Box::new(a), Box::new(b))
}

pub(super) fn range_checked(
    recv: Expr,
    b: Expr,
    op: &'static str,
    lo: i64,
    hi: i64,
    inner: Option<&Ty>,
) -> Expr {
    let val = Expr::bin(recv, op, b);
    let cond = Expr::bin(
        Expr::bin(val.clone(), ">=", Expr::raw(lo.to_string())),
        "&&",
        Expr::bin(val.clone(), "<=", Expr::raw(hi.to_string())),
    );
    Expr::Ternary(
        Box::new(cond),
        Box::new(opt_of(val)),
        Box::new(opt_empty(inner)),
    )
}

pub(super) fn int_min(i: Int) -> &'static str {
    match i {
        Int::I8 => "-128",
        Int::I16 => "-32768",
        Int::I64 | Int::I128 => "Long.MIN_VALUE",
        _ => "Integer.MIN_VALUE",
    }
}

pub(super) fn saturating_int(recv: Expr, b: Expr, i: Int, name: &str) -> Expr {
    let math = |f: &str, a: Vec<Expr>| Expr::call(Expr::raw("Math"), f, a);
    let long = |v: Expr| Expr::Cast("long".into(), Box::new(v));
    let (min, max) = (Expr::raw(int_min(i)), Expr::raw(int_max(i)));
    let op = match name {
        "saturating_add" => "+",
        "saturating_sub" => "-",
        "saturating_mul" => "*",
        _ => {
            let v = if name == "saturating_abs" {
                math("abs", vec![recv.clone()])
            } else {
                Expr::Unary("-", Box::new(recv.clone()))
            };
            return conditional(Expr::bin(recv, "==", min), max, v);
        }
    };
    match i {
        Int::U8 | Int::U16 | Int::U32 if op == "-" => {
            math("max", vec![Expr::bin(recv, op, b), Expr::raw("0")])
        }
        // The product may pass `i64::MAX`, but not 64 bits.
        Int::U32 if op == "*" => {
            let v = Expr::bin(recv, op, b);
            let cmp = Expr::call(
                Expr::raw("Long"),
                "compareUnsigned",
                vec![v.clone(), max.clone()],
            );
            conditional(Expr::bin(cmp, "<=", Expr::raw("0")), v, max)
        }
        Int::U16 if op == "*" => int_cast(math("min", vec![Expr::bin(long(recv), op, b), max])),
        Int::U8 | Int::U16 | Int::U32 => math("min", vec![Expr::bin(recv, op, b), max]),
        Int::I8 | Int::I16 => math("clamp", vec![Expr::bin(recv, op, b), min, max]),
        Int::I32 | Int::Isize => math("clamp", vec![Expr::bin(long(recv), op, b), min, max]),
        Int::Usize if op == "-" => math("max", vec![Expr::bin(recv, op, b), Expr::raw("0")]),
        Int::UsizeWrap if op == "+" => {
            let v = Expr::bin(recv.clone(), op, b);
            let over = unsigned_compare(i, v.clone(), recv);
            conditional(Expr::bin(over, "<", Expr::raw("0")), max, v)
        }
        Int::UsizeWrap if op == "-" => {
            let more = unsigned_compare(i, recv.clone(), b.clone());
            conditional(
                Expr::bin(more, ">", Expr::raw("0")),
                Expr::bin(recv, op, b),
                Expr::raw("0"),
            )
        }
        Int::Usize => int_cast(math("min", vec![Expr::bin(long(recv), op, b), max])),
        _ => saturating_wide(recv, b, i, &name["saturating_".len()..]),
    }
}

pub(super) fn int_max(i: Int) -> &'static str {
    match i {
        Int::I8 => "127",
        Int::I16 => "32767",
        Int::I32 | Int::Isize => "Integer.MAX_VALUE",
        Int::I64 | Int::I128 | Int::Usize64 => "Long.MAX_VALUE",
        Int::U8 => "255",
        Int::U16 => "65535",
        Int::U32 => "4294967295L",
        Int::Usize => "Integer.MAX_VALUE",
        Int::U64 | Int::U128 => "-1L",
        Int::UsizeWrap => "-1",
    }
}

pub(super) fn wrapping_int(recv: Expr, b: Expr, i: Int, name: &str) -> Expr {
    match name {
        "wrapping_add" => arith(recv, "+", b, i, true),
        "wrapping_sub" => arith(recv, "-", b, i, true),
        "wrapping_mul" => arith(recv, "*", b, i, true),
        // Only `MIN / -1` leaves the range.
        "wrapping_div" if i.is_unsigned() => unsigned_div_rem(i, recv, b, false),
        "wrapping_div" => fit(Expr::bin(recv, "/", b), i),
        "wrapping_rem" => unsigned_div_rem(i, recv, b, true),
        "wrapping_neg" => fit(Expr::Unary("-", Box::new(recv)), i),
        // Rust masks the amount to the type's width; Java masks to 31 / 63.
        "wrapping_shl" | "wrapping_shr" => {
            let width = storage_bits(i);
            let b = match literal_int(&b) {
                Some(n) if n >= 0 && n < width as i128 => b,
                _ => Expr::bin(b, "&", Expr::raw((width - 1).to_string())),
            };
            match name {
                "wrapping_shl" => arith(recv, "<<", b, i, true),
                _ if i.is_unsigned() => Expr::bin(recv, ">>>", b),
                _ => Expr::bin(recv, ">>", b),
            }
        }
        "wrapping_abs" => fit(Expr::call(Expr::raw("Math"), "abs", vec![recv]), i),
        _ => recv,
    }
}

// ---- floats ----------------------------------------------------------------------------------

const FLOAT_MIN_MAX: &str = include_str!("../../support/helpers/float_min_max.java");

// Float operations Java's Math lacks, following Rust's definitions (f32 goes through double).
const FLOAT_HELPERS: &str = include_str!("../../support/helpers/float_helpers.java");

pub(super) fn lower_float_method(
    cx: &mut Cx,
    recv: Expr,
    args: Vec<Expr>,
    f32: bool,
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let _ = ret;
    let cls = if f32 { "Float" } else { "Double" };
    let fty = if f32 { Ty::F32 } else { Ty::F64 };
    let math = |f: &str, a: Vec<Expr>| Expr::call(Expr::raw("Math"), f, a);
    let cast = |v: Expr| {
        if f32 {
            Expr::Cast("float".into(), Box::new(v))
        } else {
            v
        }
    };
    let b0 = args.first().cloned().unwrap_or_else(|| Expr::raw("0.0"));
    let b1 = args.get(1).cloned().unwrap_or_else(|| Expr::raw("0.0"));
    let one = if f32 { "1.0f" } else { "1.0" };
    let helper = |cx: &mut Cx| crate::lower::fmt::file_helper(cx, FLOAT_HELPERS);
    Some(match name {
        "abs" => math("abs", vec![recv]),
        // Rust's min / max ignore a NaN operand; Java's return it. Simple mode and two literals
        // keep `Math`.
        "min" | "max" => {
            let literal = |e: &Expr| matches!(e, Expr::Raw(r) if r.parse::<f64>().is_ok());
            if crate::mode::simple() || (literal(&recv) && literal(&b0)) {
                math(name, vec![recv, b0])
            } else {
                crate::lower::fmt::file_helper(cx, FLOAT_MIN_MAX);
                Expr::static_call(format!("f{name}"), vec![recv, b0])
            }
        }
        // `0.0.signum()` is 1.0 in Rust (only NaN has no sign).
        "signum" => {
            let a = render(&simple(cx, recv, &fty, line, out));
            Expr::raw(format!(
                "({cls}.isNaN({a}) ? {a} : Math.copySign({one}, {a}))"
            ))
        }
        "mul_add" => math("fma", vec![recv, b0, b1]),
        "rem_euclid" | "div_euclid" => {
            helper(cx);
            let call = Expr::static_call(format!("float_{name}"), vec![recv, b0]);
            cast(call)
        }
        "sinh" | "cosh" | "tanh" | "cbrt" => cast(math(name, vec![recv])),
        "exp_m1" => cast(math("expm1", vec![recv])),
        "ln_1p" => cast(math("log1p", vec![recv])),
        "exp2" => cast(math("pow", vec![Expr::raw("2.0"), recv])),
        "asinh" | "acosh" | "atanh" | "log2" => {
            helper(cx);
            cast(Expr::static_call(format!("float_{name}"), vec![recv]))
        }
        // Rust's `log(b)` is `ln() / b.ln()`.
        "log" => cast(Expr::bin(
            math("log", vec![recv]),
            "/",
            math("log", vec![b0]),
        )),
        "recip" => Expr::bin(Expr::raw(one), "/", recv),
        "round_ties_even" => cast(math("rint", vec![recv])),
        "next_up" => math("nextUp", vec![recv]),
        "next_down" => math("nextDown", vec![recv]),
        "is_sign_negative" | "is_sign_positive" => {
            let bits = if f32 {
                "Float.floatToRawIntBits"
            } else {
                "Double.doubleToRawLongBits"
            };
            let op = if name == "is_sign_negative" {
                "<"
            } else {
                ">="
            };
            Expr::raw(format!("({bits}({}) {op} 0)", render(&recv)))
        }
        "is_normal" | "is_subnormal" => {
            let a = render(&simple(cx, recv, &fty, line, out));
            Expr::raw(if name == "is_normal" {
                format!("({a} != 0 && {cls}.isFinite({a}) && Math.abs({a}) >= {cls}.MIN_NORMAL)")
            } else {
                format!("({a} != 0 && Math.abs({a}) < {cls}.MIN_NORMAL)")
            })
        }
        "classify" => {
            helper(cx);
            Expr::static_call(
                "float_classify",
                vec![recv, Expr::raw(format!("{cls}.MIN_NORMAL"))],
            )
        }
        "midpoint" if f32 => Expr::raw(format!(
            "(float) (((double) {} + {}) / 2)",
            render(&recv),
            render(&b0)
        )),
        "midpoint" => {
            helper(cx);
            Expr::static_call("float_midpoint", vec![recv, b0])
        }
        "sin_cos" => {
            let a = simple(cx, recv, &fty, line, out);
            let (s, c) = (
                cast(math("sin", vec![a.clone()])),
                cast(math("cos", vec![a])),
            );
            super::super::expr::tuple_expr(cx, ret, vec![s, c])
        }
        // The sign bit makes Java's int negative, where Rust has a large `u32`.
        "to_bits" if f32 => fit(
            Expr::call(Expr::raw(cls), "floatToRawIntBits", vec![recv]),
            Int::U32,
        ),
        "to_bits" => Expr::call(Expr::raw(cls), "doubleToRawLongBits", vec![recv]),
        "to_be_bytes" | "to_le_bytes" | "to_ne_bytes" => {
            let bits = Expr::call(
                Expr::raw(cls),
                if f32 {
                    "floatToRawIntBits"
                } else {
                    "doubleToRawLongBits"
                },
                vec![recv],
            );
            let i = if f32 { Int::U32 } else { Int::U64 };
            return lower_int_method(cx, bits, vec![], i, name, ret, line, out);
        }
        "algebraic_add" => Expr::bin(recv, "+", b0),
        "algebraic_sub" => Expr::bin(recv, "-", b0),
        "algebraic_mul" => Expr::bin(recv, "*", b0),
        "algebraic_div" => Expr::bin(recv, "/", b0),
        "algebraic_rem" => Expr::bin(recv, "%", b0),
        "sqrt" => cast(math("sqrt", vec![recv])),
        "floor" => cast(math("floor", vec![recv])),
        "ceil" => cast(math("ceil", vec![recv])),
        "trunc" => cast(Expr::Ternary(
            Box::new(Expr::bin(recv.clone(), "<", Expr::raw("0"))),
            Box::new(math("ceil", vec![recv.clone()])),
            Box::new(math("floor", vec![recv])),
        )),
        // Java's `%` keeps the dividend's sign, like `x - x.trunc()`.
        "fract" => Expr::bin(recv, "%", Expr::raw(if f32 { "1.0f" } else { "1.0" })),
        "round" => {
            let s = simple(cx, recv, &fty, line, out);
            let r = render(&s);
            cast(Expr::raw(format!(
                "Math.copySign(Math.floor(Math.abs({r}) + 0.5), {r})"
            )))
        }
        "powi" | "powf" => cast(math("pow", vec![recv, b0])),
        "is_nan" => Expr::call(Expr::raw(cls), "isNaN", vec![recv]),
        "is_infinite" => Expr::call(Expr::raw(cls), "isInfinite", vec![recv]),
        "is_finite" => Expr::call(Expr::raw(cls), "isFinite", vec![recv]),
        "copysign" => cast(math("copySign", vec![recv, b0])),
        "to_degrees" => cast(math("toDegrees", vec![recv])),
        "to_radians" => cast(math("toRadians", vec![recv])),
        "ln" => cast(math("log", vec![recv])),
        "log10" => cast(math("log10", vec![recv])),
        "exp" => cast(math("exp", vec![recv])),
        "sin" => cast(math("sin", vec![recv])),
        "cos" => cast(math("cos", vec![recv])),
        "tan" => cast(math("tan", vec![recv])),
        "asin" => cast(math("asin", vec![recv])),
        "acos" => cast(math("acos", vec![recv])),
        "atan" => cast(math("atan", vec![recv])),
        "atan2" => cast(math("atan2", vec![recv, b0])),
        "hypot" => cast(math("hypot", vec![recv, b0])),
        "clamp" => cast(math("clamp", vec![recv, b0, b1])),
        "cmp" | "total_cmp" => Expr::call(Expr::raw(cls), "compare", vec![recv, b0]),
        // Simple mode: a ternary that `unwrap()` can drop down to the `compare`.
        "partial_cmp" if crate::mode::simple() => {
            let a = simple(cx, recv, &fty, line, out);
            let b = simple(cx, b0, &fty, line, out);
            let nan = |v: &Expr| Expr::call(Expr::raw(cls), "isNaN", vec![v.clone()]);
            conditional(
                Expr::bin(nan(&a), "||", nan(&b)),
                Expr::raw("Optional.<Integer>empty()"),
                opt_of(Expr::call(Expr::raw(cls), "compare", vec![a, b])),
            )
        }
        "partial_cmp" => {
            let a = simple(cx, recv, &fty, line, out);
            let b = simple(cx, b0, &fty, line, out);
            let (ar, br) = (render(&a), render(&b));
            // Rust returns None when either side is NaN; Java's compare has a total order.
            Expr::raw(format!(
                "({cls}.isNaN({ar}) || {cls}.isNaN({br}) ? Optional.<Integer>empty() : Optional.of({cls}.compare({ar}, {br})))"
            ))
        }
        "to_string" => crate::lower::fmt::display_float(cx, recv, fty == Ty::F32),
        "clone" | "to_owned" => recv,
        _ => return None,
    })
}

// ---- Ordering ----
pub(super) fn lower_ordering_method(
    cx: &mut Cx,
    recv: Expr,
    args: Vec<Expr>,
    name: &str,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let arg0 = args.first().cloned().unwrap_or_else(|| Expr::raw("0"));
    // `then*` reads the receiver twice; hoist anything with side effects.
    let mut once = |recv: Expr| -> Expr {
        if matches!(recv, Expr::Raw(_) | Expr::Name(_)) {
            return recv;
        }
        let tmp = cx.fresh("ord");
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: "int".into(),
                name: tmp.clone(),
                init: Some(recv),
            },
        ));
        Expr::name(tmp)
    };
    let zero_check = |v: &Expr| Expr::bin(v.clone(), "!=", Expr::raw("0"));
    Some(match name {
        // `a.then(b)` / `a.then_with(|| b)`: keep `a` unless it is Equal.
        "then" => {
            let v = once(recv);
            Expr::Ternary(Box::new(zero_check(&v)), Box::new(v), Box::new(arg0))
        }
        "then_with" => {
            let v = once(recv);
            let f = Expr::call(
                Expr::Cast("Supplier<Integer>".into(), Box::new(arg0)),
                "get",
                vec![],
            );
            Expr::Ternary(Box::new(zero_check(&v)), Box::new(v), Box::new(f))
        }
        "is_lt" => Expr::bin(recv, "<", Expr::raw("0")),
        "is_le" => Expr::bin(recv, "<=", Expr::raw("0")),
        "is_gt" => Expr::bin(recv, ">", Expr::raw("0")),
        "is_ge" => Expr::bin(recv, ">=", Expr::raw("0")),
        "is_eq" => Expr::bin(recv, "==", Expr::raw("0")),
        "is_ne" => Expr::bin(recv, "!=", Expr::raw("0")),
        "reverse" => Expr::Unary("-", Box::new(recv)),
        "to_string" => Expr::call(Expr::raw("String"), "valueOf", vec![recv]),
        "clone" => recv,
        _ => return None,
    })
}

fn literal_int(e: &Expr) -> Option<i128> {
    match e {
        Expr::Raw(s) => s.trim_end_matches(['L', 'l']).replace('_', "").parse().ok(),
        _ => None,
    }
}

// `10i64.pow(12)`: the wrapped constant itself.
fn fold_pow(a: i128, e: u32, i: Int) -> String {
    let mut r: u128 = 1;
    for _ in 0..e {
        r = r.wrapping_mul(a as u128);
    }
    // Java holds the value itself, except for a `u64`, which is two's complement.
    let width = storage_bits(i);
    let bits = (r & ((1u128 << width) - 1)) as i128;
    let own = i.is_unsigned() && width <= 32 && i != Int::Usize;
    let v = if !own && bits >= 1i128 << (width - 1) {
        bits - (1i128 << width)
    } else {
        bits
    };
    if i.is_long() {
        format!("{v}L")
    } else {
        v.to_string()
    }
}

// `BigInteger.valueOf(a).pow(e).longValue()`: the low bits are exactly Rust's wrapping result.
fn big_pow(cx: &mut Cx, a: Expr, e: Expr, long: bool) -> Expr {
    cx.import("java.math.BigInteger");
    let big = Expr::call(Expr::raw("BigInteger"), "valueOf", vec![a]);
    Expr::call(
        Expr::call(big, "pow", vec![e]),
        if long { "longValue" } else { "intValue" },
        vec![],
    )
}

// 64-bit saturation from the wrapped result's overflow bits.
fn saturating_wide(a: Expr, b: Expr, i: Int, op: &str) -> Expr {
    let (sa, sb) = (render(&a), render(&b));
    let text = match (op, i.is_unsigned()) {
        ("add", false) => format!(
            "(({sa} ^ ({sa} + {sb})) & ({sb} ^ ({sa} + {sb}))) < 0 ? ({sa} < 0 ? Long.MIN_VALUE : Long.MAX_VALUE) : {sa} + {sb}"
        ),
        ("sub", false) => format!(
            "(({sa} ^ {sb}) & ({sa} ^ ({sa} - {sb}))) < 0 ? ({sa} < 0 ? Long.MIN_VALUE : Long.MAX_VALUE) : {sa} - {sb}"
        ),
        ("mul", false) => format!(
            "Math.multiplyHigh({sa}, {sb}) != (({sa} * {sb}) >> 63) ? (({sa} ^ {sb}) < 0 ? Long.MIN_VALUE : Long.MAX_VALUE) : {sa} * {sb}"
        ),
        ("add", true) => format!("Long.compareUnsigned({sa} + {sb}, {sa}) < 0 ? -1L : {sa} + {sb}"),
        ("sub", true) => format!("Long.compareUnsigned({sa}, {sb}) < 0 ? 0L : {sa} - {sb}"),
        _ => format!("Math.unsignedMultiplyHigh({sa}, {sb}) != 0 ? -1L : {sa} * {sb}"),
    };
    Expr::raw(format!("({text})"))
}
