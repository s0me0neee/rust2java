// Traits implemented for std types: `DescribeImpls.describe(x)` picks the impl by `x`'s class.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use ra_ap_hir::{
    AsAssocItem, AssocItem, AssocItemContainer, Function, GenericDef, HirDisplay, Impl, ModuleDef,
    PathResolution, Trait,
};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasArgList, ast::HasGenericParams};

use super::items::{self, method_java_name};
use super::{Cx, escape_keyword, expr};
use crate::emit::render_expr as render;
use crate::jir::{Block, Expr, Method, Stmt, StmtKind};
use crate::ty::Ty;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    // Only crate types implement it: a plain Java interface.
    Closed,
    // `impl<T> Loud for T`: its static methods take anything.
    Blanket,
    Open,
    Unsupported(&'static str),
}

enum Target {
    Crate,
    // `impl<T: Tr> Tr for &T` / `Box<T>`: Java has no such wrapper, so the impl is the inner one.
    Forwarding,
    Blanket,
    Foreign,
}

thread_local! {
    // `Ty` conversion asks for every `dyn Trait`, and has no `Cx` to cache in.
    static KINDS: RefCell<HashMap<Trait, Kind>> = RefCell::new(HashMap::new());
    static SELF_TYPED: RefCell<HashMap<Trait, bool>> = RefCell::new(HashMap::new());
}

fn pointee<'db>(db: &RootDatabase, ty: &ra_ap_hir::Type<'db>) -> ra_ap_hir::Type<'db> {
    let mut t = ty.strip_references();
    while t
        .as_adt()
        .is_some_and(|a| matches!(a.name(db).as_str(), "Box" | "Rc" | "Arc"))
    {
        let Some(inner) = t.type_arguments().next().map(|i| i.strip_references()) else {
            break;
        };
        t = inner;
    }
    t
}

fn is_local(db: &RootDatabase, m: ra_ap_hir::Module) -> bool {
    m.krate(db).origin(db).is_local()
}

fn target(db: &RootDatabase, tr: Trait, imp: Impl) -> Target {
    let ty = imp.self_ty(db);
    if ty.as_adt().is_some_and(|a| is_local(db, a.module(db))) {
        return Target::Crate;
    }
    let inner = pointee(db, &ty);
    if ty.as_type_param(db).is_some() {
        return Target::Blanket;
    }
    let wrapped = ty.is_reference()
        || ty
            .as_adt()
            .is_some_and(|a| matches!(a.name(db).as_str(), "Box" | "Rc" | "Arc"));
    let same = inner.as_dyn_trait() == Some(tr)
        || inner
            .as_type_param(db)
            .is_some_and(|p| p.trait_bounds(db).contains(&tr));
    if wrapped && same {
        Target::Forwarding
    } else {
        Target::Foreign
    }
}

pub fn kind(db: &RootDatabase, tr: Trait) -> Kind {
    if !is_local(db, tr.module(db)) {
        return Kind::Closed;
    }
    if let Some(k) = KINDS.with(|k| k.borrow().get(&tr).copied()) {
        return k;
    }
    let k = compute_kind(db, tr);
    KINDS.with(|m| m.borrow_mut().insert(tr, k));
    k
}

fn compute_kind(db: &RootDatabase, tr: Trait) -> Kind {
    let home = tr.module(db).nearest_non_block_module(db);
    let (mut crate_types, mut foreign, mut blanket) = (0, 0, 0);
    let mut elsewhere = false;
    for imp in Impl::all_for_trait(db, tr) {
        match target(db, tr, imp) {
            Target::Crate => crate_types += 1,
            Target::Forwarding => {}
            Target::Blanket => {
                blanket += 1;
                elsewhere |= imp.module(db).nearest_non_block_module(db) != home;
            }
            Target::Foreign => {
                foreign += 1;
                elsewhere |= imp.module(db).nearest_non_block_module(db) != home;
            }
        }
    }
    if foreign + blanket == 0 {
        return Kind::Closed;
    }
    let assoc_types = tr
        .items(db)
        .into_iter()
        .any(|i| matches!(i, AssocItem::TypeAlias(_)));
    if assoc_types || GenericDef::Trait(tr).type_or_const_params(db).len() > 1 {
        return Kind::Unsupported(
            "generic bound on a trait with type parameters that is implemented for std types",
        );
    }
    if elsewhere {
        return Kind::Unsupported(
            "generic bound on a trait that another module implements for std types",
        );
    }
    match (blanket, foreign + crate_types) {
        (0, _) => Kind::Open,
        (1, 0) => Kind::Blanket,
        _ => Kind::Unsupported(
            "generic bound on a trait implemented for a type parameter and for other types",
        ),
    }
}

