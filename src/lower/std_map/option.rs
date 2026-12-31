// Std Option and Result methods.

use super::*;
use crate::jir::{Arm, ArmBody, Block};
use crate::lower::stmt;
use ra_ap_syntax::SyntaxNode;

// Hook for std free functions (`key` as built by `calls::std_fn_key`, e.g. `Rc::new`).
pub(super) fn fn_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    ret: &Ty,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    if key.ends_with("::from_str")
        && let Ty::Result(target, _) = ret.strip_refs()
        && matches!(target.strip_refs(), Ty::Param(_))
    {
        let target = (**target).clone();
        let input = expr::call_args(cx, c, out).into_iter().next()?;
        return super::text::generic_parse(cx, &target, input);
    }
    // `i32::from_str(s)` is `s.parse::<i32>()`.
    if key.ends_with("::from_str")
        && let Ty::Result(target, _) = ret.strip_refs()
        && matches!(
            target.strip_refs(),
            Ty::Int(_) | Ty::Big(_) | Ty::F32 | Ty::F64 | Ty::Bool | Ty::Char
        )
    {
        let target = (**target).clone();
        let line = cx.line(c.syntax());
        let input = expr::call_args(cx, c, out).into_iter().next()?;
        return Some(parse_result(cx, c.syntax(), input, ret, &target, line, out));
    }
    None
}

// Hook for std methods, before the receiver is lowered (`key` like `RefCell::borrow`).
pub(super) fn method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let _ = (cx, m, recv_ty, key, out);
    None
}

fn lambda_call(lambda: Expr, ret: &Ty) -> Expr {
    // `|| expr` is the expression itself: it runs inside the caller's own lambda anyway.
    if let Expr::Lambda {
        params,
        body: LambdaBody::Expr(body),
    } = &lambda
        && params.is_empty()
    {
        return (**body).clone();
    }
    Expr::call(
        Expr::Cast(format!("Supplier<{}>", ret.boxed()), Box::new(lambda)),
        "get",
        vec![],
    )
}

fn debug_lambda(cx: &mut Cx, ty: &Ty, base: &str) -> Expr {
    let name = cx.fresh(base);
    let body = crate::lower::fmt::debug(cx, Expr::name(name.clone()), ty);
    Expr::Lambda {
        params: vec![name],
        body: LambdaBody::Expr(Box::new(body)),
    }
}

fn result_types(cx: &Cx, e: &ast::Expr) -> Option<(Ty, Ty)> {
    match cx.ty(e).strip_refs() {
        Ty::Result(ok, err) => Some(((**ok).clone(), (**err).clone())),
        _ => None,
    }
}

fn is_parse_error(ty: &Ty) -> bool {
    matches!(ty.strip_refs(), Ty::Other(n)
        if crate::ty::is_parse_error_name(n))
}

// ---- Option ----------------------------------------------------------------------------------

// `cond ? Optional.of(v) : Optional.empty()`, as `(cond, v)`.
pub(crate) fn guarded_some(e: &Expr) -> Option<(Expr, Expr)> {
    let Expr::Ternary(cond, some, none) = e else {
        return None;
    };
    if !matches!(&**none, Expr::Raw(r) if r.starts_with("Optional.") && r.ends_with("empty()")) {
        return None;
    }
    let Expr::Call {
        recv: Some(o),
        name,
        args,
    } = &**some
    else {
        return None;
    };
    (matches!(&**o, Expr::Raw(r) if r == "Optional") && name.ends_with("of") && args.len() == 1)
        .then(|| ((**cond).clone(), args[0].clone()))
}

