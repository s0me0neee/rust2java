// Copies of Rust values. A Java collection copied with `new ArrayList<>(v)` shares its elements,
// so an element Rust would duplicate is copied too, if code anywhere in the crate changes its type
// in place. `Rc`/`Arc` and references are shared in Rust as well.

use std::collections::HashSet;

use ra_ap_hir::{Adt, Function, GenericDef, ModuleDef, PathResolution, Type, TypeParam};
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

use super::generics::Need;
use super::{Cx, expr, iter_params, values};
use crate::jir::{Expr, LambdaBody, Stmt};
use crate::ty::Ty;

fn is_local(cx: &Cx, adt: Adt) -> bool {
    adt.module(cx.db).krate(cx.db).origin(cx.db).is_local()
}

fn std_name(cx: &Cx, ty: &Type<'_>) -> Option<String> {
    let adt = ty.as_adt().filter(|a| !is_local(cx, *a))?;
    Some(adt.name(cx.db).as_str().to_string())
}

// The parameter whose values `ty` names: `T`, or the `I` of `I::Item`.
fn param_of(cx: &Cx, ty: &Type<'_>) -> Option<TypeParam> {
    ty.as_type_param(cx.db)
        .or_else(|| iter_params::item_param(cx.db, ty))
}

fn type_params(cx: &Cx, def: GenericDef) -> Vec<TypeParam> {
    def.type_or_const_params(cx.db)
        .into_iter()
        .filter_map(|p| p.as_type_param(cx.db))
        .collect()
}

// Whether some use of `p` fills it with a type whose copies need their own objects.
fn duplicated(cx: &mut Cx, p: TypeParam) -> bool {
    if cx.copied_params.is_none() {
        // Also ends the recursion: `fresh` below reads what is known so far.
        cx.copied_params = Some(HashSet::new());
        let uses = param_uses(cx);
        loop {
            let mut grown = false;
            for (p, ty) in &uses {
                if !cx.copied_params.as_ref().unwrap().contains(p) && fresh(cx, ty) {
                    cx.copied_params.as_mut().unwrap().insert(*p);
                    grown = true;
                }
            }
            if !grown {
                break;
            }
        }
    }
    cx.copied_params.as_ref().unwrap().contains(&p)
}

// Every type a crate function's or type's parameter stands for somewhere in the crate.
fn param_uses<'db>(cx: &Cx<'_, 'db>) -> Vec<(TypeParam, Type<'db>)> {
    let mut out = Vec::new();
    let mut add = |p: TypeParam, ty: Type<'db>| {
        // An iterator parameter stands for its items.
        let ty = match iter_params::of(cx.db, &p.ty(cx.db)) {
            Some(_) => ty.clone().iterator_item(cx.db).unwrap_or(ty),
            None => ty,
        };
        out.push((p, ty));
    };
    for node in super::items::crate_files(cx)
        .iter()
        .flat_map(|f| cx.expanded_descendants(f))
    {
        for (p, ty) in call_uses(cx, &node) {
            add(p, ty);
        }
        let Some(t) = ast::Expr::cast(node).and_then(|e| cx.sema.type_of_expr(&e)) else {
            continue;
        };
        t.original.walk(cx.db, |t| {
            if let Some(adt) = t.as_adt().filter(|a| is_local(cx, *a)) {
                for (p, arg) in type_params(cx, adt.into())
                    .into_iter()
                    .zip(t.type_arguments())
                {
                    add(p, arg);
                }
            }
        });
    }
    out
}

fn call_uses<'db>(cx: &Cx<'_, 'db>, node: &SyntaxNode) -> Vec<(TypeParam, Type<'db>)> {
    let resolved = if let Some(m) = ast::MethodCallExpr::cast(node.clone()) {
        cx.sema
            .resolve_method_call_fallback(&m)
            .and_then(|(f, subst)| Some((f.left()?, subst?)))
    } else {
        ast::PathExpr::cast(node.clone())
            .and_then(|p| cx.sema.resolve_path_with_subst(&p.path()?))
            .and_then(|(res, subst)| match res {
                PathResolution::Def(ModuleDef::Function(f)) => Some((f, subst?)),
                _ => None,
            })
    };
    let Some((f, subst)) = resolved else {
        return Vec::new();
    };
    if !f.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
        return Vec::new();
    }
    let params = fn_params(cx, f);
    subst
        .types(cx.db)
        .into_iter()
        .filter_map(|(n, ty)| {
            let p = params
                .iter()
                .find(|p| p.name(cx.db).as_str() == n.as_str())?;
            Some((*p, ty))
        })
        .collect()
}