pub fn is_open(db: &RootDatabase, tr: Trait) -> bool {
    matches!(kind(db, tr), Kind::Open | Kind::Blanket)
}

// `fn dot(&self, o: &Self)`: the interface takes its implementer as a type argument.
pub fn self_typed(db: &RootDatabase, tr: Trait) -> bool {
    if !is_local(db, tr.module(db)) {
        return false;
    }
    if let Some(k) = SELF_TYPED.with(|k| k.borrow().get(&tr).copied()) {
        return k;
    }
    let open = is_open(db, tr);
    // `Self::Node` isn't `Self`: it is the interface's `Node`.
    let is_self = |t: &ra_ap_hir::Type<'_>| {
        let (mut found, mut projected) = (false, false);
        t.walk(db, |t| {
            projected |= t.as_associated_type_parent_trait(db).is_some();
            found |= !projected
                && t.as_type_param(db)
                    .is_some_and(|p| self_param_of(db, p) == Some(tr));
        });
        found
    };
    let own = tr.items(db).into_iter().any(|i| match i {
        AssocItem::Function(f) if f.self_param(db).is_some() => {
            f.params_without_self(db).iter().any(|p| is_self(p.ty()))
                || (open && is_self(&f.ret_type(db)))
        }
        _ => false,
    });
    let k = own
        || tr
            .all_supertraits(db)
            .into_iter()
            .any(|s| s != tr && self_typed(db, s));
    SELF_TYPED.with(|m| m.borrow_mut().insert(tr, k));
    k
}

// Whether `Self` is the interface's only type argument, so a bound can spell it (`Vecish<T>`).
pub fn only_self_typed(db: &RootDatabase, tr: Trait) -> bool {
    self_typed(db, tr)
        && GenericDef::Trait(tr).type_or_const_params(db).len() <= 1
        && !tr
            .items(db)
            .into_iter()
            .any(|i| matches!(i, AssocItem::TypeAlias(_)))
}

// The trait whose `Self` a type parameter is.
pub fn self_param_of(db: &RootDatabase, p: ra_ap_hir::TypeParam) -> Option<Trait> {
    match p.parent(db) {
        GenericDef::Trait(tr) if p.is_implicit(db) => Some(tr),
        _ => None,
    }
}

pub fn is_forwarding(cx: &Cx, imp: Impl) -> bool {
    imp.trait_(cx.db).is_some_and(|tr| {
        is_local(cx.db, tr.module(cx.db)) && matches!(target(cx.db, tr, imp), Target::Forwarding)
    })
}

// The Java class an impl's `self` has: impls for two Rust types that share one clash.
fn self_class(cx: &Cx, imp: Impl) -> String {
    let java = cx.convert(&imp.self_ty(cx.db)).boxed();
    java.split('<').next().unwrap_or(&java).to_string()
}

fn foreign_impls(cx: &Cx, tr: Trait) -> Vec<Impl> {
    Impl::all_for_trait(cx.db, tr)
        .into_iter()
        .filter(|i| matches!(target(cx.db, tr, *i), Target::Foreign))
        .collect()
}

// `_u32` for `impl Kind for u32` next to `impl Kind for i32`: both would be `kind(int)`.
pub fn clash_suffix(cx: &Cx, imp: Impl, has_self: bool) -> String {
    let Some(tr) = imp
        .trait_(cx.db)
        .filter(|t| is_local(cx.db, t.module(cx.db)))
    else {
        return String::new();
    };
    if !matches!(target(cx.db, tr, imp), Target::Foreign) {
        return String::new();
    }
    let class = self_class(cx, imp);
    let clash = foreign_impls(cx, tr)
        .into_iter()
        .any(|o| o != imp && (!has_self || self_class(cx, o) == class));
    if !clash {
        return String::new();
    }
    let display = cx.module.krate(cx.db).to_display_target(cx.db);
    let name = imp.self_ty(cx.db).display(cx.db, display).to_string();
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    format!("_{}", words.join("_"))
}