pub(super) fn lower_option_method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ast: &ast::Expr,
    recv: Expr,
    args: Vec<Expr>,
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let b0 = args.first().cloned().unwrap_or_else(|| Expr::raw("null"));
    let inner = opt_inner_from_recv(m, cx);
    if matches!(name, "unwrap" | "expect")
        && let ast::Expr::MethodCallExpr(next) = recv_ast
        && crate::lower::iter::is_unwrapped_next(cx, next)
    {
        return Some(recv);
    }
    // Simple mode: a nullable value (`m.get(k)`, `q.poll()`) is used as is; `null` is "None".
    if crate::mode::simple()
        && let Expr::Call {
            recv: Some(r),
            name: wrap,
            args: wrapped,
        } = &recv
        && matches!(r.as_ref(), Expr::Raw(c) if c == "Optional")
        && wrap == "ofNullable"
        && wrapped.len() == 1
    {
        let v = wrapped[0].clone();
        match name {
            "unwrap" | "expect" => return Some(v),
            "is_some" => return Some(Expr::bin(v, "!=", Expr::raw("null"))),
            "is_none" => return Some(Expr::bin(v, "==", Expr::raw("null"))),
            _ => {}
        }
    }
    // Simple mode: `cond ? Optional.of(v) : Optional.empty()` (`v.get(i)`, `it.next()`) taken
    // apart on the spot: `parts.next().unwrap_or("")` is `parts.hasNext() ? parts.next() : ""`.
    if crate::mode::simple()
        && let Some((cond, v)) = guarded_some(&recv)
    {
        // `it.next().is_some()` still has to advance the iterator.
        let pure = !render(&v).contains("next(");
        let fallback = match name {
            "unwrap_or" => Some(b0.clone()),
            "unwrap_or_default" => Some(default_value_cx(
                cx,
                &inner.clone().unwrap_or(Ty::Other("?".into())),
            )),
            "unwrap_or_else" => match &b0 {
                Expr::Lambda {
                    params,
                    body: LambdaBody::Expr(b),
                } if params.is_empty() => Some((**b).clone()),
                _ => None,
            },
            _ => None,
        };
        match name {
            "unwrap" | "expect" => return Some(v),
            "is_some" if pure => return Some(cond),
            "is_none" if pure => return Some(Expr::Unary("!", Box::new(cond))),
            _ if fallback.is_some() => return Some(conditional(cond, v, fallback?)),
            _ => {}
        }
    }
    // Simple mode: `Optional.of(e).orElseThrow()` is `e`, and so is `a.partial_cmp(&b).unwrap()`'s
    // `(nan ? Optional.empty() : Optional.of(compare))` (NaN left to Java's total order).
    if crate::mode::simple() && matches!(name, "unwrap" | "unwrap_unchecked" | "expect") {
        let of = |e: &Expr| match e {
            Expr::Call {
                recv: Some(o),
                name,
                args,
            } if name == "of"
                && args.len() == 1
                && matches!(&**o, Expr::Raw(r) if r == "Optional") =>
            {
                Some(args[0].clone())
            }
            _ => None,
        };
        let some = match &recv {
            Expr::Ternary(_, empty, value) if matches!(&**empty, Expr::Raw(r) if r.starts_with("Optional.")) => {
                of(value)
            }
            other => of(other),
        };
        if some.is_some() {
            return some;
        }
    }
    match name {
        "is_some" => Some(Expr::call(recv, "isPresent", vec![])),
        "is_none" => Some(Expr::call(recv, "isEmpty", vec![])),
        "unwrap" | "unwrap_unchecked" => Some(Expr::call(recv, "orElseThrow", vec![])),
        "expect" => {
            let msg = Expr::New {
                ty: "RuntimeException".into(),
                args: vec![b0],
            };
            Some(Expr::call(
                recv,
                "orElseThrow",
                vec![Expr::Lambda {
                    params: vec![],
                    body: LambdaBody::Expr(Box::new(msg)),
                }],
            ))
        }
        "unwrap_or" => Some(Expr::call(recv, "orElse", vec![b0])),
        "unwrap_or_else" => Some(Expr::call(recv, "orElseGet", vec![b0])),
        "unwrap_or_default" => Some(Expr::call(
            recv,
            "orElse",
            vec![default_value_cx(
                cx,
                &inner.unwrap_or(Ty::Other("?".into())),
            )],
        )),
        "map" if matches!(ret.strip_refs(), Ty::Option(t) if **t == Ty::Unit) => {
            if discarded(m) {
                return Some(Expr::call(recv, "ifPresent", vec![b0]));
            }
            Some(Expr::call(recv, "map", vec![yielding_unit(cx, b0, line)]))
        }
        "map" | "and_then" | "filter" => {
            let java = if name == "and_then" { "flatMap" } else { name };
            Some(Expr::call(recv, java, vec![b0]))
        }
        "map_or" => {
            // Rust: map_or(default, f)
            let mapped = Expr::call(recv, "map", vec![b1_of(&args)]);
            Some(Expr::call(mapped, "orElse", vec![b0]))
        }
        "or" => Some(Expr::call(
            recv,
            "or",
            vec![Expr::Lambda {
                params: vec![],
                body: LambdaBody::Expr(Box::new(b0)),
            }],
        )),
        "or_else" => Some(Expr::call(recv, "or", vec![b0])),
        // Simple mode: the missing value throws right away.
        "ok_or" | "ok_or_else" if crate::mode::throws() => {
            let err_ty = arg_asts(m)
                .first()
                .map(|a| crate::lower::throws::payload_ty(cx, a))
                .unwrap_or(Ty::Other("?".into()));
            let err = match (name, b0) {
                (
                    "ok_or_else",
                    Expr::Lambda {
                        params,
                        body: LambdaBody::Expr(b),
                    },
                ) if params.is_empty() => *b,
                ("ok_or_else", f) => Expr::call(f, "get", vec![]),
                (_, e) => e,
            };
            let thrown = crate::lower::throws::exception_of(cx, err, &err_ty);
            Some(Expr::call(
                recv,
                "orElseThrow",
                vec![Expr::Lambda {
                    params: vec![],
                    body: LambdaBody::Expr(Box::new(thrown)),
                }],
            ))
        }
        "ok_or" => {
            cx.needs_result = true;
            let v = cx.fresh("v");
            let result_ty = result_java(ret);
            let mapped = Expr::call(
                recv,
                format!("<{result_ty}>map"),
                vec![Expr::raw(ok_of(&v, inner.as_ref()))],
            );
            Some(Expr::call(
                mapped,
                "orElse",
                vec![Expr::raw(format!("new Err<>({})", render(&b0)))],
            ))
        }
        "ok_or_else" => {
            cx.needs_result = true;
            let v = cx.fresh("v");
            let err_ty = match ret.strip_refs() {
                Ty::Result(_, e) => (**e).clone(),
                _ => Ty::Other("?".into()),
            };
            let mapped = Expr::call(
                recv,
                format!("<{}>map", result_java(ret)),
                vec![Expr::raw(ok_of(&v, inner.as_ref()))],
            );
            let fallback = lambda_call(b0, &err_ty);
            Some(Expr::call(
                mapped,
                "orElseGet",
                vec![Expr::Lambda {
                    params: vec![],
                    body: LambdaBody::Expr(Box::new(Expr::New {
                        ty: "Err<>".into(),
                        args: vec![fallback],
                    })),
                }],
            ))
        }
        // `OnceCell::get` / `get_mut` / `into_inner` (a `OnceCell` is an `Optional`).
        "as_ref" | "as_mut" | "as_deref" | "as_deref_mut" | "get" | "get_mut" | "into_inner" => {
            Some(recv)
        }
        "cloned" | "copied" => Some(cloned(cx, m, recv)),
        // `OnceCell::set`: `Err(v)` when already set.
        "set" => {
            cx.needs_result = true;
            let t = inner.clone().unwrap_or(Ty::Other("?".into()));
            let v = Expr::name(push_local(
                cx,
                line,
                stmt::decl_type(&t),
                Some(b0),
                out,
                "value",
            ));
            let res_ty = format!("Result<Void, {}>", t.boxed());
            let res = push_local(
                cx,
                line,
                res_ty.clone(),
                Some(Expr::Ternary(
                    Box::new(Expr::call(recv.clone(), "isPresent", vec![])),
                    Box::new(Expr::New {
                        ty: "Err<>".into(),
                        args: vec![v.clone()],
                    }),
                    Box::new(Expr::raw("new Ok<>(null)")),
                )),
                out,
                "set",
            );
            assign_if(
                cx,
                recv_ast,
                &format!("{}.isEmpty()", render(&recv)),
                opt_of(v),
                line,
                out,
            );
            Some(Expr::name(res))
        }
        "as_slice" | "as_mut_slice" => Some(Expr::call(
            Expr::call(recv, "stream", vec![]),
            "toList",
            vec![],
        )),
        "map_or_default" => {
            let mapped = Expr::call(recv, "map", vec![b0]);
            Some(Expr::call(
                mapped,
                "orElse",
                vec![default_value_cx(cx, ret)],
            ))
        }
        // `Some((a, b))` -> `(Some(a), Some(b))`.
        "unzip" => {
            let Ty::Tuple(parts) = ret.strip_refs() else {
                return None;
            };
            let inner: Vec<Ty> = parts
                .iter()
                .map(|p| match p {
                    Ty::Option(t) => (**t).clone(),
                    t => t.clone(),
                })
                .collect();
            let pair = Ty::Tuple(inner.clone());
            let o = simple(cx, recv, &Ty::Option(Box::new(pair)), line, out);
            let class = crate::tuples::named(&inner).map_or("Map.Entry".to_string(), |n| n.name);
            let half = |i: usize| {
                let get = crate::tuples::accessor(&inner, i);
                Expr::call(o.clone(), "map", vec![Expr::raw(format!("{class}::{get}"))])
            };
            let (a, b) = (half(0), half(1));
            Some(expr::tuple_expr(cx, ret, vec![a, b]))
        }
        // `Optional<T> taken = o.filter(p); if (taken.isPresent()) o = Optional.empty();`
        "take_if" => {
            let ty = opt_local_ty(cx, recv_ast);
            let n = push_local(
                cx,
                line,
                ty,
                Some(Expr::call(recv, "filter", vec![b0])),
                out,
                "taken",
            );
            assign_if(
                cx,
                recv_ast,
                &format!("{n}.isPresent()"),
                Expr::raw("Optional.empty()"),
                line,
                out,
            );
            Some(Expr::name(n))
        }
        // `Option<Result<T, E>>` -> `Result<Option<T>, E>`.
        "transpose" => {
            let Ty::Result(ok, err) = ret.strip_refs() else {
                return None;
            };
            cx.needs_result = true;
            // `Optional.of(new Ok<>(3))` infers `Ok<Integer, Object>`; a typed local fixes it.
            let recv = match recv {
                Expr::Name(_) => recv,
                _ if cx.lambda_depth > 0 => recv,
                _ => {
                    let Ty::Option(value) = ok.strip_refs() else {
                        return None;
                    };
                    let opt = Ty::Option(Box::new(Ty::Result(value.clone(), err.clone())));
                    let ty = stmt::decl_type_explicit(&opt);
                    Expr::name(push_local(cx, line, ty, Some(recv), out, "opt"))
                }
            };
            let r = cx.fresh("r");
            let mapped = Expr::call(
                recv,
                format!("<Result<{}, {}>>map", ok.boxed(), err.boxed()),
                vec![Expr::raw(format!("{r} -> {r}.map(Optional::of)"))],
            );
            Some(Expr::call(
                mapped,
                "orElseGet",
                vec![Expr::raw("() -> new Ok<>(Optional.empty())")],
            ))
        }
        "flatten" => {
            // `Option<Option<T>>`: `orElse` yields the contained `Option<T>`; its type parameter
            // target-types the empty argument.
            Some(Expr::call(
                recv,
                "orElse",
                vec![Expr::raw("Optional.empty()")],
            ))
        }
        "replace" => {
            let p = expr::lower_expr(cx, recv_ast, out);
            let ty = opt_local_ty(cx, recv_ast);
            let n = push_local(cx, line, ty, Some(p), out, "prev");
            let assign = expr::place_assign(cx, recv_ast, "=", opt_of(b0), out);
            out.push(Stmt::new(line, StmtKind::Expr(assign)));
            Some(Expr::name(n))
        }
        "take" => {
            let p = expr::lower_expr(cx, recv_ast, out);
            let ty = opt_local_ty(cx, recv_ast);
            let n = push_local(cx, line, ty, Some(p), out, "taken");
            // The target's declared type supplies the witness here.
            let assign = expr::place_assign(cx, recv_ast, "=", Expr::raw("Optional.empty()"), out);
            out.push(Stmt::new(line, StmtKind::Expr(assign)));
            Some(Expr::name(n))
        }
        "insert" => {
            let assign = expr::place_assign(cx, recv_ast, "=", opt_of(b0), out);
            out.push(Stmt::new(line, StmtKind::Expr(assign)));
            Some(Expr::call(recv, "get", vec![]))
        }
        "get_or_insert" | "get_or_insert_with" | "get_or_insert_default" | "get_or_init" => {
            let ty = inner.clone().unwrap_or(Ty::Other("?".into()));
            let value = match (name, arg_asts(m).first()) {
                ("get_or_insert", _) => b0,
                ("get_or_insert_default", _) => default_value_cx(cx, &ty),
                (_, Some(a)) => {
                    super::coll::ctor_value(cx, a, &ty, out).unwrap_or_else(|| lambda_call(b0, &ty))
                }
                _ => lambda_call(b0, &ty),
            };
            // `if (o.isEmpty()) o = Optional.of(v);`, then the value is `o.get()`.
            assign_if(
                cx,
                recv_ast,
                &format!("{}.isEmpty()", render(&recv)),
                opt_of(value),
                line,
                out,
            );
            Some(Expr::call(recv, "get", vec![]))
        }
        "is_some_and" => {
            let mapped = Expr::call(recv, "map", vec![b0]);
            Some(Expr::call(mapped, "orElse", vec![Expr::raw("false")]))
        }
        "is_none_or" => {
            let mapped = Expr::call(recv, "map", vec![b0]);
            Some(Expr::call(mapped, "orElse", vec![Expr::raw("true")]))
        }
        "map_or_else" => {
            // Rust: map_or_else(default_fn, f)
            let mapped = Expr::call(recv, "map", vec![b1_of(&args)]);
            Some(Expr::call(mapped, "orElseGet", vec![b0]))
        }
        "zip" => {
            let b = m
                .arg_list()
                .and_then(|l| l.args().next())
                .and_then(|e| match cx.ty(&e).strip_refs() {
                    Ty::Option(t) => Some((**t).clone()),
                    _ => None,
                })
                .unwrap_or(Ty::Other("?".into()));
            // Hoisted when not simple, so the argument is still evaluated eagerly like Rust's.
            let other = simple(cx, b0, &Ty::Option(Box::new(b)), line, out);
            let x = cx.fresh("x");
            let y = cx.fresh("y");
            let entry = Expr::call(
                Expr::raw("Map"),
                "entry",
                vec![Expr::name(x.clone()), Expr::name(y.clone())],
            );
            let nested = Expr::call(
                other,
                "map",
                vec![Expr::Lambda {
                    params: vec![y],
                    body: LambdaBody::Expr(Box::new(entry)),
                }],
            );
            Some(Expr::call(
                recv,
                "flatMap",
                vec![Expr::Lambda {
                    params: vec![x],
                    body: LambdaBody::Expr(Box::new(nested)),
                }],
            ))
        }
        "and" => {
            let b = match ret.strip_refs() {
                Ty::Option(t) => (**t).clone(),
                _ => Ty::Other("?".into()),
            };
            let other = simple(cx, b0, &Ty::Option(Box::new(b)), line, out);
            let x = cx.fresh("x");
            Some(Expr::call(
                recv,
                "flatMap",
                vec![Expr::Lambda {
                    params: vec![x],
                    body: LambdaBody::Expr(Box::new(other)),
                }],
            ))
        }
        "xor" => {
            let inner = inner.unwrap_or(Ty::Other("?".into()));
            let r = simple(cx, recv, &Ty::Option(Box::new(inner.clone())), line, out);
            let other = simple(cx, b0, &Ty::Option(Box::new(inner.clone())), line, out);
            let r_has = Expr::call(r.clone(), "isPresent", vec![]);
            let o_has = Expr::call(other.clone(), "isPresent", vec![]);
            let some = Expr::Ternary(Box::new(r_has.clone()), Box::new(r), Box::new(other));
            Some(Expr::Ternary(
                Box::new(Expr::bin(r_has, "!=", o_has)),
                Box::new(some),
                Box::new(opt_empty(Some(&inner))),
            ))
        }
        "inspect" => {
            let r = simple(
                cx,
                recv,
                &Ty::Option(Box::new(inner.unwrap_or(Ty::Other("?".into())))),
                line,
                out,
            );
            out.push(Stmt::new(
                line,
                StmtKind::Expr(Expr::call(r.clone(), "ifPresent", vec![b0])),
            ));
            Some(r)
        }
        "iter" | "iter_mut" => Some(Expr::call(recv, "stream", vec![])),
        _ => None,
    }
}

