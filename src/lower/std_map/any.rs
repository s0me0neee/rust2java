// `dyn Any` is a Java `Object`: a downcast tests the runtime class. Rust types that share a class
// (`i32`/`u32`, `String`/`&str`, every `Vec`) can't be told apart, so asking for one of them is
// only accepted when no other one is ever stored as `dyn Any`.

use std::collections::HashSet;

use ra_ap_hir::HirDisplay;
use ra_ap_syntax::{AstNode, ast, ast::HasGenericArgs};

use super::*;
use crate::lower::{calls, generics, strip_parens};

// The type behind references and smart pointers.
fn pointee<'db>(cx: &Cx<'_, 'db>, ty: &ra_ap_hir::Type<'db>) -> ra_ap_hir::Type<'db> {
    let mut t = ty.strip_references();
    while t
        .as_adt()
        .is_some_and(|a| matches!(a.name(cx.db).as_str(), "Box" | "Rc" | "Arc" | "Pin"))
    {
        let Some(inner) = t.type_arguments().next().map(|i| i.strip_references()) else {
            break;
        };
        t = inner;
    }
    t
}

fn is_any<'db>(cx: &Cx<'_, 'db>, ty: &ra_ap_hir::Type<'db>) -> bool {
    pointee(cx, ty)
        .as_dyn_trait()
        .is_some_and(|t| t.name(cx.db).as_str() == "Any")
}

fn rust_name<'db>(cx: &Cx<'_, 'db>, ty: &ra_ap_hir::Type<'db>) -> String {
    let target = cx.module.krate(cx.db).to_display_target(cx.db);
    ty.display(cx.db, target)
        .to_string()
        .replace("'static ", "")
        .replace("'_ ", "")
}

// `List<Integer>` -> `List`.
fn erased(java: &str) -> String {
    java.split('<').next().unwrap_or(java).to_string()
}

// Every type the crate turns into a `dyn Any`: its Rust name and Java class.
fn sources(cx: &Cx) -> HashSet<(String, String)> {
    let roots: Vec<_> = crate::frontend::package_modules(cx.db)
        .into_iter()
        .map(|m| m.definition_source(cx.db))
        .filter(|s| matches!(s.value, ra_ap_hir::ModuleSource::SourceFile(_)))
        .map(|s| cx.sema.parse(s.file_id.original_file(cx.db)))
        .collect();
    let nodes: Vec<_> = roots
        .iter()
        .flat_map(|r| cx.expanded_descendants(r.syntax()))
        .collect();
    let mut found = Vec::new();
    let mut generic_fns = HashSet::new();
    for e in nodes.iter().cloned().filter_map(ast::Expr::cast) {
        let Some(info) = cx.sema.type_of_expr(&e) else {
            continue;
        };
        let cast_to_any = matches!(&e, ast::Expr::CastExpr(_)) && is_any(cx, &info.original);
        let from = if cast_to_any {
            let ast::Expr::CastExpr(c) = &e else { continue };
            match c.expr().and_then(|i| cx.sema.type_of_expr(&i)) {
                Some(i) => i.original,
                None => continue,
            }
        } else if info.adjusted.as_ref().is_some_and(|a| is_any(cx, a)) {
            info.original.clone()
        } else {
            continue;
        };
        if is_any(cx, &from) {
            continue;
        }
        let from = pointee(cx, &from);
        if from.as_type_param(cx.db).is_some() {
            let f = e.syntax().ancestors().find_map(ast::Fn::cast);
            generic_fns.extend(f.and_then(|f| cx.sema.to_def(&f)));
        } else {
            found.push(from);
        }
    }
    // `fn show<T: Any>(t: &T)` stores whatever its callers pass.
    if !generic_fns.is_empty() {
        for n in &nodes {
            found.extend(
                generics::call_types(cx, n, &generic_fns)
                    .into_iter()
                    .map(|t| pointee(cx, &t)),
            );
        }
    }
    found
        .iter()
        .map(|t| (rust_name(cx, t), erased(&cx.convert(t).boxed())))
        .collect()
}

