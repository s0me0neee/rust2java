// `&mut` to a value Java can't share (a number, String, Optional, tuple, changed enum); DESIGN §8.

use ra_ap_hir::{
    AsAssocItem, AssocItemContainer, Field, Function, Local, ModuleDef, PathResolution,
};
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasArgList};

use super::stmt::{self, Dest};
use super::{Cx, ElemAliasKind, expr, is_mut_ref_cell_ty, items, strip_parens};
use crate::emit::render_expr as render;
use crate::jir::{Expr, LambdaBody, Stmt, StmtKind};
use crate::ty::Ty;

type Alias = (String, String, ElemAliasKind);

// --- types ------------------------------------------------------------------------------------

// `&mut i32`, `&mut Option<T>`, `&&mut String`.
pub fn is_ref(cx: &Cx, ty: &Ty) -> bool {
    is_ref_or(ty, cx.generic_slots.get())
}

fn is_generic_ref(ty: &Ty) -> bool {
    matches!(ty, Ty::Ref { mutable: true, .. }) && is_ref_or(ty, true) && !is_ref_or(ty, false)
}

// `generic`: `&mut T` counts too.
fn is_ref_or(ty: &Ty, generic: bool) -> bool {
    match ty {
        Ty::Ref { mutable: true, .. } => {
            is_mut_ref_cell_ty(ty) || generic && matches!(ty.strip_refs(), Ty::Param(_))
        }
        Ty::Ref { inner, .. } => is_ref_or(inner, generic),
        _ => false,
    }
}

// Whether a `&mut` like that is inside `ty` or is `ty` itself.
fn mentions(cx: &Cx, ty: &Ty) -> bool {
    mentions_or(ty, cx.generic_slots.get())
}

fn mentions_or(ty: &Ty, generic: bool) -> bool {
    match ty {
        t if is_ref_or(t, generic) => true,
        Ty::Ref { inner: t, .. }
        | Ty::Vec(t)
        | Ty::Deque(t)
        | Ty::Option(t)
        | Ty::Iter(t)
        | Ty::Map { v: t, .. } => mentions_or(t, generic),
        Ty::Result(a, b) => mentions_or(a, generic) || mentions_or(b, generic),
        Ty::Tuple(ts) => ts.iter().any(|t| mentions_or(t, generic)),
        _ => false,
    }
}

pub fn in_container(cx: &Cx, ty: &Ty) -> bool {
    !is_ref(cx, ty) && mentions(cx, ty)
}

// `ty` with each such `&mut` as the `MutRef` Java keeps there.
pub fn stored(cx: &Cx, ty: &Ty) -> Ty {
    let go = |t: &Ty| Box::new(stored(cx, t));
    match ty {
        t if is_ref(cx, t) => Ty::MutRef(Box::new(t.strip_refs().clone())),
        Ty::Ref { mutable, inner } => Ty::Ref {
            mutable: *mutable,
            inner: go(inner),
        },
        Ty::Vec(t) => Ty::Vec(go(t)),
        Ty::Deque(t) => Ty::Deque(go(t)),
        Ty::Option(t) => Ty::Option(go(t)),
        Ty::Iter(t) => Ty::Iter(go(t)),
        Ty::Map { ordered, k, v } => Ty::Map {
            ordered: *ordered,
            k: k.clone(),
            v: go(v),
        },
        Ty::Result(a, b) => Ty::Result(go(a), go(b)),
        Ty::Tuple(ts) => Ty::Tuple(ts.iter().map(|t| stored(cx, t)).collect()),
        t => t.clone(),
    }
}

// The Java type of a field or return value declared as `ty`. A `Stream` of `&mut` stays values.
pub fn declared(cx: &Cx, ty: &Ty) -> Ty {
    if keeps(cx, ty) {
        stored(cx, ty)
    } else {
        ty.clone()
    }
}

fn keeps(cx: &Cx, ty: &Ty) -> bool {
    mentions(cx, ty) && !matches!(ty, Ty::Iter(_))
}

// --- which expressions and bindings are `MutRef`s -------------------------------------------------

fn field_keeps(cx: &Cx, f: Field) -> bool {
    f.parent_def(cx.db)
        .module(cx.db)
        .krate(cx.db)
        .origin(cx.db)
        .is_local()
        && keeps(cx, &cx.field_ty(f))
}

fn is_local_fn(cx: &Cx, f: Function) -> bool {
    f.module(cx.db).krate(cx.db).origin(cx.db).is_local()
}

// Whether `f` returns a `MutRef`. std's traits (`IndexMut`, `Iterator`) keep their own lowering.
pub fn returns(cx: &Cx, f: Function) -> bool {
    let std_trait = match f.as_assoc_item(cx.db).map(|a| a.container(cx.db)) {
        Some(AssocItemContainer::Impl(imp)) => imp
            .trait_(cx.db)
            .is_some_and(|t| !t.module(cx.db).krate(cx.db).origin(cx.db).is_local()),
        _ => false,
    };
    is_local_fn(cx, f) && !std_trait && {
        let ret = cx.ret_ty_of(f);
        keeps(cx, &ret) || cx.known.slot_fns.contains(&f) && mentions_or(&ret, true)
    }
}

// Whether parameter `at` (`None`: `self`) is a `MutRef`: handed back, it outlives a call's array.
pub fn by_ref(cx: &Cx, f: Function, at: Option<usize>) -> bool {
    if !is_local_fn(cx, f) {
        return false;
    }
    let Some(source) = cx.sema.source(f).map(|s| s.value) else {
        return false;
    };
    let params = source.param_list();
    let own = at.and_then(|at| params.as_ref()?.params().nth(at));
    if let Some(ast::Pat::IdentPat(ip)) = own.as_ref().and_then(|p| p.pat())
        && let Some(local) = cx.sema.to_def(&ip)
    {
        // `fn set<T>(x: &mut T, v: T) { *x = v; }`: `T` may be anything, a number too.
        let generic = cx.known.slot_fns.contains(&f)
            && is_generic_ref(&cx.local_ty(local))
            && f.as_assoc_item(cx.db)
                .is_none_or(|a| a.implemented_trait(cx.db).is_none())
            && needs_place(cx, &ip);
        if generic || reassigned(cx, local, &ip) {
            return true;
        }
    }
    if !returns(cx, f) && !holder(cx, &f.ret_type(cx.db)) {
        return false;
    }
    let lifetimes = |n: Option<SyntaxNode>| -> Vec<String> {
        let all = n.into_iter().flat_map(|n| n.descendants());
        all.filter_map(ast::Lifetime::cast)
            .map(|l| l.syntax().text().to_string())
            .filter(|l| l != "'_" && l != "'static")
            .collect()
    };
    let back = lifetimes(source.ret_type().map(|r| r.syntax().clone()));
    let this = params.as_ref().and_then(|p| p.self_param());
    if back.is_empty() {
        let from_self = this.is_some_and(|s| s.amp_token().is_some());
        return at.is_none() || !from_self;
    }
    let own = match at {
        Some(_) => own.map(|p| p.syntax().clone()),
        None => this.map(|s| s.syntax().clone()),
    };
    lifetimes(own).iter().any(|l| back.contains(l))
}

// Whether the parameter's Java type is `MutRef`.
pub fn is_ref_param(cx: &Cx, f: Function, at: usize, ty: &Ty) -> bool {
    is_ref_or(ty, cx.known.slot_fns.contains(&f)) && by_ref(cx, f, Some(at))
}

// A crate type with a `MutRef` in a field, also inside an Option or the like.
fn holder(cx: &Cx, ty: &ra_ap_hir::Type) -> bool {
    let fields = match ty.as_adt() {
        Some(ra_ap_hir::Adt::Struct(s)) => s.fields(cx.db),
        Some(ra_ap_hir::Adt::Enum(e)) => {
            let variants = e.variants(cx.db).into_iter();
            variants.flat_map(|v| v.fields(cx.db)).collect()
        }
        _ => Vec::new(),
    };
    fields.into_iter().any(|f| field_keeps(cx, f)) || ty.type_arguments().any(|t| holder(cx, &t))
}

// A call of `f` hands out a `&mut T` to a number or the like: `f` must return a `MutRef<T>`.
fn ask_for_slot(cx: &Cx, f: Function) {
    let ret = cx.ret_ty_of(f);
    let own = match f.as_assoc_item(cx.db).map(|a| a.container(cx.db)) {
        Some(AssocItemContainer::Impl(imp)) => imp.trait_(cx.db).is_none(),
        Some(AssocItemContainer::Trait(_)) => false,
        None => true,
    };
    let known = cx.learned.borrow().slot_fns.contains(&f);
    if own && !known && mentions_or(&ret, true) && !matches!(ret, Ty::Iter(_)) {
        cx.learned.borrow_mut().slot_fns.push(f);
    }
}

fn call_target(cx: &Cx, e: &ast::Expr) -> Option<Function> {
    match strip_parens(e) {
        ast::Expr::MethodCallExpr(m) => cx.sema.resolve_method_call(&m),
        ast::Expr::CallExpr(c) => match callee(cx, &c)? {
            PathResolution::Def(ModuleDef::Function(f)) => Some(f),
            _ => None,
        },
        _ => None,
    }
}

// `p.top()` on a `Stack<Point>`, when number stacks made `top` a `MutRef<T>`: only the object counts.
fn unwrapped(cx: &mut Cx, e: &ast::Expr, ty: &Ty, out: &mut Vec<Stmt>) -> Option<Expr> {
    let f = call_target(cx, e)?;
    if !cx.known.slot_fns.contains(&f) || !returns(cx, f) {
        return None;
    }
    let call = expr::lower_expr_inner(cx, e, out);
    Some(match ty.strip_refs() {
        Ty::Option(_) if in_option(cx, f) => {
            Expr::call(call, "map", vec![Expr::raw("MutRef::get")])
        }
        _ if matches!(ty, Ty::Ref { .. }) => Expr::call(call, "get", vec![]),
        _ => cx.unsupported(e.syntax(), "this container of a generic `&mut T`"),
    })
}

fn in_option(cx: &Cx, f: Function) -> bool {
    matches!(cx.ret_ty_of(f), Ty::Option(_))
}

// The function an Option or Result goes through: `f` in `o.map(f)`.
fn mapping(cx: &Cx, m: &ast::MethodCallExpr) -> Option<ast::Expr> {
    let ty = cx.raw_ty(&m.receiver()?);
    let named = matches!(super::iter::method_name(m).as_str(), "map" | "and_then");
    let whole = matches!(ty.strip_refs(), Ty::Option(_) | Ty::Result(..));
    let f = m.arg_list()?.args().next()?;
    (named && whole).then(|| strip_parens(&f))
}

// `o.and_then(Node::value_mut)`
fn maps_to_slot(cx: &Cx, f: &ast::Expr) -> bool {
    let ast::Expr::PathExpr(p) = f else {
        return false;
    };
    match p.path().and_then(|p| cx.sema.resolve_path(&p)) {
        Some(PathResolution::Def(ModuleDef::Function(f))) if is_local_fn(cx, f) => {
            let slot = returns(cx, f);
            if !slot {
                ask_for_slot(cx, f);
            }
            slot
        }
        _ => false,
    }
}