// ---- calls -----------------------------------------------------------------------------------

// The trait method a call names, whether resolved to the trait or to a forwarding impl.
fn trait_method(cx: &Cx, f: Function) -> Option<(Trait, Function)> {
    match f.as_assoc_item(cx.db)?.container(cx.db) {
        AssocItemContainer::Trait(tr) => Some((tr, f)),
        AssocItemContainer::Impl(imp) if is_forwarding(cx, imp) => {
            let tr = imp.trait_(cx.db)?;
            let name = f.name(cx.db);
            let own = tr.items(cx.db).into_iter().find_map(|i| match i {
                AssocItem::Function(g) if g.name(cx.db) == name => Some(g),
                _ => None,
            })?;
            Some((tr, own))
        }
        AssocItemContainer::Impl(_) => None,
    }
}

// Whether `recv` is sure to be an object of the trait's own Java interface.
fn is_interface(cx: &Cx, recv: &ast::Expr) -> bool {
    let Some(t) = cx.sema.type_of_expr(recv) else {
        return true;
    };
    let t = pointee(cx.db, &t.original);
    if let Some(adt) = t.as_adt() {
        return is_local(cx.db, adt.module(cx.db));
    }
    t.as_dyn_trait()
        .is_some_and(|d| kind(cx.db, d) == Kind::Closed)
}

fn is_self(e: &ast::Expr) -> bool {
    super::strip_parens(e).syntax().text() == "self"
}

fn impls_class(cx: &Cx, tr: Trait) -> String {
    let base = format!("{}Impls", escape_keyword(tr.name(cx.db).as_str()));
    let home = tr.module(cx.db).nearest_non_block_module(cx.db);
    if home == cx.module {
        base
    } else {
        format!(
            "{}.{base}",
            crate::frontend::module_class_from(cx.db, cx.module, home)
        )
    }
}

pub const LOST_SELF: &str =
    "a `&mut self` call on a type parameter or `dyn` that may be a number, String or Option";

// `t.bump()` with `t: &mut T`: for a number, Java only has the value, not where it's kept.
pub fn loses_self(cx: &Cx, f: Function) -> bool {
    let Some(AssocItemContainer::Trait(tr)) = f.as_assoc_item(cx.db).map(|a| a.container(cx.db))
    else {
        return false;
    };
    f.self_param(cx.db)
        .is_some_and(|s| s.access(cx.db) == ra_ap_hir::Access::Exclusive)
        && Impl::all_for_trait(cx.db, tr)
            .into_iter()
            .any(|i| super::is_mut_ref_cell_ty(&cx.convert(&i.self_ty(cx.db))))
}

// `x.describe()` where `x` may be a std value: `DescribeImpls.describe(x)`.
pub fn method_call(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    f: Function,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let (tr, func) = trait_method(cx, f)?;
    let recv = m.receiver()?;
    let forwarded = func != f;
    let direct = !is_open(cx.db, tr)
        || is_interface(cx, &recv)
        || (is_self(&recv) && cx.self_name == "this");
    if direct && !forwarded {
        return None;
    }
    if !direct && loses_self(cx, func) {
        return Some(cx.unsupported(m.syntax(), LOST_SELF));
    }
    let r = expr::lower_expr(cx, &recv, out);
    let args = expr::call_args(cx, m, out);
    let name = method_java_name(cx, func);
    if direct {
        return Some(Expr::call(r, name, args));
    }
    let class = impls_class(cx, tr);
    // `twice(5)` would rather widen to `twice(double)` than box.
    let r = if cx.ty(&recv).is_primitive() {
        Expr::Cast("Object".into(), Box::new(r))
    } else {
        r
    };
    Some(Expr::static_call(
        format!("{class}.{name}"),
        std::iter::once(r).chain(args).collect(),
    ))
}

// `Describe::describe(&x)` / `T::describe(&x)`: the owner to call it on, if not the receiver.
pub fn ufcs_owner(cx: &Cx, c: &ast::CallExpr, f: Function) -> Option<String> {
    let (tr, _) = trait_method(cx, f)?;
    let recv = c.arg_list()?.args().next()?;
    let inner = match &recv {
        ast::Expr::RefExpr(r) => r.expr()?,
        e => e.clone(),
    };
    (is_open(cx.db, tr) && !is_interface(cx, &inner)).then(|| impls_class(cx, tr))
}

