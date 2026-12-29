// Std String/&str, char, bool.

use ra_ap_syntax::ast::RangeItem;

use super::*;
use crate::lower::generics::Need;
use crate::lower::{iter, strip_parens};

// Hook for std free functions (`key` as built by `calls::std_fn_key`, e.g. `Rc::new`).
pub(super) fn fn_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    _ret: &Ty,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    match key {
        // `String::from(x)` / `str::to_string(x)` in call form: strings stay as they are.
        k if k == "String::from" || k.ends_with("::to_string") => {
            let first = c.arg_list()?.args().next()?;
            let ty = cx.ty(&first);
            let arg = expr::lower_expr(cx, &first, out);
            Some(if ty.is_str() {
                arg
            } else {
                Expr::call(Expr::raw("String"), "valueOf", vec![arg])
            })
        }
        // Bytes (a `List<Integer>` of char codes, see `as_bytes`) back to text; ASCII is valid
        // UTF-8, so the `Result` is always `Ok`.
        "converts::from_utf8"
        | "converts::from_utf8_mut"
        | "String::from_utf8"
        | "String::from_utf8_lossy" => {
            let bytes = expr::call_args(cx, c, out).into_iter().next()?;
            let text = bytes_text(cx, bytes);
            // `.unwrap()` on a Result with an opaque std error is already dropped.
            let unwrapped = c
                .syntax()
                .parent()
                .and_then(ast::MethodCallExpr::cast)
                .is_some_and(|p| {
                    matches!(
                        p.name_ref().map(|n| n.text().to_string()).as_deref(),
                        Some("unwrap" | "expect")
                    )
                });
            if key.ends_with("_lossy") || unwrapped {
                return Some(text);
            }
            cx.needs_result = true;
            Some(Expr::New {
                ty: "Ok<>".into(),
                args: vec![text],
            })
        }
        // `char::from(u8)`: the argument may be a boxed `Integer` when iterating a list.
        "char::from" => {
            let args = expr::call_args(cx, c, out);
            let b = args.into_iter().next()?;
            let code = match &b {
                // A literal is already a plain int; a bound name may be a boxed `Integer`.
                Expr::Raw(_) => b,
                _ => Expr::Cast("int".into(), Box::new(b)),
            };
            Some(Expr::Cast("char".into(), Box::new(code)))
        }
        _ => None,
    }
}

// Std functions used as values (`map(String::from)`, `split(char::is_whitespace)`).
// A `List<Integer>` of char codes back to text.
fn bytes_text(cx: &mut Cx, bytes: Expr) -> Expr {
    lambda_params!(cx; b);
    Expr::raw(format!(
        "{}.stream().map({b} -> String.valueOf((char) (int) {b})).collect(Collectors.joining())",
        crate::emit::render_expr(&bytes)
    ))
}

pub(super) fn path(cx: &mut Cx, path: &ast::Path, def: ModuleDef) -> Option<Expr> {
    let ModuleDef::Function(f) = def else {
        return None;
    };
    let key = crate::lower::calls::std_fn_key(cx, f);
    Some(match key.as_str() {
        // `.map(i64::from)`: the numeric conversion as a lambda.
        k if k.ends_with("::from")
            && (k == "?::from"
                || matches!(k.split("::").next(), Some(o) if Int::from_name(o).is_some() || matches!(o, "f32" | "f64"))) =>
        {
            let pe = ast::PathExpr::cast(path.syntax().parent()?)?;
            let Ty::Fn { params, ret } = cx.ty(&ast::Expr::PathExpr(pe)) else {
                return None;
            };
            let [from] = params.as_slice() else {
                return None;
            };
            lambda_params!(cx; x);
            let body = match (from.strip_refs(), ret.strip_refs()) {
                (Ty::Big(_), _) | (_, Ty::Big(_)) => {
                    super::big::cast(cx, from, &ret, Expr::name(&x))?
                }
                _ => super::num::num_from(from, &ret, Expr::name(&x))?,
            };
            Expr::Lambda {
                params: vec![x],
                body: LambdaBody::Expr(Box::new(body)),
            }
        }
        // `.map(Into::into)`
        "Into::into" | "?::into" => {
            let pe = ast::PathExpr::cast(path.syntax().parent()?)?;
            let Ty::Fn { params, ret } = cx.ty(&ast::Expr::PathExpr(pe)) else {
                return None;
            };
            let [from] = params.as_slice() else {
                return None;
            };
            lambda_params!(cx; x);
            let body = super::into_value(cx, path.syntax(), Expr::name(&x), from, &ret);
            Expr::Lambda {
                params: vec![x],
                body: LambdaBody::Expr(Box::new(body)),
            }
        }
        "String::from_utf8_lossy" => {
            lambda_params!(cx; x);
            let body = bytes_text(cx, Expr::name(&x));
            Expr::Lambda {
                params: vec![x],
                body: LambdaBody::Expr(Box::new(body)),
            }
        }
        // `filter_map(Result::ok)`: the Java Result class has these under the same names.
        "Result::unwrap" | "Result::unwrap_err" | "Result::ok" | "Result::err"
        | "Result::is_ok" | "Result::is_err" => {
            cx.needs_result = true;
            Expr::raw(key.clone())
        }
        // `.map(str::parse::<i32>)`: the parse statements go inside a block lambda.
        "str::parse" => {
            let pe = ast::PathExpr::cast(path.syntax().parent()?)?;
            let Ty::Fn { ret, .. } = cx.ty(&ast::Expr::PathExpr(pe.clone())) else {
                return None;
            };
            let Ty::Result(target, _) = ret.strip_refs().clone() else {
                return None;
            };
            // RA leaves the error as `<T as FromStr>::Err` here; the method form sees the std type.
            let err = match target.strip_refs() {
                Ty::Int(_) => "ParseIntError",
                Ty::F32 | Ty::F64 => "ParseFloatError",
                Ty::Bool => "ParseBoolError",
                Ty::Char => "ParseCharError",
                _ => return None,
            };
            let ret = Ty::Result(target.clone(), Box::new(Ty::Other(err.into())));
            let s = cx.fresh("s");
            let line = cx.line(pe.syntax());
            let mut stmts = Vec::new();
            let v = super::option::parse_result(
                cx,
                pe.syntax(),
                Expr::name(s.clone()),
                &ret,
                &target,
                line,
                &mut stmts,
            );
            stmts.push(Stmt::new(line, StmtKind::Return(Some(v))));
            Expr::Lambda {
                params: vec![s],
                body: LambdaBody::Block(crate::jir::Block {
                    stmts,
                    close_line: line,
                }),
            }
        }
        // `String::valueOf` covers `String::from`/`to_string` (a blanket impl, hence `?::`).
        k if k == "String::from" || k.ends_with("::to_string") || k.ends_with("::to_owned") => {
            Expr::raw("String::valueOf")
        }
        "char::from" => {
            let b = cx.fresh("b");
            Expr::Lambda {
                params: vec![b.clone()],
                body: LambdaBody::Expr(Box::new(Expr::Cast(
                    "char".into(),
                    Box::new(Expr::Cast("int".into(), Box::new(Expr::name(b)))),
                ))),
            }
        }
        "str::trim" => Expr::raw("String::strip"),
        "str::trim_start" => Expr::raw("String::stripLeading"),
        "str::trim_end" => Expr::raw("String::stripTrailing"),
        "str::len" | "String::len" => Expr::raw("String::length"),
        "str::as_bytes" | "String::as_bytes" | "str::bytes" => {
            lambda_params!(cx; s);
            let body = match key.as_str() {
                "str::bytes" => {
                    let codes = Expr::call(Expr::name(&s), "chars", vec![]);
                    Expr::call(codes, "boxed", vec![])
                }
                _ => bytes_of(Expr::name(&s)),
            };
            Expr::Lambda {
                params: vec![s],
                body: LambdaBody::Expr(Box::new(body)),
            }
        }
        "Vec::len" => Expr::raw("List::size"),
        "Vec::is_empty" => Expr::raw("List::isEmpty"),
        "str::is_empty" | "String::is_empty" => Expr::raw("String::isEmpty"),
        "str::to_uppercase"
        | "str::to_ascii_uppercase"
        | "str::to_lowercase"
        | "str::to_ascii_lowercase" => {
            lambda_params!(cx; s);
            let f = if key.contains("upper") {
                "toUpperCase"
            } else {
                "toLowerCase"
            };
            Expr::Lambda {
                params: vec![s.clone()],
                body: LambdaBody::Expr(Box::new(Expr::call(
                    Expr::name(s),
                    f,
                    vec![Expr::raw("Locale.ROOT")],
                ))),
            }
        }
        "String::as_str" | "str::as_ref" | "String::as_ref" => Expr::raw("String::valueOf"),
        // `.reduce(i64::wrapping_mul)`: the method form on lambda parameters.
        k if k
            .split_once("::")
            .is_some_and(|(o, _)| Int::from_name(o).is_some() || matches!(o, "f32" | "f64")) =>
        {
            let pe = ast::PathExpr::cast(path.syntax().parent()?)?;
            let Ty::Fn { params, ret } = cx.ty(&ast::Expr::PathExpr(pe.clone())) else {
                return None;
            };
            let names: Vec<String> = params.iter().map(|_| cx.fresh("n")).collect();
            let line = cx.line(pe.syntax());
            let mut stmts = Vec::new();
            let args: Vec<Expr> = names.iter().map(Expr::name).collect();
            let body = super::primitive_method(
                cx,
                params.first()?.strip_refs(),
                args,
                k.rsplit("::").next()?,
                &ret,
                line,
                &mut stmts,
            )?;
            let body = if stmts.is_empty() {
                LambdaBody::Expr(Box::new(body))
            } else {
                stmts.push(Stmt::new(line, StmtKind::Return(Some(body))));
                LambdaBody::Block(crate::jir::Block {
                    stmts,
                    close_line: line,
                })
            };
            Expr::Lambda {
                params: names,
                body,
            }
        }
        k if k.starts_with("char::is_") => {
            let c = cx.fresh("c");
            let body = lower_small_method(
                cx,
                Expr::name(c.clone()),
                &[],
                &Ty::Char,
                &k["char::".len()..],
                &Ty::Bool,
                1,
                &mut Vec::new(),
            )?;
            Expr::Lambda {
                params: vec![c],
                body: LambdaBody::Expr(Box::new(body)),
            }
        }
        _ => return None,
    })
}

