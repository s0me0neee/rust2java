// Const generics: Java has none. `N` is read off an array the function can see (`a.size()`,
// `this.d.get(0).size()`), or off a field the struct keeps it in (`carried`), or else is a hidden
// `int` parameter its callers pass (`Need::Const`).

use std::collections::HashMap;

use ra_ap_hir::{Adt, AsAssocItem, AssocItemContainer, Function, HasSource, HirDisplay, ModuleDef};
use ra_ap_hir::{PathResolution, Struct, StructKind, Type};
use ra_ap_syntax::ast::{HasArgList, HasGenericArgs, HasGenericParams, HasName};
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

use super::generics::Need;
use super::{Cx, escape_keyword};
use crate::jir::Expr;
use crate::ty::Ty;

// How many elements down `[[T; C]; R]` the length `name` is.
fn depth(ty: &ast::Type, name: &str) -> Option<usize> {
    match ty {
        ast::Type::RefType(r) => depth(&r.ty()?, name),
        ast::Type::ParenType(t) => depth(&t.ty()?, name),
        ast::Type::ArrayType(a) if a.const_arg()?.syntax().text() == name => Some(0),
        ast::Type::ArrayType(a) => depth(&a.ty()?, name).map(|d| d + 1),
        ast::Type::SliceType(s) => depth(&s.ty()?, name).map(|d| d + 1),
        _ => None,
    }
}

fn size_at(place: String, depth: usize) -> String {
    format!("{place}{}.size()", ".get(0)".repeat(depth))
}

fn args_text(cx: &Cx, ty: &Type<'_>) -> Vec<String> {
    let target = cx.module.krate(cx.db).to_display_target(cx.db);
    ty.type_and_const_arguments(cx.db, target)
        .map(|s| s.to_string())
        .collect()
}

fn local_struct(cx: &Cx, ty: &Type<'_>) -> Option<Struct> {
    match ty.as_adt()? {
        Adt::Struct(s) if s.module(cx.db).krate(cx.db).origin(cx.db).is_local() => Some(s),
        _ => None,
    }
}

fn param_names(src: &ast::Struct) -> Vec<String> {
    src.generic_param_list()
        .into_iter()
        .flat_map(|l| l.type_or_const_params())
        .filter_map(|p| Some(p.name()?.text().to_string()))
        .collect()
}

// The const parameters structs keep as fields: read by a method, and not the length of an array
// field. A trait method (`impl Add for Mod<P>`) could not take them as extra parameters.
pub fn carried(cx: &Cx, fns: &[(Function, ast::Fn)]) -> HashMap<Struct, Vec<String>> {
    let mut out: HashMap<Struct, Vec<String>> = HashMap::new();
    let mut with_methods = std::collections::HashSet::new();
    for (_, f) in fns {
        let Some(ty) = f
            .syntax()
            .ancestors()
            .find_map(ast::Impl::cast)
            .and_then(|i| i.self_ty())
            .and_then(|t| cx.sema.resolve_type(&t))
        else {
            continue;
        };
        let Some(s) = local_struct(cx, &ty).filter(|s| s.kind(cx.db) != StructKind::Unit) else {
            continue;
        };
        if f.param_list().is_some_and(|l| l.self_param().is_some()) {
            with_methods.insert(s);
        }
        let Some(src) = s.source(cx.db) else { continue };
        let own = param_names(&src.value);
        let args = args_text(cx, &ty);
        for name in read_params(cx, &super::generics::type_params(f), f) {
            let Some(i) = args.iter().position(|a| *a == name) else {
                continue;
            };
            let kept = out.entry(s).or_default();
            if field_size(cx, &ty, &name).is_none() && !kept.contains(&own[i]) {
                kept.push(own[i].clone());
            }
        }
    }
    out.retain(|s, kept| with_methods.contains(s) && !kept.is_empty());
    for (s, kept) in &mut out {
        let order = s
            .source(cx.db)
            .map(|src| param_names(&src.value))
            .unwrap_or_default();
        kept.sort_by_key(|n| order.iter().position(|o| o == n));
    }
    out
}

