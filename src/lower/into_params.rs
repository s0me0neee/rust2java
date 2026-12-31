// `fn new(name: impl Into<String>)`: the Java parameter is the `String`, and the caller converts.

use std::cell::RefCell;
use std::collections::HashMap;

use ra_ap_hir::{GenericDef, GenericParam, Impl, Module, Semantics, Type, TypeParam};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::ast::{HasGenericArgs, HasGenericParams, HasName, HasTypeBounds};
use ra_ap_syntax::{AstNode, ast};

use super::Cx;
use crate::jir::{Expr, LambdaBody};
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
    let bounds = p.trait_bounds(db);
    let named = |n: &str| bounds.iter().any(|t| t.name(db).as_str() == n);
    let only_moved = bounds.iter().all(|t| {
        let name = t.name(db);
        matches!(
            name.as_str(),
            "Into" | "Sized" | "Clone" | "Copy" | "Send" | "Sync"
        )
    });
    if !named("Into") || !only_moved {
        return None;
    }
    let f = match p.parent(db) {
        GenericDef::Function(f) if f.module(db).krate(db).origin(db).is_local() => f,
        GenericDef::Impl(i) if i.module(db).krate(db).origin(db).is_local() => {
            return of_from_impl(sema, i, p);
        }
        _ => return None,
    };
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
        found = bounds_of(&src, p.name(db).as_str())?;
    }
    into_arg(sema, found)
}

// `impl<T: Into<Data>> From<Vec<T>> for Data`: `from` takes a list of `Data`.
fn of_from_impl<'db>(
    sema: &Semantics<'db, RootDatabase>,
    imp: Impl,
    p: TypeParam,
) -> Option<Type<'db>> {
    let db = sema.db;
    let tr = imp.trait_ref(db)?;
    let item = |t: &Type<'db>| {
        let t = t.strip_references();
        let args = t.type_arguments().next();
        t.as_slice().or(t.as_array(db).map(|(e, _)| e)).or(args)
    };
    let taken = tr.get_type_argument(1)?;
    if tr.trait_().name(db).as_str() != "From" || item(&taken)?.as_type_param(db) != Some(p) {
        return None;
    }
    let src = sema.source(imp)?.value;
    let to = into_arg(sema, bounds_of(&src, p.name(db).as_str())?)?;
    (to == imp.self_ty(db)).then_some(to)
}

// What is asked of the parameter `name`, unless something else depends on it.
fn bounds_of(src: &impl HasGenericParams, name: &str) -> Option<Vec<ast::TypeBound>> {
    let mut found = Vec::new();
    for tp in src.generic_param_list()?.type_or_const_params() {
        let ast::TypeOrConstParam::Type(tp) = tp else {
            continue;
        };
        let bounds = tp.type_bound_list();
        match tp.name().is_some_and(|n| n.text() == name) {
            true => found.extend(bounds.into_iter().flat_map(|l| l.bounds())),
            // `I: IntoIterator<Item = T>`
            false if bounds.is_some_and(|b| names(b.syntax(), name)) => return None,
            false => {}
        }
    }
    for pred in src.where_clause().into_iter().flat_map(|w| w.predicates()) {
        let own = pred.ty().is_some_and(|t| t.syntax().text() == name);
        match own {
            true => found.extend(pred.type_bound_list().into_iter().flat_map(|l| l.bounds())),
            false if names(pred.syntax(), name) => return None,
            false => {}
        }
    }
    Some(found)
}

fn into_arg<'db>(
    sema: &Semantics<'db, RootDatabase>,
    found: Vec<ast::TypeBound>,
) -> Option<Type<'db>> {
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
    if let Some(p) = param.as_type_param(cx.db) {
        return target(cx.sema, cx.module, p);
    }
    has_converted(cx, &param).then(|| cx.convert(&param))
}

fn has_converted(cx: &Cx, taken: &Type<'_>) -> bool {
    taken.generic_params(cx.db).into_iter().any(|p| match p {
        GenericParam::TypeParam(p) => target(cx.sema, cx.module, p).is_some(),
        _ => false,
    })
}

// `Vec<i32>` into a `Data` whose `from` takes any `Vec<T: Into<Data>>`: the `Vec<Data>` to pass.
pub fn from_takes(cx: &Cx, from: &Ty, java: &str) -> Option<Ty> {
    let is_ref = |t: &Ty| matches!(t, Ty::Ref { .. });
    let mut any: Option<Ty> = None;
    for imp in crate::frontend::package_impls(cx.db) {
        let Some(tr) = imp.trait_ref(cx.db) else {
            continue;
        };
        if tr.trait_().name(cx.db).as_str() != "From" {
            continue;
        }
        let (Some(me), Some(taken)) = (tr.get_type_argument(0), tr.get_type_argument(1)) else {
            continue;
        };
        if !matches!(cx.convert(&me).strip_refs(), Ty::Adt { java: j, .. } if j == java) {
            continue;
        }
        let ty = cx.convert(&taken);
        if ty.strip_refs() == from.strip_refs() {
            return None;
        }
        let alike = matches!(
            (ty.strip_refs(), from.strip_refs()),
            (Ty::Vec(_), Ty::Vec(_)) | (Ty::Option(_), Ty::Option(_))
        );
        let closer = any.is_none() || is_ref(&ty) == is_ref(from);
        if alike && closer && has_converted(cx, &taken) {
            any = Some(ty);
        }
    }
    any
}

// `.map(Data::from)` where `from` takes a `Vec<T: Into<Data>>`: a lambda that converts first.
pub fn converting(cx: &mut Cx, path: &ast::Path, f: ra_ap_hir::Function) -> Option<Expr> {
    let taken = f.assoc_fn_params(cx.db).first()?.ty().clone();
    if !has_converted(cx, &taken) {
        return None;
    }
    let pe = ast::PathExpr::cast(path.syntax().parent()?)?;
    let Ty::Fn { params, ret } = cx.ty(&ast::Expr::PathExpr(pe)) else {
        return None;
    };
    let x = cx.fresh_param("x");
    let body = super::std_map::into_value(cx, path.syntax(), Expr::name(&x), params.first()?, &ret);
    cx.release_param(&x);
    Some(Expr::Lambda {
        params: vec![x],
        body: LambdaBody::Expr(Box::new(body)),
    })
}

// `name.into()`: the caller did it.
pub fn is_converted(cx: &Cx, e: &ast::Expr) -> bool {
    let p = cx
        .sema
        .type_of_expr(e)
        .and_then(|t| t.original.as_type_param(cx.db));
    p.is_some_and(|p| target(cx.sema, cx.module, p).is_some())
}
