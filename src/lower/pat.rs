// Patterns: match, if-let / while-let / let-chains, let-else, destructuring, `?`.

use std::collections::HashMap;

use ra_ap_hir::{Adt, Local, ModuleDef, PathResolution, StructKind};
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasName, ast::RangeItem};

use super::stmt::{self, Dest};
use super::{Cx, escape_keyword, expr, items};
use crate::jir::{Arm, ArmBody, Block, Expr, Stmt, StmtKind};
use crate::ty::Ty;

// A Rust binding created by a pattern. Extraction bindings need a `var name = value;` in the
// body; the others are Java pattern variables that the condition already introduces.
struct Bind {
    // Set when the binding must live in a one-element array.
    cell: Option<ast::IdentPat>,
    line: u32,
    rust: String,
    java: String,
    value: Expr,
    ty: Ty,
    extracted: bool,
}

#[derive(Default)]
struct PatLowering {
    binds: Vec<Bind>,
}

// Where Java puts the bindings of a pattern.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    // Condition and body share a scope (`if`, `when`): record patterns can carry the bindings.
    If,
    // Loop conditions and let-else: extract into locals, never into the condition.
    Extract,
    // `matches!`: throwaway names, nothing binds.
    Test,
}

// --- conditions (if let / while let / let chains) --------------------------------------------

// Lowers an `if`/`while` condition. Bindings introduced by `let` patterns are pushed to `binds`
// (placed at the start of the body); statements needed before the test go to `out`.
// `x` in `Some(x)` / `Ok(x)`.
fn some_or_ok(p: &ast::Pat) -> Option<ast::Pat> {
    let ast::Pat::TupleStructPat(tp) = p else {
        return None;
    };
    let path = tp.path()?.syntax().text().to_string();
    matches!(path.as_str(), "Some" | "Ok").then(|| tp.fields().next())?
}

pub fn lower_condition(
    cx: &mut Cx,
    cond: &ast::Expr,
    out: &mut Vec<Stmt>,
    binds: &mut Vec<Stmt>,
) -> Expr {
    if !expr::contains_let(cond) {
        return expr::lower_expr(cx, cond, out);
    }
    let in_while = cond
        .syntax()
        .parent()
        .is_some_and(|p| ast::WhileExpr::can_cast(p.kind()));
    let mode = if in_while { Mode::Extract } else { Mode::If };
    let parts = flatten_and(cond);
    let mut tests: Vec<Expr> = Vec::new();
    let mut all: Vec<Bind> = Vec::new();
    let mut aliased = false;
    for (i, part) in parts.iter().enumerate() {
        let ast::Expr::LetExpr(le) = part else {
            tests.push(expr::lower_expr(cx, part, out));
            continue;
        };
        let (Some(p), Some(init)) = (le.pat(), le.expr()) else {
            cx.unsupported(part.syntax(), "`let` expression without pattern or value");
            continue;
        };
        // `while let Some(x) = v.pop()`: test emptiness, pop in the body.
        // `if let Some(x) = v.get(i)` / `m.get(k)`: test the index/key, read in the body.
        if i + 1 == parts.len()
            && let Some((cond, bind)) =
                pop_idiom(cx, &p, &init).or_else(|| get_idiom(cx, &p, &init))
        {
            tests.push(cond);
            all.extend(bind);
            continue;
        }
        let first = i == 0;
        if first && let Some(test) = super::entry::condition(cx, &p, &init, out) {
            tests.push(test);
            continue;
        }
        if first && let Some(sub) = some_or_ok(&p) {
            if let Some((test, v)) = super::std_map::any::condition(cx, &init, out) {
                match (&sub, &test, &v) {
                    // `v instanceof P p`; a number is unboxed in the body instead.
                    (ast::Pat::IdentPat(ip), Expr::InstanceOf(e, class), Expr::Cast(t, _))
                        if class == t && !in_while =>
                    {
                        let name = cx.declare(&ident_name(ip));
                        tests.push(Expr::InstanceOf(e.clone(), format!("{class} {name}")));
                    }
                    _ => {
                        tests.push(test);
                        bind_pattern(cx, &sub, v, binds);
                    }
                }
                continue;
            }
        }
        let value = if first {
            match mut_element_condition(cx, &p, &init, false, out) {
                Some((test, true)) => {
                    tests.push(test);
                    continue;
                }
                Some((v, false)) => v,
                None if crate::mode::simple() && parts.len() == 1 => {
                    match nullable_some(cx, &p, &init, out, binds) {
                        Ok(test) => {
                            tests.push(test);
                            continue;
                        }
                        Err(v) => v,
                    }
                }
                None => chain_value(cx, &init, first, out, &mut tests),
            }
        } else {
            chain_value(cx, &init, first, out, &mut tests)
        };
        let mut lowered = PatLowering::default();
        let c = lower_pat(cx, &p, value, mode, &mut lowered);
        tests.extend(c);
        if i + 1 < parts.len() && !lowered.binds.is_empty() {
            if !aliased {
                cx.push_alias();
                aliased = true;
            }
            for b in &lowered.binds {
                cx.bind_alias(&b.rust, crate::emit::render_expr(&b.value));
            }
        }
        all.extend(lowered.binds);
    }
    if aliased {
        cx.pop_alias();
    }
    emit_binds(cx, &all, binds);
    and(tests).unwrap_or(Expr::raw("true"))
}

// The Optional value to match, or (`true`) in simple mode the test itself.
fn mut_element_condition(
    cx: &mut Cx,
    pat: &ast::Pat,
    init: &ast::Expr,
    want_value: bool,
    out: &mut Vec<Stmt>,
) -> Option<(Expr, bool)> {
    use ra_ap_syntax::ast::HasArgList;
    let ast::Pat::TupleStructPat(some) = pat else {
        return None;
    };
    if some
        .path()?
        .syntax()
        .text()
        .to_string()
        .rsplit("::")
        .next()?
        != "Some"
    {
        return None;
    }
    let ast::Pat::IdentPat(binding) = some.fields().next()? else {
        return None;
    };
    let Ty::Ref {
        mutable: true,
        inner,
    } = cx.pat_ty(&ast::Pat::IdentPat(binding.clone()))
    else {
        return None;
    };
    // A tuple is rebuilt on a field write, so it needs the slot to write back to as well.
    let tuple = crate::tuples::parts(&inner).is_some();
    if !super::is_cell_value_ty(&inner) && !tuple {
        return None;
    }
    let ast::Expr::MethodCallExpr(call) = super::strip_parens(init) else {
        return None;
    };
    let name = call.name_ref()?.text().to_string();
    let source = call.receiver()?;
    let map = matches!(cx.ty(&source).strip_refs(), Ty::Map { .. });
    if !matches!(cx.ty(&source).strip_refs(), Ty::Vec(_) | Ty::Map { .. })
        || !matches!(name.as_str(), "get_mut" | "first_mut" | "last_mut")
        || (map && name != "get_mut")
    {
        return None;
    }
    let local = cx.sema.to_def(&binding)?;
    // `v.get_mut(i - 1)` can go negative in Java; a literal or a `len()` can't.
    let index_ast_negative_possible = name == "get_mut"
        && !map
        && !call
            .arg_list()
            .and_then(|a| a.args().next())
            .is_some_and(|a| super::std_map::coll::non_negative(cx, &a, 3));
    let index_ast = if name == "get_mut" {
        let index = call.arg_list()?.args().next()?;
        if !map && !matches!(cx.ty(&index).strip_refs(), Ty::Int(_)) {
            return None;
        }
        Some(index)
    } else {
        None
    };
    let source = place(cx, &source, out);
    let simple = crate::mode::simple() && !want_value;
    let index = if let Some(index) = index_ast {
        // A literal index reads as itself; anything else is evaluated once.
        match super::strip_parens(&index) {
            ast::Expr::Literal(_) if simple => expr::lower_expr(cx, &index, out),
            _ => place(cx, &index, out),
        }
    } else if simple {
        // `first_mut` / `last_mut`: `0` / `v.size() - 1` read as they are.
        if name == "first_mut" {
            Expr::raw("0")
        } else {
            Expr::bin(
                Expr::call(source.clone(), "size", vec![]),
                "-",
                Expr::raw("1"),
            )
        }
    } else {
        let value = if name == "first_mut" {
            Expr::raw("0")
        } else {
            Expr::bin(
                Expr::call(source.clone(), "size", vec![]),
                "-",
                Expr::raw("1"),
            )
        };
        let index = cx.fresh("index");
        out.push(Stmt::new(
            cx.line(init.syntax()),
            StmtKind::Local {
                ty: "int".into(),
                name: index.clone(),
                init: Some(value),
            },
        ));
        Expr::name(index)
    };
    let get = Expr::call(source.clone(), "get", vec![index.clone()]);
    // Simple mode: the binding only names the slot, so the test is the slot's existence.
    if simple {
        let test = if map {
            Expr::call(source.clone(), "containsKey", vec![index.clone()])
        } else if name != "get_mut" || matches!(&index, Expr::Raw(r) if r == "0") {
            Expr::Unary("!", Box::new(Expr::call(source.clone(), "isEmpty", vec![])))
        } else {
            let mut t = Expr::bin(
                index.clone(),
                "<",
                Expr::call(source.clone(), "size", vec![]),
            );
            if index_ast_negative_possible {
                t = Expr::bin(Expr::bin(index.clone(), ">=", Expr::raw("0")), "&&", t);
            }
            t
        };
        let kind = if map {
            super::ElemAliasKind::Map
        } else {
            super::ElemAliasKind::List
        };
        cx.elem_aliases.insert(
            local,
            (
                crate::emit::render_expr(&source),
                crate::emit::render_expr(&index),
                kind,
            ),
        );
        return Some((test, true));
    }
    let value = if map {
        Expr::call(Expr::raw("Optional"), "ofNullable", vec![get])
    } else {
        Expr::Ternary(
            Box::new(Expr::bin(
                Expr::bin(index.clone(), ">=", Expr::raw("0")),
                "&&",
                Expr::bin(
                    index.clone(),
                    "<",
                    Expr::call(source.clone(), "size", vec![]),
                ),
            )),
            Box::new(Expr::call(Expr::raw("Optional"), "of", vec![get])),
            Box::new(Expr::raw(format!("Optional.<{}>empty()", inner.boxed()))),
        )
    };
    let temp = cx.fresh("value");
    out.push(Stmt::new(
        cx.line(init.syntax()),
        StmtKind::Local {
            ty: format!("Optional<{}>", inner.boxed()),
            name: temp.clone(),
            init: Some(value),
        },
    ));
    cx.elem_aliases.insert(
        local,
        (
            crate::emit::render_expr(&source),
            crate::emit::render_expr(&index),
            if map {
                super::ElemAliasKind::Map
            } else {
                super::ElemAliasKind::List
            },
        ),
    );
    Some((Expr::name(temp), false))
}

// Value for one `let` component of a chain, evaluated exactly once.
fn chain_value(
    cx: &mut Cx,
    init: &ast::Expr,
    first: bool,
    out: &mut Vec<Stmt>,
    tests: &mut Vec<Expr>,
) -> Expr {
    let line = cx.line(init.syntax());
    let v = expr::lower_expr(cx, init, out);
    let ty = cx.ty(init);
    if is_place(&v) {
        return v;
    }
    let hint = super::name_hint(init).unwrap_or_else(|| "val".into());
    if first {
        let tmp = cx.fresh(&hint);
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: stmt::decl_type(&ty),
                name: tmp.clone(),
                init: Some(v),
            },
        ));
        return Expr::name(tmp);
    }
    // Later components must stay inside the test: earlier components may guard this one.
    let tmp = cx.fresh(&hint);
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: stmt::decl_type_explicit(&ty),
            name: tmp.clone(),
            init: None,
        },
    ));
    let assign = Expr::Assign(Box::new(Expr::name(tmp.clone())), "=", Box::new(v));
    tests.push(assign_test(assign, &ty));
    Expr::name(tmp)
}

