// `fn report<W: Write>(out: &mut W)`: every writer of the program is a `PrintStream` in Java, so
// neither functions nor types keep the parameter.

use std::cell::RefCell;
use std::collections::HashMap;

use ra_ap_hir::{Adt, GenericDef, Trait, Type, TypeParam};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::ast;

use super::Cx;
use super::std_map::io::{any_writer, is_io_target};

thread_local! {
    static KNOWN: RefCell<HashMap<TypeParam, bool>> = RefCell::new(HashMap::new());
}

// `io::Write`, not `fmt::Write`.
fn is_write(db: &RootDatabase, tr: Trait) -> bool {
    let module = tr.module(db);
    tr.name(db).as_str() == "Write"
        && !module.krate(db).origin(db).is_local()
        && module
            .path_to_root(db)
            .iter()
            .any(|m| m.name(db).is_some_and(|n| n.as_str() == "io"))
}

fn bounded(db: &RootDatabase, p: TypeParam) -> bool {
    p.trait_bounds(db).into_iter().any(|t| is_write(db, t))
}

pub fn is_param(db: &RootDatabase, p: TypeParam) -> bool {
    if let Some(known) = KNOWN.with(|m| m.borrow().get(&p).copied()) {
        return known;
    }
    let found = bounded(db, p) || bounded_by_impl(db, p);
    KNOWN.with(|m| m.borrow_mut().insert(p, found));
    found
}

// `struct Report<W> { out: W }` says nothing of `W`; `impl<W: Write> Report<W>` does.
fn bounded_by_impl(db: &RootDatabase, p: TypeParam) -> bool {
    let GenericDef::Adt(adt @ Adt::Struct(_)) = p.parent(db) else {
        return false;
    };
    let at = GenericDef::Adt(adt)
        .type_or_const_params(db)
        .into_iter()
        .filter_map(|q| q.as_type_param(db))
        .position(|q| q == p);
    let impls = crate::frontend::package_impls(db).into_iter();
    let mut args = impls
        .map(|i| i.self_ty(db))
        .filter(|t| t.as_adt() == Some(adt))
        .filter_map(|t| t.type_arguments().nth(at?)?.as_type_param(db));
    args.any(|q| bounded(db, q))
}

pub fn is_writer(db: &RootDatabase, ty: &Type<'_>) -> bool {
    match ty.as_type_param(db) {
        Some(p) => is_param(db, p),
        None => ty.as_dyn_trait().is_some_and(|t| is_write(db, t)),
    }
}

// Argument `a` goes to a `PrintStream` parameter but is something else (`&mut Vec<u8>`).
pub fn is_misfit(cx: &Cx, a: &ast::Expr) -> bool {
    let to_writer = super::visitors::parameter(cx, a)
        .is_some_and(|(_, t)| is_writer(cx.db, &t.strip_references()));
    let ty = cx.ty(a);
    to_writer && !is_io_target(&ty) && *ty.strip_refs() != any_writer()
}