// Hook for std methods, before the receiver is lowered (`key` like `RefCell::borrow`).
// Methods of a suffix view (see `lower::views`), answered on the base string from the offset.
fn view_method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    name: &str,
    view: &crate::lower::views::View,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let (base, start) = (Expr::name(&view.0), Expr::name(&view.1));
    let length = || Expr::call(Expr::name(&view.0), "length", vec![]);
    let line = cx.line(m.syntax());
    let arg_ast = arg_asts(m).into_iter().next();
    let arg_ty = arg_ast.as_ref().map(|a| cx.ty(a));
    match name {
        "len" => Some(Expr::bin(length(), "-", start)),
        "is_empty" => Some(Expr::bin(start, ">=", length())),
        "starts_with" => {
            let text = match arg_ty?.strip_refs() {
                Ty::Str => expr::lower_expr(cx, &arg_ast?, out),
                Ty::Char => Expr::call(
                    Expr::raw("String"),
                    "valueOf",
                    vec![expr::lower_expr(cx, &arg_ast?, out)],
                ),
                _ => return None,
            };
            Some(Expr::call(base, "startsWith", vec![text, start]))
        }
        "find" | "rfind" => {
            let s = &view.0;
            let o = &view.1;
            let idx = match arg_ty?.strip_refs() {
                Ty::Str | Ty::Char => {
                    let p = expr::lower_expr(cx, &arg_ast?, out);
                    if name == "find" {
                        Expr::call(base, "indexOf", vec![p, start.clone()])
                    } else {
                        Expr::call(base, "lastIndexOf", vec![p])
                    }
                }
                _ => {
                    cx.hoist_in_lambda = true;
                    let f = expr::lower_expr(cx, &arg_ast?, out);
                    let pred = push_local(
                        cx,
                        line,
                        "Function<Character, Boolean>".into(),
                        Some(f),
                        out,
                        "pred",
                    );
                    let i = cx.fresh("i");
                    let range = if name == "find" {
                        format!("IntStream.range({o}, {s}.length())")
                    } else {
                        format!(
                            "IntStream.iterate({s}.length() - 1, {i} -> {i} >= {o}, {i} -> {i} - 1)"
                        )
                    };
                    Expr::raw(format!(
                        "{range}.filter({i} -> {pred}.apply({s}.charAt({i}))).findFirst().orElse(-1)"
                    ))
                }
            };
            let n = push_local(cx, line, "int".into(), Some(idx), out, "idx");
            let ret = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
            Some(conditional(
                Expr::bin(Expr::name(&n), ">=", Expr::name(o)),
                opt_of(Expr::bin(Expr::name(&n), "-", Expr::name(o))),
                opt_empty(opt_inner(&ret).as_ref()),
            ))
        }
        _ => None,
    }
}

pub(super) fn method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let name = key.rsplit("::").next().unwrap_or(key);
    if key.starts_with("Debug")
        && let Some(e) = crate::lower::fmt::lower_debug_builder(cx, m, out)
    {
        return Some(e);
    }
    // `c.to_uppercase().collect::<String>()` / `.to_string()`: the case-mapped text directly.
    if matches!(name, "collect" | "to_string")
        && let Some(ast::Expr::MethodCallExpr(inner)) = m.receiver().map(|r| strip_parens(&r))
        && matches!(
            method_name(&inner).as_str(),
            "to_uppercase" | "to_lowercase"
        )
        && let Some(c) = inner.receiver()
        && cx.ty(&c).strip_refs() == &Ty::Char
        && cx.ty(&ast::Expr::MethodCallExpr(m.clone())).is_str()
    {
        let f = if method_name(&inner) == "to_uppercase" {
            "toUpperCase"
        } else {
            "toLowerCase"
        };
        let c = expr::lower_expr(cx, &c, out);
        return Some(Expr::call(
            Expr::call(Expr::raw("String"), "valueOf", vec![c]),
            f,
            vec![Expr::raw("Locale.ROOT")],
        ));
    }
    if let Some(view) = m.receiver().and_then(|r| cx.view_of(&r))
        && let Some(e) = view_method(cx, m, name, &view, out)
    {
        return Some(e);
    }
    // `s.as_bytes().len()` without copying the bytes into a list first.
    if matches!(name, "len" | "is_empty")
        && let Some(s) = m.receiver().and_then(|r| expr::as_bytes_receiver(cx, &r))
    {
        let s = expr::lower_expr(cx, &s, out);
        return Some(Expr::call(
            s,
            if name == "len" { "length" } else { "isEmpty" },
            vec![],
        ));
    }
    if !matches!(name, "unwrap" | "expect") || !matches!(recv_ty.strip_refs(), Ty::Option(_)) {
        return None;
    }
    let ast::Expr::MethodCallExpr(inner) = m.receiver()? else {
        return None;
    };
    if method_name(&inner) != "to_digit" || !matches!(cx.ty(&inner.receiver()?), Ty::Char) {
        return None;
    }
    let line = cx.line(m.syntax());
    let c = expr::lower_expr(cx, &inner.receiver()?, out);
    let radix = match inner.arg_list().and_then(|al| al.args().next()) {
        Some(a) => {
            let r = expr::lower_expr(cx, &a, out);
            num::as_int(cx, r)
        }
        None => Expr::raw("10"),
    };
    if name == "expect"
        && let Some(arg) = m.arg_list().and_then(|al| al.args().next())
    {
        // The message is always evaluated in Rust, so keep it; only the panic text is Java's.
        let msg = expr::lower_expr(cx, &arg, out);
        if !matches!(&msg, Expr::Raw(s) if s.starts_with('"')) {
            push_local(cx, line, "String".into(), Some(msg), out, "msg");
        }
    }
    let d = cx.fresh("digit");
    push_raw(
        out,
        line,
        format!(
            "long {d} = Character.digit({}, {}); if ({d} < 0) throw new NumberFormatException();",
            render(&c),
            render(&radix)
        ),
    );
    Some(Expr::name(d))
}

// ---- bool / char -----------------------------------------------------------------------------

// Text helpers following Rust's definitions, each emitted only where used: ASCII-only case maps
// and digits for chars, the same for strings plus trimming, pattern matches (a String, or a char
// predicate) as `{start, end}` pairs, and the `escape_*` forms.
pub(crate) const ASCII_CHAR_HELPERS: &str =
    include_str!("../../support/helpers/ascii_char_helpers.java");

pub(crate) const ASCII_STR_HELPERS: &str =
    include_str!("../../support/helpers/ascii_str_helpers.java");

pub(crate) const STR_MATCH_HELPERS: &str =
    include_str!("../../support/helpers/str_match_helpers.java");

pub(crate) const ESC_HELPER: &str = include_str!("../../support/helpers/esc_helper.java");

