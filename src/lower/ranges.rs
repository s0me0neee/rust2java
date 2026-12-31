// `a..b` and `a..=b`: a stream where Rust iterates one, a `Range` record where it is a value.
use super::{Cx, expr, iter, strip_parens};
use crate::jir::{Block, Expr, Stmt, StmtKind};
use crate::ty::{Ty, range_class};
use ra_ap_hir::{Local, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{
    AstNode, SyntaxNode,
    ast::{self, HasArgList, HasName},
};

pub fn note_own_names(sema: &Semantics<RootDatabase>, units: &[crate::frontend::Unit]) {
    let own = |n: SyntaxNode| {
        ast::Item::cast(n).is_some_and(|i| {
            let name = match i {
                ast::Item::Struct(s) => s.name(),
                ast::Item::Enum(e) => e.name(),
                ast::Item::Trait(t) => t.name(),
                _ => None,
            };
            name.is_some_and(|n| matches!(&*n.text(), "Range" | "RangeInclusive"))
        })
    };
    let taken = units
        .iter()
        .any(|u| sema.parse(u.file_id).syntax().descendants().any(own));
    crate::ty::set_range_taken(taken);
}

fn is_range(cx: &Cx, e: &ast::Expr) -> bool {
    use ra_ap_hir::Adt;
    let Some(info) = cx.sema.type_of_expr(e) else {
        return false;
    };
    let ty = info.original.strip_references();
    matches!(ty.as_adt(), Some(Adt::Struct(_))) && matches!(cx.convert(&ty), Ty::Range { .. })
}

// A range type as the stream of its items.
pub fn as_iter(ty: Ty) -> Ty {
    match ty {
        Ty::Range { t, .. } => Ty::Iter(t),
        Ty::Ref { mutable, inner } => Ty::Ref {
            mutable,
            inner: Box::new(as_iter(*inner)),
        },
        ty => ty,
    }
}

fn becomes_iter<'db>(cx: &Cx<'_, 'db>, t: &ra_ap_hir::Type<'db>) -> bool {
    matches!(cx.convert(t).strip_refs(), Ty::Iter(_))
}

// Whether Rust iterates the range `e` where it stands.
pub fn iterated(cx: &Cx, e: &ast::Expr) -> bool {
    if cx.local_of_path(e).is_some_and(|l| stepped(cx, l)) {
        return true;
    }
    let mut node = e.syntax().clone();
    while let Some(parent) = node.parent() {
        if let Some(e) = ast::Expr::cast(node.clone())
            && let Some(info) = cx.sema.type_of_expr(&e)
            && info.adjusted.is_some_and(|t| becomes_iter(cx, &t))
        {
            return true;
        }
        if let Some(l) = ast::LetStmt::cast(parent.clone()) {
            let own = match l.pat() {
                Some(ast::Pat::IdentPat(ip)) => cx.sema.to_def(&ip),
                _ => None,
            };
            return own.is_some_and(|l| stepped(cx, l))
                || l.ty()
                    .is_some_and(|t| matches!(cx.type_ref(&t), Ty::Iter(_)));
        }
        if let Some(f) = ast::RecordExprField::cast(parent.clone()) {
            let field = cx.sema.resolve_record_field(&f);
            return field.is_some_and(|(f, ..)| becomes_iter(cx, &f.ty(cx.db)));
        }
        if let Some(f) = ast::Fn::cast(parent.clone()) {
            return returns_iter(cx, &f);
        }
        if ast::ArgList::can_cast(parent.kind()) {
            let Some(call) = parent.parent().and_then(ast::Expr::cast) else {
                return false;
            };
            if is_box(&call) {
                node = call.syntax().clone();
                continue;
            }
            return parameter_iterates(cx, &call, &node);
        }
        node = match ast::Expr::cast(parent.clone()) {
            Some(ast::Expr::MethodCallExpr(m)) => return method_iterates(cx, &m),
            Some(ast::Expr::ForExpr(_)) => return true,
            Some(ast::Expr::RefExpr(r)) if r.mut_token().is_none() => return false,
            Some(ast::Expr::ReturnExpr(r)) => {
                let holder = r
                    .syntax()
                    .ancestors()
                    .find(|n| ast::ClosureExpr::can_cast(n.kind()) || ast::Fn::can_cast(n.kind()));
                return match holder {
                    Some(n) if let Some(f) = ast::Fn::cast(n.clone()) => returns_iter(cx, &f),
                    Some(n) => closure_iterates(&n),
                    None => false,
                };
            }
            Some(ast::Expr::ClosureExpr(c)) => return closure_iterates(c.syntax()),
            Some(ast::Expr::BinExpr(b)) => {
                return b.op_kind() == Some(ast::BinaryOp::Assignment { op: None })
                    && b.rhs().is_some_and(|r| *r.syntax() == node)
                    && b.lhs()
                        .and_then(|l| cx.local_of_path(&l))
                        .is_some_and(|l| stepped(cx, l));
            }
            Some(
                e @ (ast::Expr::ParenExpr(_)
                | ast::Expr::RefExpr(_)
                | ast::Expr::BlockExpr(_)
                | ast::Expr::IfExpr(_)
                | ast::Expr::MatchExpr(_)),
            ) => e.syntax().clone(),
            Some(_) => return false,
            None if ast::StmtList::can_cast(parent.kind())
                || ast::MatchArm::can_cast(parent.kind())
                || ast::MatchArmList::can_cast(parent.kind()) =>
            {
                parent
            }
            None => return false,
        };
    }
    false
}

