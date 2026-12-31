// The only module that talks to rust-analyzer's project loading and type representation.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use ra_ap_hir::{Crate, HirDisplay, Module, ModuleSource, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_ide_db::base_db::{EditionedFileId, LangCrateOrigin};
use ra_ap_load_cargo::{LoadCargoConfig, ProcMacroServerChoice, load_workspace_at};
use ra_ap_project_model::{CargoConfig, RustLibSource};
use ra_ap_vfs::Vfs;

use crate::ty::{Int, Ty};

pub struct Project {
    pub db: RootDatabase,
    pub vfs: Vfs,
    // Keeps a generated wrapper project alive for single-file inputs.
    _tmp: Option<tempfile::TempDir>,
    // Wrapper bin names that had to differ from the file stem (`build.rs` -> `r2j_build`).
    renamed: HashMap<String, String>,
}

pub struct Unit {
    pub package: String,
    // The program's crate, then the project's libraries it uses.
    pub crates: Vec<Crate>,
    pub module: Module,
    pub file_id: EditionedFileId,
    pub path: PathBuf,
    pub class_name: String,
    pub is_root: bool,
}

pub fn load(inputs: &[PathBuf]) -> Result<Project> {
    let (root, tmp, renamed) = if inputs.len() == 1 && inputs[0].is_dir() {
        (inputs[0].clone(), None, HashMap::new())
    } else {
        let (tmp, renamed) = wrap_files(inputs)?;
        (tmp.path().to_path_buf(), Some(tmp), renamed)
    };
    let cargo_config = CargoConfig {
        sysroot: Some(RustLibSource::Discover),
        ..CargoConfig::default()
    };
    let load_config = LoadCargoConfig {
        load_out_dirs_from_check: false,
        with_proc_macro_server: ProcMacroServerChoice::None,
        prefill_caches: false,
        num_worker_threads: 1,
        proc_macro_processes: 1,
    };
    let (db, vfs, _) = load_workspace_at(&root, &cargo_config, &load_config, &|_| {})
        .with_context(|| format!("loading {}", root.display()))?;
    let is_core = |k: &Crate| k.display_name(&db).is_some_and(|n| n.to_string() == "core");
    if !Crate::all(&db).iter().any(is_core) {
        bail!(
            "the Rust standard library's source is missing; install it with `rustup component add rust-src`"
        );
    }
    Ok(Project {
        db,
        vfs,
        _tmp: tmp,
        renamed,
    })
}

// Single .rs files become [[bin]] targets of one generated cargo project, so std is loaded once.
fn wrap_files(files: &[PathBuf]) -> Result<(tempfile::TempDir, HashMap<String, String>)> {
    let tmp = tempfile::tempdir()?;
    let mut manifest = String::from(
        "[package]\nname = \"rust2java_inputs\"\nversion = \"0.0.0\"\nedition = \"2024\"\nautobins = false\n\n",
    );
    let mut renamed = HashMap::new();
    let mut seen: HashMap<String, PathBuf> = HashMap::new();
    for f in files {
        if f.extension().is_none_or(|e| e != "rs") {
            bail!(
                "{}: expected a cargo project directory or .rs files",
                f.display()
            );
        }
        let abs = std::fs::canonicalize(f).with_context(|| format!("reading {}", f.display()))?;
        let stem: String = abs
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if let Some(prev) = seen.insert(stem.clone(), abs.clone()) {
            bail!(
                "{} and {} would both become {stem}.java; transpile them in separate runs",
                prev.display(),
                abs.display()
            );
        }
        // Cargo reserves these target names, and a crate name can't start with a digit.
        let bin = if matches!(stem.as_str(), "build" | "deps" | "examples" | "incremental")
            || stem.starts_with(|c: char| c.is_ascii_digit())
        {
            let bin = format!("r2j_{stem}");
            renamed.insert(bin.clone(), stem.clone());
            bin
        } else {
            stem
        };
        manifest.push_str(&format!(
            "[[bin]]\nname = \"{bin}\"\npath = {:?}\n\n",
            abs.display().to_string()
        ));
    }
    std::fs::write(tmp.path().join("Cargo.toml"), manifest)?;
    Ok((tmp, renamed))
}