// `o.map(|n| &mut n.value)`: what the closure gives back is kept in the new Option.
fn mapped_to_slot(cx: &Cx, closure: &SyntaxNode) -> bool {
    closure
        .parent()
        .and_then(|args| ast::MethodCallExpr::cast(args.parent()?))
        .is_some_and(|m| {
            mapping(cx, &m).is_some_and(|f| f.syntax() == closure)
                && mentions(cx, &cx.raw_ty(&ast::Expr::MethodCallExpr(m)))
        })
}

// `o.ok_or(e)` keeps what `o` holds.
fn passes_on(m: &ast::MethodCallExpr) -> bool {
    matches!(super::iter::method_name(m).as_str(), "ok_or" | "ok_or_else")
}

fn callee<'db>(cx: &Cx<'_, 'db>, c: &ast::CallExpr) -> Option<PathResolution<'db>> {
    let ast::Expr::PathExpr(p) = c.expr()? else {
        return None;
    };
    cx.sema.resolve_path(&p.path()?)
}

// Whether the Java value of `e` keeps its `&mut`s as `MutRef`s.
pub fn holds(cx: &Cx, e: &ast::Expr) -> bool {
    let e = strip_parens(e);
    if !mentions(cx, &cx.raw_ty(&e)) {
        return false;
    }
    let sub = |e: Option<ast::Expr>| e.is_some_and(|e| holds(cx, &e));
    match &e {
        // `None` holds nothing that isn't one.
        ast::Expr::PathExpr(_) => match cx.local_of_path(&e) {
            Some(l) => is_slot(cx, l),
            None => !is_compared(&e),
        },
        ast::Expr::FieldExpr(f) => match cx.sema.resolve_field(f).and_then(|r| r.left()) {
            Some(field) => field_keeps(cx, field),
            None => sub(f.expr()),
        },
        ast::Expr::CallExpr(c) => match callee(cx, c) {
            Some(PathResolution::Def(ModuleDef::Function(f))) if is_local_fn(cx, f) => {
                let slot = returns(cx, f);
                if !slot {
                    ask_for_slot(cx, f);
                }
                slot
            }
            Some(PathResolution::Def(ModuleDef::Function(_))) => {
                let mut args = c.arg_list().into_iter().flat_map(|a| a.args()).peekable();
                args.peek().is_none() || args.any(|a| holds(cx, &a))
            }
            Some(PathResolution::Local(_)) | None => false,
            Some(_) => !is_compared(&e),
        },
        ast::Expr::MethodCallExpr(m) => match cx.sema.resolve_method_call(m) {
            Some(f) if is_local_fn(cx, f) => {
                let slot = returns(cx, f);
                if !slot {
                    ask_for_slot(cx, f);
                }
                slot
            }
            _ => match mapping(cx, m) {
                Some(ast::Expr::ClosureExpr(_)) => true,
                Some(f) => maps_to_slot(cx, &f),
                None => sub(m.receiver()) || passes_on(m) && wants(cx, &e),
            },
        },
        ast::Expr::IndexExpr(i) => sub(i.base()),
        ast::Expr::TryExpr(t) => sub(t.expr()),
        ast::Expr::RefExpr(r) => sub(r.expr().map(|i| reborrowed(&i).unwrap_or(i))),
        ast::Expr::PrefixExpr(p) => sub(p.expr()),
        ast::Expr::ArrayExpr(_) | ast::Expr::TupleExpr(_) | ast::Expr::MacroExpr(_) => {
            !taken_apart(&e)
        }
        ast::Expr::IfExpr(_) | ast::Expr::MatchExpr(_) | ast::Expr::BlockExpr(_) => wants(cx, &e),
        _ => false,
    }
}

// The `x` of `*x`.
fn reborrowed(e: &ast::Expr) -> Option<ast::Expr> {
    match strip_parens(e) {
        ast::Expr::PrefixExpr(p) if p.op_kind() == Some(ast::UnaryOp::Deref) => p.expr(),
        _ => None,
    }
}

// `o == Some(&mut 3)`, also as an `assert_eq!` argument: only the values matter.
fn is_compared(e: &ast::Expr) -> bool {
    let mut node = e.syntax().clone();
    while let Some(parent) = node.parent() {
        if let Some(b) = ast::BinExpr::cast(parent.clone()) {
            return matches!(b.op_kind(), Some(ast::BinaryOp::CmpOp(_)));
        }
        if let Some(t) = ast::TupleExpr::cast(parent.clone()) {
            return ast::RefExpr::can_cast(node.kind())
                && t.fields().count() == 2
                && is_scrutinee(&ast::Expr::TupleExpr(t));
        }
        if !ast::ParenExpr::can_cast(parent.kind()) && !ast::RefExpr::can_cast(parent.kind()) {
            return false;
        }
        node = parent;
    }
    false
}

// The `&mut 3` of `o == Some(&mut 3)`.
fn in_compared(cx: &Cx, e: &ast::Expr) -> bool {
    e.syntax()
        .parent()
        .filter(|p| ast::ArgList::can_cast(p.kind()))
        .and_then(|p| p.parent())
        .and_then(ast::CallExpr::cast)
        .is_some_and(|c| {
            matches!(
                callee(cx, &c),
                Some(PathResolution::Def(ModuleDef::EnumVariant(_)))
            ) && is_compared(&ast::Expr::CallExpr(c))
        })
}

// An operand of a comparison, with the values its `MutRef`s point at.
pub fn plain(cx: &mut Cx, e: &ast::Expr, v: Expr, ty: Ty) -> (Expr, Ty) {
    match ty.strip_refs() {
        Ty::Option(t) if let Ty::MutRef(inner) = &**t => (
            Expr::call(v, "map", vec![Expr::raw("MutRef::get")]),
            Ty::Option(inner.clone()),
        ),
        t if t.mentions_mut_ref() => (
            cx.unsupported(e.syntax(), "comparing a container of `&mut`s"),
            ty,
        ),
        _ => (v, ty),
    }
}

// Matched, or bound by a pattern that takes it apart.
fn taken_apart(e: &ast::Expr) -> bool {
    let mut e = e.clone();
    while let Some(t) = e.syntax().parent().and_then(ast::TupleExpr::cast) {
        e = ast::Expr::TupleExpr(t);
    }
    is_scrutinee(&e)
        || e.syntax()
            .parent()
            .and_then(ast::LetStmt::cast)
            .and_then(|l| l.pat())
            .is_some_and(|p| !matches!(p, ast::Pat::IdentPat(_)))
}

fn is_scrutinee(e: &ast::Expr) -> bool {
    let parent = e.syntax().parent();
    parent.is_some_and(|p| {
        ast::LetExpr::can_cast(p.kind())
            || ast::MatchExpr::cast(p).is_some_and(|m| m.expr().is_some_and(|s| s == *e))
    })
}

// Whether the local's Java variable is a `MutRef` or a container of them.
pub fn is_slot<'db>(cx: &Cx<'_, 'db>, local: Local<'db>) -> bool {
    if let Some(known) = cx.slot_locals.borrow().get(&local) {
        return *known;
    }
    if local.is_self(cx.db) {
        let f = local.parent(cx.db);
        return matches!(f, ra_ap_hir::ExpressionStoreOwner::Body(ra_ap_hir::DefWithBody::Function(f)) if self_by_ref(cx, f));
    }
    let Some(ip) = local.primary_source(cx.db).into_ident_pat() else {
        return false;
    };
    // Asked again while deciding (`cur = &mut cur.next`), the answer can't depend on itself.
    cx.slot_locals.borrow_mut().insert(local, false);
    // The answer belongs to the function `local` is in, whichever one is being lowered.
    let generic = matches!(
        local.parent(cx.db),
        ra_ap_hir::ExpressionStoreOwner::Body(ra_ap_hir::DefWithBody::Function(f))
            if cx.known.slot_fns.contains(&f)
    );
    let outer = cx.generic_slots.replace(generic);
    let slot = binding_holds(cx, local, &ip);
    cx.generic_slots.set(outer);
    cx.slot_locals.borrow_mut().insert(local, slot);
    slot
}

pub fn pat_is_slot(cx: &Cx, ip: &ast::IdentPat) -> bool {
    cx.sema.to_def(ip).is_some_and(|l| is_slot(cx, l))
}

pub fn binds_slot(cx: &Cx, t: &ast::TuplePat) -> bool {
    let mut idents = t.syntax().descendants().filter_map(ast::IdentPat::cast);
    idents.any(|ip| pat_is_slot(cx, &ip))
}

fn binding_holds(cx: &Cx, local: Local, ip: &ast::IdentPat) -> bool {
    let ty = cx.raw_pat_ty(&ast::Pat::IdentPat(ip.clone()));
    if !mentions(cx, &ty) {
        return false;
    }
    // `&mut *c.borrow_mut()` names the cell itself.
    let init = ip.syntax().parent().and_then(ast::LetStmt::cast);
    if init
        .and_then(|l| l.initializer())
        .is_some_and(|i| guard_behind(cx, &i).is_some())
    {
        return false;
    }
    // What the pattern takes apart must itself contain the `&mut`: `Some(n) = &mut o` binds a place.
    let part_of = |e: Option<ast::Expr>| {
        e.is_some_and(|e| {
            let whole = match cx.raw_ty(&e) {
                Ty::Iter(t) => *t,
                t => t.strip_refs().clone(),
            };
            mentions(cx, &whole) && holds(cx, &e)
        })
    };
    let mut direct = true;
    for node in cx.sema.ancestors_with_macros(ip.syntax().clone()).skip(1) {
        if let Some(l) = ast::LetStmt::cast(node.clone()) {
            return match l.initializer() {
                Some(init) if direct && is_ref(cx, &ty) => let_holds(cx, local, ip, &init),
                Some(init) if direct => holds(cx, &init),
                None => direct,
                init => part_of(init),
            };
        }
        if let Some(l) = ast::LetExpr::cast(node.clone()) {
            return part_of(l.expr());
        }
        if let Some(f) = ast::ForExpr::cast(node.clone()) {
            return part_of(f.iterable());
        }
        if let Some(m) = ast::MatchExpr::cast(node.clone()) {
            return part_of(m.expr());
        }
        if ast::Param::can_cast(node.kind()) {
            if direct && is_ref(cx, &ty) && handed_param(cx, &node) {
                return true;
            }
            return match closure_receiver(&node) {
                Some(recv) => part_of(Some(recv)),
                None if direct && is_ref(cx, &ty) => param_by_ref(cx, &node),
                None => keeps(cx, &ty) && cx.enclosing_fn(ip.syntax()).is_some(),
            };
        }
        if let Some(rp) = ast::RecordPatField::cast(node.clone())
            && let Some((field, ..)) = cx.sema.resolve_record_pat_field(&rp)
        {
            return field_keeps(cx, field);
        }
        if let Some(tp) = ast::TupleStructPat::cast(node.clone())
            && let Some(field) = tuple_pat_field(cx, &tp, ip.syntax())
        {
            return field_keeps(cx, field);
        }
        direct &= ast::ParenPat::can_cast(node.kind());
    }
    false
}

