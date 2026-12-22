// The only module that talks to rust-analyzer's project loading and type representation.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use ra_ap_hir::{Adt, Crate, HirDisplay, Module, ModuleSource, Semantics};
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
        for krate in Crate::all(db) {
            if !krate.origin(db).is_local() {
                continue;
            }
            let package = krate
                .display_name(db)
                .map(|n| n.to_string())
                .unwrap_or_else(|| "main".into())
                .replace('-', "_");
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
                let is_root = module.is_crate_root(db);
                let class_name = if is_root {
                    "Main".to_string()
                } else {
                    module_class_name(db, module)
                };
                units.push(Unit {
                    package: package.clone(),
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
    let rust = module
        .name(db)
        .map(|n| n.as_str().to_string())
        .unwrap_or_default();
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
                return rust;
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
                return rust;
            }
            stack.push(child);
        }
    }
    pascal
}

// Fully qualified Java class path of a module, e.g. `Main`, `Geometry`, `Geometry.Inner`.
pub fn module_java_path(db: &RootDatabase, module: Module) -> String {
    if module.is_crate_root(db) {
        return "Main".into();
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

// Module class name as seen from `from`: relative inside one file, qualified across files.
pub fn module_class_from(db: &RootDatabase, from: Module, module: Module) -> String {
    if from == module {
        return module_java_path(db, module);
    }
    if top_module(db, module) == from {
        let full = module_java_path(db, module);
        let top = module_java_path(db, from);
        if let Some(rel) = full.strip_prefix(&format!("{top}.")) {
            return rel.to_string();
        }
    }
    module_java_path(db, module)
}

// Java name of a trait as seen from module `from`.
pub fn trait_java_name(db: &RootDatabase, from: Module, tr: ra_ap_hir::Trait) -> String {
    let name = tr.name(db).as_str().to_string();
    if tr.module(db) == from {
        name
    } else {
        format!("{}.{}", module_class_from(db, from, tr.module(db)), name)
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
// `Rc<RefCell<i32>>` as a type argument: Java shares it as a one-element `int[]`, like a local.
fn shared_cell(
    sema: &Semantics<'_, RootDatabase>,
    from: Module,
    ty: &ra_ap_hir::Type<'_>,
) -> Option<Ty> {
    let db = sema.db;
    let mut t = ty.clone();
    let mut shared = false;
    loop {
        match t.as_adt()?.name(db).as_str() {
            "Rc" | "Arc" => shared = true,
            "Box" | "Pin" => {}
            "Cell" | "RefCell" | "Mutex" | "RwLock" => {
                let inner = convert(sema, from, &t.type_arguments().next()?);
                return (shared && crate::lower::is_cell_value_ty(&inner))
                    .then(|| Ty::CellArray(Box::new(inner)));
            }
            name => {
                let first = t.type_arguments().next().map(|a| convert(sema, from, &a));
                let inner = crate::ty::atomic_inner(name, first)?;
                return shared.then(|| Ty::CellArray(Box::new(inner)));
            }
        }
        let next = t.type_arguments().next()?;
        t = next;
    }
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
    let elem_ty = |e: &ra_ap_hir::Type<'_>| {
        shared_cell(sema, from, e).unwrap_or_else(|| convert(sema, from, e))
    };
    if let Some(elem) = ty.as_slice() {
        return Ty::Vec(Box::new(elem_ty(&elem)));
    }
    if let Some((elem, _)) = ty.as_array(db) {
        return Ty::Vec(Box::new(elem_ty(&elem)));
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
            return Ty::Vec(Box::new(elem_ty(elem)));
        }
    }
    if ty.is_tuple() {
        return Ty::Tuple(
            ty.tuple_fields(db)
                .iter()
                .map(|t| convert(sema, from, t))
                .collect(),
        );
    }
    // `f: impl Fn(A) -> B` is an unnamed parameter; it maps like the bound it stands for.
    // `F: Fn(i32) -> bool` is used as its functional interface (`Predicate<Integer>`) too.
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
        return Ty::Param(p.name(db).as_str().to_string());
    }
    // `I: IntoIterator<Item = T>` too: call sites pass a stream of their collection.
    if let Some(item) = into_iter_item(sema, from, ty) {
        return Ty::Iter(Box::new(item));
    }
    // `dyn Trait` / `impl Trait` of a crate trait become its interface; std traits (Fn*, Iterator)
    // fall through to the callable / iterator mappings below.
    if let Some(tr) = ty
        .as_dyn_trait()
        .or_else(|| ty.as_impl_traits(db).and_then(|mut it| it.next()))
        && tr.module(db).krate(db).origin(db).is_local()
    {
        return Ty::Adt {
            name: tr.name(db).as_str().to_string(),
            java: trait_java_name(db, from, tr),
            args: vec![],
        };
    }
    let args: Vec<Ty> = ty
        .type_arguments()
        .map(|t| shared_cell(sema, from, &t).unwrap_or_else(|| convert(sema, from, &t)))
        .collect();
    let arg = |i: usize| Box::new(args.get(i).cloned().unwrap_or(Ty::Other("?".into())));
    if let Some(adt) = ty.as_adt() {
        let module = adt.module(db);
        let krate = module.krate(db);
        let name = adt.name(db).as_str().to_string();
        if krate.origin(db).is_local() {
            // Same escaping as the class declaration (`List` would shadow java.util.List).
            let class = crate::lower::escape_keyword(&name);
            let java = if module == from {
                class
            } else {
                format!("{}.{}", module_class_from(sema.db, from, module), class)
            };
            let args = match adt {
                Adt::Struct(_) | Adt::Enum(_) | Adt::Union(_) => args.clone(),
            };
            return Ty::Adt { name, java, args };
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
                "VecDeque" => return Ty::Deque(arg(0)),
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
                    return *arg(0);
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
                    };
                }
                "Scope" => {
                    return Ty::Adt {
                        name: "Scope".into(),
                        java: "Scope".into(),
                        args: Vec::new(),
                    };
                }
                n if let Some(inner) = crate::ty::atomic_inner(n, args.first().cloned()) => {
                    return inner;
                }
                "Ordering" => return Ty::Ordering,
                _ => {}
            }
        }
    }
    if let Some(c) = ty.as_callable(db) {
        let params = c
            .params(db)
            .iter()
            .map(|p| convert(sema, from, p.ty()))
            .collect();
        let ret = convert(sema, from, &c.return_type(db));
        return Ty::Fn {
            params,
            ret: Box::new(ret),
        };
    }
    if ty.clone().impls_iterator(db)
        && let Some(item) = ty.clone().iterator_item(db)
    {
        return Ty::Iter(Box::new(convert(sema, from, &item)));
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
    Ty::Other(text)
}