fn is_box(call: &ast::Expr) -> bool {
    matches!(call, ast::Expr::CallExpr(c)
        if c.expr().is_some_and(|f| f.syntax().text() == "Box::new"))
}

fn returns_iter(cx: &Cx, f: &ast::Fn) -> bool {
    let def = cx.sema.to_def(f);
    def.is_some_and(|d| becomes_iter(cx, &d.ret_type(cx.db)))
}

fn closure_iterates(c: &SyntaxNode) -> bool {
    let call = c.parent().and_then(|a| a.parent());
    call.and_then(ast::MethodCallExpr::cast)
        .and_then(|m| m.name_ref())
        .is_some_and(|n| n.text() == "flat_map")
}

fn method_iterates(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    match cx.sema.resolve_method_call(m) {
        // The program's own trait: iterating only where it is for every iterator.
        Some(f) if f.module(cx.db).krate(cx.db).origin(cx.db).is_local() => f
            .self_param(cx.db)
            .is_some_and(|p| becomes_iter(cx, &p.ty(cx.db))),
        // Its own methods and those of `Clone`, `PartialEq`, `Into`.. read it.
        Some(f) => {
            use ra_ap_hir::{AsAssocItem, AssocItemContainer};
            let holder = f.as_assoc_item(cx.db).map(|a| a.container(cx.db));
            let holder = match holder {
                Some(AssocItemContainer::Trait(t)) => Some(t),
                Some(AssocItemContainer::Impl(i)) => i.trait_(cx.db),
                None => None,
            };
            holder.is_some_and(|t| t.name(cx.db).as_str().ends_with("Iterator"))
        }
        None => false,
    }
}

fn parameter_iterates(cx: &Cx, call: &ast::Expr, arg: &SyntaxNode) -> bool {
    let args = match call {
        ast::Expr::CallExpr(c) => c.arg_list(),
        ast::Expr::MethodCallExpr(m) => m.arg_list(),
        _ => None,
    };
    let Some(at) = args.and_then(|l| l.args().position(|a| a.syntax() == arg)) else {
        return false;
    };
    let ty = match call {
        ast::Expr::MethodCallExpr(m) => cx
            .sema
            .resolve_method_call(m)
            .and_then(|f| Some(f.params_without_self(cx.db).get(at)?.ty().clone())),
        ast::Expr::CallExpr(c) => {
            let Some(ast::Expr::PathExpr(p)) = c.expr() else {
                return false;
            };
            match p.path().and_then(|p| cx.sema.resolve_path(&p)) {
                Some(PathResolution::Def(ModuleDef::Function(f))) => {
                    f.assoc_fn_params(cx.db).get(at).map(|p| p.ty().clone())
                }
                Some(PathResolution::Def(ModuleDef::Adt(ra_ap_hir::Adt::Struct(s)))) => {
                    s.fields(cx.db).get(at).map(|f| f.ty(cx.db))
                }
                Some(PathResolution::Def(ModuleDef::EnumVariant(v))) => {
                    v.fields(cx.db).get(at).map(|f| f.ty(cx.db))
                }
                _ => None,
            }
        }
        _ => None,
    };
    ty.is_some_and(|t| becomes_iter(cx, &t))
}