fn handed_param(cx: &Cx, param: &SyntaxNode) -> bool {
    let Some(list) = param.parent().and_then(ast::ParamList::cast) else {
        return false;
    };
    let at = list.params().position(|p| p.syntax() == param);
    let closure = list.syntax().parent().and_then(ast::ClosureExpr::cast);
    closure
        .zip(at)
        .is_some_and(|(c, at)| super::visitors::is_handed(cx, &c, at))
}

fn param_by_ref(cx: &Cx, param: &SyntaxNode) -> bool {
    let Some(f) = param.ancestors().skip(1).find_map(|n| {
        let stop = ast::Fn::can_cast(n.kind()) || ast::ClosureExpr::can_cast(n.kind());
        stop.then_some(n)
    }) else {
        return false;
    };
    let Some(f) = ast::Fn::cast(f) else {
        return false;
    };
    let at = f
        .param_list()
        .and_then(|l| l.params().position(|p| p.syntax() == param));
    at.is_some() && cx.sema.to_def(&f).is_some_and(|d| by_ref(cx, d, at))
}

// `opt.map(|c| ..)`: the closure's parameter comes out of `opt`.
fn closure_receiver(param: &SyntaxNode) -> Option<ast::Expr> {
    let closure = param.ancestors().find_map(ast::ClosureExpr::cast)?;
    let call = closure.syntax().parent()?.parent()?;
    ast::MethodCallExpr::cast(call)?.receiver()
}

// The crate's own field a `Wrap(x)` pattern binds at `at`; `None` for `Some(x)`.
fn tuple_pat_field(cx: &Cx, tp: &ast::TupleStructPat, at: &SyntaxNode) -> Option<Field> {
    let pos = tp
        .fields()
        .position(|f| f.syntax().text_range().contains_range(at.text_range()))?;
    let fields = match cx.sema.resolve_path(&tp.path()?)? {
        PathResolution::Def(ModuleDef::EnumVariant(v)) => v.fields(cx.db),
        PathResolution::Def(ModuleDef::Adt(ra_ap_hir::Adt::Struct(s))) => s.fields(cx.db),
        _ => return None,
    };
    let field = *fields.get(pos)?;
    let local = field.parent_def(cx.db).module(cx.db).krate(cx.db);
    local.origin(cx.db).is_local().then_some(field)
}

fn let_holds(cx: &Cx, local: Local, ip: &ast::IdentPat, init: &ast::Expr) -> bool {
    if reassigned(cx, local, ip) {
        return true;
    }
    let init = strip_parens(init);
    match &init {
        ast::Expr::RefExpr(r) => {
            let Some(inner) = r.expr().map(|i| strip_parens(&i)) else {
                return false;
            };
            if cx.local_of_path(&inner).is_some() && !is_ref(cx, &cx.raw_ty(&inner)) {
                return false;
            }
            // `&mut Some(1)`: nobody else sees the value, so an array of its own will do.
            if expr::is_temporary(&inner) {
                return false;
            }
            match reborrowed(&inner) {
                Some(x) if cx.local_of_path(&x).is_some() => holds(cx, &x),
                _ => !nameable_place(cx, &inner),
            }
        }
        // `if c { &mut x } else { &mut y }` picks one of two arrays.
        ast::Expr::IfExpr(i) if expr::is_simple_if(i) => !branches(&init)
            .iter()
            .all(|b| matches!(b, ast::Expr::RefExpr(r) if r.expr().is_some_and(|x| cx.local_of_path(&x).is_some()))),
        ast::Expr::IfExpr(_) | ast::Expr::MatchExpr(_) | ast::Expr::BlockExpr(_) => true,
        _ => {
            holds(cx, &init)
                && (!expr::is_call_result(&init)
                    || stmt::written_through(cx, ip)
                    || uses(cx, local, ip).iter().any(|e| wants(cx, e)))
        }
    }
}

fn branches(e: &ast::Expr) -> Vec<ast::Expr> {
    let tail = |b: ast::BlockExpr| {
        b.stmt_list()
            .and_then(|l| l.tail_expr())
            .map(|t| branches(&t))
            .unwrap_or_default()
    };
    match strip_parens(e) {
        ast::Expr::IfExpr(i) => {
            let mut out = i.then_branch().map(tail).unwrap_or_default();
            out.extend(match i.else_branch() {
                Some(ast::ElseBranch::Block(b)) => tail(b),
                Some(ast::ElseBranch::IfExpr(e)) => branches(&ast::Expr::IfExpr(e)),
                None => Vec::new(),
            });
            out
        }
        other => vec![other],
    }
}

fn uses(cx: &Cx, local: Local, ip: &ast::IdentPat) -> Vec<ast::Expr> {
    let Some(scope) = cx.enclosing_fn(ip.syntax()) else {
        return Vec::new();
    };
    cx.expanded_descendants(&scope)
        .into_iter()
        .filter_map(ast::PathExpr::cast)
        .map(ast::Expr::PathExpr)
        .filter(|e| cx.local_of_path(e) == Some(local))
        .collect()
}

// `cur = &mut node.next;`: the binding itself gets a new place.
fn reassigned(cx: &Cx, local: Local, ip: &ast::IdentPat) -> bool {
    uses(cx, local, ip).iter().any(|e| {
        e.syntax()
            .parent()
            .and_then(ast::BinExpr::cast)
            .is_some_and(|b| {
                b.op_kind() == Some(ast::BinaryOp::Assignment { op: None })
                    && b.lhs().is_some_and(|l| l == *e)
            })
    })
}

// --- where a `MutRef` is expected ---------------------------------------------------------------

// Whether the place `e`'s value goes to keeps `MutRef`s.
pub fn wants(cx: &Cx, e: &ast::Expr) -> bool {
    let mut node = e.syntax().clone();
    let whole = !is_ref(cx, &cx.raw_ty(e));
    while let Some(parent) = node.parent() {
        if let Some(b) = ast::BlockExpr::cast(parent.clone()) {
            match b.syntax().parent() {
                Some(f) if ast::Fn::can_cast(f.kind()) => return returned(cx, &f),
                Some(c) if ast::ClosureExpr::can_cast(c.kind()) => return mapped_to_slot(cx, &c),
                _ => {}
            }
        } else if let Some(l) = ast::StmtList::cast(parent.clone()) {
            if l.tail_expr().is_none_or(|t| *t.syntax() != node) {
                return false;
            }
        } else if let Some(i) = ast::IfExpr::cast(parent.clone()) {
            if i.condition().is_some_and(|c| *c.syntax() == node) {
                return false;
            }
        } else if let Some(m) = ast::MatchExpr::cast(parent.clone()) {
            if m.expr().is_some_and(|s| *s.syntax() == node) {
                return false;
            }
        } else if let Some(a) = ast::MatchArm::cast(parent.clone()) {
            if a.expr().is_none_or(|x| *x.syntax() != node) {
                return false;
            }
        } else if ast::ClosureExpr::can_cast(parent.kind()) {
            return mapped_to_slot(cx, &parent);
        } else if ast::ReturnExpr::can_cast(parent.kind()) {
            return parent
                .ancestors()
                .find(|n| ast::Fn::can_cast(n.kind()) || ast::ClosureExpr::can_cast(n.kind()))
                .is_some_and(|f| returned(cx, &f));
        } else if let Some(l) = ast::LetStmt::cast(parent.clone()) {
            return match l.pat() {
                Some(ast::Pat::IdentPat(ip)) => pat_is_slot(cx, &ip),
                // `let (_, items) = v.last_mut()?`: Java shares the list by itself.
                Some(p @ ast::Pat::TuplePat(_)) if !writes_part(cx, &p) => false,
                _ => whole || !matches!(strip_parens(e), ast::Expr::RefExpr(_)),
            };
        } else if let Some(f) = ast::RecordExprField::cast(parent.clone()) {
            return cx
                .sema
                .resolve_record_field(&f)
                .is_some_and(|(field, ..)| field_keeps(cx, field));
        } else if ast::ArrayExpr::can_cast(parent.kind()) {
            return true;
        } else if let Some(t) = ast::TupleExpr::cast(parent.clone()) {
            return !taken_apart(&ast::Expr::TupleExpr(t));
        } else if let Some(b) = ast::BinExpr::cast(parent.clone()) {
            return b.op_kind() == Some(ast::BinaryOp::Assignment { op: None })
                && b.rhs().is_some_and(|r| *r.syntax() == node)
                && b.lhs().is_some_and(|l| holds(cx, &l));
        } else if let Some(args) = ast::ArgList::cast(parent.clone()) {
            let at = args.args().position(|a| *a.syntax() == node);
            return at.is_some_and(|at| argument(cx, &args, at));
        } else if let Some(m) = ast::MethodCallExpr::cast(parent.clone()) {
            if !passes_on(&m) || m.receiver().is_none_or(|r| *r.syntax() != node) {
                return false;
            }
        } else if !ast::ParenExpr::can_cast(parent.kind())
            && !ast::MatchArmList::can_cast(parent.kind())
        {
            return false;
        }
        node = parent;
    }
    false
}

fn returned(cx: &Cx, f: &SyntaxNode) -> bool {
    if ast::ClosureExpr::can_cast(f.kind()) {
        return mapped_to_slot(cx, f);
    }
    ast::Fn::cast(f.clone())
        .and_then(|f| cx.sema.to_def(&f))
        .is_some_and(|f| returns(cx, f))
}

fn argument(cx: &Cx, args: &ast::ArgList, at: usize) -> bool {
    let Some(call) = args.syntax().parent() else {
        return false;
    };
    // A `&mut i32` parameter is a one-element array; `Option<&mut i32>` holds a `MutRef`.
    let param = |f: Function, skip_self: bool| {
        let params = if skip_self {
            f.params_without_self(cx.db)
        } else {
            f.assoc_fn_params(cx.db)
        };
        params.get(at).is_some_and(|p| {
            let ty = cx.param_ty(&p);
            let at = match f.self_param(cx.db) {
                Some(_) if !skip_self => at.checked_sub(1),
                _ => Some(at),
            };
            let generic = cx.known.slot_fns.contains(&f);
            in_container(cx, &ty) || is_ref_or(&ty, generic) && by_ref(cx, f, at)
        })
    };
    if let Some(c) = ast::CallExpr::cast(call.clone()) {
        return match callee(cx, &c) {
            Some(PathResolution::Def(ModuleDef::Function(f))) if is_local_fn(cx, f) => {
                param(f, false)
            }
            Some(PathResolution::Def(ModuleDef::Function(f))) => f.name(cx.db).as_str() == "new",
            Some(PathResolution::Def(ModuleDef::EnumVariant(_)))
                if is_compared(&ast::Expr::CallExpr(c.clone())) =>
            {
                false
            }
            Some(PathResolution::Def(ModuleDef::EnumVariant(v))) => {
                let field = v.fields(cx.db).get(at).copied();
                !v.module(cx.db).krate(cx.db).origin(cx.db).is_local()
                    || field.is_some_and(|f| field_keeps(cx, f))
            }
            Some(PathResolution::Def(ModuleDef::Adt(ra_ap_hir::Adt::Struct(s)))) => {
                s.fields(cx.db).get(at).is_some_and(|f| field_keeps(cx, *f))
            }
            Some(PathResolution::SelfType(imp)) => imp
                .self_ty(cx.db)
                .as_adt()
                .and_then(|a| match a {
                    ra_ap_hir::Adt::Struct(s) => s.fields(cx.db).get(at).copied(),
                    _ => None,
                })
                .is_some_and(|f| field_keeps(cx, f)),
            _ => args
                .args()
                .nth(at)
                .is_some_and(|a| super::visitors::hands(cx, &a)),
        };
    }
    let Some(m) = ast::MethodCallExpr::cast(call) else {
        return false;
    };
    match cx.sema.resolve_method_call(&m) {
        Some(f) if is_local_fn(cx, f) => param(f, true),
        // `refs.push(&mut x)`
        _ => m
            .receiver()
            .is_some_and(|r| in_container(cx, &cx.raw_ty(&r)) && holds(cx, &r)),
    }
}

