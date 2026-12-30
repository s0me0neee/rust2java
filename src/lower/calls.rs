// Function, associated-function, constructor and method calls. Std calls are routed to std_map/iter.

use ra_ap_hir::{AsAssocItem, AssocItemContainer, Function, ModuleDef, PathResolution};
use ra_ap_syntax::{AstNode, ast, ast::HasArgList};

use super::{Cx, escape_keyword, expr, items, iter, std_map};
use crate::frontend::module_class_from;
use crate::jir::{Expr, Stmt};
use crate::ty::{Ty, fn_call_method};

pub fn callee(cx: &Cx, c: &ast::CallExpr) -> Option<Function> {
    let Some(ast::Expr::PathExpr(p)) = c.expr() else {
        return None;
    };
    match cx.sema.resolve_path(&p.path()?)? {
        PathResolution::Def(ModuleDef::Function(f)) => Some(f),
        _ => None,
    }
}

pub fn is_local_fn(cx: &Cx, f: Function) -> bool {
    f.module(cx.db).krate(cx.db).origin(cx.db).is_local()
}

// Stable key for a std function, e.g. `Vec::new`, `process::exit`, `Default::default`.
pub fn std_fn_key(cx: &Cx, f: Function) -> String {
    let db = cx.db;
    let name = f.name(db).as_str().to_string();
    if let Some(assoc) = f.as_assoc_item(db) {
        match assoc.container(db) {
            AssocItemContainer::Impl(imp) => {
                let self_ty = imp.self_ty(db);
                let owner = if let Some(adt) = self_ty.as_adt() {
                    match adt.name(db).as_str() {
                        // Both are an `ArrayDeque`, and their methods share names.
                        "LinkedList" => "VecDeque".into(),
                        n => n.to_string(),
                    }
                } else if let Some(b) = self_ty.as_builtin() {
                    b.name().as_str().to_string()
                } else if self_ty.is_str() || self_ty.strip_references().is_str() {
                    "str".into()
                } else if self_ty.as_slice().is_some()
                    || self_ty.strip_references().as_slice().is_some()
                {
                    "slice".into()
                } else {
                    "?".into()
                };
                return format!("{owner}::{name}");
            }
            AssocItemContainer::Trait(t) => return format!("{}::{name}", t.name(db).as_str()),
        }
    }
    let module = f.module(db);
    match module.name(db) {
        Some(m) => format!("{}::{name}", m.as_str()),
        None => name,
    }
}

pub fn lower_call(cx: &mut Cx, c: &ast::CallExpr, out: &mut Vec<Stmt>) -> Expr {
    let Some(callee) = c.expr() else {
        return cx.unsupported(c.syntax(), "call without callee");
    };
    if let Some(e) = super::pads::lower_write(cx, &ast::Expr::CallExpr(c.clone()), out) {
        return e;
    }
    if let ast::Expr::PathExpr(pe) = &callee
        && let Some(path) = pe.path()
    {
        match cx.sema.resolve_path(&path) {
            Some(PathResolution::Def(ModuleDef::Function(f))) => {
                let call = lower_fn_call(cx, c, f, &path, out);
                // `bump(&mut x)` where `bump` returns the new value: `x = bump(x)`.
                if let Some(place) = super::mutret::call_place(cx, c) {
                    let place = expr::lower_expr(cx, &place, out);
                    return Expr::Assign(Box::new(place), "=", Box::new(call));
                }
                return call;
            }
            Some(PathResolution::Def(ModuleDef::Adt(_)))
            | Some(PathResolution::SelfType(_))
            | Some(PathResolution::Def(ModuleDef::EnumVariant(_))) => {
                let args = expr::call_args(cx, c, out);
                return items::lower_ctor_call(cx, c, &path, args, out);
            }
            _ => {}
        }
    }
    // Calling a closure / fn value.
    let fty = cx.ty(&callee);
    let f = expr::lower_expr(cx, &callee, out);
    let args = expr::call_args(cx, c, out);
    match fty.strip_refs() {
        Ty::Fn { params, ret } => {
            let m = fn_call_method(params.len(), ret.is_unit());
            Expr::call(f, m, args)
        }
        _ => {
            // Fall back on rust-analyzer's callable info (e.g. `impl Fn` params).
            let ret_unit = cx.ty(&ast::Expr::CallExpr(c.clone())).is_unit();
            Expr::call(f, fn_call_method(args.len(), ret_unit), args)
        }
    }
}

