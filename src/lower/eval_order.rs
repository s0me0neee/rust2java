// Rust evaluates a call's receiver and arguments once, in order, before the call. What a std call
// becomes in Java may repeat, reorder or guard them, so the result is checked and, where that
// shows, lowered again with the operands in locals.

use ra_ap_hir::{Function, ModuleDef, PathResolution};
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasArgList, ast::RangeItem};

use super::{Cx, expr, slots, strip_parens};
use crate::emit::{render_expr, render_stmts};
use crate::jir::{Expr, Stmt};
use crate::ty::Ty;

// The operand without `&` and parentheses: what always gets lowered itself.
fn bare(e: &ast::Expr) -> ast::Expr {
    match strip_parens(e) {
        ast::Expr::RefExpr(r) => r.expr().map_or_else(|| e.clone(), |x| bare(&x)),
        e => e,
    }
}

fn is_place(e: &ast::Expr) -> bool {
    match bare(e) {
        ast::Expr::PathExpr(_) | ast::Expr::Literal(_) | ast::Expr::ClosureExpr(_) => true,
        ast::Expr::FieldExpr(f) => f.expr().is_some_and(|x| is_place(&x)),
        ast::Expr::PrefixExpr(p) => p.expr().is_some_and(|x| is_place(&x)),
        _ => false,
    }
}

// The values the call is made of. A std receiver (`v.iter()`, `m.entry(k)`) is often lowered
// together with the call, so what counts is what it is made of itself.
fn operands(cx: &Cx, call: &ast::Expr) -> Vec<ast::Expr> {
    let mut found = Vec::new();
    call_operands(cx, call, &mut found);
    found
}

fn call_operands(cx: &Cx, call: &ast::Expr, found: &mut Vec<ast::Expr>) {
    let args = match call {
        ast::Expr::MethodCallExpr(m) => {
            if let Some(recv) = m.receiver() {
                let through = matches!(strip_parens(&recv), ast::Expr::MethodCallExpr(r)
                    if local_target(cx, r.syntax()).is_none()
                        && (is_lazy(cx, &recv) || !takes_mut(cx, &r)));
                match through {
                    true => call_operands(cx, &strip_parens(&recv), found),
                    false => operand(cx, &recv, found),
                }
            }
            m.arg_list()
        }
        ast::Expr::CallExpr(c) => c.arg_list(),
        _ => None,
    };
    for a in args.into_iter().flat_map(|a| a.args()) {
        operand(cx, &a, found);
    }
}

fn takes_mut(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    let recv = m.receiver().and_then(|r| cx.sema.type_of_expr(&r));
    recv.is_some_and(|t| t.adjusted().is_mutable_reference())
}

// An iterator or a map entry: Java has no value for it on its own.
fn is_lazy(cx: &Cx, e: &ast::Expr) -> bool {
    match cx.ty(e).strip_refs() {
        Ty::Iter(_) => true,
        Ty::Adt { java, .. } => java == "Entry",
        Ty::Other(name) => name.contains("Entry"),
        _ => false,
    }
}

fn operand(cx: &Cx, e: &ast::Expr, found: &mut Vec<ast::Expr>) {
    match bare(e) {
        e if is_place(&e) => {}
        ast::Expr::RangeExpr(r) => {
            for bound in [r.start(), r.end()].into_iter().flatten() {
                operand(cx, &bound, found);
            }
        }
        // A place is written as well as read: only how it is reached can be a local.
        ast::Expr::IndexExpr(ix) => {
            for e in [ix.base(), ix.index()].into_iter().flatten() {
                operand(cx, &e, found);
            }
        }
        ast::Expr::FieldExpr(f) => {
            if let Some(e) = f.expr() {
                operand(cx, &e, found);
            }
        }
        e @ ast::Expr::MethodCallExpr(_)
            if is_lazy(cx, &e) && local_target(cx, e.syntax()).is_none() =>
        {
            call_operands(cx, &e, found)
        }
        e if is_lazy(cx, &e) || matches!(cx.ty(&e).strip_refs(), Ty::Fn { .. }) => {}
        // Simple mode has no value for a `Result`: it throws.
        e if crate::mode::throws() && matches!(cx.ty(&e).strip_refs(), Ty::Result(..)) => {}
        e => found.push(e),
    }
}

