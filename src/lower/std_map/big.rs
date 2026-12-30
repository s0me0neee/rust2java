// `i128` / `u128` as `java.math.BigInteger`: literals, operators, casts, methods.

use super::*;

const BIG_HELPERS: &str = include_str!("../../support/helpers/big_helpers.java");

pub(crate) fn helpers(cx: &mut Cx) {
    cx.import("java.math.BigInteger");
    cx.import("java.math.BigDecimal");
    super::super::fmt::file_helper(cx, BIG_HELPERS);
}

fn signed(i: Int) -> &'static str {
    if i.is_unsigned() { "false" } else { "true" }
}

// A literal's digits (any Rust radix prefix, `_` separators, optional leading `-`).
pub(crate) fn lit(body: &str) -> Option<Expr> {
    let (neg, body) = match body.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, body),
    };
    let clean: String = body.chars().filter(|c| *c != '_').collect();
    let (digits, radix) = match clean.get(..2) {
        Some("0x") => (&clean[2..], 16),
        Some("0o") => (&clean[2..], 8),
        Some("0b") => (&clean[2..], 2),
        _ => (clean.as_str(), 10),
    };
    let v = u128::from_str_radix(digits, radix).ok()?;
    let named = match (neg, v) {
        (false, 0) => Some("ZERO"),
        (false, 1) => Some("ONE"),
        (false, 2) => Some("TWO"),
        (false, 10) => Some("TEN"),
        _ => None,
    };
    if let Some(n) = named {
        return Some(Expr::raw(format!("BigInteger.{n}")));
    }
    let sign = if neg { "-" } else { "" };
    Some(if v <= i64::MAX as u128 {
        let suffix = if v > i32::MAX as u128 { "L" } else { "" };
        Expr::raw(format!("BigInteger.valueOf({sign}{v}{suffix})"))
    } else {
        Expr::raw(format!("new BigInteger(\"{sign}{v}\")"))
    })
}

// A `long` for a Java API taking one (`Duration.ofNanos`): a literal stays a literal.
pub(crate) fn to_long(v: Expr) -> Expr {
    if let Expr::Call {
        recv: Some(r),
        name,
        args,
    } = &v
        && matches!(&**r, Expr::Raw(c) if c == "BigInteger")
        && name == "valueOf"
        && let [Expr::Raw(n)] = args.as_slice()
    {
        let n = n.trim_end_matches('L');
        return Expr::raw(format!("{n}L"));
    }
    Expr::call(v, "longValue", vec![])
}

pub(crate) fn of_long(v: Expr) -> Expr {
    Expr::call(Expr::raw("BigInteger"), "valueOf", vec![v])
}

// Back into 128 bits where Rust's release build wraps; simple mode keeps the plain value.
pub(crate) fn wrap(cx: &mut Cx, i: Int, v: Expr) -> Expr {
    if crate::mode::simple() {
        v
    } else {
        wrap_always(cx, i, v)
    }
}

// `wrapping_*` and `as` casts wrap in either mode.
pub(crate) fn wrap_always(cx: &mut Cx, i: Int, v: Expr) -> Expr {
    helpers(cx);
    Expr::static_call(if i.is_unsigned() { "u128" } else { "i128" }, vec![v])
}

fn method_of(a: ast::ArithOp) -> &'static str {
    match a {
        ast::ArithOp::Add => "add",
        ast::ArithOp::Sub => "subtract",
        ast::ArithOp::Mul => "multiply",
        ast::ArithOp::Div => "divide",
        ast::ArithOp::Rem => "remainder",
        ast::ArithOp::Shl => "shiftLeft",
        ast::ArithOp::Shr => "shiftRight",
        ast::ArithOp::BitAnd => "and",
        ast::ArithOp::BitOr => "or",
        ast::ArithOp::BitXor => "xor",
    }
}