// `compose(f, g)(4)` / `make(|x| ..).run()`: the call is itself called or a receiver.
pub(super) fn is_chained(c: &ast::CallExpr) -> bool {
    let mut node = c.syntax().clone();
    while let Some(p) = node.parent().filter(|p| ast::ParenExpr::can_cast(p.kind())) {
        node = p;
    }
    let Some(parent) = node.parent() else {
        return false;
    };
    ast::CallExpr::cast(parent.clone())
        .and_then(|p| p.expr())
        .is_some_and(|e| e.syntax() == &node)
        || ast::MethodCallExpr::cast(parent)
            .and_then(|m| m.receiver())
            .is_some_and(|r| r.syntax() == &node)
}

// A chained call has no target type, so javac needs the lambda's parameter types spelled out.
fn type_lambdas(args: &mut [Expr], tys: &[Ty]) {
    for (arg, ty) in args.iter_mut().zip(tys) {
        if let (Expr::Lambda { params, .. }, Ty::Fn { params: want, .. }) = (arg, ty.strip_refs())
            && params.len() == want.len()
            && want
                .iter()
                .all(|t| t.is_nameable() && !matches!(t, Ty::Param(_)))
        {
            for (p, t) in params.iter_mut().zip(want) {
                *p = format!("{} {p}", t.boxed());
            }
        }
    }
}

