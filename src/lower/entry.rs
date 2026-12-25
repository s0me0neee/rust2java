// `match m.entry(k) { Occupied(e) => .., Vacant(e) => .. }` tests `m.containsKey(k)`; `e` is not a
// Java object but a name for the slot, so `e.get()` reads `m.get(k)` and `e.insert(v)` puts.

use ra_ap_hir::{ModuleDef, PathResolution};
use ra_ap_syntax::{AstNode, ast, ast::HasArgList};

use super::stmt::{self, Dest};
use super::{Cx, expr, strip_parens};
use crate::emit::render_expr as render;
use crate::jir::{Block, Expr, Stmt, StmtKind};
use crate::ty::Ty;

// `m.entry(k)` on a map: the map and the key.
fn entry_call(cx: &Cx, e: &ast::Expr) -> Option<(ast::Expr, ast::Expr)> {
    let ast::Expr::MethodCallExpr(m) = strip_parens(e) else {
        return None;
    };
    let map = m.receiver()?;
    if m.name_ref()?.text() != "entry" || !matches!(cx.ty(&map).strip_refs(), Ty::Map { .. }) {
        return None;
    }
    Some((map, m.arg_list()?.args().next()?))
}

pub(super) fn is_entry(cx: &Cx, e: &ast::Expr) -> bool {
    entry_call(cx, e).is_some()
}

// `Entry::Occupied(e)` is `Some((true, e))`.
fn entry_pat(cx: &Cx, p: &ast::Pat) -> Option<(bool, Option<ast::IdentPat>)> {
    let ast::Pat::TupleStructPat(tp) = p else {
        return None;
    };
    let Some(PathResolution::Def(ModuleDef::EnumVariant(v))) = cx.sema.resolve_path(&tp.path()?)
    else {
        return None;
    };
    if v.parent_enum(cx.db).name(cx.db).as_str() != "Entry" {
        return None;
    }
    let binder = match tp.fields().next()? {
        ast::Pat::IdentPat(ip) if ip.pat().is_none() => Some(ip),
        ast::Pat::WildcardPat(_) | ast::Pat::RestPat(_) => None,
        _ => return None,
    };
    Some((v.name(cx.db).as_str() == "Occupied", binder))
}

fn bind(cx: &mut Cx, binder: Option<ast::IdentPat>, map: &Expr, key: &Expr) {
    if let Some(local) = binder.and_then(|ip| cx.sema.to_def(&ip)) {
        cx.entry_aliases.insert(local, (render(map), render(key)));
    }
}

fn test(map: &Expr, key: &Expr, occupied: bool) -> Expr {
    let has = Expr::call(map.clone(), "containsKey", vec![key.clone()]);
    if occupied {
        has
    } else {
        Expr::Unary("!", Box::new(has))
    }
}

// The key is read more than once: a literal or a name stays, anything else is computed first.
fn key_place(cx: &mut Cx, key: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    if matches!(key, ast::Expr::Literal(_)) {
        return expr::lower_expr(cx, key, out);
    }
    let v = expr::lower_expr(cx, key, out);
    if matches!(v, Expr::Name(_)) {
        return v;
    }
    let ty = stmt::decl_type(&cx.ty(key));
    let line = cx.line(key.syntax());
    Expr::name(super::std_map::push_local(
        cx,
        line,
        ty,
        Some(v),
        out,
        "key",
    ))
}

pub(super) fn lower_match(
    cx: &mut Cx,
    m: &ast::MatchExpr,
    scrut: &ast::Expr,
    arms: &[ast::MatchArm],
    dest: &Dest,
    out: &mut Vec<Stmt>,
) -> bool {
    let Some((map, key)) = entry_call(cx, scrut) else {
        return false;
    };
    let [first, second] = arms else { return false };
    let (Some(p1), Some(p2)) = (first.pat(), second.pat()) else {
        return false;
    };
    let Some((occupied, b1)) = entry_pat(cx, &p1) else {
        return false;
    };
    let b2 = match (entry_pat(cx, &p2), &p2) {
        (Some((o, b)), _) if o != occupied => b,
        (None, ast::Pat::WildcardPat(_)) => None,
        _ => return false,
    };
    if first.guard().is_some() || second.guard().is_some() {
        return false;
    }
    let map = super::pat::place(cx, &map, out);
    let key = key_place(cx, &key, out);
    bind(cx, b1, &map, &key);
    bind(cx, b2, &map, &key);
    let branch = |cx: &mut Cx, arm: &ast::MatchArm| {
        let mut stmts = Vec::new();
        cx.push_scope();
        if let Some(e) = arm.expr() {
            stmt::lower_to_dest(cx, &e, dest, &mut stmts);
        }
        cx.pop_scope();
        // `{ .. }` around an arm is the branch's own block.
        if let [
            Stmt {
                kind: StmtKind::Block(b),
                ..
            },
        ] = stmts.as_slice()
        {
            stmts = b.stmts.clone();
        }
        Block {
            stmts,
            close_line: cx.end_line(arm.syntax()),
        }
    };
    let then = branch(cx, first);
    let els = branch(cx, second);
    let cond = test(&map, &key, occupied);
    let els = (!els.stmts.is_empty())
        .then(|| Box::new(Stmt::new(cx.line(second.syntax()), StmtKind::Block(els))));
    out.push(Stmt::new(
        cx.line(m.syntax()),
        StmtKind::If { cond, then, els },
    ));
    true
}