// Simple mode: `match opt { Some(x) => a, None => b }` as an if/else, with `x` a nullable local
// when the option is `Optional.ofNullable(e)` (a map lookup, a poll).
fn option_match(cx: &mut Cx, m: &ast::MatchExpr, dest: &Dest, out: &mut Vec<Stmt>) -> bool {
    let (Some(scrut), Some(list)) = (m.expr(), m.match_arm_list()) else {
        return false;
    };
    if !matches!(cx.ty(&scrut).strip_refs(), Ty::Option(t) if t.is_nameable()) {
        return false;
    }
    let arms: Vec<ast::MatchArm> = list.arms().collect();
    if arms.len() != 2 || arms.iter().any(|a| a.guard().is_some()) {
        return false;
    }
    let is_some = |a: &ast::MatchArm| match a.pat() {
        Some(ast::Pat::TupleStructPat(tp)) => {
            tp.path().is_some_and(|q| q.syntax().text() == "Some")
                && tp.fields().count() == 1
                && tp.fields().all(|f| match f {
                    ast::Pat::IdentPat(ip) => ip.pat().is_none() && !cx.binding_captured(&ip),
                    ast::Pat::WildcardPat(_) => true,
                    _ => false,
                })
        }
        _ => false,
    };
    let is_none = |a: &ast::MatchArm| match a.pat() {
        Some(ast::Pat::WildcardPat(_)) => true,
        Some(ast::Pat::IdentPat(ip)) => ip.syntax().text() == "None",
        Some(ast::Pat::PathPat(pp)) => pp.syntax().text() == "None",
        _ => false,
    };
    let (some, none) = if is_some(&arms[0]) && is_none(&arms[1]) {
        (&arms[0], &arms[1])
    } else if is_some(&arms[1]) && is_none(&arms[0]) {
        (&arms[1], &arms[0])
    } else {
        return false;
    };
    let line = cx.line(m.syntax());
    let close = cx.end_line(m.syntax());
    let Some(some_pat) = some.pat() else {
        return false;
    };
    cx.push_scope();
    let mut pre_binds = Vec::new();
    let test = match nullable_some(cx, &some_pat, &scrut, out, &mut pre_binds) {
        Ok(test) => (test, pre_binds),
        Err(opt) => {
            let mut binds = Vec::new();
            if let ast::Pat::TupleStructPat(tp) = &some_pat
                && let Some(ast::Pat::IdentPat(ip)) = tp.fields().next()
            {
                bind_pattern(
                    cx,
                    &ast::Pat::IdentPat(ip),
                    Expr::call(opt.clone(), "get", vec![]),
                    &mut binds,
                );
            }
            (Expr::call(opt, "isPresent", vec![]), binds)
        }
    };
    let (cond, mut then) = test;
    if let Some(e) = some.expr() {
        stmt::lower_to_dest(cx, &e, dest, &mut then);
    }
    cx.pop_scope();
    let mut els = Vec::new();
    if let Some(e) = none.expr() {
        stmt::lower_to_dest(cx, &e, dest, &mut els);
    }
    out.push(Stmt::new(
        line,
        StmtKind::If {
            cond,
            then: Block {
                stmts: then,
                close_line: close,
            },
            els: (!els.is_empty()).then(|| {
                Box::new(Stmt::new(
                    line,
                    StmtKind::Block(Block {
                        stmts: els,
                        close_line: close,
                    }),
                ))
            }),
        },
    ));
    true
}

// Simple mode: `if let Some(x) = m.get(k)` as `Item x = m.get(k); if (x != null)` when the
// value lowers to `Optional.ofNullable(e)`. `Err` hands back the value for the generic path.
fn nullable_some(
    cx: &mut Cx,
    p: &ast::Pat,
    init: &ast::Expr,
    out: &mut Vec<Stmt>,
    binds: &mut Vec<Stmt>,
) -> Result<Expr, Expr> {
    let line = cx.line(init.syntax());
    let v = expr::lower_expr(cx, init, out);
    let bind = match p {
        ast::Pat::TupleStructPat(tp) if tp.path().is_some_and(|q| q.syntax().text() == "Some") => {
            let mut fields = tp.fields();
            match (fields.next(), fields.next()) {
                (Some(ast::Pat::IdentPat(ip)), None)
                    if ip.pat().is_none()
                        && !cx.binding_captured(&ip)
                        && super::slots::pattern_alias(cx, &ip).is_none() =>
                {
                    ip.name()
                }
                _ => None,
            }
        }
        _ => None,
    };
    let inner = match &v {
        Expr::Call {
            recv: Some(r),
            name,
            args,
        } if matches!(r.as_ref(), Expr::Raw(c) if c == "Optional")
            && name == "ofNullable"
            && args.len() == 1 =>
        {
            Some(args[0].clone())
        }
        _ => None,
    };
    let elem = match cx.ty(init).strip_refs() {
        Ty::Option(t) if t.is_nameable() => Some((**t).clone()),
        _ => None,
    };
    // Simple mode: `if let Some(x) = v.get(i)` / `it.next()` tests the guard itself and reads
    // the value inside: `if (i < v.size()) { int x = v.get(i); ... }`.
    let some_wild = matches!(p, ast::Pat::TupleStructPat(tp)
        if tp.path().is_some_and(|q| q.syntax().text() == "Some")
            && matches!(tp.fields().next(), Some(ast::Pat::WildcardPat(_))));
    if crate::mode::simple()
        && let Some((cond, val)) = super::std_map::guarded_some(&v)
        && (bind.is_some() || some_wild)
        && let Some(elem) = &elem
    {
        match &bind {
            Some(name) => {
                let java = cx.declare(name.text().as_ref());
                binds.push(Stmt::new(
                    line,
                    StmtKind::Local {
                        ty: elem.strip_refs().java(),
                        name: java,
                        init: Some(val),
                    },
                ));
            }
            // `Some(_)` still takes the item from an iterator.
            None if crate::emit::render_expr(&val).contains("next(") => {
                stmt::push_discard(cx, binds, line, val)
            }
            None => {}
        }
        return Ok(cond);
    }
    // `Some(Job { prio, .. })`: the value in a nullable temp, destructured in the body.
    if bind.is_none()
        && let (Some(inner), Some(elem)) = (&inner, &elem)
        && let ast::Pat::TupleStructPat(tp) = p
        && tp.path().is_some_and(|q| q.syntax().text() == "Some")
        && tp.fields().count() == 1
        && let Some(sub) = tp.fields().next()
        && !matches!(sub, ast::Pat::IdentPat(_) | ast::Pat::WildcardPat(_))
        && is_total(cx, &sub)
    {
        let tmp = cx.fresh(&super::name_hint(init).unwrap_or_else(|| "val".into()));
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: elem.strip_refs().boxed(),
                name: tmp.clone(),
                init: Some(inner.clone()),
            },
        ));
        bind_pattern(cx, &sub, Expr::name(&tmp), binds);
        return Ok(Expr::bin(Expr::name(tmp), "!=", Expr::raw("null")));
    }
    let (Some(name), Some(inner), Some(elem)) = (bind, inner, elem) else {
        // Same as `chain_value` for the first component.
        if is_place(&v) {
            return Err(v);
        }
        let ty = cx.ty(init);
        let tmp = cx.fresh(&super::name_hint(init).unwrap_or_else(|| "val".into()));
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: stmt::decl_type(&ty),
                name: tmp.clone(),
                init: Some(v),
            },
        ));
        return Err(Expr::name(tmp));
    };
    let java = cx.declare(name.text().as_ref());
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: elem.strip_refs().boxed(),
            name: java.clone(),
            init: Some(inner),
        },
    ));
    Ok(Expr::bin(Expr::name(java), "!=", Expr::raw("null")))
}

// A boolean whose evaluation assigns `assign`: `(n = e) == n` / `(o = e) != null`.
fn assign_test(assign: Expr, ty: &Ty) -> Expr {
    if ty.is_primitive() {
        Expr::bin(assign.clone(), "==", assign)
    } else {
        Expr::bin(assign, "!=", Expr::raw("null"))
    }
}

// A pure place: names and field chains, never a call (which would run twice).
fn is_place(e: &Expr) -> bool {
    match e {
        Expr::Name(_) => true,
        // `self[0]`, the value a one-element array holds.
        Expr::Raw(r) => {
            let name = r.strip_suffix("[0]").unwrap_or("");
            r == "this" || !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        }
        Expr::Field(base, _) => is_place(base),
        _ => false,
    }
}

fn flatten_and(e: &ast::Expr) -> Vec<ast::Expr> {
    use ast::{BinaryOp, LogicOp};
    match e {
        ast::Expr::BinExpr(b) if matches!(b.op_kind(), Some(BinaryOp::LogicOp(LogicOp::And))) => {
            match (b.lhs(), b.rhs()) {
                (Some(l), Some(r)) => {
                    let mut parts = flatten_and(&l);
                    parts.extend(flatten_and(&r));
                    parts
                }
                _ => vec![e.clone()],
            }
        }
        ast::Expr::ParenExpr(p) => p
            .expr()
            .map(|i| flatten_and(&i))
            .unwrap_or_else(|| vec![e.clone()]),
        _ => vec![e.clone()],
    }
}

// `while let Some(x) = v.pop()` -> `while (!v.isEmpty()) { var x = v.removeLast(); ... }`.
fn pop_idiom(cx: &mut Cx, p: &ast::Pat, init: &ast::Expr) -> Option<(Expr, Option<Bind>)> {
    let ast::Pat::TupleStructPat(tp) = p else {
        return None;
    };
    if !matches!(cx.pat_ty(p).strip_refs(), Ty::Option(_)) {
        return None;
    }
    let inner: ast::Pat = tp.fields().next()?;
    let ast::Expr::MethodCallExpr(m) = init else {
        return None;
    };
    let recv_ast = m.receiver()?;
    let rty = cx.ty(&recv_ast);
    let pulled = cx
        .local_of_path(&recv_ast)
        .is_some_and(|l| cx.pulled_iters.contains_key(&l));
    let pop = match (rty.strip_refs(), m.name_ref()?.text().to_string().as_str()) {
        (Ty::Vec(_), "pop") => "removeLast",
        (Ty::Deque(_), "pop_back") => "pollLast",
        (Ty::Deque(_), "pop_front") => "pollFirst",
        (_, "next") if pulled => "next",
        _ => return None,
    };
    let mut pre = Vec::new();
    let recv = expr::lower_expr(cx, &recv_ast, &mut pre);
    if !pre.is_empty() || !is_place(&recv) {
        return None;
    }
    let cond = if pulled {
        Expr::call(recv.clone(), "hasNext", vec![])
    } else {
        Expr::Unary("!", Box::new(Expr::call(recv.clone(), "isEmpty", vec![])))
    };
    let bind = match &inner {
        ast::Pat::IdentPat(ip) if ip.pat().is_none() && bind_pat_def(cx, ip).is_none() => {
            let line = cx.line(ip.syntax());
            let rust = ident_name(&ip);
            let java = cx.declare(&rust);
            let mut ty = cx.pat_ty(&inner);
            if let Some(kept) = super::std_map::ptr::array_cell_pat(cx, ip) {
                cx.mark_cell_handle(ip);
                ty = Ty::CellArray(Box::new(kept));
            }
            Some(Bind {
                cell: cx.binding_needs_cell(ip, &ty).then(|| ip.clone()),
                line,
                rust,
                java,
                value: Expr::call(recv, pop, vec![]),
                ty,
                extracted: true,
            })
        }
        ast::Pat::WildcardPat(_) => None,
        _ => return None,
    };
    Some((cond, bind))
}

// `if let Some(x) = v.get(i)` -> `if (i < v.size()) { var x = v.get(i); ... }`, and for maps
// `m.containsKey(k)` / `m.get(k)`. The index or key is evaluated twice, so it must be pure.
fn get_idiom(cx: &mut Cx, p: &ast::Pat, init: &ast::Expr) -> Option<(Expr, Option<Bind>)> {
    let ast::Pat::TupleStructPat(tp) = p else {
        return None;
    };
    if !matches!(cx.pat_ty(p).strip_refs(), Ty::Option(_)) {
        return None;
    }
    let mut inner: ast::Pat = tp.fields().next()?;
    if let ast::Pat::RefPat(r) = &inner {
        inner = r.pat()?;
    }
    let ast::Expr::MethodCallExpr(m) = init else {
        return None;
    };
    if m.name_ref()?.text() != "get" {
        return None;
    }
    let recv_ast = m.receiver()?;
    let rty = cx.ty(&recv_ast);
    let is_map = match rty.strip_refs() {
        Ty::Vec(_) => false,
        Ty::Map { .. } => true,
        _ => return None,
    };
    let arg = ast::HasArgList::arg_list(m)?.args().next()?;
    let arg = match &arg {
        ast::Expr::RefExpr(r) => r.expr()?,
        other => other.clone(),
    };
    if !is_pure(&arg) {
        return None;
    }
    let mut pre = Vec::new();
    let recv = expr::lower_expr(cx, &recv_ast, &mut pre);
    let key = expr::lower_expr(cx, &arg, &mut pre);
    if !pre.is_empty() || !is_place(&recv) {
        return None;
    }
    let cond = if is_map {
        Expr::call(recv.clone(), "containsKey", vec![key.clone()])
    } else {
        let cond = Expr::bin(key.clone(), "<", Expr::call(recv.clone(), "size", vec![]));
        if super::std_map::coll::non_negative(cx, &arg, 3) {
            cond
        } else {
            Expr::bin(Expr::bin(key.clone(), ">=", Expr::raw("0")), "&&", cond)
        }
    };
    let bind = match &inner {
        ast::Pat::IdentPat(ip) if ip.pat().is_none() && bind_pat_def(cx, ip).is_none() => {
            let line = cx.line(ip.syntax());
            let rust = ident_name(ip);
            let java = cx.declare(&rust);
            let mut ty = cx.pat_ty(&inner);
            if let Some(kept) = super::std_map::ptr::array_cell_pat(cx, ip) {
                cx.mark_cell_handle(ip);
                ty = Ty::CellArray(Box::new(kept));
            }
            Some(Bind {
                cell: cx.binding_needs_cell(ip, &ty).then(|| ip.clone()),
                line,
                rust,
                java,
                value: Expr::call(recv, "get", vec![key]),
                ty,
                extracted: true,
            })
        }
        ast::Pat::WildcardPat(_) => None,
        _ => return None,
    };
    Some((cond, bind))
}