fn lower_fn_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    f: Function,
    path: &ast::Path,
    out: &mut Vec<Stmt>,
) -> Expr {
    if !is_local_fn(cx, f) {
        let key = std_fn_key(cx, f);
        if let Some(krate) = external_crate(cx, f) {
            return cx.unsupported(
                c.syntax(),
                &format!("`{key}` from external crate `{krate}`"),
            );
        }
        let call = ast::Expr::CallExpr(c.clone());
        return super::eval_order::keep(cx, &call, out, |cx, out| {
            std_map::lower_std_fn_call(cx, c, &key, out)
        });
    }
    let db = cx.db;
    super::bounds::note_call(cx, &ast::Expr::CallExpr(c.clone()));
    let name = items::method_java_name(cx, f);
    // Argument types first: a supplier argument depends on what the call instantiates them to.
    let arg_tys: Vec<Ty> = c
        .arg_list()
        .map(|a| a.args().map(|x| cx.ty(&x)).collect())
        .unwrap_or_default();
    let mut args = expr::call_args(cx, c, out);
    let ret = cx.ty(&ast::Expr::CallExpr(c.clone()));
    if is_chained(c) {
        type_lambdas(&mut args, &arg_tys);
    }
    args.extend(super::generics::supplier_args(
        cx,
        f,
        &arg_tys,
        &ret,
        c.syntax(),
    ));
    if let Some(assoc) = f.as_assoc_item(db) {
        if let AssocItemContainer::Impl(imp) = assoc.container(db)
            && let Some(e) = items::lower_foreign_static_call(cx, imp, &name, args.clone())
        {
            return e;
        }
        if f.self_param(db).is_some() {
            // UFCS `Type::method(x, ...)` -> `x.method(...)`.
            if args.is_empty() {
                return cx.unsupported(c.syntax(), "method call without receiver");
            }
            if super::slots::takes_cell(cx, f) {
                let owner = items::static_owner(cx, f);
                let call = Expr::static_call(format!("{owner}.{name}"), args);
                return items::unbox_call(cx, f, &ret, call);
            }
            if super::open::loses_self(cx, f) {
                return cx.unsupported(c.syntax(), super::open::LOST_SELF);
            }
            if let Some(owner) = super::open::ufcs_owner(cx, c, f) {
                return Expr::static_call(format!("{owner}.{name}"), args);
            }
            let recv = args.remove(0);
            return items::unbox_call(cx, f, &ret, Expr::call(recv, name, args));
        }
        return match assoc.container(db) {
            AssocItemContainer::Impl(imp) => {
                let owner = items::impl_owner_java(cx, imp);
                // `Pipeline::new().stage(..)`: a chained receiver has no target type to infer
                // the type arguments from.
                let chained = c
                    .syntax()
                    .parent()
                    .and_then(ast::MethodCallExpr::cast)
                    .and_then(|m| m.receiver())
                    .is_some_and(|r| r.syntax() == c.syntax());
                // A witness argument is an `Object`: it no longer tells javac the type arguments.
                let witnessed =
                    cx.supplier_fns.get(&f).is_some_and(|n| {
                        n.iter().any(|(_, k)| *k == super::generics::Need::Witness)
                    }) && cx.sema.source(f).is_some_and(|s| {
                        ast::HasGenericParams::generic_param_list(&s.value).is_none()
                    });
                let name = match cx.ty(&ast::Expr::CallExpr(c.clone())) {
                    Ty::Adt { args: targs, .. }
                        if (chained && args.is_empty() || witnessed)
                            && !targs.is_empty()
                            && targs.iter().all(Ty::is_nameable) =>
                    {
                        let targs: Vec<String> = targs.iter().map(Ty::boxed).collect();
                        format!("<{}>{name}", targs.join(", "))
                    }
                    _ => name,
                };
                Expr::call(Expr::raw(owner), name, args)
            }
            AssocItemContainer::Trait(_) => {
                if let Some(e) = items::lower_trait_static_call(cx, path, f, args.clone()) {
                    return e;
                }
                if let Some((fv, Ty::Fn { params, ret })) =
                    super::generics::static_supplier(cx, path)
                {
                    return Expr::call(fv, fn_call_method(params.len(), ret.is_unit()), args);
                }
                let qualifier = path
                    .qualifier()
                    .map(|q| q.syntax().text().to_string())
                    .unwrap_or_default();
                cx.unsupported(
                    c.syntax(),
                    &format!("trait static call `{qualifier}::{name}`"),
                )
            }
        };
    }
    // Block-local items live in the enclosing class.
    let module = f.module(db).nearest_non_block_module(db);
    let call = if module == cx.module {
        Expr::static_call(name, args)
    } else {
        Expr::call(
            Expr::raw(module_class_from(db, cx.module, module)),
            name,
            args,
        )
    };
    items::unbox_call(cx, f, &ret, call)
}

pub fn lower_method_call(cx: &mut Cx, m: &ast::MethodCallExpr, out: &mut Vec<Stmt>) -> Expr {
    let Some(recv_ast) = m.receiver() else {
        return cx.unsupported(m.syntax(), "method call");
    };
    if let Some(e) = super::pads::lower_write(cx, &ast::Expr::MethodCallExpr(m.clone()), out) {
        return e;
    }
    let writes = cx
        .sema
        .type_of_expr(&recv_ast)
        .is_some_and(|t| t.adjusted().is_mutable_reference());
    let held = if writes {
        super::slots::hold_call(cx, &recv_ast, out)
    } else {
        Vec::new()
    };
    super::bounds::note_call(cx, &ast::Expr::MethodCallExpr(m.clone()));
    let e = lower_call_on(cx, m, recv_ast, out);
    super::slots::release(cx, held);
    e
}

// `s.step(n)` where `step` takes its `self` in an array: `St.step(s, n)`.
fn lower_cell_call(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    f: Function,
    recv: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    let mut args = vec![super::slots::receiver(cx, f, recv, out)];
    let mut tys = vec![cx.ty(recv)];
    args.extend(expr::call_args(cx, m, out));
    tys.extend(
        m.arg_list()
            .map(|a| a.args().map(|x| cx.ty(&x)).collect::<Vec<_>>())
            .unwrap_or_default(),
    );
    let ret = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
    args.extend(super::generics::supplier_args(
        cx,
        f,
        &tys,
        &ret,
        m.syntax(),
    ));
    let owner = items::static_owner(cx, f);
    let name = items::method_java_name(cx, f);
    let call = Expr::static_call(format!("{owner}.{name}"), args);
    items::unbox_call(cx, f, &ret, call)
}