// `&mut p` for a `&mut T` parameter that is a `MutRef`, whatever `p` is.
pub fn is_generic_arg(cx: &Cx, e: &ast::Expr) -> bool {
    cx.raw_ty(e).is_mut_reference()
        && parameter_of(cx, e).is_some_and(|(f, at, ty)| {
            cx.known.slot_fns.contains(&f)
                && is_generic_ref(&ty)
                && at.is_some_and(|at| by_ref(cx, f, Some(at)))
        })
}

// The crate function argument `a` goes to, which parameter it is (`None`: `self`), and its type.
fn parameter_of(cx: &Cx, a: &ast::Expr) -> Option<(Function, Option<usize>, Ty)> {
    let args = a.syntax().parent().and_then(ast::ArgList::cast)?;
    let at = args.args().position(|x| x.syntax() == a.syntax())?;
    let call = args.syntax().parent()?;
    let method = ast::MethodCallExpr::can_cast(call.kind());
    let f = call_target(cx, &ast::Expr::cast(call)?).filter(|f| is_local_fn(cx, *f))?;
    let params = match method {
        true => f.params_without_self(cx.db),
        false => f.assoc_fn_params(cx.db),
    };
    let ty = cx.param_ty(params.get(at)?);
    let at = match f.self_param(cx.db) {
        Some(_) if !method => at.checked_sub(1),
        _ => Some(at),
    };
    Some((f, at, ty))
}

// --- lowering ---------------------------------------------------------------------------------

// `e` when a `MutRef` is involved: the `MutRef` where one is kept, else the value behind it.
pub fn lower(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    if matches!(e, ast::Expr::ParenExpr(_) | ast::Expr::Literal(_)) {
        return None;
    }
    let ty = cx.raw_ty(e);
    if !mentions(cx, &ty) {
        if is_generic_arg(cx, e) {
            return Some(match e {
                ast::Expr::RefExpr(r) => of_place(cx, &r.expr()?, out),
                _ => cx.unsupported(e.syntax(), "passing on this `&mut` as a `&mut T`"),
            });
        }
        return unwrapped(cx, e, &ty, out);
    }
    if !is_ref(cx, &ty) {
        return (wants(cx, e) && !holds(cx, e)).then(|| optional(cx, e, out))?;
    }
    if wants(cx, e) {
        return Some(make(cx, e, out));
    }
    if !holds(cx, e) {
        return match e {
            // `if let Some(n) = &mut self.o` only looks at the place (`n`: see `pattern_alias`).
            ast::Expr::RefExpr(r) if taken_apart(e) || in_compared(cx, e) => {
                Some(expr::lower_expr(cx, &r.expr()?, out))
            }
            _ => None,
        };
    }
    let r = raw(cx, e, out);
    Some(Expr::call(r, "get", vec![]))
}

// The `MutRef` that `e` already is.
fn raw(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    let e = strip_parens(e);
    if let Some(v) = cx.held.get(e.syntax()) {
        return v.clone();
    }
    match &e {
        ast::Expr::PathExpr(_) if let Some(l) = cx.local_of_path(&e) => {
            Expr::name(cx.lookup(l.name(cx.db).as_str()))
        }
        ast::Expr::RefExpr(r) if let Some(inner) = r.expr() => {
            raw(cx, &reborrowed(&inner).unwrap_or(inner), out)
        }
        ast::Expr::PrefixExpr(p) if let Some(inner) = p.expr() => raw(cx, &inner, out),
        _ => expr::lower_expr_inner(cx, &e, out),
    }
}

fn mut_ref(read: Expr, v: String, write: Expr) -> Expr {
    crate::ty::use_mut_ref();
    let lambda = |params: Vec<String>, body: Expr| Expr::Lambda {
        params,
        body: LambdaBody::Expr(Box::new(body)),
    };
    Expr::New {
        ty: "MutRef<>".into(),
        args: vec![lambda(vec![], read), lambda(vec![v], write)],
    }
}

fn make(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    let e = strip_parens(e);
    match &e {
        ast::Expr::IfExpr(i) if expr::is_simple_if(i) => expr::lower_expr_inner(cx, &e, out),
        ast::Expr::IfExpr(_) | ast::Expr::MatchExpr(_) | ast::Expr::BlockExpr(_) => {
            let name = cx.fresh("ref");
            out.push(Stmt::new(
                cx.line(e.syntax()),
                StmtKind::Local {
                    ty: stored(cx, &cx.raw_ty(&e)).java(),
                    name: name.clone(),
                    init: None,
                },
            ));
            stmt::lower_to_dest(cx, &e, &Dest::Assign(name.clone()), out);
            Expr::name(name)
        }
        _ if holds(cx, &e) => raw(cx, &e, out),
        ast::Expr::PathExpr(_) => match kept_alias(cx, &e, out).and_then(|a| of_alias(cx, &a)) {
            Some(r) => r,
            None => cx.unsupported(
                e.syntax(),
                "keeping this `&mut` to a value Java can't share",
            ),
        },
        ast::Expr::RefExpr(r) if let Some(inner) = r.expr() => match reborrowed(&inner) {
            Some(x) if is_ref(cx, &cx.raw_ty(&x)) => make(cx, &x, out),
            _ => of_place(cx, &inner, out),
        },
        _ => {
            let mut held = Vec::new();
            pin_locals(cx, &e, out, &mut held);
            let inner = cx.raw_ty(&e).strip_refs().clone();
            let alias = stmt::slot_source(cx, &e, &inner, out);
            release(cx, held);
            match alias.and_then(|a| of_alias(cx, &a)) {
                Some(r) => r,
                None => cx.unsupported(
                    e.syntax(),
                    "keeping this `&mut` to a value Java can't share",
                ),
            }
        }
    }
}