// Locals, literals, field reads and arithmetic on them: safe to evaluate twice.
pub(crate) fn is_pure(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::PathExpr(_) | ast::Expr::Literal(_) => true,
        ast::Expr::ParenExpr(p) => p.expr().is_some_and(|x| is_pure(&x)),
        ast::Expr::FieldExpr(f) => f.expr().is_some_and(|x| is_pure(&x)),
        ast::Expr::PrefixExpr(p) => p.expr().is_some_and(|x| is_pure(&x)),
        ast::Expr::BinExpr(b) => {
            !matches!(b.op_kind(), Some(ast::BinaryOp::Assignment { .. }))
                && b.lhs().is_some_and(|x| is_pure(&x))
                && b.rhs().is_some_and(|x| is_pure(&x))
        }
        _ => false,
    }
}

// --- `let … else` and plain destructuring ---------------------------------------------------

pub fn lower_let_else(cx: &mut Cx, l: &ast::LetStmt, out: &mut Vec<Stmt>) {
    let line = cx.line(l.syntax());
    let (Some(p), Some(init), Some(le)) = (l.pat(), l.initializer(), l.let_else()) else {
        cx.unsupported(l.syntax(), "`let` without pattern, value or `else`");
        return;
    };
    let Some(else_block) = le.block_expr() else {
        cx.unsupported(l.syntax(), "`let … else` without block");
        return;
    };
    let value = place(cx, &init, out);
    let mut lowered = PatLowering::default();
    let conds = lower_pat(cx, &p, value, Mode::Extract, &mut lowered);
    let cond = and(conds).unwrap_or(Expr::raw("true"));
    let diverge = stmt::lower_block(cx, &else_block, &Dest::Discard);
    out.push(Stmt::new(
        line,
        StmtKind::If {
            cond: Expr::Unary("!", Box::new(cond)),
            then: diverge,
            els: None,
        },
    ));
    emit_binds(cx, &lowered.binds, out);
}

// `let (a, b) = e;` and other irrefutable destructuring lets.
pub fn lower_destructuring_let(cx: &mut Cx, l: &ast::LetStmt, out: &mut Vec<Stmt>) {
    // `let (a, b);`: each name is declared now and assigned later.
    if let (Some(ast::Pat::TuplePat(tp)), None) = (l.pat(), l.initializer())
        && tp.fields().all(|f| matches!(f, ast::Pat::IdentPat(_)))
    {
        let line = cx.line(l.syntax());
        for f in tp.fields() {
            let ast::Pat::IdentPat(ip) = &f else { continue };
            let ty = cx.pat_ty(&f);
            let name = cx.declare(&ip.name().map(|n| n.text().to_string()).unwrap_or_default());
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: stmt::decl_type_explicit(&ty),
                    name,
                    init: None,
                },
            ));
        }
        return;
    }
    let (Some(p), Some(init)) = (l.pat(), l.initializer()) else {
        cx.unsupported(l.syntax(), "destructuring `let` without a value");
        return;
    };
    let mark = out.len();
    let value = place(cx, &init, out);
    let mut lowered = PatLowering::default();
    let conds = lower_pat(cx, &p, value, Mode::Extract, &mut lowered);
    // `let (a, b) = &mut t;` names parts of `t`; nothing reads the copy.
    if lowered.binds.is_empty() && super::slots::is_borrowed_place(&init) {
        out.truncate(mark);
    }
    // A total pattern's tests (an array's length) always pass.
    if !conds.is_empty() && !is_total(cx, &p) {
        cx.unsupported(l.syntax(), "refutable pattern in `let` without `else`");
    }
    emit_binds(cx, &lowered.binds, out);
}

// Binds an irrefutable pattern against `value`, declaring Java locals.
pub fn bind_pattern(cx: &mut Cx, p: &ast::Pat, value: Expr, out: &mut Vec<Stmt>) {
    let mut lowered = PatLowering::default();
    let conds = lower_pat(cx, p, value, Mode::Extract, &mut lowered);
    if !conds.is_empty() {
        // Param/closure patterns are irrefutable; a test here means an unsupported construct.
        cx.error(
            p.syntax(),
            "pattern needs a test but only bindings are allowed here",
        );
    }
    emit_binds(cx, &lowered.binds, out);
}

// Boolean test for a pattern (no bindings reach the caller); `matches!` uses this.
pub fn pattern_test(cx: &mut Cx, p: &ast::Pat, scrut: Expr, out: &mut Vec<Stmt>) -> Expr {
    let value = if is_place(&scrut) {
        scrut
    } else {
        let tmp = cx.fresh("m");
        out.push(Stmt::new(
            cx.line(p.syntax()),
            StmtKind::Local {
                ty: "var".into(),
                name: tmp.clone(),
                init: Some(scrut),
            },
        ));
        Expr::name(tmp)
    };
    let mut lowered = PatLowering::default();
    let conds = lower_pat(cx, p, value, Mode::Test, &mut lowered);
    and(conds).unwrap_or(Expr::raw("true"))
}

// `matches!(v, pat if guard)`: the guard sees the pattern's bindings, all inside one expression.
pub fn guarded_pattern_test(
    cx: &mut Cx,
    p: &ast::Pat,
    g: &ast::MatchGuard,
    scrut: Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    let value = if is_place(&scrut) {
        scrut
    } else {
        let tmp = cx.fresh("m");
        out.push(Stmt::new(
            cx.line(p.syntax()),
            StmtKind::Local {
                ty: "var".into(),
                name: tmp.clone(),
                init: Some(scrut),
            },
        ));
        Expr::name(tmp)
    };
    let mut lowered = PatLowering::default();
    let mut conds = lower_pat(cx, p, value, Mode::If, &mut lowered);
    let mut pre = Vec::new();
    conds.push(lower_guard(cx, g, &mut pre, &lowered));
    if !pre.is_empty() {
        cx.error(
            g.syntax(),
            "matches! guard needs hoisted statements (e.g. `?`)",
        );
    }
    and(conds).unwrap_or(Expr::raw("true"))
}

// --- match ----------------------------------------------------------------------------------

pub fn lower_match_stmt(cx: &mut Cx, m: &ast::MatchExpr, dest: &Dest, out: &mut Vec<Stmt>) {
    let line = cx.line(m.syntax());
    if let Dest::Yield = dest {
        if let Some(e) = try_match_expr(cx, m, out) {
            out.push(Stmt::new(
                line,
                StmtKind::Raw(format!("yield {};", crate::emit::render_expr(&e))),
            ));
            return;
        }
        let ty = cx.ty(&ast::Expr::MatchExpr(m.clone()));
        let tmp = cx.fresh("arm_value");
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: stmt::decl_type_explicit(&ty),
                name: tmp.clone(),
                init: None,
            },
        ));
        lower_match_stmt(cx, m, &Dest::Assign(tmp.clone()), out);
        out.push(Stmt::new(line, StmtKind::Raw(format!("yield {tmp};"))));
        return;
    }
    let (Some(scrut), Some(list)) = (m.expr(), m.match_arm_list()) else {
        let e = cx.unsupported(m.syntax(), "`match` without scrutinee");
        out.push(Stmt::new(line, StmtKind::Expr(e)));
        return;
    };
    let arms: Vec<ast::MatchArm> = list.arms().collect();
    if let Some(arm) = arms.iter().find(|a| {
        let ok = a.pat().map(|p| p.syntax().text().to_string());
        a.guard().is_none() && ok.is_some_and(|p| p.starts_with("Ok("))
    }) && let Some(body) = arm.expr()
        && stmt::lower_locked(cx, arm.pat(), &scrut, &body, true, dest, out)
    {
        return;
    }
    if arms.is_empty() {
        let e = cx.unsupported(m.syntax(), "`match` without arms");
        out.push(Stmt::new(line, StmtKind::Expr(e)));
        return;
    }
    let scrut_ty = cx.ty(&scrut);
    let search_dest = match dest {
        Dest::Return if cx.ret_ty.as_ref().is_none_or(Ty::is_unit) => Dest::Discard,
        d => d.clone(),
    };
    if super::std_map::coll::lower_search_match(cx, m, &search_dest, out)
        || super::entry::lower_match(cx, m, &scrut, &arms, &search_dest, out)
    {
        return;
    }
    if crate::mode::throws()
        && matches!(scrut_ty.strip_refs(), Ty::Result(..))
        && super::throws::lower_match(cx, m, dest, out)
    {
        return;
    }
    let arm_dest = match dest {
        Dest::Return if cx.ret_ty.as_ref().is_none_or(Ty::is_unit) => Dest::Discard,
        d => d.clone(),
    };
    if crate::mode::simple() && option_match(cx, m, &arm_dest, out) {
        return;
    }
    // Simple mode: `return switch (x) { case A -> 1; ... };` rather than a return per arm.
    if crate::mode::simple()
        && matches!(arm_dest, Dest::Return)
        && cx.lambda_depth == 0
        && let Some(e) = try_match_expr(cx, m, out)
    {
        out.push(Stmt::new(line, StmtKind::Return(Some(e))));
        return;
    }
    // A single irrefutable arm is just a binding followed by the body.
    if arms.len() == 1
        && arms[0].guard().is_none()
        && arms[0]
            .pat()
            .is_some_and(|p| is_total(cx, &p) && !splits(cx, &p))
    {
        bound_match(cx, &scrut, &arms[0], &arm_dest, out);
        return;
    }
    if can_switch(cx, &arms, &scrut_ty) {
        lower_switch_stmt(cx, &scrut, &arms, &arm_dest, out, line);
    } else {
        lower_chain(cx, &scrut, &arms, &arm_dest, out);
    }
}

// `match` in value position as a Java switch expression, when every arm allows it.
pub fn try_match_expr(cx: &mut Cx, m: &ast::MatchExpr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let scrut = m.expr()?;
    if cx.ty(&ast::Expr::MatchExpr(m.clone())).is_unit()
        || crate::mode::throws() && matches!(cx.ty(&scrut).strip_refs(), Ty::Result(..))
        || super::entry::is_entry(cx, &scrut)
    {
        return None;
    }
    let arms: Vec<ast::MatchArm> = m.match_arm_list()?.arms().collect();
    if arms.is_empty() || !can_switch(cx, &arms, &cx.ty(&scrut)) {
        return None;
    }
    if arms
        .iter()
        .any(|a| a.expr().is_some_and(|b| !arm_body_safe(&b)))
    {
        return None;
    }
    let value = place(cx, &scrut, out);
    let snapshots = guard_snapshots(cx, arms.iter(), cx.line(m.syntax()), out);
    let mut jarms = Vec::new();
    for arm in &arms {
        let aline = cx.line(arm.syntax());
        let Some(p) = arm.pat() else { continue };
        cx.push_scope();
        let mut binds = PatLowering::default();
        let mut label = if is_binding_pat(cx, &p) {
            lower_pat(cx, &p, value.clone(), Mode::Extract, &mut binds);
            "default".to_string()
        } else {
            pattern_text(cx, &p, true).unwrap_or_else(|| {
                cx.error(p.syntax(), "pattern cannot be a Java switch label");
                "default".to_string()
            })
        };
        if let Some(g) = arm.guard() {
            let copies = snapshots.get(g.syntax()).cloned().unwrap_or_default();
            label = format!("{label} when {}", guard_text(cx, &g, &binds, &copies));
            binds.binds.extend(guard_copies(cx, &g));
        }
        let body = match arm.expr() {
            Some(b) => arm_body_expr(cx, &b, aline, &binds),
            None => ArmBody::Block(Block::default()),
        };
        cx.pop_scope();
        jarms.push(Arm {
            line: aline,
            label,
            body,
        });
    }
    Some(Expr::Switch {
        scrut: Box::new(value),
        arms: jarms,
    })
}