pub(super) fn method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    _recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let name = key.rsplit("::").next()?;
    if !matches!(name, "downcast_ref" | "downcast_mut" | "downcast" | "is") {
        return None;
    }
    let (target, v) = tested(cx, m, out)?;
    let Some(t) = target else { return Some(v) };
    let v = simple(
        cx,
        v,
        &Ty::Other("dyn Any".into()),
        cx.line(m.syntax()),
        out,
    );
    let test = instance_of(&v, &t);
    let cast = Expr::Cast(t.boxed(), Box::new(v.clone()));
    let e = ast::Expr::MethodCallExpr(m.clone());
    let unwrapped = matches!(consumed_by(cx, &e).as_deref(), Some("unwrap" | "expect"));
    Some(match name {
        "is" => test,
        "downcast" => {
            if unwrapped {
                return Some(cast);
            }
            cx.needs_result = true;
            let wrap = |t: &str, v: Expr| Expr::New {
                ty: t.into(),
                args: vec![v],
            };
            let (ok, err) = (wrap("Ok<>", cast), wrap("Err<>", v));
            Expr::Ternary(Box::new(test), Box::new(ok), Box::new(err))
        }
        _ => {
            let some = Expr::call(Expr::raw("Optional"), "of", vec![cast]);
            if unwrapped {
                return Some(some);
            }
            let none = Expr::raw(format!("Optional.<{}>empty()", t.boxed()));
            Expr::Ternary(Box::new(test), Box::new(some), Box::new(none))
        }
    })
}

pub(crate) fn is_downcast_unwrap(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    method_name(m) == "downcast"
        && m.receiver()
            .and_then(|r| cx.sema.type_of_expr(&r))
            .is_some_and(|t| is_any(cx, &t.original))
}

fn instance_of(v: &Expr, t: &Ty) -> Expr {
    let boxed = t.boxed();
    let class = match boxed.split_once('<') {
        Some((c, args)) => {
            let n = args.matches(',').count() + 1;
            format!("{c}<{}>", vec!["?"; n].join(", "))
        }
        None => boxed,
    };
    Expr::InstanceOf(Box::new(v.clone()), class)
}

// The type asked for and the value tested. The type is `None` after a diagnostic; the whole result
// is `None` when this isn't a downcast of a `dyn Any`.
fn tested(cx: &mut Cx, m: &ast::MethodCallExpr, out: &mut Vec<Stmt>) -> Option<(Option<Ty>, Expr)> {
    let recv = m.receiver()?;
    let recv_ty = cx.sema.type_of_expr(&recv)?.original;
    if !is_any(cx, &recv_ty) {
        return None;
    }
    let f = cx.sema.resolve_method_call(m)?;
    if calls::is_local_fn(cx, f) {
        return None;
    }
    let bad = |cx: &mut Cx, what: &str| Some((None, cx.unsupported(m.syntax(), what)));
    // A thread's panic payload is the Java exception, not the Rust message.
    if rust_name(cx, &recv_ty).contains("Send") {
        return bad(cx, "downcast of a `dyn Any + Send`");
    }
    let arg = m.generic_arg_list()?.generic_args().next();
    let Some(ast::GenericArg::TypeArg(arg)) = arg else {
        return bad(cx, "downcast without an explicit type");
    };
    let Some(target) = arg.ty().and_then(|t| cx.sema.resolve_type(&t)) else {
        return bad(cx, "downcast to this type");
    };
    let ty = cx.convert(&target);
    let boxed = ty.boxed();
    // Java boxes the literals of these as `Integer`.
    let narrow = matches!(boxed.as_str(), "Byte" | "Short");
    if narrow || !ty.is_nameable() || matches!(ty.strip_refs(), Ty::Param(_) | Ty::Fn { .. }) {
        return bad(cx, "downcast to this type");
    }
    let name = rust_name(cx, &target);
    if cx.any_sources.is_none() {
        cx.any_sources = Some(sources(cx));
    }
    let clash = cx
        .any_sources
        .iter()
        .flatten()
        .filter(|(n, j)| *n != name && *j == erased(&boxed))
        .map(|(n, _)| n.clone())
        .min();
    if let Some(other) = clash {
        let what = format!(
            "downcast to `{name}` when a `{other}` is also stored as `dyn Any` (both are Java `{}`)",
            erased(&boxed)
        );
        return bad(cx, &what);
    }
    let v = expr::lower_expr(cx, &recv, out);
    Some((Some(ty), v))
}

// `if let Some(x) = v.downcast_ref::<T>()` (or `Ok(x) = v.downcast::<T>()`): the test, and what `x`
// is. A Java pattern variable would be a boxed number, so numbers are unboxed in the body.
pub(crate) fn condition(
    cx: &mut Cx,
    init: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Option<(Expr, Expr)> {
    let ast::Expr::MethodCallExpr(m) = strip_parens(init) else {
        return None;
    };
    if !matches!(
        method_name(&m).as_str(),
        "downcast_ref" | "downcast_mut" | "downcast"
    ) {
        return None;
    }
    let (Some(ty), v) = tested(cx, &m, out)? else {
        return None;
    };
    let v = simple(
        cx,
        v,
        &Ty::Other("dyn Any".into()),
        cx.line(m.syntax()),
        out,
    );
    let cast = Expr::Cast(ty.strip_refs().java(), Box::new(v.clone()));
    Some((instance_of(&v, &ty), cast))
}