fn b1_of(args: &[Expr]) -> Expr {
    args.get(1).cloned().unwrap_or_else(|| Expr::raw("null"))
}

pub(super) fn opt_inner_of(cx: &Cx, e: &ast::Expr) -> Option<Ty> {
    opt_inner(&cx.ty(e))
}

pub(super) fn opt_inner_from_recv(m: &ast::MethodCallExpr, cx: &Cx) -> Option<Ty> {
    m.receiver().and_then(|r| opt_inner_of(cx, &r))
}

// `m.get(&k).cloned()`: a new object when the crate changes such values in place.
fn cloned(cx: &mut Cx, m: &ast::MethodCallExpr, recv: Expr) -> Expr {
    use crate::lower::copies;
    let inner = cx
        .sema
        .type_of_expr(&ast::Expr::MethodCallExpr(m.clone()))
        .and_then(|t| t.original.type_arguments().next());
    let Some(t) = inner.filter(|t| copies::fresh(cx, t)) else {
        return recv;
    };
    // `Optional<ArrayList<..>>` is fine for a plain `unwrap()` or a declared target.
    let chained = m
        .syntax()
        .parent()
        .and_then(ast::MethodCallExpr::cast)
        .is_some_and(|p| {
            !matches!(
                method_name(&p).as_str(),
                "unwrap" | "expect" | "unwrap_or_default"
            )
        });
    copies::map_each(cx, recv, &t, chained)
}

