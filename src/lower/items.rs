// Items: module class, functions, consts, structs, enums, impls, traits.

use ra_ap_hir::{
    Adt, AsAssocItem, AssocItemContainer, Function, HasSource, Impl, ModuleDef, StructKind, Trait,
    Variant,
};
use ra_ap_syntax::{
    AstNode, SyntaxNode, ast, ast::HasArgList, ast::HasAttrs, ast::HasGenericParams,
    ast::HasModuleItem, ast::HasName, ast::HasTypeBounds, ast::HasVisibility,
};

use super::generics::Need;
use super::stmt::{self, Dest};
use super::{Cx, escape_keyword, expr, std_map, traits};
use crate::frontend::{module_class_from, pascal_case, trait_java_name};
use crate::jir::{Class, Expr, Member, Method, Stmt, StmtKind};
use crate::ty::{Int, Ty};

// A field of a struct or enum variant, as Java sees it.
#[derive(Clone)]
struct FieldInfo {
    line: u32,
    name: String,
    ty: Ty,
    vis: String,
    plain_enum: bool,
    // Safe to share (not copy) when cloning: Java records are immutable, containers are not.
    shallow_clone: bool,
    // The field's type as written, for a derived `clone()`.
    ast: Option<ast::Type>,
    // A const generic kept as a field: not part of the Rust value.
    hidden: bool,
}

// The Java type an impl block's items belong to.
struct Target {
    java: String,
    // Data enums are emitted as an interface, so their instance methods need `default`.
    interface: bool,
    // Type parameters of the type; static methods must redeclare them in Java.
    generics: Vec<String>,
}

pub fn lower_source_file(cx: &mut Cx, file: &ast::SourceFile, is_root: bool) -> Class {
    let items: Vec<ast::Item> = file.items().filter(|i| !is_test_only(i)).collect();
    traits::collect(cx, &items);
    let mut members = Vec::new();
    lower_items(cx, &items, &mut members);
    // Macro methods sit where their `macro_rules!` was written.
    for m in std::mem::take(&mut cx.macro_method_defs) {
        let at = members
            .iter()
            .position(|x| member_line(x) > m.line)
            .unwrap_or(members.len());
        members.insert(at, Member::Method(m));
    }
    if is_root && !(crate::mode::simple() && plain_main(cx, &mut members)) {
        let entry = entry_point(cx, file);
        cx.file_trailer.push(entry);
    }
    let fin = if crate::mode::simple() { "" } else { "final " };
    Class {
        line: 1,
        header: format!("public {fin}class {}", cx.class_name),
        members,
        close_line: 1,
        trailer: Vec::new(),
    }
}

fn entry_point(cx: &mut Cx, file: &ast::SourceFile) -> String {
    let ret = file.items().find_map(|i| match i {
        ast::Item::Fn(f) if f.name().is_some_and(|n| n.text() == "main") => f
            .ret_type()
            .and_then(|t| t.ty())
            .and_then(|t| cx.sema.resolve_type(&t))
            .map(|t| cx.convert(&t)),
        _ => None,
    });
    let call = match ret {
        // An `ExitCode`.
        Some(Ty::Int(_)) => "System.exit(main());".into(),
        Some(Ty::Result(ok, _)) if crate::mode::throws() && matches!(*ok, Ty::Int(_)) => {
            "System.exit(main());".into()
        }
        Some(Ty::Result(ok, err)) => {
            // The pattern variable is Object; user error types need their Java type for `debug()`.
            let value = if err.is_nameable() {
                Expr::Cast(err.java(), Box::new(Expr::name("e")))
            } else {
                Expr::name("e")
            };
            let debug = crate::lower::fmt::debug(cx, value, &err);
            let failed = format!(
                "instanceof Err<?, ?>(var e)) {{ System.err.println(\"Error: \" + ({})); System.exit(1); }}",
                crate::emit::render_expr(&debug)
            );
            match *ok {
                Ty::Int(_) => {
                    format!("var code = main(); if (code {failed} System.exit(code.unwrap());")
                }
                _ => format!("if (main() {failed}"),
            }
        }
        _ => "main();".into(),
    };
    let call = if cx.uses_threads {
        format!("GIL.lock(); {call}")
    } else {
        call
    };
    let (field, keep) = if cx.uses_args {
        ("static String[] ARGS; ", "ARGS = args; ")
    } else {
        ("", "")
    };
    let panic = "catch (RuntimeException e) { System.out.flush(); System.err.println(\"thread 'main' panicked:\\n\" + e.getMessage()); System.exit(101); }";
    if !has_recursion(file) {
        return format!(
            "{field}public static void main(String[] args) {{ {keep}try {{ {call} }} {panic} }}"
        );
    }
    // Rust's main thread has an 8 MB stack; Java's default would overflow on deep recursion.
    format!(
        "{field}public static void main(String[] args) throws InterruptedException {{ {keep}Thread t = new Thread(null, () -> {{ try {{ {call} }} {panic} catch (StackOverflowError e) {{ System.out.flush(); System.err.println(\"thread 'main' has overflowed its stack\"); System.exit(134); }} }}, \"main\", 1L << 29); t.start(); t.join(); }}"
    )
}

fn interior_mut_text(t: &str) -> bool {
    ["Cell", "Mutex", "RwLock", "Atomic"]
        .iter()
        .any(|w| t.contains(w))
}

// Simple mode: the Rust `main` itself is the Java entry point. False when it returns a value
// (a Result kept as a value), which still needs the exact-mode wrapper.
fn plain_main(cx: &mut Cx, members: &mut [Member]) -> bool {
    let Some(m) = members.iter_mut().find_map(|m| match m {
        Member::Method(m) if m.header == "static void main()" => Some(m),
        _ => None,
    }) else {
        return false;
    };
    // A Rust `let args = ...` keeps its name; the parameter steps aside.
    let param = if cx.file_idents.contains("args") {
        "argv"
    } else {
        "args"
    };
    m.header = format!("public static void main(String[] {param})");
    if cx.uses_threads
        && let Some(body) = &mut m.body
    {
        body.stmts
            .insert(0, Stmt::new(m.line, StmtKind::Raw("GIL.lock();".into())));
    }
    if cx.uses_args
        && let Some(body) = &mut m.body
    {
        body.stmts.insert(
            0,
            Stmt::new(m.line, StmtKind::Raw(format!("ARGS = {param};"))),
        );
        cx.file_trailer.push("static String[] ARGS;".into());
    }
    true
}

// A function that calls itself (directly, by name) anywhere in the file.
fn has_recursion(file: &ast::SourceFile) -> bool {
    file.syntax()
        .descendants()
        .filter_map(ast::Fn::cast)
        .any(|f| {
            let (Some(name), Some(body)) = (f.name(), f.body()) else {
                return false;
            };
            let name = name.text().to_string();
            body.syntax().descendants().any(|n| {
                let callee = if let Some(c) = ast::CallExpr::cast(n.clone()) {
                    c.expr().and_then(|e| match e {
                        ast::Expr::PathExpr(p) => p.path()?.segment()?.name_ref(),
                        _ => None,
                    })
                } else {
                    ast::MethodCallExpr::cast(n).and_then(|m| m.name_ref())
                };
                callee.is_some_and(|c| c.text().to_string() == name)
            })
        })
}

// A crate `macro_rules!` called in item position stands for the items it expands to.
fn expand_item_macros(cx: &Cx, items: &[ast::Item]) -> Vec<ast::Item> {
    let mut out = Vec::new();
    for item in items {
        if let ast::Item::MacroCall(mc) = item
            && cx
                .sema
                .resolve_macro_call(mc)
                .is_some_and(|m| m.module(cx.db).krate(cx.db).origin(cx.db).is_local())
            && let Some(exp) = cx.sema.expand_macro_call(mc)
            && let Some(expanded) = ast::MacroItems::cast(exp.value)
        {
            let inner: Vec<ast::Item> = expanded.items().collect();
            out.extend(expand_item_macros(cx, &inner));
        } else {
            out.push(item.clone());
        }
    }
    out
}

// Lowers one item list (a file or an inline `mod` body) into Java members.
fn lower_items(cx: &mut Cx, items: &[ast::Item], members: &mut Vec<Member>) {
    let items = &expand_item_macros(cx, items);
    let adts: Vec<Option<Adt>> = items.iter().map(|i| adt_of_item(cx, i)).collect();
    let mut claimed = vec![false; items.len()];
    // Foreign trait impls share one `<Trait>Impls` class per trait.
    let mut impl_classes: Vec<(String, usize)> = Vec::new();
    let mut open: Vec<(Trait, String, Vec<super::open::ForeignImpl>)> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if claimed[i] {
            continue;
        }
        match item {
            ast::Item::Struct(s) => {
                let impls = claim_impls(cx, items, adts[i], &mut claimed);
                // A field `world` hides the class of the module `world`.
                let fields = match s.field_list() {
                    Some(ast::FieldList::RecordFieldList(l)) => l.fields().collect(),
                    _ => Vec::new(),
                };
                let names = fields
                    .iter()
                    .filter_map(|f| Some(escape_keyword(f.name()?.text().as_ref())))
                    .filter(|n| cx.module_names.contains(n))
                    .collect();
                let package = cx.shared.package.clone();
                let class =
                    crate::frontend::hide(names, package, || lower_struct(cx, s, adts[i], impls));
                members.push(Member::Class(class));
            }
            ast::Item::Enum(e) => {
                let impls = claim_impls(cx, items, adts[i], &mut claimed);
                let variants = e.variant_list().into_iter().flat_map(|l| l.variants());
                let names = variants
                    .filter_map(|v| Some(escape_keyword(v.name()?.text().as_ref())))
                    .collect();
                let package = cx.shared.package.clone();
                let class =
                    crate::frontend::hide(names, package, || lower_enum(cx, e, adts[i], impls));
                members.push(Member::Class(class));
            }
            ast::Item::Impl(imp) => {
                // An impl of a type from another module goes into that type's class.
                let adt = impl_self_adt(cx, imp);
                // `impl Debug for dyn Shape` is a default method of the `Shape` interface.
                if adt.is_some() || dyn_fmt_impl(cx, imp).is_some() {
                    continue;
                }
                let def = cx.sema.to_impl_def(imp);
                if def.is_some_and(|d| super::open::is_forwarding(cx, d)) {
                    continue;
                }
                let Some(class) = lower_foreign_impl(cx, imp) else {
                    continue;
                };
                if let Some(d) = def
                    && let Some(tr) = d.trait_(cx.db)
                {
                    let methods = class.members.iter().filter_map(|m| match m {
                        Member::Method(m) => Some(m.clone()),
                        _ => None,
                    });
                    let foreign = super::open::ForeignImpl {
                        imp: d,
                        methods: methods.collect(),
                    };
                    match open.iter_mut().find(|(t, ..)| *t == tr) {
                        Some((_, _, impls)) => impls.push(foreign),
                        None => open.push((tr, class_name_of(&class.header), vec![foreign])),
                    }
                }
                match impl_classes
                    .iter()
                    .find(|(n, _)| *n == class_name_of(&class.header))
                {
                    Some((_, idx)) => {
                        let Member::Class(existing) = &mut members[*idx] else {
                            continue;
                        };
                        existing.members.extend(class.members);
                        existing.close_line = existing.close_line.max(class.close_line);
                    }
                    None => {
                        impl_classes.push((class_name_of(&class.header), members.len()));
                        members.push(Member::Class(class));
                    }
                }
            }
            ast::Item::Trait(t) => {
                if let Some(m) = lower_trait(cx, t) {
                    members.push(m);
                }
            }
            ast::Item::Module(m) if m.item_list().is_some() => {
                members.push(lower_inline_module(cx, m));
            }
            ast::Item::Fn(f) => {
                let vis = if f.visibility().is_some() {
                    "public "
                } else {
                    ""
                };
                members.push(Member::Method(lower_fn(cx, f, &format!("{vis}static "))));
            }
            ast::Item::Const(c) => {
                if let Some(m) = lower_const(cx, c.name(), c.ty(), c.body(), c.syntax()) {
                    members.push(m);
                }
            }
            ast::Item::Static(s) => {
                if s.mut_token().is_some() {
                    cx.unsupported_help(
                        s.syntax(),
                        "static mut",
                        "use a `static` atomic or `Mutex`, or pass the value along",
                    );
                    continue;
                }
                if let Some(m) = lower_const(cx, s.name(), s.ty(), s.body(), s.syntax()) {
                    members.push(m);
                }
            }
            ast::Item::MacroCall(mc) if super::macros::macro_name(mc) == "thread_local" => {
                lower_thread_local(cx, mc, members);
            }
            ast::Item::Use(_) | ast::Item::ExternCrate(_) | ast::Item::MacroRules(_) => {}
            ast::Item::Module(_) => {}
            ast::Item::TypeAlias(_) => {}
            _ => {
                cx.unsupported(item.syntax(), "item kind");
            }
        }
    }
    for (tr, class, impls) in open {
        let Some(idx) = impl_classes
            .iter()
            .find(|(n, _)| *n == class)
            .map(|(_, i)| *i)
        else {
            continue;
        };
        let Some(Member::Class(c)) = members.get(idx) else {
            continue;
        };
        let line = c.close_line;
        if super::open::is_open(cx.db, tr) {
            let methods = super::open::dispatchers(cx, tr, &impls, line);
            if let Member::Class(c) = &mut members[idx] {
                c.members.extend(methods.into_iter().map(Member::Method));
            }
        }
    }
}

// Constants and functions declared inside functions all become members of one class: a second `N`
// is `N_1`.
pub fn local_names(
    sema: &ra_ap_hir::Semantics<'_, ra_ap_ide_db::RootDatabase>,
    file: &SyntaxNode,
) -> std::collections::HashMap<ModuleDef, String> {
    let items = || file.descendants().filter_map(ast::Item::cast);
    let name_of = |i: &ast::Item| match i {
        ast::Item::Const(c) => c.name(),
        ast::Item::Static(s) => s.name(),
        ast::Item::Fn(f) => f.name(),
        _ => None,
    };
    let is_local = |i: &ast::Item| {
        i.syntax()
            .parent()
            .is_some_and(|p| ast::StmtList::can_cast(p.kind()))
    };
    let is_fn = |i: &ast::Item| matches!(i, ast::Item::Fn(_));
    let mut taken: std::collections::HashSet<(bool, String)> = items()
        .filter(|i| !is_local(i))
        .filter_map(|i| Some((is_fn(&i), name_of(&i)?.text().to_string())))
        .collect();
    let mut names = std::collections::HashMap::new();
    for i in items().filter(is_local) {
        let def = match &i {
            ast::Item::Const(c) => sema.to_def(c).map(ModuleDef::Const),
            ast::Item::Static(s) => sema.to_def(s).map(ModuleDef::Static),
            ast::Item::Fn(f) => sema.to_def(f).map(ModuleDef::Function),
            _ => None,
        };
        let (Some(def), Some(name)) = (def, name_of(&i)) else {
            continue;
        };
        let name = name.text().to_string();
        let mut java = name.clone();
        let mut n = 0;
        while !taken.insert((is_fn(&i), java.clone())) {
            n += 1;
            java = format!("{name}_{n}");
        }
        if n > 0 {
            names.insert(def, java);
        }
    }
    names
}

// A Rust method name as a Java method: keywords get `_`, and so do names Java reserves as final
// (`Enum.name()`/`ordinal()` on fieldless enums, which are Java enums; `Object.getClass()`/`wait()`).
pub fn method_java_name(cx: &Cx, func: ra_ap_hir::Function) -> String {
    let name = func.name(cx.db).as_str().to_string();
    if matches!(name.as_str(), "from" | "try_from")
        && let Some(ra_ap_hir::AssocItemContainer::Impl(imp)) =
            func.as_assoc_item(cx.db).map(|a| a.container(cx.db))
        && let Some(tr) = imp.trait_ref(cx.db)
        && matches!(tr.trait_().name(cx.db).as_str(), "From" | "TryFrom")
        && let Some(src) = tr.get_type_argument(1)
    {
        let target = cx.convert(&imp.self_ty(cx.db));
        let src = super::conversions::source_ty(cx, &src);
        return super::conversions::name(cx, &name, &target, &src);
    }
    const ENUM_FINAL: &[&str] = &[
        "name",
        "ordinal",
        "compareTo",
        "getDeclaringClass",
        "describeConstable",
        "values",
        "valueOf",
    ];
    const OBJECT_FINAL: &[&str] = &["getClass", "wait", "notify", "notifyAll"];
    let on_java_enum = func
        .as_assoc_item(cx.db)
        .and_then(|a| match a.container(cx.db) {
            ra_ap_hir::AssocItemContainer::Impl(i) => i.self_ty(cx.db).as_adt(),
            _ => None,
        })
        .is_some_and(|adt| matches!(adt, Adt::Enum(e) if enum_is_plain(cx, e)));
    if (on_java_enum && ENUM_FINAL.contains(&name.as_str()))
        || OBJECT_FINAL.contains(&name.as_str())
    {
        return format!("{name}_");
    }
    // Two impls for std types may need the same Java signature.
    if let Some(ra_ap_hir::AssocItemContainer::Impl(imp)) =
        func.as_assoc_item(cx.db).map(|a| a.container(cx.db))
    {
        let suffix = super::open::clash_suffix(cx, imp, func.self_param(cx.db).is_some());
        if !suffix.is_empty() {
            return format!("{name}{suffix}");
        }
    }
    match cx.local_names.get(&ModuleDef::Function(func)) {
        Some(n) => n.clone(),
        None => escape_keyword(&name),
    }
}

fn class_name_of(header: &str) -> String {
    header.rsplit(' ').next().unwrap_or(header).to_string()
}

fn adt_of_item(cx: &Cx, item: &ast::Item) -> Option<Adt> {
    match item {
        ast::Item::Struct(s) => cx.sema.to_struct_def(s).map(Adt::Struct),
        ast::Item::Enum(e) => cx.sema.to_enum_def(e).map(Adt::Enum),
        _ => None,
    }
}

// The local ADT an impl block extends; std types count as foreign.
pub(crate) fn impl_self_adt(cx: &Cx, imp: &ast::Impl) -> Option<Adt> {
    let def = cx.sema.to_impl_def(imp)?;
    let adt = def.self_ty(cx.db).strip_references().as_adt()?;
    adt.module(cx.db)
        .krate(cx.db)
        .origin(cx.db)
        .is_local()
        .then_some(adt)
}

// The impls of `adt` written in other modules (or inside functions): Java wants them in its class.
fn guest_impls(cx: &Cx, adt: Option<Adt>, home: &[&ast::Impl]) -> Vec<ast::Impl> {
    let Some(adt) = adt else { return Vec::new() };
    crate::frontend::package_impls(cx.db)
        .into_iter()
        .filter(|i| i.self_ty(cx.db).strip_references().as_adt() == Some(adt))
        .filter(|i| !cx.forwarders.contains(i))
        .filter_map(|i| Some(cx.sema.source(i)?.value))
        .filter(|i| !home.iter().any(|h| h.syntax() == i.syntax()))
        .collect()
}

fn source_root(cx: &Cx, node: &SyntaxNode) -> SyntaxNode {
    cx.sema
        .ancestors_with_macros(node.clone())
        .last()
        .unwrap_or_else(|| node.clone())
}

// The other files with impls of a type `file` defines.
pub(crate) fn guest_files(
    cx: &Cx,
    file: ra_ap_ide_db::base_db::EditionedFileId,
) -> Vec<SyntaxNode> {
    let mut out: Vec<SyntaxNode> = Vec::new();
    for imp in crate::frontend::package_impls(cx.db) {
        let Some(adt) = imp.self_ty(cx.db).strip_references().as_adt() else {
            continue;
        };
        let home = match adt {
            Adt::Struct(s) => cx.sema.source(s).map(|s| s.file_id),
            Adt::Enum(e) => cx.sema.source(e).map(|s| s.file_id),
            Adt::Union(_) => None,
        };
        if home.is_none_or(|h| h.original_file(cx.db) != file) {
            continue;
        }
        let Some(src) = cx.sema.source(imp) else {
            continue;
        };
        if src.file_id.original_file(cx.db) != file {
            let root = source_root(cx, src.value.syntax());
            if !out.contains(&root) {
                out.push(root);
            }
        }
    }
    out
}

// The syntax trees of every source file of the crate.
pub(crate) fn crate_files(cx: &Cx) -> Vec<SyntaxNode> {
    let mut out: Vec<SyntaxNode> = Vec::new();
    for module in crate::frontend::package_modules(cx.db) {
        let src = module.definition_source(cx.db);
        if matches!(src.value, ra_ap_hir::ModuleSource::SourceFile(_)) {
            out.push(
                cx.sema
                    .parse(src.file_id.original_file(cx.db))
                    .syntax()
                    .clone(),
            );
        }
    }
    out
}

// Lowers `guests` onto the type's closing line.
fn lower_guest_impls(
    cx: &mut Cx,
    guests: &[ast::Impl],
    target: &Target,
    line: u32,
) -> (Vec<Member>, Vec<String>) {
    let refs: Vec<&ast::Impl> = guests.iter().collect();
    let saved = cx.fixed_line.replace(line);
    let out = lower_impls(cx, &refs, target);
    cx.fixed_line = saved;
    out
}

fn claim_impls<'a>(
    cx: &mut Cx,
    items: &'a [ast::Item],
    adt: Option<Adt>,
    claimed: &mut [bool],
) -> Vec<&'a ast::Impl> {
    let Some(adt) = adt else { return Vec::new() };
    let mut out = Vec::new();
    for (j, item) in items.iter().enumerate() {
        if claimed[j] {
            continue;
        }
        if let ast::Item::Impl(imp) = item
            && impl_self_adt(cx, imp) == Some(adt)
        {
            claimed[j] = true;
            out.push(imp);
        }
    }
    super::twins::drop_forwarders(cx, out)
}

// --- structs -----------------------------------------------------------------------------

