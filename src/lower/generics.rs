// `T::default()` and `s.parse::<T>()` have no Java spelling: no static call on a type variable. A
// function that needs one takes a `Supplier<T>` / parser per type parameter, and its callers pass
// it down (a `() -> 0` literal where the type is concrete), so this pre-pass decides which
// functions need which. A trait's associated consts are instance methods in Java, so `U::NAME`
// needs a `U` value: a witness (a unit struct's `INSTANCE`) passed the same way, or carried in a
// `PhantomData<U>` field.

use std::collections::HashMap;

use ra_ap_hir::{AsAssocItem, Function, ModuleDef, PathResolution};
use ra_ap_syntax::{
    AstNode, SyntaxNode, ast, ast::HasArgList, ast::HasGenericParams, ast::HasName,
};

use super::Cx;
use crate::jir::Expr;
use crate::ty::Ty;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Need {
    Default,
    Parse,
    Witness,
    // `U::scale()`: the impl's associated function, passed as a method reference.
    Static(Function),
    // `N` of `<const N: usize>`.
    Const,
    // `x.clone()` for a `T` that is an object the crate changes in place.
    Clone,
}

pub fn analyze(cx: &mut Cx, roots: &[SyntaxNode]) {
    let fns: Vec<(Function, ast::Fn)> = roots
        .iter()
        .flat_map(|r| r.descendants())
        .filter_map(ast::Fn::cast)
        .filter_map(|f| Some((cx.sema.to_def(&f)?, f)))
        .collect();
    cx.carried = super::lengths::carried(cx, &fns);
    // `T::default()` / `parse::<T>()` where `T` is the function's own type parameter.
    let mut need: HashMap<Function, Vec<(String, Need)>> = HashMap::new();
    for (def, f) in &fns {
        let params = type_params(f);
        if fixed_signature(f) {
            continue;
        }
        let found = default_params(cx, &params, f)
            .into_iter()
            .map(|n| (n, Need::Default))
            .chain(
                parse_params(cx, &params, f)
                    .into_iter()
                    .map(|n| (n, Need::Parse)),
            )
            .chain(
                witness_params(cx, &params, f)
                    .into_iter()
                    .map(|n| (n, Need::Witness)),
            )
            .chain(static_params(cx, &params, f))
            .chain(
                super::lengths::read_params(cx, &params, f)
                    .into_iter()
                    .filter(|n| super::lengths::source(cx, f, n).is_none())
                    .map(|n| (n, Need::Const)),
            );
        for n in found {
            let slot = need.entry(*def).or_default();
            if !slot.contains(&n) {
                slot.push(n);
            }
        }
    }
    // A function passing a supplier on to another must offer its own type parameter.
    loop {
        let mut changed = false;
        for (def, f) in &fns {
            if fixed_signature(f) {
                continue;
            }
            let mine = type_params(f);
            let Some(body) = f.body() else { continue };
            for (callee, arg_tys, ret, node) in calls(cx, body.syntax()) {
                let Some(theirs) = need.get(&callee).cloned() else {
                    continue;
                };
                let subst = substitute(cx, callee, &arg_tys, &ret);
                for (name, kind) in theirs {
                    // A witness's type is often named only by a turbofish (`tag::<C>()`).
                    let to = if kind == Need::Const {
                        super::lengths::passed_param(cx, &node, callee, &name)
                    } else if matches!(kind, Need::Witness | Need::Static(_)) {
                        call_subst(cx, &node, &name)
                            .and_then(|t| t.as_type_param(cx.db))
                            .map(|tp| tp.name(cx.db).as_str().to_string())
                    } else {
                        match subst.get(&name).map(|t| t.strip_refs().clone()) {
                            Some(Ty::Param(to)) => Some(to),
                            _ => None,
                        }
                    };
                    let Some(to) = to else {
                        continue;
                    };
                    if !mine.contains(&to)
                        || (kind == Need::Witness && witness_source(cx, f, &to).is_some())
                        || (kind == Need::Const && super::lengths::source(cx, f, &to).is_some())
                    {
                        continue;
                    }
                    let slot = need.entry(*def).or_default();
                    if !slot.contains(&(to.clone(), kind)) {
                        slot.push((to, kind));
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    cx.supplier_fns = need;
}

// A method of a trait or trait impl can't take extra parameters: Java overrides it by signature.
pub(super) fn fixed_signature(f: &ast::Fn) -> bool {
    f.param_list().is_some_and(|l| l.self_param().is_some())
        && f.syntax().ancestors().any(|a| {
            ast::Trait::can_cast(a.kind())
                || ast::Impl::cast(a).is_some_and(|i| i.trait_().is_some())
        })
}

// The type parameters of a function, from its own list and its `impl`/`trait` block.
pub(super) fn type_params(f: &ast::Fn) -> Vec<String> {
    let mut out: Vec<String> = f
        .generic_param_list()
        .into_iter()
        .flat_map(|l| l.type_or_const_params())
        .filter_map(|p| Some(p.name()?.text().to_string()))
        .collect();
    let owner = f
        .syntax()
        .ancestors()
        .find(|a| ast::Impl::can_cast(a.kind()) || ast::Trait::can_cast(a.kind()));
    if let Some(owner) = owner {
        let list = ast::Impl::cast(owner.clone())
            .and_then(|i| i.generic_param_list())
            .or_else(|| ast::Trait::cast(owner).and_then(|t| t.generic_param_list()));
        for p in list.into_iter().flat_map(|l| l.type_or_const_params()) {
            if let Some(n) = p.name() {
                out.push(n.text().to_string());
            }
        }
    }
    out
}

// Which of `params` the body asks `default()` for, directly or through `unwrap_or_default()`.
fn default_params(cx: &Cx, params: &[String], f: &ast::Fn) -> Vec<String> {
    let Some(body) = f.body() else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for m in cx
        .expanded_descendants(body.syntax())
        .into_iter()
        .filter_map(ast::MethodCallExpr::cast)
    {
        if !matches!(
            super::iter::method_name(&m).as_str(),
            "unwrap_or_default" | "or_default"
        ) {
            continue;
        }
        if let Ty::Param(p) = cx.ty(&ast::Expr::MethodCallExpr(m)).strip_refs()
            && params.contains(p)
            && !out.contains(p)
        {
            out.push(p.clone());
        }
    }
    for p in cx
        .expanded_descendants(body.syntax())
        .into_iter()
        .filter_map(ast::PathExpr::cast)
    {
        let Some(path) = p.path() else { continue };
        let text = path.syntax().text().to_string();
        let Some(q) = text
            .strip_suffix("::default")
            .map(|q| q.rsplit("::").next().unwrap_or(q))
        else {
            continue;
        };
        if params.iter().any(|p| p == q) && !out.iter().any(|o| o == q) {
            out.push(q.to_string());
        }
    }
    out
}

// Which of `params` the body needs a value of with none at hand: `U::NAME` on a trait const, or a
// `PhantomData<U>` built for a `U` whose bound has consts (the struct carries it on).
fn witness_params(cx: &Cx, params: &[String], f: &ast::Fn) -> Vec<String> {
    let Some(body) = f.body() else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for n in cx.expanded_descendants(body.syntax()) {
        let wanted = if let Some(path) = ast::Path::cast(n.clone()) {
            trait_const_param(cx, &path)
        } else if let Some(pe) = ast::PathExpr::cast(n) {
            phantom_param(cx, &pe).filter(|tp| has_const_bound(cx, *tp))
        } else {
            None
        };
        let Some(tp) = wanted else { continue };
        let name = tp.name(cx.db).as_str().to_string();
        if name != "Self"
            && params.contains(&name)
            && !out.contains(&name)
            && witness_source(cx, f, &name).is_none()
        {
            out.push(name);
        }
    }
    out
}

// `U::scale` for a `U` in `params`: the trait's associated functions the body names.
fn static_params(cx: &Cx, params: &[String], f: &ast::Fn) -> Vec<(String, Need)> {
    let Some(body) = f.body() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for path in cx
        .expanded_descendants(body.syntax())
        .into_iter()
        .filter_map(ast::Path::cast)
    {
        let Some((tp, func)) = trait_static_param(cx, &path) else {
            continue;
        };
        let need = (tp, Need::Static(func));
        if params.contains(&need.0)
            && static_fn_ty(cx, func, &need.0).is_some()
            && !out.contains(&need)
        {
            out.push(need);
        }
    }
    out
}

// `U::scale` where `scale` is a crate trait's function without `self`: `U` and the function.
fn trait_static_param(cx: &Cx, path: &ast::Path) -> Option<(String, Function)> {
    let PathResolution::Def(ModuleDef::Function(func)) = cx.sema.resolve_path(path)? else {
        return None;
    };
    let ra_ap_hir::AssocItemContainer::Trait(tr) = func.as_assoc_item(cx.db)?.container(cx.db)
    else {
        return None;
    };
    if func.self_param(cx.db).is_some() || !tr.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
        return None;
    }
    match cx.sema.resolve_path(&path.qualifier()?)? {
        PathResolution::TypeParam(tp) if tp.name(cx.db).as_str() != "Self" => {
            Some((tp.name(cx.db).as_str().to_string(), func))
        }
        _ => None,
    }
}

// The functional type of `U::func`, with the trait's `Self` as `U` and its `Out` as `UOut`.
pub(super) fn static_fn_ty(cx: &Cx, func: Function, u: &str) -> Option<Ty> {
    let ra_ap_hir::AssocItemContainer::Trait(tr) = func.as_assoc_item(cx.db)?.container(cx.db)
    else {
        return None;
    };
    let items = tr.items(cx.db);
    let own = |ty: &Ty| {
        ty.map_params(&|p| {
            let assoc = |i: &ra_ap_hir::AssocItem| match i {
                ra_ap_hir::AssocItem::TypeAlias(a) => a.name(cx.db).as_str() == p,
                _ => false,
            };
            items
                .iter()
                .any(assoc)
                .then(|| Ty::Param(format!("{u}{p}")))
        })
    };
    let params: Vec<Ty> = func
        .assoc_fn_params(cx.db)
        .iter()
        .map(|p| own(&self_as(&cx.param_ty(p), u)))
        .collect();
    let ret = own(&self_as(&cx.ret_ty_of(func), u));
    let ty = Ty::Fn {
        params,
        ret: Box::new(ret),
    };
    ty.is_nameable().then_some(ty)
}

fn self_as(ty: &Ty, u: &str) -> Ty {
    ty.map_params(&|p| (p == "Self").then(|| Ty::Param(u.to_string())))
}

// The parameter holding `U::scale` at `path`, with its functional type.
pub(crate) fn static_supplier(cx: &Cx, path: &ast::Path) -> Option<(Expr, Ty)> {
    let (u, func) = trait_static_param(cx, path)?;
    let java = cx.suppliers.get(&(u.clone(), Need::Static(func)))?;
    Some((Expr::raw(java.clone()), static_fn_ty(cx, func, &u)?))
}

// `Feet::scale` for the type a call instantiates `name` to.
fn static_arg(cx: &Cx, node: &SyntaxNode, name: &str, func: Function) -> Option<Expr> {
    let ty = call_subst(cx, node, name)?;
    if let Some(tp) = ty.as_type_param(cx.db) {
        let key = (tp.name(cx.db).as_str().to_string(), Need::Static(func));
        return cx.suppliers.get(&key).map(|j| Expr::raw(j.clone()));
    }
    let ra_ap_hir::AssocItemContainer::Trait(tr) = func.as_assoc_item(cx.db)?.container(cx.db)
    else {
        return None;
    };
    let method = super::escape_keyword(func.name(cx.db).as_str());
    let adt = ty
        .as_adt()
        .filter(|a| a.module(cx.db).krate(cx.db).origin(cx.db).is_local());
    let owner = match adt {
        Some(adt) => super::items::adt_java_name(cx, adt),
        None => {
            let (owner, method) = super::items::foreign_impl_class_for(cx, tr, &ty, func)?;
            return Some(Expr::raw(format!("{owner}::{method}")));
        }
    };
    Some(Expr::raw(format!("{owner}::{method}")))
}

// `U::NAME` where `NAME` is a trait's associated const: the type parameter `U`.
pub(super) fn trait_const_param(cx: &Cx, path: &ast::Path) -> Option<ra_ap_hir::TypeParam> {
    let PathResolution::Def(ModuleDef::Const(c)) = cx.sema.resolve_path(path)? else {
        return None;
    };
    let ra_ap_hir::AssocItemContainer::Trait(_) = c.as_assoc_item(cx.db)?.container(cx.db) else {
        return None;
    };
    match cx.sema.resolve_path(&path.qualifier()?)? {
        PathResolution::TypeParam(tp) => Some(tp),
        _ => None,
    }
}

// A `PhantomData` value of type `PhantomData<U>`: the type parameter `U`.
pub(super) fn phantom_param(cx: &Cx, pe: &ast::PathExpr) -> Option<ra_ap_hir::TypeParam> {
    phantom_arg(cx, pe)?.as_type_param(cx.db)
}

pub(super) fn phantom_arg<'db>(
    cx: &Cx<'_, 'db>,
    pe: &ast::PathExpr,
) -> Option<ra_ap_hir::Type<'db>> {
    let ty = cx
        .sema
        .type_of_expr(&ast::Expr::PathExpr(pe.clone()))?
        .original;
    let adt = ty.as_adt()?;
    if adt.name(cx.db).as_str() != "PhantomData"
        || adt.module(cx.db).krate(cx.db).origin(cx.db).is_local()
    {
        return None;
    }
    ty.type_arguments().next()
}

fn has_const_bound(cx: &Cx, tp: ra_ap_hir::TypeParam) -> bool {
    tp.trait_bounds(cx.db).into_iter().any(|t| {
        t.module(cx.db).krate(cx.db).origin(cx.db).is_local()
            && t.items(cx.db)
                .into_iter()
                .any(|i| matches!(i, ra_ap_hir::AssocItem::Const(_)))
    })
}

// Where a function finds a `U` without being handed one: a `U` parameter, or a `PhantomData<U>`
// field of `self` or of a parameter.
pub(super) enum WitnessSource {
    Param(String),
    Field(Option<String>, String),
}

pub(super) fn witness_source(cx: &Cx, f: &ast::Fn, p: &str) -> Option<WitnessSource> {
    let list = f.param_list()?;
    if list.self_param().is_some()
        && let Some(def) = cx.sema.to_def(f)
        && let Some(sp) = def.self_param(cx.db)
        && let Some(field) = phantom_field(cx, &sp.ty(cx.db).strip_references(), p)
    {
        return Some(WitnessSource::Field(None, field));
    }
    for param in list.params() {
        let Some(ast::Pat::IdentPat(ip)) = param.pat() else {
            continue;
        };
        let Some(name) = ip.name().map(|n| n.text().to_string()) else {
            continue;
        };
        let Some(ty) = cx.sema.type_of_pat(&ast::Pat::IdentPat(ip.clone())) else {
            continue;
        };
        let ty = ty.original.strip_references();
        if ty
            .as_type_param(cx.db)
            .is_some_and(|tp| tp.name(cx.db).as_str() == p)
        {
            return Some(WitnessSource::Param(name));
        }
        if let Some(field) = phantom_field(cx, &ty, p) {
            return Some(WitnessSource::Field(Some(name), field));
        }
    }
    None
}

// The field of a local struct type `S<.., U, ..>` declared `PhantomData<T>` where `T` is at `U`'s place.
fn phantom_field(cx: &Cx, ty: &ra_ap_hir::Type<'_>, p: &str) -> Option<String> {
    let db = cx.db;
    let ra_ap_hir::Adt::Struct(s) = ty.as_adt()? else {
        return None;
    };
    if !s.module(db).krate(db).origin(db).is_local() {
        return None;
    }
    let own: Vec<String> = s
        .ty(db)
        .type_arguments()
        .map(|t| {
            t.as_type_param(db)
                .map(|tp| tp.name(db).as_str().to_string())
                .unwrap_or_default()
        })
        .collect();
    let args: Vec<_> = ty.type_arguments().collect();
    for field in s.fields(db) {
        let fty = field.ty(db);
        let Some(adt) = fty.as_adt() else { continue };
        if adt.name(db).as_str() != "PhantomData" {
            continue;
        }
        let Some(inner) = fty
            .type_arguments()
            .next()
            .and_then(|t| t.as_type_param(db))
        else {
            continue;
        };
        let Some(i) = own.iter().position(|o| o == inner.name(db).as_str()) else {
            continue;
        };
        if args
            .get(i)
            .and_then(|a| a.as_type_param(db))
            .is_some_and(|tp| tp.name(db).as_str() == p)
        {
            return Some(super::escape_keyword(field.name(db).as_str()));
        }
    }
    None
}

// A `U` value at `node`: the hidden witness parameter, or a source inside the enclosing function.
pub(crate) fn witness_expr(cx: &Cx, node: &SyntaxNode, p: &str) -> Option<Expr> {
    if let Some(j) = cx.suppliers.get(&(p.to_string(), Need::Witness)) {
        return Some(Expr::raw(j.clone()));
    }
    let f = ast::Fn::cast(cx.enclosing_fn(node)?)?;
    Some(match witness_source(cx, &f, p)? {
        WitnessSource::Param(n) => Expr::raw(cx.lookup(&n)),
        WitnessSource::Field(None, field) => Expr::raw(format!("{}.{field}", cx.self_name)),
        WitnessSource::Field(Some(n), field) => Expr::raw(format!("{}.{field}", cx.lookup(&n))),
    })
}

// The witness a call passes for the callee's type parameter `name`, from rust-analyzer's
// substitution at the call (`len.to::<Feet>()`, `Length::new(v)` inferred from the target).
fn call_witness(cx: &Cx, node: &SyntaxNode, name: &str) -> Option<Expr> {
    let ty = call_subst(cx, node, name)?;
    match ty.as_type_param(cx.db) {
        Some(tp) => witness_expr(cx, node, tp.name(cx.db).as_str()),
        None => concrete_witness(cx, &ty),
    }
}

// What the call at `node` instantiates the callee's type parameter `name` to.
fn call_subst<'db>(
    cx: &Cx<'_, 'db>,
    node: &SyntaxNode,
    name: &str,
) -> Option<ra_ap_hir::Type<'db>> {
    let subst = if let Some(m) = ast::MethodCallExpr::cast(node.clone()) {
        cx.sema.resolve_method_call_fallback(&m)?.1?
    } else {
        let c = ast::CallExpr::cast(node.clone())?;
        let ast::Expr::PathExpr(pe) = c.expr()? else {
            return None;
        };
        cx.sema.resolve_path_with_subst(&pe.path()?)?.1?
    };
    subst
        .types(cx.db)
        .into_iter()
        .find(|(n, _)| n.as_str() == name)
        .map(|(_, ty)| ty)
}