// The fields `carried` gives a struct, with their Java types.
pub fn carried_fields(cx: &Cx, s: Struct, src: &ast::Struct) -> Vec<(String, Ty)> {
    let names = cx.carried.get(&s).cloned().unwrap_or_default();
    let consts = src.generic_param_list();
    names
        .into_iter()
        .filter_map(|n| {
            let ty = consts
                .as_ref()?
                .type_or_const_params()
                .find_map(|p| match p {
                    ast::TypeOrConstParam::Const(c) if c.name()?.text() == n => c.ty(),
                    _ => None,
                })?;
            Some((escape_keyword(&n), cx.type_ref(&ty)))
        })
        .collect()
}

// For `S<A, 3>`, what each carried parameter is there: `3`.
fn carried_texts(cx: &Cx, ty: &Type<'_>) -> Vec<String> {
    let ty = ty.strip_references();
    let Some(s) = local_struct(cx, &ty) else {
        return Vec::new();
    };
    let (Some(kept), Some(src)) = (cx.carried.get(&s), s.source(cx.db)) else {
        return Vec::new();
    };
    let own = param_names(&src.value);
    let args = args_text(cx, &ty);
    kept.iter()
        .filter_map(|k| args.get(own.iter().position(|o| o == k)?).cloned())
        .collect()
}

// The constructor arguments for the carried parameters of the struct `e` builds.
pub fn carried_args(cx: &mut Cx, e: &ast::Expr) -> Vec<Expr> {
    let Some(ty) = cx.sema.type_of_expr(e).map(|t| t.original) else {
        return Vec::new();
    };
    carried_texts(cx, &ty)
        .into_iter()
        .map(|t| match text_expr(cx, &t) {
            Some(v) => v,
            None => unknown(cx, e.syntax(), &t),
        })
        .collect()
}

// The array field of a local struct value that has the length `name`: `d.get(0).size()`.
fn field_size(cx: &Cx, ty: &Type<'_>, name: &str) -> Option<String> {
    let ty = ty.strip_references();
    let s = local_struct(cx, &ty)?;
    let src = s.source(cx.db)?.value;
    let args = args_text(cx, &ty);
    let own = param_names(&src);
    let kept = cx.carried.get(&s);
    let at = own.iter().zip(&args).filter(|(_, a)| *a == name);
    if let Some((own, _)) = at
        .clone()
        .find(|(o, _)| kept.is_some_and(|k| k.contains(o)))
    {
        return Some(escape_keyword(own));
    }
    let fields: Vec<(String, ast::Type)> = match src.field_list()? {
        ast::FieldList::RecordFieldList(l) => l
            .fields()
            .filter_map(|f| Some((escape_keyword(&f.name()?.text()), f.ty()?)))
            .collect(),
        ast::FieldList::TupleFieldList(l) => l
            .fields()
            .enumerate()
            .filter_map(|(i, f)| Some((format!("_{i}"), f.ty()?)))
            .collect(),
    };
    let mut at = at;
    at.find_map(|(own, _)| {
        fields
            .iter()
            .find_map(|(f, t)| Some(size_at(f.clone(), depth(t, own)?)))
    })
}

// Where `f` can read the length `name`, as Java text valid at its first line.
pub fn source(cx: &Cx, f: &ast::Fn, name: &str) -> Option<String> {
    let list = f.param_list()?;
    if list.self_param().is_some() {
        let imp = f.syntax().ancestors().find_map(ast::Impl::cast);
        if let Some(d) = imp.and_then(|i| i.self_ty()).and_then(|t| depth(&t, name)) {
            return Some(size_at("self".into(), d));
        }
        if let Some(sp) = cx.sema.to_def(f).and_then(|d| d.self_param(cx.db))
            && let Some(size) = field_size(cx, &sp.ty(cx.db), name)
        {
            return Some(format!("this.{size}"));
        }
    }
    list.params().find_map(|param| {
        let ast::Pat::IdentPat(ip) = param.pat()? else {
            return None;
        };
        let java = escape_keyword(&ip.name()?.text());
        if let Some(d) = depth(&param.ty()?, name) {
            return Some(size_at(java, d));
        }
        let ty = cx.sema.type_of_pat(&ast::Pat::IdentPat(ip))?.original;
        Some(format!("{java}.{}", field_size(cx, &ty, name)?))
    })
}

// Notes what `f` can read `N` off, before a local can shadow the array.
pub fn read(cx: &mut Cx, f: &ast::Fn) {
    for name in super::generics::type_params(f) {
        if let Some(java) = source(cx, f, &name) {
            cx.suppliers.insert((name, Need::Const), java);
        }
    }
}