// ---- Result ----------------------------------------------------------------------------------

pub(super) fn lower_result_method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ast: &ast::Expr,
    recv: Expr,
    recv_stmts: std::ops::Range<usize>,
    args: Vec<Expr>,
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let b0 = args.first().cloned().unwrap_or_else(|| Expr::raw("null"));
    // A line of a line-mode stdin `lines()` stream is a plain String at runtime.
    if matches!(name, "unwrap" | "expect") && super::io::phantom_line_result(cx, recv_ast) {
        return Some(recv);
    }
    // A `read_to_string()` receiver already lowered to the unwrapped value when it saw
    // the `.unwrap()` call; pass it through.
    if matches!(name, "unwrap" | "expect") && is_unwrapped_source(cx, recv_ast) {
        return Some(recv);
    }
    if crate::mode::throws() {
        return crate::lower::throws::result_method(
            cx, m, recv_ast, recv, recv_stmts, args, name, ret, line, out,
        );
    }
    let types = result_types(cx, recv_ast);
    let ok_ty = types
        .as_ref()
        .map(|(t, _)| t.clone())
        .unwrap_or(Ty::Other("?".into()));
    let err_ty = types
        .as_ref()
        .map(|(_, e)| e.clone())
        .unwrap_or(Ty::Other("?".into()));
    match name {
        "is_ok" => Some(Expr::call(recv, "is_ok", vec![])),
        "is_err" => Some(Expr::call(recv, "is_err", vec![])),
        "ok" => Some(Expr::call(recv, "ok", vec![])),
        "err" => Some(Expr::call(recv, "err", vec![])),
        // The added Debug text lands on stderr only, so a parse error can use the plain overload.
        "unwrap" if is_parse_error(&err_ty) => Some(Expr::call(recv, "unwrap", vec![])),
        "expect" if is_parse_error(&err_ty) => Some(Expr::call(recv, "expect", vec![b0])),
        "unwrap" => Some(Expr::call(
            recv,
            "unwrap",
            vec![debug_lambda(cx, &err_ty, "err_value")],
        )),
        "expect" => Some(Expr::call(
            recv,
            "expect",
            vec![b0, debug_lambda(cx, &err_ty, "err_value")],
        )),
        "unwrap_err" => Some(Expr::call(recv, "unwrap_err", vec![])),
        "expect_err" => Some(Expr::call(
            recv,
            "expect_err",
            vec![b0, debug_lambda(cx, &ok_ty, "ok_value")],
        )),
        // `x.or_else(e -> new Ok<>(0))` leaves the new error type to Java's inference, which picks Object.
        "and_then" | "or_else" => {
            let (unbound, new_ty) = match (name, ret.strip_refs()) {
                ("and_then", Ty::Result(ok, _)) => ("new Err<>(", ok),
                (_, Ty::Result(_, err)) => ("new Ok<>(", err),
                _ => return Some(Expr::call(recv, name, vec![b0])),
            };
            let witness = render(&b0).contains(unbound) && new_ty.is_nameable();
            let method = if witness {
                format!("<{}>{name}", new_ty.boxed())
            } else {
                name.to_string()
            };
            Some(Expr::call(recv, &method, vec![b0]))
        }
        "map" | "map_err" => Some(Expr::call(recv, name, vec![b0])),
        "unwrap_or" => Some(Expr::call(recv, "unwrap_or", vec![b0])),
        "unwrap_or_else" => Some(Expr::call(recv, "unwrap_or_else", vec![b0])),
        // `map_or(d, f)` / `map_or_else(fe, f)`: map the Ok value, then fall back on Err.
        "map_or" | "map_or_else" => {
            let f = args.get(1).cloned()?;
            let mapped = Expr::call(recv, "map", vec![f]);
            let fallback = if name == "map_or" {
                "unwrap_or"
            } else {
                "unwrap_or_else"
            };
            Some(Expr::call(mapped, fallback, vec![b0]))
        }
        "unwrap_or_default" => Some(Expr::call(
            recv,
            "unwrap_or",
            vec![default_value_cx(cx, &ok_ty)],
        )),
        "is_ok_and" => {
            let mapped = Expr::call(recv, "map", vec![b0]);
            Some(Expr::call(mapped, "unwrap_or", vec![Expr::raw("false")]))
        }
        "is_err_and" => {
            let err = Expr::call(recv, "err", vec![]);
            let mapped = Expr::call(err, "map", vec![b0]);
            Some(Expr::call(mapped, "orElse", vec![Expr::raw("false")]))
        }
        "inspect_err" | "inspect" => Some(Expr::call(recv, name, vec![b0])),
        // The new type parameter as a witness: `new Ok<>(0)` alone would make it `Object`.
        "and" | "or" => {
            let witness = match (name, ret.strip_refs()) {
                ("and", Ty::Result(u, _)) if u.is_nameable() => format!("<{}>", u.boxed()),
                ("or", Ty::Result(_, f)) if f.is_nameable() => format!("<{}>", f.boxed()),
                _ => String::new(),
            };
            Some(Expr::call(recv, format!("{witness}{name}"), vec![b0]))
        }
        "map_or_default" => {
            let mapped = Expr::call(recv, "map", vec![b0]);
            Some(Expr::call(
                mapped,
                "unwrap_or",
                vec![default_value_cx(cx, ret)],
            ))
        }
        "iter" | "iter_mut" => Some(Expr::call(Expr::call(recv, "ok", vec![]), "stream", vec![])),
        "flatten" => {
            let x = cx.fresh("inner");
            Some(Expr::call(
                recv,
                "and_then",
                vec![Expr::Lambda {
                    params: vec![x.clone()],
                    body: LambdaBody::Expr(Box::new(Expr::name(x))),
                }],
            ))
        }
        "transpose" => transpose(cx, recv, ret, line, out),
        "cloned" | "copied" => Some(cloned(cx, m, recv)),
        "clone" | "as_ref" | "as_mut" | "as_deref" | "as_deref_mut" => Some(recv),
        _ => None,
    }
}

