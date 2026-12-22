// `std::thread` and `std::sync::mpsc` on the runtime in `thread_helpers.java`: real Java threads
// under one global lock (see there), with channels that count their live Senders.

use super::*;
use crate::jir::{Block, LambdaBody};

const THREAD_HELPERS: &str = include_str!("../../support/helpers/thread_helpers.java");

pub(crate) fn helpers(cx: &mut Cx) {
    cx.uses_threads = true;
    cx.needs_result = true;
    super::super::fmt::file_helper(cx, THREAD_HELPERS);
}

pub(super) fn fn_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    ret: &Ty,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    // std's own module names differ from the public paths (`functions::spawn`, `mpsc` as `sync`).
    let key = match key.strip_prefix("std::").unwrap_or(key) {
        "functions::spawn" => "thread::spawn",
        "functions::sleep" => "thread::sleep",
        "functions::yield_now" => "thread::yield_now",
        "scoped::scope" => "thread::scope",
        "sync::channel" => "mpsc::channel",
        "sync::sync_channel" => "mpsc::sync_channel",
        k => k,
    };
    let line = cx.line(c.syntax());
    match key {
        "thread::spawn" | "Builder::spawn" => {
            let closure = arg_asts(c).into_iter().next()?;
            helpers(cx);
            Some(spawn_call(cx, None, &closure, out))
        }
        "thread::scope" => {
            let closure = arg_asts(c).into_iter().next()?;
            helpers(cx);
            let unit = matches!(cx.ty(&closure), Ty::Fn { ret, .. } if ret.is_unit());
            let f = expr::lower_expr(cx, &closure, out);
            Some(Expr::static_call(
                if unit { "thr_scope_unit" } else { "thr_scope" },
                vec![f],
            ))
        }
        "thread::sleep" if cx.uses_threads => {
            helpers(cx);
            let d = expr::call_args(cx, c, out).pop()?;
            Some(Expr::static_call("thr_sleep", vec![d]))
        }
        "thread::yield_now" => {
            helpers(cx);
            Some(Expr::static_call("thr_give", vec![]))
        }
        "mpsc::channel" | "mpsc::sync_channel" => {
            helpers(cx);
            let cap = if key == "mpsc::channel" {
                Expr::raw("-1")
            } else {
                expr::call_args(cx, c, out).pop()?
            };
            let elem = match ret.strip_refs() {
                Ty::Tuple(parts) => match parts.first() {
                    Some(Ty::Adt { args, .. }) => args.first().cloned(),
                    _ => None,
                },
                _ => None,
            }?;
            let chan = push_local(
                cx,
                line,
                format!("Chan<{}>", elem.boxed()),
                Some(Expr::New {
                    ty: "Chan<>".into(),
                    args: vec![cap],
                }),
                out,
                "chan",
            );
            let side = |class: &str| Expr::New {
                ty: format!("{class}<>"),
                args: vec![Expr::name(chan.clone())],
            };
            Some(expr::tuple_expr(cx, ret, vec![side("Sender"), side("Receiver")]))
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
    let (owner, name) = key.split_once("::")?;
    let recv_ast = m.receiver()?;
    match (owner, name) {
        ("Scope", "spawn") => {
            let closure = arg_asts(m).into_iter().next()?;
            let s = expr::lower_expr(cx, &recv_ast, out);
            Some(spawn_call(cx, Some(s), &closure, out))
        }
        ("JoinHandle" | "ScopedJoinHandle", "join" | "is_finished") => {
            let h = expr::lower_expr(cx, &recv_ast, out);
            Some(Expr::call(h, name, vec![]))
        }
        ("JoinHandle" | "ScopedJoinHandle", "thread") => {
            Some(cx.unsupported(m.syntax(), "`JoinHandle::thread`"))
        }
        ("Sender" | "SyncSender", "send" | "clone" | "try_send") => {
            let tx = expr::lower_expr(cx, &recv_ast, out);
            let args = expr::call_args(cx, m, out);
            let java = if name == "try_send" { "send" } else { name };
            Some(Expr::call(tx, java, args))
        }
        ("Receiver", "recv" | "try_recv" | "recv_timeout" | "iter" | "try_iter" | "into_iter") => {
            let rx = expr::lower_expr(cx, &recv_ast, out);
            let args = expr::call_args(cx, m, out);
            let java = if name == "into_iter" { "iter" } else { name };
            Some(Expr::call(rx, java, args))
        }
        _ => {
            let _ = recv_ty;
            None
        }
    }
}

// `for x in rx` / `rx.into_iter()`: the blocking stream of received values.
pub(crate) fn is_receiver(ty: &Ty) -> bool {
    matches!(ty.strip_refs(), Ty::Adt { java, .. } if java == "Receiver")
}

pub(crate) fn is_sender(ty: &Ty) -> bool {
    matches!(ty.strip_refs(), Ty::Adt { java, .. } if java == "Sender")
}

// `thread::spawn(move || ..)` / `s.spawn(|| ..)`: the closure runs on its own thread. Senders it
// moved in are dropped when it ends, as Rust drops the closure's captures.
fn spawn_call(cx: &mut Cx, scope: Option<Expr>, closure: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    let unit = matches!(cx.ty(closure), Ty::Fn { ret, .. } if ret.is_unit());
    let senders = moved_senders(cx, closure);
    let f = expr::lower_expr(cx, closure, out);
    let f = with_drops(f, &senders, unit);
    let name = if unit { "spawn_unit" } else { "spawn" };
    match scope {
        Some(s) => Expr::call(s, name, vec![f]),
        None => Expr::static_call(format!("thr_{name}"), vec![f]),
    }
}

// The Java names of the `Sender` locals a `move` closure captures.
fn moved_senders(cx: &Cx, closure: &ast::Expr) -> Vec<String> {
    let ast::Expr::ClosureExpr(c) = strip_parens_expr(closure) else {
        return Vec::new();
    };
    if c.move_token().is_none() {
        return Vec::new();
    }
    let Some(body) = c.body() else {
        return Vec::new();
    };
    let range = c.syntax().text_range();
    let mut out: Vec<String> = Vec::new();
    for pe in cx
        .expanded_descendants(body.syntax())
        .into_iter()
        .filter_map(ast::PathExpr::cast)
    {
        let Some(ra_ap_hir::PathResolution::Local(l)) =
            pe.path().and_then(|p| cx.sema.resolve_path(&p))
        else {
            continue;
        };
        // Captured: declared outside the closure.
        let inside = l
            .primary_source(cx.db)
            .syntax()
            .text_range()
            .intersect(range)
            .is_some_and(|r| !r.is_empty());
        if inside || !is_sender(&cx.convert(&l.ty(cx.db))) {
            continue;
        }
        let java = cx.lookup(l.name(cx.db).as_str());
        if !out.contains(&java) {
            out.push(java);
        }
    }
    out
}

fn strip_parens_expr(e: &ast::Expr) -> ast::Expr {
    crate::lower::strip_parens(e)
}

fn with_drops(f: Expr, senders: &[String], unit: bool) -> Expr {
    if senders.is_empty() {
        return f;
    }
    let Expr::Lambda { params, body } = f else {
        return f;
    };
    let stmts = match body {
        LambdaBody::Block(b) => b.stmts,
        LambdaBody::Expr(e) if unit => vec![Stmt::new(0, StmtKind::Expr(*e))],
        LambdaBody::Expr(e) => vec![Stmt::new(0, StmtKind::Return(Some(*e)))],
    };
    let line = stmts.first().map(|s| s.line).unwrap_or(0);
    let drops = senders
        .iter()
        .map(|s| Stmt::new(line, StmtKind::Expr(Expr::call(Expr::name(s), "drop", vec![]))))
        .collect();
    let t = Stmt::new(
        line,
        StmtKind::Try {
            body: Block {
                stmts,
                close_line: line,
            },
            decl: String::new(),
            handler: Block {
                stmts: drops,
                close_line: line,
            },
        },
    );
    Expr::Lambda {
        params,
        body: LambdaBody::Block(Block {
            stmts: vec![t],
            close_line: line,
        }),
    }
}
