// Rust structs and arrays are values; their Java classes/lists are shared references. Two places
// differ: `*p = v` through a `&mut` must change the object `p` points at (fields are copied in),
// and copying a `Copy` struct or array must not share it when someone later changes one in place.

use std::collections::HashSet;

use ra_ap_hir::Adt;
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasName};

use super::Cx;
use crate::jir::{Expr, Stmt, StmtKind};
use crate::ty::Ty;

fn struct_of<'db>(t: &ra_ap_hir::Type<'db>) -> Option<ra_ap_hir::Struct> {
    match t.as_adt()? {
        Adt::Struct(s) => Some(s),
        _ => None,
    }
}

// Struct and array types some code changes in place (`a.f = x`, `v[i] = x`, any `&mut` to one).
#[derive(Default)]
pub struct Mutated {
    structs: HashSet<ra_ap_hir::Struct>,
    // Structs with a field assigned or `&mut`-borrowed anywhere (they can't be Java records).
    field_written: HashSet<ra_ap_hir::Struct>,
    // Arrays and slices by their `Ty` (arrays and `Vec` share it, but only arrays are `Copy`).
    arrays: HashSet<String>,
    // `Vec`s, maps, sets and queues, also by `Ty`.
    collections: HashSet<String>,
    // The same kinds changed by code generic over the element (`&mut Vec<T>`): any element type.
    generic: HashSet<&'static str>,
    // Types with a hand-written `Clone`, which may do anything.
    clone_impls: HashSet<Adt>,
    object_clones: std::collections::HashMap<ra_ap_hir::Trait, ra_ap_hir::Function>,
}

pub fn kind(t: &Ty) -> Option<&'static str> {
    Some(match t {
        Ty::Vec(_) => "Vec",
        Ty::Map { .. } => "Map",
        Ty::Set { .. } => "Set",
        Ty::Deque(_) => "Deque",
        Ty::Heap(_) => "Heap",
        _ => return None,
    })
}

fn has_param(t: &Ty) -> bool {
    let found = std::cell::Cell::new(false);
    t.map_params(&|_| {
        found.set(true);
        None
    });
    found.get()
}

// Whether some code changes a value of this type where it sits.
pub fn changed_in_place<'db>(cx: &mut Cx<'_, 'db>, t: &ra_ap_hir::Type<'db>) -> bool {
    if cx.mutated.is_none() {
        cx.mutated = Some(mutated_types(cx));
    }
    let ty = cx.convert(t);
    let m = cx.mutated.as_ref().unwrap();
    if let Some(s) = struct_of(t)
        && (m.structs.contains(&s) || m.field_written.contains(&s))
    {
        return true;
    }
    let Some(k) = kind(ty.strip_refs()) else {
        return false;
    };
    let key = format!("{:?}", ty.strip_refs());
    if t.is_array() {
        return m.arrays.contains(&key) || m.generic.contains("Array");
    }
    m.collections.contains(&key) || m.generic.contains(k)
}

pub fn clones_by_hand(cx: &mut Cx, adt: Adt) -> bool {
    if cx.mutated.is_none() {
        cx.mutated = Some(mutated_types(cx));
    }
    cx.mutated.as_ref().unwrap().clone_impls.contains(&adt)
}

// The `clone` of `impl Clone for Box<dyn Shape>`.
pub fn object_clone(cx: &mut Cx, ty: &ra_ap_hir::Type<'_>) -> Option<ra_ap_hir::Function> {
    let tr = ty.as_dyn_trait()?;
    if cx.mutated.is_none() {
        cx.mutated = Some(mutated_types(cx));
    }
    cx.mutated.as_ref()?.object_clones.get(&tr).copied()
}