fn lower_switch_stmt(
    cx: &mut Cx,
    scrut: &ast::Expr,
    arms: &[ast::MatchArm],
    dest: &Dest,
    out: &mut Vec<Stmt>,
    line: u32,
) {
    let value = place(cx, scrut, out);
    let alts: Vec<(Option<ast::Pat>, &ast::MatchArm)> = arms.iter().map(|a| (a.pat(), a)).collect();
    switch_over(cx, value, &alts, dest, out, line);
}

// Whether `(pattern, arm)` pairs over a value of type `ty` can be Java switch cases.
pub(super) fn can_switch_alts(
    cx: &mut Cx,
    alts: &[(Option<ast::Pat>, &ast::MatchArm)],
    ty: &Ty,
) -> bool {
    selector_switchable(ty)
        && alts.iter().all(|(p, a)| {
            let Some(p) = p else { return false };
            if let Some(g) = a.guard()
                && (!guard_simple(&g) || constant_only(cx, p))
            {
                return false;
            }
            if is_binding_pat(cx, p) {
                a.guard().is_none()
            } else {
                pattern_text(cx, p, false).is_some()
            }
        })
}

// A switch statement over `value` with one case per `(pattern, arm)`.
pub(super) fn switch_over(
    cx: &mut Cx,
    value: Expr,
    alts: &[(Option<ast::Pat>, &ast::MatchArm)],
    dest: &Dest,
    out: &mut Vec<Stmt>,
    line: u32,
) {
    let snapshots = guard_snapshots(cx, alts.iter().map(|(_, a)| *a), line, out);
    let mut jarms = Vec::new();
    // A `break` in an arm body would leave the switch, not the enclosing loop.
    cx.switch_depth += 1;
    for (p, arm) in alts {
        let aline = cx.line(arm.syntax());
        let Some(p) = p.clone() else { continue };
        cx.push_scope();
        let mut binds = PatLowering::default();
        let mut label = if is_binding_pat(cx, &p) {
            lower_pat(cx, &p, value.clone(), Mode::Extract, &mut binds);
            "default".to_string()
        } else {
            pattern_text(cx, &p, true).unwrap_or_else(|| {
                cx.error(p.syntax(), "pattern cannot be a Java switch label");
                "default".to_string()
            })
        };
        if let Some(g) = arm.guard() {
            let copies = snapshots.get(g.syntax()).cloned().unwrap_or_default();
            label = format!("{label} when {}", guard_text(cx, &g, &binds, &copies));
            binds.binds.extend(guard_copies(cx, &g));
        }
        let body = match arm.expr() {
            Some(b) => arm_body_stmt(cx, &b, dest, aline, &binds),
            None => ArmBody::Block(Block::default()),
        };
        cx.pop_scope();
        jarms.push(Arm {
            line: aline,
            label,
            body,
        });
    }
    cx.switch_depth -= 1;
    // A switch statement may fall through; when the destination must be set, a throw arm ends it.
    let needs_escape = matches!(dest, Dest::Assign(_))
        || matches!(dest, Dest::Return) && cx.ret_ty.as_ref().is_some_and(|t| !t.is_unit());
    let has_default = jarms.iter().any(|a| a.label == "default");
    if needs_escape && !has_default {
        jarms.push(Arm {
            line,
            label: "default".to_string(),
            body: ArmBody::Throw(Expr::New {
                ty: "IllegalStateException".into(),
                args: vec![Expr::str_lit("unreachable")],
            }),
        });
    }
    out.push(Stmt::new(
        line,
        StmtKind::Switch {
            scrut: value,
            arms: jarms,
        },
    ));
}

// Single irrefutable arm: bindings, then the body.
fn bound_match(
    cx: &mut Cx,
    scrut: &ast::Expr,
    arm: &ast::MatchArm,
    dest: &Dest,
    out: &mut Vec<Stmt>,
) {
    let value = place(cx, scrut, out);
    cx.push_scope();
    let mut lowered = PatLowering::default();
    if let Some(p) = arm.pat() {
        lower_pat(cx, &p, value, Mode::Extract, &mut lowered);
    }
    emit_binds(cx, &lowered.binds, out);
    if let Some(b) = arm.expr() {
        stmt::lower_to_dest(cx, &b, dest, out);
    }
    cx.pop_scope();
}

// `n if n > best` where `best` changes later: Java's guard has to read a copy taken before.
fn guard_snapshots<'a>(
    cx: &mut Cx,
    arms: impl Iterator<Item = &'a ast::MatchArm>,
    line: u32,
    out: &mut Vec<Stmt>,
) -> HashMap<SyntaxNode, Vec<(String, String)>> {
    let mut taken: HashMap<Local, String> = HashMap::new();
    let mut all = HashMap::new();
    for arm in arms {
        let Some(g) = arm.guard() else { continue };
        let mut copies: Vec<(String, String)> = Vec::new();
        for pe in cx.expanded_descendants(g.syntax()) {
            let Some(local) = ast::Expr::cast(pe).and_then(|e| cx.local_of_path(&e)) else {
                continue;
            };
            let rust = local.name(cx.db).as_str().to_string();
            if copies.iter().any(|(r, _)| *r == rust) || !changes_outside(cx, local, arm) {
                continue;
            }
            let copy = match taken.get(&local) {
                Some(copy) => copy.clone(),
                None => {
                    let name = cx.lookup(&rust);
                    let copy = cx.fresh(&name);
                    out.push(Stmt::new(
                        line,
                        StmtKind::Local {
                            ty: "var".into(),
                            name: copy.clone(),
                            init: Some(Expr::name(&name)),
                        },
                    ));
                    taken.insert(local, copy.clone());
                    copy
                }
            };
            copies.push((rust, copy));
        }
        all.insert(g.syntax().clone(), copies);
    }
    all
}

// Whether Java sees `local`, declared before the match, as a variable that is assigned again.
fn changes_outside(cx: &Cx, local: Local, arm: &ast::MatchArm) -> bool {
    if cx.cells.contains(&local) || cx.cell_handles.contains(&local) {
        return false;
    }
    let Some(ip) = local.primary_source(cx.db).into_ident_pat() else {
        return false;
    };
    if ip.syntax().ancestors().any(|a| a == *arm.syntax()) {
        return false;
    }
    let counted = ip
        .syntax()
        .parent()
        .and_then(ast::ForExpr::cast)
        .and_then(|f| f.iterable())
        .is_some_and(|it| {
            let mut nodes = it.syntax().descendants();
            nodes.any(|n| ast::RangeExpr::can_cast(n.kind()))
        });
    counted
        || cx
            .enclosing_fn(arm.syntax())
            .is_some_and(|scope| expr::reassigned_in(cx, &scope, local))
}

fn guard_text(
    cx: &mut Cx,
    g: &ast::MatchGuard,
    binds: &PatLowering,
    copies: &[(String, String)],
) -> String {
    let mut pre = Vec::new();
    cx.push_alias();
    for (rust, copy) in copies {
        cx.bind_alias(rust, copy.clone());
    }
    let e = lower_guard(cx, g, &mut pre, binds);
    cx.pop_alias();
    if !pre.is_empty() {
        cx.error(
            g.syntax(),
            "match guard needs hoisted statements (e.g. `?`)",
        );
    }
    crate::emit::render_expr(&e)
}

// Java wants a variable its guard reads to never change, so the arm writes to a copy.
fn guard_copies(cx: &mut Cx, g: &ast::MatchGuard) -> Vec<Bind> {
    super::slots::guarded_payloads(cx, g.syntax())
        .into_iter()
        .map(|(rust, was, java, ty)| Bind {
            cell: None,
            line: cx.line(g.syntax()),
            rust,
            java,
            value: Expr::name(was),
            ty,
            extracted: true,
        })
        .collect()
}

fn lower_guard(cx: &mut Cx, g: &ast::MatchGuard, pre: &mut Vec<Stmt>, binds: &PatLowering) -> Expr {
    cx.push_alias();
    let mut early = Vec::new();
    for b in binds.binds.iter().filter(|b| b.extracted) {
        let value = crate::emit::render_expr(&b.value);
        early.extend(super::slots::read_early(cx, &b.java, &value));
        cx.bind_alias(&b.rust, value);
    }
    let e = g
        .syntax()
        .children()
        .find_map(ast::Expr::cast)
        .map(|e| expr::lower_expr(cx, &e, pre))
        .unwrap_or_else(|| Expr::raw("true"));
    cx.elem_aliases.extend(early);
    cx.pop_alias();
    e
}

// If/else-if chain on a temporary: anything Java's switch cannot express.
fn lower_chain(
    cx: &mut Cx,
    scrut: &ast::Expr,
    arms: &[ast::MatchArm],
    dest: &Dest,
    out: &mut Vec<Stmt>,
) {
    let end = arms
        .iter()
        .position(|a| a.guard().is_none() && a.pat().is_some_and(|p| is_total(cx, &p)))
        .map_or(arms.len(), |i| i + 1);
    let arms = &arms[..end];
    if arms.len() == 1
        && arms[0].guard().is_none()
        && !arms[0].pat().is_some_and(|p| splits(cx, &p))
    {
        bound_match(cx, scrut, &arms[0], dest, out);
        return;
    }
    // `match v.last_mut() { Some(x) if .. => x.1 = .., _ => .. }`: `x` names the slot.
    let slot = arms
        .first()
        .and_then(|a| a.pat())
        .and_then(|p| mut_element_condition(cx, &p, scrut, true, out));
    let value = match slot {
        Some((v, _)) => v,
        None => place(cx, scrut, out),
    };
    // `A(x) | B(x) => body` binds in each alternative: one test per alternative, same body.
    let alts: Vec<(Option<ast::Pat>, &ast::MatchArm)> = arms
        .iter()
        .flat_map(|arm| match arm.pat() {
            Some(p) if splits(cx, &p) => alternatives(&p)
                .into_iter()
                .map(|p| (Some(p), arm))
                .collect::<Vec<_>>(),
            p => vec![(p, arm)],
        })
        .collect();
    chain_over(cx, value, &alts, dest, out);
}

fn alternatives(p: &ast::Pat) -> Vec<ast::Pat> {
    match strip_pat(p) {
        ast::Pat::OrPat(op) => op.pats().collect(),
        p => vec![p],
    }
}

// `Next(v) | Return(v)`: each alternative finds `v` elsewhere.
fn splits(cx: &Cx, p: &ast::Pat) -> bool {
    let all = alternatives(p);
    all.len() > 1 && all.iter().any(|p| binds_any(cx, p))
}

// The if/else chain testing `value` against each `(pattern, arm)`; the last is taken as is.
pub(super) fn chain_over(
    cx: &mut Cx,
    value: Expr,
    alts: &[(Option<ast::Pat>, &ast::MatchArm)],
    dest: &Dest,
    out: &mut Vec<Stmt>,
) {
    let mut els: Option<Box<Stmt>> = None;
    for (i, (pat, arm)) in alts.iter().enumerate().rev() {
        let aline = cx.line(arm.syntax());
        // rustc already checked exhaustiveness: nothing else can reach the last arm.
        let last = i + 1 == alts.len();
        cx.push_scope();
        let mut lowered = PatLowering::default();
        let mut conds = match pat.clone() {
            Some(p) if !last => lower_pat(cx, &p, value.clone(), Mode::If, &mut lowered),
            Some(p) => {
                lower_pat(cx, &p, value.clone(), Mode::Extract, &mut lowered);
                Vec::new()
            }
            None => Vec::new(),
        };
        if let Some(g) = arm.guard() {
            let mut pre = Vec::new();
            let e = lower_guard(cx, &g, &mut pre, &lowered);
            if !pre.is_empty() {
                cx.error(g.syntax(), "match guard needs statements");
            }
            conds.push(e);
        }
        let mut stmts = Vec::new();
        emit_binds(cx, &lowered.binds, &mut stmts);
        let close_line = match arm.expr() {
            Some(b) => {
                stmt::lower_to_dest(cx, &b, dest, &mut stmts);
                cx.end_line(b.syntax())
            }
            None => aline,
        };
        cx.pop_scope();
        let cond = and(conds);
        // A final `_ => {}` adds nothing: no `else { }`.
        let empty = stmts
            .iter()
            .all(|s| matches!(&s.kind, StmtKind::Block(b) if b.stmts.is_empty()));
        if cond.is_none() && empty && els.is_none() {
            continue;
        }
        els = Some(match cond {
            Some(cond) => Box::new(Stmt::new(
                aline,
                StmtKind::If {
                    cond,
                    then: Block { stmts, close_line },
                    els: els.take(),
                },
            )),
            None => Box::new(Stmt::new(
                aline,
                StmtKind::Block(Block { stmts, close_line }),
            )),
        });
    }
    if let Some(e) = els {
        out.push(*e);
    }
}