// Which const parameters among `params` the body reads: `N`, a `[T; N]` built from its type, or a
// new struct that keeps `N`.
pub fn read_params(cx: &Cx, params: &[String], f: &ast::Fn) -> Vec<String> {
    let Some(body) = f.body() else {
        return Vec::new();
    };
    let mut found: Vec<String> = Vec::new();
    for n in cx.expanded_descendants(body.syntax()) {
        if let Some(e) = ast::Expr::cast(n.clone())
            && builds_struct(cx, &e)
            && let Some(t) = cx.sema.type_of_expr(&e)
        {
            found.extend(carried_texts(cx, &t.original));
        }
        let name = if let Some(c) = ast::CallExpr::cast(n.clone()) {
            array_len_text(cx, &ast::Expr::CallExpr(c))
        } else {
            ast::PathExpr::cast(n).and_then(|p| p.path()).and_then(|p| {
                match cx.sema.resolve_path(&p)? {
                    PathResolution::ConstParam(c) => Some(c.name(cx.db).as_str().to_string()),
                    _ => None,
                }
            })
        };
        found.extend(name);
    }
    params
        .iter()
        .filter(|p| found.contains(p))
        .cloned()
        .collect()
}

// `Mod { .. }` or `Mod(..)`.
fn builds_struct(cx: &Cx, e: &ast::Expr) -> bool {
    match e {
        ast::Expr::RecordExpr(_) => true,
        ast::Expr::CallExpr(c) => match c.expr() {
            Some(ast::Expr::PathExpr(p)) => matches!(
                p.path().and_then(|p| cx.sema.resolve_path(&p)),
                Some(PathResolution::Def(ModuleDef::Adt(_)) | PathResolution::SelfType(_))
            ),
            _ => false,
        },
        _ => false,
    }
}

// The `N` of `std::array::from_fn(..)` / `Default::default()` when that is a generic `[T; N]`.
fn array_len_text(cx: &Cx, e: &ast::Expr) -> Option<String> {
    let ast::Expr::CallExpr(c) = e else {
        return None;
    };
    let callee = c.expr()?.syntax().text().to_string();
    if !callee.contains("from_fn") && !callee.ends_with("default") {
        return None;
    }
    let len = len_text(cx, &cx.sema.type_of_expr(e)?.original)?;
    len.starts_with(|c: char| c.is_alphabetic()).then_some(len)
}

fn len_text(cx: &Cx, ty: &Type<'_>) -> Option<String> {
    let target = cx.module.krate(cx.db).to_display_target(cx.db);
    let text = ty.display(cx.db, target).to_string();
    let len = text
        .strip_prefix('[')?
        .strip_suffix(']')?
        .rsplit("; ")
        .next()?;
    Some(len.to_string())
}

// The length of a generic `[T; N]` that `e` builds.
pub fn array_len(cx: &Cx, e: &ast::Expr) -> Option<Expr> {
    value(cx, &array_len_text(cx, e)?)
}

// `N` inside the current function.
pub fn value(cx: &Cx, name: &str) -> Option<Expr> {
    let java = cx.suppliers.get(&(name.to_string(), Need::Const))?;
    Some(Expr::raw(java.clone()))
}

pub fn unknown(cx: &mut Cx, node: &SyntaxNode, name: &str) -> Expr {
    cx.unsupported(
        node,
        &format!("const generic `{name}` with no `[T; {name}]` or caller to take it from"),
    )
}

// What a call passes for a const parameter.
enum Arg {
    Text(String),
    Syntax(ast::GenericArg),
}

// The const parameter of the enclosing function a call hands on, if that is what it passes.
pub fn passed_param(cx: &Cx, node: &SyntaxNode, callee: Function, name: &str) -> Option<String> {
    match argument(cx, node, callee, name)? {
        Arg::Text(t) => Some(t),
        Arg::Syntax(a) => Some(a.syntax().text().to_string()),
    }
}

