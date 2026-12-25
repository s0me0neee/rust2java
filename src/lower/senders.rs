// Which `Sender`s a block drops when it ends. Rust drops an owned Sender at the end of its scope
// unless it was moved; here a Sender counts as kept only if every use borrows it (`tx.send(..)`,
// `&tx`, `drop(tx)`), and anything else hands it to an owner that drops it itself.

use ra_ap_hir::{Local, ModuleDef, PathResolution};
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasArgList};

use super::Cx;
use crate::lower::std_map::sync::is_sender;
use crate::ty::Ty;

// The Java names of the Sender parameters a function body (`list`) owns until it returns.
pub fn param_drops(cx: &Cx, list: &ast::StmtList) -> Vec<String> {
    let Some(f) = list
        .syntax()
        .parent()
        .and_then(ast::BlockExpr::cast)
        .and_then(|b| b.syntax().parent())
        .and_then(ast::Fn::cast)
    else {
        return Vec::new();
    };
    let Some(params) = f.param_list() else {
        return Vec::new();
    };
    let body = list.syntax().clone();
    params
        .params()
        .filter_map(|p| match p.pat()? {
            ast::Pat::IdentPat(ip) => Some(ip),
            _ => None,
        })
        .filter_map(|ip| owned_sender(cx, &ip, &body))
        .collect()
}

// The Java names of the Sender bindings a `let` introduces that its block owns until it ends.
pub fn let_drops(cx: &Cx, l: &ast::LetStmt) -> Vec<String> {
    let (Some(pat), Some(block)) = (l.pat(), l.syntax().parent()) else {
        return Vec::new();
    };
    pat.syntax()
        .descendants()
        .filter_map(ast::IdentPat::cast)
        .filter_map(|ip| owned_sender(cx, &ip, &block))
        .collect()
}

fn owned_sender(cx: &Cx, ip: &ast::IdentPat, scope: &SyntaxNode) -> Option<String> {
    let local = cx.sema.to_def(ip)?;
    if !is_sender(&cx.convert(&local.ty(cx.db))) {
        return None;
    }
    if cx
        .expanded_descendants(scope)
        .into_iter()
        .filter_map(ast::PathExpr::cast)
        .filter(|pe| refers_to(cx, pe, local))
        .any(|pe| moves(&pe))
    {
        return None;
    }
    Some(cx.lookup(local.name(cx.db).as_str()))
}

fn refers_to(cx: &Cx, pe: &ast::PathExpr, local: Local<'_>) -> bool {
    matches!(
        pe.path().and_then(|p| cx.sema.resolve_path(&p)),
        Some(PathResolution::Local(l)) if l == local
    )
}

// A use that may move the Sender: anything but a method receiver, a borrow or `drop(tx)`, or
// any use inside a `move` closure.
fn moves(pe: &ast::PathExpr) -> bool {
    let node = pe.syntax();
    if node
        .ancestors()
        .filter_map(ast::ClosureExpr::cast)
        .any(|c| c.move_token().is_some())
    {
        return true;
    }
    let Some(parent) = node.parent() else {
        return true;
    };
    if let Some(m) = ast::MethodCallExpr::cast(parent.clone()) {
        return m.receiver().is_none_or(|r| r.syntax() != node);
    }
    if ast::RefExpr::can_cast(parent.kind()) {
        return false;
    }
    // `drop(tx)`: dropped right there, and a second drop does nothing.
    if let Some(call) = parent.parent().and_then(ast::CallExpr::cast)
        && ast::ArgList::can_cast(parent.kind())
        && call
            .expr()
            .is_some_and(|f| f.syntax().text().to_string().ends_with("drop"))
        && call.arg_list().is_some_and(|a| a.args().count() == 1)
    {
        return false;
    }
    true
}

// A Sender whose drop nobody can see (kept in a struct, a collection, or shared through an `Arc`)
// would leave the receiver waiting forever, or end it early.
pub fn report_stored(cx: &mut Cx, root: &SyntaxNode) {
    const WHY: &str = "(its drop can't be tracked, so the receiver would never see the disconnect)";
    for n in root.descendants() {
        let ty = match ast::RecordField::cast(n.clone()) {
            Some(f) => f.ty(),
            None => ast::TupleField::cast(n).and_then(|f| f.ty()),
        };
        if let Some(t) = ty
            && holds_sender(&cx.type_ref(&t))
        {
            cx.unsupported(t.syntax(), &format!("`Sender` stored in a field {WHY}"));
        }
    }
    for n in cx.expanded_descendants(root) {
        let Some(e) = ast::Expr::cast(n) else {
            continue;
        };
        if matches!(e, ast::Expr::PathExpr(_) | ast::Expr::MethodCallExpr(_))
            && e.syntax().parent().is_some_and(|p| {
                ast::ArgList::can_cast(p.kind()) || ast::ArrayExpr::can_cast(p.kind())
            })
            && is_owned_sender(cx, &e)
            && stored(cx, &e)
        {
            cx.unsupported(e.syntax(), &format!("`Sender` stored in a value {WHY}"));
        }
    }
}

fn is_owned_sender(cx: &Cx, e: &ast::Expr) -> bool {
    let ty = cx.ty(e);
    !matches!(ty, Ty::Ref { .. }) && is_sender(&ty)
}

fn holds_sender(t: &Ty) -> bool {
    match t.strip_refs() {
        Ty::Vec(t) | Ty::Deque(t) | Ty::Heap(t) | Ty::Option(t) | Ty::Set { t, .. } => {
            holds_sender(t)
        }
        Ty::Map { k, v, .. } => holds_sender(k) || holds_sender(v),
        Ty::Tuple(ts) => ts.iter().any(holds_sender),
        t => is_sender(t),
    }
}

// An argument of a std call (`v.push(tx)`, `Arc::new(tx)`) or an enum constructor (`Some(tx)`).
fn stored(cx: &Cx, e: &ast::Expr) -> bool {
    let Some(parent) = e.syntax().parent() else {
        return false;
    };
    if ast::ArrayExpr::can_cast(parent.kind()) {
        return true;
    }
    let Some(call) = parent.parent() else {
        return false;
    };
    if let Some(m) = ast::MethodCallExpr::cast(call.clone()) {
        return cx
            .sema
            .resolve_method_call(&m)
            .is_none_or(|f| !super::calls::is_local_fn(cx, f));
    }
    let Some(ast::Expr::PathExpr(pe)) = ast::CallExpr::cast(call).and_then(|c| c.expr()) else {
        return false;
    };
    match pe.path().and_then(|p| cx.sema.resolve_path(&p)) {
        Some(PathResolution::Def(ModuleDef::Function(f))) => {
            !super::calls::is_local_fn(cx, f) && f.name(cx.db).as_str() != "drop"
        }
        Some(PathResolution::Def(ModuleDef::EnumVariant(_))) => true,
        _ => false,
    }
}