fn arm_body_stmt(
    cx: &mut Cx,
    body: &ast::Expr,
    dest: &Dest,
    line: u32,
    binds: &PatLowering,
) -> ArmBody {
    let mut stmts = Vec::new();
    emit_binds(cx, &binds.binds, &mut stmts);
    stmt::lower_to_dest(cx, body, dest, &mut stmts);
    let close_line = cx.end_line(body.syntax());
    // `{ int n2 = n; { .. } }`: Java names are unique in a method, so one block will do.
    if stmts.len() > 1
        && let Some(StmtKind::Block(b)) = stmts
            .pop_if(|s| matches!(s.kind, StmtKind::Block(_)))
            .map(|s| s.kind)
    {
        stmts.extend(b.stmts);
    }
    match stmts.len() {
        1 => match stmts.remove(0).kind {
            StmtKind::Throw(e) => ArmBody::Throw(e),
            StmtKind::Expr(e) if e.is_statement_expr() => ArmBody::Expr(e),
            StmtKind::Block(b) => ArmBody::Block(b),
            kind => ArmBody::Block(Block {
                stmts: vec![Stmt::new(line, kind)],
                close_line,
            }),
        },
        _ => ArmBody::Block(Block { stmts, close_line }),
    }
}

fn arm_body_expr(cx: &mut Cx, body: &ast::Expr, line: u32, binds: &PatLowering) -> ArmBody {
    let mut stmts = Vec::new();
    emit_binds(cx, &binds.binds, &mut stmts);
    let close_line = cx.end_line(body.syntax());
    let block = |stmts: Vec<Stmt>| ArmBody::Block(Block { stmts, close_line });
    // Simple mode: an `Err(e)` arm of a returned match throws.
    if crate::mode::throws()
        && let Some(payload) = super::throws::err_payload(cx, body)
    {
        super::throws::push_throw(cx, &payload, line, &mut stmts);
        return match (stmts.len(), stmts.last().map(|s| &s.kind)) {
            (1, Some(StmtKind::Throw(e))) => ArmBody::Throw(e.clone()),
            _ => block(stmts),
        };
    }
    if let ast::Expr::MacroExpr(m) = body
        && super::macros::is_diverging(m)
    {
        // `panic!`/`unreachable!` lower to the exception the arm throws.
        let e = super::macros::lower_macro_expr(cx, m, &mut stmts);
        return match stmts.len() {
            0 => ArmBody::Throw(e),
            _ => {
                stmts.push(Stmt::new(line, StmtKind::Throw(e)));
                block(stmts)
            }
        };
    }
    let yields = matches!(body, ast::Expr::MatchExpr(_) | ast::Expr::BlockExpr(_))
        || stmt::is_control_flow(body);
    let mut v = None;
    if yields {
        stmt::lower_to_dest(cx, body, &Dest::Yield, &mut stmts);
    } else {
        let mut pre = Vec::new();
        let e = expr::lower_expr(cx, body, &mut pre);
        stmts.extend(pre);
        v = Some(e);
    }
    if stmts.is_empty()
        && let Some(e) = v
    {
        return ArmBody::Expr(e);
    }
    if let Some(e) = v {
        stmts.push(Stmt::new(
            line,
            StmtKind::Raw(format!("yield {};", crate::emit::render_expr(&e))),
        ));
    }
    block(stmts)
}

// --- switch labels --------------------------------------------------------------------------

fn can_switch(cx: &mut Cx, arms: &[ast::MatchArm], scrut_ty: &Ty) -> bool {
    if !selector_switchable(scrut_ty) {
        return false;
    }
    arms.iter().all(|a| {
        let Some(p) = a.pat() else { return false };
        if let Some(g) = a.guard()
            && (!guard_simple(&g) || constant_only(cx, &p))
        {
            // Java allows `when` only on patterns, not on constant labels.
            return false;
        }
        if is_binding_pat(cx, &p) {
            a.guard().is_none()
        } else {
            pattern_text(cx, &p, false).is_some()
        }
    })
}

fn selector_switchable(ty: &Ty) -> bool {
    match ty.strip_refs() {
        Ty::Int(i) => !i.is_long(),
        Ty::Char | Ty::Str | Ty::Result(..) | Ty::Adt { .. } => true,
        _ => false,
    }
}

// Java pattern text for a case label / component. `declare` is false for the feasibility check.
fn pattern_text(cx: &mut Cx, p: &ast::Pat, declare: bool) -> Option<String> {
    match p {
        ast::Pat::ParenPat(x) => pattern_text(cx, &x.pat()?, declare),
        ast::Pat::RefPat(x) => pattern_text(cx, &x.pat()?, declare),
        ast::Pat::LiteralPat(lp) => literal_label(cx, lp, p),
        ast::Pat::OrPat(op) => {
            let mut parts = Vec::new();
            for alt in op.pats() {
                parts.push(constant_label(cx, &alt)?);
            }
            (!parts.is_empty()).then(|| parts.join(", "))
        }
        ast::Pat::PathPat(pp) => {
            let def = resolve_path(cx, pp.path().as_ref()?)?;
            def_label(cx, p, def)
        }
        ast::Pat::IdentPat(ip) => def_label(cx, p, PathResolution::Def(bind_pat_def(cx, ip)?)),
        ast::Pat::TupleStructPat(tp) => {
            let v = variant_of(cx, tp.path().as_ref()?)?;
            let pats = positional_pats(tp, v.fields(cx.db).len());
            variant_label(cx, p, v, &pats, declare)
        }
        ast::Pat::RecordPat(rp) => {
            let v = variant_of(cx, rp.path().as_ref()?)?;
            let pats = record_pats(cx, rp, &v.fields(cx.db));
            variant_label(cx, p, v, &pats, declare)
        }
        _ => None,
    }
}

// A label that may appear in a multi-pattern case: literals and plain enum constants only.
fn constant_label(cx: &mut Cx, p: &ast::Pat) -> Option<String> {
    match p {
        ast::Pat::LiteralPat(lp) => literal_label(cx, lp, p),
        ast::Pat::PathPat(pp) => variant_constant(cx, resolve_path(cx, pp.path().as_ref()?)?),
        ast::Pat::IdentPat(ip) => variant_constant(cx, PathResolution::Def(bind_pat_def(cx, ip)?)),
        ast::Pat::ParenPat(x) => constant_label(cx, &x.pat()?),
        _ => None,
    }
}

fn literal_label(cx: &mut Cx, lp: &ast::LiteralPat, p: &ast::Pat) -> Option<String> {
    let lit = lp.literal()?;
    if matches!(
        lit.kind(),
        ast::LiteralKind::Bool(_) | ast::LiteralKind::FloatNumber(_) | ast::LiteralKind::Byte(_)
    ) {
        return None;
    }
    let ty = cx.pat_ty(p);
    let mut e = expr::literal_expr(cx, &lit, &ty);
    if lp.minus_token().is_some() {
        e = Expr::Unary("-", Box::new(e));
    }
    Some(crate::emit::render_expr(&e))
}

// Patterns whose Java case label is a constant, which cannot carry a `when` guard.
fn constant_only(cx: &Cx, p: &ast::Pat) -> bool {
    match p {
        ast::Pat::LiteralPat(_) => true,
        ast::Pat::IdentPat(ip) => bind_pat_def(cx, ip).is_some_and(|d| !is_record_variant(cx, d)),
        ast::Pat::PathPat(pp) => pp
            .path()
            .and_then(|path| resolve_path(cx, &path))
            .is_some_and(|r| matches!(r, PathResolution::Def(d) if !is_record_variant(cx, d))),
        ast::Pat::OrPat(op) => op.pats().all(|p| constant_only(cx, &p)),
        ast::Pat::ParenPat(x) => x.pat().is_some_and(|i| constant_only(cx, &i)),
        _ => false,
    }
}

// A local data-enum variant gets a record pattern label (patterns may carry guards).
fn is_record_variant(cx: &Cx, def: ModuleDef) -> bool {
    match def {
        ModuleDef::EnumVariant(v) => {
            let e = v.parent_enum(cx.db);
            !local(cx, e.module(cx.db)) || !items::enum_is_plain(cx, e)
        }
        _ => false,
    }
}

// Unqualified enum constant for a multi-pattern case label.
fn variant_constant(cx: &Cx, res: PathResolution) -> Option<String> {
    let PathResolution::Def(ModuleDef::EnumVariant(v)) = res else {
        return None;
    };
    let e = v.parent_enum(cx.db);
    (local(cx, e.module(cx.db)) && items::enum_is_plain(cx, e))
        .then(|| escape_keyword(v.name(cx.db).as_str()))
}

fn def_label(cx: &mut Cx, p: &ast::Pat, res: PathResolution) -> Option<String> {
    if matches!(cx.pat_ty(p).strip_refs(), Ty::Option(_)) {
        return None;
    }
    let PathResolution::Def(ModuleDef::EnumVariant(v)) = res else {
        return None;
    };
    let e = v.parent_enum(cx.db);
    if local(cx, e.module(cx.db)) {
        if items::enum_is_plain(cx, e) {
            Some(escape_keyword(v.name(cx.db).as_str()))
        } else {
            Some(format!("{}()", items::variant_java_name(cx, v)))
        }
    } else if is_result(cx, e) {
        Some(format!("{}()", escape_keyword(v.name(cx.db).as_str())))
    } else {
        None
    }
}

fn variant_label(
    cx: &mut Cx,
    p: &ast::Pat,
    v: ra_ap_hir::EnumVariant,
    pats: &[FieldPat],
    declare: bool,
) -> Option<String> {
    let ctor = variant_ctor(cx, v)?;
    let e = v.parent_enum(cx.db);
    if local(cx, e.module(cx.db)) && items::enum_is_plain(cx, e) {
        return None;
    }
    let mut comps = Vec::new();
    for fp in pats {
        comps.push(component_text(cx, fp, declare)?);
    }
    if declare {
        note_parts(cx, p, &comps);
    }
    Some(format!("{ctor}({})", comps.join(", ")))
}

// The variables of `St.Run(var n, var unused)`, for writes that rebuild the value.
fn note_parts(cx: &mut Cx, p: &ast::Pat, comps: &[String]) {
    let parts = comps
        .iter()
        .map(|c| c.strip_prefix("var ").map(str::to_string));
    cx.variant_parts.insert(p.syntax().clone(), parts.collect());
}

// One component of a tuple/record pattern (`S { x }` is the binder itself).
#[derive(Clone, Default)]
struct FieldPat {
    pat: Option<ast::Pat>,
}

fn component_text(cx: &mut Cx, fp: &FieldPat, declare: bool) -> Option<String> {
    match &fp.pat {
        None | Some(ast::Pat::WildcardPat(_)) | Some(ast::Pat::RestPat(_)) => {
            let name = if declare {
                cx.fresh("unused")
            } else {
                "unused".to_string()
            };
            Some(format!("var {name}"))
        }
        Some(ast::Pat::IdentPat(ip)) if ip.pat().is_none() && bind_pat_def(cx, ip).is_none() => {
            let name = if declare {
                let java = cx.declare(&ident_name(ip));
                if let Some(alias) = super::slots::pattern_alias(cx, ip)
                    && super::slots::is_payload(&alias)
                {
                    super::slots::bind_payload(cx, ip, alias, &java);
                }
                java
            } else {
                "x".to_string()
            };
            Some(format!("var {name}"))
        }
        Some(ast::Pat::IdentPat(_)) => None,
        Some(ast::Pat::ParenPat(x)) => component_text(cx, &FieldPat { pat: x.pat() }, declare),
        Some(ast::Pat::RefPat(x)) => component_text(cx, &FieldPat { pat: x.pat() }, declare),
        Some(nested) => nested_component_text(cx, nested, declare),
    }
}

// Record patterns nest, but literals and enum constants are not patterns in Java.
fn nested_component_text(cx: &mut Cx, p: &ast::Pat, declare: bool) -> Option<String> {
    match p {
        ast::Pat::ParenPat(x) => nested_component_text(cx, &x.pat()?, declare),
        ast::Pat::RefPat(x) => nested_component_text(cx, &x.pat()?, declare),
        ast::Pat::TupleStructPat(tp) => {
            if matches!(cx.pat_ty(p).strip_refs(), Ty::Option(_)) {
                return None;
            }
            let v = variant_of(cx, tp.path().as_ref()?)?;
            variant_label(
                cx,
                p,
                v,
                &positional_pats(tp, v.fields(cx.db).len()),
                declare,
            )
        }
        ast::Pat::RecordPat(rp) => {
            if matches!(cx.pat_ty(p).strip_refs(), Ty::Option(_)) {
                return None;
            }
            let v = variant_of(cx, rp.path().as_ref()?)?;
            variant_label(cx, p, v, &record_pats(cx, rp, &v.fields(cx.db)), declare)
        }
        _ => None,
    }
}

