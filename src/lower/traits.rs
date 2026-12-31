// Standard-trait support on user types: which local ADTs implement Iterator/Deref, and the
// receiver rewriting those impls need at call sites.

use ra_ap_syntax::{AstNode, ast, ast::HasModuleItem, ast::HasName};

use super::{Cx, items};
use crate::ty::Ty;

#[derive(Clone, Default)]
pub struct TraitImpls {
    // `impl Iterator for T { type Item = I; }`
    pub iter_item: Option<Ty>,
    // `impl Deref for W { type Target = Vec<T>; }`
    pub deref_target: Option<Ty>,
    // `impl IntoIterator for &R { type IntoIter = RIter<'_, T>; }`
    pub into_iter: Option<Ty>,
}

// One pre-pass over the whole file so `main` can use impls declared after it.
pub fn collect(cx: &mut Cx, items: &[ast::Item]) {
    for item in items {
        match item {
            ast::Item::Impl(imp) => collect_impl(cx, imp),
            ast::Item::Module(m) => {
                if let Some(list) = m.item_list() {
                    let inner: Vec<ast::Item> = list.items().collect();
                    collect(cx, &inner);
                }
            }
            _ => {}
        }
    }
}

fn collect_impl(cx: &mut Cx, imp: &ast::Impl) {
    let Some(adt) = items::impl_self_adt(cx, imp) else {
        return;
    };
    let Some(tr) = items::impl_trait(cx, imp) else {
        return;
    };
    if tr.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
        return;
    }
    let key = adt.name(cx.db).as_str().to_string();
    match tr.name(cx.db).as_str() {
        "Iterator" => {
            if let Some(ty) = impl_assoc_type(cx, imp, "Item") {
                cx.local_traits.entry(key).or_default().iter_item = Some(ty);
            }
        }
        "Deref" => {
            if let Some(ty) = impl_assoc_type(cx, imp, "Target") {
                cx.local_traits.entry(key).or_default().deref_target = Some(ty);
            }
        }
        "IntoIterator" => {
            if let Some(ty) = impl_assoc_type(cx, imp, "IntoIter") {
                cx.local_traits.entry(key).or_default().into_iter = Some(ty);
            }
        }
        _ => {}
    }
}

pub fn impl_assoc_type(cx: &mut Cx, imp: &ast::Impl, name: &str) -> Option<Ty> {
    let list = imp.assoc_item_list()?;
    for item in list.assoc_items() {
        let ast::AssocItem::TypeAlias(ta) = item else {
            continue;
        };
        if ta.name().is_some_and(|n| n.text() == name)
            && let Some(ty) = ta.ty()
        {
            return Some(cx.type_ref(&ty));
        }
    }
    None
}

// `impl Conv<i32> for X` next to `impl Conv<String> for X`, and whether plain overloads will do.
pub fn implemented_again(
    cx: &Cx,
    imp: &ast::Impl,
    tr: ra_ap_hir::Trait,
) -> Option<Result<(), String>> {
    let own = cx.sema.to_def(imp)?;
    let adt = own.self_ty(cx.db).as_adt()?;
    let same =
        |i: &ra_ap_hir::Impl| i.trait_(cx.db) == Some(tr) && i.self_ty(cx.db).as_adt() == Some(adt);
    let impls = crate::frontend::package_impls(cx.db);
    let others: Vec<_> = impls.into_iter().filter(|i| same(i) && *i != own).collect();
    if others.is_empty() {
        return None;
    }
    let name = tr.name(cx.db).as_str().to_string();
    if used_as_type(cx, tr) {
        return Some(Err(format!(
            "a second `{name}` for one type, where the program takes any `{name}`"
        )));
    }
    let erased = |i: &ra_ap_hir::Impl| -> Vec<String> {
        let mut out = Vec::new();
        for item in i.items(cx.db) {
            if let ra_ap_hir::AssocItem::Function(f) = item {
                let params = f.assoc_fn_params(cx.db);
                let java = params.iter().skip(1).map(|p| cx.param_ty(p).boxed());
                let java = java.map(|j| j.split('<').next().unwrap_or_default().to_string());
                let java = java.collect::<Vec<_>>().join(",");
                out.push(format!("{}({java})", f.name(cx.db).as_str()));
            }
        }
        out
    };
    let mine = erased(&own);
    if others
        .iter()
        .any(|o| erased(o).iter().any(|m| mine.contains(m)))
    {
        return Some(Err(format!(
            "a second `{name}` for one type whose methods look the same to Java"
        )));
    }
    Some(Ok(()))
}