fn local_target(cx: &Cx, n: &SyntaxNode) -> Option<Function> {
    let f = if let Some(m) = ast::MethodCallExpr::cast(n.clone()) {
        cx.sema.resolve_method_call(&m)?
    } else {
        let ast::Expr::PathExpr(p) = ast::CallExpr::cast(n.clone())?.expr()? else {
            return None;
        };
        match cx.sema.resolve_path(&p.path()?)? {
            PathResolution::Def(ModuleDef::Function(f)) => f,
            _ => return None,
        }
    };
    let local = f.module(cx.db).krate(cx.db).origin(cx.db).is_local();
    local.then_some(f)
}

fn calls_crate_fn(cx: &Cx, e: &ast::Expr) -> bool {
    let all = cx.expanded_descendants(e.syntax());
    all.iter().any(|n| local_target(cx, n).is_some())
}

// Whether running `e` prints, reads input or changes anything, following the crate's own functions.
pub fn has_effect(cx: &Cx, e: &ast::Expr) -> bool {
    expr::changes_state(cx, e)
        || own_effect(cx, e.syntax())
        || callees(cx, e.syntax()).any(|f| fn_effect(cx, f))
}

// What a node does itself, apart from the crate functions it calls.
fn own_effect(cx: &Cx, node: &SyntaxNode) -> bool {
    const PRINTS: [&str; 6] = ["print", "println", "eprint", "eprintln", "write", "writeln"];
    let macros = node.descendants().filter_map(ast::MacroCall::cast);
    if macros
        .filter_map(|m| m.path()?.segment()?.name_ref())
        .any(|n| PRINTS.contains(&n.text()))
    {
        return true;
    }
    cx.expanded_descendants(node).into_iter().any(|n| {
        if let Some(m) = ast::MethodCallExpr::cast(n.clone()) {
            let std = cx.sema.resolve_method_call(&m);
            return std.is_some_and(|f| is_shared_write(&super::calls::std_fn_key(cx, f)));
        }
        let Some(callee) = ast::CallExpr::cast(n).and_then(|c| c.expr()) else {
            return false;
        };
        // `f()` through a `let mut f = || ..`
        cx.local_of_path(&strip_parens(&callee))
            .is_some_and(|l| l.is_mut(cx.db))
            || callee.syntax().text().to_string().ends_with("stdin")
    })
}

// Std methods that change something through a shared reference.
fn is_shared_write(key: &str) -> bool {
    let Some((owner, name)) = key.split_once("::") else {
        return false;
    };
    match owner {
        "Cell" | "RefCell" => !matches!(name, "get" | "borrow" | "new" | "clone"),
        "Mutex" | "RwLock" | "Sender" | "SyncSender" | "Receiver" => true,
        _ => owner.starts_with("Atomic") && name != "load",
    }
}

fn callees<'db>(cx: &Cx<'_, 'db>, node: &SyntaxNode) -> impl Iterator<Item = Function> {
    let nodes = cx.expanded_descendants(node).into_iter();
    nodes.filter_map(|n| local_target(cx, &n))
}

fn fn_effect(cx: &Cx, f: Function) -> bool {
    if let Some(known) = cx.fn_effects.borrow().get(&f) {
        return *known;
    }
    let mut reached = vec![f];
    let mut found = false;
    let mut at = 0;
    while at < reached.len() && !found {
        if let Some(body) = cx.sema.source(reached[at]).and_then(|s| s.value.body()) {
            found = own_effect(cx, body.syntax());
            for f in callees(cx, body.syntax()) {
                if !reached.contains(&f) {
                    reached.push(f);
                }
            }
        }
        at += 1;
    }
    cx.fn_effects.borrow_mut().insert(f, found);
    found
}

struct Watched {
    node: SyntaxNode,
    effect: bool,
}