fn lower_call_on(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ast: ast::Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    let name = m
        .name_ref()
        .map(|n| n.text().to_string())
        .unwrap_or_default();
    // Simple mode: `v.binary_search(&x).is_ok()` reads the position, with no Result.
    if let Some(e) = super::std_map::coll::lower_search_method(cx, m, out) {
        return e;
    }
    let target = cx.sema.resolve_method_call(m);
    if let Some(f) = target
        && (!is_local_fn(cx, f) || is_derived(cx, f))
        && let Some(e) = expr::lower_cmp_method(cx, m, f, out)
    {
        return e;
    }
    if let Some(f) = target
        && is_local_fn(cx, f)
    {
        if name == "clone"
            && is_derived(cx, f)
            && let Some(e) = super::copies::method(cx, m, out)
        {
            return e;
        }
        if super::slots::takes_cell(cx, f) {
            return lower_cell_call(cx, m, f, &recv_ast, out);
        }
        if let Some(e) = super::open::method_call(cx, m, f, out) {
            return e;
        }
        if let Some(e) = items::lower_foreign_impl_call(cx, m, f, out) {
            return e;
        }
        if let Some(e) = items::lower_derive_method_call(cx, m, f, out) {
            return e;
        }
        let recv_ty = cx.ty(&recv_ast);
        let recv = expr::lower_expr(cx, &recv_ast, out);
        let mut args = expr::call_args(cx, m, out);
        // A `Some`-style method needing a `Supplier<T>`: the receiver comes first, as for `self`.
        if !cx.supplier_fns.get(&f).is_none_or(|n| n.is_empty()) {
            let mut tys = vec![recv_ty];
            tys.extend(
                m.arg_list()
                    .map(|a| a.args().map(|x| cx.ty(&x)).collect::<Vec<_>>())
                    .unwrap_or_default(),
            );
            let ret = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
            args.extend(super::generics::supplier_args(
                cx,
                f,
                &tys,
                &ret,
                m.syntax(),
            ));
        }
        // Derived comparison impls have no Rust-named method in Java: derives emit compareTo/equals.
        if is_derived(cx, f) {
            match name.as_str() {
                "cmp" => return Expr::call(recv, "compareTo", args),
                "partial_cmp" => {
                    let cmp = Expr::call(recv, "compareTo", args);
                    return Expr::call(Expr::raw("Optional"), "of", vec![cmp]);
                }
                "eq" => return Expr::call(recv, "equals", args),
                "ne" => return Expr::Unary("!", Box::new(Expr::call(recv, "equals", args))),
                _ => {}
            }
        }
        let java = match cx.sema.resolve_method_call(m) {
            Some(func) => items::method_java_name(cx, func),
            None => escape_keyword(&name),
        };
        let call_ty = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
        return items::unbox_call(cx, f, &call_ty, Expr::call(recv, java, args));
    }
    // A field holding a closure, called as `(self.f)(x)`, is a CallExpr; here it's a real method.
    let recv_ty = cx.ty(&recv_ast);
    let key = target
        .map(|f| std_fn_key(cx, f))
        .unwrap_or_else(|| format!("?::{name}"));
    if let Some(krate) = target.and_then(|f| external_crate(cx, f)) {
        return cx.unsupported(
            m.syntax(),
            &format!("`{key}` from external crate `{krate}`"),
        );
    }
    let call = ast::Expr::MethodCallExpr(m.clone());
    super::eval_order::keep(cx, &call, out, |cx, out| {
        let chained = std_map::attempt(cx, out, |cx, out| {
            iter::lower_iter_method(cx, m, &recv_ty, &key, out)
        });
        chained.unwrap_or_else(|| std_map::lower_std_method(cx, m, &recv_ty, &key, out))
    })
}