fn lower_struct(cx: &mut Cx, s: &ast::Struct, adt: Option<Adt>, impls: Vec<&ast::Impl>) -> Class {
    let name = escape_keyword(&s.name().map(|n| n.text().to_string()).unwrap_or_default());
    let line = cx.line(s.syntax());
    let vis = if s.visibility().is_some() {
        "public "
    } else {
        ""
    };
    let kind = adt
        .and_then(|a| a.as_struct())
        .map(|st| st.kind(cx.db))
        .unwrap_or(StructKind::Record);
    let mut fields = field_list_info(cx, s.field_list());
    if let Some(st) = adt.and_then(|a| a.as_struct()) {
        for (name, ty) in super::lengths::carried_fields(cx, st, s) {
            fields.push(FieldInfo {
                line,
                name,
                ty,
                vis: String::new(),
                plain_enum: false,
                shallow_clone: true,
                ast: None,
                hidden: true,
            });
        }
    }
    let close_line = impls
        .iter()
        .map(|i| cx.end_line(i.syntax()))
        .max()
        .unwrap_or(0)
        .max(cx.end_line(s.syntax()));
    let mut generic_decls = generic_param_decls(cx, s.generic_param_list(), s.where_clause());
    impl_bounds(cx, adt, &impls, &mut generic_decls);
    let generics = wrap_generics(&generic_decls);
    let derives = derives_of(s);
    // Simple mode: a struct nothing changes in place is a record.
    let record = adt
        .and_then(|a| a.as_struct())
        .is_some_and(|st| is_record(cx, st, s));
    let mut members: Vec<Member> = if record {
        Vec::new()
    } else {
        fields
            .iter()
            .map(|f| Member::Field {
                line: f.line,
                text: format!("{}{} {};", f.vis, field_java(&f.ty), f.name),
            })
            .collect()
    };
    let mut implements = Vec::new();
    let target = Target {
        java: adt_java_name_opt(cx, adt, &name),
        interface: false,
        generics: generic_decls.clone(),
    };
    if !impls.is_empty() {
        let (impl_members, traits) = lower_impls(cx, &impls, &target);
        members.extend(impl_members);
        implements.extend(traits);
    }
    let guests = guest_impls(cx, adt, &impls);
    if !guests.is_empty() {
        let (impl_members, traits) = lower_guest_impls(cx, &guests, &target, close_line);
        members.extend(impl_members);
        implements.extend(traits);
    }
    if record {
        // Java wants a record's accessor public.
        for m in &mut members {
            if let Member::Method(m) = m
                && fields
                    .iter()
                    .any(|f| m.header.ends_with(&format!(" {}()", f.name)))
                && !m.header.starts_with("public ")
            {
                m.header.insert_str(0, "public ");
            }
        }
    }
    if derives.iter().any(|d| d == "PartialOrd" || d == "Ord") {
        implements.push(format!("Comparable<{name}>"));
    }
    let mut trailer = Vec::new();
    if kind == StructKind::Unit {
        trailer.push(format!("{vis}static final {name} INSTANCE = new {name}();"));
        trailer.push(format!("private {name}() {{}}"));
    } else if !record {
        trailer.push(canonical_ctor(&name, &fields));
    }
    trailer.extend(derive_methods(
        cx,
        s.syntax(),
        &name,
        &generic_decls,
        kind,
        &fields,
        &derives,
        !record,
        &name,
    ));
    if record && derives.iter().any(|d| d == "Default") {
        trailer.push(default_method(cx, &name, &generic_decls, kind, &fields));
    }
    let impl_clause = if implements.is_empty() {
        String::new()
    } else {
        format!(" implements {}", implements.join(", "))
    };
    let header = if record {
        let components: Vec<String> = fields
            .iter()
            .map(|f| format!("{} {}", field_java(&f.ty), f.name))
            .collect();
        format!(
            "{vis}record {name}{generics}({}){impl_clause}",
            components.join(", ")
        )
    } else {
        format!("{vis}static final class {name}{generics}{impl_clause}")
    };
    Class {
        line,
        header,
        members,
        close_line,
        trailer,
    }
}

fn is_record(cx: &mut Cx, st: ra_ap_hir::Struct, s: &ast::Struct) -> bool {
    crate::mode::simple()
        && st.kind(cx.db) != StructKind::Unit
        && !st.fields(cx.db).is_empty()
        // `Cell`/`RefCell`/`Mutex`/atomic fields are written through `&self`, as plain field
        // assignments.
        && !s
            .syntax()
            .descendants()
            .filter_map(|n| {
                ast::RecordField::cast(n.clone())
                    .and_then(|f| f.ty())
                    .or_else(|| ast::TupleField::cast(n).and_then(|f| f.ty()))
            })
            .any(|t| interior_mut_text(&t.syntax().text().to_string()))
        && super::values::record_ok(cx, st)
        && !shadows_accessor(cx, st)
}

// `fn x(&self)` that isn't just `self.x`: a record's own `x()` must return the field.
fn shadows_accessor(cx: &Cx, st: ra_ap_hir::Struct) -> bool {
    let fields = st.fields(cx.db);
    crate::frontend::package_impls(cx.db)
        .into_iter()
        .filter(|i| i.self_ty(cx.db).as_adt() == Some(Adt::Struct(st)))
        .flat_map(|i| i.items(cx.db))
        .any(|item| {
            let ra_ap_hir::AssocItem::Function(f) = item else {
                return false;
            };
            let Some(field) = fields.iter().find(|x| x.name(cx.db) == f.name(cx.db)) else {
                return false;
            };
            if f.self_param(cx.db).is_none() || f.assoc_fn_params(cx.db).len() != 1 {
                return false;
            }
            let (own, read) = (cx.field_ty(*field), cx.ret_ty_of(f));
            let body = cx.sema.source(f).and_then(|s| s.value.body());
            let body: String = body.map_or(String::new(), |b| b.syntax().text().to_string());
            let body = body
                .trim_matches(['{', '}', ' ', '\n'])
                .trim_start_matches('&');
            let name = field.name(cx.db);
            let rest = body
                .strip_prefix("self.")
                .and_then(|b| b.strip_prefix(name.as_str()));
            let plain = matches!(
                rest,
                Some("" | ".clone()" | ".as_str()" | ".as_slice()" | ".as_ref()")
            );
            own.strip_refs().java() != read.strip_refs().java() || !plain
        })
}

// A record's components are private fields: another file reads them through the accessors.
pub(super) fn foreign_record(cx: &mut Cx, st: ra_ap_hir::Struct) -> bool {
    crate::mode::simple()
        && st.module(cx.db).krate(cx.db).origin(cx.db).is_local()
        && st.module(cx.db).nearest_non_block_module(cx.db)
            != cx.module.nearest_non_block_module(cx.db)
        && cx
            .sema
            .source(st)
            .is_some_and(|src| is_record(cx, st, &src.value))
}

fn adt_java_name_opt(cx: &Cx, adt: Option<Adt>, fallback: &str) -> String {
    adt.map(|a| adt_java_name(cx, a))
        .unwrap_or_else(|| fallback.to_string())
}

// An iterator kept in a field is pulled step by step (`self.chars.next()`), so it is a
// `ListIterator` over the materialized items rather than a one-shot `Stream`.
fn field_java(ty: &Ty) -> String {
    match ty {
        Ty::Iter(t) => format!("ListIterator<{}>", t.boxed()),
        t => t.java(),
    }
}

fn canonical_ctor(name: &str, fields: &[FieldInfo]) -> String {
    let params: Vec<String> = fields
        .iter()
        .map(|f| format!("{} {}", field_java(&f.ty), f.name))
        .collect();
    let body: Vec<String> = fields
        .iter()
        .map(|f| format!("this.{0} = {0};", f.name))
        .collect();
    format!(
        "public {name}({}) {{ {} }}",
        params.join(", "),
        body.join(" ")
    )
}

fn visible_fields(fields: &[FieldInfo]) -> Vec<FieldInfo> {
    fields.iter().filter(|f| !f.hidden).cloned().collect()
}

// Java enum constants have no callable `clone()`; copying the reference is already a clone.
fn ty_is_plain_enum(cx: &Cx, t: &ast::Type) -> bool {
    let Some(ty) = cx.sema.resolve_type(t) else {
        return false;
    };
    let Some(Adt::Enum(e)) = ty.as_adt() else {
        return false;
    };
    e.variants(cx.db)
        .iter()
        .all(|v| v.kind(cx.db) == StructKind::Unit)
}

// Whether a clone of a value of this type may share the Java object instead of copying it.
// A data-enum variant is a Java record, so it is shareable once all its fields are.
fn clone_is_shallow(cx: &Cx, t: &ast::Type) -> bool {
    cx.sema
        .resolve_type(t)
        .is_some_and(|ty| shallow_clone_ty(cx, &ty, 0))
}

fn shallow_clone_ty(cx: &Cx, ty: &ra_ap_hir::Type<'_>, depth: usize) -> bool {
    if depth > 8 {
        return false;
    }
    if ty.is_unit() || ty.is_never() || ty.is_bool() || ty.is_char() || ty.is_str() {
        return true;
    }
    // Cloning a reference copies the reference, which the Java field already holds.
    if ty.is_reference() {
        return true;
    }
    if let Some(b) = ty.as_builtin() {
        let name = b.name();
        let name = name.as_str();
        return crate::ty::Int::from_name(name).is_some() || matches!(name, "f32" | "f64");
    }
    if ty.as_slice().is_some() || ty.as_array(cx.db).is_some() {
        return false;
    }
    if ty.is_tuple() {
        return ty
            .tuple_fields(cx.db)
            .iter()
            .all(|t| shallow_clone_ty(cx, t, depth + 1));
    }
    if ty.as_type_param(cx.db).is_some() {
        return false;
    }
    let Some(adt) = ty.as_adt() else {
        return false;
    };
    if !adt.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
        return match adt.name(cx.db).as_str() {
            "String" => true,
            // Cloning these shares the pointee in Rust too.
            "Rc" | "Arc" => true,
            "Option" | "Result" => ty
                .type_arguments()
                .all(|t| shallow_clone_ty(cx, &t, depth + 1)),
            _ => false,
        };
    }
    let Adt::Enum(e) = adt else {
        return false;
    };
    e.variants(cx.db).iter().all(|v| {
        v.fields(cx.db)
            .iter()
            .all(|f| shallow_clone_ty(cx, &f.ty(cx.db), depth + 1))
    })
}

fn field_ty(cx: &Cx, t: &ast::Type) -> Ty {
    match super::std_map::ptr::array_cell_field(cx, t) {
        Some(inner) => Ty::CellArray(Box::new(inner)),
        None => super::slots::declared(cx, &cx.type_ref(t)),
    }
}

fn field_list_info(cx: &mut Cx, list: Option<ast::FieldList>) -> Vec<FieldInfo> {
    let mut out = Vec::new();
    match list {
        Some(ast::FieldList::RecordFieldList(rfl)) => {
            for f in rfl.fields() {
                let name =
                    escape_keyword(&f.name().map(|n| n.text().to_string()).unwrap_or_default());
                let ty = f
                    .ty()
                    .map(|t| field_ty(cx, &t))
                    .unwrap_or(Ty::Other("?".into()));
                let vis = if f.visibility().is_some() {
                    "public ".to_string()
                } else {
                    String::new()
                };
                let plain_enum = f.ty().is_some_and(|t| ty_is_plain_enum(cx, &t));
                let shallow_clone = f.ty().is_some_and(|t| clone_is_shallow(cx, &t));
                out.push(FieldInfo {
                    line: cx.line(f.syntax()),
                    name,
                    ty,
                    vis,
                    plain_enum,
                    shallow_clone,
                    ast: f.ty(),
                    hidden: false,
                });
            }
        }
        Some(ast::FieldList::TupleFieldList(tfl)) => {
            for (i, f) in tfl.fields().enumerate() {
                let ty = f
                    .ty()
                    .map(|t| field_ty(cx, &t))
                    .unwrap_or(Ty::Other("?".into()));
                let vis = if f.visibility().is_some() {
                    "public ".to_string()
                } else {
                    String::new()
                };
                let plain_enum = f.ty().is_some_and(|t| ty_is_plain_enum(cx, &t));
                let shallow_clone = f.ty().is_some_and(|t| clone_is_shallow(cx, &t));
                out.push(FieldInfo {
                    line: cx.line(f.syntax()),
                    name: format!("_{i}"),
                    ty,
                    vis,
                    plain_enum,
                    shallow_clone,
                    ast: f.ty(),
                    hidden: false,
                });
            }
        }
        None => {}
    }
    out
}

// --- enums -------------------------------------------------------------------------------

fn lower_enum(cx: &mut Cx, e: &ast::Enum, adt: Option<Adt>, impls: Vec<&ast::Impl>) -> Class {
    let name = escape_keyword(&e.name().map(|n| n.text().to_string()).unwrap_or_default());
    let line = cx.line(e.syntax());
    let vis = if e.visibility().is_some() {
        "public "
    } else {
        ""
    };
    let eh = adt.and_then(|a| a.as_enum());
    let plain = eh.is_some_and(|en| enum_is_plain(cx, en));
    let close_line = impls
        .iter()
        .map(|i| cx.end_line(i.syntax()))
        .max()
        .unwrap_or(0)
        .max(cx.end_line(e.syntax()));
    let mut generic_decls = generic_param_decls(cx, e.generic_param_list(), e.where_clause());
    impl_bounds(cx, adt, &impls, &mut generic_decls);
    let generics = wrap_generics(&generic_decls);
    let derives = derives_of(e);
    let target = Target {
        java: name.clone(),
        interface: !plain,
        generics: generic_decls.clone(),
    };
    let (mut impl_members, mut implements) = if impls.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        lower_impls(cx, &impls, &target)
    };
    let guests = guest_impls(cx, adt, &impls);
    if !guests.is_empty() {
        let (members, traits) = lower_guest_impls(cx, &guests, &target, close_line);
        impl_members.extend(members);
        implements.extend(traits);
    }
    let has_impl = |cx: &Cx, tr: &str| {
        impls
            .iter()
            .copied()
            .chain(&guests)
            .any(|imp| std_trait_name(cx, imp).as_deref() == Some(tr))
    };
    let mut members = Vec::new();
    let mut trailer = Vec::new();
    if let Some(d) = default_variant(e) {
        let value = if plain {
            d
        } else {
            format!(
                "new {d}{}()",
                if generic_decls.is_empty() { "" } else { "<>" }
            )
        };
        let args = generic_arg_names(&generics);
        let ty = if args.is_empty() {
            name.clone()
        } else {
            format!("{name}<{}>", args.join(", "))
        };
        trailer.push(format!(
            "static {generics}{ty} default_() {{ return {value}; }}"
        ));
    }
    let header;
    if plain {
        let Some(en) = eh else {
            return empty_class(line, close_line, &name);
        };
        if derives.iter().any(|d| d == "Ord" || d == "PartialOrd")
            && !en
                .variants(cx.db)
                .iter()
                .map(|v| v.eval(cx.db).ok())
                .is_sorted_by(|a, b| a.is_some() && a <= b)
        {
            // Java compares constants by position.
            cx.error(
                e.syntax(),
                "derive(Ord) on an enum whose discriminants aren't ascending",
            );
        }
        let variants: Vec<(String, i128, u32)> = en
            .variants(cx.db)
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let vname = escape_keyword(v.name(cx.db).as_str());
                let value = v.eval(cx.db).unwrap_or(i as i128);
                let vline = v
                    .source(cx.db)
                    .map(|src| cx.line(src.value.syntax()))
                    .unwrap_or(line);
                (vname, value, vline)
            })
            .collect();
        for (i, (vname, value, vline)) in variants.iter().enumerate() {
            let sep = if i + 1 == variants.len() { ";" } else { "," };
            members.push(Member::Raw {
                line: *vline,
                text: format!("{vname}({value}){sep}"),
            });
        }
        members.extend(impl_members);
        // A Java enum's own `toString()` is the constant name, which is Rust's Debug text.
        if derives.iter().any(|d| d == "Debug") && !cx.debug_to_string.contains(&name) {
            trailer.push("public String debug() { return name(); }".to_string());
        }
        trailer.push("public final int value;".to_string());
        trailer.push(format!("{name}(int value) {{ this.value = value; }}"));
        header = format!("{vis}enum {name}{}", impl_clause(&implements));
    } else {
        let has_debug = derives.iter().any(|d| d == "Debug");
        let has_ord = derives.iter().any(|d| d == "PartialOrd" || d == "Ord");
        let has_display = has_impl(cx, "Display");
        // An interface can't override Object's methods, so each record forwards to its default.
        let mut forwards = Vec::new();
        if has_impl(cx, "PartialEq") {
            forwards.push("public boolean equals(Object o) { return eq(o); }");
        }
        if has_impl(cx, "Hash") {
            forwards.push("public int hashCode() { return hash(); }");
        }
        if has_debug && !cx.debug_to_string.contains(&name) {
            trailer.push("String debug();".to_string());
        }
        if derives.iter().any(|d| d == "Clone") {
            let copiers = super::copies::clone_params(cx, e.syntax());
            trailer.push(format!("{name} clone({});", copiers.join(", ")));
        }
        if has_ord {
            // Java's Comparable needs a method each record can inherit.
            trailer.push("int variantIndex();".to_string());
        }
        members.extend(impl_members);
        if let Some(en) = eh {
            for (i, v) in en.variants(cx.db).iter().enumerate() {
                let mut record = lower_variant_record(
                    cx,
                    v,
                    &name,
                    &generics,
                    &generic_decls,
                    &derives,
                    line,
                    i,
                    has_display,
                    has_ord,
                );
                record
                    .trailer
                    .extend(forwards.iter().map(|f| f.to_string()));
                members.push(Member::Class(record));
            }
        }
        if has_ord {
            let args = generic_arg_names(&generics);
            let iface = if args.is_empty() {
                name.clone()
            } else {
                format!("{name}<{}>", args.join(", "))
            };
            implements.push(format!("Comparable<{iface}>"));
        }
        header = format!(
            "{vis}sealed interface {name}{generics}{}",
            implements_clause(&implements, true)
        );
    }
    Class {
        line,
        header,
        members,
        close_line,
        trailer,
    }
}

fn empty_class(line: u32, close_line: u32, name: &str) -> Class {
    Class {
        line,
        header: format!("static final class {name}"),
        members: Vec::new(),
        close_line,
        trailer: Vec::new(),
    }
}

fn impl_clause(implements: &[String]) -> String {
    if implements.is_empty() {
        String::new()
    } else {
        format!(" implements {}", implements.join(", "))
    }
}

fn implements_clause(implements: &[String], is_interface: bool) -> String {
    if implements.is_empty() {
        String::new()
    } else if is_interface {
        format!(" extends {}", implements.join(", "))
    } else {
        impl_clause(implements)
    }
}

fn lower_variant_record(
    cx: &mut Cx,
    v: &ra_ap_hir::EnumVariant,
    enum_name: &str,
    enum_generics: &str,
    generic_decls: &[String],
    derives: &[String],
    fallback_line: u32,
    index: usize,
    has_display: bool,
    has_ord: bool,
) -> Class {
    let vname = escape_keyword(v.name(cx.db).as_str());
    let vline = v
        .source(cx.db)
        .map(|s| cx.line(s.value.syntax()))
        .unwrap_or(fallback_line);
    let close_line = v
        .source(cx.db)
        .map(|s| cx.end_line(s.value.syntax()))
        .unwrap_or(vline);
    let kind = v.kind(cx.db);
    let mut fields: Vec<FieldInfo> = match v.source(cx.db) {
        Some(src) => field_list_info(cx, src.value.field_list()),
        None => Vec::new(),
    };
    let names = java_field_names(cx, &v.fields(cx.db));
    for (f, name) in fields.iter_mut().zip(names) {
        f.name = name;
    }
    let generics = enum_generics.to_string();
    let type_args = generic_arg_names(enum_generics);
    let components: Vec<String> = fields
        .iter()
        .map(|f| format!("{} {}", f.ty.java(), f.name))
        .collect();
    let impl_iface = if type_args.is_empty() {
        enum_name.to_string()
    } else {
        format!("{enum_name}<{}>", type_args.join(", "))
    };
    let node = v.source(cx.db).map(|src| src.value.syntax().clone());
    // Compare by variant index, then by fields: derived Ord/PartialOrd on a data enum.
    let derives_record: Vec<String> = derives
        .iter()
        .filter(|d| *d != "Ord" && *d != "PartialOrd")
        .cloned()
        .collect();
    let mut trailer = match &node {
        Some(node) => derive_methods(
            cx,
            node,
            &vname,
            generic_decls,
            kind,
            &fields,
            &derives_record,
            false,
            enum_name,
        ),
        None => Vec::new(),
    };
    if has_display {
        trailer.push("public String toString() { return display(); }".to_string());
    }
    if has_ord {
        trailer.push(format!("public int variantIndex() {{ return {index}; }}"));
        let mut body = format!(
            "int c = Integer.compare({index}, other.variantIndex()); if (c != 0) return c; "
        );
        if !fields.is_empty() {
            body.push_str(&format!("{vname} o = ({vname}) other; "));
            let mut direct = false;
            for (i, f) in fields.iter().enumerate() {
                match compare_field(
                    &f.ty,
                    &format!("this.{}", f.name),
                    &format!("o.{}", f.name),
                    i,
                    i + 1 == fields.len(),
                ) {
                    Some((code, tail)) => {
                        direct = tail;
                        body.push_str(&code);
                    }
                    None => {
                        if let Some(node) = &node {
                            cx.error(
                                node,
                                &format!(
                                    "derive(Ord/PartialOrd): cannot compare field `{}`",
                                    f.name
                                ),
                            );
                        }
                    }
                }
            }
            if !direct {
                body.push_str("return 0;");
            }
        } else {
            body.push_str("return 0;");
        }
        trailer.push(format!(
            "public int compareTo({impl_iface} other) {{ {body} }}"
        ));
    }
    Class {
        line: vline,
        header: format!(
            "record {vname}{generics}({}) implements {impl_iface}",
            components.join(", ")
        ),
        members: Vec::new(),
        close_line,
        trailer,
    }
}

