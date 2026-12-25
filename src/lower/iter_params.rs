// `I: Iterator` has no Java counterpart worth naming: only its items matter. As a type it is
// `Stream<I>` (`ListIterator<I>` in a field), where `I` now stands for `I::Item`, and a bound that
// fixes the item (`Iterator<Item = char>`) leaves no type parameter at all.

use std::cell::RefCell;
use std::collections::HashMap;

use ra_ap_hir::{Adt, GenericDef, Impl, Trait, Type, TypeParam};
use ra_ap_ide_db::RootDatabase;

use super::open::self_param_of;

thread_local! {
    // For a struct's parameter without bounds, the impl that makes it an iterator.
    static BY_IMPL: RefCell<HashMap<TypeParam, Option<(Impl, usize)>>> = RefCell::new(HashMap::new());
}

fn is_iterator(db: &RootDatabase, tr: Trait) -> bool {
    tr.name(db).as_str() == "Iterator" && !tr.module(db).krate(db).origin(db).is_local()
}

pub struct IterParam<'db> {
    // The Java type parameter standing for the item: `I`, or `Item` for a trait's `Self`.
    pub name: String,
    // The item type, when a bound names it.
    pub fixed: Option<Type<'db>>,
}

pub fn of<'db>(db: &'db RootDatabase, ty: &Type<'db>) -> Option<IterParam<'db>> {
    let p = ty.as_type_param(db)?;
    let fixed = |t: &Type<'db>| {
        let q = t.as_type_param(db).unwrap_or(p);
        t.clone().iterator_item(db).filter(|i| is_fixed(db, q, i))
    };
    if let Some(tr) = self_param_of(db, p) {
        let local = tr.module(db).krate(db).origin(db).is_local();
        return (local
            && tr
                .all_supertraits(db)
                .into_iter()
                .any(|s| is_iterator(db, s)))
        .then(|| IterParam {
            name: "Item".into(),
            fixed: fixed(ty),
        });
    }
    // `impl Iterator<Item = T>` in argument position is converted by its own item.
    if p.is_implicit(db) {
        return None;
    }
    let name = java_name(db, p);
    if p.trait_bounds(db).into_iter().any(|t| is_iterator(db, t)) {
        return Some(IterParam {
            name,
            fixed: fixed(ty),
        });
    }
    let (imp, i) = by_impl(db, p)?;
    let arg = imp.self_ty(db).type_arguments().nth(i)?;
    Some(IterParam {
        name,
        fixed: fixed(&arg),
    })
}

// `Item = char`, but not `I::Item`, nor the `T` of `impl<T, I: Iterator<Item = T>> .. for Evens<I>`,
// which is another name for it. The `T` of a second `J: Iterator<Item = T>` is `I`'s, so `J` has none.
fn is_fixed(db: &RootDatabase, owner: TypeParam, item: &Type<'_>) -> bool {
    let own = |p: TypeParam| declared(db, p).unwrap_or(p);
    let named =
        item_param(db, item).or_else(|| item.as_type_param(db).and_then(|p| item_of_param(db, p)));
    named.is_none_or(|p| own(p) != own(owner))
}

// The local type an impl is for, with its parameters.
fn impl_target(db: &RootDatabase, p: TypeParam) -> Option<(Impl, Vec<TypeParam>)> {
    let GenericDef::Impl(imp) = p.parent(db) else {
        return None;
    };
    let adt = imp.self_ty(db).as_adt()?;
    let local = adt.module(db).krate(db).origin(db).is_local();
    local.then(|| (imp, type_params(db, adt)))
}

// The struct's own name for the impl parameter `p`: `T` for the `U` of `impl<U> G<U>`.
fn declared(db: &RootDatabase, p: TypeParam) -> Option<TypeParam> {
    let (imp, own) = impl_target(db, p)?;
    let i = imp
        .self_ty(db)
        .type_arguments()
        .position(|a| a.as_type_param(db) == Some(p))?;
    own.get(i).copied()
}

// For the `T` of `impl<T, I: Iterator<Item = T>> .. for Evens<I>`: the struct's `I`.
fn item_of_param(db: &RootDatabase, p: TypeParam) -> Option<TypeParam> {
    let (imp, _) = impl_target(db, p)?;
    if declared(db, p).is_some() {
        return None;
    }
    GenericDef::Impl(imp)
        .type_or_const_params(db)
        .into_iter()
        .filter_map(|q| q.as_type_param(db))
        .filter(|q| q.trait_bounds(db).into_iter().any(|t| is_iterator(db, t)))
        .find(|q| {
            let item = q.ty(db).iterator_item(db);
            item.and_then(|t| t.as_type_param(db)) == Some(p)
        })
        .and_then(|q| declared(db, q))
}

