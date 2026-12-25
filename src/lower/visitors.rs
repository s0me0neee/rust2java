// `fn update<F: FnOnce(&mut V)>(&mut self, key: K, f: F)`: when a caller's closure writes a number
// or the like through that `&mut V`, the function's closures take a `MutRef<V>` everywhere.

use ra_ap_hir::{AsAssocItem, AssocItem, AssocItemContainer, Function, Impl};
use ra_ap_syntax::{AstNode, ast};

use super::{Cx, strip_parens};
use crate::ty::Ty;

fn is_generic_mut(ty: &Ty) -> bool {
    matches!(ty, Ty::Ref { mutable: true, inner } if matches!(**inner, Ty::Param(_)))
}

fn hands_out(cx: &Cx, f: Function) -> bool {
    cx.known.visit_fns.contains(&f)
}

// `ty`, a parameter type of `f`, as Java declares it.
pub fn param_ty(cx: &Cx, f: Option<Function>, ty: &Ty) -> Ty {
    let handed = |t: &Ty| match t {
        t if is_generic_mut(t) => Ty::MutRef(Box::new(t.strip_refs().clone())),
        t => t.clone(),
    };
    match ty.strip_refs() {
        Ty::Fn { params, ret } if f.is_some_and(|f| hands_out(cx, f)) => Ty::Fn {
            params: params.iter().map(handed).collect(),
            ret: ret.clone(),
        },
        _ => ty.clone(),
    }
}

pub fn target(cx: &Cx, a: &ast::Expr) -> Option<(Function, Ty)> {
    parameter(cx, a).map(|(f, t)| (f, cx.convert(&t)))
}

// The crate function argument `a` goes to and the declared type of its parameter.
pub fn parameter<'db>(cx: &Cx<'_, 'db>, a: &ast::Expr) -> Option<(Function, ra_ap_hir::Type<'db>)> {
    // `each(&mut |x| ..)`
    let mut node = a.syntax().clone();
    while let Some(p) = node
        .parent()
        .filter(|p| ast::RefExpr::can_cast(p.kind()) || ast::ParenExpr::can_cast(p.kind()))
    {
        node = p;
    }
    let args = node.parent().and_then(ast::ArgList::cast)?;
    let at = args.args().position(|x| *x.syntax() == node)?;
    let (f, params) = match ast::Expr::cast(args.syntax().parent()?)? {
        ast::Expr::MethodCallExpr(m) => {
            let f = cx.sema.resolve_method_call(&m)?;
            (f, f.params_without_self(cx.db))
        }
        ast::Expr::CallExpr(c) => {
            let ast::Expr::PathExpr(p) = c.expr()? else {
                return None;
            };
            let ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::Function(f)) =
                cx.sema.resolve_path(&p.path()?)?
            else {
                return None;
            };
            (f, f.assoc_fn_params(cx.db))
        }
        _ => return None,
    };
    let local = f.module(cx.db).krate(cx.db).origin(cx.db).is_local();
    local.then(|| Some((f, params.get(at)?.ty().clone())))?
}

fn takes_generic_mut(ty: &Ty) -> bool {
    matches!(ty.strip_refs(), Ty::Fn { params, .. } if params.iter().any(is_generic_mut))
}

// A trait's method and all its impls share one Java signature.
fn learn(cx: &Cx, f: Function) {
    let mut all = vec![f];
    let tr = match f.as_assoc_item(cx.db).map(|a| a.container(cx.db)) {
        Some(AssocItemContainer::Impl(i)) => i.trait_(cx.db),
        Some(AssocItemContainer::Trait(t)) => Some(t),
        None => None,
    };
    if let Some(tr) = tr {
        let named = |i: AssocItem| match i {
            AssocItem::Function(g) if g.name(cx.db) == f.name(cx.db) => Some(g),
            _ => None,
        };
        all.extend(tr.items(cx.db).into_iter().filter_map(named));
        let impls = Impl::all_for_trait(cx.db, tr).into_iter();
        all.extend(impls.flat_map(|i| i.items(cx.db)).filter_map(named));
    }
    let mut learned = cx.learned.borrow_mut();
    for f in all {
        if !learned.visit_fns.contains(&f) {
            learned.visit_fns.push(f);
        }
        // Its own `&mut T`s need their places to hand on.
        if !learned.slot_fns.contains(&f) {
            learned.slot_fns.push(f);
        }
    }
}

// Whether parameter `at` of a closure argument is a `MutRef`.
pub fn is_handed(cx: &Cx, closure: &ast::ClosureExpr, at: usize) -> bool {
    match target(cx, &ast::Expr::ClosureExpr(closure.clone())) {
        Some((f, ty)) => match ty.strip_refs() {
            Ty::Fn { params, .. } => params.get(at).is_some_and(is_generic_mut) && hands_out(cx, f),
            _ => false,
        },
        None => false,
    }
}

// Called for each closure parameter that is a `&mut` to something Java can't share.
pub fn note_closure(cx: &Cx, closure: &ast::ClosureExpr, at: usize, ip: &ast::IdentPat) {
    if let Some((f, ty)) = target(cx, &ast::Expr::ClosureExpr(closure.clone()))
        && let Ty::Fn { params, .. } = ty.strip_refs()
        && params.get(at).is_some_and(is_generic_mut)
        && super::stmt::written_through(cx, ip)
    {
        learn(cx, f);
    }
}

// `go(&mut self.root, f)` inside such a function: `go` hands its closure the same thing.
pub fn note_passed(cx: &Cx, a: &ast::Expr) {
    if cx.fn_def.is_some_and(|f| hands_out(cx, f))
        && takes_generic_mut(&cx.ty(a))
        && let Some((f, ty)) = target(cx, a)
        && takes_generic_mut(&ty)
    {
        learn(cx, f);
    }
}

// `f(&key, &mut node.value)` inside such a function: the place itself is handed over.
pub fn hands(cx: &Cx, a: &ast::Expr) -> bool {
    let inner = || {
        let args = a.syntax().parent().and_then(ast::ArgList::cast)?;
        let at = args.args().position(|x| x.syntax() == a.syntax())?;
        let callee = ast::CallExpr::cast(args.syntax().parent()?)?.expr()?;
        let callee = strip_parens(&callee);
        cx.local_of_path(&callee)?;
        match cx.ty(&callee).strip_refs() {
            Ty::Fn { params, .. } => Some(is_generic_mut(params.get(at)?)),
            _ => None,
        }
    };
    cx.fn_def.is_some_and(|f| hands_out(cx, f)) && inner() == Some(true)
}