// Aligns a tuple-struct pattern's positional fields with the variant's declared fields.
fn positional_pats(tp: &ast::TupleStructPat, n: usize) -> Vec<FieldPat> {
    let mut pre: Vec<ast::Pat> = Vec::new();
    let mut post: Vec<ast::Pat> = Vec::new();
    let mut after_rest = false;
    for f in tp.fields() {
        if matches!(f, ast::Pat::RestPat(_)) {
            after_rest = true;
            continue;
        }
        if after_rest {
            post.push(f)
        } else {
            pre.push(f)
        }
    }
    let mut out: Vec<FieldPat> = vec![FieldPat::default(); n];
    for (i, f) in pre.into_iter().enumerate() {
        if i < n {
            out[i].pat = Some(f);
        }
    }
    let base = n.saturating_sub(post.len());
    for (j, f) in post.into_iter().enumerate() {
        if base + j < n {
            out[base + j].pat = Some(f);
        }
    }
    out
}

// Aligns `{ x, y, .. }` with the declared fields by name.
fn record_pats(cx: &Cx, rp: &ast::RecordPat, fields: &[ra_ap_hir::Field]) -> Vec<FieldPat> {
    let mut out: Vec<FieldPat> = vec![FieldPat::default(); fields.len()];
    let Some(list) = rp.record_pat_field_list() else {
        return out;
    };
    for f in list.fields() {
        // `S { x }` has no name reference: the binder pattern names the field.
        let name = match f.name_ref() {
            Some(n) => n.text().to_string(),
            None => match f.pat() {
                Some(ast::Pat::IdentPat(ip)) => ident_name(&ip),
                _ => continue,
            },
        };
        let Some(i) = fields.iter().position(|d| d.name(cx.db).as_str() == name) else {
            continue;
        };
        out[i] = FieldPat { pat: f.pat() };
    }
    out
}

fn variant_of(cx: &Cx, path: &ast::Path) -> Option<ra_ap_hir::EnumVariant> {
    match resolve_path(cx, path)? {
        PathResolution::Def(ModuleDef::EnumVariant(v)) => Some(v),
        _ => None,
    }
}

fn resolve_path<'db>(cx: &Cx<'_, 'db>, path: &ast::Path) -> Option<PathResolution<'db>> {
    cx.sema.resolve_path(path)
}

fn variant_ctor(cx: &Cx, v: ra_ap_hir::EnumVariant) -> Option<String> {
    let e = v.parent_enum(cx.db);
    if local(cx, e.module(cx.db)) {
        Some(items::variant_java_name(cx, v))
    } else if is_result(cx, e) {
        Some(escape_keyword(v.name(cx.db).as_str()))
    } else {
        None
    }
}

fn local(cx: &Cx, m: ra_ap_hir::Module) -> bool {
    m.krate(cx.db).origin(cx.db).is_local()
}

fn is_result(cx: &Cx, e: ra_ap_hir::Enum) -> bool {
    e.name(cx.db).as_str() == "Result" && !local(cx, e.module(cx.db))
}

// --- pattern lowering ------------------------------------------------------------------------

fn lower_pat(
    cx: &mut Cx,
    p: &ast::Pat,
    value: Expr,
    mode: Mode,
    out: &mut PatLowering,
) -> Vec<Expr> {
    match p {
        ast::Pat::WildcardPat(_) | ast::Pat::RestPat(_) => Vec::new(),
        ast::Pat::ParenPat(x) => x
            .pat()
            .map(|i| lower_pat(cx, &i, value, mode, out))
            .unwrap_or_default(),
        ast::Pat::RefPat(x) => x
            .pat()
            .map(|i| lower_pat(cx, &i, value, mode, out))
            .unwrap_or_default(),
        ast::Pat::IdentPat(ip) => {
            if let Some(def) = bind_pat_def(cx, ip) {
                return def_pat(cx, p, def, value);
            }
            let alias = match mode {
                Mode::Test => None,
                _ => super::slots::pattern_alias(cx, ip),
            };
            let payload = alias.clone().filter(super::slots::is_payload);
            if let (Some(alias), Some(local), None) = (alias, cx.sema.to_def(ip), &payload) {
                cx.elem_aliases.insert(local, alias);
            } else if mode != Mode::Test {
                let line = cx.line(p.syntax());
                let rust = ident_name(ip);
                let java = cx.declare(&rust);
                let mut ty = cx.pat_ty(p);
                // A `Cell` inside a tuple/struct value is its one-element array: bind the handle.
                if super::std_map::ptr::array_cell_pat(cx, ip).is_some() {
                    cx.mark_cell_handle(ip);
                    ty = Ty::Other("cell array".into());
                } else if super::slots::is_copied_guard(cx, ip) {
                    cx.unsupported(p.syntax(), "a guard bound in this pattern");
                }
                let cell =
                    (payload.is_none() && cx.binding_needs_cell(ip, &ty)).then(|| ip.clone());
                if let Some(alias) = payload {
                    super::slots::bind_payload(cx, ip, alias, &java);
                }
                out.binds.push(Bind {
                    cell,
                    line,
                    rust,
                    java,
                    value: value.clone(),
                    ty,
                    extracted: true,
                });
            }
            match ip.pat() {
                Some(sub) => lower_pat(cx, &sub, value, mode, out),
                None => Vec::new(),
            }
        }
        ast::Pat::LiteralPat(lp) => {
            let ty = cx.pat_ty(p);
            match pattern_literal(cx, lp, &ty) {
                Some(lit) => vec![equality(value, lit, &ty)],
                None => Vec::new(),
            }
        }
        ast::Pat::RangePat(rp) => {
            let ty = cx.pat_ty(p);
            let mut conds = Vec::new();
            if let Some(bound) = rp.start() {
                match literal_bound(cx, &bound, &ty) {
                    Some(start) => conds.push(range_cmp(&ty, value.clone(), ">=", start)),
                    None => {
                        cx.unsupported(bound.syntax(), "range bound");
                    }
                }
            }
            if let Some(bound) = rp.end() {
                match literal_bound(cx, &bound, &ty) {
                    Some(end) => {
                        let op = if rp.op_kind() == Some(ast::RangeOp::Inclusive) {
                            "<="
                        } else {
                            "<"
                        };
                        conds.push(range_cmp(&ty, value.clone(), op, end));
                    }
                    None => {
                        cx.unsupported(bound.syntax(), "range bound");
                    }
                }
            }
            conds
        }
        ast::Pat::OrPat(op) => {
            if mode != Mode::Test && op.pats().any(|p| binds_any(cx, &p)) {
                cx.unsupported(op.syntax(), "or-pattern that binds variables");
                return Vec::new();
            }
            let mut alts = Vec::new();
            for alt in op.pats() {
                let mut sub = PatLowering::default();
                let c = lower_pat(cx, &alt, value.clone(), mode, &mut sub);
                alts.push(and(c).unwrap_or(Expr::raw("true")));
            }
            or(alts).into_iter().collect()
        }
        ast::Pat::TuplePat(tp) => {
            let ty = cx.pat_ty(p);
            let ts = match ty.strip_refs() {
                Ty::Tuple(ts) => ts.clone(),
                _ => vec![Ty::Other("?".into()); tp.fields().count()],
            };
            let mut conds = Vec::new();
            for (i, f) in tp.fields().enumerate() {
                conds.extend(lower_pat(
                    cx,
                    &f,
                    expr::tuple_field(value.clone(), i, &ts),
                    mode,
                    out,
                ));
            }
            conds
        }
        ast::Pat::TupleStructPat(tp) => tuple_struct_pat(cx, p, tp, value, mode, out),
        // `Range { start, end }`
        ast::Pat::RecordPat(rp) if matches!(cx.pat_ty(p).strip_refs(), Ty::Range { .. }) => {
            let fields = rp.record_pat_field_list().into_iter();
            let mut conds = Vec::new();
            for f in fields.flat_map(|l| l.fields()) {
                let (Some(name), Some(field)) = (f.field_name(), f.pat()) else {
                    continue;
                };
                let bound = Expr::call(value.clone(), name.text().to_string(), vec![]);
                conds.extend(lower_pat(cx, &field, bound, mode, out));
            }
            conds
        }
        ast::Pat::RecordPat(rp) => record_pat(cx, p, rp, value, mode, out),
        ast::Pat::PathPat(pp) => path_pat(cx, p, pp, value),
        ast::Pat::SlicePat(sp) => slice_pat(cx, sp, value, out),
        _ => {
            cx.unsupported(p.syntax(), "pattern kind");
            Vec::new()
        }
    }
}

fn ident_name(ip: &ast::IdentPat) -> String {
    ip.name()
        .map(|n| n.text().to_string())
        .unwrap_or_else(|| "_".into())
}

fn range_cmp(ty: &Ty, value: Expr, op: &'static str, bound: Expr) -> Expr {
    match ty.strip_refs() {
        Ty::Big(_) => super::std_map::big::compare(value, op, bound),
        _ => Expr::bin(value, op, bound),
    }
}

