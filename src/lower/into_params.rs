// `fn new(name: impl Into<String>)`: the Java parameter is the `String`, and the caller converts.

use std::cell::RefCell;
use std::collections::HashMap;

use ra_ap_hir::{GenericDef, GenericParam, Module, Semantics, Type, TypeParam};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::ast::{HasGenericArgs, HasGenericParams, HasName, HasTypeBounds};
use ra_ap_syntax::{AstNode, ast};

use super::Cx;
use crate::ty::Ty;

thread_local! {
    static TARGETS: RefCell<HashMap<(TypeParam, Module), Option<Ty>>> = RefCell::new(HashMap::new());
}

// The `X` of `T: Into<X>`, when values of `T` do nothing but become one.
pub fn target(sema: &Semantics<'_, RootDatabase>, from: Module, p: TypeParam) -> Option<Ty> {
    if let Some(known) = TARGETS.with(|m| m.borrow().get(&(p, from)).cloned()) {
        return known;
    }
    let ty = find(sema, p).map(|t| crate::frontend::convert(sema, from, &t));
    TARGETS.with(|m| m.borrow_mut().insert((p, from), ty.clone()));
    ty
}

fn find<'db>(sema: &Semantics<'db, RootDatabase>, p: TypeParam) -> Option<Type<'db>> {
    let db = sema.db;
    let GenericDef::Function(f) = p.parent(db) else {
        return None;
    };
    let bounds = p.trait_bounds(db);
    let named = |n: &str| bounds.iter().any(|t| t.name(db).as_str() == n);
    let only_moved = bounds.iter().all(|t| {
        let name = t.name(db);
        matches!(
            name.as_str(),
            "Into" | "Sized" | "Clone" | "Copy" | "Send" | "Sync"
        )
    });
    if !named("Into") || !only_moved || !f.module(db).krate(db).origin(db).is_local() {
        return None;
    }
    // `Vec<T>` would need every element converted.
    let mentions = |t: &Type<'_>| t.generic_params(db).contains(&GenericParam::TypeParam(p));
    let params = f.assoc_fn_params(db);
    let whole = |t: &Type<'_>| t.as_type_param(db) == Some(p);
    if mentions(&f.ret_type(db)) || params.iter().any(|x| !whole(x.ty()) && mentions(x.ty())) {
        return None;
    }
    let src = sema.source(f)?.value;
    let mut found = Vec::new();
    if p.is_implicit(db) {
        let at = params.iter().position(|x| whole(x.ty()))?;
        let at = at - usize::from(f.self_param(db).is_some());
        if let ast::Type::ImplTraitType(t) = src.param_list()?.params().nth(at)?.ty()? {
            found.extend(t.type_bound_list()?.bounds());
        }
    } else {
        let name = p.name(db).as_str().to_string();
        for tp in src.generic_param_list()?.type_or_const_params() {
            let ast::TypeOrConstParam::Type(tp) = tp else {
                continue;
            };
            let bounds = tp.type_bound_list();
            match tp.name().is_some_and(|n| n.text() == name.as_str()) {
                true => found.extend(bounds.into_iter().flat_map(|l| l.bounds())),
                // `I: IntoIterator<Item = T>`
                false if bounds.is_some_and(|b| names(b.syntax(), &name)) => return None,
                false => {}
            }
        }
        for pred in src.where_clause().into_iter().flat_map(|w| w.predicates()) {
            let own = pred
                .ty()
                .is_some_and(|t| t.syntax().text() == name.as_str());
            match own {
                true => found.extend(pred.type_bound_list().into_iter().flat_map(|l| l.bounds())),
                false if names(pred.syntax(), &name) => return None,
                false => {}
            }
        }
    }
    let into = found.into_iter().find_map(|b| match b.ty()? {
        ast::Type::PathType(t) => {
            let seg = t.path()?.segment()?;
            (seg.name_ref()?.text() == "Into").then_some(seg)
        }
        _ => None,
    })?;
    let args = into.generic_arg_list()?;
    let arg = args.generic_args().find_map(|a| match a {
        ast::GenericArg::TypeArg(t) => t.ty(),
        _ => None,
    })?;
    sema.resolve_type(&arg)
}

fn names(node: &ra_ap_syntax::SyntaxNode, name: &str) -> bool {
    node.descendants()
        .filter_map(ast::NameRef::cast)
        .any(|n| n.text() == name)
}

// The type argument `a` must be converted to for the parameter it goes to.
pub fn wanted(cx: &Cx, a: &ast::Expr) -> Option<Ty> {
    let (_, param) = super::visitors::parameter(cx, a)?;
    target(cx.sema, cx.module, param.as_type_param(cx.db)?)
}

// `name.into()`: the caller did it.
pub fn is_converted(cx: &Cx, e: &ast::Expr) -> bool {
    let p = cx
        .sema
        .type_of_expr(e)
        .and_then(|t| t.original.as_type_param(cx.db));
    p.is_some_and(|p| target(cx.sema, cx.module, p).is_some())
}