fn mutated_types<'db>(cx: &Cx<'_, 'db>) -> Mutated {
    let mut found = Mutated::default();
    let note = |cx: &Cx<'_, 'db>, t: &ra_ap_hir::Type<'db>, found: &mut Mutated| {
        let t = t.strip_references();
        if let Some(s) = struct_of(&t) {
            found.structs.insert(s);
        }
        let ty = cx.convert(&t);
        let Some(k) = kind(ty.strip_refs()) else {
            return;
        };
        let key = format!("{:?}", ty.strip_refs());
        if t.is_array() || t.as_slice().is_some() {
            if has_param(&ty) {
                found.generic.insert("Array");
            }
            found.arrays.insert(key.clone());
        }
        if !t.is_array() {
            if has_param(&ty) {
                found.generic.insert(k);
            }
            found.collections.insert(key);
        }
    };
    for module in crate::frontend::package_modules(cx.db) {
        let src = module.definition_source(cx.db);
        if !matches!(src.value, ra_ap_hir::ModuleSource::SourceFile(_)) {
            continue;
        }
        let root = cx.sema.parse(src.file_id.original_file(cx.db));
        for node in cx.expanded_descendants(root.syntax()) {
            if let Some(imp) = ast::Impl::cast(node.clone())
                && imp
                    .trait_()
                    .is_some_and(|t| t.syntax().text().to_string().ends_with("Clone"))
                && let Some(own) = imp.self_ty().and_then(|t| cx.sema.resolve_type(&t))
                && let Some(adt) = own.as_adt()
            {
                // `impl Clone for Box<dyn Shape>`
                if let Some(tr) = own.type_arguments().next().and_then(|t| t.as_dyn_trait())
                    && let Some(f) = imp.assoc_item_list().and_then(|l| {
                        l.assoc_items().find_map(|i| match i {
                            ast::AssocItem::Fn(f) if f.name()?.text() == "clone" => {
                                cx.sema.to_def(&f)
                            }
                            _ => None,
                        })
                    })
                {
                    found.object_clones.insert(tr, f);
                    continue;
                }
                found.clone_impls.insert(adt);
                continue;
            }
            // `a.f = x`, `a.f += x`, `&mut a.f`, `(a.f, b) = ..`: the struct owning `f` changes.
            let assign = ast::BinExpr::cast(node.clone())
                .filter(|b| matches!(b.op_kind(), Some(ast::BinaryOp::Assignment { .. })));
            let written = if let Some(b) = &assign {
                b.lhs().map(destructured_places).unwrap_or_default()
            } else if let Some(r) = ast::RefExpr::cast(node.clone())
                && r.mut_token().is_some()
            {
                r.expr().into_iter().collect()
            } else {
                Vec::new()
            };
            for w in &written {
                if let ast::Expr::FieldExpr(f) = super::strip_parens(w)
                    && let Some(ra_ap_hir::Variant::Struct(s)) = cx
                        .sema
                        .resolve_field(&f)
                        .and_then(|r| r.left())
                        .map(|fd| fd.parent_def(cx.db))
                {
                    found.field_written.insert(s);
                }
            }
            // `c.replace(P { .. })` on a shared cell does too.
            if let Some(m) = ast::MethodCallExpr::cast(node.clone())
                && m.name_ref()
                    .is_some_and(|n| matches!(&*n.text(), "set" | "replace" | "take" | "swap"))
                && let Some(cell) = m.receiver()
                && super::std_map::ptr::shared_object(cx, &cell)
                && let Some(held) = contents_of(cx, &cell)
            {
                note(cx, &held, &mut found);
            }
            // `s.n.bump()` stores the new number in `s.n`.
            if let Some(ast::Expr::FieldExpr(f)) = ast::MethodCallExpr::cast(node.clone())
                .and_then(|m| m.receiver())
                .map(|r| super::strip_parens(&r))
                && let Some(t) = cx.sema.type_of_expr(&ast::Expr::FieldExpr(f.clone()))
                && super::is_mut_ref_cell_ty(&cx.convert(&t.original))
                && t.adjusted().is_mutable_reference()
                && let Some(ra_ap_hir::Variant::Struct(s)) = cx
                    .sema
                    .resolve_field(&f)
                    .and_then(|r| r.left())
                    .map(|fd| fd.parent_def(cx.db))
            {
                found.field_written.insert(s);
            }
            // `*g = P { .. }` through a guard overwrites the fields.
            for w in &written {
                if let ast::Expr::PrefixExpr(p) = super::strip_parens(w)
                    && p.expr().is_some_and(|g| super::slots::is_guard(cx, &g))
                    && let Some(t) = cx.sema.type_of_expr(w)
                {
                    note(cx, &t.original, &mut found);
                }
            }
            if assign.is_some() {
                // `a.b.c = x` changes `a.b` (and so `a`) in place.
                for lhs in written {
                    let mut place = Some(lhs);
                    while let Some(p) = place {
                        place = match &p {
                            ast::Expr::FieldExpr(f) => f.expr(),
                            ast::Expr::IndexExpr(i) => i.base(),
                            ast::Expr::PrefixExpr(d) => d.expr(),
                            ast::Expr::ParenExpr(e) => e.expr(),
                            _ => None,
                        };
                        if let Some(base) = &place
                            && let Some(t) = cx.sema.type_of_expr(base)
                        {
                            note(cx, &t.original, &mut found);
                        }
                    }
                }
            } else if let Some(e) = ast::Expr::cast(node)
                && let Some(t) = cx.sema.type_of_expr(&e)
            {
                let t = t.adjusted();
                if t.is_mutable_reference() {
                    note(cx, &t, &mut found);
                }
            }
        }
    }
    found
}