fn generic_arg_names(generics: &str) -> Vec<String> {
    let g = generics.trim();
    let inner = g
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or("");
    inner
        .split(',')
        .map(|p| {
            p.trim()
                .split(" extends ")
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

// --- modules -----------------------------------------------------------------------------

fn lower_inline_module(cx: &mut Cx, m: &ast::Module) -> Member {
    let name = match cx.sema.to_def(m) {
        Some(module) => crate::frontend::module_class_name(cx.db, module),
        None => pascal_case(&m.name().map(|n| n.text().to_string()).unwrap_or_default()),
    };
    let vis = if m.visibility().is_some() {
        "public "
    } else {
        ""
    };
    let mut members = Vec::new();
    if let Some(list) = m.item_list() {
        let items: Vec<ast::Item> = list.items().collect();
        lower_items(cx, &items, &mut members);
    }
    Member::Class(Class {
        line: cx.line(m.syntax()),
        header: format!("{vis}static final class {name}"),
        members,
        close_line: cx.end_line(m.syntax()),
        trailer: Vec::new(),
    })
}

// --- traits ------------------------------------------------------------------------------

fn lower_trait(cx: &mut Cx, t: &ast::Trait) -> Option<Member> {
    // `trait Ext: Iterator` is only its static methods over a `Stream`.
    if cx
        .sema
        .to_def(t)
        .is_some_and(|tr| super::iter_params::is_iter_trait(cx.db, tr))
    {
        return None;
    }
    let name = escape_keyword(&t.name()?.text().to_string());
    let vis = if t.visibility().is_some() {
        "public "
    } else {
        ""
    };
    let mut decls = generic_param_decls(cx, t.generic_param_list(), t.where_clause());
    // Associated types are extra type parameters: `trait Shape { type Out; }` -> `Shape<Out>`.
    if let Some(tr) = cx.sema.to_def(t) {
        for item in tr.items(cx.db) {
            if let ra_ap_hir::AssocItem::TypeAlias(a) = item {
                let name = escape_keyword(a.name(cx.db).as_str());
                decls.push(assoc_decl(cx, a, &name));
            }
        }
    }
    let self_typed = cx
        .sema
        .to_def(t)
        .is_some_and(|tr| super::open::self_typed(cx.db, tr));
    if self_typed {
        decls.insert(0, "Self".into());
    }
    let generics = if decls.is_empty() {
        String::new()
    } else {
        format!("<{}>", decls.join(", "))
    };
    let mut supers = Vec::new();
    if let Some(bounds) = t.type_bound_list() {
        for b in bounds.bounds() {
            supers.extend(supertrait_java(cx, &b));
        }
    }
    let extends = if supers.is_empty() {
        String::new()
    } else {
        format!(" extends {}", supers.join(", "))
    };
    let saved_self = std::mem::replace(&mut cx.self_ty_java, name.clone());
    let mut members = Vec::new();
    if let Some(list) = t.assoc_item_list() {
        for item in list.assoc_items() {
            match item {
                ast::AssocItem::Fn(f) => {
                    // Java interfaces cannot declare abstract static methods; concrete types get
                    // the impl's static method instead.
                    if f.param_list().and_then(|p| p.self_param()).is_none() {
                        continue;
                    }
                    let modifiers = if f.body().is_some() { "default " } else { "" };
                    members.push(Member::Method(lower_fn(cx, &f, modifiers)));
                }
                ast::AssocItem::Const(c) => {
                    if let Some(m) = lower_const(cx, c.name(), c.ty(), c.body(), c.syntax()) {
                        members.push(m);
                    }
                    members.extend(const_accessor(cx, &c, &name, true));
                }
                _ => {}
            }
        }
    }
    // `impl Debug for dyn Shape` / `impl Display for dyn Shape` in the same module.
    let this = cx.sema.to_def(t);
    let siblings: Vec<ast::Impl> = t
        .syntax()
        .parent()
        .map(|p| p.children().filter_map(ast::Impl::cast).collect())
        .unwrap_or_default();
    for imp in siblings {
        let Some((tr, fmt_trait)) = dyn_fmt_impl(cx, &imp) else {
            continue;
        };
        if Some(tr) != this {
            continue;
        }
        let header = if fmt_trait == "Debug" {
            "default String debug()"
        } else {
            "default String display()"
        };
        let target = Target {
            java: name.clone(),
            interface: true,
            generics: Vec::new(),
        };
        if let Some(m) = write_method(cx, &imp, &target, header) {
            members.push(Member::Method(m));
        }
    }
    // `trait State: Debug`: `{:?}` of a `dyn State` asks the implementer.
    let own_debug = members
        .iter()
        .any(|m| matches!(m, Member::Method(m) if m.header.ends_with(" debug()")));
    if has_debug_bound(t) && !own_debug && !this.is_some_and(|tr| super::open::is_open(cx.db, tr)) {
        members.push(Member::Raw {
            line: cx.line(t.syntax()),
            text: "String debug();".into(),
        });
    }
    cx.self_ty_java = saved_self;
    Some(Member::Class(Class {
        line: cx.line(t.syntax()),
        header: format!("{vis}interface {name}{generics}{extends}"),
        members,
        close_line: cx.end_line(t.syntax()),
        trailer: Vec::new(),
    }))
}

// `self` printed in a trait's default method: the interface when that declares `debug()`, else
// whatever class it is.
pub fn shown_self(cx: &Cx, node: &SyntaxNode, ty: Ty) -> Ty {
    if !matches!(ty.strip_refs(), Ty::Other(n) if n == "Self") {
        return ty;
    }
    let mut around = cx.sema.ancestors_with_macros(node.clone());
    let Some(t) = around.find_map(ast::Trait::cast) else {
        return ty;
    };
    let open = cx
        .sema
        .to_def(&t)
        .is_some_and(|t| super::open::is_open(cx.db, t));
    match t.name() {
        Some(name) if has_debug_bound(&t) && !open => Ty::Adt {
            name: name.text().to_string(),
            java: escape_keyword(name.text().as_ref()),
            args: vec![],
            written: false,
        },
        _ => Ty::Param("Self".into()),
    }
}

fn has_debug_bound(t: &ast::Trait) -> bool {
    let bounds = t.type_bound_list().into_iter().flat_map(|l| l.bounds());
    bounds.filter_map(|b| b.ty()).any(|t| {
        let text = t.syntax().text().to_string();
        text.rsplit("::").next() == Some("Debug")
    })
}

// --- impls -------------------------------------------------------------------------------

// `impl Debug|Display for dyn Trait` with a local trait: that trait and `"Debug"` / `"Display"`.
fn dyn_fmt_impl(cx: &Cx, imp: &ast::Impl) -> Option<(Trait, &'static str)> {
    let ast::Type::DynTraitType(d) = imp.self_ty()? else {
        return None;
    };
    let fmt_trait = match impl_trait(cx, imp)?.name(cx.db).as_str() {
        "Debug" => "Debug",
        "Display" => "Display",
        _ => return None,
    };
    let tr = d.type_bound_list()?.bounds().find_map(|b| {
        let ast::Type::PathType(p) = b.ty()? else {
            return None;
        };
        match cx.sema.resolve_path(&p.path()?)? {
            ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::Trait(tr)) => Some(tr),
            _ => None,
        }
    })?;
    tr.module(cx.db)
        .krate(cx.db)
        .origin(cx.db)
        .is_local()
        .then_some((tr, fmt_trait))
}

pub(crate) fn impl_trait(cx: &Cx, imp: &ast::Impl) -> Option<Trait> {
    cx.sema.to_impl_def(imp)?.trait_(cx.db)
}

// A trait's default `fn note() -> String` with no `self`: Java interfaces can't inherit statics,
// so each impl that doesn't override it gets a copy, with `Self` as the impl's type.
fn inherited_static_defaults(
    cx: &mut Cx,
    tr: ra_ap_hir::Trait,
    imp: &ast::Impl,
    list: &ast::AssocItemList,
    target: &Target,
) -> Vec<Member> {
    let self_ty = imp.self_ty().map(|t| cx.type_ref(&t));
    let own: std::collections::HashSet<String> = list
        .assoc_items()
        .filter_map(|i| match i {
            ast::AssocItem::Fn(f) => f.name().map(|n| n.text().to_string()),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for item in tr.items(cx.db) {
        let ra_ap_hir::AssocItem::Function(f) = item else {
            continue;
        };
        if f.self_param(cx.db).is_some() || own.contains(f.name(cx.db).as_str()) {
            continue;
        }
        let Some(src) = cx.sema.source(f) else {
            continue;
        };
        let fa = src.value;
        if fa.body().is_none() {
            continue;
        }
        let saved = std::mem::replace(&mut cx.self_ty_java, target.java.clone());
        let saved_static = cx.static_self.replace(target.java.clone());
        let saved_ty = std::mem::replace(&mut cx.self_ty, self_ty.clone());
        let m = lower_fn_sig(
            cx,
            &fa,
            "public static ",
            &target.generics,
            None,
            None,
            &Boxing::default(),
        );
        cx.static_self = saved_static;
        cx.self_ty_java = saved;
        cx.self_ty = saved_ty;
        out.push(Member::Method(m));
    }
    out
}

// `impl<A, B, F: Fn(A) -> B> Iterator for Map<I, F>`: nowhere to declare `B` in Java.
// `impl<U, V> Add<Length<V>> for Length<U>`: the method declares its operand's `V`.
fn operand_params(cx: &mut Cx, imp: &ast::Impl) -> Vec<String> {
    let binary = matches!(
        std_trait_name(cx, imp).as_deref(),
        Some("Add" | "Sub" | "Mul" | "Div" | "Rem" | "BitAnd" | "BitOr" | "BitXor" | "From")
    );
    if !binary {
        return Vec::new();
    }
    let undeclared: Vec<String> = undeclared_params(cx, imp)
        .into_iter()
        .map(|p| p.0)
        .collect();
    let mut decls = generic_param_decls(cx, imp.generic_param_list(), imp.where_clause());
    decls.retain(|d| undeclared.iter().any(|u| d.split(' ').next() == Some(u)));
    decls
}

fn undeclared_params(cx: &Cx, imp: &ast::Impl) -> Vec<(String, SyntaxNode)> {
    let list = imp.generic_param_list().into_iter();
    list.flat_map(|l| l.type_or_const_params())
        .filter_map(|p| match p {
            ast::TypeOrConstParam::Type(tp) => Some(tp),
            _ => None,
        })
        .filter(|tp| {
            let def = cx.sema.to_def(tp);
            def.is_some_and(|d| {
                super::iter_params::is_undeclared(cx.db, d)
                    && super::into_params::target(cx.sema, cx.module, d).is_none()
            })
        })
        .map(|tp| {
            let name = tp.name().map(|n| n.text().to_string());
            (name.unwrap_or_default(), tp.syntax().clone())
        })
        .collect()
}

fn report_undeclared(cx: &mut Cx, imp: &ast::Impl) {
    if !operand_params(cx, imp).is_empty() {
        return;
    }
    let items = imp.assoc_item_list().map(|l| l.syntax().text().to_string());
    let words: std::collections::HashSet<&str> = items
        .iter()
        .flat_map(|t| t.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .collect();
    for (name, node) in undeclared_params(cx, imp) {
        if words.contains(name.as_str()) {
            cx.unsupported(
                &node,
                &format!("impl type parameter `{name}` that the type itself does not have"),
            );
        }
    }
}

fn lower_impls(cx: &mut Cx, impls: &[&ast::Impl], target: &Target) -> (Vec<Member>, Vec<String>) {
    let mut members = Vec::new();
    let mut implements = Vec::new();
    // `impl Ord` wins over `impl PartialOrd` for the generated `compareTo`.
    let has_ord = impls
        .iter()
        .any(|imp| std_trait_name(cx, imp).as_deref() == Some("Ord"));
    for imp in impls {
        if super::conversions::is_repeat(cx, imp) {
            continue;
        }
        if super::conversions::clashes(cx, imp) {
            cx.unsupported(imp.syntax(), "two conversions from one Java type");
        }
        report_undeclared(cx, imp);
        let tr = impl_trait(cx, imp);
        let mut tname = String::new();
        if let Some(tr) = tr {
            let local = tr.module(cx.db).krate(cx.db).origin(cx.db).is_local();
            tname = tr.name(cx.db).as_str().to_string();
            if local {
                let name = trait_java_name(cx.db, cx.module, tr);
                let args = local_trait_args(cx, imp, tr);
                match super::traits::implemented_again(cx, imp, tr) {
                    None => implements.push(match args {
                        Some(args) => format!("{name}<{}>", args.join(", ")),
                        None => name,
                    }),
                    // Java allows one `Conv<..>` per class: the methods are only overloads.
                    Some(Ok(())) => {}
                    Some(Err(why)) => {
                        cx.unsupported(imp.syntax(), &why);
                    }
                }
            } else {
                match tname.as_str() {
                    // Java has no destructors: whatever `drop` prints would silently vanish.
                    "Drop" => {
                        cx.unsupported_help(
                            imp.syntax(),
                            "`impl Drop` (Java has no destructors)",
                            "call a method of your own where the value goes out of scope",
                        );
                        continue;
                    }
                    "Display" => {
                        let header = if target.interface {
                            "default String display()"
                        } else {
                            "public String toString()"
                        };
                        if let Some(m) = write_method(cx, imp, target, header) {
                            members.push(Member::Method(m));
                        }
                        continue;
                    }
                    "Debug" => {
                        let header = if target.interface {
                            "default String debug()"
                        } else {
                            "public String debug()"
                        };
                        if let Some(m) = write_method(cx, imp, target, header) {
                            members.push(Member::Method(m));
                        }
                        continue;
                    }
                    "PartialEq" | "Eq" | "Hash" => {
                        let m = match tname.as_str() {
                            "PartialEq" => equals_impl(cx, imp, target),
                            "Hash" => hash_code_impl(cx, imp, target),
                            _ => None,
                        };
                        if let Some(mut m) = m {
                            // Java forbids a default method that overrides Object's
                            // equals/hashCode: the variant records forward to these.
                            if target.interface {
                                m.header = m
                                    .header
                                    .replace("public boolean equals", "default boolean eq")
                                    .replace("public int hashCode", "default int hash");
                            }
                            members.push(Member::Method(m));
                        }
                        continue;
                    }
                    _ => {}
                }
            }
        }
        let Some(list) = imp.assoc_item_list() else {
            continue;
        };
        let index_mut = tname == "IndexMut";
        for item in list.assoc_items() {
            match item {
                ast::AssocItem::Fn(f) => {
                    let fname = f.name().map(|n| n.text().to_string()).unwrap_or_default();
                    let def = cx.sema.to_def(&f);
                    let cell = def.is_some_and(|d| super::slots::takes_cell(cx, d));
                    let by_ref = def.is_some_and(|d| super::slots::self_by_ref(cx, d));
                    let is_static = cell || f.param_list().and_then(|p| p.self_param()).is_none();
                    let vis = if f.visibility().is_some() {
                        "public "
                    } else {
                        ""
                    };
                    let trait_impl = tr.is_some();
                    let mut generics = operand_params(cx, imp);
                    if is_static {
                        generics.splice(0..0, target.generics.iter().cloned());
                    }
                    let modifiers = if is_static {
                        if trait_impl {
                            "public static ".to_string()
                        } else {
                            format!("{vis}static ")
                        }
                    } else if target.interface {
                        "default ".to_string()
                    } else if trait_impl {
                        "public ".to_string()
                    } else {
                        vis.to_string()
                    };
                    // Associated types in signatures (`Self::Item`, `Self::Err`) are not
                    // resolved by rust-analyzer's type conversion; spell them out here.
                    let ret_override = if tname == "Iterator" && fname == "next" {
                        traits::impl_assoc_type(cx, imp, "Item")
                            .map(|item| Ty::Option(Box::new(item)))
                    } else if matches!(tname.as_str(), "FromStr" | "TryFrom") {
                        let assoc = if tname == "FromStr" { "Err" } else { "Error" };
                        traits::impl_assoc_type(cx, imp, assoc).map(|err| {
                            Ty::Result(
                                Box::new(Ty::Adt {
                                    name: target.java.clone(),
                                    java: target.java.clone(),
                                    args: Vec::new(),
                                    written: false,
                                }),
                                Box::new(err),
                            )
                        })
                    } else {
                        None
                    };
                    // `index_mut` itself cannot be expressed (Java has no mutable element
                    // references); only the generated `index_mut_set` setter is needed.
                    if index_mut && fname == "index_mut" {
                        if let Some(setter) = index_mut_setter(cx, &f, target) {
                            members.push(Member::Method(setter));
                        }
                        continue;
                    }
                    let saved = std::mem::replace(&mut cx.self_ty_java, target.java.clone());
                    let boxing = match tr {
                        Some(tr) if tr.module(cx.db).krate(cx.db).origin(cx.db).is_local() => {
                            trait_boxing(cx, tr, &fname)
                        }
                        _ => Boxing::default(),
                    };
                    let self_ty = cx.sema.to_impl_def(imp).map(|i| i.self_ty(cx.db));
                    let self_param = self_ty
                        .filter(|_| cell)
                        .map(|t| (array_or_ref(&t, cx, by_ref), "self".to_string()));
                    let name = self_name(cell, by_ref, "this");
                    let saved_name = std::mem::replace(&mut cx.self_name, name.to_string());
                    let m = lower_fn_sig(
                        cx,
                        &f,
                        &modifiers,
                        &generics,
                        self_param,
                        ret_override,
                        &boxing,
                    );
                    cx.self_name = saved_name;
                    cx.self_ty_java = saved;
                    members.push(Member::Method(m));
                }
                ast::AssocItem::Const(c) => {
                    if let Some(m) = lower_const(cx, c.name(), c.ty(), c.body(), c.syntax()) {
                        members.push(m);
                    }
                    members.extend(const_accessor(cx, &c, &tname, false));
                }
                _ => {}
            }
        }
        if let Some(tr) = tr
            && tr.module(cx.db).krate(cx.db).origin(cx.db).is_local()
        {
            members.extend(inherited_static_defaults(cx, tr, imp, &list, target));
        }
        if tname == "Iterator"
            && let Some(item) = traits::impl_assoc_type(cx, imp, "Item")
        {
            members.push(Member::Method(stream_method(cx, imp, &item)));
        }
        if matches!(tname.as_str(), "Ord" | "PartialOrd") {
            let is_ord = tname == "Ord";
            if (is_ord || !has_ord)
                && let Some(m) = compare_to_method(cx, imp, target, is_ord)
            {
                if !implements.iter().any(|i| i.starts_with("Comparable")) {
                    implements.push(format!("Comparable<{}>", target.java));
                }
                members.push(Member::Method(m));
            }
        }
    }
    (members, implements)
}

fn std_trait_name(cx: &Cx, imp: &ast::Impl) -> Option<String> {
    let tr = impl_trait(cx, imp)?;
    (!tr.module(cx.db).krate(cx.db).origin(cx.db).is_local())
        .then(|| tr.name(cx.db).as_str().to_string())
}

fn find_impl_fn(imp: &ast::Impl, name: &str) -> Option<ast::Fn> {
    imp.assoc_item_list()?.assoc_items().find_map(|i| match i {
        ast::AssocItem::Fn(f) if f.name().is_some_and(|n| n.text() == name) => Some(f),
        _ => None,
    })
}

// Java type of the second parameter of `eq`/`cmp` (`&Self` included).
fn other_param_java(cx: &mut Cx, param: &ast::Param, target: &Target) -> String {
    match param.ty() {
        Some(t) if !t.syntax().text().to_string().contains("Self") => {
            let j = cx.type_ref(&t).strip_refs().java();
            if j == "Object" {
                target.java.clone()
            } else {
                j
            }
        }
        _ => target.java.clone(),
    }
}

// `impl PartialEq for S` -> `equals(Object)` that casts and runs the Rust `eq` body.
fn equals_impl(cx: &mut Cx, imp: &ast::Impl, target: &Target) -> Option<Method> {
    let f = find_impl_fn(imp, "eq")?;
    let params: Vec<ast::Param> = f.param_list()?.params().collect();
    let param = params.first()?;
    let ast::Pat::IdentPat(ip) = param.pat()? else {
        cx.unsupported(f.syntax(), "`eq` parameter that is not a plain identifier");
        return None;
    };
    if ip.pat().is_some() {
        cx.unsupported(f.syntax(), "`eq` parameter pattern");
        return None;
    }
    let rust_name = ip.name()?.text().to_string();
    let other_ty = other_param_java(cx, param, target);
    let line = cx.line(f.syntax());
    let close_line = cx.end_line(f.syntax());
    let saved_self = std::mem::replace(&mut cx.self_ty_java, target.java.clone());
    let saved = cx.save_method_state();
    cx.enter_method();
    super::lengths::read(cx, &f);
    let obj = cx.declare("o");
    let other = cx.declare(&rust_name);
    let mut prelude = vec![Stmt::new(
        line,
        StmtKind::If {
            cond: Expr::Unary(
                "!",
                Box::new(Expr::InstanceOf(
                    Box::new(Expr::name(obj.clone())),
                    format!("{other_ty} {other}"),
                )),
            ),
            then: crate::jir::Block {
                stmts: vec![Stmt::new(line, StmtKind::Return(Some(Expr::raw("false"))))],
                close_line: line,
            },
            els: None,
        },
    )];
    cx.ret_ty = Some(Ty::Bool);
    let body = f.body()?;
    let mut block = stmt::lower_block(cx, &body, &Dest::Return);
    prelude.append(&mut block.stmts);
    block.stmts = prelude;
    block.close_line = close_line;
    cx.ret_ty = None;
    cx.restore_method_state(saved);
    cx.self_ty_java = saved_self;
    Some(Method {
        line,
        header: format!("public boolean equals(Object {obj})"),
        body: Some(block),
    })
}

// `impl Hash` -> `hashCode()` over the `self.f.hash(state)` calls of the Rust body.
fn hash_code_impl(cx: &mut Cx, imp: &ast::Impl, target: &Target) -> Option<Method> {
    let f = find_impl_fn(imp, "hash")?;
    let line = cx.line(f.syntax());
    let close_line = cx.end_line(f.syntax());
    let saved_self = std::mem::replace(&mut cx.self_ty_java, target.java.clone());
    let saved = cx.save_method_state();
    cx.enter_method();
    super::lengths::read(cx, &f);
    let mut inputs: Vec<Expr> = Vec::new();
    let mut ok = true;
    if let Some(list) = f.body().and_then(|b| b.stmt_list()) {
        if list.tail_expr().is_some() {
            ok = false;
        }
        for s in list.statements() {
            let ast::Stmt::ExprStmt(es) = s else {
                ok = false;
                break;
            };
            let Some(ast::Expr::MethodCallExpr(m)) = es.expr() else {
                ok = false;
                break;
            };
            let name = m
                .name_ref()
                .map(|n| n.text().to_string())
                .unwrap_or_default();
            let mut out = Vec::new();
            let value = if name == "hash" {
                m.receiver().map(|r| expr::lower_expr(cx, &r, &mut out))
            } else if name.starts_with("write_") {
                m.arg_list()
                    .and_then(|a| a.args().next())
                    .map(|a| expr::lower_expr(cx, &a, &mut out))
            } else {
                None
            };
            match value {
                Some(v) if out.is_empty() => inputs.push(v),
                _ => {
                    ok = false;
                    break;
                }
            }
        }
    } else {
        ok = false;
    }
    cx.restore_method_state(saved);
    cx.self_ty_java = saved_self;
    if !ok {
        cx.error(
            f.syntax(),
            "manual Hash impl must only hash fields (`self.f.hash(state)`)",
        );
        return None;
    }
    let call = Expr::call(Expr::raw("Objects"), "hash", inputs);
    Some(Method {
        line,
        header: "public int hashCode()".into(),
        body: Some(crate::jir::Block {
            stmts: vec![Stmt::new(
                line,
                StmtKind::Return(Some(Expr::raw(crate::emit::render_expr(&call)))),
            )],
            close_line,
        }),
    })
}

// `impl Ord`/`impl PartialOrd` -> `compareTo` delegating to the Rust-named method.
fn compare_to_method(
    cx: &mut Cx,
    imp: &ast::Impl,
    target: &Target,
    is_ord: bool,
) -> Option<Method> {
    let fname = if is_ord { "cmp" } else { "partial_cmp" };
    let f = find_impl_fn(imp, fname)?;
    let params: Vec<ast::Param> = f.param_list()?.params().collect();
    let param = params.first()?;
    let other_ty = other_param_java(cx, param, target);
    let other = match param.pat() {
        Some(ast::Pat::IdentPat(ip)) if ip.pat().is_none() => ip
            .name()
            .map(|n| escape_keyword(&n.text().to_string()))
            .unwrap_or_else(|| "other".into()),
        _ => "other".into(),
    };
    // Printed after the Rust-named method, so it belongs on that method's closing line.
    let line = cx.end_line(f.syntax());
    let call = Expr::raw(format!(
        "{}({other}){}",
        escape_keyword(fname),
        if is_ord { "" } else { ".orElse(0)" }
    ));
    Some(Method {
        line,
        header: format!(
            "{} int compareTo({other_ty} {other})",
            if target.interface {
                "default"
            } else {
                "public"
            }
        ),
        body: Some(crate::jir::Block {
            stmts: vec![Stmt::new(line, StmtKind::Return(Some(call)))],
            close_line: cx.end_line(f.syntax()),
        }),
    })
}

// `impl IndexMut` needs a setter: Java cannot assign through a method call.
fn index_mut_setter(cx: &mut Cx, f: &ast::Fn, target: &Target) -> Option<Method> {
    let Some(place) = f
        .body()
        .and_then(|b| b.stmt_list())
        .and_then(|l| l.tail_expr())
        .and_then(|e| match super::strip_parens(&e) {
            ast::Expr::RefExpr(r) => r.expr(),
            _ => None,
        })
    else {
        cx.unsupported(f.syntax(), "impl IndexMut whose body is not `&mut <place>`");
        return None;
    };
    let out_ty = cx
        .sema
        .to_fn_def(f)
        .map(|d| cx.ret_ty_of(d).strip_refs().java())
        .unwrap_or_else(|| "Object".into());
    let line = cx.line(f.syntax());
    let saved_self = std::mem::replace(&mut cx.self_ty_java, target.java.clone());
    let saved = cx.save_method_state();
    cx.enter_method();
    super::lengths::read(cx, f);
    let mut jparams: Vec<String> = Vec::new();
    let mut prelude = Vec::new();
    for p in f.param_list().into_iter().flat_map(|pl| pl.params()) {
        let ty = p
            .ty()
            .map(|t| cx.type_ref(&t))
            .unwrap_or(Ty::Other("?".into()));
        let jty = param_type(cx, &ty);
        match p.pat() {
            Some(ast::Pat::IdentPat(ip)) if ip.pat().is_none() => {
                let n = ip
                    .name()
                    .map(|n| n.text().to_string())
                    .unwrap_or_else(|| "_".into());
                jparams.push(format!("{jty} {}", cx.declare(&n)));
            }
            // `(r, c): (usize, usize)`: bound from the parameter like an ordinary fn's.
            Some(other) => {
                let tmp = cx.fresh(super::pat_hint(&other));
                jparams.push(format!("{jty} {tmp}"));
                super::pat::bind_pattern(cx, &other, Expr::name(tmp), &mut prelude);
            }
            None => {}
        }
    }
    let value = cx.fresh("value");
    jparams.push(format!("{out_ty} {value}"));
    let assign = expr::place_assign(cx, &place, "=", Expr::name(value), &mut prelude);
    cx.restore_method_state(saved);
    cx.self_ty_java = saved_self;
    prelude.push(Stmt::new(
        line,
        if assign.is_statement_expr() {
            StmtKind::Expr(assign)
        } else {
            StmtKind::Raw(crate::emit::render_expr(&assign) + ";")
        },
    ));
    Some(Method {
        line,
        header: format!("public void index_mut_set({})", jparams.join(", ")),
        body: Some(crate::jir::Block {
            stmts: prelude,
            close_line: cx.end_line(f.syntax()),
        }),
    })
}

// `impl Iterator` -> `stream()` over `next()`, so for loops and stream pipelines work.
fn stream_method(cx: &mut Cx, imp: &ast::Impl, item: &Ty) -> Method {
    let line = cx.end_line(imp.syntax());
    let ret = Expr::raw("Stream.generate(() -> next().orElse(null)).takeWhile(Objects::nonNull)");
    Method {
        line,
        header: format!("public Stream<{}> stream()", item.boxed()),
        body: Some(crate::jir::Block {
            stmts: vec![Stmt::new(line, StmtKind::Return(Some(ret)))],
            close_line: cx.end_line(imp.syntax()),
        }),
    }
}

// `impl Display`/`impl Debug`: `write!(f, ..)` appends to a StringBuilder returned as a String.
fn write_method(cx: &mut Cx, imp: &ast::Impl, target: &Target, header: &str) -> Option<Method> {
    let list = imp.assoc_item_list()?;
    let fmt_fn = list.assoc_items().find_map(|i| match i {
        ast::AssocItem::Fn(f) if f.name().is_some_and(|n| n.text() == "fmt") => Some(f),
        _ => None,
    })?;
    let line = cx.line(fmt_fn.syntax());
    let saved_self = std::mem::replace(&mut cx.self_ty_java, target.java.clone());
    let saved_display = std::mem::replace(&mut cx.in_display, true);
    cx.enter_method();
    super::lengths::read(cx, &fmt_fn);
    let fname = cx.declare("f");
    let mut stmts = vec![Stmt::new(
        line,
        StmtKind::Local {
            ty: "var".into(),
            name: fname.clone(),
            init: Some(Expr::New {
                ty: "StringBuilder".into(),
                args: Vec::new(),
            }),
        },
    )];
    if let Some(body) = fmt_fn.body()
        && let Some(text) = body.stmt_list()
    {
        for s in text.statements() {
            stmt::lower_stmt(cx, &s, &mut stmts);
        }
        // `Ok(())` is the Java `return f.toString();` we add below.
        if let Some(tail) = text.tail_expr()
            && tail.syntax().text().to_string() != "Ok(())"
        {
            // `write!(f, ..)` returns the `Ok(())`; only its `f.append(..)` statement matters.
            match &tail {
                ast::Expr::MacroExpr(m) => {
                    let _ = super::macros::lower_macro_expr(cx, m, &mut stmts);
                }
                _ => stmt::lower_to_dest(cx, &tail, &Dest::Discard, &mut stmts),
            }
        }
    }
    let close_line = cx.end_line(fmt_fn.syntax());
    // Simple mode: one `write!` (or one per `match` arm) returns its text, with no builder.
    if crate::mode::simple()
        && let [_, only] = stmts.as_slice()
        && let Some(value) = written_value(&only.kind, &fname)
    {
        let line = only.line;
        stmts = vec![Stmt::new(line, StmtKind::Return(Some(value)))];
    } else {
        stmts.push(Stmt::new(
            close_line,
            StmtKind::Return(Some(Expr::raw(format!("{fname}.toString()")))),
        ));
    }
    cx.in_display = saved_display;
    cx.self_ty_java = saved_self;
    let mut body = crate::jir::Block { stmts, close_line };
    // `None => return f.pad_integral(..)`
    super::mutret::returns_in(&mut body, &format!("{fname}.toString()"));
    Some(Method {
        line,
        header: header.to_string(),
        body: Some(body),
    })
}

// The String a fmt body writes when it's a single `f.append(e)`, or a switch whose every arm is.
fn written_value(kind: &StmtKind, f: &str) -> Option<Expr> {
    let appended = |e: &Expr| -> Option<Expr> {
        let Expr::Call {
            recv: Some(r),
            name,
            args,
        } = e
        else {
            return None;
        };
        if name != "append" || !matches!(&**r, Expr::Name(n) if n == f) {
            return None;
        }
        let [v] = args.as_slice() else { return None };
        // `f.alternate()` and the like still need the formatter.
        let text = crate::emit::render_expr(v);
        if text
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|w| w == f)
        {
            return None;
        }
        Some(if is_string(v) {
            v.clone()
        } else {
            Expr::call(Expr::raw("String"), "valueOf", vec![v.clone()])
        })
    };
    match kind {
        StmtKind::Expr(e) => appended(e),
        StmtKind::Switch { scrut, arms } => {
            let arms = arms
                .iter()
                .map(|a| {
                    let body = match &a.body {
                        crate::jir::ArmBody::Expr(e) => crate::jir::ArmBody::Expr(appended(e)?),
                        crate::jir::ArmBody::Block(b) => match b.stmts.as_slice() {
                            [s] => match &s.kind {
                                StmtKind::Expr(e) => crate::jir::ArmBody::Expr(appended(e)?),
                                StmtKind::Throw(e) => crate::jir::ArmBody::Throw(e.clone()),
                                _ => return None,
                            },
                            _ => return None,
                        },
                        crate::jir::ArmBody::Throw(e) => crate::jir::ArmBody::Throw(e.clone()),
                    };
                    Some(crate::jir::Arm {
                        line: a.line,
                        label: a.label.clone(),
                        body,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Expr::Switch {
                scrut: Box::new(scrut.clone()),
                arms,
            })
        }
        _ => None,
    }
}

// Java text that's already a String: a literal, a concatenation with one, `String.format(..)`.
fn is_string(e: &Expr) -> bool {
    match e {
        Expr::Raw(r) => {
            r.starts_with('"')
                || r.starts_with("String.format(")
                || r.starts_with("String.valueOf(")
        }
        Expr::Binary(l, "+", r) => is_string(l) || is_string(r),
        Expr::Call {
            recv: Some(r),
            name,
            ..
        } => {
            matches!(&**r, Expr::Raw(s) if s == "String")
                && matches!(name.as_str(), "format" | "valueOf" | "join")
                || matches!(
                    name.as_str(),
                    "formatted" | "toString" | "repeat" | "display" | "toUpperCase" | "toLowerCase"
                )
        }
        _ => false,
    }
}

// `impl Trait for ForeignType` -> static methods in a `<Trait>Impls` nested class.
fn lower_foreign_impl(cx: &mut Cx, imp: &ast::Impl) -> Option<Class> {
    let tr = impl_trait(cx, imp)?;
    let trait_name = escape_keyword(tr.name(cx.db).as_str());
    let class_name = format!("{trait_name}Impls");
    let line = cx.line(imp.syntax());
    let self_ty = cx.sema.to_impl_def(imp)?.self_ty(cx.db);
    let self_java = cx.convert(&self_ty).java();
    let impl_generics = generic_param_decls(cx, imp.generic_param_list(), imp.where_clause());
    let mut members = Vec::new();
    let list = imp.assoc_item_list()?;
    for item in list.assoc_items() {
        match item {
            ast::AssocItem::Fn(f) => {
                let self_param = f.param_list().and_then(|p| p.self_param());
                let is_static = self_param.is_none();
                let def = cx.sema.to_def(&f);
                let cell = def.is_some_and(|d| super::slots::takes_cell(cx, d));
                let by_ref = def.is_some_and(|d| super::slots::self_by_ref(cx, d));
                let self_name = self_name(cell, by_ref, "self");
                let saved_self_ty = std::mem::replace(&mut cx.self_ty_java, self_java.clone());
                let saved_self_name = std::mem::replace(&mut cx.self_name, self_name.to_string());
                let extra: &[String] = if is_static { &[] } else { &impl_generics };
                let self_java = match cell {
                    true => array_or_ref(&self_ty, cx, by_ref),
                    false => self_java.clone(),
                };
                let self_param = (!is_static).then(|| (self_java, "self".to_string()));
                let m = lower_fn_inner(cx, &f, "public static ", extra, self_param);
                cx.self_ty_java = saved_self_ty;
                cx.self_name = saved_self_name;
                members.push(Member::Method(m));
            }
            ast::AssocItem::Const(c) => {
                if let Some(mut m) = lower_const(cx, c.name(), c.ty(), c.body(), c.syntax()) {
                    let suffix = cx
                        .sema
                        .to_impl_def(imp)
                        .map(|i| super::open::clash_suffix(cx, i, false))
                        .unwrap_or_default();
                    if let Member::Field { text, .. } = &mut m {
                        *text = text.replacen(" = ", &format!("{suffix} = "), 1);
                    }
                    members.push(m);
                }
            }
            _ => {}
        }
    }
    Some(Class {
        line,
        header: format!("static final class {class_name}"),
        members,
        close_line: cx.end_line(imp.syntax()),
        trailer: Vec::new(),
    })
}

// How a method body reads `self`, and the type its Java parameter has.
fn self_name(cell: bool, by_ref: bool, plain: &'static str) -> &'static str {
    match (cell, by_ref) {
        (true, true) => "self.get()",
        (true, false) => "self[0]",
        _ => plain,
    }
}

fn array_or_ref<'db>(self_ty: &ra_ap_hir::Type<'db>, cx: &Cx<'_, 'db>, by_ref: bool) -> String {
    let ty = cx.convert(self_ty);
    match by_ref {
        true => Ty::MutRef(Box::new(ty)).java(),
        false => format!("{}[]", ty.java()),
    }
}

// Java class holding the static methods of a trait impl on a foreign type.
fn foreign_impl_class(cx: &Cx, imp: Impl) -> Option<String> {
    let tr = imp.trait_(cx.db)?;
    let base = format!("{}Impls", escape_keyword(tr.name(cx.db).as_str()));
    let module = imp.module(cx.db).nearest_non_block_module(cx.db);
    if module == cx.module {
        Some(base)
    } else {
        Some(format!(
            "{}.{}",
            module_class_from(cx.db, cx.module, module),
            base
        ))
    }
}

// The Java class holding the static method `f` of an impl becomes.
pub(super) fn static_owner(cx: &Cx, f: Function) -> String {
    let Some(AssocItemContainer::Impl(imp)) = f.as_assoc_item(cx.db).map(|a| a.container(cx.db))
    else {
        return String::new();
    };
    foreign_impl_class(cx, imp)
        .filter(|_| imp_is_foreign(cx, imp))
        .unwrap_or_else(|| impl_owner_java(cx, imp))
}

// The class and method holding `func` of `impl Trait for f64`, when that impl itself defines it.
pub(crate) fn foreign_impl_class_for<'db>(
    cx: &Cx<'_, 'db>,
    tr: Trait,
    ty: &ra_ap_hir::Type<'db>,
    func: Function,
) -> Option<(String, String)> {
    let want = cx.convert(ty);
    let imp = Impl::all_for_trait(cx.db, tr)
        .into_iter()
        .find(|i| cx.convert(&i.self_ty(cx.db)) == want)?;
    let own = imp.items(cx.db).into_iter().find_map(|i| match i {
        ra_ap_hir::AssocItem::Function(f) if f.name(cx.db) == func.name(cx.db) => Some(f),
        _ => None,
    })?;
    Some((foreign_impl_class(cx, imp)?, method_java_name(cx, own)))
}

fn imp_is_foreign(cx: &Cx, imp: Impl) -> bool {
    match imp.self_ty(cx.db).strip_references().as_adt() {
        Some(adt) => !adt.module(cx.db).krate(cx.db).origin(cx.db).is_local(),
        None => true,
    }
}

// --- functions ---------------------------------------------------------------------------

// A trait method as a static one taking its receiver as `self`.
pub(super) fn lower_static_copy(
    cx: &mut Cx,
    f: &ast::Fn,
    generics: &[String],
    self_java: &str,
) -> Method {
    let self_param = Some((self_java.to_string(), "self".to_string()));
    lower_fn_inner(cx, f, "public static ", generics, self_param)
}

// `modifiers` is e.g. "static " or "public " (with trailing space).
pub fn lower_fn(cx: &mut Cx, f: &ast::Fn, modifiers: &str) -> Method {
    lower_fn_inner(cx, f, modifiers, &[], None)
}

fn lower_fn_inner(
    cx: &mut Cx,
    f: &ast::Fn,
    modifiers: &str,
    extra_generics: &[String],
    self_param: Option<(String, String)>,
) -> Method {
    lower_fn_sig(
        cx,
        f,
        modifiers,
        extra_generics,
        self_param,
        None,
        &Boxing::default(),
    )
}

fn lower_fn_sig(
    cx: &mut Cx,
    f: &ast::Fn,
    modifiers: &str,
    extra_generics: &[String],
    self_param: Option<(String, String)>,
    ret_override: Option<Ty>,
    boxing: &Boxing,
) -> Method {
    let saved = cx.save_method_state();
    let line = cx.line(f.syntax());
    cx.enter_method();
    let name = f.name().map(|n| n.text().to_string()).unwrap_or_default();
    if f.async_token().is_some() {
        cx.unsupported_help(
            f.syntax(),
            "`async fn` (a non-goal)",
            "write it as a plain `fn`, with `std::thread` if it has to wait",
        );
    }
    let def = cx.sema.to_fn_def(f);
    cx.fn_def = def;
    cx.generic_slots
        .set(def.is_some_and(|d| cx.known.slot_fns.contains(&d.into())));
    let loose = def.map(|d| super::bounds::loose_params(cx, d.into()));
    let saved_loose = std::mem::replace(&mut cx.loose_params, loose.unwrap_or_default());
    let ret = match ret_override {
        Some(t) => t,
        None => match def {
            Some(d) if super::slots::returns(cx, d.into()) => {
                super::slots::stored(cx, &cx.ret_ty_of(d))
            }
            Some(d) => cx.ret_ty_of(d),
            None => Ty::Unit,
        },
    };
    // Simple mode: `Result<T, E>` returns `T`; an `Err` is thrown.
    let ret = match ret {
        Ty::Result(ok, _) if crate::mode::throws() => *ok,
        t => t,
    };
    let mut params = Vec::new();
    let mut prelude = Vec::new();
    // `F: Fn(i32) -> i32` parameters are the functional interface itself, so `f(x)` can call it.
    let fn_bounds = super::std_map::ptr::fn_bounds(cx, f);
    if let Some((ty, pname)) = &self_param {
        params.push(format!("{ty} {}", cx.declare(pname)));
        let this = cx.sema.to_def(f).filter(|_| ty.ends_with("[]"));
        if let Some(local) = this
            .and_then(|d| d.assoc_fn_params(cx.db).first()?.as_local(cx.db))
            .filter(|_| cx.self_name == "self[0]")
        {
            cx.cells.insert(local);
        }
    }
    let outer_self = cx.self_name.clone();
    if let Some((ty, pname)) = &self_param
        && let Some(item) = ty.strip_prefix("Stream<").and_then(|t| t.strip_suffix('>'))
        && let Some(local) = cx
            .sema
            .to_def(f)
            .and_then(|d| d.assoc_fn_params(cx.db).first()?.as_local(cx.db))
    {
        let ty = Ty::Iter(Box::new(Ty::Param(item.to_string())));
        if let Some(it) =
            super::iter::pull_param(cx, local, f.syntax(), pname, &ty, line, &mut prelude)
        {
            cx.self_name = it;
        }
    }
    owned_self(cx, f, line, &mut prelude);
    // Simple mode: a `&mut` primitive parameter the function returns instead (`mutret`).
    let returned = super::mutret::param_of(cx, f);
    let def = cx.sema.to_def(f);
    let mut returned_name = None;
    if let Some(pl) = f.param_list() {
        for (index, p) in pl.params().enumerate() {
            let returns = returned == Some(index);
            if let Some(ast::Pat::IdentPat(ip)) = p.pat()
                && super::slots::is_copied_guard(cx, &ip)
            {
                cx.unsupported(p.syntax(), "a guard passed to a function");
            }
            let builder = def.is_some_and(|d| cx.builder_params.contains(&(d, index)));
            let ast_ty = p.ty();
            let ty = ast_ty
                .clone()
                .map(|t| cx.type_ref(&t))
                .unwrap_or(Ty::Other("?".into()));
            // `Cell<i32>`/`RefCell<i32>` parameters take the one-element array.
            let cell = ast_ty
                .as_ref()
                .and_then(|t| super::std_map::ptr::array_cell_type_ref(cx, t));
            let by_ref = !builder
                && !returns
                && def.is_some_and(|d| super::slots::is_ref_param(cx, d, index, &ty));
            let bound = match &ty {
                Ty::Param(name) => fn_bounds.iter().find(|(n, _)| n == name).map(|(_, t)| t),
                _ => None,
            };
            let jty = match &cell {
                Some(inner) => format!("{}[]", inner.java()),
                None if builder => "StringBuilder".into(),
                None if returns => ty.strip_refs().java(),
                None if by_ref => Ty::MutRef(Box::new(ty.strip_refs().clone())).java(),
                None => {
                    let ty = super::visitors::param_ty(cx, def, bound.unwrap_or(&ty));
                    match bound {
                        Some(_) => ty.java(),
                        None => param_type(cx, &ty),
                    }
                }
            };
            match p.pat() {
                Some(ast::Pat::IdentPat(ip)) if ip.pat().is_none() => {
                    let n = ip
                        .name()
                        .map(|n| n.text().to_string())
                        .unwrap_or_else(|| "_".into());
                    let java = cx.declare(&n);
                    let plain = !builder && !returns && cell.is_none() && !is_cell_param(&ty);
                    let boxed = ty.strip_refs().boxed();
                    if plain && boxing.params.contains(&index) && boxed != jty {
                        // The override takes the boxed type; the body keeps the primitive.
                        let arg = cx.fresh(&format!("{n}_arg"));
                        params.push(format!("{boxed} {arg}"));
                        prelude.push(Stmt::new(
                            line,
                            StmtKind::Local {
                                ty: jty.clone(),
                                name: java.clone(),
                                init: Some(Expr::name(arg)),
                            },
                        ));
                    } else {
                        params.push(format!("{jty} {java}"));
                    }
                    if builder {
                        if let Some(local) = cx.sema.to_def(&ip) {
                            cx.builders.insert(local);
                        }
                    } else if returns {
                        returned_name = Some((java, ty.strip_refs().java()));
                        if let Some(local) = cx.sema.to_def(&ip) {
                            cx.returned_params.insert(local);
                        }
                    } else if cell.is_some() {
                        cx.mark_cell_handle(&ip);
                    } else if is_cell_param(&ty) && !by_ref {
                        cx.mark_cell(&ip);
                    } else if let Some(local) = cx.sema.to_def(&ip)
                        && let Some(it) = super::iter::pull_param(
                            cx,
                            local,
                            f.syntax(),
                            &java,
                            &ty,
                            line,
                            &mut prelude,
                        )
                        && let Some(scope) = cx.scopes.last_mut()
                    {
                        scope.insert(n.clone(), it);
                    }
                }
                Some(other) => {
                    let tmp = cx.fresh(super::pat_hint(&other));
                    params.push(format!("{jty} {tmp}"));
                    super::pat::bind_pattern(cx, &other, Expr::name(tmp), &mut prelude);
                }
                None => {}
            }
        }
    }
    super::lengths::read(cx, f);
    // `T::default()` / `parse::<T>()`: a `Supplier<T>` / parser per type parameter the body needs.
    if let Some(names) = def.and_then(|d| cx.supplier_fns.get(&d)).cloned() {
        for (name, need) in names {
            let t = escape_keyword(&name);
            if let Need::Static(func) = need {
                let Some(fty) = super::generics::static_fn_ty(cx, func, &name) else {
                    continue;
                };
                let java = cx.declare(&format!(
                    "{}_{}",
                    name.to_lowercase(),
                    func.name(cx.db).as_str()
                ));
                params.push(format!("{} {java}", fty.java()));
                cx.suppliers.insert((name, need), java);
                continue;
            }
            if need == Need::Const {
                let jty = super::lengths::param_type(cx, f, &name);
                let java = cx.declare(&t);
                params.push(format!("{jty} {java}"));
                cx.suppliers.insert((name, need), java);
                continue;
            }
            let (jty, prefix) = match need {
                Need::Static(_) | Need::Const => unreachable!(),
                Need::Default => (format!("Supplier<{t}>"), "def"),
                Need::Clone => (format!("UnaryOperator<{t}>"), "copy"),
                // Every read casts it to the trait: Java bounds live on the class, Rust's on the impl.
                Need::Witness => ("Object".to_string(), "w"),
                Need::Parse if crate::mode::throws() => (format!("Function<String, {t}>"), "parse"),
                Need::Parse => {
                    cx.needs_result = true;
                    let err = Ty::Other("ParseIntError".into()).boxed();
                    (format!("Function<String, Result<{t}, {err}>>"), "parse")
                }
            };
            let java = cx.declare(&format!("{prefix}_{}", name.to_lowercase()));
            params.push(format!("{jty} {java}"));
            cx.suppliers.insert((name, need), java);
        }
    }
    let mut generics = generic_param_decls(cx, f.generic_param_list(), f.where_clause());
    for g in extra_generics {
        if !generics.contains(g) {
            generics.push(g.clone());
        }
    }
    let generics = wrap_generics(&generics);
    let boxed_unit = ret.is_unit() && def.is_some_and(|d| returns_type_param(cx, d.into()));
    let ret_java = match super::std_map::ptr::array_cell_ret(cx, f) {
        Some(inner) => format!("{}[]", inner.java()),
        None if returned_name.is_some() => returned_name.as_ref().unwrap().1.clone(),
        None if boxed_unit => "Void".into(),
        None if ret.is_unit() => "void".to_string(),
        None if boxing.ret => ret.boxed(),
        None => ret.java(),
    };
    let java_name = match cx.sema.to_def(f) {
        Some(func) => method_java_name(cx, func),
        None => escape_keyword(&name),
    };
    let header = format!(
        "{modifiers}{generics}{ret_java} {java_name}({})",
        params.join(", ")
    );
    cx.ret_ty = Some(ret);
    let body = f.body().map(|b| {
        let mut block = stmt::lower_block(cx, &b, &Dest::Return);
        if !prelude.is_empty() {
            prelude.append(&mut block.stmts);
            block.stmts = prelude;
        }
        if let Some((param, _)) = &returned_name {
            super::mutret::return_param(&mut block, param);
        }
        if boxed_unit {
            super::mutret::return_param(&mut block, "null");
        }
        block
    });
    cx.ret_ty = None;
    cx.self_name = outer_self;
    cx.generic_slots.set(false);
    cx.loose_params = saved_loose;
    cx.restore_method_state(saved);
    Method { line, header, body }
}

// Which of an impl method's slots the trait declares as a type parameter or associated type:
// Java's override must take and return those boxed (`Integer get()` for `T get()`).
#[derive(Default)]
pub(crate) struct Boxing {
    ret: bool,
    params: Vec<usize>,
}

fn generic_slot(t: &Ty) -> bool {
    matches!(t.strip_refs(), Ty::Param(n) if n != "Self") || matches!(t.strip_refs(), Ty::Other(_))
}

fn trait_boxing(cx: &Cx, tr: Trait, name: &str) -> Boxing {
    let db = cx.db;
    let Some(f) = tr.items(db).into_iter().find_map(|item| match item {
        ra_ap_hir::AssocItem::Function(f) if f.name(db).as_str() == name => Some(f),
        _ => None,
    }) else {
        return Boxing::default();
    };
    Boxing {
        ret: generic_slot(&cx.ret_ty_of(f)),
        params: f
            .params_without_self(db)
            .iter()
            .enumerate()
            .filter(|(_, p)| generic_slot(&cx.param_ty(&p)))
            .map(|(i, _)| i)
            .collect(),
    }
}

// A call to `f` returns a boxed value Java can compare by identity (`Integer get()`), or an
// `Object` (`X::Out`, a trait method on a raw `dyn`/bound receiver): cast to what Rust knows.
pub(crate) fn unbox_call(cx: &Cx, f: Function, call_ty: &Ty, call: Expr) -> Expr {
    let db = cx.db;
    let own = cx.ret_ty_of(f);
    let container = f.as_assoc_item(db).map(|a| a.container(db));
    let trait_method = matches!(container, Some(AssocItemContainer::Trait(_)));
    if cx.known.slot_fns.contains(&f) {
        return call;
    }
    if call_ty.is_primitive() {
        let boxed = generic_slot(&own)
            || match container {
                Some(AssocItemContainer::Impl(imp)) => imp
                    .trait_(db)
                    .filter(|tr| tr.module(db).krate(db).origin(db).is_local())
                    .is_some_and(|tr| trait_boxing(cx, tr, f.name(db).as_str()).ret),
                _ => false,
            };
        return if boxed {
            Expr::Cast(call_ty.strip_refs().java(), Box::new(call))
        } else {
            call
        };
    }
    // `Self` is known to a crate type and to `T extends Vecish<T>`, not to a raw interface.
    let raw_self = matches!(own.strip_refs(), Ty::Param(n) if n == "Self")
        && match (container, call_ty.strip_refs()) {
            (Some(AssocItemContainer::Trait(tr)), Ty::Param(n)) if n != "Self" => {
                !super::open::only_self_typed(db, tr)
            }
            (Some(AssocItemContainer::Trait(tr)), Ty::Adt { java, .. }) => {
                *java == trait_java_name(db, cx.module, tr)
            }
            _ => false,
        };
    let object = matches!(own.strip_refs(), Ty::Other(_))
        || (trait_method && generic_slot(&own))
        || raw_self;
    if object
        && call_ty.java() != "Object"
        && call_ty.is_nameable()
        && !matches!(
            call_ty.strip_refs(),
            Ty::Iter(_) | Ty::Fn { .. } | Ty::Unit | Ty::Never
        )
    {
        Expr::Cast(super::stmt::decl_type(call_ty), Box::new(call))
    } else {
        call
    }
}

// `implements Conv<Integer>` / `Shape<Integer>`: the trait's arguments, then its associated
// types as the impl sets them; raw (None) when it has neither or one can't be named.
fn local_trait_args(cx: &mut Cx, imp: &ast::Impl, tr: Trait) -> Option<Vec<String>> {
    let mut args = Vec::new();
    if super::open::self_typed(cx.db, tr) {
        args.push(cx.type_ref(&imp.self_ty()?).boxed());
    }
    use ast::HasGenericArgs;
    if let Some(ast::Type::PathType(pt)) = imp.trait_()
        && let Some(list) = pt
            .path()
            .and_then(|p| p.segment())
            .and_then(|s| s.generic_arg_list())
    {
        for a in list.generic_args() {
            let ast::GenericArg::TypeArg(ta) = a else {
                return None;
            };
            args.push(cx.type_ref(&ta.ty()?).boxed());
        }
    }
    for item in tr.items(cx.db) {
        if let ra_ap_hir::AssocItem::TypeAlias(ta) = item {
            let name = ta.name(cx.db).as_str().to_string();
            let ty = super::traits::impl_assoc_type(cx, imp, &name)?;
            let ordered = matches!(
                ty.strip_refs(),
                Ty::Tuple(_) | Ty::Vec(_) | Ty::Option(_) | Ty::Set { .. } | Ty::Map { .. }
            ) && assoc_decl(cx, ta, &name).contains("Comparable<");
            if ordered {
                cx.unsupported(
                    imp.syntax(),
                    &format!("associated type `{name}: Ord` that Java can't compare"),
                );
            }
            args.push(ty.boxed());
        }
    }
    (!args.is_empty()).then_some(args)
}

// `fn turned(mut self)` where the body gives `self` a new value: Java's `this` can't have one.
// A `Copy` self is the callee's own: changing `this` would change the caller's.
fn owned_self(cx: &mut Cx, f: &ast::Fn, line: u32, prelude: &mut Vec<Stmt>) {
    let this = f.param_list().and_then(|p| p.self_param());
    if this.is_none_or(|s| s.mut_token().is_none() || s.amp_token().is_some()) {
        return;
    }
    let Some(local) = cx
        .sema
        .to_def(f)
        .and_then(|d| d.assoc_fn_params(cx.db).first()?.as_local(cx.db))
    else {
        return;
    };
    let ty = cx.local_ty(local);
    let cell = super::is_mut_ref_cell_ty(&ty);
    let assigned = cx.expanded_descendants(f.syntax()).into_iter().any(|n| {
        ast::BinExpr::cast(n).is_some_and(|b| {
            matches!(b.op_kind(), Some(ast::BinaryOp::Assignment { .. }))
                && b.lhs().is_some_and(|l| cx.local_of_path(&l) == Some(local))
        })
    });
    let rust_ty = local.ty(cx.db);
    let copied = !cell && rust_ty.is_copy(cx.db) && super::copies::fresh(cx, &rust_ty);
    if !cell && !assigned && !copied {
        return;
    }
    let own = match copied {
        true => {
            let this = Expr::name(cx.self_name.clone());
            crate::emit::render_expr(&super::copies::copy(cx, this, &rust_ty))
        }
        false => cx.self_name.clone(),
    };
    let java = cx.declare("self");
    let raw = ty.java();
    let raw = raw.split('<').next().unwrap_or(&raw);
    let (jty, init, name) = match cell {
        true => (
            format!("{}[]", ty.java()),
            format!("new {raw}[]{{{}}}", cx.self_name),
            format!("{java}[0]"),
        ),
        false => (ty.java(), own, java.clone()),
    };
    if cell {
        cx.cells.insert(local);
    }
    cx.self_name = name;
    prelude.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: jty,
            name: java,
            init: Some(Expr::raw(init)),
        },
    ));
}

pub fn param_type(cx: &mut Cx, ty: &Ty) -> String {
    let _ = cx;
    if let Some(t) = super::iter::mut_iter_param(ty) {
        return format!("ListIterator<{}>", t.boxed());
    }
    if is_cell_param(ty) {
        return format!("{}[]", ty.strip_refs().java());
    }
    if super::slots::in_container(cx, ty) {
        return stmt::decl_type_explicit(&super::slots::declared(cx, ty));
    }
    stmt::decl_type_explicit(ty)
}

// `type Output = ()`: the interface's `Output visit()` is a `Void visit()` here.
fn returns_type_param(cx: &Cx, f: Function) -> bool {
    let tr = f
        .as_assoc_item(cx.db)
        .and_then(|a| match a.container(cx.db) {
            AssocItemContainer::Impl(imp) => imp.trait_(cx.db),
            AssocItemContainer::Trait(_) => None,
        });
    let declared = tr.and_then(|t| {
        t.items(cx.db).into_iter().find_map(|i| match i {
            ra_ap_hir::AssocItem::Function(g) if g.name(cx.db) == f.name(cx.db) => Some(g),
            _ => None,
        })
    });
    declared.is_some_and(|g| matches!(cx.ret_ty_of(g), Ty::Param(_)))
}

// `&mut i32` / `&mut String` parameters are passed as one-element arrays.
fn is_cell_param(ty: &Ty) -> bool {
    matches!(ty, Ty::Ref { mutable: true, .. }) && super::is_mut_ref_cell_ty(ty)
}

fn wrap_generics(decls: &[String]) -> String {
    if decls.is_empty() {
        String::new()
    } else {
        format!("<{}> ", decls.join(", "))
    }
}

pub fn lower_local_item(cx: &mut Cx, item: &ast::Item, out: &mut Vec<Stmt>) {
    let _ = out;
    let mut members = Vec::new();
    match item {
        ast::Item::Use(_) | ast::Item::MacroRules(_) | ast::Item::TypeAlias(_) => return,
        ast::Item::Fn(f) => members.push(Member::Method(lower_fn(cx, f, "private static "))),
        ast::Item::Const(c) => {
            if let Some(m) = lower_const(cx, c.name(), c.ty(), c.body(), c.syntax()) {
                members.push(m);
            }
        }
        // Types, traits and impls belong together: the block's first one lowers them all.
        _ => {
            let group: Vec<ast::Item> = item
                .syntax()
                .parent()
                .into_iter()
                .flat_map(|p| p.children().filter_map(ast::Item::cast))
                .filter(|i| {
                    !matches!(
                        i,
                        ast::Item::Use(_) | ast::Item::Fn(_) | ast::Item::Const(_)
                    )
                })
                .collect();
            if group.first() != Some(item) {
                return;
            }
            let saved = cx.save_method_state();
            lower_items(cx, &group, &mut members);
            cx.restore_method_state(saved);
        }
    }
    for m in &members {
        let text = crate::emit::render_member_flat(m);
        if let Member::Class(c) = m
            && cx.file_trailer.iter().any(|t| t.starts_with(&c.header))
        {
            cx.unsupported(
                item.syntax(),
                "two functions declaring a type of the same name",
            );
        }
        cx.file_trailer.push(text);
    }
}

// --- structs: literals and constructors ---------------------------------------------------

pub fn lower_record_expr(cx: &mut Cx, r: &ast::RecordExpr, out: &mut Vec<Stmt>) -> Expr {
    let line = cx.line(r.syntax());
    let whole = cx.value_ty(&ast::Expr::RecordExpr(r.clone()));
    if matches!(whole, Ty::Range { .. })
        && let Some(list) = r.record_expr_field_list()
    {
        let mut bounds = [Expr::raw("0"), Expr::raw("0")];
        for f in list.fields() {
            let at = record_field_name(&f).is_some_and(|n| n == "end") as usize;
            bounds[at] = match f.expr() {
                Some(e) => expr::lower_expr(cx, &e, out),
                None => return cx.unsupported(r.syntax(), "struct literal field"),
            };
        }
        let [start, end] = bounds;
        return super::ranges::new(&whole, start, end);
    }
    let Some(variant) = cx.sema.resolve_variant(r.clone()) else {
        return cx.unsupported(r.syntax(), "struct literal");
    };
    let adt = variant.adt(cx.db);
    let target = match adt {
        Adt::Struct(_) => adt_java_name(cx, adt),
        Adt::Enum(_) => match variant {
            Variant::EnumVariant(v) => variant_java_name(cx, v),
            _ => return cx.unsupported(r.syntax(), "struct literal"),
        },
        Adt::Union(_) => return cx.unsupported(r.syntax(), "union literal"),
    };
    let fields = variant.fields(cx.db);
    let names = java_field_names(cx, &fields);
    let decl: Vec<String> = fields
        .iter()
        .map(|f| f.name(cx.db).as_str().to_string())
        .collect();
    let Some(list) = r.record_expr_field_list() else {
        return Expr::New {
            ty: target,
            args: Vec::new(),
        };
    };
    let spread = list.spread();
    let spread_impure = spread.as_ref().is_some_and(|e| !is_pure(e));
    let mut provided: Vec<(usize, Option<ast::Expr>, String)> = Vec::new();
    for f in list.fields() {
        let Some(name) = record_field_name(&f) else {
            continue;
        };
        let Some(idx) = decl.iter().position(|d| *d == name) else {
            return cx.unsupported(r.syntax(), "struct literal field");
        };
        // `Point { x }` shorthand: the value is the in-scope binding `x`.
        provided.push((idx, f.expr(), name));
    }
    let in_order = provided.windows(2).all(|w| w[0].0 < w[1].0);
    let impure = provided
        .iter()
        .any(|(_, e, _)| e.as_ref().is_some_and(|e| !is_pure(e)));
    // Rust evaluates the written fields in order, then the `..base` expression.
    let hoist_fields = (!in_order && impure) || (spread_impure && !provided.is_empty());
    let mut hoisted: Vec<(usize, Expr)> = Vec::new();
    if hoist_fields {
        for (idx, e, name) in &provided {
            let want = cx.field_ty(fields[*idx]);
            let v = match e {
                Some(e) => expr::lower_expr(cx, e, out),
                None => Expr::name(cx.lookup(name)),
            };
            let tmp = cx.fresh("fld");
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: stmt::decl_type(&want),
                    name: tmp.clone(),
                    init: Some(v),
                },
            ));
            hoisted.push((*idx, Expr::name(tmp)));
        }
    }
    let mut base: Option<Expr> = None;
    if let Some(spread) = spread {
        let v = expr::lower_expr(cx, &spread, out);
        let v = if spread_impure {
            let tmp = cx.fresh("base");
            let ty = cx.ty(&spread);
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: stmt::decl_type(&ty),
                    name: tmp.clone(),
                    init: Some(v),
                },
            ));
            Expr::name(tmp)
        } else {
            v
        };
        base = Some(v);
    }
    let mut args = Vec::new();
    for (idx, f) in fields.iter().enumerate() {
        let want = cx.field_ty(*f);
        let field_value = |v: Expr| match &want {
            Ty::Iter(_) => Expr::call(Expr::call(v, "toList", vec![]), "listIterator", vec![]),
            _ => v,
        };
        if let Some((_, v)) = hoisted.iter().find(|(i, _)| *i == idx) {
            args.push(field_value(v.clone()));
        } else if let Some((_, e, pname)) = provided.iter().find(|(i, _, _)| *i == idx) {
            args.push(field_value(match e {
                Some(e) => expr::lower_expr(cx, e, out),
                None => Expr::name(cx.lookup(pname)),
            }));
        } else if let Some(b) = &base {
            args.push(Expr::Field(Box::new(b.clone()), names[idx].clone()));
        } else {
            return cx.unsupported(r.syntax(), "struct literal missing field");
        }
    }
    args.extend(super::lengths::carried_args(
        cx,
        &ast::Expr::RecordExpr(r.clone()),
    ));
    let ty = cx.ty(&ast::Expr::RecordExpr(r.clone()));
    Expr::New {
        ty: diamond(cx, &target, &ty),
        args,
    }
}