impl Project {
    pub fn units(&self) -> Vec<Unit> {
        let db = &self.db;
        let mut units = Vec::new();
        let local: Vec<Crate> = Crate::all(db)
            .into_iter()
            .filter(|k| k.origin(db).is_local() && !self.is_test_target(*k))
            .collect();
        // A program goes into one Java package with the project's libraries it uses.
        let programs: Vec<Vec<Crate>> = local
            .iter()
            .filter(|k| has_main(db, **k))
            .map(|k| with_dependencies(db, *k))
            .collect();
        let unused = local
            .iter()
            .filter(|k| !programs.iter().any(|p| p.contains(k)))
            .map(|k| with_dependencies(db, *k));
        let packages: Vec<Vec<Crate>> = programs.iter().cloned().chain(unused).collect();
        for (package, krate) in packages.iter().flat_map(|p| p.iter().map(move |k| (p, *k))) {
            enter_package(package);
            let crates = package.clone();
            let package = crate_name(db, package[0]);
            let package = self.renamed.get(&package).cloned().unwrap_or(package);
            for module in krate.modules(db) {
                let Some(file_id) = module.definition_source_file_id(db).file_id() else {
                    continue;
                };
                // Inline `mod x { .. }` shares the parent file; it is lowered as a nested class.
                if !matches!(
                    module.definition_source(db).value,
                    ModuleSource::SourceFile(_)
                ) {
                    continue;
                }
                let path = self.vfs.file_path(file_id.file_id(db)).to_string();
                let is_root = module.is_crate_root(db) && krate == crates[0];
                let class_name = if is_root {
                    "Main".to_string()
                } else {
                    module_class_name(db, module)
                };
                units.push(Unit {
                    package: package.clone(),
                    crates: crates.clone(),
                    module,
                    file_id,
                    path: PathBuf::from(path),
                    class_name,
                    is_root,
                });
            }
        }
        units
    }
}

fn has_main(db: &RootDatabase, krate: Crate) -> bool {
    krate
        .root_module(db)
        .declarations(db)
        .into_iter()
        .any(|d| matches!(d, ra_ap_hir::ModuleDef::Function(f) if f.name(db).as_str() == "main"))
}

fn crate_name(db: &RootDatabase, krate: Crate) -> String {
    krate
        .display_name(db)
        .map(|n| n.to_string())
        .unwrap_or_else(|| "main".into())
        .replace('-', "_")
}

fn with_dependencies(db: &RootDatabase, krate: Crate) -> Vec<Crate> {
    let mut out = vec![krate];
    let mut next = 0;
    while next < out.len() {
        let near = out[next].dependencies(db).into_iter().map(|d| d.krate);
        next += 1;
        for k in near {
            if k.origin(db).is_local() && !out.contains(&k) {
                out.push(k);
            }
        }
    }
    out
}

