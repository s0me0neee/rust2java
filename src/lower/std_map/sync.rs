// `std::thread` and `std::sync::mpsc` on the runtime in `thread_helpers.java`: real Java threads
// under one global lock (see there), with channels that count their live Senders.

use super::*;
use crate::jir::{Block, LambdaBody};

pub(crate) const CONDITION: &str = "java.util.concurrent.locks.Condition";
pub(crate) const PHASER: &str = "java.util.concurrent.Phaser";

pub const THREAD_HELPERS: &str = include_str!("../../support/helpers/thread_helpers.java");

pub const THREAD_IMPORTS: [&str; 3] = [
    "java.time.Duration",
    CONDITION,
    "java.util.concurrent.locks.ReentrantLock",
];

pub(crate) fn helpers(cx: &mut Cx) {
    cx.uses_threads = true;
    cx.needs_result = true;
    if cx.shared.package.is_none() {
        for name in THREAD_IMPORTS {
            cx.import(name);
        }
        super::super::fmt::file_helper(cx, THREAD_HELPERS);
    }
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
        "thread::sleep" if cx.shared.threads => {
            helpers(cx);
            let d = expr::call_args(cx, c, out).pop()?;
            Some(Expr::static_call("thr_sleep", vec![d]))
        }
        "Condvar::new" => {
            // The class that holds the global lock may not be initialized yet.
            if c.syntax()
                .ancestors()
                .any(|n| ast::Static::can_cast(n.kind()))
            {
                return Some(cx.unsupported(c.syntax(), "`Condvar` in a static"));
            }
            helpers(cx);
            Some(Expr::raw("GIL.newCondition()"))
        }
        "Barrier::new" => {
            let n = expr::call_args(cx, c, out).pop()?;
            Some(Expr::New {
                ty: PHASER.into(),
                args: vec![n],
            })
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
            Some(expr::tuple_expr(
                cx,
                ret,
                vec![side("Sender"), side("Receiver")],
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
        ("Condvar", "notify_one" | "notify_all") => {
            helpers(cx);
            let cv = expr::lower_expr(cx, &recv_ast, out);
            let java = if name == "notify_one" {
                "signal"
            } else {
                "signalAll"
            };
            Some(Expr::call(cv, java, vec![]))
        }
        ("Condvar", _) => {
            let timed_out = emit_wait(cx, m, name, out);
            let guard = expr::lower_expr(cx, &arg_asts(m).into_iter().next()?, out);
            let v = match timed_out {
                Some(t) => Expr::call(Expr::raw("Map"), "entry", vec![guard, t]),
                None => guard,
            };
            let e = ast::Expr::MethodCallExpr(m.clone());
            if matches!(consumed_by(cx, &e).as_deref(), Some("unwrap" | "expect")) {
                return Some(v);
            }
            cx.needs_result = true;
            Some(Expr::New {
                ty: "Ok<>".into(),
                args: vec![v],
            })
        }
        ("WaitTimeoutResult", "timed_out") | ("BarrierWaitResult", "is_leader") => {
            Some(expr::lower_expr(cx, &recv_ast, out))
        }
        ("Barrier", "wait") => {
            helpers(cx);
            let line = cx.line(m.syntax());
            let b = expr::lower_expr(cx, &recv_ast, out);
            if discarded(m) {
                let f = Expr::raw(format!("{}::arriveAndAwaitAdvance", render(&b)));
                return Some(Expr::static_call("thr_block", vec![f]));
            }
            // The last thread to arrive leads; arriving under the global lock keeps that exact.
            let b = render(&simple(cx, b, &cx.ty(&recv_ast), line, out));
            let last = Expr::raw(format!("{b}.getUnarrivedParties() == 1"));
            let leader = push_local(cx, line, "boolean".into(), Some(last), out, "leader");
            let arrive = Expr::raw(format!("{b}.arrive()"));
            let phase = push_local(cx, line, "int".into(), Some(arrive), out, "phase");
            push_raw(
                out,
                line,
                format!("thr_block(() -> {b}.awaitAdvance({phase}));"),
            );
            Some(Expr::name(leader))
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

fn binder(ip: &ast::IdentPat) -> String {
    ast::HasName::name(ip)
        .map(|n| n.text().to_string())
        .unwrap_or_default()
}

// `cv.wait(g)` / `cv.wait_while(g, f)` / `cv.wait_timeout(g, d)`, through `.unwrap()`.
pub(crate) fn wait_call(cx: &Cx, e: &ast::Expr) -> Option<(ast::MethodCallExpr, String)> {
    let ast::Expr::MethodCallExpr(m) = strip_parens_expr(e) else {
        return None;
    };
    if matches!(method_name(&m).as_str(), "unwrap" | "expect") {
        return wait_call(cx, &m.receiver()?);
    }
    let f = cx.sema.resolve_method_call(&m)?;
    let key = crate::lower::calls::std_fn_key(cx, f);
    let name = key.strip_prefix("Condvar::wait")?;
    Some((m, format!("wait{name}")))
}

// `g = cv.wait(g).unwrap()`: the same guard comes back, so only the wait is left.
pub(crate) fn wait_assign(
    cx: &mut Cx,
    lhs: &ast::Expr,
    rhs: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> bool {
    let Some((m, name)) = wait_call(cx, rhs) else {
        return false;
    };
    let guard = arg_asts(&m).into_iter().next();
    let same = guard.and_then(|g| cx.local_of_path(&g)) == cx.local_of_path(lhs);
    if !same || cx.local_of_path(lhs).is_none() || name.starts_with("wait_timeout") {
        return false;
    }
    emit_wait(cx, &m, &name, out);
    true
}

// Emits the wait itself; for the timed forms, returns whether it timed out.
pub(crate) fn emit_wait(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    name: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    helpers(cx);
    let line = cx.line(m.syntax());
    let args = arg_asts(m);
    let recv = m.receiver()?;
    let recv_ty = cx.ty(&recv);
    let cv = expr::lower_expr(cx, &recv, out);
    let cv = render(&simple(cx, cv, &recv_ty, line, out));
    let cond = match name {
        "wait_while" => Some(wait_condition(cx, args.first()?, args.get(1)?)),
        "wait_timeout_while" => Some(wait_condition(cx, args.first()?, args.get(2)?)),
        _ => None,
    };
    let cond = cond.as_ref().map(render);
    let interrupted = "catch (InterruptedException e) { throw new RuntimeException(e); }";
    match (name, cond) {
        ("wait", _) => push_raw(out, line, format!("{cv}.awaitUninterruptibly();")),
        ("wait_while", Some(c)) => {
            push_raw(
                out,
                line,
                format!("while ({c}) {cv}.awaitUninterruptibly();"),
            );
        }
        ("wait_timeout", _) => {
            let d = expr::lower_expr(cx, args.get(1)?, out);
            let t = push_local(cx, line, "boolean".into(), None, out, "timed_out");
            let d = render(&d);
            push_raw(
                out,
                line,
                format!("try {{ {t} = {cv}.awaitNanos({d}.toNanos()) <= 0; }} {interrupted}"),
            );
            return Some(Expr::name(t));
        }
        ("wait_timeout_while", Some(c)) => {
            let d = render(&expr::lower_expr(cx, args.get(1)?, out));
            let end = Expr::raw(format!("System.nanoTime() + {d}.toNanos()"));
            let end = push_local(cx, line, "long".into(), Some(end), out, "end");
            push_raw(
                out,
                line,
                format!(
                    "try {{ while (({c}) && System.nanoTime() < {end}) {cv}.awaitNanos({end} - System.nanoTime()); }} {interrupted}"
                ),
            );
            let t = push_local(
                cx,
                line,
                "boolean".into(),
                Some(Expr::raw(c)),
                out,
                "timed_out",
            );
            return Some(Expr::name(t));
        }
        _ => {
            cx.unsupported(m.syntax(), &format!("`Condvar::{name}`"));
        }
    }
    None
}

// The closure of `wait_while(g, |x| ..)` as a condition on the guarded value itself.
fn wait_condition(cx: &mut Cx, guard: &ast::Expr, f: &ast::Expr) -> Expr {
    let ast::Expr::ClosureExpr(c) = f else {
        return cx.unsupported(
            f.syntax(),
            "`Condvar::wait_while` without a closure literal",
        );
    };
    let param = c.param_list().and_then(|l| l.params().next()?.pat());
    let (Some(body), Some(param)) = (c.body(), param) else {
        return cx.unsupported(f.syntax(), "`Condvar::wait_while` closure");
    };
    let mut pre = Vec::new();
    cx.push_scope();
    if let ast::Pat::IdentPat(ip) = &param {
        let rust = binder(ip);
        let (v, cell) = guard_value(cx, guard, &mut pre);
        cx.declare_as(&rust, &render(&v));
        if cell.is_some() {
            cx.mark_cell(ip);
        }
    }
    let body = match body {
        ast::Expr::BlockExpr(b) if b.statements().next().is_none() => {
            b.tail_expr().unwrap_or(ast::Expr::BlockExpr(b))
        }
        b => b,
    };
    let cond = expr::lower_expr(cx, &body, &mut pre);
    cx.pop_scope();
    if !pre.is_empty() || !matches!(param, ast::Pat::IdentPat(_) | ast::Pat::WildcardPat(_)) {
        return cx.unsupported(
            f.syntax(),
            "`Condvar::wait_while` condition that needs statements",
        );
    }
    cond
}

// What a guard expression stands for: the shared cell array (and its element type) of a number,
// or the guarded object.
pub(crate) fn guard_value(
    cx: &mut Cx,
    guard: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> (Expr, Option<Ty>) {
    if let Some(cell) = cx.cell_path(guard) {
        return (Expr::name(cell), Some(cx.ty(guard).strip_refs().clone()));
    }
    if let Some((recv, inner)) = super::ptr::lock_source(cx, guard) {
        return (expr::lower_expr(cx, &recv, out), Some(inner));
    }
    (expr::lower_expr(cx, guard, out), None)
}

// `let g = cv.wait(g).unwrap();` / `let (g, timeout) = cv.wait_timeout(g, d).unwrap();`: a guard of
// a number has to stay an alias of the shared cell.
pub(crate) fn lower_wait_let(cx: &mut Cx, l: &ast::LetStmt, out: &mut Vec<Stmt>) -> bool {
    let (Some(pat), Some(init)) = (l.pat(), l.initializer()) else {
        return false;
    };
    let Some((m, name)) = wait_call(cx, &init) else {
        return false;
    };
    let (guard_pat, timeout_pat) = match &pat {
        ast::Pat::TuplePat(t) => {
            let mut fields = t.fields();
            (fields.next(), fields.next())
        }
        ast::Pat::IdentPat(_) if !name.starts_with("wait_timeout") => (Some(pat.clone()), None),
        _ => return false,
    };
    let Some(guard) = arg_asts(&m).into_iter().next() else {
        return false;
    };
    let line = cx.line(l.syntax());
    let timed_out = emit_wait(cx, &m, &name, out);
    let (v, cell) = guard_value(cx, &guard, out);
    if let Some(ast::Pat::IdentPat(ip)) = &guard_pat {
        let rust = binder(ip);
        // Shadowing the guard it was given: still the same value.
        if matches!(&v, Expr::Name(_)) {
            cx.declare_as(&rust, &render(&v));
        } else {
            let ty = match &cell {
                Some(t) => format!("{}[]", t.java()),
                None => cx.ty(&guard).strip_refs().java(),
            };
            let name = cx.declare(&rust);
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty,
                    name,
                    init: Some(v),
                },
            ));
        }
        if cell.is_some() {
            cx.mark_cell(ip);
        }
    }
    if let (Some(ast::Pat::IdentPat(ip)), Some(Expr::Name(t))) = (&timeout_pat, &timed_out) {
        let rust = binder(ip);
        cx.declare_as(&rust, t);
    }
    true
}

// `for x in rx` / `rx.into_iter()`: the blocking stream of received values.
pub(crate) fn is_receiver(ty: &Ty) -> bool {
    matches!(ty.strip_refs(), Ty::Adt { java, .. } if java == "Receiver")
}

pub(crate) fn is_runtime_class(java: &str) -> bool {
    matches!(
        java,
        "JoinHandle" | "Sender" | "Receiver" | "Scope" | CONDITION | PHASER
    )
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
        .map(|s| {
            Stmt::new(
                line,
                StmtKind::Expr(Expr::call(Expr::name(s), "drop", vec![])),
            )
        })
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