fn diamond(cx: &Cx, target: &str, ty: &Ty) -> String {
    match ty.strip_refs() {
        // Explicit arguments: javac cannot infer a recursive bound like `T extends Comparable<T>`.
        Ty::Adt { args, .. } if !args.is_empty() => {
            let _ = cx;
            let rendered: Vec<String> = args.iter().map(|a| a.boxed()).collect();
            if rendered.iter().any(|a| a.contains('?')) {
                format!("{target}<>")
            } else {
                format!("{target}<{}>", rendered.join(", "))
            }
        }
        _ => target.to_string(),
    }
}

fn record_field_name(f: &ast::RecordExprField) -> Option<String> {
    if let Some(n) = f.name_ref() {
        return Some(n.text().to_string());
    }
    // `Point { x }` parses as a bare path expression.
    match f.expr()? {
        ast::Expr::PathExpr(p) => p
            .path()?
            .segment()?
            .name_ref()
            .map(|n| n.text().to_string()),
        _ => None,
    }
}

// Path in value position resolving to an item (const, static, fn value, unit variant/struct).
pub fn lower_def_path(cx: &mut Cx, path: &ast::Path, def: ModuleDef) -> Expr {
    let db = cx.db;
    let local = def
        .module(db)
        .is_some_and(|m| m.krate(db).origin(db).is_local());
    if !local {
        return std_map::lower_std_path(cx, path, def);
    }
    let qualify = |cx: &Cx, name: String| -> Expr {
        // An item declared inside a function body belongs to that body's block module.
        match def.module(cx.db).map(|m| m.nearest_non_block_module(cx.db)) {
            Some(m) if m != cx.module => {
                Expr::raw(format!("{}.{name}", module_class_from(cx.db, cx.module, m)))
            }
            _ => Expr::raw(name),
        }
    };
    if let Some(n) = cx.local_names.get(&def)
        && !matches!(def, ModuleDef::Function(_))
    {
        return Expr::raw(n.clone());
    }
    match def {
        ModuleDef::Const(c) => {
            let n = escape_keyword(
                &c.name(db)
                    .map(|n| n.as_str().to_string())
                    .unwrap_or_default(),
            );
            // Associated consts live on their type's class or the trait interface.
            if let Some(assoc) = c.as_assoc_item(db) {
                match assoc.container(db) {
                    AssocItemContainer::Impl(imp) => {
                        let owner = if imp_is_foreign(cx, imp) {
                            match foreign_impl_class(cx, imp) {
                                Some(class) => class,
                                None => cx.self_ty_java.clone(),
                            }
                        } else {
                            impl_owner_java(cx, imp)
                        };
                        let suffix = super::open::clash_suffix(cx, imp, false);
                        return Expr::raw(format!("{owner}.{n}{suffix}"));
                    }
                    AssocItemContainer::Trait(tr) => {
                        if let Some(e) = trait_const_via_value(cx, path, &n) {
                            return e;
                        }
                        if let Some(tp) = super::generics::trait_const_param(cx, path)
                            && let Some(w) = super::generics::witness_expr(
                                cx,
                                path.syntax(),
                                tp.name(db).as_str(),
                            )
                        {
                            let iface = trait_java_name(db, cx.module, tr);
                            return Expr::raw(format!(
                                "(({iface}) {}).{n}()",
                                crate::emit::render_expr(&w)
                            ));
                        }
                        // `U::PER_METER` with no `U` value in scope: Java erases `U`, so there
                        // is nothing to read the impl's constant from.
                        if let Some(q) = path.qualifier()
                            && matches!(
                                cx.sema.resolve_path(&q),
                                Some(ra_ap_hir::PathResolution::TypeParam(_))
                            )
                        {
                            return cx.unsupported(
                                path.syntax(),
                                "associated const through a type parameter with no value of that type",
                            );
                        }
                        return Expr::raw(format!("{}.{n}", trait_java_name(db, cx.module, tr)));
                    }
                }
            }
            qualify(cx, n)
        }
        ModuleDef::Static(s) => qualify(cx, escape_keyword(s.name(db).as_str())),
        ModuleDef::Function(f) => {
            if let Some((fv, _)) = super::generics::static_supplier(cx, path) {
                return fv;
            }
            if cx.supplier_fns.get(&f).is_some_and(|n| !n.is_empty()) {
                return cx.unsupported(
                    path.syntax(),
                    "function value that needs `T::default()`, `parse::<T>()`, `T::f()` or a const generic from its caller",
                );
            }
            let name = match cx.local_names.get(&def) {
                Some(n) => n.clone(),
                None => escape_keyword(f.name(db).as_str()),
            };
            // A method reference's qualifier is the type for impl methods, else the module class.
            if let Some(assoc) = f.as_assoc_item(db)
                && let AssocItemContainer::Impl(imp) = assoc.container(db)
            {
                if let Some(e) = super::into_params::converting(cx, path, f) {
                    return e;
                }
                let name = method_java_name(cx, f);
                let owner = match foreign_impl_class(cx, imp) {
                    Some(class) if imp_is_foreign(cx, imp) => class,
                    _ => impl_owner_java(cx, imp),
                };
                return Expr::raw(format!("{owner}::{name}"));
            }
            // `.map(Shape::area)`: an instance method of the trait's interface.
            if let Some(assoc) = f.as_assoc_item(db)
                && let AssocItemContainer::Trait(tr) = assoc.container(db)
                && tr.module(db).krate(db).origin(db).is_local()
                && f.self_param(db).is_some()
            {
                let owner = super::open::method_ref_owner(cx, tr)
                    .unwrap_or_else(|| trait_java_name(db, cx.module, tr));
                return Expr::raw(format!("{owner}::{name}"));
            }
            let owner = match def.module(db).map(|m| m.nearest_non_block_module(db)) {
                Some(m) if m != cx.module && m.name(db).is_some() => {
                    module_class_from(db, cx.module, m)
                }
                _ => cx.class_name.clone(),
            };
            Expr::raw(format!("{owner}::{name}"))
        }
        ModuleDef::EnumVariant(v) => {
            let e = v.parent_enum(db);
            if enum_is_plain(cx, e) {
                Expr::raw(variant_java_name(cx, v))
            } else if v.kind(db) == StructKind::Unit {
                Expr::New {
                    ty: variant_java_name(cx, v),
                    args: Vec::new(),
                }
            } else {
                let ctor = Expr::raw(format!("{}::new", variant_java_name(cx, v)));
                // As a function value it must produce the enum, not the variant record:
                // `.map(Command::Remove)` would otherwise infer `Result<Remove, ..>`.
                let fn_ty = path
                    .syntax()
                    .parent()
                    .and_then(ast::PathExpr::cast)
                    .map(|p| cx.ty(&ast::Expr::PathExpr(p)));
                match fn_ty {
                    Some(t @ Ty::Fn { .. }) if t.is_nameable() => {
                        Expr::Cast(t.java(), Box::new(ctor))
                    }
                    _ => ctor,
                }
            }
        }
        ModuleDef::Adt(Adt::Struct(s)) if cx.carried.contains_key(&s) => cx.unsupported(
            path.syntax(),
            "constructor as a function value on a struct that uses its const generic",
        ),
        ModuleDef::Adt(Adt::Struct(s)) => {
            if s.kind(db) == StructKind::Unit {
                Expr::raw(format!("{}.INSTANCE", adt_java_name(cx, Adt::Struct(s))))
            } else {
                Expr::raw(format!("{}::new", adt_java_name(cx, Adt::Struct(s))))
            }
        }
        _ => cx.unsupported(path.syntax(), "path to item"),
    }
}

