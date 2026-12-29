// Std Box/Rc/Arc/RefCell/Cell/Weak.

use ra_ap_hir::PathResolution;
use ra_ap_syntax::SyntaxNode;
use ra_ap_syntax::{
    AstNode, ast, ast::HasArgList, ast::HasGenericParams, ast::HasName, ast::HasTypeBounds,
};

use super::*;
use crate::lower::{calls, is_array_cell_ty, is_cell_value_ty, strip_parens};

// ---- representation --------------------------------------------------------------------------

// What `Cell`/`RefCell` hold, seeing through references and `Rc`/`Arc`/`Box`/`Pin`.
// `shared` marks `Rc`/`Arc`/`&`, whose copy must alias the same cell.
fn wrapper<'db>(cx: &Cx<'_, 'db>, ty: &ra_ap_hir::Type<'db>) -> Option<(Ty, bool)> {
    let mut t = ty.clone();
    let mut shared = false;
    loop {
        if t.is_reference() {
            shared = true;
            t = t.as_reference()?.0;
            continue;
        }
        let adt = t.as_adt()?;
        match adt.name(cx.db).as_str() {
            "Rc" | "Arc" => shared = true,
            "Box" | "Pin" | "ManuallyDrop" => {}
            "Cell" | "RefCell" | "Mutex" | "RwLock" => {
                let inner = t.type_arguments().next()?;
                return Some((cx.convert(&inner), shared));
            }
            name => {
                let first = t.type_arguments().next().map(|a| cx.convert(&a));
                return crate::ty::atomic_inner(name, first).map(|inner| (inner, shared));
            }
        }
        let next = t.type_arguments().next()?;
        t = next;
    }
}

// `Mutex`/`RwLock` are `RefCell`s: one thread runs at a time (see `thread_helpers.java`).
fn is_lock_owner(owner: &str) -> bool {
    matches!(owner, "Mutex" | "RwLock")
}

fn is_atomic_owner(owner: &str) -> bool {
    owner == "Atomic"
        || (owner.starts_with("Atomic") && crate::ty::atomic_inner(owner, None).is_some())
}

// The cell behind a guard binding of a number (`let g = c.borrow_mut()`, `m.lock().unwrap()`):
// the binding must alias the array, or writes through it would change a copy.
pub fn guard_source(cx: &Cx, init: &ast::Expr) -> Option<(ast::Expr, Ty)> {
    let ty = cx.sema.type_of_expr(init)?.original;
    let mut guard = ty.as_adt()?.name(cx.db);
    if guard.as_str() == "Result" {
        guard = ty.type_arguments().next()?.as_adt()?.name(cx.db);
    }
    if !matches!(
        guard.as_str(),
        "Ref" | "RefMut" | "MutexGuard" | "RwLockReadGuard" | "RwLockWriteGuard"
    ) {
        return None;
    }
    lock_source(cx, init)
}

// `m.lock()`, `c.try_borrow_mut()`: Java has no poisoning and no borrow flags.
pub fn never_fails(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    let name = method_name(m);
    let tried = matches!(
        name.as_str(),
        "try_lock" | "try_read" | "try_write" | "try_borrow" | "try_borrow_mut"
    );
    let std = cx
        .sema
        .resolve_method_call(m)
        .is_some_and(|f| !calls::is_local_fn(cx, f));
    std && (tried || matches!(name.as_str(), "lock" | "read" | "write") && is_lock_call(cx, m))
}

// What the guard of such a call leads to.
pub fn held_by(cx: &mut Cx, m: &ast::MethodCallExpr, out: &mut Vec<Stmt>) -> Option<Expr> {
    lower_cell_op(
        cx,
        m.syntax(),
        "RefCell::borrow_mut",
        &m.receiver()?,
        &[],
        out,
    )
}

// The cell a `.lock().unwrap()` / `.borrow_mut()` expression opens, if it is a Java array.
pub(super) fn lock_source(cx: &Cx, init: &ast::Expr) -> Option<(ast::Expr, Ty)> {
    let recv = opened(cx, init)?;
    let inner = is_array(cx, &recv)?;
    // A binding of such a cell, however it was bound, is the array.
    let path = matches!(strip_parens(&recv), ast::Expr::PathExpr(_));
    (path || is_handle(cx, &recv)).then_some((recv, inner))
}

// `c` in `c.borrow_mut()` and `c.lock().unwrap()`.
pub fn opened(cx: &Cx, init: &ast::Expr) -> Option<ast::Expr> {
    let mut call = match strip_parens(init) {
        ast::Expr::MethodCallExpr(m) => m,
        _ => return None,
    };
    let taken = method_name(&call);
    if matches!(taken.as_str(), "unwrap" | "expect" | "unwrap_or_else") {
        call = match call.receiver().map(|r| strip_parens(&r)) {
            Some(ast::Expr::MethodCallExpr(m)) => m,
            _ => return None,
        };
    }
    if !matches!(
        method_name(&call).as_str(),
        "borrow"
            | "borrow_mut"
            | "lock"
            | "read"
            | "write"
            | "try_lock"
            | "try_read"
            | "try_write"
            | "try_borrow"
            | "try_borrow_mut"
    ) {
        return None;
    }
    let own = cx.sema.resolve_method_call(&call);
    call.receiver()
        .filter(|_| own.is_some_and(|f| !calls::is_local_fn(cx, f)))
}