// The hidden argument for the callee's const parameter `name`.
pub fn argument_expr(cx: &mut Cx, node: &SyntaxNode, callee: Function, name: &str) -> Option<Expr> {
    match argument(cx, node, callee, name)? {
        Arg::Text(t) => text_expr(cx, &t),
        Arg::Syntax(a) => {
            let text = a.syntax().text().to_string();
            if let Some(e) = text_expr(cx, &text) {
                return Some(e);
            }
            if let ast::GenericArg::ConstArg(c) = &a
                && let Some(ast::Expr::BlockExpr(b)) = c.expr()
                && let Some(e) = b.stmt_list().and_then(|l| l.tail_expr())
            {
                let mut hoisted = Vec::new();
                let v = super::expr::lower_expr(cx, &e, &mut hoisted);
                return hoisted.is_empty().then_some(v);
            }
            let path = a.syntax().descendants().find_map(ast::Path::cast)?;
            match cx.sema.scope(node)?.speculative_resolve(&path)? {
                PathResolution::Def(d @ ModuleDef::Const(_))
                    if path.syntax().text() == text.trim_matches(['{', '}', ' ']) =>
                {
                    Some(super::items::lower_def_path(cx, &path, d))
                }
                _ => None,
            }
        }
    }
}

fn same_class(a: &Ty, b: &Ty) -> bool {
    matches!((a.strip_refs(), b.strip_refs()), (Ty::Adt { java: x, .. }, Ty::Adt { java: y, .. }) if x == y)
}

// `7.into()` calls `ModInt::from`: the hidden arguments it needs, by the type it makes.
pub fn into_args(cx: &mut Cx, m: &ast::MethodCallExpr, method: &str, target: &Ty) -> Vec<Expr> {
    let e = ast::Expr::MethodCallExpr(m.clone());
    let made = cx.sema.type_of_expr(&e).map(|t| t.original);
    let from = m.receiver().map(|r| cx.ty(&r));
    let (Some(made), Some(from)) = (made, from) else {
        return Vec::new();
    };
    // `try_into()` makes a `Result<Self, _>`.
    let ok = (method == "try_from")
        .then(|| made.type_arguments().next())
        .flatten();
    let made = ok.unwrap_or(made);
    let found = cx.supplier_fns.iter().find(|(f, _)| {
        f.name(cx.db).as_str() == method
            && f.assoc_fn_params(cx.db)
                .first()
                .is_some_and(|p| cx.convert(p.ty()).strip_refs() == from.strip_refs())
            && matches!(
                f.as_assoc_item(cx.db).map(|a| a.container(cx.db)),
                Some(AssocItemContainer::Impl(i))
                    if same_class(&cx.convert(&i.self_ty(cx.db)), target)
            )
    });
    let Some((f, needs)) = found.map(|(f, n)| (*f, n.clone())) else {
        return Vec::new();
    };
    let Some(AssocItemContainer::Impl(imp)) = f.as_assoc_item(cx.db).map(|a| a.container(cx.db))
    else {
        return Vec::new();
    };
    let own = imp.self_ty(cx.db);
    needs
        .into_iter()
        .map(|(name, need)| {
            let text = (need == Need::Const)
                .then(|| unify(cx, &own, &made, &name))
                .flatten();
            match text.and_then(|t| text_expr(cx, &t)) {
                Some(v) => v,
                None => cx.unsupported(
                    m.syntax(),
                    "`into()` of a generic type that needs its parameter",
                ),
            }
        })
        .collect()
}

fn text_expr(cx: &Cx, text: &str) -> Option<Expr> {
    if let Ok(n) = text.parse::<i64>() {
        let long = i32::try_from(n).is_err();
        return Some(Expr::raw(if long {
            format!("{n}L")
        } else {
            n.to_string()
        }));
    }
    if matches!(text, "true" | "false") || text.starts_with('\'') && text.ends_with('\'') {
        return Some(Expr::raw(text));
    }
    value(cx, text)
}