// The type arguments of a call to one of `fns`.
pub(super) fn call_types<'db>(
    cx: &Cx<'_, 'db>,
    node: &SyntaxNode,
    fns: &std::collections::HashSet<Function>,
) -> Vec<ra_ap_hir::Type<'db>> {
    let resolved = if let Some(m) = ast::MethodCallExpr::cast(node.clone()) {
        cx.sema
            .resolve_method_call_fallback(&m)
            .and_then(|(f, subst)| Some((f.left()?, subst?)))
    } else {
        ast::CallExpr::cast(node.clone())
            .and_then(|c| match c.expr()? {
                ast::Expr::PathExpr(p) => cx.sema.resolve_path_with_subst(&p.path()?),
                _ => None,
            })
            .and_then(|(res, subst)| match res {
                PathResolution::Def(ra_ap_hir::ModuleDef::Function(f)) => Some((f, subst?)),
                _ => None,
            })
    };
    match resolved {
        Some((f, subst)) if fns.contains(&f) => {
            subst.types(cx.db).into_iter().map(|(_, t)| t).collect()
        }
        _ => Vec::new(),
    }
}

// A concrete type's witness: a unit struct's singleton.
pub(crate) fn concrete_witness(cx: &Cx, ty: &ra_ap_hir::Type<'_>) -> Option<Expr> {
    match ty.as_adt()? {
        ra_ap_hir::Adt::Struct(s)
            if s.kind(cx.db) == ra_ap_hir::StructKind::Unit
                && s.module(cx.db).krate(cx.db).origin(cx.db).is_local() =>
        {
            let java = super::items::adt_java_name(cx, ra_ap_hir::Adt::Struct(s));
            Some(Expr::raw(format!("{java}.INSTANCE")))
        }
        _ => None,
    }
}