// Whether others reach `cell` too, so that `c = value` would only re-point one Java variable.
pub fn seen_elsewhere(cx: &Cx, cell: &ast::Expr) -> bool {
    let cell = strip_parens(cell);
    let Some(t) = cx.sema.type_of_expr(&cell).map(|t| t.original) else {
        return false;
    };
    if t.is_reference() || wrapper(cx, &t).is_some_and(|(_, shared)| shared) {
        return true;
    }
    let Some(name) = cx.local_of_path(&cell).map(|l| l.name(cx.db)) else {
        return false;
    };
    let body = cell.syntax().ancestors().filter_map(ast::Fn::cast).last();
    body.is_some_and(|f| {
        f.syntax()
            .descendants()
            .filter_map(ast::RefExpr::cast)
            .filter_map(|r| r.expr())
            .any(|e| e.syntax().text() == name.as_str())
    })
}

// `m.lock()` / `rw.read()`: the guard is the contents, and the `LockResult` is never an `Err`.
pub(crate) fn is_lock_call(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    if super::sync::wait_call(cx, &ast::Expr::MethodCallExpr(m.clone())).is_some() {
        return true;
    }
    matches!(
        method_name(m).as_str(),
        "lock" | "read" | "write" | "into_inner" | "get_mut"
    ) && m.receiver().is_some_and(|r| {
        cx.sema
            .type_of_expr(&r)
            .is_some_and(|t| lock_like(cx, &t.original))
    })
}

fn lock_like(cx: &Cx, ty: &ra_ap_hir::Type<'_>) -> bool {
    let mut t = ty.clone();
    loop {
        if t.is_reference() {
            let Some((inner, _)) = t.as_reference() else {
                return false;
            };
            t = inner;
            continue;
        }
        let Some(adt) = t.as_adt() else { return false };
        match adt.name(cx.db).as_str() {
            "Rc" | "Arc" | "Box" | "Pin" => {}
            "Mutex" | "RwLock" => return true,
            _ => return false,
        }
        let Some(next) = t.type_arguments().next() else {
            return false;
        };
        t = next;
    }
}

// The contents of a `Cell<T>`/`RefCell<T>` whose Java representation is a one-element array:
// locals, parameters, returns and `Rc`-shared values, but not bare `Cell` fields (plain Java fields).
pub fn array_cell<'db>(cx: &Cx<'_, 'db>, ty: &ra_ap_hir::Type<'db>) -> Option<Ty> {
    let (inner, _) = wrapper(cx, ty)?;
    is_array_cell_ty(&inner).then_some(inner)
}

// `t.0`: a cell in a tuple is an array even when nothing shares it (Java tuples can't change).
fn tuple_field_of(cx: &Cx, e: &ast::Expr) -> bool {
    match strip_parens(e) {
        ast::Expr::FieldExpr(f) => f
            .expr()
            .is_some_and(|b| matches!(cx.ty(&b).strip_refs(), Ty::Tuple(_))),
        _ => false,
    }
}

// The array behind an expression, if its Java value is a cell array.
pub fn is_array(cx: &Cx, e: &ast::Expr) -> Option<Ty> {
    let t = cx.sema.type_of_expr(e)?.original.clone();
    if matches!(strip_parens(e), ast::Expr::FieldExpr(_)) {
        let (inner, shared) = wrapper(cx, &t)?;
        return ((shared || tuple_field_of(cx, e)) && is_array_cell_ty(&inner))
            .then(|| kept(cx.raw_ty(e)));
    }
    array_cell(cx, &t).map(|_| kept(cx.raw_ty(e)))
}

// The contents' type, from the type of the cell.
fn kept(cell: Ty) -> Ty {
    match cell.strip_refs() {
        Ty::CellArray(t) => (**t).clone(),
        t => t.clone(),
    }
}

// The array declared for a `let` binding or parameter (`Cell<i32>` -> `int[]`).
pub fn array_cell_pat(cx: &Cx, p: &ast::IdentPat) -> Option<Ty> {
    let p = ast::Pat::IdentPat(p.clone());
    array_cell(cx, &cx.sema.type_of_pat(&p)?.original).map(|_| kept(cx.raw_pat_ty(&p)))
}

// `let r = &mut x;`: the binding is itself the one-element array of `x`.
pub fn ref_mut_pat(cx: &Cx, p: &ast::IdentPat) -> Option<Ty> {
    let Ty::Ref {
        mutable: true,
        inner,
    } = cx.raw_pat_ty(&ast::Pat::IdentPat(p.clone()))
    else {
        return None;
    };
    let inner = *inner;
    crate::lower::is_mut_ref_cell_ty(&inner).then_some(inner)
}

pub fn array_cell_type_ref(cx: &Cx, t: &ast::Type) -> Option<Ty> {
    array_cell(cx, &cx.sema.resolve_type(t)?).map(|_| kept(cx.type_ref(t)))
}

// The array in a field `total: Rc<Cell<i32>>`; a bare `Cell<i32>` field is the number itself.
pub fn array_cell_field(cx: &Cx, t: &ast::Type) -> Option<Ty> {
    let (inner, shared) = wrapper(cx, &cx.sema.resolve_type(t)?)?;
    (shared && is_array_cell_ty(&inner)).then(|| kept(cx.type_ref(t)))
}

// The array a function returns, if its return type is a cell.
pub fn array_cell_ret(cx: &Cx, f: &ast::Fn) -> Option<Ty> {
    let rt = f.ret_type()?;
    array_cell_type_ref(cx, &rt.ty()?)
}

