// Type parameters that are `Ord` in Rust while their Java `T` has no `Comparable` bound: those
// bounded only on an `impl`, and those of functions called with such a parameter.

use ra_ap_hir::{Function, GenericDef, GenericSubstitution, TypeParam};
use ra_ap_syntax::AstNode;
use ra_ap_syntax::ast::{self, HasGenericParams, HasTypeBounds};

use super::Cx;
use crate::ty::Ty;

fn ordered(cx: &Cx, p: &TypeParam) -> bool {
    p.trait_bounds(cx.db)
        .iter()
        .any(|t| matches!(t.name(cx.db).as_str(), "Ord" | "PartialOrd"))
        || item_ordered(cx, p)
}

// `where I::Item: Ord`: `I` is its item in Java.
fn item_ordered(cx: &Cx, p: &TypeParam) -> bool {
    let clause = match p.parent(cx.db) {
        GenericDef::Impl(i) => cx.sema.source(i).and_then(|s| s.value.where_clause()),
        GenericDef::Function(f) => cx.sema.source(f).and_then(|s| s.value.where_clause()),
        _ => None,
    };
    let name = p.name(cx.db);
    let name = name.as_str();
    let item = |t: ast::Type| {
        let t = t.syntax().text().to_string();
        t == format!("{name}::Item")
            || t.starts_with(&format!("<{name} as ")) && t.ends_with(">::Item")
    };
    let mut preds = clause.into_iter().flat_map(|c| c.predicates());
    preds.any(|w| {
        w.ty().is_some_and(item)
            && w.type_bound_list().is_some_and(|l| {
                l.bounds().any(|b| {
                    let b = b.syntax().text().to_string();
                    matches!(b.rsplit("::").next(), Some("Ord" | "PartialOrd"))
                })
            })
    })
}

pub fn unbounded(cx: &Cx, p: TypeParam) -> bool {
    let db = cx.db;
    let imp = match p.parent(db) {
        GenericDef::Impl(imp) => imp,
        GenericDef::Function(f) => return cx.known.loose_fns.contains(&f),
        _ => return false,
    };
    let self_ty = imp.self_ty(db);
    let Some(adt) = self_ty.as_adt() else {
        return false;
    };
    let Some(pos) = self_ty
        .type_arguments()
        .position(|a| a.as_type_param(db) == Some(p))
    else {
        return false;
    };
    let on_struct = GenericDef::from(adt)
        .type_or_const_params(db)
        .into_iter()
        .filter_map(|tp| tp.as_type_param(db))
        .nth(pos);
    !on_struct.is_some_and(|sp| ordered(cx, &sp))
}

// The Java names of such parameters inside `f`.
pub fn loose_params(cx: &Cx, f: Function) -> Vec<String> {
    let own = GenericDef::from(f).type_or_const_params(cx.db);
    let outer = match ra_ap_hir::AsAssocItem::as_assoc_item(f, cx.db).map(|a| a.container(cx.db)) {
        Some(ra_ap_hir::AssocItemContainer::Impl(i)) => {
            GenericDef::from(i).type_or_const_params(cx.db)
        }
        _ => Vec::new(),
    };
    own.into_iter()
        .chain(outer)
        .filter_map(|p| p.as_type_param(cx.db))
        .filter(|p| ordered(cx, p) && unbounded(cx, *p))
        .map(|p| super::iter_params::java_name(cx.db, p))
        .collect()
}

pub fn is_loose(cx: &Cx, ty: &Ty) -> bool {
    matches!(ty.strip_refs(), Ty::Param(p) if cx.loose_params.contains(p))
}

// `go(&mut self.root, key)`: `go`'s own `K: Ord` can't stay a Java bound when `K` here has none.
pub fn note_call(cx: &Cx, e: &ast::Expr) {
    let found: Option<(Function, Option<GenericSubstitution>)> = match e {
        ast::Expr::MethodCallExpr(m) => cx
            .sema
            .resolve_method_call_fallback(m)
            .and_then(|(f, s)| f.left().map(|f| (f, s))),
        ast::Expr::CallExpr(c) => match c.expr() {
            Some(ast::Expr::PathExpr(p)) => p
                .path()
                .and_then(|p| cx.sema.resolve_path_with_subst(&p))
                .and_then(|(r, s)| match r {
                    ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::Function(f)) => {
                        Some((f, s))
                    }
                    _ => None,
                }),
            _ => None,
        },
        _ => None,
    };
    let Some((f, Some(subst))) = found else {
        return;
    };
    let own: Vec<String> = GenericDef::from(f)
        .type_or_const_params(cx.db)
        .into_iter()
        .filter_map(|p| p.as_type_param(cx.db))
        .filter(|p| ordered(cx, p))
        .map(|p| p.name(cx.db).as_str().to_string())
        .collect();
    let loose = subst.types(cx.db).iter().any(|(name, t)| {
        own.iter().any(|o| o == name.as_str())
            && t.strip_references()
                .as_type_param(cx.db)
                .is_some_and(|p| unbounded(cx, p))
    });
    if loose && !cx.known.loose_fns.contains(&f) {
        cx.learned.borrow_mut().loose_fns.push(f);
    }
}