// Tuple-struct / tuple-variant constructor calls `Foo(a, b)`.
pub fn lower_ctor_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    path: &ast::Path,
    args: Vec<Expr>,
    out: &mut Vec<Stmt>,
) -> Expr {
    let mut args = args;
    if path.syntax().text() == "Some"
        && let Some(a) = c.arg_list().and_then(|a| a.args().next())
        && *cx.ty(&a).strip_refs() == Ty::Unit
    {
        let done = std::mem::replace(&mut args[0], Expr::str_lit("()"));
        stmt::push_discard(cx, out, cx.line(c.syntax()), done);
    }
    if let Some(e) = std_map::lower_std_ctor(cx, c, path, &args) {
        return e;
    }
    let target = match cx.sema.resolve_path(path) {
        Some(ra_ap_hir::PathResolution::Def(ModuleDef::Adt(Adt::Struct(s)))) => {
            adt_java_name(cx, Adt::Struct(s))
        }
        Some(ra_ap_hir::PathResolution::SelfType(imp))
            if let Some(adt) = imp.self_ty(cx.db).as_adt() =>
        {
            adt_java_name(cx, adt)
        }
        Some(ra_ap_hir::PathResolution::Def(ModuleDef::EnumVariant(v))) => variant_java_name(cx, v),
        _ => return cx.unsupported(c.syntax(), "tuple struct / variant constructor"),
    };
    let ty = cx.ty(&ast::Expr::CallExpr(c.clone()));
    args.extend(super::lengths::carried_args(
        cx,
        &ast::Expr::CallExpr(c.clone()),
    ));
    Expr::New {
        ty: diamond(cx, &target, &ty),
        args,
    }
}