// `dyn Fn`/`impl Fn` bounds: the functional interface a generic parameter stands for.
pub fn fn_bounds(cx: &Cx, f: &ast::Fn) -> Vec<(String, Ty)> {
    let bound_ty = |bound: &ast::TypeBound| -> Option<Ty> {
        let ty = bound.ty()?;
        let s = ty.syntax().text().to_string();
        (s.starts_with("Fn") || s.starts_with("dyn Fn")).then(|| cx.type_ref(&ty))
    };
    let mut result = Vec::new();
    if let Some(params) = f.generic_param_list() {
        for gp in params.generic_params() {
            let ast::GenericParam::TypeParam(tp) = gp else {
                continue;
            };
            let Some(name) = tp.name() else { continue };
            if let Some(bounds) = tp.type_bound_list() {
                for bound in bounds.bounds() {
                    if let Some(ty) = bound_ty(&bound) {
                        result.push((name.text().to_string(), ty));
                    }
                }
            }
        }
    }
    if let Some(clause) = f.where_clause() {
        for pred in clause.predicates() {
            let Some(ast::Type::PathType(pt)) = pred.ty() else {
                continue;
            };
            let Some(path) = pt.path() else { continue };
            if let Some(bounds) = pred.type_bound_list() {
                for bound in bounds.bounds() {
                    if let Some(ty) = bound_ty(&bound) {
                        result.push((path.syntax().text().to_string(), ty));
                    }
                }
            }
        }
    }
    result
}

fn first_arg(c: &ast::CallExpr) -> Option<ast::Expr> {
    c.arg_list()?.args().next()
}

fn local_key(cx: &Cx, c: &ast::CallExpr) -> String {
    let Some(ast::Expr::PathExpr(pe)) = c.expr() else {
        return String::new();
    };
    let Some(path) = pe.path() else {
        return String::new();
    };
    match cx.sema.resolve_path(&path) {
        Some(PathResolution::Def(ModuleDef::Function(f))) if !calls::is_local_fn(cx, f) => {
            calls::std_fn_key(cx, f)
        }
        _ => String::new(),
    }
}

fn method_key(cx: &Cx, m: &ast::MethodCallExpr) -> String {
    match cx.sema.resolve_method_call(m) {
        Some(f) if !calls::is_local_fn(cx, f) => calls::std_fn_key(cx, f),
        _ => String::new(),
    }
}

// Whether `e` hands out the array itself (a shared handle) rather than a copy of the contents.
pub fn is_handle(cx: &Cx, e: &ast::Expr) -> bool {
    match strip_parens(e) {
        ast::Expr::RefExpr(r) => r.expr().is_some_and(|i| is_handle(cx, &i)),
        ast::Expr::PathExpr(_) => cx.handle_path(e).is_some() || cx.cell_path(e).is_some(),
        ast::Expr::FieldExpr(_) => is_array(cx, e).is_some(),
        // `cells[i]` of a `Vec<Rc<RefCell<i32>>>`: the list holds the arrays themselves.
        ast::Expr::IndexExpr(ix) => ix.base().is_some_and(|b| match cx.ty(&b).strip_refs() {
            Ty::Vec(t) | Ty::Map { v: t, .. } => matches!(**t, Ty::CellArray(_)),
            _ => false,
        }),
        ast::Expr::CallExpr(c) => match local_key(cx, &c).as_str() {
            "Rc::clone" | "Arc::clone" | "Rc::new" | "Arc::new" | "Box::new" | "Pin::new" => {
                first_arg(&c).is_some_and(|a| is_handle(cx, &a))
            }
            k if k.starts_with("Cell::") || k.starts_with("RefCell::") => {
                matches!(k, "Cell::new" | "RefCell::new")
            }
            _ => true,
        },
        ast::Expr::MethodCallExpr(m) => match method_key(cx, &m).as_str() {
            "Rc::clone" | "Arc::clone" => m.receiver().is_some_and(|r| is_handle(cx, &r)),
            "Cell::clone" | "RefCell::clone" => false,
            _ => true,
        },
        _ => false,
    }
}

// The value for a `T[]` cell slot: the expression itself when it is already the array.
pub fn as_handle(cx: &Cx, e: &ast::Expr, v: Expr, inner: &Ty) -> Expr {
    if is_handle(cx, e) {
        return v;
    }
    new_array(inner, &v)
}

// Java can't create an `Optional<Integer>[]`, only an `Optional[]`.
fn new_array(inner: &Ty, v: &Expr) -> Expr {
    let java = inner.java();
    let raw = java.split('<').next().unwrap_or(&java);
    Expr::raw(format!("new {raw}[]{{{}}}", render(v)))
}

// The cell's contents: `x[0]` for an array cell, the value itself for a Java object.
pub fn contents(cx: &Cx, recv: &ast::Expr, v: Expr) -> Expr {
    match is_array(cx, recv) {
        Some(_) => Expr::raw(format!("{}[0]", render(&v))),
        None => v,
    }
}

// A bare `Cell`/`RefCell` field is a plain Java field, so it cannot be shared by reference.
pub fn bare_cell_field(cx: &Cx, e: &ast::Expr) -> bool {
    if !matches!(
        strip_parens(e),
        ast::Expr::FieldExpr(_) | ast::Expr::IndexExpr(_)
    ) {
        return false;
    }
    let Some(t) = cx.sema.type_of_expr(e) else {
        return false;
    };
    let Some((inner, shared)) = wrapper(cx, &t.original.clone()) else {
        return false;
    };
    !shared && !tuple_field_of(cx, e) && is_array_cell_ty(&inner)
}

// Debug/Display of a `Cell`/`RefCell` value itself (`Cell { value: 5 }` in Rust).
pub fn cell_value_type<'db>(cx: &Cx<'_, 'db>, ty: &ra_ap_hir::Type<'db>) -> bool {
    wrapper(cx, ty).is_some()
}

pub fn cell_value(cx: &Cx, e: &ast::Expr) -> bool {
    cx.sema
        .type_of_expr(e)
        .is_some_and(|t| cell_value_type(cx, &t.original.clone()))
}

// The contents of a cell-array operand (`c == d` compares the values, not the arrays).
pub fn content_value(cx: &Cx, e: &ast::Expr, v: Expr) -> Expr {
    if cx.handle_path(e).is_some() || (is_array(cx, e).is_some() && is_handle(cx, e)) {
        contents(cx, e, v)
    } else {
        v
    }
}