// The place of `e` for lambdas to use later: no variable that changes, only the place itself.
fn kept_alias(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Alias> {
    let bound = cx
        .local_of_path(e)
        .filter(|l| cx.elem_aliases.contains_key(l))
        .and_then(|l| l.primary_source(cx.db).into_ident_pat());
    let Some(ip) = bound else {
        return place_alias(cx, e);
    };
    let Some((root, _)) = steps_to(cx, &ip) else {
        return place_alias(cx, e);
    };
    let mut held = Vec::new();
    if let Root::Matched(scrut) = root {
        hold(cx, &scrut, out, &mut held);
    }
    let alias = pattern_alias(cx, &ip);
    release(cx, held);
    let (list, at, mut kind) = alias.or_else(|| place_alias(cx, e))?;
    drop_variables(&mut kind, ip.syntax());
    Some((list, at, kind))
}

fn drop_variables(kind: &mut ElemAliasKind, unnamed: &SyntaxNode) {
    match kind {
        ElemAliasKind::Variant { slot, payload } => {
            payload.var = None;
            payload.pat = unnamed.clone();
            drop_variables(slot, unnamed);
        }
        ElemAliasKind::Some(slot) | ElemAliasKind::Field { slot, .. } => {
            drop_variables(slot, unnamed)
        }
        _ => {}
    }
}

fn of_alias(cx: &mut Cx, (list, at, kind): &Alias) -> Option<Expr> {
    let before = cx.taken_names();
    let v = cx.fresh("v");
    let write = expr::alias_write(cx, list, at, kind, Expr::name(&v));
    cx.release_names_since(&before);
    Some(mut_ref(expr::alias_read(list, at, kind), v, write?))
}

fn of_place(cx: &mut Cx, place: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    let mut held = Vec::new();
    hold(cx, place, out, &mut held);
    let before = cx.taken_names();
    let v = cx.fresh("v");
    let mut extra = Vec::new();
    let place = strip_parens(place);
    let read = expr::lower_expr_inner(cx, &place, &mut extra);
    let write = expr::place_assign(cx, &place, "=", Expr::name(&v), &mut extra);
    cx.release_names_since(&before);
    release(cx, held);
    if !extra.is_empty() {
        return cx.unsupported(place.syntax(), "keeping a `&mut` to this place");
    }
    mut_ref(read, v, write)
}

// `self.cells.get_mut(i)` where `Option<&mut i32>` is returned or stored.
fn optional(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    if !matches!(cx.raw_ty(e), Ty::Option(t) if is_ref(cx, &t)) || stmt::is_control_flow(e) {
        return None;
    }
    let e = strip_parens(e);
    let mut held = Vec::new();
    pin_locals(cx, &e, out, &mut held);
    let slot = optional_source(cx, &e, out);
    release(cx, held);
    let Some((test, r)) = slot else {
        return Some(cx.unsupported(
            e.syntax(),
            "an `Option` of a `&mut` to a value Java can't share, made here",
        ));
    };
    // As a receiver it has no target type to take the element type from.
    let chained = e
        .syntax()
        .parent()
        .is_some_and(|p| ast::MethodCallExpr::can_cast(p.kind()));
    let empty = match stored(cx, &cx.raw_ty(&e)) {
        Ty::Option(t) if chained && t.is_nameable() => {
            format!("Optional.<{}>empty()", t.boxed())
        }
        _ => "Optional.empty()".into(),
    };
    Some(Expr::Ternary(
        Box::new(test),
        Box::new(Expr::call(Expr::raw("Optional"), "of", vec![r])),
        Box::new(Expr::raw(empty)),
    ))
}

fn optional_source(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<(Expr, Expr)> {
    let ast::Expr::MethodCallExpr(m) = e else {
        return None;
    };
    let source = m.receiver()?;
    let name = super::iter::method_name(m);
    let ty = cx.raw_ty(&source).strip_refs().clone();
    if name == "as_mut"
        && let Ty::Option(_) = ty
    {
        let mut held = Vec::new();
        hold(cx, &source, out, &mut held);
        let read = expr::lower_expr(cx, &source, out);
        let before = cx.taken_names();
        let v = cx.fresh("v");
        let filled = Expr::call(Expr::raw("Optional"), "of", vec![Expr::name(&v)]);
        let write = expr::place_assign(cx, &source, "=", filled, out);
        cx.release_names_since(&before);
        release(cx, held);
        return Some((
            Expr::call(read.clone(), "isPresent", vec![]),
            mut_ref(Expr::call(read, "get", vec![]), v, write),
        ));
    }
    let list = super::pat::place(cx, &source, out);
    let arg = m.arg_list().and_then(|a| a.args().next());
    let size = Expr::call(list.clone(), "size", vec![]);
    let filled = Expr::Unary("!", Box::new(Expr::call(list.clone(), "isEmpty", vec![])));
    let (test, at, kind) = match (name.as_str(), &ty) {
        ("get_mut", Ty::Map { .. }) => {
            let key = super::pat::place(cx, &arg?, out);
            let test = Expr::call(list.clone(), "containsKey", vec![key.clone()]);
            (test, key, ElemAliasKind::Map)
        }
        ("get_mut", Ty::Vec(_)) if matches!(cx.ty(arg.as_ref()?).strip_refs(), Ty::Int(_)) => {
            let arg = arg?;
            let at = super::pat::place(cx, &arg, out);
            let below = Expr::bin(at.clone(), "<", size);
            let test = if super::std_map::coll::non_negative(cx, &arg, 3) {
                below
            } else {
                Expr::bin(Expr::bin(at.clone(), ">=", Expr::raw("0")), "&&", below)
            };
            (test, at, ElemAliasKind::List)
        }
        ("first_mut", Ty::Vec(_)) => (filled, Expr::raw("0"), ElemAliasKind::List),
        ("last_mut", Ty::Vec(_)) => {
            let last = Expr::bin(size, "-", Expr::raw("1"));
            (
                filled,
                local(cx, e, "int", last, "last", out),
                ElemAliasKind::List,
            )
        }
        _ => return None,
    };
    let r = of_alias(cx, &(render(&list), render(&at), kind))?;
    Some((test, r))
}

fn local(
    cx: &mut Cx,
    at: &ast::Expr,
    ty: &str,
    value: Expr,
    hint: &str,
    out: &mut Vec<Stmt>,
) -> Expr {
    let name = cx.fresh(hint);
    out.push(Stmt::new(
        cx.line(at.syntax()),
        StmtKind::Local {
            ty: ty.into(),
            name: name.clone(),
            init: Some(value),
        },
    ));
    Expr::name(name)
}

// --- pinning a place down -----------------------------------------------------------------------

// Java lambdas only capture locals that never change, and a `for` counter does.
fn changes(cx: &Cx, l: Local) -> bool {
    let Some(ip) = l.primary_source(cx.db).into_ident_pat() else {
        return false;
    };
    let counter = ip
        .syntax()
        .parent()
        .is_some_and(|p| ast::ForExpr::can_cast(p.kind()));
    counter
        || cx
            .enclosing_fn(ip.syntax())
            .is_some_and(|scope| expr::reassigned_in(cx, &scope, l))
}

pub fn pin(
    cx: &mut Cx,
    e: &ast::Expr,
    hint: &str,
    out: &mut Vec<Stmt>,
    held: &mut Vec<SyntaxNode>,
) {
    let (value, ty) = if is_ref(cx, &cx.raw_ty(e)) && holds(cx, e) {
        (raw(cx, e, out), stored(cx, &cx.raw_ty(e)))
    } else {
        let value = expr::lower_expr(cx, e, out);
        (super::wide::for_variable(cx, e, value), cx.ty(e))
    };
    let name = local(cx, e, &stmt::decl_type(&ty), value, hint, out);
    cx.held.insert(e.syntax().clone(), name);
    held.push(e.syntax().clone());
}

pub fn release(cx: &mut Cx, held: Vec<SyntaxNode>) {
    for node in held {
        cx.held.remove(&node);
    }
}

fn pin_local(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>, held: &mut Vec<SyntaxNode>) {
    let Some(l) = cx.local_of_path(e) else { return };
    if cx.cells.contains(&l) || cx.elem_aliases.contains_key(&l) || !changes(cx, l) {
        return;
    }
    pin(cx, e, l.name(cx.db).as_str(), out, held);
}

fn pin_locals(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>, held: &mut Vec<SyntaxNode>) {
    for p in e.syntax().descendants().filter_map(ast::PathExpr::cast) {
        pin_local(cx, &ast::Expr::PathExpr(p), out, held);
    }
}

// Evaluates what `place` is reached through once, so a later change to `i` or `node` can't move it.
pub fn hold(cx: &mut Cx, place: &ast::Expr, out: &mut Vec<Stmt>, held: &mut Vec<SyntaxNode>) {
    let place = strip_parens(place);
    match &place {
        ast::Expr::PathExpr(_) => pin_local(cx, &place, out, held),
        ast::Expr::FieldExpr(f) if let Some(base) = f.expr() => hold(cx, &base, out, held),
        ast::Expr::PrefixExpr(p) if let Some(inner) = p.expr() => hold(cx, &inner, out, held),
        ast::Expr::RefExpr(r) if let Some(inner) = r.expr() => hold(cx, &inner, out, held),
        ast::Expr::IndexExpr(i) if let (Some(base), Some(at)) = (i.base(), i.index()) => {
            hold(cx, &base, out, held);
            match strip_parens(&at) {
                ast::Expr::Literal(_) => {}
                p @ ast::Expr::PathExpr(_) if cx.local_of_path(&p).is_some() => {
                    pin_local(cx, &p, out, held)
                }
                other => pin(cx, &other, "index", out, held),
            }
        }
        _ if cx.held.contains_key(place.syntax()) => {}
        ast::Expr::MethodCallExpr(_) | ast::Expr::CallExpr(_) | ast::Expr::TryExpr(_) => {
            let hint = super::name_hint(&place).unwrap_or_else(|| "target".into());
            pin(cx, &place, &hint, out, held)
        }
        _ => {}
    }
}

// `g.name_mut().push_str("x")` reads and writes through the call's result: call it once.
pub fn hold_call(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Vec<SyntaxNode> {
    let mut held = Vec::new();
    let target = reborrowed(e).unwrap_or_else(|| strip_parens(e));
    let again = cx.held.contains_key(target.syntax());
    if !again
        && expr::is_call_result(&target)
        && is_ref(cx, &cx.raw_ty(&target))
        && holds(cx, &target)
    {
        let hint = super::name_hint(&target).unwrap_or_else(|| "target".into());
        pin(cx, &target, &hint, out, &mut held);
    }
    held
}

// --- writes -----------------------------------------------------------------------------------

// The `MutRef` written by `*lhs = ..` or `lhs.push('x')`.
pub fn written(cx: &mut Cx, lhs: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Alias> {
    let target = reborrowed(lhs).unwrap_or_else(|| strip_parens(lhs));
    if !is_ref(cx, &cx.raw_ty(&target)) || !holds(cx, &target) {
        return None;
    }
    let r = raw(cx, &target, out);
    Some((render(&r), String::new(), ElemAliasKind::Slot))
}

// `cur = &mut node.next;`
pub fn repoint(cx: &mut Cx, lhs: &ast::Expr, rhs: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let lhs = strip_parens(lhs);
    if !is_ref(cx, &cx.raw_ty(&lhs))
        || !matches!(lhs, ast::Expr::PathExpr(_) | ast::Expr::FieldExpr(_))
        || !holds(cx, &lhs)
    {
        return None;
    }
    let to = expr::lower_expr(cx, rhs, out);
    let target = raw(cx, &lhs, out);
    Some(Expr::Assign(Box::new(target), "=", Box::new(to)))
}

// `s.a` and `v[i]`, which a binding can simply stand for.
fn nameable_place(cx: &Cx, place: &ast::Expr) -> bool {
    match place {
        ast::Expr::FieldExpr(f) => {
            f.expr()
                .is_some_and(|b| matches!(cx.raw_ty(&b).strip_refs(), Ty::Adt { .. }))
                && !super::std_map::ptr::bare_cell_field(cx, place)
                && !is_ref(cx, &cx.raw_ty(place))
        }
        ast::Expr::IndexExpr(i) => {
            i.base()
                .is_some_and(|b| matches!(cx.raw_ty(&b).strip_refs(), Ty::Vec(_)))
                && !is_ref(cx, &cx.raw_ty(place))
        }
        // `&mut *r` of an array or alias `r`, `&mut *b` of a Box.
        ast::Expr::PrefixExpr(p) => p.expr().is_some_and(|e| {
            let boxed = cx.sema.type_of_expr(&e).and_then(|t| t.original.as_adt());
            let boxed = boxed.is_some_and(|a| a.name(cx.db).as_str() == "Box");
            cx.local_of_path(&e)
                .is_some_and(|l| boxed || cx.cells.contains(&l) || cx.elem_aliases.contains_key(&l))
        }),
        _ => false,
    }
}

// `let p = &mut s.a;`: `p` is another name for `s.a`.
pub fn alias_let(cx: &mut Cx, ip: &ast::IdentPat, init: &ast::Expr, out: &mut Vec<Stmt>) -> bool {
    let ast::Expr::RefExpr(r) = strip_parens(init) else {
        return false;
    };
    let (Some(place), Some(local)) = (r.expr().map(|e| strip_parens(&e)), cx.sema.to_def(ip))
    else {
        return false;
    };
    if !nameable_place(cx, &place) {
        return false;
    }
    if let ast::Expr::PrefixExpr(_) = &place {
        let alias = place_alias(cx, &place);
        return alias.is_some_and(|a| {
            cx.elem_aliases.insert(local, a);
            true
        });
    }
    name_place(cx, local, &place, out);
    true
}

// `mut g` where `g` guards a number, and nothing ties it to the cell: a write would be lost.
pub fn is_copied_guard(cx: &Cx, ip: &ast::IdentPat) -> bool {
    let p = ast::Pat::IdentPat(ip.clone());
    let adt = cx.sema.type_of_pat(&p).and_then(|t| t.original.as_adt());
    ip.mut_token().is_some()
        && adt.is_some_and(|a| is_guard_name(a.name(cx.db).as_str()))
        && is_mut_ref_cell_ty(&cx.pat_ty(&p))
}

// `c.borrow_mut()` in `&mut *c.borrow_mut()`.
pub fn guard_behind(cx: &Cx, init: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::RefExpr(r) = strip_parens(init) else {
        return None;
    };
    let ast::Expr::PrefixExpr(d) = r.expr()? else {
        return None;
    };
    let guard = d.expr()?;
    let opened = super::std_map::ptr::opened(cx, &guard).is_some();
    (r.mut_token().is_some() && opened && is_guard(cx, &guard)).then_some(guard)
}

fn is_guard_name(name: &str) -> bool {
    matches!(name, "RefMut" | "MutexGuard" | "RwLockWriteGuard")
}

// `let mut g = self.n.lock().unwrap();`: the field is the number itself, and `g` names it.
pub fn guard_let(cx: &mut Cx, ip: &ast::IdentPat, init: &ast::Expr, out: &mut Vec<Stmt>) -> bool {
    let (Some(cell), Some(local)) = (super::std_map::ptr::opened(cx, init), cx.sema.to_def(ip))
    else {
        return false;
    };
    let cell = strip_parens(&cell);
    let p = ast::Pat::IdentPat(ip.clone());
    let written = is_copied_guard(cx, ip) || cx.raw_pat_ty(&p).is_mut_reference();
    if !written
        || !is_mut_ref_cell_ty(&cx.pat_ty(&p))
        || super::std_map::ptr::is_array(cx, &cell).is_some()
        || !matches!(cell, ast::Expr::FieldExpr(_) | ast::Expr::IndexExpr(_))
    {
        return false;
    }
    name_place(cx, local, &cell, out);
    true
}

fn name_place<'db>(
    cx: &mut Cx<'_, 'db>,
    local: Local<'db>,
    place: &ast::Expr,
    out: &mut Vec<Stmt>,
) {
    let mut held = Vec::new();
    hold(cx, place, out, &mut held);
    let alias = match place {
        ast::Expr::IndexExpr(i) if let (Some(base), Some(at)) = (i.base(), i.index()) => {
            let list = expr::lower_expr(cx, &base, out);
            let at = expr::lower_expr(cx, &at, out);
            (render(&list), render(&at), ElemAliasKind::List)
        }
        _ => {
            let place = expr::lower_expr(cx, place, out);
            (render(&place), String::new(), ElemAliasKind::Place)
        }
    };
    release(cx, held);
    cx.elem_aliases.insert(local, alias);
}

// --- pattern bindings -------------------------------------------------------------------------

// A step from a value to the part a pattern binds.
enum Step {
    Some,
    Item(usize, Vec<Ty>),
    Elem(usize),
    Member(String),
    Variant {
        of: ra_ap_hir::Enum,
        payload: super::Payload,
    },
}

// `n` in `if let Some(n) = &mut self.o { *n += 1 }`: a write stores a new Optional in the place.
pub fn pattern_alias(cx: &mut Cx, ip: &ast::IdentPat) -> Option<Alias> {
    let ty = cx.raw_pat_ty(&ast::Pat::IdentPat(ip.clone()));
    if !is_ref(cx, &ty) || pat_is_slot(cx, ip) || !needs_place(cx, ip) {
        return None;
    }
    let (root, mut steps) = steps_to(cx, ip)?;
    for step in &steps {
        if let Step::Variant { of, .. } = step
            && !crate::frontend::is_written(*of)
        {
            ask_for_enum(cx, *of);
            return None;
        }
    }
    let mut alias = match root {
        Root::Place(alias) => alias,
        Root::Matched(scrut) => matched_alias(cx, ip, scrut, &mut steps)?,
    };
    for step in steps.into_iter().rev() {
        let (list, at, kind) = alias;
        let read =
            |list: &str, at: &str, kind: &ElemAliasKind| render(&expr::alias_read(list, at, kind));
        alias = match step {
            Step::Some => (list, at, ElemAliasKind::Some(Box::new(kind))),
            Step::Item(index, ts) => {
                let (slot, whole) = (Box::new(kind), Ty::Tuple(ts));
                (list, at, ElemAliasKind::Field { slot, index, whole })
            }
            Step::Variant { payload, .. } => {
                let slot = Box::new(kind);
                (list, at, ElemAliasKind::Variant { slot, payload })
            }
            Step::Elem(i) => (read(&list, &at, &kind), i.to_string(), ElemAliasKind::List),
            Step::Member(name) => {
                let place = format!("{}.{name}", read(&list, &at, &kind));
                (place, String::new(), ElemAliasKind::Place)
            }
        };
    }
    Some(alias)
}

fn matched_alias(
    cx: &mut Cx,
    ip: &ast::IdentPat,
    mut scrut: ast::Expr,
    steps: &mut Vec<Step>,
) -> Option<Alias> {
    // `match (&mut a, &mut b) { (Some(x), _) => .. }`
    while let ast::Expr::TupleExpr(t) = strip_parens(&scrut) {
        let Some(Step::Item(i, _)) = steps.pop() else {
            return None;
        };
        scrut = t.fields().nth(i)?;
    }
    if repointed_before_use(cx, ip, &scrut) {
        return None;
    }
    if let (ast::Expr::MethodCallExpr(m), Some(Step::Some)) = (&strip_parens(&scrut), steps.last())
        && let Some(alias) = element_alias(cx, m)
    {
        steps.pop();
        return Some(alias);
    }
    place_alias(cx, &scrut)
}

// `match self.slot() { Json::Num(n) => *n += 1, .. }`: names the place the call returns.
// Whether a pattern binds a `&mut` that Java can only write through its place.
fn writes_part(cx: &Cx, p: &ast::Pat) -> bool {
    let idents = p.syntax().descendants().filter_map(ast::IdentPat::cast);
    idents.into_iter().any(|ip| {
        let ty = cx.raw_pat_ty(&ast::Pat::IdentPat(ip.clone()));
        is_ref(cx, &ty) && needs_place(cx, &ip)
    })
}

pub fn scrutinee(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let e = strip_parens(e);
    if !expr::is_call_result(&e) || !is_ref(cx, &cx.raw_ty(&e)) {
        return None;
    }
    let parent = e.syntax().parent()?;
    let written = stmt::matched_pats(&parent, e.syntax())
        .iter()
        .any(|p| writes_part(cx, p));
    if !written {
        return None;
    }
    let alias = if holds(cx, &e) {
        let r = expr::lower_expr_inner(cx, &e, out);
        let name = cx.fresh(&super::name_hint(&e).unwrap_or_else(|| "place".into()));
        out.push(Stmt::new(
            cx.line(e.syntax()),
            StmtKind::Local {
                ty: stored(cx, &cx.raw_ty(&e)).java(),
                name: name.clone(),
                init: Some(r),
            },
        ));
        (name, String::new(), ElemAliasKind::Slot)
    } else {
        stmt::slot_source(cx, &e, &cx.raw_ty(&e).strip_refs().clone(), out)?
    };
    let value = expr::alias_read(&alias.0, &alias.1, &alias.2);
    cx.scrut_aliases.insert(e.syntax().clone(), alias);
    Some(value)
}

// `Some(Json::Num(n)) = self.get_mut(k)`: the value behind the `MutRef` that `option` holds.
pub fn opened(cx: &mut Cx, whole: &ast::Pat, inner: &ast::Pat, option: &Expr) -> Option<Expr> {
    if matches!(inner, ast::Pat::IdentPat(_) | ast::Pat::WildcardPat(_)) {
        return None;
    }
    let mut parent = whole.syntax().parent()?;
    while ast::ParenPat::can_cast(parent.kind()) {
        parent = parent.parent()?;
    }
    let scrut = if let Some(l) = ast::LetExpr::cast(parent.clone()) {
        l.expr()?
    } else if let Some(l) = ast::LetStmt::cast(parent.clone()) {
        l.initializer()?
    } else {
        let arm = ast::MatchArm::cast(parent)?;
        arm.syntax()
            .ancestors()
            .find_map(ast::MatchExpr::cast)?
            .expr()?
    };
    let kept = matches!(cx.raw_ty(&scrut), Ty::Option(t) if is_ref(cx, &t)) && holds(cx, &scrut);
    if !kept {
        return None;
    }
    let place = render(&Expr::call(option.clone(), "get", vec![]));
    let alias = (place.clone(), String::new(), ElemAliasKind::Slot);
    cx.scrut_aliases.insert(inner.syntax().clone(), alias);
    Some(Expr::call(Expr::raw(place), "get", vec![]))
}

// `Cons(x, next) = cur { cur = next; *x = 1; }`: by then `cur` no longer leads to `x`.
fn repointed_before_use(cx: &Cx, ip: &ast::IdentPat, scrut: &ast::Expr) -> bool {
    let mut root = strip_parens(scrut);
    loop {
        root = strip_parens(
            &match &root {
                ast::Expr::FieldExpr(f) => f.expr(),
                ast::Expr::PrefixExpr(p) => p.expr(),
                ast::Expr::RefExpr(r) => r.expr(),
                _ => break,
            }
            .unwrap_or_else(|| root.clone()),
        );
    }
    let (Some(cur), Some(local)) = (cx.local_of_path(&root), cx.sema.to_def(ip)) else {
        return false;
    };
    if !is_ref(cx, &cx.raw_ty(&root)) {
        return false;
    }
    let moved = uses(cx, cur, ip).into_iter().find(|e| {
        let assigned = e.syntax().parent().and_then(ast::BinExpr::cast);
        e.syntax().text_range().start() > ip.syntax().text_range().end()
            && assigned.is_some_and(|b| {
                b.op_kind() == Some(ast::BinaryOp::Assignment { op: None })
                    && b.lhs().is_some_and(|l| l == *e)
            })
    });
    let Some(end) = moved.and_then(|e| Some(e.syntax().parent()?.text_range().end())) else {
        return false;
    };
    uses(cx, local, ip)
        .iter()
        .any(|e| e.syntax().text_range().start() > end)
}

// Written through, or handed on as a `&mut` (`cur = next;`, `Some(x)`).
fn needs_place(cx: &Cx, ip: &ast::IdentPat) -> bool {
    stmt::written_through(cx, ip)
        || cx
            .sema
            .to_def(ip)
            .is_some_and(|l| uses(cx, l, ip).iter().any(|e| wants(cx, e)))
}

// The element `v.get_mut(i)` points at, if there is one.
fn element_alias(cx: &mut Cx, m: &ast::MethodCallExpr) -> Option<Alias> {
    let list_ast = m.receiver()?;
    let ty = cx.raw_ty(&list_ast).strip_refs().clone();
    let name = super::iter::method_name(m);
    if !matches!(name.as_str(), "get_mut" | "first_mut" | "last_mut")
        || !matches!(ty, Ty::Vec(_) | Ty::Map { .. })
        || !expr::stable_place(&list_ast)
    {
        return None;
    }
    let mut none = Vec::new();
    let list = render(&expr::lower_expr(cx, &list_ast, &mut none));
    let at = match name.as_str() {
        "first_mut" => "0".to_string(),
        "last_mut" => format!("{list}.size() - 1"),
        _ => {
            let arg = strip_parens(&m.arg_list()?.args().next()?);
            let key = match &arg {
                ast::Expr::RefExpr(r) => strip_parens(&r.expr()?),
                _ => arg,
            };
            if !matches!(key, ast::Expr::PathExpr(_) | ast::Expr::Literal(_)) {
                return None;
            }
            render(&expr::lower_expr(cx, &key, &mut none))
        }
    };
    let kind = match ty {
        Ty::Vec(_) => ElemAliasKind::List,
        _ => ElemAliasKind::Map,
    };
    none.is_empty().then_some((list, at, kind))
}

enum Root {
    Matched(ast::Expr),
    Place(Alias),
}

// The matched expression, and the steps from it to `ip`, innermost first.
fn steps_to(cx: &Cx, ip: &ast::IdentPat) -> Option<(Root, Vec<Step>)> {
    let mut steps = Vec::new();
    let mut node = ip.syntax().clone();
    loop {
        if let Some(alias) = cx.scrut_aliases.get(&node) {
            return Some((Root::Place(alias.clone()), steps));
        }
        let parent = node.parent()?;
        if let Some(l) = ast::LetStmt::cast(parent.clone()) {
            return Some((Root::Matched(l.initializer()?), steps));
        }
        if let Some(l) = ast::LetExpr::cast(parent.clone()) {
            return Some((Root::Matched(l.expr()?), steps));
        }
        if ast::MatchArm::can_cast(parent.kind()) {
            let m = parent.ancestors().find_map(ast::MatchExpr::cast)?;
            return Some((Root::Matched(m.expr()?), steps));
        }
        if let Some(tp) = ast::TupleStructPat::cast(parent.clone()) {
            let at = tp.fields().position(|f| *f.syntax() == node)?;
            match cx.sema.resolve_path(&tp.path()?)? {
                PathResolution::Def(ModuleDef::EnumVariant(v))
                    if v.name(cx.db).as_str() == "Some" =>
                {
                    steps.push(Step::Some)
                }
                PathResolution::Def(ModuleDef::EnumVariant(v)) => {
                    steps.push(variant_step(cx, v, at, &ast::Pat::TupleStructPat(tp))?)
                }
                PathResolution::Def(ModuleDef::Adt(ra_ap_hir::Adt::Struct(_))) => {
                    steps.push(Step::Member(format!("_{at}")))
                }
                _ => return None,
            }
        } else if let Some(tp) = ast::TuplePat::cast(parent.clone()) {
            let at = tp.fields().position(|f| *f.syntax() == node)?;
            let Ty::Tuple(ts) = cx
                .raw_pat_ty(&ast::Pat::TuplePat(tp.clone()))
                .strip_refs()
                .clone()
            else {
                return None;
            };
            if ts.len() != tp.fields().count() {
                return None;
            }
            steps.push(Step::Item(at, ts));
        } else if let Some(sp) = ast::SlicePat::cast(parent.clone()) {
            let at = sp.pats().position(|f| *f.syntax() == node)?;
            if sp
                .pats()
                .take(at)
                .any(|p| matches!(p, ast::Pat::RestPat(_)))
            {
                return None;
            }
            steps.push(Step::Elem(at));
        } else if let Some(f) = ast::RecordPatField::cast(parent.clone()) {
            let (field, ..) = cx.sema.resolve_record_pat_field(&f)?;
            match field.parent_def(cx.db) {
                ra_ap_hir::Variant::Struct(_) => {
                    let name = field.name(cx.db).as_str().to_string();
                    steps.push(Step::Member(super::escape_keyword(&name)));
                }
                ra_ap_hir::Variant::EnumVariant(v) => {
                    let at = v.fields(cx.db).iter().position(|x| *x == field)?;
                    let rp = parent.ancestors().find_map(ast::RecordPat::cast)?;
                    steps.push(variant_step(cx, v, at, &ast::Pat::RecordPat(rp))?);
                }
                _ => return None,
            }
        } else if !ast::ParenPat::can_cast(parent.kind())
            && !ast::RecordPat::can_cast(parent.kind())
            && !ast::RecordPatFieldList::can_cast(parent.kind())
        {
            return None;
        }
        node = parent;
    }
}

fn variant_step(cx: &Cx, v: ra_ap_hir::EnumVariant, at: usize, p: &ast::Pat) -> Option<Step> {
    let of = v.parent_enum(cx.db);
    if !of.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
        return None;
    }
    let fields = items::java_field_names(cx, &v.fields(cx.db));
    // `A(x, .., y)`: counted from the end.
    let at = match p {
        ast::Pat::TupleStructPat(tp) => {
            let rest = tp.fields().position(|f| matches!(f, ast::Pat::RestPat(_)));
            match rest {
                Some(r) if at > r => at + fields.len() - tp.fields().count(),
                _ => at,
            }
        }
        _ => at,
    };
    let java = items::variant_java_name(cx, v);
    let (ctor, cast) = match cx.raw_pat_ty(p).strip_refs() {
        Ty::Adt { args, .. } if !args.is_empty() => {
            let args: Vec<String> = args.iter().map(Ty::boxed).collect();
            (format!("{java}<>"), format!("{java}<{}>", args.join(", ")))
        }
        _ => (java.clone(), java),
    };
    let payload = super::Payload {
        ctor,
        cast,
        fields,
        at,
        pat: p.syntax().clone(),
        var: None,
    };
    Some(Step::Variant { of, payload })
}

pub fn is_payload(alias: &Alias) -> bool {
    matches!(alias.2, ElemAliasKind::Variant { .. })
}

// `n` of `St::Run { n }`: `java` holds it, unless a lambda reads it (Java wants that one final).
pub fn bind_payload(cx: &mut Cx, ip: &ast::IdentPat, mut alias: Alias, java: &str) {
    if let ElemAliasKind::Variant { payload, .. } = &mut alias.2
        && !cx.binding_captured(ip)
    {
        payload.var = Some(java.to_string());
    }
    if let Some(local) = cx.sema.to_def(ip) {
        cx.elem_aliases.insert(local, alias);
    }
}

// The payload bindings `guard` reads, now living in a copy: (Rust name, old and new Java names).
pub fn guarded_payloads(cx: &mut Cx, guard: &SyntaxNode) -> Vec<(String, String, String, Ty)> {
    let read: Vec<Local> = cx
        .expanded_descendants(guard)
        .into_iter()
        .filter_map(ast::PathExpr::cast)
        .filter_map(|p| cx.local_of_path(&ast::Expr::PathExpr(p)))
        .collect();
    let mut out: Vec<(String, String, String, Ty)> = Vec::new();
    for local in read {
        let Some((_, _, ElemAliasKind::Variant { payload, .. })) = cx.elem_aliases.get(&local)
        else {
            continue;
        };
        let (Some(was), pat, at) = (payload.var.clone(), payload.pat.clone(), payload.at) else {
            continue;
        };
        let rust = local.name(cx.db).as_str().to_string();
        if out.iter().any(|(r, ..)| *r == rust) {
            continue;
        }
        let java = cx.fresh(&was);
        if let Some((_, _, ElemAliasKind::Variant { payload, .. })) =
            cx.elem_aliases.get_mut(&local)
        {
            payload.var = Some(java.clone());
        }
        if let Some(parts) = cx.variant_parts.get_mut(&pat) {
            parts[at] = Some(java.clone());
        }
        let ty = cx.local_ty(local).strip_refs().clone();
        out.push((rust, was, java, ty));
    }
    out
}

// A guard tested before `java` is declared reads the field itself: the aliases to restore after.
pub fn read_early<'db>(cx: &mut Cx<'_, 'db>, java: &str, value: &str) -> Vec<(Local<'db>, Alias)> {
    let hidden: Vec<(Local<'db>, Alias)> = cx
        .elem_aliases
        .iter()
        .filter(|(_, a)| {
            matches!(&a.2, ElemAliasKind::Variant { payload, .. } if payload.var.as_deref() == Some(java))
        })
        .map(|(l, a)| (*l, a.clone()))
        .collect();
    for (local, _) in &hidden {
        let early = (value.to_string(), String::new(), ElemAliasKind::Place);
        cx.elem_aliases.insert(*local, early);
    }
    hidden
}

// How Java reads and writes the place `e` names, when naming it again and again is free.
pub(super) fn place_alias(cx: &mut Cx, e: &ast::Expr) -> Option<Alias> {
    let e = strip_parens(e);
    match &e {
        ast::Expr::RefExpr(r) => return place_alias(cx, &r.expr()?),
        ast::Expr::PrefixExpr(p) if p.op_kind() == Some(ast::UnaryOp::Deref) => {
            return place_alias(cx, &p.expr()?);
        }
        // `o.as_mut().filter(|n| **n > 1)` is `o` itself or nothing.
        ast::Expr::MethodCallExpr(m)
            if matches!(
                super::iter::method_name(m).as_str(),
                "as_mut" | "as_deref_mut" | "filter"
            ) =>
        {
            return place_alias(cx, &m.receiver()?);
        }
        // `match &mut *x.borrow_mut() { .. }`
        ast::Expr::MethodCallExpr(_) if is_guard(cx, &e) => {
            let mut none = Vec::new();
            let v = expr::lower_expr_inner(cx, &e, &mut none);
            let place = matches!(v, Expr::Name(_) | Expr::Raw(_) | Expr::Field(..));
            return (none.is_empty() && place)
                .then(|| (render(&v), String::new(), ElemAliasKind::Place));
        }
        _ => {}
    }
    if let Some(alias) = cx.scrut_aliases.get(e.syntax()) {
        return Some(alias.clone());
    }
    if !expr::stable_place(&e) {
        return None;
    }
    let mut none = Vec::new();
    if holds(cx, &e) && is_ref(cx, &cx.raw_ty(&e)) {
        let r = raw(cx, &e, &mut none);
        return Some((render(&r), String::new(), ElemAliasKind::Slot));
    }
    if let Some(l) = cx.local_of_path(&e) {
        if let Some(alias) = cx.elem_aliases.get(&l) {
            return Some(alias.clone());
        }
        // A `&mut` held as a plain Java value can't be written back.
        if is_ref(cx, &cx.raw_ty(&e)) && !cx.cells.contains(&l) {
            return None;
        }
    }
    if let ast::Expr::FieldExpr(f) = &e
        && let whole @ (Ty::Tuple(_) | Ty::Range { .. }) =
            cx.raw_ty(&f.expr()?).strip_refs().clone()
    {
        let index = match &*f.name_ref()?.text() {
            "start" => 0,
            "end" => 1,
            n => n.parse().ok()?,
        };
        let (list, at, kind) = place_alias(cx, &f.expr()?)?;
        let slot = Box::new(kind);
        return Some((list, at, ElemAliasKind::Field { slot, index, whole }));
    }
    if let ast::Expr::IndexExpr(i) = &e
        && matches!(cx.raw_ty(&i.base()?).strip_refs(), Ty::Vec(_))
    {
        let list = expr::lower_expr(cx, &i.base()?, &mut none);
        let at = expr::lower_expr(cx, &i.index()?, &mut none);
        return none
            .is_empty()
            .then(|| (render(&list), render(&at), ElemAliasKind::List));
    }
    // Not `lower_expr`: that would make the `MutRef` this alias is for.
    let place = expr::lower_expr_inner(cx, &e, &mut none);
    none.is_empty()
        .then(|| (render(&place), String::new(), ElemAliasKind::Place))
}

pub fn is_borrowed_place(e: &ast::Expr) -> bool {
    matches!(strip_parens(e), ast::Expr::RefExpr(r) if r.expr().is_some_and(|i| expr::stable_place(&i)))
}

// --- arguments --------------------------------------------------------------------------------

// The place behind a `&mut i32` argument no array holds: `r`, `self.n`, `&mut *r`, `g.at(0)`.
pub fn passed_on(cx: &Cx, a: &ast::Expr) -> Option<ast::Expr> {
    if !is_ref(cx, &cx.raw_ty(a)) || wants(cx, a) {
        return None;
    }
    let a = strip_parens(a);
    let target = match &a {
        ast::Expr::RefExpr(r) => {
            let inner = strip_parens(&r.expr()?);
            match reborrowed(&inner) {
                Some(x) => strip_parens(&x),
                None if is_ref(cx, &cx.raw_ty(&inner)) => inner,
                None => return None,
            }
        }
        _ => a.clone(),
    };
    let alias = cx
        .local_of_path(&target)
        .is_some_and(|l| cx.elem_aliases.contains_key(&l));
    (alias || holds(cx, &target)).then_some(target)
}

// --- enums and `&mut self` ----------------------------------------------------------------------

fn ask_for_enum(cx: &Cx, e: ra_ap_hir::Enum) {
    let local = e.module(cx.db).krate(cx.db).origin(cx.db).is_local();
    if local && !cx.learned.borrow().enums.contains(&e) {
        cx.learned.borrow_mut().enums.push(e);
    }
}

// What to say about a write through `target` that Java would lose.
pub fn lost_write(cx: &Cx, target: &ast::Expr) -> &'static str {
    let bound = cx
        .local_of_path(target)
        .and_then(|l| l.primary_source(cx.db).into_ident_pat())
        .and_then(|ip| steps_to(cx, &ip));
    let root = match bound {
        Some((Root::Matched(e), _)) => strip_parens(&e),
        _ => strip_parens(target),
    };
    let own = cx.local_of_path(&root).is_some_and(|l| l.is_self(cx.db));
    match own && cx.self_name == "this" {
        true => "a trait method that changes its `self` enum (Java can't replace `this`)",
        false => "writing through a `&mut` binding to a value Java can't share",
    }
}

// `*s = St::Done;`, `mem::take(s)`: from the next round on, a `&mut St` is one Java can't share.
pub fn note_enum_write(cx: &Cx, lhs: &ast::Expr) {
    let mut e = strip_parens(lhs);
    while let Some(inner) = reborrowed(&e) {
        e = strip_parens(&inner);
    }
    let Some(t) = cx.sema.type_of_expr(&e).map(|t| t.original) else {
        return;
    };
    let guarded = match super::std_map::ptr::opened(cx, &e) {
        Some(cell) => super::std_map::ptr::seen_elsewhere(cx, &cell),
        None => true,
    };
    let mut t = match is_guard(cx, &e) && guarded {
        true => match t.type_arguments().next() {
            Some(held) => held,
            None => return,
        },
        false if t.is_mutable_reference() => t.strip_references(),
        false => return,
    };
    while t.as_adt().is_some_and(|a| a.name(cx.db).as_str() == "Box") {
        let inner = t.type_arguments().next();
        let Some(inner) = inner else { return };
        t = inner;
    }
    if let Some(ra_ap_hir::Adt::Enum(e)) = t.as_adt() {
        ask_for_enum(cx, e);
    }
    // `*x = v` with `x: &mut T`: in this function a `&mut T` needs its place.
    if t.as_type_param(cx.db).is_some()
        && let Some(f) = cx.fn_def
        && !cx.learned.borrow().slot_fns.contains(&f)
    {
        cx.learned.borrow_mut().slot_fns.push(f);
    }
}

// `fn step(&mut self)` on a value Java can't share is a static method taking `self` in an array.
pub fn takes_cell(cx: &Cx, f: Function) -> bool {
    let Some(AssocItemContainer::Impl(imp)) = f.as_assoc_item(cx.db).map(|a| a.container(cx.db))
    else {
        return false;
    };
    let ty = imp.self_ty(cx.db);
    // The methods of an interface can't be static: a trait impl on the crate's own enum isn't one.
    let own = ty
        .as_adt()
        .is_some_and(|a| a.module(cx.db).krate(cx.db).origin(cx.db).is_local());
    is_local_fn(cx, f)
        && !(own && imp.trait_(cx.db).is_some())
        && f.self_param(cx.db)
            .is_some_and(|s| s.access(cx.db) == ra_ap_hir::Access::Exclusive)
        && is_mut_ref_cell_ty(&cx.convert(&ty))
}

// Like `takes_cell`, but as a `MutRef`: `f` hands out something inside its `self`.
pub fn self_by_ref(cx: &Cx, f: Function) -> bool {
    takes_cell(cx, f) && by_ref(cx, f, None)
}

// `s` in `s.step()`.
pub fn is_cell_receiver(cx: &Cx, path: &SyntaxNode) -> bool {
    path.parent()
        .and_then(ast::MethodCallExpr::cast)
        .filter(|m| m.receiver().is_some_and(|r| r.syntax() == path))
        .and_then(|m| cx.sema.resolve_method_call(&m))
        .is_some_and(|f| takes_cell(cx, f))
}

// The array to pass for `recv` in `recv.step()`.
pub fn receiver(cx: &mut Cx, f: Function, recv: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    if self_by_ref(cx, f) {
        let recv = strip_parens(recv);
        return match is_ref(cx, &cx.raw_ty(&recv)) {
            true => make(cx, &recv, out),
            false => of_place(cx, &recv, out),
        };
    }
    if let Some(cell) = guarded(cx, recv, out) {
        return cell;
    }
    let place = strip_parens(recv);
    let place = match &place {
        ast::Expr::RefExpr(r) => r.expr().map_or(place.clone(), |i| strip_parens(&i)),
        _ => place,
    };
    let place = reborrowed(&place).map_or(place, |i| strip_parens(&i));
    if let Some(cell) = cx.cell_path(&place) {
        return Expr::name(cell);
    }
    let ty = cx.raw_ty(&place);
    if !is_ref(cx, &ty) && expr::is_temporary(&place) {
        let elem = ty.strip_refs().java();
        let raw = elem.split('<').next().unwrap_or(&elem).to_string();
        let v = expr::lower_expr(cx, &place, out);
        return Expr::raw(format!("new {raw}[]{{{}}}", render(&v)));
    }
    let known = !is_ref(cx, &ty)
        || holds(cx, &place)
        || cx
            .local_of_path(&place)
            .is_some_and(|l| cx.elem_aliases.contains_key(&l));
    if !known && expr::is_call_result(&place) {
        let mut held = Vec::new();
        pin_locals(cx, &place, out, &mut held);
        let alias = stmt::slot_source(cx, &place, &ty.strip_refs().clone(), out);
        release(cx, held);
        if let Some(cell) = alias.and_then(|a| through_alias(cx, recv.syntax(), &a, &ty, out)) {
            return cell;
        }
    }
    let cell = match known {
        true => expr::write_back_cell(cx, recv.syntax(), &place, out),
        false => None,
    };
    cell.unwrap_or_else(|| cx.unsupported(recv.syntax(), "a `&mut self` call on this value"))
}

// `x.borrow_mut().step()`, `m.lock().unwrap().step()`
fn guarded(cx: &mut Cx, recv: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let guard = strip_parens(recv);
    if !expr::is_call_result(&guard) || !is_guard(cx, &guard) {
        return None;
    }
    let value = expr::lower_expr(cx, &guard, out);
    let text = render(&value);
    if let Some(array) = text.strip_suffix("[0]") {
        return Some(Expr::name(array));
    }
    let alias = (text, String::new(), ElemAliasKind::Place);
    let ty = cx.ty(&guard);
    let place = matches!(value, Expr::Name(_) | Expr::Raw(_) | Expr::Field(..));
    match place.then(|| through_alias(cx, recv.syntax(), &alias, &ty, out)) {
        Some(cell) => cell,
        None => Some(cx.unsupported(recv.syntax(), "a `&mut self` call on this borrowed value")),
    }
}

pub fn is_guard(cx: &Cx, e: &ast::Expr) -> bool {
    let adt = cx.sema.type_of_expr(e).and_then(|t| t.original.as_adt());
    adt.is_some_and(|a| is_guard_name(a.name(cx.db).as_str()))
}

// `*shared.borrow_mut() = St::Done;` on an `Rc<RefCell<St>>`: shared as an array from now on.
pub fn note_shared_write(cx: &Cx, cell: &ast::Expr) {
    let mut t = cx.sema.type_of_expr(cell).map(|t| t.original);
    while let Some(ty) = t {
        if let Some(ra_ap_hir::Adt::Enum(e)) = ty.strip_references().as_adt()
            && e.module(cx.db).krate(cx.db).origin(cx.db).is_local()
        {
            ask_for_enum(cx, e);
            return;
        }
        t = ty.strip_references().type_arguments().next();
    }
}

// `v.iter_mut().map(|t| step(t))`: `t` is only the value, and `step` takes an array.
pub fn has_no_place(cx: &Cx, a: &ast::Expr) -> bool {
    let Some(l) = cx.local_of_path(a).filter(|_| is_ref(cx, &cx.raw_ty(a))) else {
        return false;
    };
    parameter_of(cx, a).is_some_and(|(_, _, ty)| is_ref(cx, &ty))
        && !cx.cells.contains(&l)
        && !cx.elem_aliases.contains_key(&l)
        && !cx.builders.contains(&l)
        && !cx.returned_params.contains(&l)
        && !is_slot(cx, l)
}

// `f(x)` with `f: impl Fn(&mut i32)`
pub fn calls_closure(cx: &Cx, a: &ast::Expr) -> bool {
    let Some(args) = a.syntax().parent().and_then(ast::ArgList::cast) else {
        return false;
    };
    let callee = args
        .syntax()
        .parent()
        .and_then(ast::CallExpr::cast)
        .and_then(|c| c.expr());
    let at = args.args().position(|x| x.syntax() == a.syntax());
    let (Some(callee), Some(at)) = (callee, at) else {
        return false;
    };
    matches!(cx.ty(&callee).strip_refs(), Ty::Fn { params, .. } if params.get(at).is_some_and(|t| is_ref(cx, t)))
}

// Whether the closure's parameter `at` takes a one-element array: std's callers only have values.
pub fn closure_takes_cell(cx: &Cx, c: &ast::ClosureExpr, at: usize, ip: &ast::IdentPat) -> bool {
    if !is_ref(cx, &cx.raw_pat_ty(&ast::Pat::IdentPat(ip.clone()))) {
        return false;
    }
    let e = ast::Expr::ClosureExpr(c.clone());
    if let Some((_, ty)) = super::visitors::target(cx, &e)
        && let Ty::Fn { params, .. } = ty.strip_refs()
    {
        return params.get(at).is_some_and(|t| is_ref(cx, t));
    }
    let Some(call) = e
        .syntax()
        .parent()
        .and_then(ast::ArgList::cast)
        .and_then(|a| a.syntax().parent())
    else {
        return true;
    };
    // `Box::new(|n| *n += 1)`
    ast::CallExpr::cast(call).is_some_and(|c| {
        call_target(cx, &ast::Expr::CallExpr(c)).is_some_and(|f| f.name(cx.db).as_str() == "new")
    })
}

// `m.entry(k).or_default().step()`: an array holding the entry, put back after the call.
fn through_alias(
    cx: &mut Cx,
    node: &SyntaxNode,
    (list, at, kind): &Alias,
    ty: &Ty,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let line = cx.line(node);
    let elem = ty.strip_refs().java();
    let raw = elem.split('<').next().unwrap_or(&elem).to_string();
    let current = render(&expr::alias_read(list, at, kind));
    let name = cx.fresh("cell");
    let back = expr::alias_write(cx, list, at, kind, Expr::raw(format!("{name}[0]")))?;
    let init = match raw == elem {
        true => format!("{{{current}}}"),
        false => format!("new {raw}[]{{{current}}}"),
    };
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: format!("{elem}[]"),
            name: name.clone(),
            init: Some(Expr::raw(init)),
        },
    ));
    cx.write_backs.push(Stmt::new(line, StmtKind::Expr(back)));
    Some(Expr::name(name))
}