// `R2J_STD_CALLS=<file>` appends the key of every std function a file names, for coverage reports.
pub fn dump_std_calls(cx: &Cx, root: &ra_ap_syntax::SyntaxNode) {
    let Some(path) = std::env::var_os("R2J_STD_CALLS") else {
        return;
    };
    let mut keys = Vec::new();
    // Macro arguments count (`println!("{}", x.abs())`), the macro's own body doesn't (`vec!`'s `into_vec`).
    let mut nodes = Vec::new();
    let mut roots = vec![(root.clone(), false)];
    while let Some((r, expanded)) = roots.pop() {
        for n in r.descendants() {
            if let Some(mc) = ast::MacroCall::cast(n.clone())
                && let Some(exp) = cx.sema.expand_macro_call(&mc)
            {
                roots.push((exp.value, true));
            } else if !expanded || cx.sema.original_range_opt(&n).is_some() {
                nodes.push(n);
            }
        }
    }
    for n in nodes {
        let f = if let Some(m) = ast::MethodCallExpr::cast(n.clone()) {
            cx.sema.resolve_method_call(&m)
        } else if let Some(p) = ast::PathExpr::cast(n) {
            match p.path().and_then(|p| cx.sema.resolve_path(&p)) {
                Some(PathResolution::Def(ModuleDef::Function(f))) => Some(f),
                _ => None,
            }
        } else {
            None
        };
        let Some(f) = f.filter(|&f| !is_local_fn(cx, f)) else {
            continue;
        };
        let mut key = std_fn_key(cx, f);
        let name = f.name(cx.db).as_str().to_string();
        if let Some(AssocItemContainer::Impl(imp)) =
            f.as_assoc_item(cx.db).map(|a| a.container(cx.db))
        {
            // A trait impl counts for the trait: `Chars::next` is `Iterator::next`.
            if let Some(tr) = imp.trait_(cx.db) {
                key = format!("{}::{name}", tr.name(cx.db).as_str());
            } else if key.starts_with("?::") {
                // `impl<T, const N: usize> [T; N]` has no known length for `as_array`.
                use ra_ap_hir::HirDisplay;
                let target = cx.module.krate(cx.db).to_display_target(cx.db);
                let shown = imp.self_ty(cx.db).display(cx.db, target).to_string();
                if shown.starts_with('[') && shown.contains(';') {
                    key = format!("array::{name}");
                }
            }
        }
        // Free functions by their public top module: `iter::once`, not `sources::once::once`.
        if f.as_assoc_item(cx.db).is_none()
            && let Some(top) = f.module(cx.db).path_to_root(cx.db).iter().rev().nth(1)
            && let Some(m) = top.name(cx.db)
        {
            key = format!("{}::{}", m.as_str(), f.name(cx.db).as_str());
        }
        keys.push(key + "\n");
    }
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = file.write_all(keys.concat().as_bytes());
    }
}

// The dependency a non-std function comes from (std, core and alloc are `Lang` crates).
fn external_crate(cx: &Cx, f: Function) -> Option<String> {
    let krate = f.module(cx.db).krate(cx.db);
    krate.origin(cx.db).is_lib().then(|| {
        krate
            .display_name(cx.db)
            .map(|n| n.to_string())
            .unwrap_or_default()
    })
}

// Built-in derive methods have a range (the derive attribute) but no `fn` syntax node.
fn is_derived(cx: &Cx, f: Function) -> bool {
    use ra_ap_hir::HasSource;
    f.source_with_range(cx.db)
        .is_some_and(|src| src.value.1.is_none())
}

// `*x`: references are transparent in Java; `&mut` cells (one-element arrays) read `[0]`.
pub fn deref_place(cx: &mut Cx, inner: &ast::Expr, v: Expr) -> Expr {
    if super::items::is_cell(cx, inner)
        || cx.handle_path(inner).is_some()
        || (std_map::ptr::is_array(cx, inner).is_some() && std_map::ptr::is_handle(cx, inner))
    {
        return Expr::raw(format!("{}[0]", crate::emit::render_expr(&v)));
    }
    v
}