pub(super) fn lower_small_method(
    cx: &mut Cx,
    recv: Expr,
    args: &[Expr],
    ty: &Ty,
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let b0 = args.first().cloned().unwrap_or_else(|| Expr::raw("0"));
    if ty.strip_refs() == &Ty::Bool {
        return Some(match name {
            "to_string" => Expr::call(Expr::raw("String"), "valueOf", vec![recv]),
            "cmp" => Expr::call(Expr::raw("Boolean"), "compare", vec![recv, b0]),
            "partial_cmp" => opt_of(Expr::call(Expr::raw("Boolean"), "compare", vec![recv, b0])),
            "clone" | "to_owned" => recv,
            // `c.then_some(v)` / `c.then(|| v)`: Some only when the condition holds.
            "then_some" | "then" => {
                let inner = match ret.strip_refs() {
                    Ty::Option(t) => Some(&**t),
                    _ => None,
                };
                let value = if name == "then" {
                    supplied(b0, inner.unwrap_or(&Ty::Other("Object".into())))
                } else {
                    b0
                };
                Expr::Ternary(
                    Box::new(recv),
                    Box::new(opt_of(value)),
                    Box::new(opt_empty(inner)),
                )
            }
            // `c.ok_or(e)`: `Ok(())` when the condition holds.
            "ok_or" | "ok_or_else" => {
                let Ty::Result(ok, err) = ret.strip_refs() else {
                    return None;
                };
                cx.needs_result = true;
                let e = if name == "ok_or_else" {
                    supplied(b0, err)
                } else {
                    b0
                };
                let targs = format!("<{}, {}>", ok.boxed(), err.boxed());
                Expr::Ternary(
                    Box::new(recv),
                    Box::new(Expr::raw(format!("new Ok{targs}(null)"))),
                    Box::new(Expr::New {
                        ty: format!("Err{targs}"),
                        args: vec![e],
                    }),
                )
            }
            _ => return None,
        });
    }
    let c = |f: &str, a: Vec<Expr>| Expr::call(Expr::raw("Character"), f, a);
    // Exact mode keeps Rust's ASCII-only meaning through helpers; simple mode assumes ASCII text.
    let exact = !crate::mode::simple();
    if exact
        && matches!(
            name,
            "to_ascii_uppercase"
                | "to_ascii_lowercase"
                | "eq_ignore_ascii_case"
                | "is_digit"
                | "to_digit"
        )
    {
        super::super::fmt::file_helper(cx, ASCII_CHAR_HELPERS);
    }
    Some(match name {
        "is_alphabetic" | "is_uppercase" | "is_lowercase" => c(
            if name == "is_alphabetic" {
                "isLetter"
            } else if name == "is_uppercase" {
                "isUpperCase"
            } else {
                "isLowerCase"
            },
            vec![recv],
        ),
        // Unicode's numeric categories (Nd, Nl, No), like Rust.
        "is_numeric" if !exact => c("isDigit", vec![recv]),
        "is_numeric" => {
            let t = Expr::call(Expr::raw("Character"), "getType", vec![recv]);
            Expr::raw(format!(
                "switch ({}) {{ case Character.DECIMAL_DIGIT_NUMBER, Character.LETTER_NUMBER, Character.OTHER_NUMBER -> true; default -> false; }}",
                render(&t)
            ))
        }
        "is_ascii_control" => Expr::bin(
            Expr::bin(recv.clone(), "<", Expr::raw("32")),
            "||",
            Expr::bin(recv, "==", Expr::raw("127")),
        ),
        "is_ascii_graphic" => Expr::bin(
            Expr::bin(recv.clone(), ">=", Expr::raw("33")),
            "&&",
            Expr::bin(recv, "<=", Expr::raw("126")),
        ),
        "len_utf8" => {
            cx.import("java.nio.charset.StandardCharsets");
            Expr::raw(format!(
                "String.valueOf({}).getBytes(StandardCharsets.UTF_8).length",
                render(&recv)
            ))
        }
        "len_utf16" => Expr::raw("1"),
        // The text written into the buffer (the buffer itself isn't filled).
        "encode_utf8" => Expr::call(Expr::raw("String"), "valueOf", vec![recv]),
        "encode_utf16" => Expr::raw(format!(
            "new ArrayList<>(List.of((short) {}))",
            render(&recv)
        )),
        "is_alphanumeric" => c("isLetterOrDigit", vec![recv]),
        "is_whitespace" => c("isWhitespace", vec![recv]),
        "is_control" => c("isISOControl", vec![recv]),
        "is_ascii" => Expr::bin(recv, "<", Expr::raw("128")),
        // Simple mode assumes ASCII text, where the `Character` tests agree with Rust's.
        "is_ascii_digit"
        | "is_ascii_alphabetic"
        | "is_ascii_alphanumeric"
        | "is_ascii_whitespace"
        | "is_ascii_uppercase"
        | "is_ascii_lowercase"
            if crate::mode::simple() =>
        {
            let f = match name {
                "is_ascii_digit" => "isDigit",
                "is_ascii_alphabetic" => "isLetter",
                "is_ascii_alphanumeric" => "isLetterOrDigit",
                "is_ascii_whitespace" => "isWhitespace",
                "is_ascii_uppercase" => "isUpperCase",
                _ => "isLowerCase",
            };
            c(f, vec![recv])
        }
        "is_ascii_digit" => Expr::bin(
            Expr::bin(recv.clone(), ">=", Expr::raw("'0'")),
            "&&",
            Expr::bin(recv, "<=", Expr::raw("'9'")),
        ),
        "is_ascii_alphabetic" => {
            let lower = Expr::bin(
                Expr::bin(recv.clone(), ">=", Expr::raw("'a'")),
                "&&",
                Expr::bin(recv.clone(), "<=", Expr::raw("'z'")),
            );
            let upper = Expr::bin(
                Expr::bin(recv.clone(), ">=", Expr::raw("'A'")),
                "&&",
                Expr::bin(recv, "<=", Expr::raw("'Z'")),
            );
            Expr::bin(lower, "||", upper)
        }
        "is_ascii_alphanumeric" => {
            let digit = Expr::bin(
                Expr::bin(recv.clone(), ">=", Expr::raw("'0'")),
                "&&",
                Expr::bin(recv.clone(), "<=", Expr::raw("'9'")),
            );
            let lower = Expr::bin(
                Expr::bin(recv.clone(), ">=", Expr::raw("'a'")),
                "&&",
                Expr::bin(recv.clone(), "<=", Expr::raw("'z'")),
            );
            let upper = Expr::bin(
                Expr::bin(recv.clone(), ">=", Expr::raw("'A'")),
                "&&",
                Expr::bin(recv, "<=", Expr::raw("'Z'")),
            );
            Expr::bin(Expr::bin(digit, "||", lower), "||", upper)
        }
        // Rust's set is space, \t, \n, \x0C, \r (no vertical tab).
        "is_ascii_whitespace" => Expr::bin(
            Expr::call(Expr::str_lit(" \t\n\x0C\r"), "indexOf", vec![recv]),
            ">=",
            Expr::raw("0"),
        ),
        "is_ascii_uppercase" => Expr::bin(
            Expr::bin(recv.clone(), ">=", Expr::raw("'A'")),
            "&&",
            Expr::bin(recv, "<=", Expr::raw("'Z'")),
        ),
        "is_ascii_lowercase" => Expr::bin(
            Expr::bin(recv.clone(), ">=", Expr::raw("'a'")),
            "&&",
            Expr::bin(recv, "<=", Expr::raw("'z'")),
        ),
        "is_ascii_punctuation" => {
            let range = |a: &str, b: &str| {
                Expr::bin(
                    Expr::bin(recv.clone(), ">=", Expr::raw(a)),
                    "&&",
                    Expr::bin(recv.clone(), "<=", Expr::raw(b)),
                )
            };
            let mut e = range("'!'", "'/'");
            for (a, b) in [("':'", "'@'"), ("'['", "'`'"), ("'{'", "'~'")] {
                e = Expr::bin(e, "||", range(a, b));
            }
            e
        }
        "is_ascii_hexdigit" => {
            let d = Expr::bin(
                Expr::bin(recv.clone(), ">=", Expr::raw("'0'")),
                "&&",
                Expr::bin(recv.clone(), "<=", Expr::raw("'9'")),
            );
            let l = Expr::bin(
                Expr::bin(recv.clone(), ">=", Expr::raw("'a'")),
                "&&",
                Expr::bin(recv.clone(), "<=", Expr::raw("'f'")),
            );
            let u = Expr::bin(
                Expr::bin(recv.clone(), ">=", Expr::raw("'A'")),
                "&&",
                Expr::bin(recv, "<=", Expr::raw("'F'")),
            );
            Expr::bin(Expr::bin(d, "||", l), "||", u)
        }
        // Only ASCII digits and letters count (Java's `digit` accepts any Unicode digit).
        "is_digit" => Expr::bin(
            if exact {
                Expr::static_call("ascii_digit", vec![recv, num::as_int(cx, b0)])
            } else {
                Expr::call(
                    Expr::raw("Character"),
                    "digit",
                    vec![recv, num::as_int(cx, b0)],
                )
            },
            ">=",
            Expr::raw("0"),
        ),
        "to_digit" => {
            let b0 = num::as_int(cx, b0);
            let d = if exact {
                Expr::static_call("ascii_digit", vec![recv, b0])
            } else {
                Expr::call(Expr::raw("Character"), "digit", vec![recv, b0])
            };
            let n = cx.fresh("digit");
            push_raw(out, line, format!("long {n} = {};", render(&d)));
            conditional(
                Expr::bin(Expr::name(n.clone()), ">=", Expr::raw("0")),
                opt_of(Expr::name(n.clone())),
                opt_empty(opt_inner(ret).as_ref()),
            )
        }
        // ASCII letters only: `é` stays `é`.
        "to_ascii_uppercase" | "to_ascii_lowercase" => {
            let upper = name == "to_ascii_uppercase";
            if exact {
                Expr::static_call(
                    if upper { "ascii_upper" } else { "ascii_lower" },
                    vec![recv],
                )
            } else {
                c(
                    if upper { "toUpperCase" } else { "toLowerCase" },
                    vec![recv],
                )
            }
        }
        // The full mapping may be several chars (`ß` -> `SS`): the text of the case-mapping iterator.
        "to_uppercase" | "to_lowercase" => {
            let f = if name == "to_uppercase" {
                "toUpperCase"
            } else {
                "toLowerCase"
            };
            Expr::call(
                Expr::call(Expr::raw("String"), "valueOf", vec![recv]),
                f,
                vec![Expr::raw("Locale.ROOT")],
            )
        }
        "to_string" => Expr::call(Expr::raw("String"), "valueOf", vec![recv]),
        "eq_ignore_ascii_case" => {
            let fold = |v: Expr| {
                if exact {
                    Expr::static_call("ascii_lower", vec![v])
                } else {
                    c("toLowerCase", vec![v])
                }
            };
            Expr::bin(fold(recv), "==", fold(b0))
        }
        "cmp" => Expr::call(Expr::raw("Character"), "compare", vec![recv, b0]),
        "partial_cmp" => opt_of(Expr::call(
            Expr::raw("Character"),
            "compare",
            vec![recv, b0],
        )),
        "clone" | "to_owned" => recv,
        "into" if ret.is_str() => Expr::call(Expr::raw("String"), "valueOf", vec![recv]),
        _ => return None,
    })
}