// A range local that is only stepped by hand (`it.next()`) and looped over: an iterator in Java.
pub fn stepped<'db>(cx: &Cx<'_, 'db>, local: Local<'db>) -> bool {
    if let Some(known) = cx.stepped.borrow().get(&local) {
        return *known;
    }
    // Asked again while it is being worked out.
    cx.stepped.borrow_mut().insert(local, false);
    let answer = only_stepped(cx, local).unwrap_or(false);
    cx.stepped.borrow_mut().insert(local, answer);
    answer
}

fn only_stepped<'db>(cx: &Cx<'_, 'db>, local: Local<'db>) -> Option<bool> {
    if !matches!(cx.convert(&local.ty(cx.db)), Ty::Range { .. }) {
        return Some(false);
    }
    let ip = local.primary_source(cx.db).into_ident_pat()?;
    let scope = cx.enclosing_fn(ip.syntax())?;
    if !iter::is_pulled(cx, local, &scope) {
        return Some(false);
    }
    let uses = cx.expanded_descendants(&scope).into_iter();
    let mut uses = uses
        .filter_map(ast::PathExpr::cast)
        .map(ast::Expr::PathExpr)
        .filter(|p| cx.local_of_path(p) == Some(local));
    Some(uses.all(|p| iterated(cx, &p)))
}

pub fn is_value(cx: &Cx, e: &ast::Expr) -> bool {
    !matches!(place(e.clone()), ast::Expr::RangeExpr(_))
        && is_range(cx, e)
        && cx.local_of_path(e).is_none_or(|l| !stepped(cx, l))
}

pub fn has_bounds(cx: &Cx, e: &ast::Expr) -> bool {
    iter::range_parts(e).is_some() || is_value(cx, e)
}

// `r` in `r.clone()`, `&r` and `(r)`: a record needs no copy.
pub fn place(e: ast::Expr) -> ast::Expr {
    let inner = match strip_parens(&e) {
        ast::Expr::MethodCallExpr(m) if iter::method_name(&m) == "clone" => m.receiver(),
        ast::Expr::RefExpr(r) => r.expr(),
        e => return e,
    };
    inner.map_or(e, place)
}