// Calls to `#[derive(..)]`-generated methods: rust-analyzer resolves them to a builtin impl
// that has no source node, while the generated Java method has a different name.
pub fn lower_derive_method_call(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    f: Function,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let AssocItemContainer::Impl(imp) = f.as_assoc_item(cx.db)?.container(cx.db) else {
        return None;
    };
    // Real impls have an AST; builtin derives do not.
    if imp.source(cx.db).is_some() {
        return None;
    }
    let tr = imp.trait_(cx.db)?;
    let tname = tr.name(cx.db).as_str().to_string();
    let name = m.name_ref()?.text().to_string();
    let plain_enum = imp
        .self_ty(cx.db)
        .strip_references()
        .as_adt()
        .is_some_and(|adt| adt.as_enum().is_some_and(|e| enum_is_plain(cx, e)));
    let recv = expr::lower_expr(cx, &m.receiver()?, out);
    let args = expr::call_args(cx, m, out);
    match (tname.as_str(), name.as_str()) {
        ("PartialEq", "eq") => Some(Expr::call(recv, "equals", args)),
        ("PartialEq", "ne") => Some(Expr::Unary("!", Box::new(Expr::call(recv, "equals", args)))),
        ("Ord" | "PartialOrd", "cmp") => Some(Expr::call(recv, "compareTo", args)),
        ("PartialOrd", "partial_cmp") => Some(Expr::call(
            Expr::raw("Optional"),
            "of",
            vec![Expr::call(recv, "compareTo", args)],
        )),
        ("Clone", "clone") if plain_enum => Some(recv),
        _ => None,
    }
}

// Method calls resolving to `impl LocalTrait for ForeignType`: dispatched statically.
pub fn lower_foreign_impl_call(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    f: Function,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let imp = match f.as_assoc_item(cx.db)?.container(cx.db) {
        AssocItemContainer::Impl(imp) => imp,
        AssocItemContainer::Trait(_) => return None,
    };
    if !imp_is_foreign(cx, imp) {
        return None;
    }
    let class = foreign_impl_class(cx, imp)?;
    let recv_ast = m.receiver()?;
    let recv = expr::lower_expr(cx, &recv_ast, out);
    let args = expr::call_args(cx, m, out);
    let name = method_java_name(cx, f);
    Some(Expr::static_call(
        format!("{class}.{name}"),
        std::iter::once(recv).chain(args).collect(),
    ))
}

// An operator between a std type and a user type, from the user's `impl Mul<Money> for i64`.
pub(super) fn foreign_operator_call(cx: &Cx, f: Function, l: &Expr, r: &Expr) -> Option<Expr> {
    let AssocItemContainer::Impl(imp) = f.as_assoc_item(cx.db)?.container(cx.db) else {
        return None;
    };
    if !imp.module(cx.db).krate(cx.db).origin(cx.db).is_local() || !imp_is_foreign(cx, imp) {
        return None;
    }
    let class = foreign_impl_class(cx, imp)?;
    Some(Expr::static_call(
        format!("{class}.{}", method_java_name(cx, f)),
        vec![l.clone(), r.clone()],
    ))
}

// Trait associated fns called on a concrete local type: `<Type>::method(..)`.
pub fn lower_trait_static_call(
    cx: &mut Cx,
    path: &ast::Path,
    f: Function,
    args: Vec<Expr>,
) -> Option<Expr> {
    let qualifier = path.qualifier()?;
    let owner = if qualifier.syntax().text().to_string() == "Self" {
        cx.self_ty_java.clone()
    } else {
        let Some(ra_ap_hir::PathResolution::Def(ModuleDef::Adt(adt))) =
            cx.sema.resolve_path(&qualifier)
        else {
            return None;
        };
        if !adt.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
            return None;
        }
        adt_java_name(cx, adt)
    };
    let name = escape_keyword(f.name(cx.db).as_str());
    // `Default::default` has no impl method; the derived one is `default_`.
    let name = if name == "default" {
        "default_".to_string()
    } else {
        name
    };
    Some(Expr::static_call(format!("{owner}.{name}"), args))
}

pub fn lower_foreign_static_call(
    cx: &mut Cx,
    imp: Impl,
    name: &str,
    args: Vec<Expr>,
) -> Option<Expr> {
    let _ = cx;
    if !imp_is_foreign(cx, imp) {
        return None;
    }
    let class = foreign_impl_class(cx, imp)?;
    Some(Expr::static_call(format!("{class}.{name}"), args))
}

// Whether `e` names a `&mut` cell (one-element array).
pub fn is_cell(cx: &Cx, e: &ast::Expr) -> bool {
    let _ = (cx, e);
    false
}

// --- consts ------------------------------------------------------------------------------

// A trait's associated const read through a type parameter (`A::LEGS`) has no static owner in
// Java, so the trait declares an accessor method of the same name that each impl answers.
fn const_accessor(cx: &mut Cx, c: &ast::Const, trait_name: &str, in_trait: bool) -> Option<Member> {
    let rust_name = c.name()?.text().to_string();
    if cx.generic_consts.is_none() {
        cx.generic_consts = Some(generic_const_reads(cx));
    }
    if !cx
        .generic_consts
        .as_ref()
        .unwrap()
        .contains(&(trait_name.to_string(), rust_name.clone()))
    {
        return None;
    }
    let name = escape_keyword(&rust_name);
    let ty = cx.type_ref(&c.ty()?).java();
    let text = match (in_trait, c.body().is_some()) {
        (true, false) => format!("{ty} {name}();"),
        (true, true) => format!("default {ty} {name}() {{ return {name}; }}"),
        (false, _) => format!("public {ty} {name}() {{ return {name}; }}"),
    };
    Some(Member::Raw {
        line: cx.line(c.syntax()),
        text,
    })
}

// Trait consts some code reads as `A::NAME` / `Self::NAME`, as `(trait, const)` names.
fn generic_const_reads(cx: &Cx) -> std::collections::HashSet<(String, String)> {
    use ra_ap_hir::PathResolution;
    let mut found = std::collections::HashSet::new();
    for module in crate::frontend::package_modules(cx.db) {
        let src = module.definition_source(cx.db);
        if !matches!(src.value, ra_ap_hir::ModuleSource::SourceFile(_)) {
            continue;
        }
        let root = cx.sema.parse(src.file_id.original_file(cx.db));
        // Expanded: the read is often a `format!` argument.
        for path in cx
            .expanded_descendants(root.syntax())
            .into_iter()
            .filter_map(ast::Path::cast)
        {
            let Some(q) = path.qualifier() else { continue };
            if !matches!(
                cx.sema.resolve_path(&q),
                Some(PathResolution::TypeParam(_) | PathResolution::SelfType(_))
            ) {
                continue;
            }
            if let Some(PathResolution::Def(ModuleDef::Const(c))) = cx.sema.resolve_path(&path)
                && let Some(assoc) = c.as_assoc_item(cx.db)
                && let AssocItemContainer::Trait(tr) = assoc.container(cx.db)
                && let Some(n) = c.name(cx.db)
            {
                found.insert((tr.name(cx.db).as_str().to_string(), n.as_str().to_string()));
            }
        }
    }
    found
}

// `A::LEGS` / `Self::LEGS` for a trait const: the accessor on a value of that type in scope.
fn trait_const_via_value(cx: &Cx, path: &ast::Path, name: &str) -> Option<Expr> {
    use ra_ap_hir::PathResolution;
    let qualifier = path.qualifier()?;
    match cx.sema.resolve_path(&qualifier)? {
        // Inside the trait, `Self` is its implicit type parameter.
        PathResolution::TypeParam(tp) if tp.name(cx.db).as_str() == "Self" => {
            Some(Expr::raw(match &cx.static_self {
                Some(owner) => format!("{owner}.{name}"),
                None => format!("this.{name}()"),
            }))
        }
        PathResolution::TypeParam(tp) => {
            let f = cx.enclosing_fn(path.syntax())?;
            let f = ast::Fn::cast(f)?;
            let wanted = tp.name(cx.db).as_str().to_string();
            for p in f.param_list()?.params() {
                if let Some(ast::Pat::IdentPat(ip)) = p.pat()
                    && matches!(cx.pat_ty(&ast::Pat::IdentPat(ip.clone())).strip_refs(), Ty::Param(n) if *n == wanted)
                {
                    let java = cx.lookup(ip.name()?.text().as_ref());
                    return Some(Expr::raw(format!("{java}.{name}()")));
                }
            }
            None
        }
        PathResolution::SelfType(_) => Some(Expr::raw(format!("this.{name}()"))),
        _ => None,
    }
}

fn lower_const(
    cx: &mut Cx,
    name: Option<ast::Name>,
    ty: Option<ast::Type>,
    body: Option<ast::Expr>,
    node: &SyntaxNode,
) -> Option<Member> {
    let def = match ast::Const::cast(node.clone()) {
        Some(c) => cx.sema.to_def(&c).map(ModuleDef::Const),
        None => ast::Static::cast(node.clone())
            .and_then(|s| cx.sema.to_def(&s))
            .map(ModuleDef::Static),
    };
    let own = def.and_then(|d| cx.local_names.get(&d).cloned());
    let name = own.unwrap_or(name?.text().to_string());
    // `static N: AtomicU64`: the one-element array its initializer builds.
    let cell = ast::Static::cast(node.clone())
        .and_then(|st| cx.sema.to_def(&st))
        .and_then(|st| super::std_map::ptr::array_cell(cx, &st.ty(cx.db)));
    // rust-analyzer doesn't resolve every type written in a `static`.
    let ty = match ast::Static::cast(node.clone()).and_then(|st| cx.sema.to_def(&st)) {
        Some(st) => cx.item_ty(ModuleDef::Static(st), cx.convert(&st.ty(cx.db))),
        None => ty.map(|t| cx.type_ref(&t)).unwrap_or(Ty::Other("?".into())),
    };
    let body = body?;
    let saved = cx.save_method_state();
    cx.enter_method();
    let mut pre = Vec::new();
    let v = super::expr::lower_expr(cx, &body, &mut pre);
    cx.restore_method_state(saved);
    if !pre.is_empty() {
        cx.unsupported(node, "const initializer with statements");
    }
    Some(Member::Field {
        line: cx.line(node),
        text: format!(
            "static final {} {} = {};",
            match cell {
                Some(_) => Ty::CellArray(Box::new(super::std_map::ptr::kept(ty))).java(),
                None => ty.java(),
            },
            escape_keyword(&name),
            crate::emit::render_expr(&v)
        ),
    })
}

// `thread_local! { static X: T = init; }`: the program has one thread, so `X` is a plain static
// field; an initializer with statements runs in a `static { }` block on its own lines.
fn lower_thread_local(cx: &mut Cx, mc: &ast::MacroCall, members: &mut Vec<Member>) {
    let Some(tt) = mc.token_tree() else { return };
    let text = tt.syntax().text().to_string();
    let base = tt.syntax().text_range().start() + ra_ap_syntax::TextSize::from(1);
    let parsed =
        ast::SourceFile::parse(&text[1..text.len() - 1], ra_ap_syntax::Edition::Edition2024);
    for item in parsed.tree().items() {
        let ast::Item::Static(s) = item else {
            cx.unsupported(mc.syntax(), "`thread_local!` item other than a static");
            continue;
        };
        let (Some(name), Some(body)) = (s.name(), s.body()) else {
            continue;
        };
        // The typed copy of the initializer lives in the macro expansion.
        let squash =
            |e: &SyntaxNode| -> String { e.text().to_string().split_whitespace().collect() };
        let want = squash(body.syntax());
        let init = body.syntax().first_token().and_then(|first| {
            let at = base + first.text_range().start();
            let orig = mc.syntax().token_at_offset(at).right_biased()?;
            cx.sema.descend_into_macros(orig).into_iter().find_map(|t| {
                t.parent_ancestors()
                    .filter_map(ast::Expr::cast)
                    .find(|e| squash(e.syntax()) == want)
            })
        });
        let Some(init) = init else {
            cx.unsupported(mc.syntax(), "`thread_local!` initializer");
            continue;
        };
        lower_static_init(cx, &escape_keyword(&name.text()), &init, members);
    }
}

// Java type where `Cell<T>` parts are their `T[]` arrays (the type model erases `Cell`).
fn java_type_with_cells<'db>(cx: &Cx<'_, 'db>, t: &ra_ap_hir::Type<'db>, boxed: bool) -> String {
    if let Some(inner) = super::std_map::ptr::array_cell(cx, t) {
        return format!("{}[]", inner.java());
    }
    let fields = t.tuple_fields(cx.db);
    match fields.len() {
        2 => format!(
            "Map.Entry<{}, {}>",
            java_type_with_cells(cx, &fields[0], true),
            java_type_with_cells(cx, &fields[1], true)
        ),
        _ => {
            let ty = cx.convert(t);
            if boxed { ty.boxed() } else { ty.java() }
        }
    }
}

fn lower_static_init(cx: &mut Cx, name: &str, init: &ast::Expr, members: &mut Vec<Member>) {
    let ty = cx.ty(init);
    let line = cx.line(init.syntax());
    let saved = cx.save_method_state();
    cx.enter_method();
    let mut stmts = Vec::new();
    let (value, value_line) = match init {
        ast::Expr::BlockExpr(b)
            if b.stmt_list()
                .is_some_and(|l| l.statements().next().is_some()) =>
        {
            let list = b.stmt_list().unwrap();
            for s in list.statements() {
                stmt::lower_stmt(cx, &s, &mut stmts);
            }
            match list.tail_expr() {
                Some(t) => (
                    super::expr::lower_expr(cx, &t, &mut stmts),
                    cx.line(t.syntax()),
                ),
                None => (Expr::raw("null"), cx.end_line(init.syntax())),
            }
        }
        _ => (super::expr::lower_expr(cx, init, &mut stmts), line),
    };
    cx.restore_method_state(saved);
    // Statics initialize in order, so the reader must be declared above the block using it.
    if let Some(i) = cx.file_trailer.iter().position(|t| t.contains(" STDIN = ")) {
        let text = cx.file_trailer.remove(i);
        cx.stdin_hoisted = true;
        members.push(Member::Field { line, text });
    }
    let ty_java = match cx.sema.type_of_expr(init) {
        Some(t) => java_type_with_cells(cx, &t.original, false),
        None => ty.java(),
    };
    if stmts.is_empty() {
        let text = format!(
            "static final {ty_java} {name} = {};",
            crate::emit::render_expr(&value)
        );
        members.push(Member::Field { line, text });
        return;
    }
    members.push(Member::Field {
        line,
        text: format!("static final {ty_java} {name};"),
    });
    stmts.push(Stmt::new(
        value_line,
        StmtKind::Expr(Expr::Assign(
            Box::new(Expr::name(name)),
            "=",
            Box::new(value),
        )),
    ));
    members.push(Member::Method(Method {
        line,
        header: "static".into(),
        body: Some(crate::jir::Block {
            stmts,
            close_line: cx.end_line(init.syntax()),
        }),
    }));
}

// --- generics ----------------------------------------------------------------------------

fn generic_param_decls(
    cx: &mut Cx,
    list: Option<ast::GenericParamList>,
    where_clause: Option<ast::WhereClause>,
) -> Vec<String> {
    let Some(list) = list else { return Vec::new() };
    let mut extra: Vec<(String, Vec<ast::TypeBound>)> = Vec::new();
    if let Some(wc) = where_clause {
        for pred in wc.predicates() {
            let Some(ast::Type::PathType(pt)) = pred.ty() else {
                continue;
            };
            let Some(path) = pt.path() else { continue };
            let name = path.syntax().text().to_string();
            let bounds = pred
                .type_bound_list()
                .map(|b| b.bounds().collect())
                .unwrap_or_default();
            extra.push((name, bounds));
        }
    }
    let mut out = Vec::new();
    for p in list.generic_params() {
        let ast::GenericParam::TypeParam(tp) = p else {
            continue;
        };
        let name = tp.name().map(|n| n.text().to_string()).unwrap_or_default();
        // `A: AsRef<[T]>` is spelled `List<T>` where it's used.
        if crate::frontend::as_ref_target(&tp).is_some() {
            continue;
        }
        if cx.sema.to_def(&tp).is_some_and(|p| {
            super::into_params::target(cx.sema, cx.module, p).is_some()
                || super::writers::is_param(cx.db, p)
        }) {
            continue;
        }
        // `I: Iterator` stands for its item type; with `Item = T` it is just `Stream<T>`.
        let iter = cx
            .sema
            .to_def(&tp)
            .and_then(|p| super::iter_params::of(cx.db, &p.ty(cx.db)));
        if iter.as_ref().is_some_and(|p| p.fixed.is_some()) {
            continue;
        }
        let mut bounds: Vec<String> = Vec::new();
        let loose = cx.sema.to_def(&tp).is_some_and(|p| {
            matches!(p.parent(cx.db), ra_ap_hir::GenericDef::Function(_))
                && super::bounds::unbounded(cx, p)
        });
        if let Some(bl) = tp.type_bound_list() {
            for b in bl.bounds() {
                if let Some(s) = bound_java(cx, &b, &name) {
                    bounds.push(s);
                }
            }
        }
        for (pname, preds) in &extra {
            // `I::Item: Ord` bounds the item, which is what `I` is in Java.
            let of_item = pname.starts_with(&format!("{name}::Item"))
                || pname.starts_with(&format!("<{name} as ")) && pname.ends_with(">::Item");
            if *pname == name && iter.is_none() || of_item {
                for b in preds {
                    if let Some(s) = bound_java(cx, b, &name)
                        && !bounds.contains(&s)
                    {
                        bounds.push(s);
                    }
                }
            }
        }
        bounds.retain(|b| !(loose && b.starts_with("Comparable<")));
        let own = tp.type_bound_list().into_iter().flat_map(|l| l.bounds());
        let wheres = extra.iter().filter(|(n, _)| *n == name);
        let all: Vec<_> = own.chain(wheres.flat_map(|(_, b)| b.clone())).collect();
        let assocs = assoc_params(cx, &all, &name);
        if bounds.is_empty() {
            out.push(name);
        } else {
            out.push(format!("{name} extends {}", bounds.join(" & ")));
        }
        out.extend(assocs);
    }
    out
}