// Which of `params` the body parses text into: `s.parse()` / `T::from_str(s)`.
fn parse_params(cx: &Cx, params: &[String], f: &ast::Fn) -> Vec<String> {
    let Some(body) = f.body() else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for n in cx.expanded_descendants(body.syntax()) {
        let target = if let Some(m) = ast::MethodCallExpr::cast(n.clone()) {
            if super::iter::method_name(&m) != "parse" {
                continue;
            }
            cx.ty(&ast::Expr::MethodCallExpr(m))
        } else if let Some(c) = ast::CallExpr::cast(n) {
            let is_from_str = c
                .expr()
                .is_some_and(|e| e.syntax().text().to_string().ends_with("::from_str"));
            if !is_from_str {
                continue;
            }
            cx.ty(&ast::Expr::CallExpr(c))
        } else {
            continue;
        };
        if let Ty::Result(t, _) = target
            && let Ty::Param(p) = t.strip_refs()
            && params.contains(p)
            && !out.contains(p)
        {
            out.push(p.clone());
        }
    }
    out
}

// Calls in a body with the argument types at the call site (a method's receiver first) and the
// call's own type.
fn calls(cx: &Cx, body: &SyntaxNode) -> Vec<(Function, Vec<Ty>, Ty, SyntaxNode)> {
    let mut out = Vec::new();
    for n in cx.expanded_descendants(body) {
        if let Some(c) = ast::CallExpr::cast(n.clone()) {
            let Some(ast::Expr::PathExpr(pe)) = c.expr() else {
                continue;
            };
            let Some(PathResolution::Def(ModuleDef::Function(f))) =
                pe.path().and_then(|p| cx.sema.resolve_path(&p))
            else {
                continue;
            };
            let tys = c
                .arg_list()
                .map(|a| a.args().map(|x| cx.ty(&x)).collect())
                .unwrap_or_default();
            out.push((
                f,
                tys,
                cx.ty(&ast::Expr::CallExpr(c.clone())),
                c.syntax().clone(),
            ));
        } else if let Some(m) = ast::MethodCallExpr::cast(n) {
            let Some(f) = cx.sema.resolve_method_call(&m) else {
                continue;
            };
            let mut tys: Vec<Ty> = m.receiver().map(|r| vec![cx.ty(&r)]).unwrap_or_default();
            tys.extend(
                m.arg_list()
                    .map(|a| a.args().map(|x| cx.ty(&x)).collect::<Vec<_>>())
                    .unwrap_or_default(),
            );
            out.push((
                f,
                tys,
                cx.ty(&ast::Expr::MethodCallExpr(m.clone())),
                m.syntax().clone(),
            ));
        }
    }
    out
}