// Simple mode: a struct nothing changes in place becomes a Java record.
// The places an assignment writes: `(a.x, v[0]) = ..` writes each element.
fn destructured_places(lhs: ast::Expr) -> Vec<ast::Expr> {
    match super::strip_parens(&lhs) {
        ast::Expr::TupleExpr(t) => t.fields().flat_map(destructured_places).collect(),
        ast::Expr::ArrayExpr(a) => a.exprs().flat_map(destructured_places).collect(),
        _ => vec![lhs],
    }
}

pub fn record_ok(cx: &mut Cx, s: ra_ap_hir::Struct) -> bool {
    if cx.mutated.is_none() {
        cx.mutated = Some(mutated_types(cx));
    }
    let m = cx.mutated.as_ref().unwrap();
    !m.structs.contains(&s) && !m.field_written.contains(&s)
}

// Whether a copy of a value of this type must be a fresh object: a `Copy` struct or array that
// is (or holds a struct that is) changed in place somewhere.
fn copy_needs_clone<'db>(cx: &mut Cx<'_, 'db>, t: &ra_ap_hir::Type<'db>) -> bool {
    if !t.is_copy(cx.db) {
        return false;
    }
    super::copies::fresh(cx, t)
}

// The syntax position decides whether the value is copied: receivers, `&x`, field bases,
// comparisons and printing only read it.
fn is_value_use(node: &SyntaxNode) -> bool {
    let mut child = node.clone();
    while let Some(parent) = child.parent() {
        if ast::ParenExpr::can_cast(parent.kind()) {
            child = parent;
            continue;
        }
        if let Some(m) = ast::MethodCallExpr::cast(parent.clone()) {
            return m.receiver().is_none_or(|r| r.syntax() != &child);
        }
        if let Some(b) = ast::BinExpr::cast(parent.clone()) {
            return match b.op_kind() {
                // `c += b` only reads `b`; `c = b` copies it.
                Some(ast::BinaryOp::Assignment { op: None }) => {
                    b.rhs().is_some_and(|r| r.syntax() == &child)
                }
                _ => false,
            };
        }
        return !(ast::FieldExpr::can_cast(parent.kind())
            || ast::IndexExpr::can_cast(parent.kind())
            || ast::RefExpr::can_cast(parent.kind())
            || ast::ExprStmt::can_cast(parent.kind())
            || ast::MatchExpr::can_cast(parent.kind())
            || ast::LetExpr::can_cast(parent.kind())
            || ast::FormatArgsArg::can_cast(parent.kind())
            || ast::PrefixExpr::can_cast(parent.kind()));
    }
    false
}

// `x`, `a.b`, `v[i]`, `*p` copied out of a place whose `Copy` type is changed in place: the
// lowered value `v` as a fresh object (`.clone()`, or a list copy for arrays).
pub fn copy_of(cx: &mut Cx, e: &ast::Expr, v: Expr) -> Expr {
    if !needs_copy(cx, e) {
        return v;
    }
    match cx.sema.type_of_expr(e) {
        Some(t) => super::copies::copy(cx, v, &t.original),
        None => v,
    }
}

// `None`: a path that names no place.
fn is_variant(cx: &Cx, e: &ast::Expr) -> bool {
    use ra_ap_hir::{ModuleDef, PathResolution};
    let ast::Expr::PathExpr(p) = e else {
        return false;
    };
    let to = p.path().and_then(|p| cx.sema.resolve_path(&p));
    matches!(to, Some(PathResolution::Def(ModuleDef::EnumVariant(_))))
}

fn needs_copy(cx: &mut Cx, e: &ast::Expr) -> bool {
    let is_place = match e {
        ast::Expr::PathExpr(_) | ast::Expr::FieldExpr(_) | ast::Expr::IndexExpr(_) => true,
        ast::Expr::PrefixExpr(p) => p.op_kind() == Some(ast::UnaryOp::Deref),
        _ => false,
    };
    if !is_place || !is_value_use(e.syntax()) || is_variant(cx, e) {
        return false;
    }
    // `impl Clone { fn clone(&self) -> Self { *self } }` must not call itself.
    if e.syntax()
        .ancestors()
        .filter_map(ast::Fn::cast)
        .next()
        .is_some_and(|f| f.name().is_some_and(|n| n.text() == "clone"))
    {
        return false;
    }
    match cx.sema.type_of_expr(e) {
        // Each use of a `const` is a new value, `Copy` or not.
        Some(t) if super::copies::is_const_path(cx, e) => super::copies::fresh(cx, &t.original),
        Some(t) if !t.original.is_reference() => copy_needs_clone(cx, &t.original),
        _ => false,
    }
}

