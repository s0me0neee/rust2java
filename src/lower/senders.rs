// Which `Sender`s a block drops when it ends. Rust drops an owned Sender at the end of its scope
// unless it was moved; here a Sender counts as kept only if every use borrows it (`tx.send(..)`,
// `&tx`, `drop(tx)`), and anything else hands it to an owner that drops it itself.

use ra_ap_hir::{Local, PathResolution};
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasArgList};

use super::Cx;
use crate::lower::std_map::sync::is_sender;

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