// ---- strings ---------------------------------------------------------------------------------

fn bytes_of(s: Expr) -> Expr {
    let codes = Expr::call(s, "chars", vec![]);
    Expr::call(Expr::call(codes, "boxed", vec![]), "toList", vec![])
}

pub(super) fn lower_str_method(
    cx: &mut Cx,
    _m: &ast::MethodCallExpr,
    recv_ast: &ast::Expr,
    recv: Expr,
    args: Vec<Expr>,
    arg_asts: &[ast::Expr],
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let b0 = args.first().cloned().unwrap_or_else(|| Expr::str_lit(""));
    let b1 = args.get(1).cloned().unwrap_or_else(|| Expr::str_lit(""));
    let arg0_ty = arg_asts
        .first()
        .map(|a| cx.ty(a))
        .unwrap_or_else(|| Ty::Str);
    let by_set = matches!(arg0_ty.strip_refs(), Ty::Vec(e) if **e == Ty::Char)
        && matches!(
            name,
            "contains"
                | "starts_with"
                | "ends_with"
                | "find"
                | "rfind"
                | "split_once"
                | "rsplit_once"
                | "strip_prefix"
                | "strip_suffix"
                | "replace"
                | "replacen"
        );
    let set = arg_asts.first().filter(|_| by_set);
    let chars = set.and_then(iter::char_set);
    // Any other set of chars is a predicate like a closure.
    let (b0, arg0_ty) = match set {
        Some(pat) => (
            iter::char_predicate(cx, pat, out)?,
            Ty::Fn {
                params: vec![Ty::Char],
                ret: Box::new(Ty::Bool),
            },
        ),
        None => match arg_asts.first() {
            // A closure kept in a local is a `Function`, not yet a `Predicate`.
            Some(a) if matches!(arg0_ty.strip_refs(), Ty::Fn { .. }) => {
                (iter::as_predicate(cx, a, b0), arg0_ty)
            }
            _ => (b0, arg0_ty),
        },
    };
    // A `StringBuilder` string answers these itself; anything else reads `s.toString()`.
    if let Some(b) = cx.builder_path(recv_ast) {
        let b = Expr::name(b);
        match name {
            "len" => return Some(Expr::call(b, "length", vec![])),
            "is_empty" => return Some(Expr::call(b, "isEmpty", vec![])),
            "push" | "push_str" => {
                return Some(Expr::call(
                    b,
                    "append",
                    vec![crate::lower::fmt::as_any_value(b0)],
                ));
            }
            "clear" => return Some(Expr::call(b, "setLength", vec![Expr::raw("0")])),
            // As statements only (`builders` checks): the popped char isn't needed.
            "pop" => {
                let n = render(&b);
                return Some(Expr::call(
                    b,
                    "setLength",
                    vec![Expr::raw(format!("Math.max(0, {n}.length() - 1)"))],
                ));
            }
            "truncate" => {
                let n = render(&b);
                let k = render(&b0);
                return Some(Expr::call(
                    b,
                    "setLength",
                    vec![Expr::raw(format!("Math.min({k}, {n}.length())"))],
                ));
            }
            _ => {}
        }
    }
    match name {
        "len" => return Some(Expr::call(recv, "length", vec![])),
        "is_empty" => return Some(Expr::call(recv, "isEmpty", vec![])),
        "push_str" | "push" => {
            let _ = recv;
            return Some(expr::place_assign(cx, recv_ast, "+=", b0, out));
        }
        "clear" => {
            return Some(expr::place_assign(
                cx,
                recv_ast,
                "=",
                Expr::str_lit(""),
                out,
            ));
        }
        "insert" | "insert_str" => {
            let i = simple(cx, b0, &Ty::Int(Int::Usize), line, out);
            let pre = Expr::call(recv.clone(), "substring", vec![Expr::raw("0"), i.clone()]);
            let post = Expr::call(recv.clone(), "substring", vec![i]);
            let v = Expr::bin(Expr::bin(pre, "+", b1), "+", post);
            return Some(expr::place_assign(cx, recv_ast, "=", v, out));
        }
        "pop" => {
            let p = expr::lower_expr(cx, recv_ast, out);
            let ps = render(&p);
            let n = push_local(
                cx,
                line,
                "Optional<Character>".into(),
                Some(Expr::raw(format!(
                    "{ps}.isEmpty() ? Optional.<Character>empty() : Optional.of({ps}.charAt({ps}.length() - 1))"
                ))),
                out,
                "popped",
            );
            push_raw(
                out,
                line,
                format!("if ({n}.isPresent()) {ps} = {ps}.substring(0, {ps}.length() - 1);"),
            );
            return Some(Expr::name(n));
        }
        "remove" => {
            let p = expr::lower_expr(cx, recv_ast, out);
            let i = simple(cx, b0, &Ty::Int(Int::Usize), line, out);
            let (ps, is) = (render(&p), render(&i));
            let c = push_local(
                cx,
                line,
                "char".into(),
                Some(Expr::raw(format!("{ps}.charAt({is})"))),
                out,
                "removed",
            );
            push_raw(
                out,
                line,
                format!("{ps} = {ps}.substring(0, {is}) + {ps}.substring({is} + 1);"),
            );
            return Some(Expr::name(c));
        }
        "retain" => {
            let c = cx.fresh("c");
            let kept = Expr::raw(format!(
                "{}.chars().mapToObj({c} -> (char) {c}).filter({}).map(String::valueOf).collect(Collectors.joining())",
                render(&recv),
                render(&b0)
            ));
            return Some(expr::place_assign(cx, recv_ast, "=", kept, out));
        }
        "extend" => {
            let stream = match arg0_ty.strip_refs() {
                Ty::Iter(_) => b0,
                Ty::Vec(_) | Ty::Deque(_) | Ty::Set { .. } => Expr::call(b0, "stream", vec![]),
                _ => return None,
            };
            let item = match arg0_ty.strip_refs() {
                Ty::Iter(t) | Ty::Vec(t) | Ty::Deque(t) | Ty::Set { t, .. } => (**t).clone(),
                _ => return None,
            };
            let stream = if matches!(item.strip_refs(), Ty::Char) {
                Expr::call(stream, "map", vec![Expr::raw("String::valueOf")])
            } else {
                stream
            };
            let text = Expr::call(stream, "collect", vec![Expr::raw("Collectors.joining()")]);
            return Some(expr::place_assign(cx, recv_ast, "+=", text, out));
        }
        "replace_range" => {
            let Some(ast::Expr::RangeExpr(range)) = arg_asts.first().map(strip_parens) else {
                return None;
            };
            let p = expr::lower_expr(cx, recv_ast, out);
            let p = simple(cx, p, &Ty::Str, line, out);
            let start = match range.start() {
                Some(s) => expr::lower_expr(cx, &s, out),
                None => Expr::raw("0"),
            };
            let end = match range.end() {
                Some(e) => {
                    let e = expr::lower_expr(cx, &e, out);
                    if range.op_kind() == Some(ast::RangeOp::Inclusive) {
                        Expr::bin(e, "+", Expr::raw("1"))
                    } else {
                        e
                    }
                }
                None => Expr::call(p.clone(), "length", vec![]),
            };
            let pre = Expr::call(p.clone(), "substring", vec![Expr::raw("0"), start]);
            let post = Expr::call(p, "substring", vec![end]);
            let v = Expr::bin(Expr::bin(pre, "+", b1), "+", post);
            return Some(expr::place_assign(cx, recv_ast, "=", v, out));
        }
        "truncate" => {
            let p = expr::lower_expr(cx, recv_ast, out);
            let n = simple(cx, b0, &Ty::Int(Int::Usize), line, out);
            let (ps, ns) = (render(&p), render(&n));
            let over = render(&Expr::bin(Expr::call(p, "length", vec![]), ">", n));
            push_raw(
                out,
                line,
                format!("if ({over}) {ps} = {ps}.substring(0, {ns});"),
            );
            return Some(Expr::raw("null"));
        }
        "split_off" => {
            let p = expr::lower_expr(cx, recv_ast, out);
            let n = simple(cx, b0, &Ty::Int(Int::Usize), line, out);
            let (ps, ns) = (render(&p), render(&n));
            let tail = push_local(
                cx,
                line,
                "String".into(),
                Some(Expr::raw(format!("{ps}.substring({ns})"))),
                out,
                "tail",
            );
            push_raw(out, line, format!("{ps} = {ps}.substring(0, {ns});"));
            return Some(Expr::name(tail));
        }
        // A `char` predicate (closure or `char::is_*`) tested on all chars, the first or the last.
        "contains" | "starts_with" | "ends_with"
            if matches!(arg0_ty.strip_refs(), Ty::Fn { .. })
                || _m
                    .arg_list()
                    .and_then(|a| a.args().next())
                    .is_some_and(|a| {
                        matches!(a, ast::Expr::ClosureExpr(_))
                            || (matches!(a, ast::Expr::PathExpr(_))
                                && !matches!(arg0_ty.strip_refs(), Ty::Char | Ty::Str))
                    }) =>
        {
            let sv = simple(cx, recv, &Ty::Str, line, out);
            let c = cx.fresh_param("c");
            let chars = Expr::call(sv.clone(), "chars", vec![]);
            let chars = match name {
                "contains" => chars,
                "starts_with" => Expr::call(chars, "limit", vec![Expr::raw("1")]),
                _ => Expr::call(
                    chars,
                    "skip",
                    vec![Expr::raw(format!(
                        "Math.max(0, {}.length() - 1)",
                        render(&sv)
                    ))],
                ),
            };
            let boxed = Expr::call(
                chars,
                "mapToObj",
                vec![Expr::raw(format!("{c} -> (char) {c}"))],
            );
            cx.release_param(&c);
            return Some(Expr::call(boxed, "anyMatch", vec![b0]));
        }
        "contains" => {
            if matches!(arg0_ty.strip_refs(), Ty::Char) {
                // No `contains(char)` in Java; `indexOf(int)` takes the char directly.
                return Some(Expr::bin(
                    Expr::call(recv, "indexOf", vec![b0]),
                    ">=",
                    Expr::raw("0"),
                ));
            }
            return Some(Expr::call(recv, "contains", vec![b0]));
        }
        "starts_with" => {
            let arg = if matches!(arg0_ty.strip_refs(), Ty::Char) {
                Expr::call(Expr::raw("String"), "valueOf", vec![b0])
            } else {
                b0
            };
            return Some(Expr::call(recv, "startsWith", vec![arg]));
        }
        "ends_with" => {
            let arg = if matches!(arg0_ty.strip_refs(), Ty::Char) {
                Expr::call(Expr::raw("String"), "valueOf", vec![b0])
            } else {
                b0
            };
            return Some(Expr::call(recv, "endsWith", vec![arg]));
        }
        "find" | "rfind" => {
            let getter = if name == "find" {
                "indexOf"
            } else {
                "lastIndexOf"
            };
            let sv = simple(cx, recv, &Ty::Str, line, out);
            let idx = if matches!(arg0_ty.strip_refs(), Ty::Char | Ty::Str) {
                let av = simple(cx, b0, &arg0_ty, line, out);
                Expr::call(sv, getter, vec![av])
            } else {
                predicate_index(cx, recv_ast, &sv, b0, name == "find", line, out)
            };
            let n = push_local(cx, line, "int".into(), Some(idx), out, "idx");
            return Some(conditional(
                Expr::bin(Expr::name(n.clone()), ">=", Expr::raw("0")),
                opt_of(Expr::name(n.clone())),
                opt_empty(opt_inner(ret).as_ref()),
            ));
        }
        // Both halves of the pair are cut from the same original string.
        "split_once" | "rsplit_once" => {
            let sv = simple(cx, recv, &Ty::Str, line, out);
            let first = name == "split_once";
            let (found, plen) = if matches!(arg0_ty.strip_refs(), Ty::Fn { .. }) {
                let found = predicate_index(cx, recv_ast, &sv, b0, first, line, out);
                (found, Expr::raw("1"))
            } else {
                let pat = simple(cx, b0, &arg0_ty, line, out);
                let plen = pattern_len(&pat, &arg0_ty);
                let getter = if first { "indexOf" } else { "lastIndexOf" };
                (Expr::call(sv.clone(), getter, vec![pat]), plen)
            };
            let at = push_local(cx, line, "int".into(), Some(found), out, "at");
            let head = Expr::call(
                sv.clone(),
                "substring",
                vec![Expr::raw("0"), Expr::name(at.clone())],
            );
            let tail = Expr::call(
                sv,
                "substring",
                vec![Expr::bin(Expr::name(at.clone()), "+", plen)],
            );
            return Some(conditional(
                Expr::bin(Expr::name(at), ">=", Expr::raw("0")),
                opt_of(Expr::call(Expr::raw("Map"), "entry", vec![head, tail])),
                opt_empty(opt_inner(ret).as_ref()),
            ));
        }
        "replace" => {
            if let Some(chars) = chars {
                let to = match arg_asts.get(1).and_then(iter::literal_pattern) {
                    Some(t) if !t.contains(['$', '\\']) => b1,
                    _ => {
                        cx.import("java.util.regex.Matcher");
                        Expr::call(Expr::raw("Matcher"), "quoteReplacement", vec![b1])
                    }
                };
                let class = Expr::str_lit(&iter::char_class(&chars));
                return Some(Expr::call(recv, "replaceAll", vec![class, to]));
            }
            if matches!(arg0_ty.strip_refs(), Ty::Fn { .. }) {
                cx.hoist_in_lambda = true;
                let ty = "Function<Character, Boolean>".to_string();
                let pred = push_local(cx, line, ty, Some(b0), out, "pred");
                let to = render(&simple(cx, b1, &Ty::Str, line, out));
                let c = cx.fresh_param("c");
                cx.release_param(&c);
                let each =
                    format!("{c} -> {pred}.apply((char) {c}) ? {to} : Character.toString({c})");
                let parts = Expr::call(
                    Expr::call(recv, "chars", vec![]),
                    "mapToObj",
                    vec![Expr::raw(each)],
                );
                return Some(Expr::call(
                    parts,
                    "collect",
                    vec![Expr::raw("Collectors.joining()")],
                ));
            }
            return Some(Expr::call(
                recv,
                "replace",
                vec![char_arg(b0, &arg0_ty), b1],
            ));
        }
        // Java replaces every occurrence; count them with indexOf and the growing result.
        // An empty pattern inserts at every boundary, which indexOf cannot walk.
        "replacen" if empty_str_pat(arg_asts) => {
            return Some(cx.unsupported(_m.syntax(), "replacen with an empty pattern"));
        }
        "replacen" if matches!(arg0_ty.strip_refs(), Ty::Fn { .. }) => {
            return Some(cx.unsupported(_m.syntax(), "replacen by closure/char set"));
        }
        "replacen" => {
            let sv = simple(cx, recv, &Ty::Str, line, out);
            let pat = simple(cx, b0, &arg0_ty, line, out);
            let rep = simple(cx, b1, &Ty::Str, line, out);
            let n = simple(
                cx,
                args.get(2).cloned().unwrap_or_else(|| Expr::raw("1")),
                &Ty::Int(Int::Usize),
                line,
                out,
            );
            let (ps, ms, ns) = (render(&pat), render(&rep), render(&n));
            let r = cx.fresh("replaced");
            let k = cx.fresh("k");
            let from = cx.fresh("from");
            let at = cx.fresh("at");
            let plen = render(&pattern_len(&pat, &arg0_ty));
            push_raw(
                out,
                line,
                format!(
                    "String {r} = {}; for (int {k} = 0, {from} = 0; {k} < {ns}; {k}++) {{ int {at} = {r}.indexOf({ps}, {from}); \
                     if ({at} < 0) break; {r} = {r}.substring(0, {at}) + {ms} + {r}.substring({at} + {plen}); {from} = {at} + {ms}.length(); }}",
                    render(&sv)
                ),
            );
            return Some(Expr::name(r));
        }
        "trim" => return Some(Expr::call(recv, "strip", vec![])),
        // A literal char/str pattern: one `replaceAll`, the regex escaped here.
        // A char predicate: move the two ends inward while it holds.
        "trim_matches" | "trim_start_matches" | "trim_end_matches"
            if arg_asts.first().is_some_and(|a| {
                matches!(strip_parens(a), ast::Expr::ClosureExpr(_))
                    || matches!(cx.ty(a).strip_refs(), Ty::Fn { .. })
                    || iter::char_set(a).is_none()
                        && matches!(cx.ty(a).strip_refs(), Ty::Vec(e) if **e == Ty::Char)
            }) =>
        {
            cx.hoist_in_lambda = true;
            let sv = simple(cx, recv, &Ty::Str, line, out);
            let s = render(&sv);
            let b0 = match cx.ty(&arg_asts[0]).strip_refs() {
                Ty::Vec(_) => Expr::raw(format!("{}::contains", render(&b0))),
                _ => b0,
            };
            let pred = push_local(
                cx,
                line,
                "Function<Character, Boolean>".into(),
                Some(b0),
                out,
                "pred",
            );
            let (start, end) = (cx.fresh("start"), cx.fresh("end"));
            let mut code = format!("int {start} = 0, {end} = {s}.length();");
            if name != "trim_end_matches" {
                code += &format!(
                    " while ({start} < {end} && {pred}.apply({s}.charAt({start}))) {start}++;"
                );
            }
            if name != "trim_start_matches" {
                code += &format!(
                    " while ({end} > {start} && {pred}.apply({s}.charAt({end} - 1))) {end}--;"
                );
            }
            push_raw(out, line, code);
            return Some(Expr::call(
                sv,
                "substring",
                vec![Expr::name(start), Expr::name(end)],
            ));
        }
        "trim_matches" | "trim_start_matches" | "trim_end_matches" => {
            let pat = arg_asts.first()?;
            // `\z`: a `$` also matches before a final newline.
            let ends = |rep: &str| match name {
                "trim_matches" => format!("^{rep}|{rep}\\z"),
                "trim_start_matches" => format!("^{rep}"),
                _ => format!("{rep}\\z"),
            };
            let regex = if let Some(chars) = iter::char_set(pat) {
                Expr::str_lit(&ends(&format!("{}+", iter::char_class(&chars))))
            } else if let Some(lit) = iter::literal_pattern(pat) {
                if lit.is_empty() {
                    return Some(recv);
                }
                let esc: String = lit
                    .chars()
                    .map(|c| {
                        if c.is_alphanumeric() || c == '_' {
                            c.to_string()
                        } else {
                            format!("\\{c}")
                        }
                    })
                    .collect();
                let rep = if lit.chars().count() == 1 {
                    format!("{esc}+")
                } else {
                    format!("(?:{esc})+")
                };
                Expr::raw(crate::jir::java_string_literal(&ends(&rep)))
            } else {
                let p = match cx.ty(pat).strip_refs() {
                    Ty::Str => b0,
                    Ty::Char => Expr::call(Expr::raw("String"), "valueOf", vec![b0]),
                    _ => return None,
                };
                cx.import("java.util.regex.Pattern");
                cx.hoist_in_lambda = true;
                let p = render(&simple(cx, p, &Ty::Str, line, out));
                let quoted = format!("(?:\" + Pattern.quote({p}) + \")+");
                Expr::raw(format!("\"{}\"", ends(&quoted).replace("\\z", "\\\\z")))
            };
            return Some(Expr::call(
                recv,
                "replaceAll",
                vec![regex, Expr::str_lit("")],
            ));
        }
        "trim_start" => return Some(Expr::call(recv, "stripLeading", vec![])),
        "trim_end" => return Some(Expr::call(recv, "stripTrailing", vec![])),
        "to_uppercase" => {
            return Some(Expr::call(
                recv,
                "toUpperCase",
                vec![Expr::raw("Locale.ROOT")],
            ));
        }
        "to_lowercase" => {
            return Some(Expr::call(
                recv,
                "toLowerCase",
                vec![Expr::raw("Locale.ROOT")],
            ));
        }
        // ASCII letters only (`straße` keeps its `ß`), unlike Java's case mapping; simple mode
        // assumes ASCII text and keeps Java's.
        "to_ascii_uppercase"
        | "to_ascii_lowercase"
        | "make_ascii_uppercase"
        | "make_ascii_lowercase" => {
            let upper = name.ends_with("uppercase");
            let v = if crate::mode::simple() {
                Expr::call(
                    recv,
                    if upper { "toUpperCase" } else { "toLowerCase" },
                    vec![Expr::raw("Locale.ROOT")],
                )
            } else {
                super::super::fmt::file_helper(cx, ASCII_STR_HELPERS);
                Expr::static_call(
                    if upper { "ascii_upper" } else { "ascii_lower" },
                    vec![recv],
                )
            };
            if name.starts_with("to_") {
                return Some(v);
            }
            return Some(expr::place_assign(cx, recv_ast, "=", v, out));
        }
        "eq_ignore_ascii_case" if crate::mode::simple() => {
            return Some(Expr::call(recv, "equalsIgnoreCase", vec![b0]));
        }
        "eq_ignore_ascii_case" => {
            super::super::fmt::file_helper(cx, ASCII_STR_HELPERS);
            let lower = |e: Expr| Expr::static_call("ascii_lower", vec![e]);
            return Some(Expr::call(lower(recv), "equals", vec![lower(b0)]));
        }
        "is_ascii" => {
            lambda_params!(cx; c);
            return Some(Expr::call(
                Expr::call(recv, "chars", vec![]),
                "allMatch",
                vec![Expr::raw(format!("{c} -> {c} < 128"))],
            ));
        }
        "trim_ascii" | "trim_ascii_start" | "trim_ascii_end" => {
            super::super::fmt::file_helper(cx, ASCII_STR_HELPERS);
            let (start, end) = match name {
                "trim_ascii" => ("true", "true"),
                "trim_ascii_start" => ("true", "false"),
                _ => ("false", "true"),
            };
            return Some(Expr::static_call(
                "trim_ascii",
                vec![recv, Expr::raw(start), Expr::raw(end)],
            ));
        }
        // `trim_prefix` / `trim_suffix`: the text without the affix, or unchanged.
        "trim_prefix" | "trim_suffix" => {
            let sv = simple(cx, recv, &Ty::Str, line, out);
            let av = simple(cx, b0, &arg0_ty, line, out);
            let plen = pattern_len(&av, &arg0_ty);
            let av = char_arg(av, &arg0_ty);
            let len = Expr::call(sv.clone(), "length", vec![]);
            let (test, cut) = if name == "trim_prefix" {
                (
                    "startsWith",
                    Expr::call(sv.clone(), "substring", vec![plen]),
                )
            } else {
                (
                    "endsWith",
                    Expr::call(
                        sv.clone(),
                        "substring",
                        vec![Expr::raw("0"), Expr::bin(len, "-", plen)],
                    ),
                )
            };
            return Some(conditional(Expr::call(sv.clone(), test, vec![av]), cut, sv));
        }
        "strip_circumfix" => {
            let sv = simple(cx, recv, &Ty::Str, line, out);
            let pre = simple(cx, b0, &arg0_ty, line, out);
            let suf_ty = arg_asts.get(1).map(|a| cx.ty(a)).unwrap_or(Ty::Str);
            let suf = simple(cx, b1, &suf_ty, line, out);
            let (pl, sl) = (pattern_len(&pre, &arg0_ty), pattern_len(&suf, &suf_ty));
            let len = Expr::call(sv.clone(), "length", vec![]);
            let fits = Expr::bin(len.clone(), ">=", Expr::bin(pl.clone(), "+", sl.clone()));
            let cond = Expr::bin(
                Expr::bin(
                    Expr::call(sv.clone(), "startsWith", vec![char_arg(pre, &arg0_ty)]),
                    "&&",
                    Expr::call(sv.clone(), "endsWith", vec![char_arg(suf, &suf_ty)]),
                ),
                "&&",
                fits,
            );
            let inner = Expr::call(sv, "substring", vec![pl, Expr::bin(len, "-", sl)]);
            return Some(conditional(
                cond,
                opt_of(inner),
                opt_empty(opt_inner(ret).as_ref()),
            ));
        }
        // Char positions stand in for byte offsets (exact on ASCII text).
        "is_char_boundary" => {
            return Some(Expr::bin(b0, "<=", Expr::call(recv, "length", vec![])));
        }
        "floor_char_boundary" | "ceil_char_boundary" => {
            return Some(Expr::call(
                Expr::raw("Math"),
                "min",
                vec![b0, Expr::call(recv, "length", vec![])],
            ));
        }
        "into_string" => return Some(recv),
        // The older names of `trim_start_matches` / `trim_end_matches`.
        "trim_left_matches" | "trim_right_matches" => {
            let to = if name == "trim_left_matches" {
                "trim_start_matches"
            } else {
                "trim_end_matches"
            };
            return lower_str_method(cx, _m, recv_ast, recv, args, arg_asts, to, ret, line, out);
        }
        "into_boxed_bytes" => {
            return lower_str_method(
                cx, _m, recv_ast, recv, args, arg_asts, "as_bytes", ret, line, out,
            );
        }
        "get_mut" => {
            return lower_str_method(
                cx, _m, recv_ast, recv, args, arg_asts, "get", ret, line, out,
            );
        }
        "repeat" => return Some(Expr::call(recv, "repeat", vec![b0])),
        "cmp" => return Some(Expr::call(recv, "compareTo", vec![b0])),
        // Rust yields UTF-8 bytes; Java's char codes are the same values for ASCII.
        "as_bytes" => {
            return Some(bytes_of(recv));
        }
        // The user's own `From<&str>`.
        "into" if matches!(ret.strip_refs(), Ty::Adt { .. }) => return None,
        "as_str" | "as_ref" | "to_owned" | "to_string" | "clone" | "into" => return Some(recv),
        "parse" => return Some(parse_expr(cx, _m, recv, ret, line, out)),
        "get" => {
            if let Some(ast::Expr::RangeExpr(r)) = arg_asts.first() {
                return Some(str_get_range(cx, recv, r, ret, line, out));
            }
            return None;
        }
        "split_at" | "split_at_mut" | "split_at_checked" | "split_at_mut_checked" => {
            let s = simple(cx, recv, &Ty::Str, line, out);
            let i = simple(cx, b0, &Ty::Int(Int::Usize), line, out);
            let pair_ty = super::opt_inner(ret).unwrap_or_else(|| ret.strip_refs().clone());
            let a = Expr::call(s.clone(), "substring", vec![Expr::raw("0"), i.clone()]);
            let b = Expr::call(s.clone(), "substring", vec![i.clone()]);
            let pair = expr::tuple_expr(cx, &pair_ty, vec![a, b]);
            if !name.ends_with("_checked") {
                return Some(pair);
            }
            let ok = Expr::bin(i, "<=", Expr::call(s, "length", vec![]));
            return Some(conditional(ok, opt_of(pair), opt_empty(Some(&pair_ty))));
        }
        "strip_prefix" | "strip_suffix" => {
            let test = if name == "strip_prefix" {
                "startsWith"
            } else {
                "endsWith"
            };
            let sv = simple(cx, recv, &Ty::Str, line, out);
            let by_pred = matches!(arg0_ty.strip_refs(), Ty::Fn { .. });
            let (cond, plen) = if by_pred {
                let s = render(&sv);
                let at = if name == "strip_prefix" {
                    "0".to_string()
                } else {
                    format!("{s}.length() - 1")
                };
                let cond = format!(
                    "!{s}.isEmpty() && ((Predicate<Character>) {}).test({s}.charAt({at}))",
                    render(&b0)
                );
                (Expr::raw(cond), Expr::raw("1"))
            } else {
                let av = simple(cx, b0, &arg0_ty, line, out);
                let plen = pattern_len(&av, &arg0_ty);
                (
                    Expr::call(sv.clone(), test, vec![char_arg(av, &arg0_ty)]),
                    plen,
                )
            };
            let inner = if name == "strip_prefix" {
                Expr::call(sv.clone(), "substring", vec![plen])
            } else {
                Expr::call(
                    sv.clone(),
                    "substring",
                    vec![
                        Expr::raw("0"),
                        Expr::bin(Expr::call(sv.clone(), "length", vec![]), "-", plen),
                    ],
                )
            };
            return Some(conditional(
                cond,
                opt_of(inner),
                opt_empty(opt_inner(ret).as_ref()),
            ));
        }
        _ => {}
    }
    None
}