fn argument<'db>(cx: &Cx<'_, 'db>, node: &SyntaxNode, callee: Function, name: &str) -> Option<Arg> {
    let own = callee.source(cx.db)?.value;
    // The function's own `<const N: usize>`: a turbofish names it.
    let position = own.generic_param_list().and_then(|l| {
        l.type_or_const_params()
            .position(|p| p.name().is_some_and(|n| n.text() == name))
    });
    let call = ast::CallExpr::cast(node.clone());
    let path = call.as_ref().and_then(|c| match c.expr()? {
        ast::Expr::PathExpr(p) => p.path(),
        _ => None,
    });
    let method = ast::MethodCallExpr::cast(node.clone());
    if let Some(i) = position {
        let list = match (&path, &method) {
            (Some(p), _) => p.segment().and_then(|s| s.generic_arg_list()),
            (_, Some(m)) => m.generic_arg_list(),
            _ => None,
        };
        if let Some(a) = list.and_then(|l| nth_arg(&l, i)) {
            return Some(Arg::Syntax(a));
        }
    }
    // Otherwise the types at the call say it: `Matrix<R, C>` against `Matrix<2, 3>`.
    let mut pairs: Vec<(Type<'db>, Type<'db>)> = Vec::new();
    let mut actuals: Vec<ast::Expr> = Vec::new();
    if let Some(m) = &method {
        actuals.extend(m.receiver());
        actuals.extend(m.arg_list().into_iter().flat_map(|l| l.args()));
        pairs.push((
            callee.ret_type(cx.db),
            cx.sema.type_of_expr(&m.clone().into())?.original,
        ));
    } else if let Some(c) = &call {
        actuals.extend(c.arg_list().into_iter().flat_map(|l| l.args()));
        pairs.push((
            callee.ret_type(cx.db),
            cx.sema.type_of_expr(&c.clone().into())?.original,
        ));
    }
    for (p, a) in callee.assoc_fn_params(cx.db).iter().zip(&actuals) {
        if let Some(t) = cx.sema.type_of_expr(a) {
            pairs.push((p.ty().clone(), t.original));
        }
    }
    if let Some(t) = pairs.iter().find_map(|(p, a)| unify(cx, p, a, name)) {
        return Some(Arg::Text(t));
    }
    // `Ring::<i32, 3>::describe()`: nothing but the qualifier names it.
    let AssocItemContainer::Impl(imp) = callee.as_assoc_item(cx.db)?.container(cx.db) else {
        return None;
    };
    let pattern = args_text(cx, &imp.self_ty(cx.db));
    let i = pattern.iter().position(|a| a == name)?;
    let qualifier = path?.qualifier()?;
    match cx.sema.resolve_path(&qualifier)? {
        PathResolution::SelfType(own) => args_text(cx, &own.self_ty(cx.db))
            .into_iter()
            .nth(i)
            .map(Arg::Text),
        PathResolution::Def(ModuleDef::TypeAlias(t)) => args_text(cx, &t.ty(cx.db))
            .into_iter()
            .nth(i)
            .map(Arg::Text),
        _ => nth_arg(&qualifier.segment()?.generic_arg_list()?, i).map(Arg::Syntax),
    }
}

fn nth_arg(list: &ast::GenericArgList, i: usize) -> Option<ast::GenericArg> {
    list.generic_args()
        .filter(|a| {
            matches!(
                a,
                ast::GenericArg::TypeArg(_) | ast::GenericArg::ConstArg(_)
            )
        })
        .nth(i)
        .filter(|a| a.syntax().text() != "_")
}

fn unify<'db>(
    cx: &Cx<'_, 'db>,
    pattern: &Type<'db>,
    actual: &Type<'db>,
    name: &str,
) -> Option<String> {
    let (p, a) = (pattern.strip_references(), actual.strip_references());
    if p.is_array() && a.is_array() {
        return match (len_text(cx, &p), len_text(cx, &a)) {
            (Some(x), Some(y)) if x == name && y != "_" => Some(y),
            _ => unify(
                cx,
                &super::copies::element(cx, &p)?,
                &super::copies::element(cx, &a)?,
                name,
            ),
        };
    }
    if p.as_adt().is_none() || p.as_adt() != a.as_adt() {
        return None;
    }
    let texts = args_text(cx, &p).into_iter().zip(args_text(cx, &a));
    for (x, y) in texts {
        if x == name && y != "_" {
            return Some(y);
        }
    }
    p.type_arguments()
        .zip(a.type_arguments())
        .find_map(|(x, y)| unify(cx, &x, &y, name))
}

// `boolean` for `<const LOUD: bool>`.
pub fn param_type(cx: &Cx, f: &ast::Fn, name: &str) -> String {
    let imp = f.syntax().ancestors().find_map(ast::Impl::cast);
    f.generic_param_list()
        .into_iter()
        .chain(imp.and_then(|i| i.generic_param_list()))
        .flat_map(|l| l.type_or_const_params())
        .find_map(|p| match p {
            ast::TypeOrConstParam::Const(c) if c.name()?.text() == name => {
                Some(cx.type_ref(&c.ty()?).java())
            }
            _ => None,
        })
        .unwrap_or_else(|| "int".into())
}
