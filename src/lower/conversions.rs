// The Java method of each `impl From<..>` / `TryFrom<..>`: sources with one Java type can't overload.

use std::collections::HashSet;

use ra_ap_hir::Impl;
use ra_ap_syntax::ast::HasName;
use ra_ap_syntax::{AstNode, NodeOrToken, SyntaxNode, ast};

use super::Cx;
use crate::ty::{Int, Ty};

#[derive(Default)]
pub struct Conversions {
    known: Vec<Known>,
    // `From<&str>` that does what `From<String>` does: one Java method serves both.
    repeats: HashSet<Impl>,
    clashes: HashSet<Impl>,
}

struct Known {
    method: &'static str,
    target: String,
    java: String,
    source: String,
    generic: bool,
    by_ref: bool,
    name: String,
}

struct Source {
    imp: Impl,
    ty: Ty,
    body: Option<Body>,
}

struct Body {
    param: String,
    tokens: Vec<String>,
}

pub fn collect(cx: &mut Cx) {
    let mut groups: Vec<((&'static str, String, String), Vec<Source>)> = Vec::new();
    for imp in crate::frontend::package_impls(cx.db) {
        let Some(tr) = imp.trait_ref(cx.db) else {
            continue;
        };
        let method = match tr.trait_().name(cx.db).as_str() {
            "From" => "from",
            "TryFrom" => "try_from",
            _ => continue,
        };
        let (Some(me), Some(src)) = (tr.get_type_argument(0), tr.get_type_argument(1)) else {
            continue;
        };
        let f = imp.items(cx.db).into_iter().find_map(|i| match i {
            ra_ap_hir::AssocItem::Function(f) => Some(f),
            _ => None,
        });
        let Some(f) = f else { continue };
        let ty = source_ty(cx, &src);
        // As declared: a `usize` may be a `long` there.
        let declared = f.assoc_fn_params(cx.db).first().map(|p| cx.param_ty(p));
        let declared = declared.unwrap_or_else(|| ty.clone());
        let key = (method, erased(&cx.convert(&me)), erased(&declared));
        let source = Source {
            imp,
            ty,
            body: cx.sema.source(f).and_then(|s| body_of(&s.value)),
        };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, sources)) => sources.push(source),
            None => groups.push((key, vec![source])),
        }
    }
    let mut found = Conversions::default();
    for ((method, target, java), sources) in groups {
        let mut kinds: Vec<Vec<Source>> = Vec::new();
        for s in sources {
            match kinds.iter_mut().find(|k| same(&k[0], &s)) {
                Some(kind) => {
                    found.repeats.insert(s.imp);
                    kind.push(s);
                }
                None => kinds.push(vec![s]),
            }
        }
        let alone = kinds.len() == 1;
        let mut named = HashSet::new();
        for kind in kinds {
            let name = match alone {
                true => method.to_string(),
                false => format!("{method}_{}", source_name(&kind[0].ty)),
            };
            if !named.insert(name.clone()) {
                found.clashes.insert(kind[0].imp);
            }
            for s in kind {
                found.known.push(Known {
                    method,
                    target: target.clone(),
                    java: java.clone(),
                    source: source_name(&s.ty),
                    generic: has_param(&s.ty),
                    by_ref: matches!(s.ty, Ty::Ref { .. }),
                    name: name.clone(),
                });
            }
        }
    }
    cx.conversions = found;
}

// `&str` and `String` are one Java type, but may have an impl each.
pub fn source_ty<'db>(cx: &Cx<'_, 'db>, ty: &ra_ap_hir::Type<'db>) -> Ty {
    match cx.convert(ty) {
        Ty::Str if ty.is_reference() => Ty::Ref {
            mutable: false,
            inner: Box::new(Ty::Str),
        },
        t => t,
    }
}

// `name` for a source whose `&` isn't known: an error when it matters.
pub fn name_of(cx: &mut Cx, node: &SyntaxNode, target: &Ty, source: &Ty) -> String {
    let owned = name(cx, "from", target, source);
    if *source == Ty::Str {
        let borrowed = Ty::Ref {
            mutable: false,
            inner: Box::new(Ty::Str),
        };
        if name(cx, "from", target, &borrowed) != owned {
            let _ = cx.unsupported(
                node,
                "a conversion that differs for `&str` and `String` here",
            );
        }
    }
    owned
}

pub fn name(cx: &Cx, method: &str, target: &Ty, source: &Ty) -> String {
    let (target, java, exact) = (erased(target), erased(source), source_name(source));
    let by_ref = matches!(source, Ty::Ref { .. });
    let mut known: Vec<&Known> = cx.conversions.known.iter().collect();
    known.retain(|k| k.method == method && k.target == target);
    known
        .iter()
        .find(|k| k.source == exact)
        .or_else(|| {
            let like = |k: &&&Known| k.generic && k.java == java;
            known
                .iter()
                .filter(like)
                .find(|k| k.by_ref == by_ref)
                .or_else(|| known.iter().find(like))
        })
        .map_or_else(|| method.to_string(), |k| k.name.clone())
}