// The unwrapped result of `l op r`; shifts take a Java `int` count.
fn raw_op(a: ast::ArithOp, l: Expr, r: Expr, rt: &Ty) -> Expr {
    let r = match (a, rt.strip_refs()) {
        (ast::ArithOp::Shl | ast::ArithOp::Shr, Ty::Big(_)) => Expr::call(r, "intValue", vec![]),
        _ => r,
    };
    Expr::call(l, method_of(a), vec![r])
}

// Only these can leave the 128-bit range (`MIN / -1` too, for signed values).
fn can_overflow(a: ast::ArithOp, i: Int) -> bool {
    matches!(
        a,
        ast::ArithOp::Add | ast::ArithOp::Sub | ast::ArithOp::Mul | ast::ArithOp::Shl
    ) || (a == ast::ArithOp::Div && !i.is_unsigned())
}

pub(crate) fn arith(cx: &mut Cx, a: ast::ArithOp, i: Int, l: Expr, r: Expr, rt: &Ty) -> Expr {
    let shift = matches!(a, ast::ArithOp::Shl | ast::ArithOp::Shr);
    let r = match rt.strip_refs() {
        Ty::Int(n) if shift && n.is_long() => num::as_int(cx, r),
        _ => r,
    };
    let v = raw_op(a, l, r, rt);
    // `<<` drops bits by design.
    if a == ast::ArithOp::Shl {
        wrap_always(cx, i, v)
    } else if can_overflow(a, i) {
        wrap(cx, i, v)
    } else {
        v
    }
}

pub(crate) fn compare(l: Expr, sym: &'static str, r: Expr) -> Expr {
    Expr::bin(Expr::call(l, "compareTo", vec![r]), sym, Expr::raw("0"))
}

pub(crate) fn neg(cx: &mut Cx, i: Int, v: Expr) -> Expr {
    wrap(cx, i, Expr::call(v, "negate", vec![]))
}

// `!x`: BigInteger's `not` is two's complement over infinite bits, so `u128` needs the mask.
pub(crate) fn not(cx: &mut Cx, i: Int, v: Expr) -> Expr {
    let n = Expr::call(v, "not", vec![]);
    if i.is_unsigned() {
        wrap_always(cx, i, n)
    } else {
        n
    }
}

// `as` casts to, from, and between the 128-bit types.
pub(crate) fn cast(cx: &mut Cx, from: &Ty, to: &Ty, v: Expr) -> Option<Expr> {
    let long = Ty::Int(Int::I64);
    Some(match (from.strip_refs(), to.strip_refs()) {
        (Ty::Big(a), Ty::Big(b)) if a == b => v,
        (Ty::Big(_), Ty::Big(b)) => wrap_always(cx, *b, v),
        (Ty::Big(_), t @ Ty::Int(_)) => {
            let low = Expr::call(v, "longValue", vec![]);
            num::num_cast(&long, t, low.clone()).unwrap_or(low)
        }
        (Ty::Big(_), Ty::F64) => Expr::call(v, "doubleValue", vec![]),
        (Ty::Big(_), Ty::F32) => Expr::call(v, "floatValue", vec![]),
        (Ty::Int(a), Ty::Big(b)) => {
            let big = if a.wraps() {
                let text = Expr::call(Expr::raw("Long"), "toUnsignedString", vec![v]);
                Expr::New {
                    ty: "BigInteger".into(),
                    args: vec![text],
                }
            } else {
                let w = num::num_cast(&Ty::Int(*a), &long, v.clone()).unwrap_or(v);
                Expr::call(Expr::raw("BigInteger"), "valueOf", vec![w])
            };
            // A negative signed value cast to `u128` wraps around.
            if b.is_unsigned() && !a.is_unsigned() {
                wrap_always(cx, *b, big)
            } else {
                big
            }
        }
        (Ty::Char, Ty::Big(_)) => Expr::call(Expr::raw("BigInteger"), "valueOf", vec![v]),
        (Ty::Bool, Ty::Big(_)) => Expr::Ternary(
            Box::new(v),
            Box::new(Expr::raw("BigInteger.ONE")),
            Box::new(Expr::raw("BigInteger.ZERO")),
        ),
        (Ty::F32 | Ty::F64, Ty::Big(b)) => {
            helpers(cx);
            Expr::static_call("big_of", vec![v, Expr::raw(signed(*b))])
        }
        _ => return None,
    })
}