// `if let Entry::Vacant(e) = m.entry(k)`.
pub(super) fn condition(
    cx: &mut Cx,
    p: &ast::Pat,
    init: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let (map, key) = entry_call(cx, init)?;
    let (occupied, binder) = entry_pat(cx, p)?;
    let map = super::pat::place(cx, &map, out);
    let key = key_place(cx, &key, out);
    bind(cx, binder, &map, &key);
    Some(test(&map, &key, occupied))
}

// The slot `e` names in `e.get_mut()`, with the method called on it.
fn slot(cx: &Cx, m: &ast::MethodCallExpr) -> Option<(String, String, String)> {
    let local = cx.local_of_path(&m.receiver()?)?;
    let (map, key) = cx.entry_aliases.get(&local)?.clone();
    Some((map, key, m.name_ref()?.text().to_string()))
}

// `*e.get_mut() = v`, `e.get_mut().push('x')`: the map slot written through.
pub(super) fn written_slot(cx: &Cx, place: &ast::Expr) -> Option<(String, String)> {
    let inner = match strip_parens(place) {
        ast::Expr::PrefixExpr(p) if p.op_kind() == Some(ast::UnaryOp::Deref) => {
            strip_parens(&p.expr()?)
        }
        e => e,
    };
    let ast::Expr::MethodCallExpr(m) = inner else {
        return None;
    };
    let (map, key, name) = slot(cx, &m)?;
    matches!(name.as_str(), "get_mut" | "into_mut").then_some((map, key))
}

// `let v = e.into_mut();` / `let v = e.insert(0);` of a value Java can't share: `v` is the slot too.
pub(super) fn slot_let(
    cx: &mut Cx,
    init: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Option<(String, String)> {
    let ast::Expr::MethodCallExpr(m) = strip_parens(init) else {
        return None;
    };
    let (map, key, name) = slot(cx, &m)?;
    match name.as_str() {
        "get_mut" | "into_mut" => Some((map, key)),
        "insert" if is_vacant(cx, &m) => {
            let put = put(cx, &m, &map, &key, out)?;
            out.push(Stmt::new(cx.line(m.syntax()), StmtKind::Expr(put)));
            Some((map, key))
        }
        _ => None,
    }
}

fn is_vacant(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    cx.sema
        .resolve_method_call(m)
        .is_some_and(|f| super::calls::std_fn_key(cx, f).starts_with("Vacant"))
}

fn put(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    map: &str,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let v = expr::lower_expr(cx, &m.arg_list()?.args().next()?, out);
    Some(Expr::call(Expr::name(map), "put", vec![Expr::name(key), v]))
}

pub(super) fn method(cx: &mut Cx, m: &ast::MethodCallExpr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let (map, key, name) = slot(cx, m)?;
    let get = Expr::call(Expr::name(&map), "get", vec![Expr::name(&key)]);
    let remove = Expr::call(Expr::name(&map), "remove", vec![Expr::name(&key)]);
    Some(match name.as_str() {
        "get" | "get_mut" | "into_mut" => get,
        "key" | "into_key" => Expr::name(&key),
        "remove" => remove,
        "remove_entry" => Expr::call(Expr::raw("Map"), "entry", vec![Expr::name(&key), remove]),
        "insert" => {
            let put = put(cx, m, &map, &key, out)?;
            let unused = m
                .syntax()
                .parent()
                .is_some_and(|p| ast::ExprStmt::can_cast(p.kind()));
            if unused || !is_vacant(cx, m) {
                put
            } else {
                // A vacant slot hands back the new value, where `put` returns the old one.
                out.push(Stmt::new(cx.line(m.syntax()), StmtKind::Expr(put)));
                get
            }
        }
        _ => return None,
    })
}