// `.map(Describe::describe)`.
pub fn method_ref_owner(cx: &Cx, tr: Trait) -> Option<String> {
    is_open(cx.db, tr).then(|| impls_class(cx, tr))
}

// ---- dispatchers -----------------------------------------------------------------------------

// The trait methods some call reaches without knowing the receiver's class.
fn used(cx: &Cx, tr: Trait) -> HashSet<Function> {
    let mut found = HashSet::new();
    for m in crate::frontend::package_modules(cx.db) {
        let src = m.definition_source(cx.db);
        if !matches!(src.value, ra_ap_hir::ModuleSource::SourceFile(_)) {
            continue;
        }
        let root = cx.sema.parse(src.file_id.original_file(cx.db));
        for n in cx.expanded_descendants(root.syntax()) {
            found.extend(used_by(cx, tr, &n, false));
        }
    }
    // A default body copied for std types calls the other methods on `self`.
    let mut todo: Vec<Function> = found.iter().copied().collect();
    while let Some(f) = todo.pop() {
        let Some(body) = cx.sema.source(f).and_then(|s| s.value.body()) else {
            continue;
        };
        for n in cx.expanded_descendants(body.syntax()) {
            if let Some(g) = used_by(cx, tr, &n, true)
                && found.insert(g)
            {
                todo.push(g);
            }
        }
    }
    found
}

fn used_by(cx: &Cx, tr: Trait, n: &SyntaxNode, in_default: bool) -> Option<Function> {
    let of = |f: Function| {
        trait_method(cx, f)
            .filter(|(t, _)| *t == tr)
            .map(|(_, f)| f)
    };
    if let Some(m) = ast::MethodCallExpr::cast(n.clone()) {
        let f = of(cx.sema.resolve_method_call(&m)?)?;
        let recv = m.receiver()?;
        let own = is_self(&recv) && n.ancestors().any(|a| ast::Trait::can_cast(a.kind()));
        return (if own {
            in_default
        } else {
            !is_interface(cx, &recv)
        })
        .then_some(f);
    }
    // `Describe::describe`, called or passed.
    let p = ast::PathExpr::cast(n.clone())?;
    match cx.sema.resolve_path(&p.path()?)? {
        PathResolution::Def(ModuleDef::Function(f)) => {
            of(f).filter(|f| f.self_param(cx.db).is_some())
        }
        _ => None,
    }
}

// The body of a method without its line numbers, to compare two impls.
fn body_text(m: &Method) -> String {
    let text = format!("{:?}", m.body);
    text.split("line: ")
        .map(|part| part.trim_start_matches(|c: char| c.is_ascii_digit()))
        .collect()
}

pub struct ForeignImpl {
    pub imp: Impl,
    pub methods: Vec<Method>,
}

// The static methods that pick an impl of `tr` by the runtime class of `self`.
pub fn dispatchers(cx: &mut Cx, tr: Trait, impls: &[ForeignImpl], line: u32) -> Vec<Method> {
    let used = used(cx, tr);
    let mut out = Vec::new();
    for item in tr.items(cx.db) {
        let AssocItem::Function(f) = item else {
            continue;
        };
        if used.contains(&f) && f.self_param(cx.db).is_some() {
            out.extend(dispatcher(cx, tr, f, impls, line));
        }
    }
    out
}