// A `Cell::new` stored straight into a field keeps the field's plain representation.
fn plain_slot(node: &SyntaxNode) -> bool {
    let mut node = node.clone();
    loop {
        let Some(parent) = node.parent() else {
            return false;
        };
        if ast::ParenExpr::can_cast(parent.kind()) {
            node = parent;
            continue;
        }
        if ast::RecordExprField::can_cast(parent.kind()) {
            return true;
        }
        if let Some(b) = ast::BinExpr::cast(parent) {
            let our_range = node.text_range();
            let is_rhs = b
                .rhs()
                .is_some_and(|r| r.syntax().text_range() == our_range);
            return is_rhs
                && b.op_kind()
                    .is_some_and(|op| matches!(op, ast::BinaryOp::Assignment { .. }))
                && b.lhs().is_some_and(|l| {
                    matches!(l, ast::Expr::FieldExpr(_) | ast::Expr::IndexExpr(_))
                });
        }
        return false;
    }
}

// ---- the hook for free functions (`Cell::new`, `Rc::clone`, ...) -----------------------------

pub(super) fn fn_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    ret: &Ty,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let (owner, name) = key.split_once("::")?;
    if name == "default" {
        let made = ast::Expr::CallExpr(c.clone());
        let t = cx.sema.type_of_expr(&made)?.original;
        if let Some(list) = crate::lower::items::array_default(cx, &t) {
            return Some(Expr::raw(list));
        }
        if array_cell(cx, &t).is_some() {
            let inner = kept(cx.raw_ty(&made));
            let zero = default_value_cx(cx, &inner);
            return Some(
                match plain_slot(c.syntax()) && wrapper(cx, &t).is_some_and(|w| !w.1) {
                    true => zero,
                    false => new_array(&inner, &zero),
                },
            );
        }
        return matches!(
            owner,
            "Rc" | "Arc" | "Box" | "Cell" | "RefCell" | "Mutex" | "RwLock"
        )
        .then(|| default_value_cx(cx, ret));
    }
    let owner = if is_lock_owner(owner) || is_atomic_owner(owner) {
        "RefCell"
    } else {
        owner
    };
    if !matches!(
        owner,
        "Cell" | "RefCell" | "Rc" | "Arc" | "Weak" | "Box" | "Pin"
    ) {
        return None;
    }
    let _ = ret;
    let args = arg_asts(c);
    let _line = cx.line(c.syntax());
    match (owner, name) {
        ("Cell" | "RefCell", "new") => {
            let a = args.first()?;
            let v = expr::lower_expr(cx, a, out);
            let inner = cx.ty(a);
            if is_array_cell_ty(&inner) && !plain_slot(c.syntax()) {
                return Some(new_array(&inner, &v));
            }
            Some(v)
        }
        // `Rc::from`, `Box::from` of a `&str`/slice: the value is its own representation.
        ("Rc" | "Arc" | "Box", "from") => args.first().map(|a| expr::lower_expr(cx, a, out)),
        ("Rc" | "Arc" | "Box", "from_iter") => {
            let v = expr::lower_expr(cx, args.first()?, out);
            Some(Expr::New {
                ty: "ArrayList<>".into(),
                args: vec![v],
            })
        }
        ("Rc" | "Arc" | "Weak", _) => Some(lower_rc(cx, c.syntax(), key, &args, out)),
        ("Box" | "Pin", _) => Some(lower_rc(cx, c.syntax(), key, &args, out)),
        // UFCS forms of the methods below, e.g. `Cell::get(&c)`.
        _ if !args.is_empty() => lower_cell_op(cx, c.syntax(), key, &args[0], &args[1..], out),
        _ => None,
    }
}

// `x` in `*Rc::make_mut(&mut x) op= v`, when `x` holds a value Java replaces rather than changes.
pub(crate) fn make_mut_place(cx: &Cx, lhs: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::PrefixExpr(p) = strip_parens(lhs) else {
        return None;
    };
    let ast::Expr::CallExpr(c) = strip_parens(&p.expr()?) else {
        return None;
    };
    if !matches!(local_key(cx, &c).as_str(), "Rc::make_mut" | "Arc::make_mut") {
        return None;
    }
    let ast::Expr::RefExpr(r) = first_arg(&c)? else {
        return None;
    };
    let place = r.expr()?;
    crate::lower::is_mut_ref_cell_ty(cx.ty(&place).strip_refs()).then_some(place)
}

// `Rc::try_unwrap(x).unwrap_or_else(|x| (*x).clone())`: a clone is right either way.
pub(super) fn unwrap_or_cloned(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    if method_name(m) != "unwrap_or_else" {
        return None;
    }
    let ast::Expr::CallExpr(c) = strip_parens(&m.receiver()?) else {
        return None;
    };
    if !matches!(
        local_key(cx, &c).as_str(),
        "Rc::try_unwrap" | "Arc::try_unwrap"
    ) {
        return None;
    }
    let ast::Expr::ClosureExpr(f) = arg_asts(m).into_iter().next()? else {
        return None;
    };
    let ast::Pat::IdentPat(param) = f.param_list()?.params().next()?.pat()? else {
        return None;
    };
    let param = cx.sema.to_def(&param)?;
    let ast::Expr::MethodCallExpr(clone) = strip_parens(&f.body()?) else {
        return None;
    };
    let mut from = strip_parens(&clone.receiver()?);
    while let ast::Expr::PrefixExpr(p) = &from {
        from = strip_parens(&p.expr()?);
    }
    if method_name(&clone) != "clone" || cx.local_of_path(&from) != Some(param) {
        return None;
    }
    let x = first_arg(&c)?;
    let ty = cx.ty(&x);
    let v = expr::lower_expr(cx, &x, out);
    Some(clone_expr(v, &ty))
}