// The index of the first (or last) char the predicate accepts, or -1.
fn predicate_index(
    cx: &mut Cx,
    recv: &ast::Expr,
    sv: &Expr,
    pred: Expr,
    first: bool,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    cx.hoist_in_lambda = true;
    let ty = "Function<Character, Boolean>".to_string();
    let pred = push_local(cx, line, ty, Some(pred), out, "pred");
    // The scan's lambda can't read a local that is assigned again.
    let s = if cx.local_of_path(recv).is_some_and(|l| l.is_mut(cx.db)) {
        push_local(cx, line, "String".into(), Some(sv.clone()), out, "text")
    } else {
        render(sv)
    };
    let i = cx.fresh("i");
    let range = if first {
        format!("IntStream.range(0, {s}.length())")
    } else {
        format!("IntStream.iterate({s}.length() - 1, {i} -> {i} >= 0, {i} -> {i} - 1)")
    };
    Expr::raw(format!(
        "{range}.filter({i} -> {pred}.apply({s}.charAt({i}))).findFirst().orElse(-1)"
    ))
}

fn empty_str_pat(arg_asts: &[ast::Expr]) -> bool {
    matches!(
        arg_asts.first().map(strip_parens),
        Some(ast::Expr::Literal(l)) if matches!(
            l.kind(),
            ast::LiteralKind::String(s) if s.value().is_ok_and(|v| v.is_empty())
        )
    )
}