// What Java calls a type parameter: a class declares its own once, whatever each impl says.
pub fn java_name(db: &RootDatabase, p: TypeParam) -> String {
    let own = declared(db, p)
        .or_else(|| item_of_param(db, p))
        .unwrap_or(p);
    own.name(db).as_str().to_string()
}

// An impl parameter only a bound mentions (`B` in `F: Fn(A) -> B`): the class can't declare it.
pub fn is_undeclared(db: &RootDatabase, p: TypeParam) -> bool {
    impl_target(db, p).is_some()
        && item_of_param(db, p).is_none()
        && !matches!(p.parent(db), GenericDef::Impl(imp)
            if imp.self_ty(db).generic_params(db).contains(&ra_ap_hir::GenericParam::TypeParam(p)))
}

// `struct Pairs<I> { it: I }` says nothing of `I`; `impl<I: Iterator> Iterator for Pairs<I>` does.
fn by_impl(db: &RootDatabase, p: TypeParam) -> Option<(Impl, usize)> {
    if let Some(known) = BY_IMPL.with(|m| m.borrow().get(&p).copied()) {
        return known;
    }
    let found = find_impl(db, p);
    BY_IMPL.with(|m| m.borrow_mut().insert(p, found));
    found
}

fn find_impl(db: &RootDatabase, p: TypeParam) -> Option<(Impl, usize)> {
    let GenericDef::Adt(adt @ Adt::Struct(_)) = p.parent(db) else {
        return None;
    };
    let krate = adt.module(db).krate(db);
    if !krate.origin(db).is_local() {
        return None;
    }
    let i = type_params(db, adt).iter().position(|q| *q == p)?;
    let mut loose = None;
    for imp in crate::frontend::package_impls(db) {
        let ty = imp.self_ty(db);
        if ty.as_adt() != Some(adt) {
            continue;
        }
        let Some(arg) = ty.type_arguments().nth(i) else {
            continue;
        };
        let bounded = arg
            .as_type_param(db)
            .filter(|q| q.trait_bounds(db).into_iter().any(|t| is_iterator(db, t)));
        let Some(q) = bounded else {
            continue;
        };
        let item = arg.clone().iterator_item(db);
        if item.is_some_and(|t| is_fixed(db, q, &t)) {
            return Some((imp, i));
        }
        loose.get_or_insert((imp, i));
    }
    loose
}

fn type_params(db: &RootDatabase, adt: Adt) -> Vec<TypeParam> {
    GenericDef::Adt(adt)
        .type_or_const_params(db)
        .into_iter()
        .filter_map(|p| p.as_type_param(db))
        .collect()
}

// `I::Item`, `<I as Iterator>::Item`: the parameter it belongs to, by its Java name.
pub fn item_owner(db: &RootDatabase, ty: &Type<'_>) -> Option<String> {
    let p = item_param(db, ty)?;
    Some(if self_param_of(db, p).is_some() {
        "Item".to_string()
    } else {
        java_name(db, p)
    })
}

pub fn item_param(db: &RootDatabase, ty: &Type<'_>) -> Option<TypeParam> {
    let tr = ty.as_associated_type_parent_trait(db)?;
    let name = tr.name(db);
    if !matches!(name.as_str(), "Iterator" | "IntoIterator")
        || tr.module(db).krate(db).origin(db).is_local()
        // `I::IntoIter`
        || name.as_str() == "IntoIterator" && ty.clone().impls_iterator(db)
    {
        return None;
    }
    let mut owner = None;
    ty.walk(db, |t| {
        if let Some(p) = t.as_type_param(db) {
            owner.get_or_insert(p);
        }
    });
    owner
}

// What stands at each type argument of a local type: `None` for one Java doesn't have.
pub fn adt_args<'db>(
    db: &'db RootDatabase,
    adt: Adt,
    args: Vec<Type<'db>>,
) -> Vec<Option<Type<'db>>> {
    let params = type_params(db, adt);
    args.into_iter()
        .enumerate()
        .map(|(i, arg)| {
            if params
                .get(i)
                .is_some_and(|p| super::writers::is_param(db, *p))
            {
                return None;
            }
            let Some(param) = params.get(i).and_then(|p| of(db, &p.ty(db))) else {
                return Some(arg);
            };
            if param.fixed.is_some() {
                return None;
            }
            Some(arg.clone().iterator_item(db).unwrap_or(arg))
        })
        .collect()
}

// Whether the trait's methods take a stream: `trait Ext: Iterator`.
pub fn is_iter_trait(db: &RootDatabase, tr: Trait) -> bool {
    tr.module(db).krate(db).origin(db).is_local()
        && tr
            .all_supertraits(db)
            .into_iter()
            .any(|s| is_iterator(db, s))
}