// The callee's type parameters as inferred from the call's argument types and its own type
// (`let n: usize = sc.next()` names `T` only through the result).
pub(super) fn substitute(cx: &Cx, f: Function, arg_tys: &[Ty], ret: &Ty) -> HashMap<String, Ty> {
    let mut subst = HashMap::new();
    for (param, arg) in f.assoc_fn_params(cx.db).iter().zip(arg_tys) {
        unify(&cx.param_ty(&param), arg, &mut subst);
    }
    unify(&cx.ret_ty_of(f), ret, &mut subst);
    subst
}

// `T` against `i32` inside `[T; 3]` against `[i32; 3]`.
fn unify(pattern: &Ty, actual: &Ty, out: &mut HashMap<String, Ty>) {
    match (pattern.strip_refs(), actual.strip_refs()) {
        // A `Param` against a `Param` passes the supplier down; a concrete type wins over it.
        (Ty::Param(p), a) => {
            if !matches!(a, Ty::Param(_)) || !out.contains_key(p) {
                out.insert(p.clone(), a.clone());
            }
        }
        (Ty::Vec(x), Ty::Vec(y)) | (Ty::Option(x), Ty::Option(y)) | (Ty::Iter(x), Ty::Iter(y)) => {
            unify(x, y, out)
        }
        (Ty::Range { t: x, .. }, Ty::Range { t: y, .. }) => unify(x, y, out),
        (Ty::Tuple(xs), Ty::Tuple(ys)) | (Ty::Adt { args: xs, .. }, Ty::Adt { args: ys, .. }) => {
            for (x, y) in xs.iter().zip(ys) {
                unify(x, y, out);
            }
        }
        (Ty::Map { k: k1, v: v1, .. }, Ty::Map { k: k2, v: v2, .. }) => {
            unify(k1, k2, out);
            unify(v1, v2, out);
        }
        (Ty::Result(a, b), Ty::Result(c, d)) => {
            unify(a, c, out);
            unify(b, d, out);
        }
        _ => {}
    }
}