// `Item`, bounded by a method's `where Self::Item: Ord`.
pub(super) fn item_param(cx: &mut Cx, where_clause: Option<ast::WhereClause>) -> String {
    let mut bounds = Vec::new();
    for pred in where_clause.into_iter().flat_map(|w| w.predicates()) {
        if pred.ty().is_some_and(|t| t.syntax().text() == "Self::Item") {
            for b in pred.type_bound_list().into_iter().flat_map(|l| l.bounds()) {
                bounds.extend(bound_java(cx, &b, "Item"));
            }
        }
    }
    if bounds.is_empty() {
        "Item".into()
    } else {
        format!("Item extends {}", bounds.join(" & "))
    }
}

fn supertrait_java(cx: &Cx, b: &ast::TypeBound) -> Option<String> {
    let ast::Type::PathType(pt) = b.ty()? else {
        return None;
    };
    match cx.sema.resolve_path(&pt.path()?)? {
        ra_ap_hir::PathResolution::Def(ModuleDef::Trait(tr))
            if tr.module(cx.db).krate(cx.db).origin(cx.db).is_local() =>
        {
            let name = trait_java_name(cx.db, cx.module, tr);
            let typed = super::open::self_typed(cx.db, tr);
            Some(if typed { format!("{name}<Self>") } else { name })
        }
        _ => None,
    }
}

// `P: Policy<K, Out = i32>`: its arguments and associated types; one not given is the method's own `POut`.
fn bound_args(cx: &Cx, b: &ast::TypeBound, tr: Trait, param: &str) -> Option<Vec<String>> {
    if super::open::self_typed(cx.db, tr) {
        return None;
    }
    let mut args = Vec::new();
    for a in bound_generics(b) {
        match a {
            ast::GenericArg::TypeArg(t) => args.push(cx.type_ref(&t.ty()?).boxed()),
            ast::GenericArg::AssocTypeArg(_) | ast::GenericArg::LifetimeArg(_) => {}
            ast::GenericArg::ConstArg(_) => return None,
        }
    }
    for (name, given, _) in bound_assocs(cx, b, tr) {
        args.push(match given {
            Some(t) => cx.type_ref(&t).boxed(),
            None if on_own_param(cx, b, tr, param) => format!("{param}{name}"),
            None => return None,
        });
    }
    (!args.is_empty()).then_some(args)
}

fn bound_generics(b: &ast::TypeBound) -> Vec<ast::GenericArg> {
    use ast::HasGenericArgs;
    let Some(ast::Type::PathType(pt)) = b.ty() else {
        return Vec::new();
    };
    let list = pt
        .path()
        .and_then(|p| p.segment())
        .and_then(|s| s.generic_arg_list());
    list.into_iter().flat_map(|l| l.generic_args()).collect()
}

// Each associated type of `tr`: its name, what the bound says it is, and its declaration.
fn bound_assocs(
    cx: &Cx,
    b: &ast::TypeBound,
    tr: Trait,
) -> Vec<(String, Option<ast::Type>, ra_ap_hir::TypeAlias)> {
    let given = bound_generics(b);
    let items = tr.items(cx.db).into_iter();
    items
        .filter_map(|i| match i {
            ra_ap_hir::AssocItem::TypeAlias(a) => Some(a),
            _ => None,
        })
        .map(|a| {
            let name = a.name(cx.db).as_str().to_string();
            let ty = given.iter().find_map(|g| match g {
                ast::GenericArg::AssocTypeArg(g) if g.name_ref()?.text() == name.as_str() => g.ty(),
                _ => None,
            });
            (name, ty, a)
        })
        .collect()
}

// Whether `b` bounds a type parameter that a function declares (see `frontend::has_fn_assocs`).
fn on_own_param(cx: &Cx, b: &ast::TypeBound, tr: Trait, param: &str) -> bool {
    let Some(f) = b
        .syntax()
        .ancestors()
        .take_while(|n| !ast::BlockExpr::can_cast(n.kind()))
        .find_map(ast::Fn::cast)
    else {
        return false;
    };
    f.generic_param_list()
        .into_iter()
        .flat_map(|l| l.generic_params())
        .filter_map(|p| match p {
            ast::GenericParam::TypeParam(tp) => cx.sema.to_def(&tp),
            _ => None,
        })
        .any(|p| p.name(cx.db).as_str() == param && crate::frontend::has_fn_assocs(cx.db, p, tr))
}

// `GNode extends Comparable<GNode>` for `G: Graph` with `type Node: Ord`.
fn assoc_params(cx: &mut Cx, bounds: &[ast::TypeBound], param: &str) -> Vec<String> {
    let mut out = Vec::new();
    for b in bounds {
        let Some(tr) = bound_trait(cx, b).filter(|t| on_own_param(cx, b, *t, param)) else {
            continue;
        };
        for (name, given, alias) in bound_assocs(cx, b, tr) {
            if given.is_none() {
                out.push(assoc_decl(cx, alias, &format!("{param}{name}")));
            }
        }
    }
    out
}

fn assoc_decl(cx: &mut Cx, alias: ra_ap_hir::TypeAlias, name: &str) -> String {
    let list = cx
        .sema
        .source(alias)
        .and_then(|s| s.value.type_bound_list());
    let bounds: Vec<ast::TypeBound> = list.into_iter().flat_map(|l| l.bounds()).collect();
    let bounds: Vec<String> = bounds
        .iter()
        .filter_map(|b| bound_java(cx, b, name))
        .collect();
    match bounds.is_empty() {
        true => name.to_string(),
        false => format!("{name} extends {}", bounds.join(" & ")),
    }
}

// `impl<K, P: Policy<K>> Cache<K, P>`: Java states bounds on the class, so only those the impl calls.
fn impl_bounds(cx: &mut Cx, adt: Option<Adt>, impls: &[&ast::Impl], decls: &mut [String]) {
    let Some(adt) = adt else { return };
    let own: Vec<String> = ra_ap_hir::GenericDef::from(adt)
        .type_or_const_params(cx.db)
        .into_iter()
        .filter_map(|p| p.as_type_param(cx.db))
        .map(|p| p.name(cx.db).as_str().to_string())
        .collect();
    for imp in impls {
        let Some(self_ty) = imp.self_ty().and_then(|t| cx.sema.resolve_type(&t)) else {
            continue;
        };
        // This impl's name for each parameter of the type.
        let names: Vec<Option<String>> = self_ty
            .type_arguments()
            .map(|a| Some(a.as_type_param(cx.db)?.name(cx.db).as_str().to_string()))
            .collect();
        let mut params = param_bounds(imp);
        params.retain(|(_, b)| {
            b.iter()
                .any(|b| bound_trait(cx, b).is_some_and(|t| is_crate(cx, t)))
        });
        if params.is_empty() {
            continue;
        }
        let used = called_traits(cx, imp);
        let diags = cx.diags.len();
        for (p, bounds) in params {
            let Some(at) = names.iter().position(|n| n.as_deref() == Some(&p)) else {
                continue;
            };
            let Some(decl) = own.get(at).and_then(|n| decls.iter_mut().find(|d| *d == n)) else {
                continue;
            };
            let mut java = Vec::new();
            for b in bounds {
                if bound_trait(cx, &b).is_some_and(|t| used.contains(&t)) {
                    java.extend(bound_java(cx, &b, &p).map(|b| renamed(&b, &names, &own)));
                    cx.crate_params.insert(own[at].clone());
                }
            }
            if !java.is_empty() {
                *decl = format!("{decl} extends {}", java.join(" & "));
            }
        }
        cx.diags.truncate(diags);
    }
}

fn is_crate(cx: &Cx, t: Trait) -> bool {
    t.module(cx.db).krate(cx.db).origin(cx.db).is_local()
}

fn bound_trait(cx: &Cx, b: &ast::TypeBound) -> Option<Trait> {
    let ast::Type::PathType(pt) = b.ty()? else {
        return None;
    };
    match cx.sema.resolve_path(&pt.path()?)? {
        ra_ap_hir::PathResolution::Def(ModuleDef::Trait(t)) => Some(t),
        _ => None,
    }
}

// Each type parameter of an impl with its bounds, `where` clauses included.
fn param_bounds(imp: &ast::Impl) -> Vec<(String, Vec<ast::TypeBound>)> {
    let list = |l: Option<ast::TypeBoundList>| l.into_iter().flat_map(|l| l.bounds()).collect();
    let mut out: Vec<(String, Vec<ast::TypeBound>)> = Vec::new();
    for p in imp
        .generic_param_list()
        .into_iter()
        .flat_map(|l| l.generic_params())
    {
        if let ast::GenericParam::TypeParam(tp) = p
            && let Some(n) = tp.name()
        {
            out.push((n.text().to_string(), list(tp.type_bound_list())));
        }
    }
    for w in imp.where_clause().into_iter().flat_map(|w| w.predicates()) {
        let name = w.ty().map(|t| t.syntax().text().to_string());
        if let Some((_, b)) = out.iter_mut().find(|(n, _)| Some(n) == name.as_ref()) {
            b.extend(list(w.type_bound_list()));
        }
    }
    out
}

// The crate's traits whose methods an impl's body calls on a type parameter.
fn called_traits(cx: &Cx, imp: &ast::Impl) -> Vec<Trait> {
    use ra_ap_hir::AsAssocItem;
    let mut out = Vec::new();
    for n in cx.expanded_descendants(imp.syntax()) {
        let f = if let Some(m) = ast::MethodCallExpr::cast(n.clone()) {
            cx.sema.resolve_method_call(&m)
        } else if let Some(p) = ast::PathExpr::cast(n) {
            match p.path().and_then(|p| cx.sema.resolve_path(&p)) {
                Some(ra_ap_hir::PathResolution::Def(ModuleDef::Function(f))) => Some(f),
                _ => None,
            }
        } else {
            None
        };
        if let Some(t) = f
            .and_then(|f| f.as_assoc_item(cx.db))
            .and_then(|i| i.container_trait(cx.db))
            && is_crate(cx, t)
        {
            out.push(t);
        }
    }
    out
}

// An impl's names for the type's parameters, as the type's own.
fn renamed(text: &str, from: &[Option<String>], to: &[String]) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let end = match word(c) {
            true => rest.find(|c| !word(c)).unwrap_or(rest.len()),
            false => c.len_utf8(),
        };
        let part = &rest[..end];
        let at = from.iter().position(|f| f.as_deref() == Some(part));
        out.push_str(at.and_then(|i| to.get(i)).map_or(part, String::as_str));
        rest = &rest[end..];
    }
    out
}

fn bound_java(cx: &mut Cx, b: &ast::TypeBound, param: &str) -> Option<String> {
    if b.question_mark_token().is_some() {
        return None;
    }
    let ast::Type::PathType(pt) = b.ty()? else {
        return None;
    };
    let path = pt.path()?;
    let name = path.segment()?.name_ref()?.text().to_string();
    if name == "Sized" {
        return None;
    }
    if let Some(ra_ap_hir::PathResolution::Def(ModuleDef::Trait(tr))) = cx.sema.resolve_path(&path)
    {
        if tr.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
            return match super::open::kind(cx.db, tr) {
                super::open::Kind::Closed => {
                    cx.crate_params.insert(param.to_string());
                    let name = trait_java_name(cx.db, cx.module, tr);
                    let typed = super::open::only_self_typed(cx.db, tr);
                    Some(if typed {
                        format!("{name}<{param}>")
                    } else if let Some(args) = bound_args(cx, b, tr, param) {
                        format!("{name}<{}>", args.join(", "))
                    } else {
                        name
                    })
                }
                super::open::Kind::Unsupported(what) => {
                    cx.unsupported(b.syntax(), what);
                    None
                }
                _ => None,
            };
        }
    }
    match name.as_str() {
        "Ord" | "PartialOrd" => Some(format!("Comparable<{param}>")),
        _ => None,
    }
}

fn member_line(m: &Member) -> u32 {
    match m {
        Member::Field { line, .. } | Member::Raw { line, .. } => *line,
        Member::Method(m) => m.line,
        Member::Class(c) => c.line,
    }
}

// `#[test]` / `#[cfg(test)]` items never reach the binary (and RA leaves their macros unexpanded).
fn is_test_only(item: &ast::Item) -> bool {
    // By text: this RA parses `cfg(..)` as its own meta kind, not a plain call.
    item.attrs().any(|a| {
        let meta: String = a
            .meta()
            .map(|m| m.syntax().text().to_string())
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        meta == "test" || meta == "cfg(test)"
    })
}

// --- derives -----------------------------------------------------------------------------

// Simple mode: types with `#[derive(Debug)]` and neither a Display nor a manual Debug impl print
// their Debug text from `toString()`, so `{:?}` (and a list of them) needs no `debug()`.
pub fn debug_to_string_types(roots: &[SyntaxNode]) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    for n in roots.iter().flat_map(|r| r.descendants()) {
        let (name, derives) = if let Some(s) = ast::Struct::cast(n.clone()) {
            (s.name(), derives_of(&s))
        } else if let Some(e) = ast::Enum::cast(n.clone()) {
            (e.name(), derives_of(&e))
        } else {
            continue;
        };
        if let Some(name) = name
            && derives.iter().any(|d| d == "Debug")
        {
            out.insert(escape_keyword(name.text().as_ref()));
        }
    }
    // Their interface declares `debug()`.
    let with_debug: std::collections::HashSet<String> = roots
        .iter()
        .flat_map(|r| r.descendants())
        .filter_map(ast::Trait::cast)
        .filter(has_debug_bound)
        .filter_map(|t| Some(t.name()?.text().to_string()))
        .collect();
    for imp in roots
        .iter()
        .flat_map(|r| r.descendants())
        .filter_map(ast::Impl::cast)
    {
        let fmt_trait = imp
            .trait_()
            .map(|t| t.syntax().text().to_string())
            .is_some_and(|t| {
                let bare = t.split('<').next().unwrap_or(&t);
                t.ends_with("Display")
                    || t.ends_with("Debug")
                    || with_debug.contains(bare.rsplit("::").next().unwrap_or(bare))
            });
        let self_name = imp.self_ty().and_then(|t| match t {
            ast::Type::PathType(p) => p
                .path()?
                .segment()?
                .name_ref()
                .map(|n| n.text().to_string()),
            _ => None,
        });
        if fmt_trait && let Some(n) = self_name {
            out.remove(&escape_keyword(&n));
        }
    }
    out
}

// Whether `ty` is such a type (see `debug_to_string_types`).
pub fn debug_via_to_string(cx: &Cx, ty: &Ty) -> bool {
    match ty.strip_refs() {
        Ty::Adt { java, .. } => cx
            .debug_to_string
            .contains(java.rsplit('.').next().unwrap_or(java)),
        _ => false,
    }
}

pub(super) fn derives_clone(cx: &Cx, adt: Adt) -> bool {
    let has = |list: Vec<String>| list.iter().any(|d| d == "Clone");
    match adt {
        Adt::Enum(e) => cx.sema.source(e).is_some_and(|s| has(derives_of(&s.value))),
        Adt::Struct(s) => cx.sema.source(s).is_some_and(|s| has(derives_of(&s.value))),
        Adt::Union(_) => false,
    }
}

fn derives_of(item: &impl HasAttrs) -> Vec<String> {
    let mut out = Vec::new();
    for attr in item.attrs() {
        let Some((name, tree)) = attr.as_simple_call() else {
            continue;
        };
        if name != "derive" {
            continue;
        }
        let text = tree.syntax().text().to_string();
        let inner = text.trim().trim_start_matches('(').trim_end_matches(')');
        for part in inner.split(',') {
            let seg = part.trim().rsplit("::").next().unwrap_or("").trim();
            if !seg.is_empty() {
                out.push(seg.to_string());
            }
        }
    }
    out
}

fn derive_methods(
    cx: &mut Cx,
    node: &SyntaxNode,
    name: &str,
    generic_decls: &[String],
    kind: StructKind,
    fields: &[FieldInfo],
    derives: &[String],
    is_struct: bool,
    // The type whose Debug this is (the enum, for a variant record).
    debug_owner: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    let has = |d: &str| derives.iter().any(|x| x == d);
    let debug_name = if cx.debug_to_string.contains(debug_owner) {
        "toString"
    } else {
        "debug"
    };
    // Data-enum variants are Java records: their implicit equals/hashCode is component-wise,
    // which matches Rust's derive unless a component is a float (records compare bits).
    let record = !is_struct;
    let by_value = |f: &FieldInfo| !f.ty.is_float() && !matches!(f.ty, Ty::CellArray(_));
    let record_safe = record && fields.iter().all(by_value);
    let (all, fields) = (fields, visible_fields(fields));
    let fields = fields.as_slice();
    if all.len() != fields.len() && has("Default") {
        cx.unsupported(
            node,
            "`derive(Default)` on a struct that uses its const generic",
        );
    }
    if has("Debug") {
        out.push(debug_method(cx, name, kind, fields, debug_name));
    }
    if has("Clone") {
        let generics = wrap_generics(generic_decls);
        let copiers = super::copies::clone_params(cx, node).join(", ");
        out.push(match kind {
            StructKind::Unit if is_struct => {
                format!("public {name} clone({copiers}) {{ return INSTANCE; }}")
            }
            _ if record && fields.iter().all(|f| f.shallow_clone) => {
                format!("public {name}{generics} clone({copiers}) {{ return this; }}")
            }
            _ => {
                let args: Vec<String> = all
                    .iter()
                    .map(|f| {
                        let v = format!("this.{}", f.name);
                        let ty = f.ast.as_ref().and_then(|t| cx.sema.resolve_type(t));
                        match ty {
                            // An `Rc` field is shared, whatever it holds.
                            _ if f.shallow_clone => v,
                            Some(t) if super::copies::deep(cx, &t) => {
                                crate::emit::render_expr(&super::copies::copy(cx, Expr::raw(v), &t))
                            }
                            _ if f.plain_enum => v,
                            _ => clone_value(&f.ty, &v),
                        }
                    })
                    .collect();
                format!(
                    "public {name}{generics} clone({copiers}) {{ return new {name}({}); }}",
                    args.join(", ")
                )
            }
        });
    }
    if (has("PartialEq") || has("Eq")) && !record_safe {
        out.push(equals_method(name, fields));
    }
    if has("Hash") && !record_safe {
        out.push(hash_method(fields));
    }
    if has("Ord") || has("PartialOrd") {
        out.push(compare_method(cx, node, name, generic_decls, fields));
    }
    if is_struct && has("Default") {
        out.push(default_method(cx, name, generic_decls, kind, fields));
    }
    out
}

// The `#[default]` variant of an enum deriving Default.
fn default_variant(e: &ast::Enum) -> Option<String> {
    let v = e.variant_list()?.variants().find(|v| {
        v.attrs()
            .any(|a| a.syntax().text().to_string().replace(' ', "") == "#[default]")
    })?;
    Some(escape_keyword(&v.name()?.text().to_string()))
}

fn this_field(f: &FieldInfo) -> Expr {
    Expr::Field(Box::new(Expr::raw("this")), f.name.clone())
}

enum DebugSeg {
    Lit(String),
    Val(Expr),
}

fn debug_method(
    cx: &mut Cx,
    name: &str,
    kind: StructKind,
    fields: &[FieldInfo],
    method: &str,
) -> String {
    // Debug prints the Rust name, not the escaped class name (`List_`).
    let name = match name.strip_suffix('_') {
        Some(rust) if escape_keyword(rust) == name => rust,
        _ => name,
    };
    let mut segs: Vec<DebugSeg> = Vec::new();
    let mut lit = String::new();
    match kind {
        StructKind::Unit => lit.push_str(name),
        StructKind::Record if fields.is_empty() => lit.push_str(name),
        StructKind::Tuple => {
            lit.push_str(&format!("{name}("));
            for (i, f) in fields.iter().enumerate() {
                if i > 0 {
                    lit.push_str(", ");
                }
                segs.push(DebugSeg::Lit(std::mem::take(&mut lit)));
                segs.push(DebugSeg::Val(debug_field(cx, f)));
            }
            lit.push(')');
        }
        StructKind::Record => {
            lit.push_str(&format!("{name} {{ "));
            for (i, f) in fields.iter().enumerate() {
                if i > 0 {
                    lit.push_str(", ");
                }
                lit.push_str(&format!("{}: ", f.name));
                segs.push(DebugSeg::Lit(std::mem::take(&mut lit)));
                segs.push(DebugSeg::Val(debug_field(cx, f)));
            }
            lit.push_str(" }");
        }
    }
    segs.push(DebugSeg::Lit(lit));
    let mut expr = str_concat(
        segs.iter()
            .map(|s| match s {
                DebugSeg::Lit(t) => Expr::str_lit(t),
                DebugSeg::Val(e) => e.clone(),
            })
            .collect(),
    );
    // `String.formatted` beats `+` once there are enough fields to pay for the varargs form.
    if fields.len() >= 3 {
        let template: String = segs
            .iter()
            .map(|s| match s {
                DebugSeg::Lit(t) => t.clone(),
                DebugSeg::Val(_) => "%s".to_string(),
            })
            .collect();
        let args: Vec<Expr> = segs
            .iter()
            .filter_map(|s| match s {
                DebugSeg::Val(e) => Some(e.clone()),
                DebugSeg::Lit(_) => None,
            })
            .collect();
        let formatted = Expr::call(Expr::str_lit(&template), "formatted", args);
        if crate::emit::render_expr(&formatted).len() < crate::emit::render_expr(&expr).len() {
            expr = formatted;
        }
    }
    format!(
        "public String {method}() {{ return {}; }}",
        crate::emit::render_expr(&expr)
    )
}

// `debug_value` is a String except where Java's `+` would stringify it anyway.
fn debug_is_string(ty: &Ty) -> bool {
    match ty.strip_refs() {
        Ty::Int(i) => wide_unsigned(*i),
        Ty::Bool => false,
        Ty::Vec(t) => !crate::lower::fmt::debug_is_to_string(t),
        _ => true,
    }
}

// Debug text that must itself be a String, e.g. as a lambda body (not a `+` operand).
fn debug_string(cx: &mut Cx, ty: &Ty, v: Expr, depth: usize) -> Expr {
    let e = debug_value(cx, ty, v, depth);
    if debug_is_string(ty) {
        e
    } else {
        Expr::bin(Expr::str_lit(""), "+", e)
    }
}