// `Result<Option<T>, E>` -> `Optional<Result<T, E>>`.
fn transpose(cx: &mut Cx, recv: Expr, ret: &Ty, line: u32, out: &mut Vec<Stmt>) -> Option<Expr> {
    let (ok, err) = match ret.strip_refs() {
        Ty::Option(t) => match t.strip_refs() {
            Ty::Result(a, b) => ((**a).clone(), (**b).clone()),
            _ => return None,
        },
        _ => return None,
    };
    let name = cx.fresh("transposed");
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: stmt::decl_type_explicit(ret),
            name: name.clone(),
            init: None,
        },
    ));
    let o = cx.fresh("o");
    let e = cx.fresh("e");
    let v = cx.fresh("v");
    let mapped = Expr::raw(format!(
        "{}.<Result<{}, {}>>map({v} -> new Ok<>({v}))",
        render(&Expr::name(o.clone())),
        ok.boxed(),
        err.boxed()
    ));
    let arms = vec![
        Arm {
            line,
            label: format!("Ok(var {o})"),
            body: ArmBody::Expr(Expr::Assign(
                Box::new(Expr::name(name.clone())),
                "=",
                Box::new(mapped),
            )),
        },
        Arm {
            line,
            label: format!("Err(var {e})"),
            body: ArmBody::Expr(Expr::Assign(
                Box::new(Expr::name(name.clone())),
                "=",
                Box::new(opt_of(Expr::New {
                    ty: "Err<>".into(),
                    args: vec![Expr::name(e)],
                })),
            )),
        },
    ];
    out.push(Stmt::new(line, StmtKind::Switch { scrut: recv, arms }));
    Some(Expr::name(name))
}