pub(super) fn is_try_unwrap(cx: &Cx, c: &ast::CallExpr) -> bool {
    matches!(
        local_key(cx, c).as_str(),
        "Rc::try_unwrap" | "Arc::try_unwrap"
    )
}

// The method called on `node`'s value.
fn consumer(node: &SyntaxNode) -> Option<ast::MethodCallExpr> {
    let mut parent = node.parent()?;
    while ast::ParenExpr::can_cast(parent.kind()) {
        parent = parent.parent()?;
    }
    ast::MethodCallExpr::cast(parent).filter(|m| {
        m.receiver()
            .is_some_and(|r| r.syntax().text_range().contains_range(node.text_range()))
    })
}

fn lower_rc(
    cx: &mut Cx,
    node: &SyntaxNode,
    key: &str,
    args: &[ast::Expr],
    out: &mut Vec<Stmt>,
) -> Expr {
    let line = cx.line(node);
    let name = key.rsplit("::").next().unwrap_or(key);
    match name {
        "clone" => match args.first() {
            Some(a) => expr::lower_expr(cx, a, out),
            None => cx.unsupported(node, "`Rc::clone` without argument"),
        },
        // The pointer is the object itself in Java.
        "as_ref" | "as_mut" if args.len() == 1 => expr::lower_expr(cx, &args[0], out),
        "ptr_eq" => {
            let (Some(a), Some(b)) = (args.first(), args.get(1)) else {
                return cx.unsupported(node, "`Rc::ptr_eq` without two arguments");
            };
            if is_array(cx, a).is_none() && is_cell_value_ty(&cx.ty(a)) {
                return cx.unsupported(node, "`Rc::ptr_eq` on erased immutable values");
            }
            let l = expr::lower_expr(cx, a, out);
            let r = expr::lower_expr(cx, b, out);
            Expr::bin(l, "==", r)
        }
        "new" => match args.first() {
            Some(a) => expr::lower_expr(cx, a, out),
            None => Expr::raw("null"),
        },
        "strong_count" | "weak_count" => cx.unsupported(
            node,
            "`Rc::strong_count`/`weak_count`: Java has no reference counts",
        ),
        // A `Weak` is the same Java reference (the GC handles cycles), so `upgrade` only fails
        // for `Weak::new()`; Rust's "dropped" state is never observed.
        "downgrade" | "upgrade" if args.len() == 1 => {
            if is_array(cx, &args[0]).is_some() {
                return cx.unsupported(node, "`Weak` to a `Cell`/`RefCell` value");
            }
            let v = expr::lower_expr(cx, &args[0], out);
            if name == "downgrade" {
                v
            } else {
                Expr::call(Expr::raw("Optional"), "ofNullable", vec![v])
            }
        }
        "downgrade" | "upgrade" => cx.unsupported(node, "`Weak` pointers"),
        // Java can't tell the last handle from the others, so only code that insists it holds the
        // last one (`.unwrap()`) can be kept: its value is the contents.
        "try_unwrap" | "into_inner" | "get_mut" if !args.is_empty() => {
            let v = expr::lower_expr(cx, &mem::ref_inner(&args[0]), out);
            let next = consumer(node);
            let insists =
                |m: &ast::MethodCallExpr| matches!(method_name(m).as_str(), "unwrap" | "expect");
            match next {
                Some(m) if insists(&m) => match name {
                    "try_unwrap" => v,
                    _ => Expr::call(Expr::raw("Optional"), "of", vec![v]),
                },
                Some(m)
                    if method_name(&m) == "ok"
                        && consumer(m.syntax()).is_some_and(|m| insists(&m)) =>
                {
                    cx.needs_result = true;
                    Expr::New {
                        ty: "Ok<>".into(),
                        args: vec![v],
                    }
                }
                _ => cx.unsupported(
                    node,
                    &format!("`{key}` whose failure is handled: Java has no reference counts"),
                ),
            }
        }
        // Moved out if it was the last handle, cloned otherwise: a clone is right either way.
        "unwrap_or_clone" if args.len() == 1 => {
            let ty = cx.ty(&args[0]);
            let v = expr::lower_expr(cx, &args[0], out);
            clone_expr(v, &ty)
        }
        // Rust copies the contents unless this is the only handle; without counts, always copy.
        "make_mut" if args.len() == 1 => {
            let place = match strip_parens(&args[0]) {
                ast::Expr::RefExpr(r) if r.mut_token().is_some() => r.expr(),
                _ => None,
            };
            let Some(place) = place.filter(|p| {
                matches!(
                    strip_parens(p),
                    ast::Expr::PathExpr(_) | ast::Expr::FieldExpr(_)
                )
            }) else {
                return cx.unsupported(node, "`Rc::make_mut` of anything but a variable or field");
            };
            if is_array(cx, &place).is_some() {
                return cx.unsupported(node, "`Rc::make_mut` of a cell");
            }
            let ty = cx.ty(&place);
            let v = expr::lower_expr(cx, &place, out);
            if !crate::lower::is_mut_ref_cell_ty(ty.strip_refs()) {
                let copy = clone_expr(v.clone(), &ty);
                let assign = expr::place_assign(cx, &place, "=", copy, out);
                out.push(Stmt::new(line, StmtKind::Expr(assign)));
            }
            v
        }
        "get_mut" | "make_mut" | "try_unwrap" | "into_raw" | "from_raw" | "as_ptr" | "alloc" => {
            cx.unsupported(node, &format!("`{key}`"))
        }
        _ => {
            let _ = line;
            cx.unsupported(node, &format!("`{key}`"))
        }
    }
}