// A function's own parameters, then those of its `impl` or `trait`.
fn fn_params(cx: &Cx, f: Function) -> Vec<TypeParam> {
    use ra_ap_hir::{AsAssocItem, AssocItemContainer};
    let mut out = type_params(cx, f.into());
    if let Some(item) = f.as_assoc_item(cx.db) {
        out.extend(match item.container(cx.db) {
            AssocItemContainer::Impl(i) => type_params(cx, i.into()),
            AssocItemContainer::Trait(t) => type_params(cx, t.into()),
        });
    }
    out
}

// The parameters a derived `clone()` of `adt` needs a copier for.
fn copied_args(cx: &mut Cx, adt: Adt) -> Vec<TypeParam> {
    if values::clones_by_hand(cx, adt) {
        return Vec::new();
    }
    let params = type_params(cx, adt.into());
    params.into_iter().filter(|p| duplicated(cx, *p)).collect()
}

// `UnaryOperator<T> copy_t` for the derived `clone()` of the type declared at `node`.
pub fn clone_params(cx: &mut Cx, node: &SyntaxNode) -> Vec<String> {
    let adt = node
        .ancestors()
        .find_map(ast::Adt::cast)
        .and_then(|a| cx.sema.to_def(&a));
    let Some(adt) = adt else { return Vec::new() };
    let mut out = Vec::new();
    for p in copied_args(cx, adt) {
        let name = iter_params::java_name(cx.db, p);
        let java = format!("copy_{}", name.to_lowercase());
        out.push(format!("UnaryOperator<{name}> {java}"));
        cx.suppliers.insert((name, Need::Clone), java);
    }
    out
}

// The function copying a `T` inside the current method, if it was handed one.
fn copier(cx: &mut Cx, p: TypeParam) -> Option<Expr> {
    let name = iter_params::java_name(cx.db, p);
    if let Some(j) = cx.suppliers.get(&(name.clone(), Need::Clone)) {
        return Some(Expr::raw(j.clone()));
    }
    let f = cx.fn_def?;
    let source = cx.sema.source(f)?.value;
    let need = (f, p.name(cx.db).as_str().to_string());
    let asked = cx
        .supplier_fns
        .get(&f)
        .is_some_and(|n| n.contains(&(need.1.clone(), Need::Clone)));
    if super::generics::fixed_signature(&source) || asked {
        let what = format!(
            "copying a `{name}` in a trait method, whose Java signature has no room for how"
        );
        cx.unsupported(source.syntax(), &what);
    } else if !cx.learned.borrow().copiers.contains(&need) {
        cx.learned.borrow_mut().copiers.push(need);
    }
    None
}

// The argument for a `UnaryOperator<T>` where `T` is `ty`.
pub fn copier_for<'db>(cx: &mut Cx<'_, 'db>, ty: &Type<'db>) -> Expr {
    // An iterator parameter stands for its items.
    let item = ty
        .clone()
        .impls_iterator(cx.db)
        .then(|| ty.clone().iterator_item(cx.db));
    let ty = &item.flatten().unwrap_or_else(|| ty.clone());
    if !fresh(cx, ty) {
        lambda_params!(cx; x);
        return Expr::raw(format!("{x} -> {x}"));
    }
    if let Some(p) = param_of(cx, ty) {
        return copier(cx, p).unwrap_or_else(|| Expr::raw("null"));
    }
    match ty.as_adt().filter(|a| is_local(cx, *a)) {
        Some(adt) if copied_args(cx, adt).is_empty() => {
            Expr::raw(format!("{}::clone", super::items::adt_java_name(cx, adt)))
        }
        _ => each(cx, ty),
    }
}

// Whether a duplicate of a `ty` value may not share its Java object.
pub fn fresh<'db>(cx: &mut Cx<'_, 'db>, ty: &Type<'db>) -> bool {
    fresh_in(cx, ty, &mut Vec::new())
}