fn literal_bound(cx: &mut Cx, p: &ast::Pat, ty: &Ty) -> Option<Expr> {
    match p {
        ast::Pat::LiteralPat(lp) => pattern_literal(cx, lp, ty),
        // `i64::MIN..=-1`, `LIMIT..`: a constant path.
        ast::Pat::PathPat(pp) => {
            let path = pp.path()?;
            match cx.sema.resolve_path(&path)? {
                ra_ap_hir::PathResolution::Def(def) => {
                    Some(super::items::lower_def_path(cx, &path, def))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn pattern_literal(cx: &mut Cx, lp: &ast::LiteralPat, ty: &Ty) -> Option<Expr> {
    let lit = lp.literal()?;
    if lp.minus_token().is_some()
        && let Ty::Big(_) = ty.strip_refs()
        && let ast::LiteralKind::IntNumber(n) = lit.kind()
    {
        let text = ra_ap_syntax::AstToken::text(&n);
        return super::std_map::big::lit(&format!("-{}", expr::split_suffix(text).0));
    }
    let e = expr::literal_expr(cx, &lit, ty);
    Some(if lp.minus_token().is_some() {
        Expr::Unary("-", Box::new(e))
    } else {
        e
    })
}

fn equality(value: Expr, lit: Expr, ty: &Ty) -> Expr {
    match ty.strip_refs() {
        Ty::Str | Ty::Big(_) => Expr::call(lit, "equals", vec![value]),
        Ty::Bool => match &lit {
            Expr::Raw(s) if s == "true" => value,
            Expr::Raw(s) if s == "false" => Expr::Unary("!", Box::new(value)),
            _ => Expr::bin(value, "==", lit),
        },
        _ => Expr::bin(value, "==", lit),
    }
}

fn tuple_struct_pat(
    cx: &mut Cx,
    p: &ast::Pat,
    tp: &ast::TupleStructPat,
    value: Expr,
    mode: Mode,
    out: &mut PatLowering,
) -> Vec<Expr> {
    let ty = cx.pat_ty(p);
    if let Ty::Option(_) = ty.strip_refs() {
        let mut conds = vec![Expr::call(value.clone(), "isPresent", vec![])];
        if let Some(inner) = tp.fields().next() {
            let value = super::slots::opened(cx, p, &inner, &value)
                .unwrap_or_else(|| Expr::call(value, "get", vec![]));
            conds.extend(lower_pat(cx, &inner, value, mode, out));
        }
        return conds;
    }
    let Some(path) = tp.path() else {
        cx.unsupported(p.syntax(), "tuple-struct pattern without a path");
        return Vec::new();
    };
    match cx.sema.resolve_path(&path) {
        Some(PathResolution::Def(ModuleDef::EnumVariant(v))) => {
            let fields = v.fields(cx.db);
            let pats = positional_pats(tp, fields.len());
            variant_pat(cx, p, v, &pats, value, mode, out)
        }
        Some(PathResolution::Def(ModuleDef::Adt(Adt::Struct(s)))) => {
            if s.name(cx.db).as_str() == "Reverse" && !local(cx, s.module(cx.db)) {
                return tp
                    .fields()
                    .next()
                    .map(|inner| lower_pat(cx, &inner, value, mode, out))
                    .unwrap_or_default();
            }
            let names = items::java_field_names(cx, &s.fields(cx.db));
            let owner = items::adt_java_name(cx, Adt::Struct(s));
            let accessor = items::foreign_record(cx, s);
            let mut conds = Vec::new();
            for (i, sub) in tp.fields().enumerate() {
                let Some(name) = names.get(i) else { continue };
                let v = struct_field(&value, &owner, name, mode, accessor);
                conds.extend(lower_pat(cx, &sub, v, mode, out));
            }
            conds
        }
        _ => {
            cx.unsupported(p.syntax(), "tuple-struct pattern");
            Vec::new()
        }
    }
}

fn record_pat(
    cx: &mut Cx,
    p: &ast::Pat,
    rp: &ast::RecordPat,
    value: Expr,
    mode: Mode,
    out: &mut PatLowering,
) -> Vec<Expr> {
    let Some(path) = rp.path() else {
        cx.unsupported(p.syntax(), "record pattern without a path");
        return Vec::new();
    };
    match cx.sema.resolve_path(&path) {
        Some(PathResolution::Def(ModuleDef::EnumVariant(v))) => {
            let pats = record_pats(cx, rp, &v.fields(cx.db));
            variant_pat(cx, p, v, &pats, value, mode, out)
        }
        Some(PathResolution::Def(ModuleDef::Adt(Adt::Struct(s)))) => {
            let decl = s.fields(cx.db);
            let names = items::java_field_names(cx, &decl);
            let owner = items::adt_java_name(cx, Adt::Struct(s));
            let accessor = items::foreign_record(cx, s);
            let mut conds = Vec::new();
            let Some(list) = rp.record_pat_field_list() else {
                return conds;
            };
            for f in list.fields() {
                // `S { x }` has no name reference: the binder pattern names the field.
                let name = match f.name_ref() {
                    Some(n) => n.text().to_string(),
                    None => match f.pat() {
                        Some(ast::Pat::IdentPat(ip)) => ident_name(&ip),
                        _ => continue,
                    },
                };
                let Some(i) = decl.iter().position(|d| d.name(cx.db).as_str() == name) else {
                    continue;
                };
                let Some(jname) = names.get(i) else { continue };
                let Some(sub) = f.pat() else { continue };
                let _ = field_ty(cx, &f).unwrap_or_else(|| cx.convert(&decl[i].ty(cx.db)));
                let field = struct_field(&value, &owner, jname, mode, accessor);
                conds.extend(lower_pat(cx, &sub, field, mode, out));
            }
            conds
        }
        _ => {
            cx.unsupported(p.syntax(), "record pattern");
            Vec::new()
        }
    }
}

fn field_ty(cx: &Cx, f: &ast::RecordPatField) -> Option<Ty> {
    let (_, ty) = cx.sema.resolve_record_pat_field(f)?;
    Some(cx.convert(&ty))
}

// One enum-variant arm: a record pattern in `if` conditions, type tests plus extraction elsewhere.
fn variant_pat(
    cx: &mut Cx,
    p: &ast::Pat,
    v: ra_ap_hir::EnumVariant,
    pats: &[FieldPat],
    value: Expr,
    mode: Mode,
    out: &mut PatLowering,
) -> Vec<Expr> {
    let Some(ctor) = variant_ctor(cx, v) else {
        cx.unsupported(p.syntax(), "pattern on a non-local enum");
        return Vec::new();
    };
    if mode == Mode::If {
        let mut comps = Vec::new();
        let mut conds = Vec::new();
        for fp in pats {
            comps.push(match component_text(cx, fp, true) {
                Some(text) => text,
                None => {
                    let part = cx.fresh("part");
                    if let Some(sub) = &fp.pat {
                        conds.extend(lower_pat(cx, sub, Expr::name(part.clone()), Mode::If, out));
                    }
                    format!("var {part}")
                }
            });
        }
        note_parts(cx, p, &comps);
        let mut all = vec![Expr::InstanceOf(
            Box::new(value),
            format!("{ctor}({})", comps.join(", ")),
        )];
        all.append(&mut conds);
        return all;
    }
    let decl = v.fields(cx.db);
    let names = variant_field_names(cx, v);
    let mut conds = vec![Expr::InstanceOf(Box::new(value.clone()), ctor.clone())];
    let mut parts = vec![None; pats.len()];
    for (i, fp) in pats.iter().enumerate() {
        let Some(name) = names.get(i) else { continue };
        let _ = &decl;
        let ty = match &fp.pat {
            Some(sub) => cx.pat_ty(sub),
            None => Ty::Other("?".into()),
        };
        let Some(sub) = &fp.pat else { continue };
        let raw = Expr::call(
            Expr::Cast(ctor.clone(), Box::new(value.clone())),
            name.clone(),
            vec![],
        );
        // The accessor runs on a raw record, so restore the component type for nested tests.
        let v = Expr::Cast(ty.boxed(), Box::new(raw));
        conds.extend(lower_pat(cx, sub, v, mode, out));
        if mode == Mode::Extract
            && let ast::Pat::IdentPat(ip) = strip_pat(sub)
            && ip.pat().is_none()
            && bind_pat_def(cx, &ip).is_none()
        {
            parts[i] = Some(cx.lookup(&ident_name(&ip)));
        }
    }
    cx.variant_parts.insert(p.syntax().clone(), parts);
    conds
}

fn strip_pat(p: &ast::Pat) -> ast::Pat {
    match p {
        ast::Pat::ParenPat(x) => x.pat().map_or_else(|| p.clone(), |i| strip_pat(&i)),
        _ => p.clone(),
    }
}

// Java component names of a variant: `Result.java` calls them `value` / `error`.
fn variant_field_names(cx: &Cx, v: ra_ap_hir::EnumVariant) -> Vec<String> {
    let e = v.parent_enum(cx.db);
    if !local(cx, e.module(cx.db)) && is_result(cx, e) {
        return match v.name(cx.db).as_str() {
            "Ok" => vec!["value".to_string()],
            "Err" => vec!["error".to_string()],
            _ => Vec::new(),
        };
    }
    items::java_field_names(cx, &v.fields(cx.db))
}

fn struct_field(value: &Expr, owner: &str, name: &str, mode: Mode, accessor: bool) -> Expr {
    let base = if mode == Mode::Extract {
        Expr::Cast(owner.to_string(), Box::new(value.clone()))
    } else {
        value.clone()
    };
    if accessor {
        Expr::call(base, name, vec![])
    } else {
        Expr::Field(Box::new(base), name.to_string())
    }
}

fn path_pat(cx: &mut Cx, p: &ast::Pat, pp: &ast::PathPat, value: Expr) -> Vec<Expr> {
    let Some(path) = pp.path() else {
        cx.unsupported(p.syntax(), "path pattern without a path");
        return Vec::new();
    };
    match cx.sema.resolve_path(&path) {
        // `usize::MAX`: a std constant reads as it does in an expression.
        Some(PathResolution::Def(def @ ModuleDef::Const(c)))
            if c.module(cx.db).krate(cx.db) != cx.module.krate(cx.db) =>
        {
            let ty = cx.pat_ty(p);
            vec![equality(value, items::lower_def_path(cx, &path, def), &ty)]
        }
        Some(PathResolution::Def(def)) => def_pat(cx, p, def, value),
        _ => {
            cx.unsupported(p.syntax(), "path pattern");
            Vec::new()
        }
    }
}

// Pattern naming a const / unit variant / unit struct rather than binding a value.
fn def_pat(cx: &mut Cx, p: &ast::Pat, def: ModuleDef, value: Expr) -> Vec<Expr> {
    let ty = cx.pat_ty(p);
    if let Ty::Option(_) = ty.strip_refs() {
        return vec![Expr::call(value, "isEmpty", vec![])];
    }
    match def {
        ModuleDef::EnumVariant(v) => {
            let e = v.parent_enum(cx.db);
            if local(cx, e.module(cx.db)) {
                if items::enum_is_plain(cx, e) {
                    vec![Expr::bin(
                        value,
                        "==",
                        Expr::raw(items::variant_java_name(cx, v)),
                    )]
                } else {
                    vec![Expr::InstanceOf(
                        Box::new(value),
                        items::variant_java_name(cx, v),
                    )]
                }
            } else if is_result(cx, e) {
                vec![Expr::InstanceOf(
                    Box::new(value),
                    escape_keyword(v.name(cx.db).as_str()),
                )]
            } else if e.name(cx.db).as_str() == "Ordering" {
                // `compareTo` may return any difference: test the sign.
                let (op, zero) = match v.name(cx.db).as_str() {
                    "Less" => ("<", "0"),
                    "Equal" => ("==", "0"),
                    _ => (">", "0"),
                };
                vec![Expr::bin(value, op, Expr::raw(zero))]
            } else {
                cx.unsupported(p.syntax(), "pattern on a non-local enum");
                Vec::new()
            }
        }
        // Unit struct: exactly one value, nothing to test.
        ModuleDef::Adt(Adt::Struct(_)) => Vec::new(),
        ModuleDef::Const(_) if let Some(n) = cx.local_names.get(&def) => {
            vec![equality(value, Expr::raw(n.clone()), &ty)]
        }
        ModuleDef::Const(c) => {
            let name = escape_keyword(
                c.name(cx.db)
                    .map(|n| n.as_str().to_string())
                    .unwrap_or_default()
                    .as_str(),
            );
            let qualified = match def.module(cx.db).map(|m| m.nearest_non_block_module(cx.db)) {
                Some(m) if m != cx.module => {
                    format!(
                        "{}.{name}",
                        crate::frontend::module_class_from(cx.db, cx.module, m)
                    )
                }
                _ => name,
            };
            vec![equality(value, Expr::raw(qualified), &ty)]
        }
        _ => {
            cx.unsupported(p.syntax(), "pattern naming a non-const item");
            Vec::new()
        }
    }
}

fn bind_pat_def(cx: &Cx, ip: &ast::IdentPat) -> Option<ModuleDef> {
    cx.sema.resolve_bind_pat_to_const(ip)
}

fn slice_pat(cx: &mut Cx, sp: &ast::SlicePat, value: Expr, out: &mut PatLowering) -> Vec<Expr> {
    let pats: Vec<ast::Pat> = sp.pats().collect();
    let rest = pats.iter().position(|p| is_rest(p));
    let fixed = pats.iter().filter(|p| !is_rest(p)).count();
    let size = || Expr::call(value.clone(), "size", vec![]);
    let mut conds = Vec::new();
    conds.push(Expr::bin(
        size(),
        if rest.is_some() { ">=" } else { "==" },
        Expr::raw(fixed.to_string()),
    ));
    let post = rest.map_or(0, |r| pats[r + 1..].iter().filter(|p| !is_rest(p)).count());
    let mut before = 0usize;
    for (i, sub) in pats.iter().enumerate() {
        if is_rest(sub) {
            continue;
        }
        let from_end = rest.is_some_and(|r| i > r);
        let idx = if from_end {
            Expr::bin(
                size(),
                "-",
                Expr::raw((post - (pats.len() - 1 - i)).to_string()),
            )
        } else {
            let at = before;
            before += 1;
            Expr::raw(at.to_string())
        };
        let elem = Expr::call(value.clone(), "get", vec![idx]);
        conds.extend(lower_pat(cx, sub, elem, Mode::Extract, out));
    }
    // `rest @ ..`: a sublist view of the leftover elements.
    if let Some(r) = rest
        && let ast::Pat::IdentPat(ip) = &pats[r]
        && ip.pat().is_some()
    {
        let line = cx.line(ip.syntax());
        let rust = ident_name(ip);
        let java = cx.declare(&rust);
        let ty = cx.pat_ty(&pats[r]);
        let start = Expr::raw(pats[..r].iter().filter(|p| !is_rest(p)).count().to_string());
        let end = if post == 0 {
            size()
        } else {
            Expr::bin(size(), "-", Expr::raw(post.to_string()))
        };
        out.binds.push(Bind {
            cell: None,
            line,
            rust,
            java,
            value: Expr::call(value.clone(), "subList", vec![start, end]),
            ty,
            extracted: true,
        });
    }
    conds
}

fn is_rest(p: &ast::Pat) -> bool {
    match p {
        ast::Pat::RestPat(_) => true,
        ast::Pat::IdentPat(ip) => matches!(ip.pat(), Some(ast::Pat::RestPat(_))),
        _ => false,
    }
}

fn binds_any(cx: &Cx, p: &ast::Pat) -> bool {
    match p {
        ast::Pat::IdentPat(ip) => bind_pat_def(cx, ip).is_none(),
        ast::Pat::ParenPat(x) => x.pat().is_some_and(|i| binds_any(cx, &i)),
        ast::Pat::RefPat(x) => x.pat().is_some_and(|i| binds_any(cx, &i)),
        ast::Pat::TuplePat(tp) => tp.fields().any(|f| binds_any(cx, &f)),
        ast::Pat::TupleStructPat(tp) => tp.fields().any(|f| binds_any(cx, &f)),
        ast::Pat::RecordPat(rp) => rp.record_pat_field_list().is_some_and(|l| {
            l.fields().any(|f| match f.pat() {
                Some(p) => binds_any(cx, &p),
                None => f.name_ref().is_some(),
            })
        }),
        ast::Pat::SlicePat(sp) => sp.pats().any(|f| binds_any(cx, &f)),
        ast::Pat::OrPat(op) => op.pats().any(|f| binds_any(cx, &f)),
        _ => false,
    }
}

fn is_binding_pat(cx: &Cx, p: &ast::Pat) -> bool {
    match p {
        ast::Pat::WildcardPat(_) => true,
        ast::Pat::IdentPat(ip) => ip.pat().is_none() && bind_pat_def(cx, ip).is_none(),
        ast::Pat::ParenPat(x) => x.pat().is_some_and(|i| is_binding_pat(cx, &i)),
        ast::Pat::RefPat(x) => x.pat().is_some_and(|i| is_binding_pat(cx, &i)),
        _ => false,
    }
}

// Whether the pattern always matches (so it can be an `else`/`default`).
fn is_total(cx: &mut Cx, p: &ast::Pat) -> bool {
    match p {
        ast::Pat::WildcardPat(_) => true,
        ast::Pat::IdentPat(ip) => match bind_pat_def(cx, ip) {
            Some(ModuleDef::Adt(Adt::Struct(s))) => s.kind(cx.db) == StructKind::Unit,
            Some(_) => false,
            None => ip.pat().is_none() || ip.pat().is_some_and(|s| is_total(cx, &s)),
        },
        ast::Pat::ParenPat(x) => x.pat().is_some_and(|i| is_total(cx, &i)),
        ast::Pat::RefPat(x) => x.pat().is_some_and(|i| is_total(cx, &i)),
        ast::Pat::TuplePat(tp) => tp.fields().all(|f| is_total(cx, &f)),
        ast::Pat::TupleStructPat(tp) => {
            tp.path().is_some_and(|path| is_struct(cx, &path))
                && tp.fields().all(|f| is_total(cx, &f))
        }
        ast::Pat::RecordPat(rp) => {
            rp.path().is_some_and(|path| is_struct(cx, &path))
                && rp
                    .record_pat_field_list()
                    .is_some_and(|l| l.fields().all(|f| f.pat().is_none_or(|p| is_total(cx, &p))))
        }
        ast::Pat::PathPat(pp) => pp
            .path()
            .is_some_and(|path| match cx.sema.resolve_path(&path) {
                Some(PathResolution::Def(ModuleDef::Adt(Adt::Struct(s)))) => {
                    s.kind(cx.db) == StructKind::Unit
                }
                _ => false,
            }),
        ast::Pat::OrPat(op) => op.pats().any(|p| is_total(cx, &p)),
        // `let [a, b, c] = arr;` on a `[T; 3]` always matches.
        ast::Pat::SlicePat(sp) => {
            let pats: Vec<ast::Pat> = sp.pats().collect();
            let rest = pats.iter().any(|q| matches!(q, ast::Pat::RestPat(_)));
            let fixed = pats
                .iter()
                .filter(|q| !matches!(q, ast::Pat::RestPat(_)))
                .count();
            let len = cx
                .sema
                .type_of_pat(p)
                .and_then(|t| t.original.as_array(cx.db))
                .map(|(_, n)| n);
            len.is_some_and(|n| if rest { n >= fixed } else { n == fixed })
                && pats
                    .iter()
                    .all(|q| matches!(q, ast::Pat::RestPat(_)) || is_total(cx, q))
        }
        _ => false,
    }
}

fn is_struct(cx: &Cx, path: &ast::Path) -> bool {
    matches!(
        cx.sema.resolve_path(path),
        Some(PathResolution::Def(ModuleDef::Adt(Adt::Struct(_))))
    )
}

// --- `?` ------------------------------------------------------------------------------------

pub fn lower_try(cx: &mut Cx, t: &ast::TryExpr, out: &mut Vec<Stmt>) -> Expr {
    // `write!(f, ...)?` writes into the StringBuilder; there is no Result at runtime.
    if let Some(inner) = t.expr()
        && (cx.in_display || super::pads::cannot_fail(cx, &inner))
    {
        return expr::lower_expr(cx, &inner, out);
    }
    // `?` on a plain line of a line-mode stdin stream cannot fail.
    if let Some(inner) = t.expr()
        && crate::lower::std_map::io::phantom_line_result(cx, &inner)
    {
        return expr::lower_expr(cx, &inner, out);
    }
    let line = cx.line(t.syntax());
    let Some(inner) = t.expr() else {
        return cx.unsupported(t.syntax(), "`?` without an operand");
    };
    let ty = cx.ty(&inner);
    // Simple mode: the operand already is the Ok value; an error propagates as an exception.
    if crate::mode::throws() && matches!(ty.strip_refs(), Ty::Result(..)) {
        if let Some(payload) = super::throws::err_payload(cx, &inner) {
            super::throws::push_throw(cx, &payload, line, out);
            return Expr::raw("null");
        }
        if let Some(v) = super::throws::try_converted(cx, t, &inner, line, out) {
            return v;
        }
        return expr::lower_expr(cx, &inner, out);
    }
    let v = expr::lower_expr(cx, &inner, out);
    match ty.strip_refs() {
        Ty::Result(ok, err) => try_result(cx, t, v, ok, err, line, out),
        Ty::Option(inner_ty) => try_option(cx, t, v, inner_ty, line, out),
        _ => cx.unsupported(t.syntax(), "`?` on a value that is not a Result or Option"),
    }
}

fn try_result(
    cx: &mut Cx,
    node: &ast::TryExpr,
    v: Expr,
    ok: &Ty,
    err: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    cx.needs_result = true;
    let want = match cx.ret_ty.as_ref().map(|t| t.strip_refs()) {
        Some(Ty::Result(_, e)) => Some((**e).clone()),
        _ => None,
    };
    let Some(want) = want else {
        return cx.unsupported(node.syntax(), "`?` outside a function returning Result");
    };
    let ok_name = cx.fresh_param("val");
    let err_name = cx.fresh_param("error");
    let hint = node
        .expr()
        .and_then(|e| super::name_hint(&e))
        .unwrap_or_else(|| "ok_value".into());
    let tmp = try_target(cx, node).unwrap_or_else(|| cx.fresh(&hint));
    let unit = ok.is_unit();
    if !unit {
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: stmt::decl_type_explicit(ok),
                name: tmp.clone(),
                init: None,
            },
        ));
    }
    let err_expr = if want == *err || is_dyn_error(&want) {
        Expr::New {
            ty: "Err<>".into(),
            args: vec![Expr::name(err_name.clone())],
        }
    } else if want.is_nameable() && !want.is_unit() && !matches!(want, Ty::Param(_)) {
        Expr::New {
            ty: "Err<>".into(),
            args: vec![Expr::call(
                Expr::raw(want.java()),
                super::conversions::name_of(cx, node.syntax(), &want, err),
                vec![Expr::name(err_name.clone())],
            )],
        }
    } else {
        return cx.unsupported(node.syntax(), "`?` error type conversion");
    };
    let arms = vec![
        Arm {
            line,
            label: format!("Ok(var {ok_name})"),
            body: if unit {
                ArmBody::Block(Block::default())
            } else {
                ArmBody::Expr(Expr::Assign(
                    Box::new(Expr::name(tmp.clone())),
                    "=",
                    Box::new(Expr::name(ok_name.clone())),
                ))
            },
        },
        Arm {
            line,
            label: format!("Err(var {err_name})"),
            body: ArmBody::Block(Block {
                stmts: vec![Stmt::new(line, StmtKind::Return(Some(err_expr)))],
                close_line: line,
            }),
        },
    ];
    out.push(Stmt::new(line, StmtKind::Switch { scrut: v, arms }));
    // The arm bindings end with the switch; later switches may reuse the words.
    cx.release_param(&ok_name);
    cx.release_param(&err_name);
    if unit {
        Expr::raw("null")
    } else {
        Expr::name(tmp)
    }
}

// The `let` binding a `?` initializes directly, declared now that its operand is lowered.
fn try_target(cx: &mut Cx, node: &ast::TryExpr) -> Option<String> {
    cx.take_let_target(node.syntax())
}

// `Box<dyn Error>` erases to its payload; no `From` conversion is involved.
fn is_dyn_error(ty: &Ty) -> bool {
    matches!(ty.strip_refs(), Ty::Other(n) if n.contains("dyn Error"))
}

fn try_option(
    cx: &mut Cx,
    node: &ast::TryExpr,
    v: Expr,
    inner_ty: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    let is_option = matches!(
        cx.ret_ty.as_ref().map(|t| t.strip_refs()),
        Some(Ty::Option(_))
    );
    if !is_option {
        return cx.unsupported(
            node.syntax(),
            "`?` on Option outside a function returning Option",
        );
    }
    // The operand is read twice (`.isEmpty()` and `.get()`).
    let v = if is_place(&v) {
        v
    } else {
        let tmp = cx.fresh("try_value");
        let ty = Ty::Option(Box::new(inner_ty.clone()));
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: stmt::decl_type(&ty),
                name: tmp.clone(),
                init: Some(v),
            },
        ));
        Expr::name(tmp)
    };
    out.push(Stmt::new(
        line,
        StmtKind::If {
            cond: Expr::call(v.clone(), "isEmpty", vec![]),
            then: Block {
                stmts: vec![Stmt::new(
                    line,
                    StmtKind::Return(Some(Expr::call(Expr::raw("Optional"), "empty", vec![]))),
                )],
                close_line: line,
            },
            els: None,
        },
    ));
    if inner_ty.is_unit() {
        return Expr::raw("null");
    }
    let hint = node
        .expr()
        .and_then(|e| super::name_hint(&e))
        .unwrap_or_else(|| "some_value".into());
    let tmp = try_target(cx, node).unwrap_or_else(|| cx.fresh(&hint));
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: stmt::decl_type_explicit(inner_ty),
            name: tmp.clone(),
            init: Some(Expr::call(v, "get", vec![])),
        },
    ));
    Expr::name(tmp)
}