pub(super) fn is_unwrapped_source(cx: &Cx, recv_ast: &ast::Expr) -> bool {
    match recv_ast {
        ast::Expr::CallExpr(c) if super::ptr::is_try_unwrap(cx, c) => true,
        ast::Expr::MethodCallExpr(mc) if super::any::is_downcast_unwrap(cx, mc) => true,
        ast::Expr::MethodCallExpr(mc) => {
            matches!(
                method_name(mc).as_str(),
                "read_line" | "read_to_string" | "read_to_end" | "write_all" | "write" | "flush"
            ) || (method_name(mc) == "open" && super::fs::is_open_options(mc))
                || super::ptr::is_lock_call(cx, mc)
                || (method_name(mc) == "parse" && super::text::direct_parse(cx, recv_ast).is_some())
                || (method_name(mc) == "read"
                    && mc.receiver().is_some_and(|r| {
                        matches!(cx.ty(&r).strip_refs(), Ty::Other(n)
                            if matches!(n.as_str(), "Stdin" | "StdinLock" | "BufReader" | "File"))
                    }))
        }
        // `write!`/`writeln!` perform the write and hand back a dummy `Ok`.
        ast::Expr::MacroExpr(m) => m.macro_call().is_some_and(|mc| {
            matches!(
                super::super::macros::macro_name(&mc).as_str(),
                "write" | "writeln"
            )
        }),
        ast::Expr::CallExpr(c) => {
            let text = c
                .expr()
                .map(|e| e.syntax().text().to_string())
                .unwrap_or_default();
            (text.ends_with("from_str_radix") && super::text::direct_parse(cx, recv_ast).is_some())
                || text.ends_with("read_to_string")
                || text.ends_with("from_utf8")
                || text.ends_with("from_utf8_mut")
                || text.ends_with("fs::write")
                || text.ends_with("write")
                || text.ends_with("File::open")
                || text.ends_with("File::create")
                || text.ends_with("read_dir")
                || super::fs::UNWRAPPED_FNS.iter().any(|f| text.ends_with(f))
        }
        _ => false,
    }
}

// ---- parse errors ----------------------------------------------------------------------------

// Parses into the Rust error text, so `{}` matches rustc; `{:?}` maps it back to the kind.
// `.ok()`, `.unwrap_or(..)`, `if let Ok(x)`, `Err(_)` arms and `|_|` closures never read the error.
fn error_discarded(node: &SyntaxNode) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    if let Some(p) = ast::MethodCallExpr::cast(parent.clone()) {
        return p.receiver().is_some_and(|r| r.syntax() == node)
            && match method_name(&p).as_str() {
                "ok" | "is_ok" | "is_err" | "unwrap_or" | "unwrap_or_default" => true,
                "map_err" | "unwrap_or_else" => closure_ignores_arg(&p),
                _ => false,
            };
    }
    if let Some(le) = ast::LetExpr::cast(parent.clone()) {
        return le
            .pat()
            .is_some_and(|p| match tuple_struct_name(&p).as_deref() {
                Some("Ok") => true,
                Some("Err") => pat_binds_nothing(&p),
                _ => false,
            });
    }
    ast::MatchExpr::cast(parent).is_some_and(|me| match_discards_error(&me))
}

// The first arm that can match `Err` decides whether the error value is ever read.
fn match_discards_error(me: &ast::MatchExpr) -> bool {
    let Some(list) = me.match_arm_list() else {
        return false;
    };
    for arm in list.arms() {
        let Some(p) = arm.pat() else {
            return false;
        };
        if tuple_struct_name(&p).as_deref() == Some("Ok") {
            continue;
        }
        return arm.guard().is_none()
            && tuple_struct_name(&p).as_deref() == Some("Err")
            && pat_binds_nothing(&p);
    }
    false
}

fn tuple_struct_name(p: &ast::Pat) -> Option<String> {
    let ast::Pat::TupleStructPat(tp) = p else {
        return None;
    };
    let path = tp.path()?;
    path.segment()?.name_ref().map(|n| n.text().to_string())
}

fn pat_binds_nothing(p: &ast::Pat) -> bool {
    match p {
        ast::Pat::TupleStructPat(tp) => tp
            .fields()
            .all(|f| matches!(f, ast::Pat::WildcardPat(_) | ast::Pat::RestPat(_))),
        ast::Pat::WildcardPat(_) | ast::Pat::RestPat(_) => true,
        _ => false,
    }
}

fn closure_ignores_arg(m: &ast::MethodCallExpr) -> bool {
    let Some(ast::Expr::ClosureExpr(c)) = m.arg_list().and_then(|l| l.args().next()) else {
        return false;
    };
    c.param_list()
        .and_then(|pl| pl.params().next())
        .and_then(|p| p.pat())
        .is_some_and(|p| matches!(p, ast::Pat::WildcardPat(_)))
}

// `node` is the `s.parse()` / `T::from_str(s)` call.
pub(super) fn parse_result(
    cx: &mut Cx,
    node: &SyntaxNode,
    input: Expr,
    ret: &Ty,
    target: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    cx.pending_name = cx.take_let_target(node);
    let e = parse_result_inner(cx, node, input, ret, target, line, out);
    cx.pending_name = None;
    e
}

// The parse alone, without naming its Result after a `let` (for a parser lambda's body).
pub(super) fn parse_value(
    cx: &mut Cx,
    node: &SyntaxNode,
    input: Expr,
    ret: &Ty,
    target: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    parse_result_inner(cx, node, input, ret, target, line, out)
}