fn fresh_in<'db>(cx: &mut Cx<'_, 'db>, ty: &Type<'db>, seen: &mut Vec<Adt>) -> bool {
    if ty.is_reference() || ty.is_raw_ptr() {
        return false;
    }
    if let Some(p) = param_of(cx, ty) {
        return duplicated(cx, p);
    }
    if let Some(e) = element(cx, ty) {
        return values::changed_in_place(cx, ty) || fresh_in(cx, &e, seen);
    }
    if ty.is_tuple() {
        return ty.tuple_fields(cx.db).iter().any(|t| fresh_in(cx, t, seen));
    }
    if values::object_clone(cx, ty).is_some() {
        return true;
    }
    let Some(adt) = ty.as_adt() else {
        return false;
    };
    let args: Vec<Type<'db>> = ty.type_arguments().collect();
    if !is_local(cx, adt) {
        let holds = matches!(
            adt.name(cx.db).as_str(),
            "Option"
                | "Result"
                | "Box"
                | "HashMap"
                | "BTreeMap"
                | "HashSet"
                | "BTreeSet"
                | "VecDeque"
                | "BinaryHeap"
                | "LinkedList"
                | "Reverse"
        );
        return holds
            && (values::changed_in_place(cx, ty) || args.iter().any(|t| fresh_in(cx, t, seen)));
    }
    if seen.contains(&adt) {
        return false;
    }
    seen.push(adt);
    values::changed_in_place(cx, ty)
        || values::clones_by_hand(cx, adt)
        || args.iter().any(|t| fresh_in(cx, t, seen))
        || field_types(cx, adt).iter().any(|t| fresh_in(cx, t, seen))
}

fn field_types<'db>(cx: &Cx<'_, 'db>, adt: Adt) -> Vec<Type<'db>> {
    match adt {
        Adt::Struct(s) => s.fields(cx.db).iter().map(|f| f.ty(cx.db)).collect(),
        Adt::Enum(e) => e
            .variants(cx.db)
            .iter()
            .flat_map(|v| v.fields(cx.db))
            .map(|f| f.ty(cx.db))
            .collect(),
        Adt::Union(_) => Vec::new(),
    }
}

// The element type of a `Vec`, array or slice.
pub fn element<'db>(cx: &Cx<'_, 'db>, ty: &Type<'db>) -> Option<Type<'db>> {
    if let Some(e) = ty.as_slice() {
        return Some(e);
    }
    if ty.is_array() {
        // `[T; N]` has no known length: its element is the next type inside it.
        let mut inner = Vec::new();
        ty.walk(cx.db, |t| inner.push(t));
        return inner.into_iter().nth(1);
    }
    (std_name(cx, ty)? == "Vec")
        .then(|| ty.type_arguments().next())
        .flatten()
}

// Whether copying the container alone would leave the copy sharing something it may not.
pub fn deep<'db>(cx: &mut Cx<'_, 'db>, ty: &Type<'db>) -> bool {
    if ty.is_reference() {
        return false;
    }
    if let Some(p) = param_of(cx, ty) {
        return duplicated(cx, p);
    }
    if let Some(adt) = ty.as_adt().filter(|a| is_local(cx, *a)) {
        return !copied_args(cx, adt).is_empty();
    }
    if let Some(e) = element(cx, ty) {
        return fresh(cx, &e);
    }
    if ty.is_tuple() || ty.as_dyn_trait().is_some() {
        return fresh(cx, ty);
    }
    match std_name(cx, ty).as_deref() {
        Some(
            "Option" | "Result" | "HashMap" | "BTreeMap" | "HashSet" | "BTreeSet" | "VecDeque"
            | "BinaryHeap" | "LinkedList",
        ) => {
            let args: Vec<Type<'db>> = ty.type_arguments().collect();
            args.iter().any(|t| fresh(cx, t))
        }
        Some("Box") => match ty.type_arguments().next() {
            Some(t) => deep(cx, &t),
            None => false,
        },
        _ => false,
    }
}

// `x -> copy of x`.
fn each<'db>(cx: &mut Cx<'_, 'db>, ty: &Type<'db>) -> Expr {
    // The name stays taken inside the body: a nested copy has its own.
    let item = cx.fresh_param("item");
    let body = copy(cx, Expr::name(item.clone()), ty);
    cx.release_param(&item);
    Expr::Lambda {
        params: vec![item],
        body: LambdaBody::Expr(Box::new(body)),
    }
}