// ---- the hook for methods (`x.borrow_mut()`, `c.get()`, `x.clone()`) -------------------------

pub(super) fn method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let _ = recv_ty;
    if key == "LocalKey::with" {
        return Some(lower_local_key_with(cx, m, out));
    }
    // `m.lock().unwrap_or_else(|e| e.into_inner())`: no lock is ever poisoned.
    if key == "Result::unwrap_or_else"
        && let Some(ast::Expr::MethodCallExpr(lock)) = m.receiver().map(|r| strip_parens(&r))
        && is_lock_call(cx, &lock)
    {
        return Some(expr::lower_expr(cx, &ast::Expr::MethodCallExpr(lock), out));
    }
    let owner = key.split_once("::").map(|(o, _)| o)?;
    if is_atomic_owner(owner) {
        return lower_atomic_op(cx, m, out);
    }
    if is_lock_owner(owner) {
        return lower_lock_op(cx, m, out);
    }
    if !matches!(owner, "Cell" | "RefCell" | "Rc" | "Arc" | "Box" | "Weak") {
        return None;
    }
    let recv = m.receiver()?;
    let args = arg_asts(m);
    match owner {
        "Rc" | "Arc" | "Weak" | "Box" => Some(lower_rc(
            cx,
            m.syntax(),
            key,
            &[vec![recv], args].concat(),
            out,
        )),
        _ => lower_cell_op(cx, m.syntax(), key, &recv, &args, out),
    }
}

fn lower_lock_op(cx: &mut Cx, m: &ast::MethodCallExpr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let recv = m.receiver()?;
    let name = method_name(m);
    let as_cell = match name.as_str() {
        "lock" | "write" | "get_mut" | "into_inner" => "RefCell::borrow_mut",
        "read" => "RefCell::borrow",
        "try_lock" | "try_read" | "try_write" => "RefCell::try_borrow_mut",
        "is_poisoned" => return Some(Expr::raw("false")),
        "clear_poison" => return Some(Expr::raw("null")),
        _ => return None,
    };
    let v = lower_cell_op(cx, m.syntax(), as_cell, &recv, &[], out)?;
    let e = ast::Expr::MethodCallExpr(m.clone());
    if as_cell.ends_with("try_borrow_mut")
        || matches!(
            consumed_by(cx, &e).as_deref(),
            Some("unwrap" | "expect" | "unwrap_or_else")
        )
    {
        return Some(v);
    }
    cx.needs_result = true;
    Some(Expr::New {
        ty: "Ok<>".into(),
        args: vec![v],
    })
}

// Atomics are plain cells under the global lock; `load` lets a spinning thread give way.
fn lower_atomic_op(cx: &mut Cx, m: &ast::MethodCallExpr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let recv = m.receiver()?;
    let name = method_name(m);
    let line = cx.line(m.syntax());
    let args = arg_asts(m);
    let t = cx.sema.type_of_expr(&recv)?.original.clone();
    let (inner, _) = wrapper(cx, &t)?;
    let simple_name = matches!(name.as_str(), "load" | "into_inner" | "get_mut" | "store");
    if !simple_name && !stable_place(&recv) {
        return Some(cx.unsupported(m.syntax(), "atomic read-modify-write on a complex receiver"));
    }
    let v = expr::lower_expr(cx, &recv, out);
    let p = contents(cx, &recv, v);
    let arg = |cx: &mut Cx, i: usize, out: &mut Vec<Stmt>| -> Option<Expr> {
        Some(expr::lower_expr_as(cx, args.get(i)?, &inner, out))
    };
    let decl = super::super::stmt::decl_type(&inner);
    let set = |out: &mut Vec<Stmt>, value: Expr| {
        out.push(Stmt::new(
            line,
            StmtKind::Expr(Expr::Assign(Box::new(p.clone()), "=", Box::new(value))),
        ));
    };
    Some(match name.as_str() {
        "load" => {
            super::sync::helpers(cx);
            Expr::static_call("thr_yield", vec![p])
        }
        "into_inner" | "get_mut" => p,
        "store" => {
            let value = arg(cx, 0, out)?;
            Expr::Assign(Box::new(p.clone()), "=", Box::new(value))
        }
        "swap" | "fetch_add" | "fetch_sub" | "fetch_and" | "fetch_or" | "fetch_xor"
        | "fetch_max" | "fetch_min" | "fetch_nand" => {
            let value = arg(cx, 0, out)?;
            let value = Expr::name(push_local(cx, line, decl.clone(), Some(value), out, "arg"));
            let old = push_local(cx, line, decl.clone(), Some(p.clone()), out, "old");
            let o = Expr::name(old.clone());
            let bin = |op: &'static str| Expr::bin(o.clone(), op, value.clone());
            let new = match name.as_str() {
                "swap" => value.clone(),
                "fetch_add" => bin("+"),
                "fetch_sub" => bin("-"),
                "fetch_and" => bin("&"),
                "fetch_or" => bin("|"),
                "fetch_xor" => bin("^"),
                "fetch_nand" if inner == Ty::Bool => Expr::Unary("!", Box::new(bin("&"))),
                "fetch_nand" => Expr::Unary("~", Box::new(bin("&"))),
                "fetch_max" => Expr::call(Expr::raw("Math"), "max", vec![o.clone(), value.clone()]),
                _ => Expr::call(Expr::raw("Math"), "min", vec![o.clone(), value.clone()]),
            };
            let new = match inner.java().as_str() {
                j @ ("byte" | "short") => Expr::Cast(j.to_string(), Box::new(new)),
                _ => new,
            };
            set(out, new);
            Expr::name(old)
        }
        "compare_exchange" | "compare_exchange_weak" => {
            let current = arg(cx, 0, out)?;
            let new = arg(cx, 1, out)?;
            cx.needs_result = true;
            let old = push_local(cx, line, decl.clone(), Some(p.clone()), out, "old");
            let res = cx.fresh("res");
            let rty = format!("Result<{0}, {0}>", inner.boxed());
            push_raw(
                out,
                line,
                format!(
                    "{rty} {res}; if ({old} == {}) {{ {} = {}; {res} = new Ok<>({old}); }} else {res} = new Err<>({old});",
                    render(&current),
                    render(&p),
                    render(&new)
                ),
            );
            Expr::name(res)
        }
        _ => return None,
    })
}