thread_local! {
    // The crates of the Java package being written; a library may belong to several.
    static PACKAGE: std::cell::RefCell<Vec<Crate>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn enter_package(crates: &[Crate]) {
    PACKAGE.with(|p| *p.borrow_mut() = crates.to_vec());
}

pub fn package_modules(db: &RootDatabase) -> Vec<Module> {
    PACKAGE
        .with(|p| p.borrow().clone())
        .into_iter()
        .flat_map(|k| k.modules(db))
        .collect()
}

pub fn package_impls(db: &RootDatabase) -> Vec<ra_ap_hir::Impl> {
    PACKAGE
        .with(|p| p.borrow().clone())
        .into_iter()
        .flat_map(|k| ra_ap_hir::Impl::all_in_crate(db, k))
        .collect()
}

impl Project {
    // `tests/x.rs`, `benches/x.rs`: run by cargo's harness, not part of any program.
    fn is_test_target(&self, krate: Crate) -> bool {
        let root = krate.root_file(&self.db);
        let path = PathBuf::from(self.vfs.file_path(root).to_string());
        let dir = path.parent().and_then(|p| p.file_name());
        dir.is_some_and(|d| d == "tests" || d == "benches") && !has_main(&self.db, krate)
    }
}

pub fn pascal_case(s: &str) -> String {
    s.split('_')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

// `mod geometry` -> `Geometry`, unless a type inside is also `Geometry` (Java forbids a nested class
// named like an enclosing one); then the Rust name itself: `vec2.Vec2`.
pub fn module_class_name(db: &RootDatabase, module: Module) -> String {
    let rust = match module.name(db) {
        Some(n) => n.as_str().to_string(),
        // A library's root.
        None => crate_name(db, module.krate(db)),
    };
    let pascal = pascal_case(&rust);
    let mut stack = vec![module];
    while let Some(m) = stack.pop() {
        for decl in m.declarations(db) {
            let inner = match decl {
                ra_ap_hir::ModuleDef::Adt(a) => Some(a.name(db)),
                ra_ap_hir::ModuleDef::Trait(t) => Some(t.name(db)),
                _ => None,
            };
            if inner.is_some_and(|n| n.as_str() == pascal) {
                return class_name(rust);
            }
        }
        for child in m.children(db) {
            if pascal_case(
                &child
                    .name(db)
                    .map(|n| n.as_str().to_string())
                    .unwrap_or_default(),
            ) == pascal
            {
                return class_name(rust);
            }
            stack.push(child);
        }
    }
    pascal
}

// `mod record;`: Java reserves some words for types only.
fn class_name(rust: String) -> String {
    match rust.as_str() {
        "record" | "var" | "yield" | "sealed" | "permits" => format!("{rust}_"),
        _ => crate::lower::escape_keyword(&rust),
    }
}

// Fully qualified Java class path of a module, e.g. `Main`, `Geometry`, `Geometry.Inner`.
pub fn module_java_path(db: &RootDatabase, module: Module) -> String {
    if module.is_crate_root(db) {
        let lead = PACKAGE.with(|p| p.borrow().first().copied());
        return if lead == Some(module.krate(db)) {
            "Main".into()
        } else {
            module_class_name(db, module)
        };
    }
    let name = module_class_name(db, module);
    if matches!(
        module.definition_source(db).value,
        ModuleSource::SourceFile(_)
    ) {
        name
    } else {
        match module.parent(db) {
            Some(parent) => format!("{}.{}", module_java_path(db, parent), name),
            None => name,
        }
    }
}

// First module whose definition is a whole file.
pub fn top_module(db: &RootDatabase, mut module: Module) -> Module {
    while !matches!(
        module.definition_source(db).value,
        ModuleSource::SourceFile(_)
    ) {
        match module.parent(db) {
            Some(p) => module = p,
            None => break,
        }
    }
    module
}

thread_local! {
    // Inside `enum Stmt { Expr(Expr) }` the variant's record hides the class `Expr`: the variant
    // names of the enum whose body is being written, and the package.
    static HIDDEN: RefCell<(Vec<String>, Option<String>)> = const { RefCell::new((Vec::new(), None)) };
}

pub fn hide<R>(names: Vec<String>, package: Option<String>, f: impl FnOnce() -> R) -> R {
    let outer = HIDDEN.with(|h| h.replace((names, package)));
    let r = f();
    HIDDEN.with(|h| h.replace(outer));
    r
}

// `name` as written in `from`, qualified when a variant hides it. `top`: it starts with a file's class.
pub fn shown(db: &RootDatabase, from: Module, name: String, top: bool) -> String {
    HIDDEN.with(|h| {
        let (names, package) = &*h.borrow();
        let hidden = |n: &str| {
            names
                .iter()
                .any(|v| Some(v.as_str()) == n.split('.').next())
        };
        if !hidden(&name) {
            return name;
        }
        let full = match top {
            true => name,
            false => format!("{}.{name}", module_java_path(db, from)),
        };
        match package {
            Some(p) if hidden(&full) => format!("{p}.{full}"),
            _ => full,
        }
    })
}

// Module class name as seen from `from`: relative inside one file, qualified across files.
pub fn module_class_from(db: &RootDatabase, from: Module, module: Module) -> String {
    let (from, module) = (
        from.nearest_non_block_module(db),
        module.nearest_non_block_module(db),
    );
    if from == module {
        return shown(db, from, module_java_path(db, module), true);
    }
    if top_module(db, module) == from {
        let full = module_java_path(db, module);
        let top = module_java_path(db, from);
        if let Some(rel) = full.strip_prefix(&format!("{top}.")) {
            return shown(db, from, rel.to_string(), false);
        }
    }
    shown(db, from, module_java_path(db, module), true)
}

// Java name of a trait as seen from module `from`.
pub fn trait_java_name(db: &RootDatabase, from: Module, tr: ra_ap_hir::Trait) -> String {
    let name = tr.name(db).as_str().to_string();
    let module = tr.module(db).nearest_non_block_module(db);
    if module == from {
        shown(db, from, name, false)
    } else {
        format!("{}.{}", module_class_from(db, from, module), name)
    }
}

// The item type of a type parameter bounded by `IntoIterator` (named or `impl IntoIterator`).
pub fn into_iter_item(
    sema: &Semantics<'_, RootDatabase>,
    from: Module,
    ty: &ra_ap_hir::Type<'_>,
) -> Option<Ty> {
    let db = sema.db;
    let p = ty.as_type_param(db)?;
    let bounds = p.trait_bounds(db);
    if !bounds.iter().any(|t| t.name(db).as_str() == "IntoIterator")
        || bounds.iter().any(|t| t.name(db).as_str() == "Iterator")
    {
        return None;
    }
    let item = ty.clone().into_iterator_iter(db)?.iterator_item(db)?;
    Some(convert(sema, from, &item))
}

// `A: AsRef<[T]>` / `A: AsRef<str>` (inline or in the `where` clause): the list or String `A`
// stands for, since all the function does with it is `.as_ref()`.
pub fn as_ref_target(tp: &ra_ap_syntax::ast::TypeParam) -> Option<Ty> {
    use ra_ap_syntax::ast::{
        self, AstNode, HasGenericArgs, HasGenericParams, HasName, HasTypeBounds,
    };
    let name = tp.name()?.text().to_string();
    let mut bounds: Vec<ast::TypeBound> = tp
        .type_bound_list()
        .map(|l| l.bounds().collect())
        .unwrap_or_default();
    let owner_where = tp.syntax().ancestors().find_map(|a| {
        ast::Fn::cast(a.clone())
            .and_then(|f| f.where_clause())
            .or_else(|| ast::Impl::cast(a.clone()).and_then(|i| i.where_clause()))
            .or_else(|| ast::Struct::cast(a).and_then(|s| s.where_clause()))
    });
    for pred in owner_where.iter().flat_map(|w| w.predicates()) {
        if pred
            .ty()
            .is_some_and(|t| t.syntax().text() == name.as_str())
        {
            bounds.extend(pred.type_bound_list().into_iter().flat_map(|l| l.bounds()));
        }
    }
    let params: Vec<String> = tp
        .syntax()
        .parent()
        .and_then(ast::GenericParamList::cast)
        .map(|l| {
            l.type_or_const_params()
                .filter_map(|p| Some(p.name()?.text().to_string()))
                .collect()
        })
        .unwrap_or_default();
    for b in bounds {
        let Some(ast::Type::PathType(pt)) = b.ty() else {
            continue;
        };
        let Some(seg) = pt.path().and_then(|p| p.segment()) else {
            continue;
        };
        if seg.name_ref().is_none_or(|n| n.text() != "AsRef") {
            continue;
        }
        let arg = seg.generic_arg_list()?.generic_args().next()?;
        let ast::GenericArg::TypeArg(ta) = arg else {
            return None;
        };
        return match ta.ty()? {
            ast::Type::SliceType(s) => {
                let elem = s.ty()?.syntax().text().to_string();
                let elem = match elem.as_str() {
                    e if params.iter().any(|p| p == e) => Ty::Param(e.to_string()),
                    "String" | "str" | "&str" => Ty::Str,
                    "bool" => Ty::Bool,
                    "char" => Ty::Char,
                    "f64" => Ty::F64,
                    "f32" => Ty::F32,
                    e => Int::from_name(e)?.ty(),
                };
                Some(Ty::Vec(Box::new(elem)))
            }
            ast::Type::PathType(p) if p.syntax().text() == "str" => Some(Ty::Str),
            _ => None,
        };
    }
    None
}

// Converts rust-analyzer's type into our simplified model. `from` is the module being emitted,
// used to qualify user types defined in other modules.
// `Cell<i32>` in a list, a tuple or as a type argument: Java can only change it as an `int[]`.
fn cell_part(
    sema: &Semantics<'_, RootDatabase>,
    from: Module,
    ty: &ra_ap_hir::Type<'_>,
) -> Option<Ty> {
    let db = sema.db;
    let mut t = ty.strip_references();
    loop {
        match t.as_adt()?.name(db).as_str() {
            "Rc" | "Arc" | "Box" | "Pin" => {}
            "Cell" | "RefCell" | "Mutex" | "RwLock" => {
                let inner = convert(sema, from, &t.type_arguments().next()?);
                return crate::lower::is_array_cell_ty(&inner)
                    .then(|| Ty::CellArray(Box::new(inner)));
            }
            name => {
                let first = t.type_arguments().next().map(|a| convert(sema, from, &a));
                let inner = crate::ty::atomic_inner(name, first)?;
                return Some(Ty::CellArray(Box::new(inner)));
            }
        }
        let next = t.type_arguments().next()?.strip_references();
        t = next;
    }
}

// Enums written through a `&mut`, found in earlier rounds; global since `convert` has no `Cx`.
static WRITTEN_ENUMS: std::sync::RwLock<Vec<ra_ap_hir::Enum>> = std::sync::RwLock::new(Vec::new());

pub fn set_written_enums(enums: &[ra_ap_hir::Enum]) {
    *WRITTEN_ENUMS.write().unwrap() = enums.to_vec();
}

pub fn is_written(e: ra_ap_hir::Enum) -> bool {
    WRITTEN_ENUMS.read().unwrap().contains(&e)
}

pub fn convert(sema: &Semantics<'_, RootDatabase>, from: Module, ty: &ra_ap_hir::Type<'_>) -> Ty {
    let db = sema.db;
    if ty.is_unit() {
        return Ty::Unit;
    }
    if ty.is_never() {
        return Ty::Never;
    }
    if ty.is_reference() {
        let inner = ty
            .as_reference()
            .map(|(t, _)| convert(sema, from, &t))
            .unwrap_or(Ty::Other("&?".into()));
        if inner == Ty::Str && !ty.is_mutable_reference() {
            return Ty::Str;
        }
        return Ty::Ref {
            mutable: ty.is_mutable_reference(),
            inner: Box::new(inner),
        };
    }
    if ty.is_bool() {
        return Ty::Bool;
    }
    if ty.is_char() {
        return Ty::Char;
    }
    if ty.is_str() {
        return Ty::Str;
    }
    if let Some(b) = ty.as_builtin() {
        let name = b.name();
        let name = name.as_str();
        if let Some(i) = Int::from_name(name) {
            return i.ty();
        }
        match name {
            "f32" => return Ty::F32,
            "f64" => return Ty::F64,
            _ => {}
        }
    }
    // What a list, a tuple, a function or an iterator hands over.
    let part = |e: &ra_ap_hir::Type<'_>| {
        cell_part(sema, from, e).unwrap_or_else(|| convert(sema, from, e))
    };
    if let Some(elem) = ty.as_slice() {
        return Ty::Vec(Box::new(part(&elem)));
    }
    if let Some((elem, _)) = ty.as_array(db) {
        return Ty::Vec(Box::new(part(&elem)));
    }
    // `[T; N]` with a const-generic `N` has no known length; the walk visits `T` right after it.
    if ty.is_array() {
        let mut visits = Vec::new();
        ty.walk(db, |t| {
            if visits.len() < 2 {
                visits.push(t);
            }
        });
        if let Some(elem) = visits.get(1) {
            return Ty::Vec(Box::new(part(elem)));
        }
    }
    if ty.is_tuple() {
        return Ty::Tuple(ty.tuple_fields(db).iter().map(&part).collect());
    }
    if crate::lower::writers::is_writer(db, ty) {
        return crate::lower::std_map::io::any_writer();
    }
    if let Some(p) = crate::lower::iter_params::of(db, ty) {
        let item = match &p.fixed {
            Some(t) => convert(sema, from, t),
            None => Ty::Param(p.name),
        };
        return Ty::Iter(Box::new(item));
    }
    if let Some(owner) = crate::lower::iter_params::item_owner(db, ty) {
        return Ty::Param(owner);
    }
    // `f: impl Fn(A) -> B` is an unnamed parameter; it maps like the bound it stands for.
    // `F: Fn(i32) -> bool` is used as its functional interface (`Predicate<Integer>`) too.
    if let Some(p) = ty.as_type_param(db)
        && let Some(t) = crate::lower::into_params::target(sema, from, p)
    {
        return t;
    }
    if let Some(p) = ty.as_type_param(db)
        && !p.is_implicit(db)
        && !(ty.as_callable(db).is_some()
            && p.trait_bounds(db)
                .iter()
                .any(|t| matches!(t.name(db).as_str(), "Fn" | "FnMut" | "FnOnce")))
        // `I: Iterator<Item = T>` is a `Stream<T>`.
        && !(ty.clone().iterator_item(db).is_some()
            && p.trait_bounds(db).iter().any(|t| t.name(db).as_str() == "Iterator"))
        && into_iter_item(sema, from, ty).is_none()
    {
        use ra_ap_hir::HasSource;
        let as_ref = p
            .trait_bounds(db)
            .iter()
            .any(|t| t.name(db).as_str() == "AsRef");
        if as_ref
            && let Some(src) = p.merge().source(db)
            && let Some(ra_ap_syntax::ast::TypeOrConstParam::Type(tp)) = src.value.left()
            && let Some(t) = as_ref_target(&tp)
        {
            return t;
        }
        return Ty::Param(crate::lower::iter_params::java_name(db, p));
    }
    // `I: IntoIterator<Item = T>` too: call sites pass a stream of their collection.
    if let Some(item) = into_iter_item(sema, from, ty) {
        return Ty::Iter(Box::new(item));
    }
    // `dyn Trait` / `impl Trait` of a crate trait become its interface; std traits (Fn*, Iterator)
    // fall through to the callable / iterator mappings below.
    if let Some(tr) = ty
        .as_type_param(db)
        .and_then(|p| crate::lower::open::self_param_of(db, p))
        && crate::lower::open::self_typed(db, tr)
    {
        return Ty::Param("Self".into());
    }
    if let Some(tr) = ty
        .as_dyn_trait()
        .or_else(|| ty.as_impl_traits(db).and_then(|mut it| it.next()))
        && tr.module(db).krate(db).origin(db).is_local()
    {
        // Any value may be behind it, std ones too.
        if crate::lower::open::is_open(db, tr) {
            return Ty::Param("Object".into());
        }
        return Ty::Adt {
            name: tr.name(db).as_str().to_string(),
            java: trait_java_name(db, from, tr),
            args: vec![],
            written: false,
        };
    }
    // `dyn Debug` / `dyn Display`: printed by its runtime class, like a generic value.
    if let Some(tr) = ty.as_dyn_trait()
        && matches!(tr.name(db).as_str(), "Debug" | "Display")
        && tr.module(db).krate(db).origin(db).is_lang()
    {
        return Ty::Param("Object".into());
    }
    let args: Vec<Ty> = ty.type_arguments().map(|t| part(&t)).collect();
    let arg = |i: usize| Box::new(args.get(i).cloned().unwrap_or(Ty::Other("?".into())));
    if let Some(adt) = ty.as_adt() {
        // A type declared inside a function is hoisted to its file's class.
        let module = adt.module(db).nearest_non_block_module(db);
        let krate = module.krate(db);
        let name = adt.name(db).as_str().to_string();
        if krate.origin(db).is_local() {
            // Same escaping as the class declaration (`List` would shadow java.util.List).
            let class = crate::lower::escape_keyword(&name);
            let java = if module == from {
                shown(db, from, class, false)
            } else {
                format!("{}.{}", module_class_from(sema.db, from, module), class)
            };
            let args = crate::lower::iter_params::adt_args(db, adt, ty.type_arguments().collect())
                .iter()
                .flatten()
                .map(&part)
                .collect();
            let written = matches!(adt, ra_ap_hir::Adt::Enum(e) if is_written(e));
            return Ty::Adt {
                name,
                java,
                args,
                written,
            };
        }
        if matches!(
            krate.origin(db),
            ra_ap_ide_db::base_db::CrateOrigin::Lang(
                LangCrateOrigin::Std | LangCrateOrigin::Core | LangCrateOrigin::Alloc
            )
        ) {
            match name.as_str() {
                "String" => return Ty::Str,
                // Paths are their text (`std::path::Display` too).
                "PathBuf" | "Path" | "OsString" | "OsStr" | "Display" => return Ty::Str,
                "Vec" => return Ty::Vec(arg(0)),
                "HashMap" => {
                    return Ty::Map {
                        ordered: false,
                        k: arg(0),
                        v: arg(1),
                    };
                }
                "BTreeMap" => {
                    return Ty::Map {
                        ordered: true,
                        k: arg(0),
                        v: arg(1),
                    };
                }
                "HashSet" => {
                    return Ty::Set {
                        ordered: false,
                        t: arg(0),
                    };
                }
                "BTreeSet" => {
                    return Ty::Set {
                        ordered: true,
                        t: arg(0),
                    };
                }
                "VecDeque" | "LinkedList" => return Ty::Deque(arg(0)),
                // Not `BTreeMap`'s `Range`, which is an iterator.
                "Range" | "RangeInclusive"
                    if krate.origin(db)
                        == ra_ap_ide_db::base_db::CrateOrigin::Lang(LangCrateOrigin::Core) =>
                {
                    return Ty::Range {
                        inclusive: name == "RangeInclusive",
                        t: arg(0),
                    };
                }
                "BinaryHeap" => return Ty::Heap(arg(0)),
                // A `OnceCell` is an `Optional` written at most once.
                "Option" | "OnceCell" => return Ty::Option(arg(0)),
                // `[u8]::utf8_chunks` items: the valid text and the invalid bytes after it.
                "Utf8Chunk" => {
                    return Ty::Tuple(vec![
                        Ty::Str,
                        Ty::Vec(Box::new(Ty::Int(crate::ty::Int::U8))),
                    ]);
                }
                "Result" => return Ty::Result(arg(0), arg(1)),
                "Box" | "Rc" | "Arc" | "Weak" | "RefCell" | "Cell" | "Reverse" | "Wrapping"
                | "Ref" | "RefMut" | "Pin" | "ManuallyDrop" | "Cow" | "Mutex" | "RwLock"
                | "MutexGuard" | "RwLockReadGuard" | "RwLockWriteGuard" => {
                    let held = ty.type_arguments().next();
                    return held.map_or(Ty::Other("?".into()), |t| convert(sema, from, &t));
                }
                // Runtime classes from `thread_helpers.java`.
                "JoinHandle" | "ScopedJoinHandle" | "Sender" | "SyncSender" | "Receiver" => {
                    let java = match name.as_str() {
                        "ScopedJoinHandle" => "JoinHandle",
                        "SyncSender" => "Sender",
                        n => n,
                    };
                    return Ty::Adt {
                        name: java.to_string(),
                        java: java.to_string(),
                        args: vec![*arg(0)],
                        written: false,
                    };
                }
                // Qualified: a program may well have its own `Condition`.
                "Condvar" | "Barrier" => {
                    let java = match name.as_str() {
                        "Condvar" => crate::lower::std_map::sync::CONDITION,
                        _ => crate::lower::std_map::sync::PHASER,
                    };
                    return Ty::Adt {
                        name,
                        java: java.to_string(),
                        args: Vec::new(),
                        written: false,
                    };
                }
                "WaitTimeoutResult" | "BarrierWaitResult" => return Ty::Bool,
                // What `write!` appends to.
                "Formatter" => {
                    return Ty::Adt {
                        name,
                        java: "StringBuilder".into(),
                        args: Vec::new(),
                        written: false,
                    };
                }
                "Scope" => {
                    return Ty::Adt {
                        name: "Scope".into(),
                        java: "Scope".into(),
                        args: Vec::new(),
                        written: false,
                    };
                }
                n if let Some(inner) = crate::ty::atomic_inner(n, args.first().cloned()) => {
                    return inner;
                }
                "Ordering" => return Ty::Ordering,
                "ExitCode" => return Ty::Int(crate::ty::Int::U8),
                // Its Display text; `{:?}` prints that in quotes.
                "TryFromSliceError" => return Ty::Str,
                _ => {}
            }
        }
    }
    // An unknown type claims to be a function that returns itself.
    if !ty.is_unknown()
        && let Some(c) = ty.as_callable(db)
    {
        let params = c.params(db).iter().map(|p| part(p.ty())).collect();
        let ret = part(&c.return_type(db));
        return Ty::Fn {
            params,
            ret: Box::new(ret),
        };
    }
    if ty.clone().impls_iterator(db)
        && let Some(item) = ty.clone().iterator_item(db)
    {
        return Ty::Iter(Box::new(part(&item)));
    }
    let text = ty
        .display(db, from.krate(db).to_display_target(db))
        .to_string();
    // `Self::Out` inside a crate trait is the interface's type parameter `Out`.
    if ty
        .as_associated_type_parent_trait(db)
        .is_some_and(|tr| tr.module(db).krate(db).origin(db).is_local())
        && (text.starts_with("Self::") || text.starts_with("<Self as "))
        && let Some(name) = text.rsplit("::").next()
    {
        return Ty::Param(name.to_string());
    }
    if let Some(t) = projected(db, ty, &text) {
        return convert(sema, from, &t);
    }
    match fn_assoc(db, ty, &text) {
        Some(name) => Ty::Param(name),
        None => Ty::Other(text),
    }
}

// `G::Node` in `fn walk<G: Graph>`: the method declares a `GNode` of its own.
fn fn_assoc(db: &RootDatabase, ty: &ra_ap_hir::Type<'_>, text: &str) -> Option<String> {
    let tr = ty.as_associated_type_parent_trait(db)?;
    let mut parts = Vec::new();
    ty.walk(db, |t| parts.push(t));
    let p = parts.get(1)?.as_type_param(db)?;
    has_fn_assocs(db, p, tr)
        .then(|| crate::lower::iter_params::java_name(db, p) + text.rsplit("::").next().unwrap())
}

// Whether `p`, bounded by `tr`, gets a Java type parameter for each of `tr`'s associated types.
pub fn has_fn_assocs(db: &RootDatabase, p: ra_ap_hir::TypeParam, tr: ra_ap_hir::Trait) -> bool {
    use crate::lower::open::{Kind, kind, self_typed};
    matches!(p.parent(db), ra_ap_hir::GenericDef::Function(_))
        && !p.is_implicit(db)
        && tr.module(db).krate(db).origin(db).is_local()
        && p.trait_bounds(db).contains(&tr)
        && matches!(kind(db, tr), Kind::Closed)
        && !self_typed(db, tr)
}

// `<Eval as Visitor>::Output`: what `impl Visitor for Eval` says it is.
fn projected<'db>(
    db: &'db RootDatabase,
    ty: &ra_ap_hir::Type<'db>,
    text: &str,
) -> Option<ra_ap_hir::Type<'db>> {
    let tr = ty.as_associated_type_parent_trait(db)?;
    let name = text.rsplit("::").next()?;
    let alias = tr.items(db).into_iter().find_map(|i| match i {
        ra_ap_hir::AssocItem::TypeAlias(a) if a.name(db).as_str() == name => Some(a),
        _ => None,
    })?;
    let mut parts = Vec::new();
    ty.walk(db, |t| parts.push(t));
    let owner = parts.get(1)?;
    let t = owner.normalize_trait_assoc_type(db, &[], alias)?;
    (t.as_associated_type_parent_trait(db).is_none()).then_some(t)
}