pub fn is_repeat(cx: &Cx, imp: &ast::Impl) -> bool {
    let def = cx.sema.to_impl_def(imp);
    def.is_some_and(|d| cx.conversions.repeats.contains(&d))
}

pub fn clashes(cx: &Cx, imp: &ast::Impl) -> bool {
    let def = cx.sema.to_impl_def(imp);
    def.is_some_and(|d| cx.conversions.clashes.contains(&d))
}

fn erased(ty: &Ty) -> String {
    let java = ty.strip_refs().java();
    java.split('<').next().unwrap_or_default().to_string()
}

fn has_param(ty: &Ty) -> bool {
    match ty.strip_refs() {
        Ty::Param(_) => true,
        Ty::Vec(t) | Ty::Option(t) | Ty::Deque(t) | Ty::Heap(t) | Ty::Iter(t) => has_param(t),
        Ty::Set { t, .. } => has_param(t),
        Ty::Map { k, v, .. } => has_param(k) || has_param(v),
        Ty::Tuple(ts) => ts.iter().any(has_param),
        Ty::Adt { args, .. } => args.iter().any(has_param),
        _ => false,
    }
}

// The Rust type as a part of a method name: Java's `int` would be `i32`, `u8` and more.
fn source_name(ty: &Ty) -> String {
    let text = match ty {
        Ty::Ref { inner, .. } => match inner.strip_refs() {
            Ty::Str => "ref_str".into(),
            t => format!("ref_{}", source_name(t)),
        },
        Ty::Int(Int::Usize | Int::Usize64 | Int::UsizeWrap) => "usize".into(),
        Ty::Int(i) | Ty::Big(i) => format!("{i:?}").to_lowercase(),
        Ty::Vec(t) => format!("Vec_{}", source_name(t)),
        Ty::Option(t) => format!("Option_{}", source_name(t)),
        Ty::Tuple(ts) => ts.iter().map(source_name).collect::<Vec<_>>().join("_"),
        t => t.describe(),
    };
    text.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect()
}

fn body_of(f: &ast::Fn) -> Option<Body> {
    let ast::Pat::IdentPat(p) = f.param_list()?.params().next()?.pat()? else {
        return None;
    };
    let tokens = f.body()?.syntax().descendants_with_tokens();
    Some(Body {
        param: p.name()?.text().to_string(),
        tokens: tokens
            .filter_map(NodeOrToken::into_token)
            .filter(|t| !t.kind().is_trivia())
            .map(|t| t.text().to_string())
            .collect(),
    })
}

// Whether one Java method can stand for both. `false` only costs a second name.
fn same(a: &Source, b: &Source) -> bool {
    let (Some(x), Some(y)) = (&a.body, &b.body) else {
        return false;
    };
    match (a.ty.strip_refs(), b.ty.strip_refs()) {
        // `Name(s)` and `Name(s.to_string())`
        (Ty::Str, Ty::Str) => text_reads(x) == text_reads(y),
        (Ty::Int(i), Ty::Int(j)) if !i.wraps() && !j.wraps() => {
            let (x, y) = (value_reads(x), value_reads(y));
            x.is_some() && x == y
        }
        _ => false,
    }
}

fn text_reads(b: &Body) -> String {
    let words = b.tokens.iter();
    let mut text = words
        .map(|t| if *t == b.param { "#" } else { t })
        .collect::<Vec<_>>()
        .join(" ");
    loop {
        let mut next = text.replace("String :: from ( # )", "#");
        for f in ["to_string", "to_owned", "into", "clone", "as_str"] {
            next = next.replace(&format!("# . {f} ( )"), "#");
        }
        if next == text {
            return text;
        }
        text = next;
    }
}

// The body when it only converts the number, which `i32` and `u8` do alike: `+` may overflow.
fn value_reads(b: &Body) -> Option<String> {
    let t: Vec<&str> = b.tokens.iter().map(String::as_str).collect();
    let captured = |s: &str| s.starts_with('"') && s.contains(&format!("{{{}", b.param));
    if t.iter().any(|s| captured(s)) {
        return None;
    }
    let mut out = Vec::new();
    for (i, w) in t.iter().enumerate() {
        if *w != b.param {
            out.push(*w);
            continue;
        }
        let converts = matches!(t.get(i + 1..), Some(["as", ..]))
            || matches!(
                t.get(i + 1..),
                Some([".", "into" | "to_string", "(", ")", ..])
            )
            || i >= 3 && t[i - 3..i] == ["::", "from", "("] && t.get(i + 1) == Some(&")");
        let negated = i > 0 && matches!(t[i - 1], "-" | "!" | "*" | "&");
        if !converts || negated {
            return None;
        }
        out.push("#");
    }
    Some(out.join(" "))
}