// Java's String methods that take a character pattern need a String in the mixed overloads.
fn char_arg(v: Expr, ty: &Ty) -> Expr {
    if matches!(ty.strip_refs(), Ty::Char) {
        Expr::call(Expr::raw("String"), "valueOf", vec![v])
    } else {
        v
    }
}

// Java expression for the pattern's length in chars: a char pattern is one long.
fn pattern_len(pat: &Expr, ty: &Ty) -> Expr {
    if matches!(ty.strip_refs(), Ty::Char) {
        Expr::raw("1")
    } else {
        Expr::call(pat.clone(), "length", vec![])
    }
}

// `s.get(a..b)` is `None` outside the string, where `substring` would throw.
fn str_get_range(
    cx: &mut Cx,
    recv: Expr,
    r: &ast::RangeExpr,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    let s = simple(cx, recv, &Ty::Str, line, out);
    let from = r
        .start()
        .map(|e| expr::lower_expr(cx, &e, out))
        .unwrap_or_else(|| Expr::raw("0"));
    let from = simple(cx, from, &Ty::Int(Int::Usize), line, out);
    let (to, open) = match r.end() {
        Some(e) => {
            let e = expr::lower_expr(cx, &e, out);
            let e = if r.op_kind() == Some(ast::RangeOp::Inclusive) {
                Expr::bin(e, "+", Expr::raw("1"))
            } else {
                e
            };
            (e, false)
        }
        None => (Expr::call(s.clone(), "length", vec![]), true),
    };
    // `length()` is pure, so an open end can stay inline; anything else is evaluated once.
    let to = if open {
        to
    } else {
        simple(cx, to, &Ty::Int(Int::Usize), line, out)
    };
    let bounds = Expr::bin(
        Expr::bin(
            Expr::bin(from.clone(), ">=", Expr::raw("0")),
            "&&",
            Expr::bin(from.clone(), "<=", to.clone()),
        ),
        "&&",
        Expr::bin(to.clone(), "<=", Expr::call(s.clone(), "length", vec![])),
    );
    let sub = Expr::call(s, "substring", vec![from, to]);
    conditional(bounds, opt_of(sub), opt_empty(opt_inner(ret).as_ref()))
}