fn dispatcher(
    cx: &mut Cx,
    tr: Trait,
    f: Function,
    impls: &[ForeignImpl],
    line: u32,
) -> Option<Method> {
    let name = method_java_name(cx, f);
    let source = cx.sema.source(f)?.value;
    // The impls that define the method, one per Java class.
    let mut cases: Vec<(String, &ForeignImpl, Option<&Method>)> = Vec::new();
    for i in impls {
        if matches!(target(cx.db, tr, i.imp), Target::Blanket) {
            continue;
        }
        let class = self_class(cx, i.imp);
        let java = format!("{name}{}", clash_suffix(cx, i.imp, true));
        let own = i
            .methods
            .iter()
            .find(|m| m.header.contains(&format!(" {java}(")));
        if let Some((_, first, m)) = cases.iter().find(|(c, ..)| *c == class) {
            if m.map(body_text) != own.map(body_text) {
                let display = cx.module.krate(cx.db).to_display_target(cx.db);
                let rust = |i: Impl| i.self_ty(cx.db).display(cx.db, display).to_string();
                let what = format!(
                    "`{}` called on a type parameter or `dyn` when `{}` and `{}` implement it differently (both are Java `{class}`)",
                    f.name(cx.db).as_str(),
                    rust(first.imp),
                    rust(i.imp),
                );
                cx.unsupported(source.syntax(), &what);
            }
            continue;
        }
        cases.push((class, i, own));
    }
    if impls_define(cx, tr, f) {
        return None;
    }
    let signature = {
        let params = source.param_list().map(|p| p.syntax().text().to_string());
        let ret = source.ret_type().map(|r| r.syntax().text().to_string());
        format!("{} {}", params.unwrap_or_default(), ret.unwrap_or_default())
    };
    // `fn plus(self, o: Self) -> Self`: the caller's own type goes in and out.
    let generic_self = signature
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| w == "Self");
    let (self_java, extra) = match iter_self(cx, tr, &source) {
        Some((java, generics)) => (java, generics),
        None if generic_self => ("Self".to_string(), vec!["Self".to_string()]),
        None => ("Object".to_string(), Vec::new()),
    };
    let saved_ty = std::mem::replace(&mut cx.self_ty_java, self_java.clone());
    let saved_name = std::mem::replace(&mut cx.self_name, "self".to_string());
    let saved_line = cx.fixed_line.replace(line);
    let mut method = items::lower_static_copy(cx, &source, &extra, &self_java);
    cx.self_ty_java = saved_ty;
    cx.self_name = saved_name;
    cx.fixed_line = saved_line;

    let (head, params) = split_header(&method.header);
    let ret = head
        .rsplit_once(' ')
        .map(|(h, _)| h.trim_start_matches("public static "))
        .map(|h| h.trim_start_matches("<Self> ").to_string())
        .unwrap_or_default();
    let self_ret = generic_self && ret.contains("Self");
    let has_crate_types = Impl::all_for_trait(cx.db, tr)
        .into_iter()
        .any(|i| matches!(target(cx.db, tr, i), Target::Crate));
    // (pattern, call)
    let mut arms: Vec<(String, Expr)> = Vec::new();
    let subject = "s";
    let args = |own: &str| -> Vec<Expr> {
        params
            .iter()
            .skip(1)
            .map(|(ty, n)| match ty.as_str() {
                "Self" => Expr::Cast(
                    own.to_string(),
                    Box::new(Expr::Cast("Object".into(), Box::new(Expr::name(n)))),
                ),
                _ => Expr::name(n),
            })
            .collect()
    };
    if has_crate_types {
        let interface = crate::frontend::trait_java_name(cx.db, cx.module, tr);
        let call = Expr::call(Expr::name(subject), &name, args(&interface));
        arms.push((format!("{interface} {subject}"), call));
    }
    for (class, i, own) in &cases {
        if own.is_none() {
            continue;
        }
        let ty = cx.convert(&i.imp.self_ty(cx.db));
        let boxed = ty.boxed();
        let pattern = match boxed.split_once('<') {
            Some((_, a)) => {
                let n = top_level_args(a);
                format!("{class}<{}> {subject}", vec!["?"; n].join(", "))
            }
            None => format!("{class} {subject}"),
        };
        let generic_impl = !GenericDef::Impl(i.imp)
            .type_or_const_params(cx.db)
            .is_empty();
        let takes_self = params.iter().skip(1).any(|(ty, _)| ty == "Self");
        // `List<?>` fits a `<T> f(List<T>)`, but not a second argument of the same `T`.
        let own = if generic_impl && takes_self {
            class.clone()
        } else {
            ty.java()
        };
        let recv = if own == *class && !(generic_impl && takes_self) || generic_impl && !takes_self
        {
            Expr::name(subject)
        } else {
            Expr::Cast(own.clone(), Box::new(Expr::name(subject)))
        };
        let java = format!("{name}{}", clash_suffix(cx, i.imp, true));
        let args = std::iter::once(recv).chain(args(&own)).collect();
        arms.push((pattern, Expr::static_call(java, args)));
    }
    let unit = ret == "void";
    let stmt = |k: StmtKind| Stmt::new(line, k);
    let block = |stmts: Vec<Stmt>| Block {
        stmts,
        close_line: line,
    };
    let result = |call: Expr| match (unit, self_ret) {
        (true, _) => vec![stmt(StmtKind::Expr(call)), stmt(StmtKind::Return(None))],
        (_, true) => vec![stmt(StmtKind::Return(Some(Expr::Cast(
            ret.clone(),
            Box::new(Expr::Cast("Object".into(), Box::new(call))),
        ))))],
        _ => vec![stmt(StmtKind::Return(Some(call)))],
    };
    match &mut method.body {
        // A default body answers for every std type that doesn't override it.
        Some(body) => {
            let mut stmts: Vec<Stmt> = arms
                .into_iter()
                .map(|(pattern, call)| {
                    stmt(StmtKind::If {
                        cond: Expr::InstanceOf(Box::new(Expr::name("self")), pattern),
                        then: block(result(call)),
                        els: None,
                    })
                })
                .collect();
            stmts.append(&mut body.stmts);
            body.stmts = stmts;
            body.close_line = line;
        }
        None => {
            let arms: Vec<String> = arms
                .into_iter()
                .map(|(pattern, call)| {
                    let call = render(&call);
                    let object = if self_ret { "(Object) " } else { "" };
                    format!("case {pattern} -> {object}{call};")
                })
                .collect();
            let object = if generic_self { "(Object) " } else { "" };
            let head = match (unit, self_ret) {
                (true, _) => String::new(),
                (_, true) => format!("return ({ret}) "),
                _ => "return ".to_string(),
            };
            let end = if unit { "" } else { ";" };
            let text = format!(
                "{head}switch ({object}self) {{ {} default -> throw new IllegalStateException(); }}{end}",
                arms.join(" ")
            );
            method.body = Some(block(vec![stmt(StmtKind::Raw(text))]));
        }
    }
    method.line = line;
    Some(method)
}