pub fn keep(
    cx: &mut Cx,
    call: &ast::Expr,
    out: &mut Vec<Stmt>,
    lower: impl Fn(&mut Cx, &mut Vec<Stmt>) -> Expr,
) -> Expr {
    let ops = operands(cx, call);
    let watched: Vec<Watched> = ops
        .iter()
        .filter(|e| !cx.held.contains_key(e.syntax()) && !cx.watched.contains_key(e.syntax()))
        .filter_map(|e| {
            let effect = has_effect(cx, e);
            (effect || calls_crate_fn(cx, e)).then(|| Watched {
                node: e.syntax().clone(),
                effect,
            })
        })
        .collect();
    if watched.is_empty() {
        return lower(cx, out);
    }
    for w in &watched {
        cx.watched.insert(w.node.clone(), None);
    }
    let marks = (out.len(), cx.write_backs.len(), cx.diags.len());
    let e = lower(cx, out);
    let seen: Vec<Option<String>> = watched
        .iter()
        .map(|w| cx.watched.remove(&w.node).flatten())
        .collect();
    let text = render_stmts(&out[marks.0..]) + &render_expr(&e);
    let mut closures = call
        .syntax()
        .descendants()
        .filter_map(ast::ClosureExpr::cast);
    let busy = closures.any(|c| has_effect(cx, &ast::Expr::ClosureExpr(c)));
    if in_order(&text, &watched, &seen, busy) {
        return e;
    }
    out.truncate(marks.0);
    cx.write_backs.truncate(marks.1);
    cx.diags.truncate(marks.2);
    let last = ops
        .iter()
        .rposition(|e| watched.iter().any(|w| w.node == *e.syntax()));
    let mut held = Vec::new();
    for e in &ops[..last.map_or(0, |i| i + 1)] {
        let hint = super::name_hint(e).unwrap_or_else(|| "arg".into());
        slots::pin(cx, e, &hint, out, &mut held);
    }
    let mark = out.len();
    let e = lower(cx, out);
    slots::release(cx, held);
    let text = render_stmts(&out[mark..]) + &render_expr(&e);
    let again = |(w, seen): (&Watched, &Option<String>)| {
        w.effect && seen.as_ref().is_some_and(|s| text.contains(s.as_str()))
    };
    if watched.iter().zip(&seen).any(again) {
        return cx.unsupported(call.syntax(), "arguments whose order of evaluation shows");
    }
    e
}

// Whether `text` has each operand once and in order, and always runs those that do something.
// `busy`: a closure of the call does something too, which Rust runs after every operand.
fn in_order(text: &str, watched: &[Watched], seen: &[Option<String>], busy: bool) -> bool {
    let mark = |i: usize| format!("\u{1}{i}\u{2}");
    let mut masked = text.to_string();
    let mut longest: Vec<usize> = (0..seen.len()).filter(|i| seen[*i].is_some()).collect();
    longest.sort_by_key(|&i| std::cmp::Reverse(seen[i].as_ref().map(String::len)));
    for &i in &longest {
        let same = longest.iter().filter(|&&j| seen[j] == seen[i]).count();
        let own = seen[i].as_deref().unwrap_or_default();
        if own.is_empty() || same > 1 {
            // Two equal operands can't be told apart: only their number shows.
            if !own.is_empty() && masked.matches(own).count() > same {
                return false;
            }
            continue;
        }
        masked = masked.replace(own, &mark(i));
    }
    let any_effect = watched.iter().any(|w| w.effect);
    let mut before = 0;
    for (i, w) in watched.iter().enumerate() {
        let places: Vec<usize> = masked.match_indices(&mark(i)).map(|(at, _)| at).collect();
        match places.as_slice() {
            // Not recognisable in what it became: trust it.
            [] => {}
            [at] => {
                let late = is_guarded(&masked, *at) || busy && masked[..*at].contains("-> ");
                if any_effect && *at < before || w.effect && late {
                    return false;
                }
                before = *at;
            }
            _ => return false,
        }
    }
    true
}

fn indexes(place: &ast::Expr) -> Vec<ast::Expr> {
    let all = place
        .syntax()
        .descendants()
        .filter_map(ast::IndexExpr::cast);
    let mut all: Vec<ast::Expr> = all.filter_map(|ix| ix.index()).collect();
    all.sort_by_key(|e| e.syntax().text_range().start());
    all
}

// `v[next(&mut i)] = f(&mut i)`: Rust runs the right side before the place's indexes, Java after.
pub fn runs_first(cx: &Cx, lhs: &ast::Expr, rhs: &ast::Expr) -> bool {
    let written = expr::changes_state(cx, rhs);
    indexes(lhs)
        .iter()
        .any(|ix| has_effect(cx, ix) || written && reads_changing(cx, ix, rhs))
}

// Whether evaluating `v[i + 1]` a second time finds the same slot and does nothing else.
pub fn is_repeatable(cx: &Cx, place: &ast::Expr) -> bool {
    match strip_parens(place) {
        ast::Expr::PathExpr(_) => true,
        ast::Expr::FieldExpr(f) => f.expr().is_some_and(|b| is_repeatable(cx, &b)),
        ast::Expr::IndexExpr(i) => {
            let once = |ix: &ast::Expr| cx.held.contains_key(ix.syntax()) || !has_effect(cx, ix);
            i.base().is_some_and(|b| is_repeatable(cx, &b))
                && i.index()
                    .is_some_and(|ix| !matches!(ix, ast::Expr::RangeExpr(_)) && once(&ix))
        }
        _ => false,
    }
}