// How the value behind a `&mut` is replaced: Java can't swap an object others hold, only refill it.
enum Refill {
    Fields(Vec<String>),
    // `clear()`, then this method with the new contents.
    All(&'static str),
    // A fixed-size array.
    Slots,
}

fn refill<'db>(cx: &Cx<'_, 'db>, t: &ra_ap_hir::Type<'db>) -> Option<Refill> {
    let mut t = t.clone();
    while t.as_adt().is_some_and(|a| a.name(cx.db).as_str() == "Box") {
        let inner = t.type_arguments().next()?;
        t = inner;
    }
    if t.is_reference() || super::is_mut_ref_cell_ty(&cx.convert(&t)) {
        return None;
    }
    if t.is_array() {
        return Some(Refill::Slots);
    }
    let adt = t.as_adt()?;
    let name = adt.name(cx.db);
    if adt.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
        let fields = struct_of(&t)?.fields(cx.db);
        return Some(Refill::Fields(super::items::java_field_names(cx, &fields)));
    }
    Some(Refill::All(match name.as_str() {
        "HashMap" | "BTreeMap" => "putAll",
        "Vec" | "VecDeque" | "LinkedList" | "HashSet" | "BTreeSet" | "BinaryHeap" => "addAll",
        _ => return None,
    }))
}

// The reference behind the place `*p`, `**p` or (as `mem::take(p)` has it) `p`, and what it holds.
fn behind_ref<'db>(
    cx: &Cx<'_, 'db>,
    place: &ast::Expr,
) -> Option<(ast::Expr, ra_ap_hir::Type<'db>)> {
    let place = super::strip_parens(place);
    let held = cx.sema.type_of_expr(&place)?.original;
    let mut base = place.clone();
    while let ast::Expr::PrefixExpr(p) = &base
        && p.op_kind() == Some(ast::UnaryOp::Deref)
    {
        let inner = p.expr()?;
        base = super::strip_parens(&inner);
    }
    let t = cx.sema.type_of_expr(&base)?.original;
    if !t.is_mutable_reference() && !guards_object(cx, &base) {
        return None;
    }
    let held = if held.is_mutable_reference() {
        held.strip_references()
    } else {
        held
    };
    Some((base, held))
}

// `g` or `c.borrow_mut()`, where the object must stay the one others see.
fn guards_object(cx: &Cx, base: &ast::Expr) -> bool {
    use super::std_map::ptr;
    super::slots::is_guard(cx, base)
        && match ptr::opened(cx, base) {
            Some(cell) => ptr::seen_elsewhere(cx, &cell),
            None => true,
        }
}

fn named(cx: &mut Cx, v: Expr, ty: String, hint: &str, line: u32, out: &mut Vec<Stmt>) -> Expr {
    let simple = matches!(v, Expr::Name(_))
        || matches!(&v, Expr::Raw(r) if r.chars().all(|c| c.is_alphanumeric() || c == '_'));
    if simple {
        return v;
    }
    let name = cx.fresh(hint);
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty,
            name: name.clone(),
            init: Some(v),
        },
    ));
    Expr::name(name)
}

// `*p = v` where `p` is a `&mut` to an object: `v`'s contents go into the object `p` names.
pub fn assign_through(
    cx: &mut Cx,
    place: &ast::Expr,
    value: Expr,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let (base, held) = behind_ref(cx, place)?;
    refill(cx, &held)?;
    let target = super::expr::lower_expr(cx, &base, out);
    let ty = cx.widened(place.syntax(), cx.convert(&held));
    refilled(cx, &held, &ty, target, value, line, out)
}

// What a cell holds.
fn contents_of<'db>(cx: &Cx<'_, 'db>, cell: &ast::Expr) -> Option<ra_ap_hir::Type<'db>> {
    let mut t = cx.sema.type_of_expr(cell)?.original.strip_references();
    while t.as_adt().is_some_and(|a| {
        let name = a.name(cx.db);
        matches!(name.as_str(), "Rc" | "Arc" | "Box" | "Pin")
    }) {
        let inner = t.type_arguments().next()?.strip_references();
        t = inner;
    }
    t.type_arguments().next()
}

pub fn refillable(cx: &Cx, cell: &ast::Expr) -> bool {
    contents_of(cx, cell).is_some_and(|t| refill(cx, &t).is_some())
}