// Whether some code needs `tr` itself: as a bound, a `dyn`, or for a method only it defines.
fn used_as_type(cx: &Cx, tr: ra_ap_hir::Trait) -> bool {
    use ra_ap_hir::{AsAssocItem, AssocItemContainer, ModuleDef, ModuleSource, PathResolution};
    let is_tr = |p: ast::Path| matches!(cx.sema.resolve_path(&p), Some(PathResolution::Def(ModuleDef::Trait(t))) if t == tr);
    let inherited = |f: ra_ap_hir::Function| {
        let owner = f.as_assoc_item(cx.db).map(|a| a.container(cx.db));
        matches!(owner, Some(AssocItemContainer::Trait(t)) if t == tr)
            && cx.sema.source(f).is_some_and(|s| s.value.body().is_some())
    };
    crate::frontend::package_modules(cx.db)
        .into_iter()
        .any(|m| {
            let src = m.definition_source(cx.db);
            if !matches!(src.value, ModuleSource::SourceFile(_)) {
                return false;
            }
            let root = cx.sema.parse(src.file_id.original_file(cx.db));
            cx.expanded_descendants(root.syntax()).into_iter().any(|n| {
                if let Some(b) = ast::TypeBound::cast(n.clone()) {
                    return match b.ty() {
                        Some(ast::Type::PathType(p)) => p.path().is_some_and(is_tr),
                        _ => false,
                    };
                }
                ast::MethodCallExpr::cast(n)
                    .and_then(|m| cx.sema.resolve_method_call(&m))
                    .is_some_and(inherited)
            })
        })
}

// The `Iterator` item type of a local user type, if it implements Iterator.
pub fn iter_item(cx: &Cx, ty: &Ty) -> Option<Ty> {
    let Ty::Adt { name, args, .. } = ty.strip_refs() else {
        return None;
    };
    let item = cx.local_traits.get(name)?.iter_item.clone()?;
    Some(substitute(&item, args))
}

// The `Deref::Target` of a local user type, if it implements Deref.
pub fn deref_target(cx: &Cx, ty: &Ty) -> Option<Ty> {
    let Ty::Adt { name, args, .. } = ty.strip_refs() else {
        return None;
    };
    let target = cx.local_traits.get(name)?.deref_target.clone()?;
    Some(substitute(&target, args))
}

// The parts of what the `size_hint` of the local iterator `e` returns.
pub fn own_size_hint(cx: &Cx, e: &ast::Expr) -> Option<Vec<Ty>> {
    let ty = cx.sema.type_of_expr(e)?.original.strip_references();
    let adt = ty.as_adt()?;
    let mut fns = crate::frontend::package_impls(cx.db)
        .into_iter()
        .filter(|i| i.self_ty(cx.db).as_adt() == Some(adt))
        .flat_map(|i| i.items(cx.db));
    fns.find_map(|i| match i {
        ra_ap_hir::AssocItem::Function(f) if f.name(cx.db).as_str() == "size_hint" => {
            crate::tuples::parts(&cx.ret_ty_of(f))
        }
        _ => None,
    })
}

// The item type when a local type's `IntoIterator` gives one of its own iterators.
pub fn into_iter_item(cx: &Cx, ty: &Ty) -> Option<Ty> {
    let Ty::Adt { name, args, .. } = ty.strip_refs() else {
        return None;
    };
    let it = substitute(&cx.local_traits.get(name)?.into_iter.clone()?, args);
    iter_item(cx, &it)
}

// Replaces type parameters of a stored target type with the use site's arguments.
fn substitute(ty: &Ty, args: &[Ty]) -> Ty {
    let mut names: Vec<String> = Vec::new();
    collect_params(ty, &mut names);
    let map: Vec<(String, Ty)> = names.into_iter().zip(args.iter().cloned()).collect();
    subst(ty, &map)
}

fn collect_params(ty: &Ty, out: &mut Vec<String>) {
    match ty {
        Ty::Param(p) => {
            if !out.contains(p) {
                out.push(p.clone());
            }
        }
        Ty::Ref { inner, .. } => collect_params(inner, out),
        _ => {}
    }
}

fn subst(ty: &Ty, map: &[(String, Ty)]) -> Ty {
    match ty {
        Ty::Param(p) => map
            .iter()
            .find(|(n, _)| n == p)
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| ty.clone()),
        Ty::Ref { mutable, inner } => Ty::Ref {
            mutable: *mutable,
            inner: Box::new(subst(inner, map)),
        },
        _ => ty.clone(),
    }
}