// `v[next(&mut i)] += 1` reads and writes the slot, but finds it once.
pub fn hold_indexes(cx: &mut Cx, place: &ast::Expr, out: &mut Vec<Stmt>) -> Vec<SyntaxNode> {
    let mut held = Vec::new();
    for ix in indexes(place) {
        if !cx.held.contains_key(ix.syntax()) && has_effect(cx, &ix) {
            slots::pin(cx, &ix, "at", out, &mut held);
        }
    }
    held
}

fn locals<'db>(cx: &Cx<'_, 'db>, e: &ast::Expr) -> Vec<ra_ap_hir::Local<'db>> {
    cx.expanded_descendants(e.syntax())
        .into_iter()
        .filter_map(ast::PathExpr::cast)
        .filter_map(|p| cx.local_of_path(&ast::Expr::PathExpr(p)))
        .collect()
}

fn is_changing<'db>(cx: &Cx<'_, 'db>, l: &ra_ap_hir::Local<'db>) -> bool {
    l.is_mut(cx.db) || l.ty(cx.db).is_mutable_reference()
}

// Whether `e` reads a variable that `by` names too, and could change.
fn reads_changing(cx: &Cx, e: &ast::Expr, by: &ast::Expr) -> bool {
    let named = locals(cx, by);
    locals(cx, e)
        .iter()
        .any(|l| is_changing(cx, l) && named.contains(l))
}

// Whether running `e` can change the local called `name`.
pub fn may_change(cx: &Cx, e: &ast::Expr, name: &str) -> bool {
    expr::changes_state(cx, e)
        && locals(cx, e)
            .iter()
            .any(|l| l.name(cx.db).as_str() == name && is_changing(cx, l))
}

// Whether what stands at `at` runs only sometimes, or more than once: in a lambda, behind `?`,
// `&&` or `||`, in the body of an `if` or a loop, or in a loop's condition.
fn is_guarded(text: &str, at: usize) -> bool {
    let mut open: Vec<&str> = Vec::new();
    let mut guards: Vec<usize> = Vec::new();
    let mut quote = None;
    let mut escaped = false;
    for (i, c) in text[..at].char_indices() {
        if let Some(q) = quote {
            if !escaped && c == q {
                quote = None;
            }
            escaped = c == '\\' && !escaped;
            continue;
        }
        let depth = open.len();
        let before = &text[..i];
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' | '{' => {
                let keyword = ["if ", "for ", "while "]
                    .into_iter()
                    .find(|k| before.ends_with(k));
                if c == '(' && keyword == Some("while ") {
                    guards.push(depth + 1);
                }
                open.push(keyword.filter(|_| c == '(').unwrap_or_default());
            }
            ')' | ']' | '}' => {
                let closed = open.pop().unwrap_or_default();
                let body = !closed.is_empty();
                // A block's end closes the guard of the `if` or lambda it belongs to.
                guards.retain(|g| *g < depth && !(c == '}' && *g + 1 == depth));
                if body {
                    guards.push(open.len());
                }
            }
            ';' | ',' => {
                guards.retain(|g| *g < depth);
                if c == ';' && open.last() == Some(&"for ") {
                    guards.push(depth);
                }
            }
            ' ' if ["->", " ?", "&&", "||", "else"]
                .iter()
                .any(|t| before.ends_with(t)) =>
            {
                guards.push(depth);
            }
            _ => {}
        }
    }
    !guards.is_empty()
}

#[cfg(test)]
mod tests {
    use super::is_guarded;

    #[test]
    fn guards() {
        let at = |s: &str| is_guarded(s, s.find('@').unwrap());
        for free in [
            "@",
            "a.map(x -> x + 1).f(@)",
            "f(c ? 1 : 2, @)",
            "String t = l.map(x -> x).orElse(\"\"); @",
            "if (a) { b(); } f(@)",
            "if (@) b();",
            "for (int x : @) {",
            "int p; if (a) { p = 1; } else { p = 2; } @",
            "f(\"a -> \", @)",
        ] {
            assert!(!at(free), "{free}");
        }
        for guarded in [
            "x -> @",
            "c ? @ : 1",
            "a && @",
            "o.orElseGet(() -> @)",
            "if (o.isEmpty()) o = f(@);",
            "if (a) { b(); @",
            "if (a) { b(); } else { @",
            "for (int i = 0; i < @; i++)",
            "while (i < @)",
            "x -> { a(); return @",
        ] {
            assert!(at(guarded), "{guarded}");
        }
    }
}