// `map` over copies: a `Map.Entry` or `Optional` result needs its type spelled, since javac would
// infer `Map.Entry<Integer, ArrayList<..>>`; so does a list (`spell`) unless a collector takes it.
pub fn map_each<'db>(cx: &mut Cx<'_, 'db>, src: Expr, ty: &Type<'db>, spell: bool) -> Expr {
    let java = cx.convert(ty);
    let wrapper = matches!(
        java.strip_refs(),
        Ty::Tuple(_) | Ty::Range { .. } | Ty::Option(_) | Ty::Result(..)
    ) || spell && values::kind(java.strip_refs()).is_some();
    let f = each(cx, ty);
    if wrapper && java.is_nameable() {
        return Expr::call(src, &format!("<{}>map", java.strip_refs().boxed()), vec![f]);
    }
    Expr::call(src, "map", vec![f])
}

fn collected<'db>(cx: &mut Cx<'_, 'db>, v: Expr, item: &Type<'db>, supplier: &str) -> Expr {
    let items = map_each(cx, Expr::call(v, "stream", vec![]), item, false);
    let to = Expr::raw(format!("Collectors.toCollection({supplier})"));
    Expr::call(items, "collect", vec![to])
}

// A copy of `v`, which must be a name or field when `ty` is a tuple or sorted collection.
pub fn copy<'db>(cx: &mut Cx<'_, 'db>, v: Expr, ty: &Type<'db>) -> Expr {
    let new = |t: &str, e: Expr| Expr::New {
        ty: t.into(),
        args: vec![e],
    };
    if ty.is_reference() {
        return v;
    }
    if let Some(p) = param_of(cx, ty) {
        if !duplicated(cx, p) {
            return v;
        }
        return match copier(cx, p) {
            Some(f) => Expr::call(f, "apply", vec![v]),
            None => v,
        };
    }
    if let Some(e) = element(cx, ty) {
        if !fresh(cx, &e) {
            return new("ArrayList<>", v);
        }
        return collected(cx, v, &e, "ArrayList::new");
    }
    if ty.is_tuple() {
        if !fresh(cx, ty) {
            return v;
        }
        let java = cx.convert(ty);
        let Ty::Tuple(parts) = java.strip_refs() else {
            return v;
        };
        let fields = ty.tuple_fields(cx.db);
        let args = fields
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let part = Expr::call(v.clone(), crate::tuples::accessor(parts, i), vec![]);
                copy_part(cx, part, t)
            })
            .collect();
        return expr::tuple_expr(cx, &java, args);
    }
    if let Some(f) = values::object_clone(cx, ty) {
        let owner = super::items::static_owner(cx, f);
        return Expr::static_call(format!("{owner}.clone"), vec![v]);
    }
    let Some(adt) = ty.as_adt() else {
        return v;
    };
    if is_local(cx, adt) {
        let constants = matches!(adt, Adt::Enum(e) if e.variants(cx.db).iter()
            .all(|v| v.kind(cx.db) == ra_ap_hir::StructKind::Unit));
        if constants {
            return v;
        }
        let needed = copied_args(cx, adt);
        let given: Vec<Type<'db>> = type_params(cx, adt.into())
            .iter()
            .zip(ty.type_arguments())
            .filter(|(p, _)| needed.contains(p))
            .map(|(_, t)| t)
            .collect();
        let copiers = given.iter().map(|t| copier_for(cx, t)).collect();
        return Expr::call(v, "clone", copiers);
    }
    let args: Vec<Type<'db>> = ty.type_arguments().collect();
    let first = args.first().cloned();
    let first_fresh = first.as_ref().is_some_and(|t| fresh(cx, t));
    let text = crate::emit::render_expr(&v);
    match (adt.name(cx.db).as_str(), first) {
        ("Box", Some(t)) => copy(cx, v, &t),
        ("Option" | "Result", Some(t)) if first_fresh => map_each(cx, v, &t, false),
        ("VecDeque" | "LinkedList", Some(t)) if first_fresh => {
            collected(cx, v, &t, "ArrayDeque::new")
        }
        ("VecDeque" | "LinkedList", _) => new("ArrayDeque<>", v),
        ("HashSet", Some(t)) if first_fresh => collected(cx, v, &t, "HashSet::new"),
        ("HashSet", _) => new("HashSet<>", v),
        ("BTreeSet", Some(t)) if first_fresh => collected(
            cx,
            v,
            &t,
            &format!("() -> new TreeSet<>({text}.comparator())"),
        ),
        ("BTreeSet", _) => new("TreeSet<>", v),
        ("BinaryHeap", Some(t)) if first_fresh => collected(
            cx,
            v,
            &t,
            &format!("() -> new PriorityQueue<>({text}.comparator())"),
        ),
        ("BinaryHeap", _) => new("PriorityQueue<>", v),
        (map @ ("HashMap" | "BTreeMap"), Some(k)) => {
            let java = if map == "HashMap" {
                "HashMap"
            } else {
                "TreeMap"
            };
            let val_fresh = args.get(1).is_some_and(|t| fresh(cx, t));
            if !first_fresh && !val_fresh {
                return new(&format!("{java}<>"), v);
            }
            let e = cx.fresh_param("e");
            let part = |cx: &mut Cx<'_, 'db>, get: &str, t: &Type<'db>| {
                let got = Expr::call(Expr::name(e.clone()), get, vec![]);
                let body = copy_part(cx, got, t);
                Expr::Lambda {
                    params: vec![e.clone()],
                    body: LambdaBody::Expr(Box::new(body)),
                }
            };
            let key = if first_fresh {
                part(cx, "getKey", &k)
            } else {
                Expr::raw("Map.Entry::getKey")
            };
            let val = if val_fresh {
                part(cx, "getValue", &args[1])
            } else {
                Expr::raw("Map.Entry::getValue")
            };
            cx.release_param(&e);
            lambda_params!(cx; a, b);
            let supplier = if map == "HashMap" {
                "HashMap::new".to_string()
            } else {
                format!("() -> new TreeMap<>({text}.comparator())")
            };
            let entries = Expr::call(Expr::call(v, "entrySet", vec![]), "stream", vec![]);
            let to_map = Expr::call(
                Expr::raw("Collectors"),
                "toMap",
                vec![
                    key,
                    val,
                    Expr::raw(format!("({a}, {b}) -> {b}")),
                    Expr::raw(supplier),
                ],
            );
            Expr::call(entries, "collect", vec![to_map])
        }
        _ => v,
    }
}