// `KEY.with(|v| body)` runs the closure at once on the thread-local static: the body is inlined.
fn lower_local_key_with(cx: &mut Cx, m: &ast::MethodCallExpr, out: &mut Vec<Stmt>) -> Expr {
    let closure = match arg_asts(m).into_iter().next() {
        Some(ast::Expr::ClosureExpr(c)) => c,
        _ => return cx.unsupported(m.syntax(), "`LocalKey::with` without a closure literal"),
    };
    cx.hoist_in_lambda = true;
    let (Some(recv), Some(pat), Some(body)) = (
        m.receiver(),
        closure
            .param_list()
            .and_then(|l| l.params().next())
            .and_then(|p| p.pat()),
        closure.body(),
    ) else {
        return cx.unsupported(m.syntax(), "`LocalKey::with` closure");
    };
    // A `return` would leave the closure, not the enclosing Java method.
    if body
        .syntax()
        .descendants()
        .any(|n| ast::ReturnExpr::can_cast(n.kind()))
    {
        return cx.unsupported(m.syntax(), "`return` inside a `LocalKey::with` closure");
    }
    let value = expr::lower_expr(cx, &recv, out);
    let stat = match &value {
        Expr::Name(n) | Expr::Raw(n) if n.chars().all(|c| c.is_alphanumeric() || c == '_') => {
            Some(n.clone())
        }
        _ => None,
    };
    match (&pat, stat) {
        // `|c| ..` on a static: `c` is just another name for it.
        (ast::Pat::IdentPat(ip), Some(stat)) if ip.pat().is_none() => {
            let rust = ip.name().map(|n| n.text().to_string()).unwrap_or_default();
            cx.declare_as(&rust, &stat);
            if array_cell_pat(cx, ip).is_some() {
                cx.mark_cell_handle(ip);
            }
        }
        _ => crate::lower::pat::bind_pattern(cx, &pat, value, out),
    }
    match strip_parens(&body) {
        ast::Expr::BlockExpr(b) if b.stmt_list().is_some() => {
            let list = b.stmt_list().unwrap();
            for s in list.statements() {
                crate::lower::stmt::lower_stmt(cx, &s, out);
            }
            match list.tail_expr() {
                Some(t) => expr::lower_expr(cx, &t, out),
                None => Expr::raw("null"),
            }
        }
        e => expr::lower_expr(cx, &e, out),
    }
}

// Repeated place access is safe only when evaluating the receiver has no effects.
fn stable_place(e: &ast::Expr) -> bool {
    match strip_parens(e) {
        ast::Expr::PathExpr(_) => true,
        ast::Expr::RefExpr(r) => r.expr().is_some_and(|e| stable_place(&e)),
        ast::Expr::FieldExpr(f) => f.expr().is_some_and(|e| stable_place(&e)),
        _ => false,
    }
}

// A cell of a Java object that others reach too.
pub fn shared_object(cx: &Cx, e: &ast::Expr) -> bool {
    let inner = cx
        .sema
        .type_of_expr(e)
        .and_then(|t| wrapper(cx, &t.original));
    inner.is_some_and(|(inner, _)| !is_array_cell_ty(&inner)) && seen_elsewhere(cx, e)
}

// `c.set(v)`, `c.replace(v)`, `c.take()`, `a.swap(&b)` on such a cell: the object is refilled.
fn refill_object(
    cx: &mut Cx,
    name: &str,
    recv: &ast::Expr,
    args: &[ast::Expr],
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    use crate::lower::values;
    let ty = kept(cx.raw_ty(recv));
    if !values::refillable(cx, recv) {
        return None;
    }
    let target = expr::lower_expr(cx, recv, out);
    let value = match name {
        "set" | "replace" => expr::lower_expr_as(cx, args.first()?, &ty, out),
        "take" => default_value_cx(cx, &ty),
        _ => {
            let other = expr::lower_expr(cx, args.first()?, out);
            values::object_copy(cx, args.first()?, other, &ty)?
        }
    };
    let decl = super::super::stmt::decl_type(&ty);
    let old = (name != "set")
        .then(|| values::object_copy(cx, recv, target.clone(), &ty))
        .flatten()
        .map(|old| push_local(cx, line, decl, Some(old), out, "old"));
    let last = values::overwrite(cx, recv, target, value, line, out)?;
    match (name, old) {
        ("swap", Some(old)) => {
            out.push(Stmt::new(line, StmtKind::Expr(last)));
            let other = expr::lower_expr(cx, args.first()?, out);
            values::overwrite(cx, args.first()?, other, Expr::name(old), line, out)
        }
        (_, Some(old)) => {
            out.push(Stmt::new(line, StmtKind::Expr(last)));
            Some(Expr::name(old))
        }
        _ => Some(last),
    }
}