pub fn overwrite(
    cx: &mut Cx,
    cell: &ast::Expr,
    target: Expr,
    value: Expr,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let held = contents_of(cx, cell)?;
    let ty = cx.raw_ty(cell).strip_refs().clone();
    refilled(cx, &held, &ty, target, value, line, out)
}

pub fn object_copy(cx: &mut Cx, cell: &ast::Expr, target: Expr, ty: &Ty) -> Option<Expr> {
    let how = refill(cx, &contents_of(cx, cell)?)?;
    Some(copied(how, target, ty))
}

fn refilled<'db>(
    cx: &mut Cx<'_, 'db>,
    held: &ra_ap_hir::Type<'db>,
    ty: &Ty,
    target: Expr,
    value: Expr,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let how = refill(cx, held)?;
    let ty = super::stmt::decl_type(ty);
    let target = named(cx, target, "var".into(), "target", line, out);
    let fields = match how {
        Refill::Fields(names) => names,
        Refill::Slots => {
            let copy = vec![target, value];
            return Some(Expr::call(Expr::raw("Collections"), "copy", copy));
        }
        Refill::All(add) => {
            let clear = Expr::call(target.clone(), "clear", vec![]);
            let text = crate::emit::render_expr(&value);
            if text.starts_with("new ") && text.ends_with("<>()") {
                return Some(clear);
            }
            // `new ArrayList<>(List.of(1, 2))` only wraps the contents.
            let literal = |e: &Expr| {
                let text = crate::emit::render_expr(e);
                let inner = text
                    .strip_prefix("List.of(")
                    .and_then(|t| t.strip_suffix(')'));
                inner.is_some_and(|t| t.chars().all(|c| c.is_ascii_digit() || ", -".contains(c)))
            };
            let value = match value {
                Expr::New { mut args, .. } if args.len() == 1 && literal(&args[0]) => {
                    args.remove(0)
                }
                Expr::Name(_) => Expr::raw(text),
                other => named(cx, other, ty, "value", line, out),
            };
            out.push(Stmt::new(line, StmtKind::Expr(clear)));
            return Some(Expr::call(target, add, vec![value]));
        }
    };
    let value = if fields.len() <= 1 {
        value
    } else {
        named(cx, value, "var".into(), "value", line, out)
    };
    let mut last = Expr::raw("null");
    for (i, name) in fields.iter().enumerate() {
        if i > 0 {
            out.push(Stmt::new(line, StmtKind::Expr(last)));
        }
        let field = |e: &Expr| Expr::raw(format!("{}.{name}", crate::emit::render_expr(e)));
        last = Expr::Assign(Box::new(field(&target)), "=", Box::new(field(&value)));
    }
    Some(last)
}

// `mem::take(p)` / `mem::swap(p, q)` with `p` a `&mut` to an object: its old contents, in a new one.
pub fn contents_copy(cx: &mut Cx, place: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let line = cx.line(place.syntax());
    let (base, held) = behind_ref(cx, place)?;
    let how = refill(cx, &held)?;
    let target = super::expr::lower_expr(cx, &base, out);
    let target = named(cx, target, "var".into(), "target", line, out);
    let ty = cx.widened(place.syntax(), cx.convert(&held));
    Some(copied(how, target, &ty))
}

fn copied(how: Refill, target: Expr, ty: &Ty) -> Expr {
    let (class, args) = match how {
        Refill::Fields(names) => {
            let text = crate::emit::render_expr(&target);
            let fields = names.iter().map(|n| Expr::raw(format!("{text}.{n}")));
            (ty.java(), fields.collect())
        }
        _ => {
            let class = match ty {
                Ty::Vec(_) => "ArrayList<>".into(),
                other => other.java(),
            };
            (class, vec![target])
        }
    };
    let class = match class.split_once('<') {
        Some((head, _)) => format!("{head}<>"),
        None => class,
    };
    Expr::New { ty: class, args }
}

// Whether `mem::take(p)` would only re-point Java's `p`: no array, `MutRef` or place holds it.
pub fn lost_write(cx: &Cx, place: &ast::Expr) -> bool {
    behind_ref(cx, place).is_some_and(|(base, held)| {
        refill(cx, &held).is_none()
            && !super::is_mut_ref_cell_ty(&cx.convert(&held))
            && !super::slots::holds(cx, &base)
            && cx.cell_path(&base).is_none()
            && cx
                .local_of_path(&base)
                .is_none_or(|l| !cx.elem_aliases.contains_key(&l))
    })
}