// `s.parse::<T>().unwrap()` / `T::from_str_radix(..).unwrap()`: a Java parser that throws exactly
// where Rust's parse fails, so the panic (exit 101) survives without building the Result.
pub(super) enum DirectParse {
    // `parse::<String>()` can't fail.
    Identity,
    Call(&'static str),
    // The same for an integer: its parser may give another Java type.
    Int(Int),
    // u8/u16: no exact Java parser, so parse as int and reject what's out of range.
    Bounded(u32),
    // Into a type parameter: the parser the function was handed (simple mode).
    Apply(String),
}

pub(super) fn direct_parse(cx: &Cx, e: &ast::Expr) -> Option<DirectParse> {
    let Ty::Result(t, _) = cx.ty(e) else {
        return None;
    };
    // Simple mode: every parse throws on bad input, like a person would write it.
    if crate::mode::throws() {
        if let Ty::Param(p) = t.strip_refs() {
            return cx
                .suppliers
                .get(&(p.clone(), Need::Parse))
                .cloned()
                .map(DirectParse::Apply);
        }
        return simple_parser(&t);
    }
    let parent = ast::MethodCallExpr::cast(e.syntax().parent()?)?;
    if !matches!(method_name(&parent).as_str(), "unwrap" | "expect")
        || parent.receiver()?.syntax() != e.syntax()
    {
        return None;
    }
    match t.strip_refs() {
        Ty::Int(Int::U8) => Some(DirectParse::Bounded(255)),
        Ty::Int(Int::U16) => Some(DirectParse::Bounded(65535)),
        Ty::Int(i) => int_parse(*i, "").map(|_| DirectParse::Int(*i)),
        Ty::Str => Some(DirectParse::Identity),
        _ => None,
    }
}

// Simple mode's throwing parser for a concrete type.
fn simple_parser(t: &Ty) -> Option<DirectParse> {
    match t.strip_refs() {
        // The ranges are not checked, but `"-1"` is no unsigned number.
        Ty::Int(i) if i.is_unsigned() => Some(DirectParse::Call(match i.is_long() {
            true => "Long.parseUnsignedLong",
            false => "Integer.parseUnsignedInt",
        })),
        Ty::Int(i) if i.is_long() => Some(DirectParse::Call("Long.parseLong")),
        Ty::Int(_) => Some(DirectParse::Call("Integer.parseInt")),
        Ty::F64 => Some(DirectParse::Call("Double.parseDouble")),
        Ty::F32 => Some(DirectParse::Call("Float.parseFloat")),
        Ty::Bool => Some(DirectParse::Call("Boolean.parseBoolean")),
        Ty::Str => Some(DirectParse::Identity),
        _ => None,
    }
}

pub(super) fn lower_direct_parse(
    cx: &mut Cx,
    d: DirectParse,
    mut args: Vec<Expr>,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    match d {
        DirectParse::Identity => args.remove(0),
        DirectParse::Call(f) => Expr::static_call(f, args),
        DirectParse::Int(i) => {
            let args: Vec<String> = args.iter().map(render).collect();
            Expr::raw(int_parse(i, &args.join(", ")).expect("an integer with a parser"))
        }
        DirectParse::Apply(f) => Expr::call(Expr::name(f), "apply", args),
        // Simple mode skips the range check, like the other integer widths.
        DirectParse::Bounded(_) if crate::mode::simple() => {
            Expr::static_call("Integer.parseUnsignedInt", args)
        }
        DirectParse::Bounded(max) => {
            let v = cx.fresh("num");
            let call = render(&Expr::static_call("Integer.parseUnsignedInt", args));
            push_raw(
                out,
                line,
                format!(
                    "int {v} = {call}; if ({v} > {max}) throw new NumberFormatException(\"number too large to fit in target type\");"
                ),
            );
            Expr::name(v)
        }
    }
}

// Java's parser with the inputs and range of Rust's `parse` for that type.
pub(super) fn int_parse(i: Int, args: &str) -> Option<String> {
    Some(match i {
        Int::I8 => format!("(int) Byte.parseByte({args})"),
        Int::I16 => format!("(int) Short.parseShort({args})"),
        Int::I32 => format!("Integer.parseInt({args})"),
        Int::I64 => format!("Long.parseLong({args})"),
        Int::U32 => format!("Integer.toUnsignedLong(Integer.parseUnsignedInt({args}))"),
        Int::Usize => format!("Integer.parseUnsignedInt({args})"),
        Int::U64 | Int::Usize64 => format!("Long.parseUnsignedLong({args})"),
        _ => return None,
    })
}

pub(super) fn parse_expr(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv: Expr,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    let target = match ret.strip_refs() {
        Ty::Result(t, _) => (**t).clone(),
        _ => Ty::Other("?".into()),
    };
    if let Some(e) = generic_parse(cx, &target, recv.clone()) {
        return e;
    }
    // A user `FromStr` already returns the Result; the caller's unwrap/expect/? applies to it.
    if let Ty::Adt { java, .. } = target.strip_refs() {
        return Expr::static_call(format!("{java}.from_str"), vec![recv]);
    }
    if let Some(d) = direct_parse(cx, &ast::Expr::MethodCallExpr(m.clone())) {
        return lower_direct_parse(cx, d, vec![recv], line, out);
    }
    super::option::parse_result(cx, m.syntax(), recv, ret, &target, line, out)
}

// The value a `FnOnce() -> T` argument produces: `|| expr` inlines to `expr`.
fn supplied(f: Expr, value: &Ty) -> Expr {
    if let Expr::Lambda {
        params,
        body: crate::jir::LambdaBody::Expr(body),
    } = &f
        && params.is_empty()
    {
        return (**body).clone();
    }
    Expr::call(
        Expr::Cast(format!("Supplier<{}>", value.boxed()), Box::new(f)),
        "get",
        vec![],
    )
}

// Exact mode's `parse::<T>()` into a type parameter: the handed-down parser builds the Result.
pub(super) fn generic_parse(cx: &Cx, target: &Ty, input: Expr) -> Option<Expr> {
    let Ty::Param(p) = target.strip_refs() else {
        return None;
    };
    let f = cx.suppliers.get(&(p.clone(), Need::Parse))?;
    Some(Expr::call(Expr::name(f.clone()), "apply", vec![input]))
}

// The parser a caller hands a generic `parse::<T>()` for a concrete `T`: Java's throwing parser in
// simple mode, a lambda building the exact Result otherwise.
pub(crate) fn parser_arg(cx: &mut Cx, ty: &Ty, node: &ra_ap_syntax::SyntaxNode) -> Option<Expr> {
    let ty = ty.strip_refs();
    // A user `FromStr`: its own `from_str`, throwing in throws mode.
    if let Ty::Adt { java, .. } = ty {
        if crate::mode::throws() {
            return Some(Expr::raw(format!("{java}::from_str")));
        }
        let err = Ty::Other("ParseIntError".into()).boxed();
        if err != "Object" {
            return None;
        }
        let s = cx.fresh_param("s");
        cx.release_param(&s);
        let e = cx.fresh_param("e");
        cx.release_param(&e);
        return Some(Expr::raw(format!(
            "{s} -> {java}.from_str({s}).<Object>map_err({e} -> {e})"
        )));
    }
    let s = cx.fresh_param("s");
    let line = cx.line(node);
    let mut body = Vec::new();
    let value = if crate::mode::throws() {
        match ty {
            Ty::Char => Expr::call(Expr::name(s.clone()), "charAt", vec![Expr::raw("0")]),
            t => {
                let d = simple_parser(t)?;
                if let DirectParse::Call(f) = d {
                    cx.release_param(&s);
                    return Some(Expr::raw(f.replacen('.', "::", 1)));
                }
                lower_direct_parse(cx, d, vec![Expr::name(s.clone())], line, &mut body)
            }
        }
    } else {
        match ty {
            Ty::Str => {
                cx.needs_result = true;
                Expr::raw(format!("new Ok<>({s})"))
            }
            Ty::Int(_) | Ty::Big(_) | Ty::F32 | Ty::F64 | Ty::Bool | Ty::Char => {
                let ret = Ty::Result(
                    Box::new(ty.clone()),
                    Box::new(Ty::Other("ParseIntError".into())),
                );
                super::option::parse_value(
                    cx,
                    node,
                    Expr::name(s.clone()),
                    &ret,
                    ty,
                    line,
                    &mut body,
                )
            }
            _ => return None,
        }
    };
    cx.release_param(&s);
    let body = if body.is_empty() {
        LambdaBody::Expr(Box::new(value))
    } else {
        body.push(Stmt::new(line, StmtKind::Return(Some(value))));
        LambdaBody::Block(crate::jir::Block {
            stmts: body,
            close_line: line,
        })
    };
    Some(Expr::Lambda {
        params: vec![s],
        body,
    })
}