// The bounds of a range value as Java expressions, each safe to repeat.
pub fn value_bounds(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<(Expr, Expr, bool)> {
    if !is_value(cx, e) {
        return None;
    }
    let e = place(e.clone());
    let ty = cx.value_ty(&e);
    let v = value(cx, &e, out);
    let line = cx.line(e.syntax());
    bounds_of(cx, v, &ty, line, out)
}

// One bound of a range value, which then needs no temp.
pub fn value_bound(cx: &mut Cx, e: &ast::Expr, first: bool, out: &mut Vec<Stmt>) -> Option<Expr> {
    if !is_value(cx, e) {
        return None;
    }
    let v = value(cx, &place(e.clone()), out);
    let name = if first { "start" } else { "end" };
    Some(Expr::call(v, name, vec![]))
}

fn bounds_of(
    cx: &mut Cx,
    v: Expr,
    ty: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<(Expr, Expr, bool)> {
    let Ty::Range { inclusive, .. } = ty.strip_refs() else {
        return None;
    };
    if let Expr::New { ty, args } = &v
        && ty.starts_with(&range_class(*inclusive))
        && let [a, b] = args.as_slice()
    {
        return Some((a.clone(), b.clone(), *inclusive));
    }
    let v = iter::ensure_simple(cx, v, ty, line, out);
    let start = Expr::call(v.clone(), "start", vec![]);
    Some((start, Expr::call(v, "end", vec![]), *inclusive))
}

// `e` as the record, even where Rust iterates it.
pub fn value(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    let outer = cx.range_value.replace(e.syntax().clone());
    let v = expr::lower_expr(cx, e, out);
    cx.range_value = outer;
    v
}

pub fn new(ty: &Ty, start: Expr, end: Expr) -> Expr {
    let inclusive = matches!(
        ty.strip_refs(),
        Ty::Range {
            inclusive: true,
            ..
        }
    );
    Expr::New {
        ty: format!("{}<>", range_class(inclusive)),
        args: vec![start, end],
    }
}

// A range value that Rust iterates here, as a stream of its items.
pub fn lower_iterated(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let place = matches!(
        e,
        ast::Expr::PathExpr(_)
            | ast::Expr::FieldExpr(_)
            | ast::Expr::IndexExpr(_)
            | ast::Expr::PrefixExpr(_)
            | ast::Expr::TryExpr(_)
            | ast::Expr::MethodCallExpr(_)
            | ast::Expr::CallExpr(_)
    );
    if !place
        || cx.range_value.as_ref() == Some(e.syntax())
        || is_box(e)
        || !is_range(cx, e)
        || cx.local_of_path(e).is_some_and(|l| stepped(cx, l))
        || !iterated(cx, e)
    {
        return None;
    }
    let ty = cx.value_ty(e);
    let v = value(cx, e, out);
    let line = cx.line(e.syntax());
    let (a, b, inclusive) = bounds_of(cx, v, &ty, line, out)?;
    let Ty::Range { t, .. } = ty.strip_refs() else {
        return None;
    };
    Some(iter::range_stream(cx, t, a, b, inclusive))
}

// A method that uses up part of a range kept as a value, where that shows later.
pub fn leaves_rest(cx: &Cx, m: &ast::MethodCallExpr, recv: &ast::Expr) -> bool {
    let partial = matches!(
        iter::method_name(m).as_str(),
        "by_ref"
            | "nth"
            | "nth_back"
            | "any"
            | "all"
            | "find"
            | "find_map"
            | "position"
            | "rposition"
            | "try_fold"
            | "try_for_each"
    );
    let recv = strip_parens(recv);
    if !partial || !expr::stable_place(&recv) || !is_value(cx, &recv) {
        return false;
    }
    let Some(local) = cx.local_of_path(&recv) else {
        return true;
    };
    let Some(scope) = cx.enclosing_fn(recv.syntax()) else {
        return true;
    };
    let nodes = cx.expanded_descendants(&scope).into_iter();
    let uses = nodes
        .filter_map(ast::PathExpr::cast)
        .filter(|p| cx.local_of_path(&ast::Expr::PathExpr(p.clone())) == Some(local))
        .count();
    let own = local.primary_source(cx.db).into_ident_pat();
    let looped = |n: &SyntaxNode| {
        n.ancestors().find(|n| {
            ast::AnyHasLoopBody::can_cast(n.kind()) || ast::ClosureExpr::can_cast(n.kind())
        })
    };
    uses > 1 || own.is_none_or(|ip| looped(ip.syntax()) != looped(recv.syntax()))
}

// `r.next()` on a range kept as a value: the place gets the shorter range.
pub fn step(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let back = match iter::method_name(m).as_str() {
        "next" => false,
        "next_back" => true,
        _ => return None,
    };
    if !is_value(cx, recv) || !expr::stable_place(recv) {
        return None;
    }
    let ty = cx.value_ty(recv).strip_refs().clone();
    let Ty::Range { t, .. } = &ty else {
        return None;
    };
    if !matches!(**t, Ty::Int(_)) {
        return None;
    }
    let line = cx.line(m.syntax());
    let v = value(cx, recv, out);
    let (a, b, inclusive) = bounds_of(cx, v, &ty, line, out)?;
    let name = cx.fresh(if back { "last" } else { "next" });
    let empty = Expr::raw(format!("Optional.<{}>empty()", t.boxed()));
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: Ty::Option(t.clone()).java(),
            name: name.clone(),
            init: Some(empty),
        },
    ));
    let one = || Expr::raw("1");
    let taken = match (back, inclusive) {
        (false, _) => a.clone(),
        (true, true) => b.clone(),
        (true, false) => Expr::bin(b.clone(), "-", one()),
    };
    let rest = match back {
        false => new(&ty, Expr::bin(a.clone(), "+", one()), b.clone()),
        true => new(&ty, a.clone(), Expr::bin(b.clone(), "-", one())),
    };
    let mut then = vec![Stmt::new(
        line,
        StmtKind::Expr(Expr::Assign(
            Box::new(Expr::name(&name)),
            "=",
            Box::new(Expr::call(Expr::raw("Optional"), "of", vec![taken])),
        )),
    )];
    let outer = cx.range_value.replace(recv.syntax().clone());
    let write = expr::place_assign(cx, recv, "=", rest, &mut then);
    cx.range_value = outer;
    then.push(Stmt::new(line, StmtKind::Expr(write)));
    let test = Expr::bin(a, if inclusive { "<=" } else { "<" }, b);
    out.push(Stmt::new(
        line,
        StmtKind::If {
            cond: test,
            then: Block {
                stmts: then,
                close_line: line,
            },
            els: None,
        },
    ));
    Some(Expr::name(name))
}