// `i128::MAX`, `u128::MIN`, `i128::BITS`.
pub(crate) fn constant(cx: &mut Cx, i: Int, name: &str) -> Option<Expr> {
    Some(match (name, i.is_unsigned()) {
        ("BITS", _) => Expr::raw("128"),
        ("MIN", true) => Expr::raw("BigInteger.ZERO"),
        ("MAX", true) => {
            helpers(cx);
            Expr::raw("U128_MASK")
        }
        ("MAX", false) => {
            helpers(cx);
            Expr::raw("I128_MAX")
        }
        ("MIN", false) => {
            helpers(cx);
            Expr::raw("I128_MIN")
        }
        _ => return None,
    })
}

fn arith_named(name: &str) -> Option<ast::ArithOp> {
    Some(match name {
        "add" => ast::ArithOp::Add,
        "sub" => ast::ArithOp::Sub,
        "mul" => ast::ArithOp::Mul,
        "div" => ast::ArithOp::Div,
        "rem" => ast::ArithOp::Rem,
        "shl" => ast::ArithOp::Shl,
        "shr" => ast::ArithOp::Shr,
        _ => return None,
    })
}

pub(crate) fn method(cx: &mut Cx, recv: Expr, args: Vec<Expr>, i: Int, name: &str) -> Option<Expr> {
    let a0 = args.first().cloned();
    let call = |m: &str, args: Vec<Expr>| Expr::call(recv.clone(), m, args);
    let unsigned_bits = |cx: &mut Cx| {
        if i.is_unsigned() {
            recv.clone()
        } else {
            wrap_always(cx, Int::U128, recv.clone())
        }
    };
    let sign = Expr::raw(signed(i));
    match name {
        // `0` and `1` give 1; past 2^127 a u128 wraps to 0 (checked: None).
        "next_power_of_two" | "checked_next_power_of_two" => {
            let below = Expr::call(recv.clone(), "subtract", vec![Expr::raw("BigInteger.ONE")]);
            let bits = Expr::call(below, "bitLength", vec![]);
            let p = Expr::call(Expr::raw("BigInteger.ONE"), "shiftLeft", vec![bits]);
            helpers(cx);
            return Some(if name == "next_power_of_two" {
                wrap(cx, i, p)
            } else {
                Expr::static_call("checked128", vec![p, sign])
            });
        }
        _ => {}
    }
    if name == "wrapping_abs" {
        return Some(wrap_always(cx, i, call("abs", vec![])));
    }
    // The bits pushed out on one side come back on the other.
    if matches!(name, "rotate_left" | "rotate_right") {
        let n = Expr::bin(num::as_int(cx, a0?), "&", Expr::raw("127"));
        let rest = Expr::bin(Expr::raw("128"), "-", n.clone());
        let (l, r) = if name == "rotate_left" {
            (n, rest)
        } else {
            (rest, n)
        };
        let high = call("shiftLeft", vec![l]);
        let low = Expr::call(unsigned_bits(cx), "shiftRight", vec![r]);
        return Some(wrap_always(cx, i, Expr::call(high, "or", vec![low])));
    }
    if let Some((kind, op)) = name.split_once('_')
        && matches!(kind, "wrapping" | "saturating" | "checked" | "overflowing")
    {
        // A shift checks or masks its count (`n & 127`), never the shifted value.
        if matches!(op, "shl" | "shr") {
            let n = super::num::as_int(cx, a0.clone()?);
            let m = if op == "shl" {
                "shiftLeft"
            } else {
                "shiftRight"
            };
            return match kind {
                "wrapping" => Some(wrap_always(
                    cx,
                    i,
                    call(m, vec![Expr::bin(n, "&", Expr::raw("127"))]),
                )),
                "checked" => {
                    let v = wrap_always(cx, i, call(m, vec![n.clone()]));
                    Some(Expr::Ternary(
                        Box::new(Expr::bin(n, "<", Expr::raw("128"))),
                        Box::new(Expr::call(Expr::raw("Optional"), "of", vec![v])),
                        Box::new(Expr::raw("Optional.<BigInteger>empty()")),
                    ))
                }
                _ => None,
            };
        }
        let v = match op {
            "pow" => call("pow", vec![super::num::as_int(cx, a0.clone()?)]),
            "neg" => call("negate", vec![]),
            _ => raw_op(
                arith_named(op)?,
                recv.clone(),
                a0.clone()?,
                &Ty::Int(Int::U32),
            ),
        };
        helpers(cx);
        return Some(match kind {
            "wrapping" => wrap_always(cx, i, v),
            "saturating" => Expr::static_call("saturate128", vec![v, sign]),
            "overflowing" => Expr::static_call("overflowing128", vec![v, sign]),
            "checked" => {
                let d = a0.clone();
                if matches!(op, "div" | "rem") {
                    let zero = Expr::bin(Expr::call(d?, "signum", vec![]), "==", Expr::raw("0"));
                    // `MIN % -1` is None because `MIN / -1` has no result.
                    let (none, some) = if op == "rem" && !i.is_unsigned() {
                        let bits = Expr::call(call("divide", vec![a0?]), "bitLength", vec![]);
                        let of = Expr::call(Expr::raw("Optional"), "of", vec![v]);
                        (
                            Expr::bin(zero, "||", Expr::bin(bits, ">", Expr::raw("127"))),
                            of,
                        )
                    } else {
                        (zero, Expr::static_call("checked128", vec![v, sign]))
                    };
                    Expr::Ternary(
                        Box::new(none),
                        Box::new(Expr::raw("Optional.<BigInteger>empty()")),
                        Box::new(some),
                    )
                } else {
                    Expr::static_call("checked128", vec![v, sign])
                }
            }
            _ => return None,
        });
    }
    Some(match name {
        "max" | "min" => call(name, vec![a0?]),
        "clamp" => Expr::call(call("max", vec![a0?]), "min", vec![args.get(1)?.clone()]),
        "abs" => wrap(cx, i, call("abs", vec![])),
        "pow" => wrap(cx, i, call("pow", vec![super::num::as_int(cx, a0?)])),
        "abs_diff" => Expr::call(call("subtract", vec![a0?]), "abs", vec![]),
        "signum" => Expr::call(
            Expr::raw("BigInteger"),
            "valueOf",
            vec![call("signum", vec![])],
        ),
        "is_positive" => Expr::bin(call("signum", vec![]), ">", Expr::raw("0")),
        "is_negative" => Expr::bin(call("signum", vec![]), "<", Expr::raw("0")),
        "is_power_of_two" => Expr::bin(call("bitCount", vec![]), "==", Expr::raw("1")),
        "count_ones" => num::u32_of_int(Expr::call(unsigned_bits(cx), "bitCount", vec![])),
        "count_zeros" => num::u32_of_int(Expr::bin(
            Expr::raw("128"),
            "-",
            Expr::call(unsigned_bits(cx), "bitCount", vec![]),
        )),
        "leading_zeros" => num::u32_of_int(Expr::bin(
            Expr::raw("128"),
            "-",
            Expr::call(unsigned_bits(cx), "bitLength", vec![]),
        )),
        "trailing_zeros" => num::u32_of_int(Expr::Ternary(
            Box::new(Expr::bin(call("signum", vec![]), "==", Expr::raw("0"))),
            Box::new(Expr::raw("128")),
            Box::new(call("getLowestSetBit", vec![])),
        )),
        "ilog2" => num::u32_of_int(Expr::bin(call("bitLength", vec![]), "-", Expr::raw("1"))),
        "ilog10" => num::u32_of_int(Expr::bin(
            Expr::call(call("toString", vec![]), "length", vec![]),
            "-",
            Expr::raw("1"),
        )),
        "isqrt" => call("sqrt", vec![]),
        // Euclidean division: the remainder is never negative.
        "rem_euclid" => call("mod", vec![Expr::call(a0?, "abs", vec![])]),
        "div_euclid" => {
            let d = a0?;
            let rem = call("mod", vec![Expr::call(d.clone(), "abs", vec![])]);
            Expr::call(call("subtract", vec![rem]), "divide", vec![d])
        }
        "to_string" => call("toString", vec![]),
        "unsigned_abs" => call("abs", vec![]),
        // Rounded toward negative infinity, as if computed in a wider type.
        "midpoint" => Expr::call(call("add", vec![a0?]), "shiftRight", vec![Expr::raw("1")]),
        "to_be_bytes" | "to_le_bytes" | "to_ne_bytes" => {
            helpers(cx);
            let be = if name == "to_be_bytes" {
                "true"
            } else {
                "false"
            };
            Expr::static_call("bytes128", vec![recv.clone(), Expr::raw(be)])
        }
        "reverse_bits" => {
            helpers(cx);
            Expr::static_call("reverse_bits128", vec![recv.clone(), Expr::raw(signed(i))])
        }
        "swap_bytes" => {
            helpers(cx);
            let bytes = Expr::static_call("bytes128", vec![recv.clone(), Expr::raw("true")]);
            Expr::static_call(
                "from_bytes128",
                vec![bytes, Expr::raw("false"), Expr::raw(signed(i))],
            )
        }
        "cmp" => call("compareTo", vec![a0?]),
        "partial_cmp" => Expr::call(
            Expr::raw("Optional"),
            "of",
            vec![call("compareTo", vec![a0?])],
        ),
        "eq" => call("equals", vec![a0?]),
        "ne" => Expr::Unary("!", Box::new(call("equals", vec![a0?]))),
        "clone" => recv.clone(),
        _ => return None,
    })
}