// A copy of a value inside another: only what may not be shared.
pub fn copy_part<'db>(cx: &mut Cx<'_, 'db>, v: Expr, ty: &Type<'db>) -> Expr {
    if fresh(cx, ty) { copy(cx, v, ty) } else { v }
}

// `v.clone()`, `v.to_vec()`: a copy whose elements need copying too.
pub fn method<'db>(
    cx: &mut Cx<'_, 'db>,
    m: &ast::MethodCallExpr,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let name = super::iter::method_name(m);
    if !matches!(name.as_str(), "clone" | "to_vec" | "to_owned") {
        return None;
    }
    let ty = result_type(cx, m)?;
    let recv = m.receiver()?;
    // A cell or iterator has its own way to be copied.
    let of = cx.sema.type_of_expr(&recv)?.original;
    let shared = ["Rc", "Arc", "Cell", "RefCell"];
    if std_name(cx, &of.strip_references()).is_some_and(|n| shared.contains(&n.as_str()))
        || !deep(cx, &ty) && element(cx, &ty).is_none()
    {
        return None;
    }
    let java = cx.convert(&ty);
    let v = expr::lower_expr(cx, &recv, out);
    let v = if needs_name(cx, &ty) {
        super::std_map::simple(cx, v, &java, cx.line(m.syntax()), out)
    } else {
        v
    };
    Some(copy(cx, v, &ty))
}

// The type a `clone()`-like call returns.
fn result_type<'db>(cx: &Cx<'_, 'db>, m: &ast::MethodCallExpr) -> Option<Type<'db>> {
    let ty = cx
        .sema
        .type_of_expr(&ast::Expr::MethodCallExpr(m.clone()))?;
    Some(ty.original)
}

// Whether `v` can be written twice in `copy`'s result.
fn needs_name(cx: &Cx, ty: &Type<'_>) -> bool {
    ty.is_tuple()
        || matches!(
            std_name(cx, ty).as_deref(),
            Some("BTreeMap" | "BTreeSet" | "BinaryHeap")
        )
}

// The place expression `e` is a `const`, whose every use is a new value.
pub fn is_const_path(cx: &Cx, e: &ast::Expr) -> bool {
    let ast::Expr::PathExpr(p) = e else {
        return false;
    };
    matches!(
        p.path().and_then(|p| cx.sema.resolve_path(&p)),
        Some(ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::Const(
            _
        )))
    )
}