fn parse_result_inner(
    cx: &mut Cx,
    node: &SyntaxNode,
    input: Expr,
    ret: &Ty,
    target: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    match target.strip_refs() {
        Ty::Int(i) | Ty::Big(i) => {
            let exact = !error_discarded(node);
            parse_int(cx, input, ret, *i, None, exact, line, out)
        }
        Ty::F32 | Ty::F64 => parse_float(
            cx,
            input,
            ret,
            target.strip_refs() == &Ty::F32,
            !error_discarded(node),
            line,
            out,
        ),
        // Exactly `true` or `false`, case included.
        Ty::Bool => {
            cx.needs_result = true;
            let ty = result_java(ret);
            let name = cx.result_name();
            let s = cx.fresh("s");
            push_raw(
                out,
                line,
                format!(
                    "String {s} = {}; {ty} {name} = {s}.equals(\"true\") || {s}.equals(\"false\") ? new Ok<>({s}.equals(\"true\")) : new Err<>(new NumberFormatException(\"provided string was not `true` or `false`\"));",
                    render(&input)
                ),
            );
            Expr::name(name)
        }
        // Exactly one char (a code point; one outside the BMP is unsupported).
        Ty::Char => {
            cx.needs_result = true;
            let ty = result_java(ret);
            let name = cx.result_name();
            let s = cx.fresh("s");
            push_raw(
                out,
                line,
                format!(
                    "String {s} = {}; {ty} {name} = {s}.length() == 1 ? new Ok<>({s}.charAt(0)) : new Err<>(new NumberFormatException({s}.isEmpty() ? \"cannot parse char from empty string\" : \"too many characters in string\"));",
                    render(&input)
                ),
            );
            Expr::name(name)
        }
        _ => cx.unsupported(node, "`parse` to this type"),
    }
}

pub(super) fn parse_int(
    cx: &mut Cx,
    input: Expr,
    ret: &Ty,
    i: Int,
    radix: Option<Expr>,
    exact: bool,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    cx.needs_result = true;
    let big = matches!(i, Int::I128 | Int::U128);
    if !exact
        && radix.is_none()
        && !big
        && let Some(parsed) = super::text::int_parse(i, &render(&input))
    {
        let ty = result_java(ret);
        let res = cx.result_name();
        let ex = cx.fresh_param("ex");
        push_raw(
            out,
            line,
            format!(
                "{ty} {res}; try {{ {res} = new Ok<>({parsed}); }} catch (NumberFormatException {ex}) {{ {res} = new Err<>({ex}); }}"
            ),
        );
        cx.release_param(&ex);
        return Expr::name(res);
    }
    // The input is read more than once; a plain name or literal needs no copy.
    let s = if super::is_simple(&input) {
        render(&input)
    } else {
        let s = cx.fresh("text");
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: "String".into(),
                name: s.clone(),
                init: Some(input),
            },
        ));
        s
    };
    let ty = result_java(ret);
    let res = cx.result_name();
    let raw = cx.fresh_param("num");
    let ex = cx.fresh_param("ex");
    if big {
        let e = parse_big(cx, &s, &ty, &res, &raw, &ex, i, radix, exact);
        push_raw(out, line, e);
        cx.release_param(&ex);
        cx.release_param(&raw);
        return Expr::name(res);
    }
    let parsed = match (&radix, i) {
        (Some(r), Int::U64 | Int::U128) => format!("Long.parseUnsignedLong({s}, {})", render(r)),
        (Some(r), _) => format!("Long.parseLong({s}, {})", render(r)),
        (None, Int::U64 | Int::U128) => format!("Long.parseUnsignedLong({s})"),
        (None, _) => format!("Long.parseLong({s})"),
    };
    // These parsers already reject everything outside Java's long, so no range check is needed.
    let full_long = matches!(i, Int::I64 | Int::I128 | Int::U64 | Int::U128);
    let (min, max, unsigned) = int_range(i);
    let value = if i.is_long() {
        narrow(Expr::raw(raw.clone()), i)
    } else {
        Expr::Cast(i.java().into(), Box::new(Expr::raw(raw.clone())))
    };
    let ok = if full_long {
        None
    } else if unsigned {
        Some(format!("{raw} >= 0 && {raw} <= {max}"))
    } else {
        Some(format!("{raw} >= {min} && {raw} <= {max}"))
    };
    let radix_val = radix.as_ref().and_then(|r| match r {
        Expr::Raw(text) => text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|v| (2..=36).contains(v)),
        _ => None,
    });
    let failure = if exact {
        int_error(&s, unsigned, radix_val, radix.is_some())
    } else {
        String::new()
    };
    let body = match &ok {
        Some(cond) => format!(
            "long {raw} = {parsed}; if ({cond}) {{ {res} = new Ok<>({}); }} else {{ {res} = new Err<>(new NumberFormatException({failure})); }}",
            render(&value)
        ),
        None => format!("{res} = new Ok<>({parsed});"),
    };
    push_raw(
        out,
        line,
        format!(
            "{ty} {res}; try {{ {body} }} catch (NumberFormatException {ex}) {{ {res} = new Err<>(new NumberFormatException({failure})); }}"
        ),
    );
    cx.release_param(&ex);
    cx.release_param(&raw);
    Expr::name(res)
}

pub(super) fn parse_float(
    cx: &mut Cx,
    input: Expr,
    ret: &Ty,
    f32: bool,
    exact: bool,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    cx.needs_result = true;
    let ty = result_java(ret);
    let res = cx.result_name();
    let ex = cx.fresh_param("ex");
    let parser = if f32 {
        "Float.parseFloat"
    } else {
        "Double.parseDouble"
    };
    if !exact {
        push_raw(
            out,
            line,
            format!(
                "{ty} {res}; try {{ {res} = new Ok<>({parser}({})); }} catch (NumberFormatException {ex}) {{ {res} = new Err<>({ex}); }}",
                render(&input)
            ),
        );
        cx.release_param(&ex);
        return Expr::name(res);
    }
    // The input is read more than once; a plain name or literal needs no copy.
    let s = if super::is_simple(&input) {
        render(&input)
    } else {
        let s = cx.fresh("text");
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: "String".into(),
                name: s.clone(),
                init: Some(input),
            },
        ));
        s
    };
    let failure = format!(
        "({s}.isEmpty() ? \"cannot parse float from empty string\" : \"invalid float literal\")"
    );
    push_raw(
        out,
        line,
        format!(
            "{ty} {res}; try {{ {res} = new Ok<>({parser}({s})); }} catch (NumberFormatException {ex}) {{ {res} = new Err<>(new NumberFormatException({failure})); }}"
        ),
    );
    cx.release_param(&ex);
    Expr::name(res)
}