// --- helpers --------------------------------------------------------------------------------

pub(crate) fn place(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    let line = cx.line(e.syntax());
    let ty = cx.ty(e);
    if ty.is_unit() {
        // Nothing to bind: keep the side effects of the expression.
        stmt::lower_to_dest(cx, e, &Dest::Discard, out);
        return Expr::raw("null");
    }
    let v = match super::slots::scrutinee(cx, e, out) {
        Some(v) => v,
        None => expr::lower_expr(cx, e, out),
    };
    if is_place(&v) {
        return v;
    }
    let tmp = cx.fresh(&super::name_hint(e).unwrap_or_else(|| "m".into()));
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: stmt::decl_type(&ty),
            name: tmp.clone(),
            init: Some(v),
        },
    ));
    Expr::name(tmp)
}

fn emit_binds(cx: &mut Cx, binds: &[Bind], out: &mut Vec<Stmt>) {
    for b in binds.iter().filter(|b| b.extracted) {
        let mut ty = stmt::decl_type(&b.ty);
        let mut init = b.value.clone();
        if let Some(ip) = &b.cell {
            cx.mark_cell(ip);
            let elem = b.ty.strip_refs().java();
            let raw = elem.split('<').next().unwrap_or(&elem);
            let value = crate::emit::render_expr(&init);
            init = Expr::raw(match raw == elem {
                true => format!("{{{value}}}"),
                false => format!("new {raw}[]{{{value}}}"),
            });
            ty = format!("{elem}[]");
        }
        out.push(Stmt::new(
            b.line,
            StmtKind::Local {
                ty,
                name: b.java.clone(),
                init: Some(init),
            },
        ));
    }
}

fn and(conds: Vec<Expr>) -> Option<Expr> {
    conds.into_iter().reduce(|a, b| Expr::bin(a, "&&", b))
}

fn or(conds: Vec<Expr>) -> Option<Expr> {
    conds.into_iter().reduce(|a, b| Expr::bin(a, "||", b))
}

fn guard_simple(g: &ast::MatchGuard) -> bool {
    !scan(g.syntax(), &|e| {
        matches!(
            e,
            ast::Expr::TryExpr(_)
                | ast::Expr::IfExpr(_)
                | ast::Expr::MatchExpr(_)
                | ast::Expr::BlockExpr(_)
                | ast::Expr::LoopExpr(_)
                | ast::Expr::WhileExpr(_)
                | ast::Expr::ForExpr(_)
                | ast::Expr::LetExpr(_)
        )
    })
}

fn arm_body_safe(body: &ast::Expr) -> bool {
    !scan(body.syntax(), &|e| {
        matches!(
            e,
            ast::Expr::ReturnExpr(_)
                | ast::Expr::BreakExpr(_)
                | ast::Expr::ContinueExpr(_)
                | ast::Expr::TryExpr(_)
        )
    })
}

// Whether any expression under `node` matches `pred`; closures are separate scopes.
fn scan(node: &SyntaxNode, pred: &dyn Fn(&ast::Expr) -> bool) -> bool {
    if ast::ClosureExpr::can_cast(node.kind()) {
        return false;
    }
    if let Some(e) = ast::Expr::cast(node.clone())
        && pred(&e)
    {
        return true;
    }
    node.children().any(|c| scan(&c, pred))
}