// `Cell`/`RefCell` operations on a lowered receiver.
fn lower_cell_op(
    cx: &mut Cx,
    node: &SyntaxNode,
    key: &str,
    recv: &ast::Expr,
    args: &[ast::Expr],
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let line = cx.line(node);
    let name = key.rsplit("::").next().unwrap_or(key);
    if matches!(name, "set" | "replace" | "replace_with" | "take" | "swap")
        && shared_object(cx, recv)
    {
        crate::lower::slots::note_shared_write(cx, recv);
        return Some(match refill_object(cx, name, recv, args, line, out) {
            Some(e) => e,
            None => cx.unsupported(node, "replacing a shared object-backed cell"),
        });
    }
    if matches!(
        name,
        "replace" | "replace_with" | "take" | "update" | "swap"
    ) && (!stable_place(recv)
        || (name == "swap" && args.first().is_some_and(|e| !stable_place(e))))
    {
        return Some(cx.unsupported(node, "cell operation on a complex receiver"));
    }
    let inner = is_array(cx, recv).or_else(|| {
        let t = cx.sema.type_of_expr(recv)?.original.clone();
        wrapper(cx, &t).map(|(t, _)| t)
    });
    let place = |cx: &mut Cx, out: &mut Vec<Stmt>| {
        let v = expr::lower_expr(cx, recv, out);
        contents(cx, recv, v)
    };
    match name {
        "borrow" | "borrow_mut" | "get" | "into_inner" | "get_mut" => {
            let v = expr::lower_expr(cx, recv, out);
            Some(contents(cx, recv, v))
        }
        // Java keeps no borrow flags: the borrow always succeeds.
        "try_borrow" | "try_borrow_mut" => {
            cx.needs_result = true;
            let v = expr::lower_expr(cx, recv, out);
            let v = contents(cx, recv, v);
            Some(Expr::New {
                ty: "Ok<>".into(),
                args: vec![v],
            })
        }
        // `f` sees the old value (and may change it); the cell then holds what it returns.
        "replace_with" => {
            let inner = inner?;
            let p = place(cx, out);
            let arg = args.first()?;
            let f = expr::lower_expr(cx, arg, out);
            let fty = format!("UnaryOperator<{}>", inner.boxed());
            let f = Expr::name(push_local(cx, line, fty, Some(f), out, "f"));
            let old = push_local(
                cx,
                line,
                super::super::stmt::decl_type(&inner),
                Some(p.clone()),
                out,
                "old",
            );
            out.push(Stmt::new(
                line,
                StmtKind::Expr(Expr::Assign(
                    Box::new(p),
                    "=",
                    Box::new(Expr::call(f, "apply", vec![Expr::name(old.clone())])),
                )),
            ));
            Some(Expr::name(old))
        }
        "set" => {
            let inner = inner?;
            let p = place(cx, out);
            let v = expr::lower_expr_as(cx, args.first()?, &inner, out);
            Some(Expr::Assign(Box::new(p), "=", Box::new(v)))
        }
        "replace" => {
            let inner = inner?;
            let p = place(cx, out);
            let v = expr::lower_expr_as(cx, args.first()?, &inner, out);
            let value = push_local(
                cx,
                line,
                super::super::stmt::decl_type(&inner),
                Some(v),
                out,
                "value",
            );
            let tmp = push_local(
                cx,
                line,
                super::super::stmt::decl_type(&inner),
                Some(p.clone()),
                out,
                "old",
            );
            out.push(Stmt::new(
                line,
                StmtKind::Expr(Expr::Assign(Box::new(p), "=", Box::new(Expr::name(value)))),
            ));
            Some(Expr::name(tmp))
        }
        "take" => {
            let inner = inner?;
            let p = place(cx, out);
            let tmp = push_local(
                cx,
                line,
                super::super::stmt::decl_type(&inner),
                Some(p.clone()),
                out,
                "old",
            );
            out.push(Stmt::new(
                line,
                StmtKind::Expr(Expr::Assign(
                    Box::new(p),
                    "=",
                    Box::new(default_value_cx(cx, &inner)),
                )),
            ));
            Some(Expr::name(tmp))
        }
        "update" => {
            let p = place(cx, out);
            let arg = args.first()?;
            let f = expr::lower_expr(cx, arg, out);
            // A lambda has no target type when it is called directly; name its interface first.
            let f = if matches!(f, Expr::Lambda { .. }) {
                let fty = cx.ty(arg);
                let name = push_local(
                    cx,
                    line,
                    super::super::stmt::decl_type(&fty),
                    Some(f),
                    out,
                    "f",
                );
                Expr::name(name)
            } else {
                f
            };
            Some(Expr::Assign(
                Box::new(p.clone()),
                "=",
                Box::new(Expr::call(f, "apply", vec![p])),
            ))
        }
        "swap" => {
            let a = place(cx, out);
            let b = {
                let other = args.first()?;
                let v = expr::lower_expr(cx, other, out);
                contents(cx, other, v)
            };
            let inner = inner?;
            let tmp = push_local(
                cx,
                line,
                super::super::stmt::decl_type(&inner),
                Some(a.clone()),
                out,
                "tmp",
            );
            out.push(Stmt::new(
                line,
                StmtKind::Expr(Expr::Assign(Box::new(a), "=", Box::new(b.clone()))),
            ));
            out.push(Stmt::new(
                line,
                StmtKind::Expr(Expr::Assign(Box::new(b), "=", Box::new(Expr::name(tmp)))),
            ));
            Some(Expr::raw("null"))
        }
        "clone" => {
            let v = expr::lower_expr(cx, recv, out);
            let v = contents(cx, recv, v);
            let inner = inner?;
            Some(clone_expr(v, &inner))
        }
        "swap_borrow" | "undo_leak" | "as_ptr" | "as_slice_of_cells" | "from_mut"
        | "from_mut_slice" | "map" | "map_split" | "filter_map" | "leak" | "clone_into" => {
            Some(cx.unsupported(node, &format!("`{key}`")))
        }
        _ => None,
    }
}