// These need masking or an unsigned conversion, which `fmt::debug` supplies.
fn wide_unsigned(i: Int) -> bool {
    i.wraps()
}

pub fn debug_value(cx: &mut Cx, ty: &Ty, v: Expr, depth: usize) -> Expr {
    if let Some(e) = crate::lower::fmt::std_error_debug(cx, v.clone(), ty) {
        return e;
    }
    match ty.strip_refs() {
        Ty::Str | Ty::Char => crate::lower::fmt::debug(cx, v, ty),
        Ty::Adt { .. } if crate::lower::items::debug_via_to_string(cx, ty) => {
            Expr::call(Expr::raw("String"), "valueOf", vec![v])
        }
        Ty::Adt { .. } => Expr::call(v, "debug", vec![]),
        Ty::Option(inner) => {
            let x = format!("x{depth}");
            let body = str_concat(vec![
                Expr::str_lit("Some("),
                debug_value(cx, inner, Expr::name(&x), depth + 1),
                Expr::str_lit(")"),
            ]);
            let mapped = Expr::call(
                v,
                "map",
                vec![Expr::Lambda {
                    params: vec![x],
                    body: crate::jir::LambdaBody::Expr(Box::new(body)),
                }],
            );
            Expr::call(mapped, "orElse", vec![Expr::str_lit("None")])
        }
        Ty::Vec(inner) => debug_seq(cx, v, inner, depth, "[", "]"),
        Ty::Set { t, .. } => debug_seq(cx, v, t, depth, "{", "}"),
        Ty::Map { k, v: val, .. } => {
            let e = format!("e{depth}");
            let key = debug_value(
                cx,
                k,
                Expr::call(Expr::name(&e), "getKey", vec![]),
                depth + 1,
            );
            let value = debug_value(
                cx,
                val,
                Expr::call(Expr::name(&e), "getValue", vec![]),
                depth + 1,
            );
            let body = str_concat(vec![key, Expr::str_lit(": "), value]);
            let stream = Expr::call(v, "entrySet", vec![]);
            let stream = Expr::call(stream, "stream", vec![]);
            let mapped = Expr::call(
                stream,
                "map",
                vec![Expr::Lambda {
                    params: vec![e],
                    body: crate::jir::LambdaBody::Expr(Box::new(body)),
                }],
            );
            join_collect(mapped, "{", "}")
        }
        Ty::Tuple(ts) if ts.len() == 2 => str_concat(vec![
            Expr::str_lit("("),
            debug_value(
                cx,
                &ts[0],
                super::expr::tuple_field(v.clone(), 0, ts),
                depth,
            ),
            Expr::str_lit(", "),
            debug_value(cx, &ts[1], super::expr::tuple_field(v, 1, ts), depth),
            Expr::str_lit(")"),
        ]),
        Ty::Result(..) => Expr::call(v, "debug", vec![]),
        Ty::Unit => Expr::str_lit("()"),
        Ty::F32 | Ty::F64 if crate::mode::simple() => {
            Expr::call(Expr::raw("String"), "valueOf", vec![v])
        }
        // A user type prints through its `debug()`, which `String.valueOf` knows nothing of.
        Ty::Param(_) if !crate::mode::simple() => crate::lower::fmt::debug(cx, v, ty),
        Ty::Param(p) if !cx.crate_params.contains(p) => {
            // Generic Debug: at least match Rust for the common String/char payloads.
            let s1 = format!("s{depth}");
            let c1 = format!("c{depth}");
            let quoted_str = str_concat(vec![
                Expr::str_lit("\""),
                Expr::name(&s1),
                Expr::str_lit("\""),
            ]);
            let quoted_char = str_concat(vec![
                Expr::str_lit("'"),
                Expr::name(&c1),
                Expr::str_lit("'"),
            ]);
            let inner = Expr::Ternary(
                Box::new(Expr::InstanceOf(
                    Box::new(v.clone()),
                    format!("Character {c1}"),
                )),
                Box::new(quoted_char),
                Box::new(Expr::call(Expr::raw("String"), "valueOf", vec![v.clone()])),
            );
            Expr::Ternary(
                Box::new(Expr::InstanceOf(
                    Box::new(v.clone()),
                    format!("String {s1}"),
                )),
                Box::new(quoted_str),
                Box::new(inner),
            )
        }
        Ty::Int(i) if wide_unsigned(*i) => crate::lower::fmt::debug(cx, v, ty),
        Ty::Int(_) | Ty::Bool => v,
        Ty::F32
        | Ty::F64
        | Ty::Tuple(_)
        | Ty::Range { .. }
        | Ty::Deque(_)
        | Ty::Heap(_)
        | Ty::Ordering => crate::lower::fmt::debug(cx, v, ty),
        _ => Expr::call(Expr::raw("String"), "valueOf", vec![v]),
    }
}

// A field's Debug text. `Rc`/`Box` are transparent, a cell names itself: `RefCell { value: 1 }`.
fn debug_field(cx: &mut Cx, f: &FieldInfo) -> Expr {
    let value = match &f.ty {
        Ty::CellArray(t) => {
            let kept = Expr::raw(format!("this.{}[0]", f.name));
            debug_value(cx, t, kept, 0)
        }
        t => debug_value(cx, t, this_field(f), 0),
    };
    let mut ty = f.ast.as_ref().and_then(|t| cx.sema.resolve_type(t));
    while let Some(t) = ty {
        let name = t
            .as_adt()
            .filter(|a| !a.module(cx.db).krate(cx.db).origin(cx.db).is_local())
            .map(|a| a.name(cx.db).as_str().to_string());
        let (open, close) = match name.as_deref() {
            Some("Rc" | "Arc" | "Box") => {
                ty = t.type_arguments().next();
                continue;
            }
            Some(n @ ("Cell" | "RefCell")) => (format!("{n} {{ value: "), " }"),
            Some(n @ ("Mutex" | "RwLock")) => (format!("{n} {{ data: "), ", poisoned: false, .. }"),
            _ => break,
        };
        return str_concat(vec![Expr::str_lit(&open), value, Expr::str_lit(close)]);
    }
    value
}

fn debug_seq(cx: &mut Cx, v: Expr, inner: &Ty, depth: usize, open: &str, close: &str) -> Expr {
    // A Java List of values whose `toString` is already Rust's Debug text needs no mapping.
    if open == "[" && crate::lower::fmt::debug_is_to_string(inner) {
        return v;
    }
    let x = format!("x{depth}");
    let body = debug_string(cx, inner, Expr::name(&x), depth + 1);
    let stream = Expr::call(v, "stream", vec![]);
    let mapped = Expr::call(
        stream,
        "map",
        vec![Expr::Lambda {
            params: vec![x],
            body: crate::jir::LambdaBody::Expr(Box::new(body)),
        }],
    );
    join_collect(mapped, open, close)
}

fn join_collect(stream: Expr, open: &str, close: &str) -> Expr {
    Expr::call(
        stream,
        "collect",
        vec![Expr::call(
            Expr::raw("Collectors"),
            "joining",
            vec![
                Expr::str_lit(", "),
                Expr::str_lit(open),
                Expr::str_lit(close),
            ],
        )],
    )
}

fn str_concat(parts: Vec<Expr>) -> Expr {
    let mut it = parts.into_iter();
    let Some(mut acc) = it.next() else {
        return Expr::str_lit("");
    };
    for p in it {
        acc = Expr::bin(acc, "+", p);
    }
    acc
}

fn equals_method(name: &str, fields: &[FieldInfo]) -> String {
    let body = if fields.is_empty() {
        format!("return o instanceof {name};")
    } else {
        let conds: Vec<String> = fields.iter().map(field_eq).collect();
        format!(
            "return o instanceof {name} other && {};",
            conds.join(" && ")
        )
    };
    format!("public boolean equals(Object o) {{ {body} }}")
}

// What comparing a field looks at: `n`, or `n[0]` for a shared cell.
fn cell_contents(f: &FieldInfo) -> (&Ty, String) {
    match &f.ty {
        Ty::CellArray(t) => (t, format!("{}[0]", f.name)),
        t => (t, f.name.clone()),
    }
}

// Rust's derive(PartialEq) uses `==` on primitives (floats included); references use equals.
fn field_eq(f: &FieldInfo) -> String {
    let (ty, name) = cell_contents(f);
    if ty.is_primitive() || ty.strip_refs() == &Ty::Ordering {
        format!("this.{name} == other.{name}")
    } else {
        format!("Objects.equals(this.{name}, other.{name})")
    }
}

fn hash_method(fields: &[FieldInfo]) -> String {
    let args: Vec<String> = fields.iter().map(|f| f.name.clone()).collect();
    format!(
        "public int hashCode() {{ return Objects.hash({}); }}",
        args.join(", ")
    )
}

fn compare_method(
    cx: &mut Cx,
    node: &SyntaxNode,
    name: &str,
    generic_decls: &[String],
    fields: &[FieldInfo],
) -> String {
    // `struct Pair<T>` deriving Ord: Java's `T` isn't declared `Comparable`.
    let loose = |p: &str| {
        let bare = generic_decls.iter().any(|d| d == p);
        bare.then(|| Ty::Param("Comparable<Object>".into()))
    };
    let mut body = String::new();
    let last = fields.len().wrapping_sub(1);
    // A plain last field returns its comparison directly; the `cN` dance would need `return 0`.
    let mut direct = false;
    for (i, f) in fields.iter().enumerate() {
        let (ty, name) = cell_contents(f);
        match compare_field(
            &ty.map_params(&loose),
            &format!("this.{name}"),
            &format!("other.{name}"),
            i,
            i == last,
        ) {
            Some((code, tail)) => {
                direct = tail;
                body.push_str(&code);
            }
            None => cx.error(
                node,
                &format!("derive(Ord/PartialOrd): cannot compare field `{}`", f.name),
            ),
        }
    }
    if !direct {
        body.push_str("return 0;");
    }
    format!("public int compareTo({name} other) {{ {body} }}")
}

// One field's comparison, leaving its result in `cN` and returning early when it differs.
// `last` lets a plain comparison be returned directly, so no trailing `return 0` is needed.
fn compare_field(ty: &Ty, a: &str, b: &str, n: usize, last: bool) -> Option<(String, bool)> {
    match ty.strip_refs() {
        Ty::Vec(inner) => {
            let elem = compare_expr(inner, &format!("{a}.get(i{n})"), &format!("{b}.get(i{n})"))?;
            Some((
                format!(
                    "int c{n} = 0; for (int i{n} = 0; i{n} < Math.min({a}.size(), {b}.size()); i{n}++) {{ int d{n} = {elem}; if (d{n} != 0) return d{n}; }} c{n} = Integer.compare({a}.size(), {b}.size()); if (c{n} != 0) return c{n}; "
                ),
                false,
            ))
        }
        Ty::Option(inner) => {
            let elem = compare_expr(inner, &format!("{a}.get()"), &format!("{b}.get()"))?;
            Some((
                format!(
                    "int c{n} = 0; if ({a}.isPresent() && {b}.isPresent()) {{ c{n} = {elem}; }} else if ({a}.isPresent()) {{ c{n} = 1; }} else if ({b}.isPresent()) {{ c{n} = -1; }} if (c{n} != 0) return c{n}; "
                ),
                false,
            ))
        }
        _ => {
            let cmp = compare_expr(ty, a, b)?;
            if last {
                Some((format!("return {cmp};"), true))
            } else {
                Some((
                    format!("int c{n} = {cmp}; if (c{n} != 0) return c{n}; "),
                    false,
                ))
            }
        }
    }
}

fn compare_expr(ty: &Ty, a: &str, b: &str) -> Option<String> {
    Some(match ty.strip_refs() {
        Ty::Int(Int::UsizeWrap) => format!("Integer.compareUnsigned({a}, {b})"),
        Ty::Int(i) if i.wraps() => format!("Long.compareUnsigned({a}, {b})"),
        Ty::Int(i) if i.is_long() => format!("Long.compare({a}, {b})"),
        Ty::Int(_) => format!("Integer.compare({a}, {b})"),
        Ty::F32 => format!("Float.compare({a}, {b})"),
        Ty::F64 => format!("Double.compare({a}, {b})"),
        Ty::Bool => format!("Boolean.compare({a}, {b})"),
        Ty::Char => format!("Character.compare({a}, {b})"),
        Ty::Str | Ty::Big(_) => format!("{a}.compareTo({b})"),
        Ty::Param(p) if p.starts_with("Comparable<") => format!("(({p}) {a}).compareTo({b})"),
        Ty::Adt { .. } | Ty::Param(_) => format!("{a}.compareTo({b})"),
        _ => return None,
    })
}

// Deep copy where Rust's derive(Clone) would copy a container.
fn clone_value(ty: &Ty, v: &str) -> String {
    match ty.strip_refs() {
        Ty::Vec(_) => format!("new ArrayList<>({v})"),
        Ty::Map { ordered, .. } => {
            format!("new {}({v})", if *ordered { "TreeMap" } else { "HashMap" })
        }
        Ty::Set { ordered, .. } => {
            format!("new {}({v})", if *ordered { "TreeSet" } else { "HashSet" })
        }
        Ty::Deque(_) => format!("new ArrayDeque<>({v})"),
        Ty::Adt { .. } => format!("{v}.clone()"),
        _ => v.to_string(),
    }
}

fn default_method(
    cx: &mut Cx,
    name: &str,
    generic_decls: &[String],
    kind: StructKind,
    fields: &[FieldInfo],
) -> String {
    let generics = wrap_generics(generic_decls);
    if kind == StructKind::Unit {
        return format!("public static {generics}{name} default_() {{ return INSTANCE; }}");
    }
    let default = |f: &FieldInfo| {
        let rust = f.ast.as_ref().and_then(|t| cx.sema.resolve_type(t));
        rust.and_then(|t| array_default(cx, &t))
            .unwrap_or_else(|| default_value(cx, &f.ty))
    };
    let args: Vec<String> = fields.iter().map(default).collect();
    format!(
        "public static {generics}{name} default_() {{ return new {name}({}); }}",
        args.join(", ")
    )
}

// `[0; 4]` for a `[i32; 4]`; a `Vec` starts empty.
pub(crate) fn array_default<'db>(cx: &mut Cx<'_, 'db>, t: &ra_ap_hir::Type<'db>) -> Option<String> {
    let (elem, len) = t.as_array(cx.db)?;
    let i = cx.fresh("i");
    let inner = match array_default(cx, &elem) {
        Some(list) => list,
        None => match cx.convert(t) {
            Ty::Vec(e) => default_value(cx, &e),
            _ => return None,
        },
    };
    Some(match inner.starts_with("new ") || inner.contains('(') {
        // Each element is an object of its own.
        true => format!(
            "IntStream.range(0, {len}).mapToObj({i} -> {inner}).collect(Collectors.toCollection(ArrayList::new))"
        ),
        false => format!("new ArrayList<>(Collections.nCopies({len}, {inner}))"),
    })
}

pub(crate) fn default_value(cx: &mut Cx, ty: &Ty) -> String {
    // Ordered collections of keys Java can't compare need the Rust `Ord` comparator.
    if let Some(e) = super::std_map::ordered_new(cx, ty) {
        return crate::emit::render_expr(&e);
    }
    match ty.strip_refs() {
        Ty::CellArray(t) => {
            let java = t.java();
            let raw = java.split('<').next().unwrap_or(&java);
            format!("new {raw}[]{{{}}}", default_value(cx, t))
        }
        Ty::Int(i) if i.is_long() => "0L".into(),
        Ty::Int(_) => "0".into(),
        Ty::Big(_) => "BigInteger.ZERO".into(),
        Ty::F32 => "0.0f".into(),
        Ty::F64 => "0.0".into(),
        Ty::Bool => "false".into(),
        Ty::Char => "'\\0'".into(),
        Ty::Str => "\"\"".into(),
        Ty::Vec(_) => "new ArrayList<>()".into(),
        Ty::Map { ordered, .. } => if *ordered {
            "new TreeMap<>()"
        } else {
            "new HashMap<>()"
        }
        .into(),
        Ty::Set { ordered, .. } => if *ordered {
            "new TreeSet<>()"
        } else {
            "new HashSet<>()"
        }
        .into(),
        Ty::Deque(_) => "new ArrayDeque<>()".into(),
        Ty::Heap(_) => "new PriorityQueue<>()".into(),
        Ty::Option(_) => "Optional.empty()".into(),
        Ty::Adt { java, .. } if java == super::std_map::sync::CONDITION => {
            super::std_map::sync::helpers(cx);
            "GIL.newCondition()".into()
        }
        Ty::Adt { java, .. } => format!("{java}.default_()"),
        Ty::Param(p) if let Some(j) = cx.suppliers.get(&(p.clone(), Need::Default)) => {
            format!("{j}.get()")
        }
        Ty::Range { inclusive, t } => {
            let (class, bound) = (crate::ty::range_class(*inclusive), default_value(cx, t));
            format!("new {class}<>({bound}, {bound})")
        }
        Ty::Tuple(ts) if let Some(n) = crate::tuples::named(ts) => {
            let parts: Vec<String> = ts.iter().map(|t| default_value(cx, t)).collect();
            format!("new {}({})", n.name, parts.join(", "))
        }
        Ty::Tuple(ts) if ts.len() == 2 => {
            format!(
                "Map.entry({}, {})",
                default_value(cx, &ts[0]),
                default_value(cx, &ts[1])
            )
        }
        _ => "null".into(),
    }
}

// Whether reordering evaluations of `e` cannot change side-effect order.
fn is_pure(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::Literal(_) | ast::Expr::PathExpr(_) => true,
        ast::Expr::ParenExpr(p) => p.expr().is_some_and(|x| is_pure(&x)),
        ast::Expr::FieldExpr(f) => f.expr().is_some_and(|x| is_pure(&x)),
        ast::Expr::RefExpr(r) => r.expr().is_some_and(|x| is_pure(&x)),
        ast::Expr::PrefixExpr(p) => p.expr().is_some_and(|x| is_pure(&x)),
        ast::Expr::CastExpr(c) => c.expr().is_some_and(|x| is_pure(&x)),
        ast::Expr::TupleExpr(t) => t.fields().all(|x| is_pure(&x)),
        _ => false,
    }
}

// ---- Representation contract shared by items.rs (declarations) and pat.rs (patterns) --------
//   enum with only unit variants  -> Java `enum E { A, B }`; value `E.A`; switch label `A`
//   any other enum                -> `sealed interface E` + one nested `record` per variant;
//                                    value `new E.V(..)`; pattern `E.V(var a, var b)`
//   either, written through `&mut` -> the same values; `&mut E` is an `E[]` or `MutRef<E>` (slots.rs)
//   record/tuple fields           -> named fields keep their name; tuple fields are `_0, _1, ...`
//   struct                        -> `static final class S` with the same field naming

pub fn enum_is_plain(cx: &Cx, e: ra_ap_hir::Enum) -> bool {
    e.variants(cx.db)
        .iter()
        .all(|v| v.kind(cx.db) == ra_ap_hir::StructKind::Unit)
}

// Java type name of a local ADT as seen from the current file (`Shape` or `Geometry.Shape`).
pub fn adt_java_name(cx: &Cx, adt: ra_ap_hir::Adt) -> String {
    let name = escape_keyword(adt.name(cx.db).as_str());
    let m = adt.module(cx.db).nearest_non_block_module(cx.db);
    if m == cx.module {
        crate::frontend::shown(cx.db, cx.module, name, false)
    } else {
        format!("{}.{name}", module_class_from(cx.db, cx.module, m))
    }
}

// `Shape.Circle` for any variant of a local enum.
pub fn variant_java_name(cx: &Cx, v: ra_ap_hir::EnumVariant) -> String {
    let e = adt_java_name(cx, ra_ap_hir::Adt::Enum(v.parent_enum(cx.db)));
    format!("{e}.{}", escape_keyword(v.name(cx.db).as_str()))
}

// Java field names of a struct/variant, in declaration order.
pub fn java_field_names(cx: &Cx, fields: &[ra_ap_hir::Field]) -> Vec<String> {
    fields
        .iter()
        .map(|f| {
            let n = f.name(cx.db);
            let s = n.as_str();
            if s.chars().all(|c| c.is_ascii_digit()) {
                format!("_{s}")
            } else if hides_method(cx, f, s) {
                format!("{s}_")
            } else {
                escape_keyword(s)
            }
        })
        .collect()
}

// `Circle { radius }` with `fn radius(&self)` on the enum: the record's accessor would override it.
fn hides_method(cx: &Cx, f: &ra_ap_hir::Field, name: &str) -> bool {
    let ra_ap_hir::Variant::EnumVariant(v) = f.parent_def(cx.db) else {
        return false;
    };
    let e = v.parent_enum(cx.db);
    if let Some(getters) = cx.getters.borrow().get(&e) {
        return getters.contains(name);
    }
    let mut getters: std::collections::HashSet<String> =
        ["debug", "clone", "toString", "hashCode", "variantIndex"]
            .map(String::from)
            .into();
    for imp in crate::frontend::package_impls(cx.db) {
        if imp.self_ty(cx.db).as_adt() != Some(Adt::Enum(e)) {
            continue;
        }
        let inherited = imp.trait_(cx.db).map(|t| t.items(cx.db));
        for item in imp
            .items(cx.db)
            .into_iter()
            .chain(inherited.into_iter().flatten())
        {
            if let ra_ap_hir::AssocItem::Function(f) = item
                && f.self_param(cx.db).is_some()
                && f.assoc_fn_params(cx.db).len() == 1
            {
                getters.insert(f.name(cx.db).as_str().to_string());
            }
        }
    }
    let hides = getters.contains(name);
    cx.getters.borrow_mut().insert(e, getters);
    hides
}

// Records that `TupleN` is needed; emitted once per file on the last line.
pub fn need_tuple(cx: &mut Cx, n: usize) {
    let params: Vec<String> = (0..n).map(|i| format!("T{i}")).collect();
    let fields: Vec<String> = (0..n).map(|i| format!("T{i} _{i}")).collect();
    let decl = format!(
        "record Tuple{n}<{}>({}) {{}}",
        params.join(", "),
        fields.join(", ")
    );
    if !cx.file_trailer.contains(&decl) {
        cx.file_trailer.insert(0, decl);
    }
}

// Kept for callers that only know the HIR type.
pub fn impl_owner_java(cx: &Cx, imp: Impl) -> String {
    let ty = imp.self_ty(cx.db);
    match cx.convert(&ty) {
        Ty::Adt { java, .. } => java,
        other => other.boxed(),
    }
}