// A supplier literal for a concrete type, as the extra argument at a call site.
pub(super) fn default_supplier(cx: &mut Cx, ty: &Ty) -> Option<String> {
    Some(match ty.strip_refs() {
        Ty::Adt { java, args, .. } if args.is_empty() => format!("{java}::default_"),
        Ty::Option(_) => "Optional::empty".to_string(),
        Ty::Vec(_) | Ty::Map { .. } | Ty::Set { .. } | Ty::Deque(_) | Ty::Tuple(_) => {
            let v = super::items::default_value(cx, ty);
            match v.strip_prefix("new ").and_then(|v| v.strip_suffix("<>()")) {
                Some(class) => format!("{class}::new"),
                None => format!("() -> {v}"),
            }
        }
        // The literal must box to the parameter's own class: `Long`, not `Integer`.
        Ty::Int(i) => match i.java() {
            "long" => "() -> 0L".to_string(),
            _ => "() -> 0".to_string(),
        },
        Ty::Big(_) => "() -> BigInteger.ZERO".to_string(),
        Ty::F64 => "() -> 0.0".to_string(),
        Ty::F32 => "() -> 0.0f".to_string(),
        Ty::Bool => "() -> false".to_string(),
        Ty::Char => "() -> '\\0'".to_string(),
        Ty::Str => "() -> \"\"".to_string(),
        _ => return None,
    })
}

