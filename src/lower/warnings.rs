// Rust that becomes Java which prints something else, or runs differently, without being an error.

use std::ops::Range;

use ra_ap_syntax::{AstNode, AstToken, SyntaxKind, SyntaxNode, SyntaxToken, ast};

use super::{Cx, calls};
use crate::ty::Ty;

// Checked against rustc: what differs once a string holds an `é`.
const OFFSETS: &[&str] = &[
    "len",
    "find",
    "rfind",
    "char_indices",
    "bytes",
    "as_bytes",
    "get",
    "insert",
    "insert_str",
    "remove",
    "is_char_boundary",
    "match_indices",
    "rmatch_indices",
    "replace_range",
    "split_at",
    "split_off",
    "truncate",
    "drain",
];

pub fn check(cx: &mut Cx, root: &SyntaxNode) {
    let texts = texts(root);
    let accent = texts.iter().find(|(_, s)| !s.is_ascii());
    let emoji = texts
        .iter()
        .find(|(_, s)| s.chars().any(|c| c > '\u{ffff}'));
    let mut calls = Vec::new();
    for n in cx.expanded_descendants(root) {
        if let Some(i) = ast::IndexExpr::cast(n.clone()) {
            let cuts = matches!(i.index(), Some(ast::Expr::RangeExpr(_)));
            let on_str = |b| matches!(cx.raw_ty(&b).strip_refs(), Ty::Str);
            if cuts && i.base().is_some_and(on_str) {
                calls.push((n, "str", "get".to_string()));
            }
            continue;
        }
        let f = match ast::Expr::cast(n.clone()) {
            Some(ast::Expr::MethodCallExpr(m)) => cx.sema.resolve_method_call(&m),
            Some(ast::Expr::CallExpr(c)) => calls::callee(cx, &c),
            _ => None,
        };
        let Some(f) = f.filter(|f| !calls::is_local_fn(cx, *f)) else {
            continue;
        };
        let key = calls::std_fn_key(cx, f);
        let (owner, name) = key.rsplit_once("::").unwrap_or(("", &key));
        let owner = match owner {
            "str" | "String" => "str",
            "functions" | "scoped" | "Builder" | "thread" => "thread",
            _ => continue,
        };
        calls.push((n, owner, name.to_string()));
    }
    calls.sort_by_key(|(n, _, _)| cx.span(n).1.start);
    let first = |owner: &str, names: &[&str]| {
        let mut found = calls.iter();
        let hit = found.find(|(_, o, name)| *o == owner && names.contains(&name.as_str()));
        hit.map(|(n, _, _)| n.clone())
    };
    if let (Some((at, _)), Some(n)) = (accent, first("str", OFFSETS)) {
        let d = cx.warn(
            &n,
            "string lengths and offsets differ for text that isn't ASCII",
        );
        d.label = "counts UTF-8 bytes in Rust, UTF-16 units in Java".into();
        d.also = Some((at.clone(), "this text isn't ASCII".into()));
        d.help = Some("`chars().count()` and `chars()` give the same in both".into());
    }
    if let (Some((at, _)), Some(n)) = (emoji, first("str", &["chars"])) {
        let d = cx.warn(&n, "characters outside the BMP are two Java `char`s");
        d.label = "gives both halves on their own".into();
        d.also = Some((at.clone(), "this text has one".into()));
    }
    if let Some(n) = first("thread", &["spawn", "scope"]) {
        let d = cx.warn(&n, "only one thread runs at a time in the Java");
        d.label = "prints the same, without the speedup".into();
    }
}

// The string and `char` literals with their values, without the format strings that only print.
fn texts(root: &SyntaxNode) -> Vec<(Range<usize>, String)> {
    let tokens = root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token());
    let mut out = Vec::new();
    for t in tokens {
        let value = match t.kind() {
            SyntaxKind::STRING if !is_format(&t) => {
                ast::String::cast(t.clone()).and_then(|s| s.value().ok().map(|v| v.into_owned()))
            }
            SyntaxKind::CHAR => ast::Char::cast(t.clone())
                .and_then(|c| c.value().ok())
                .map(String::from),
            _ => None,
        };
        if let Some(v) = value {
            out.push((t.text_range().into(), v));
        }
    }
    out
}

fn is_format(t: &SyntaxToken) -> bool {
    let first = std::iter::successors(t.prev_token(), |t| t.prev_token())
        .find(|t| !t.kind().is_trivia())
        .is_some_and(|t| t.kind() == SyntaxKind::L_PAREN);
    let call = t
        .parent()
        .and_then(|p| p.parent())
        .and_then(ast::MacroCall::cast);
    first
        && call.and_then(|c| c.path()).is_some_and(|p| {
            matches!(
                p.syntax().text().to_string().as_str(),
                "print" | "println" | "eprint" | "eprintln" | "panic"
            )
        })
}