// `trait Ext: Iterator`: `self` is a `Stream<Item>`, with the bounds `f` puts on `Self::Item`.
fn iter_self(cx: &mut Cx, tr: Trait, f: &ast::Fn) -> Option<(String, Vec<String>)> {
    if !super::iter_params::is_iter_trait(cx.db, tr) {
        return None;
    }
    let sp = cx.sema.to_def(f)?.self_param(cx.db)?;
    let ty = cx.convert(&sp.ty(cx.db));
    let java = match super::iter::mut_iter_param(&ty) {
        Some(t) => format!("ListIterator<{}>", t.boxed()),
        None => ty.strip_refs().java(),
    };
    let fixed = matches!(ty.strip_refs(), Ty::Iter(t) if **t != Ty::Param("Item".into()));
    let generics = if fixed {
        Vec::new()
    } else {
        vec![items::item_param(cx, f.where_clause())]
    };
    Some((java, generics))
}

// A blanket impl that defines `f` already takes any receiver.
fn impls_define(cx: &Cx, tr: Trait, f: Function) -> bool {
    Impl::all_for_trait(cx.db, tr)
        .into_iter()
        .filter(|i| matches!(target(cx.db, tr, *i), Target::Blanket))
        .any(|i| {
            i.items(cx.db)
                .into_iter()
                .any(|it| matches!(it, AssocItem::Function(g) if g.name(cx.db) == f.name(cx.db)))
        })
}

fn top_level_args(args: &str) -> usize {
    let mut depth = 0;
    let mut n = 1;
    for c in args.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => n += 1,
            _ => {}
        }
    }
    n
}

// `static int f(Object self, int[] n)` -> (`static int f`, [("Object", "self"), ("int[]", "n")]).
fn split_header(header: &str) -> (String, Vec<(String, String)>) {
    let open = header.find('(').unwrap_or(header.len());
    let list = header[open..].trim_start_matches('(').trim_end_matches(')');
    let (mut params, mut depth, mut start) = (Vec::new(), 0, 0);
    let mut push = |p: &str| {
        if let Some((ty, name)) = p.trim().rsplit_once(' ') {
            params.push((ty.to_string(), name.to_string()));
        }
    };
    for (i, c) in list.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                push(&list[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    push(&list[start..]);
    (header[..open].to_string(), params)
}