// `u128::from_be_bytes(b)` and friends.
pub(crate) fn from_bytes(cx: &mut Cx, i: Int, name: &str, bytes: Expr) -> Expr {
    helpers(cx);
    let be = if name == "from_be_bytes" {
        "true"
    } else {
        "false"
    };
    Expr::static_call(
        "from_bytes128",
        vec![bytes, Expr::raw(be), Expr::raw(signed(i))],
    )
}

// `i128::from(x)` / `u8::try_from(big)`; TryFrom checks the range on the BigInteger value.
pub(crate) fn convert(cx: &mut Cx, try_from: bool, from: &Ty, ret: &Ty, v: Expr) -> Option<Expr> {
    if !try_from {
        return cast(cx, from, ret, v);
    }
    let Ty::Result(t, e) = ret.strip_refs() else {
        return None;
    };
    let big = match from.strip_refs() {
        Ty::Big(_) => v.clone(),
        _ => cast(cx, from, &Ty::Big(Int::I128), v.clone())?,
    };
    let signed_value = big.clone();
    let cond = match t.strip_refs() {
        Ty::Big(b) => {
            helpers(cx);
            Expr::static_call("fits128", vec![big, Expr::raw(signed(*b))])
        }
        Ty::Int(b) => {
            let (lo, hi) = num::int_bounds(*b);
            Expr::bin(
                compare(big.clone(), ">=", lit(&lo.to_string())?),
                "&&",
                compare(big, "<=", lit(&hi.to_string())?),
            )
        }
        _ => return None,
    };
    cx.needs_result = true;
    let args = format!("{}, {}", t.boxed(), e.boxed());
    let ok = Expr::New {
        ty: format!("Ok<{args}>"),
        args: vec![cast(cx, from, t, v)?],
    };
    // `i128::try_from(5i64)`
    if e.boxed() == "Void" {
        return Some(ok);
    }
    let negative = Expr::bin(
        Expr::call(signed_value, "signum", vec![]),
        "<",
        Expr::raw("0"),
    );
    let fail = num::try_from_err(&args, Some(negative));
    Some(Expr::Ternary(Box::new(cond), Box::new(ok), Box::new(fail)))
}