// The extra arguments a call to `f` needs: a `Supplier<T>` or parser per type parameter it asks for.
pub(super) fn supplier_args(
    cx: &mut Cx,
    f: Function,
    arg_tys: &[Ty],
    ret: &Ty,
    node: &SyntaxNode,
) -> Vec<Expr> {
    let Some(names) = cx.supplier_fns.get(&f).cloned() else {
        return Vec::new();
    };
    let subst = substitute(cx, f, arg_tys, ret);
    let mut out = Vec::new();
    for (name, need) in names {
        if need == Need::Const {
            match super::lengths::argument_expr(cx, node, f, &name) {
                Some(e) => out.push(e),
                None => {
                    cx.unsupported(
                        node,
                        &format!("the value of const generic `{name}` at this call"),
                    );
                }
            }
            continue;
        }
        if need == Need::Clone {
            match call_subst(cx, node, &name) {
                Some(t) => out.push(super::copies::copier_for(cx, &t)),
                None => {
                    cx.unsupported(node, &format!("`{name}` to copy at this call"));
                }
            }
            continue;
        }
        if need == Need::Witness {
            match call_witness(cx, node, &name) {
                Some(e) => out.push(e),
                None => {
                    cx.unsupported(
                        node,
                        "associated const through a type parameter bound to a type with no unit value",
                    );
                }
            }
            continue;
        }
        if let Need::Static(func) = need {
            match static_arg(cx, node, &name, func) {
                Some(e) => out.push(e),
                None => {
                    let shown = func.name(cx.db).as_str().to_string();
                    cx.unsupported(
                        node,
                        &format!("`{name}::{shown}` for the type this call uses"),
                    );
                }
            }
            continue;
        }
        let java = match subst.get(&name).map(|t| t.strip_refs().clone()) {
            Some(Ty::Param(p)) => cx.suppliers.get(&(p, need)).map(|j| Expr::raw(j.clone())),
            Some(t) if need == Need::Default => default_supplier(cx, &t).map(Expr::raw),
            Some(t) => super::std_map::text::parser_arg(cx, &t, node),
            None => None,
        };
        match java {
            Some(e) => out.push(e),
            None if need == Need::Default => {
                cx.unsupported(node, "`default()` on a type parameter with no known type");
            }
            None => {
                cx.unsupported(node, "`parse()` into a type parameter with no known type");
            }
        }
    }
    out
}