// `s.parse::<i128>()`: BigInteger also takes non-ASCII digits, so the text is checked first.
#[allow(clippy::too_many_arguments)]
fn parse_big(
    cx: &mut Cx,
    s: &str,
    ty: &str,
    res: &str,
    raw: &str,
    ex: &str,
    i: Int,
    radix: Option<Expr>,
    exact: bool,
) -> String {
    super::big::helpers(cx);
    let radix_arg = radix
        .as_ref()
        .map(|r| format!(", {}", render(r)))
        .unwrap_or_default();
    if !exact {
        return format!(
            "{ty} {res}; try {{ {res} = new Ok<>(new BigInteger({s}{radix_arg})); }} catch (NumberFormatException {ex}) {{ {res} = new Err<>({ex}); }}"
        );
    }
    let unsigned = i.is_unsigned();
    let radix_val = radix.as_ref().and_then(|r| match r {
        Expr::Raw(text) => text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|v| (2..=36).contains(v)),
        _ => None,
    });
    let digits = match (radix_val, radix.is_some()) {
        (Some(r), _) => digit_class(r),
        (None, true) => "0-9a-zA-Z".to_string(),
        (None, false) => "0-9".to_string(),
    };
    let sign = if unsigned { "[+]?" } else { "[+-]?" };
    let failure = int_error(s, unsigned, radix_val, radix.is_some());
    format!(
        "{ty} {res}; try {{ BigInteger {raw} = new BigInteger({s}{radix_arg}); if ({s}.matches(\"{sign}[{digits}]+\") && fits128({raw}, {})) {{ {res} = new Ok<>({raw}); }} else {{ {res} = new Err<>(new NumberFormatException({failure})); }} }} catch (NumberFormatException {ex}) {{ {res} = new Err<>(new NumberFormatException({failure})); }}",
        !unsigned
    )
}

fn digit_class(radix: u32) -> String {
    let lower: String = (0..radix)
        .filter_map(|d| char::from_digit(d, radix))
        .collect();
    let upper: String = lower
        .chars()
        .filter(|c| c.is_ascii_lowercase())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    format!("{lower}{upper}")
}

fn int_range(i: Int) -> (String, String, bool) {
    let max = super::num::int_max(i).to_string();
    let min = match i {
        Int::I8 => "-128".to_string(),
        Int::I16 => "-32768".to_string(),
        Int::I32 | Int::Isize => "Integer.MIN_VALUE".to_string(),
        Int::I64 | Int::I128 => "Long.MIN_VALUE".to_string(),
        _ => "0".to_string(),
    };
    let unsigned = i.is_unsigned();
    (min, max, unsigned)
}

fn int_error(s: &str, unsigned: bool, radix: Option<u32>, has_radix: bool) -> String {
    if let Some(r) = radix {
        let digits = digit_class(r);
        return if unsigned {
            format!(
                "({s}.isEmpty() ? \"cannot parse integer from empty string\" : ({s}.matches(\"[+{digits}]+\") ? \"number too large to fit in target type\" : \"invalid digit found in string\"))"
            )
        } else {
            format!(
                "({s}.isEmpty() ? \"cannot parse integer from empty string\" : ({s}.matches(\"[+-]?[{digits}]+\") ? ({s}.startsWith(\"-\") ? \"number too small to fit in target type\" : \"number too large to fit in target type\") : \"invalid digit found in string\"))"
            )
        };
    }
    if has_radix {
        return format!(
            "({s}.isEmpty() ? \"cannot parse integer from empty string\" : ({s}.matches(\"[+-]?[0-9a-zA-Z]+\") ? ({s}.startsWith(\"-\") ? ({}) : \"number too large to fit in target type\") : \"invalid digit found in string\"))",
            if unsigned {
                "\"invalid digit found in string\"".to_string()
            } else {
                "\"number too small to fit in target type\"".to_string()
            }
        );
    }
    if unsigned {
        format!(
            "({s}.isEmpty() ? \"cannot parse integer from empty string\" : ({s}.matches(\"[+]?[0-9]+\") ? \"number too large to fit in target type\" : \"invalid digit found in string\"))"
        )
    } else {
        format!(
            "({s}.isEmpty() ? \"cannot parse integer from empty string\" : ({s}.matches(\"[+-]?[0-9]+\") ? ({s}.startsWith(\"-\") ? \"number too small to fit in target type\" : \"number too large to fit in target type\") : \"invalid digit found in string\"))"
        )
    }
}

// `o.map(|x| println!("{x}"))`: Java's `map` needs a value back, the `()` stand-in.
fn yielding_unit(cx: &mut Cx, f: Expr, line: u32) -> Expr {
    let (params, mut stmts) = match f {
        Expr::Lambda { params, body } => match body {
            LambdaBody::Expr(b) => {
                let mut stmts = Vec::new();
                crate::lower::stmt::push_discard(cx, &mut stmts, line, *b);
                (params, stmts)
            }
            LambdaBody::Block(b) => (params, b.stmts),
        },
        f => {
            let x = cx.fresh("x");
            let call = Expr::call(f, "accept", vec![Expr::name(&x)]);
            (vec![x], vec![Stmt::new(line, StmtKind::Expr(call))])
        }
    };
    stmts.push(Stmt::new(line, StmtKind::Return(Some(Expr::str_lit("()")))));
    Expr::Lambda {
        params,
        body: LambdaBody::Block(Block {
            stmts,
            close_line: line,
        }),
    }
}

// `Some(())` holds a stand-in for the `()` that an `Ok(())` can hold as null.
fn ok_of(v: &str, inner: Option<&Ty>) -> String {
    match inner {
        Some(t) if *t.strip_refs() == Ty::Unit => format!("{v} -> new Ok<>(null)"),
        _ => format!("{v} -> new Ok<>({v})"),
    }
}
