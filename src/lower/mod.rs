// Rust syntax tree (+ semantics) -> JIR. One submodule per construct family.

// Generated lambda parameters (`x`, or `p = "parts"`), free again for the next lambda once named.
macro_rules! lambda_params {
    ($cx:expr; $($v:ident $(= $base:literal)?),+) => {
        $(let $v = $cx.fresh_param(lambda_params!(@base $v $($base)?));)+
        $($cx.release_param(&$v);)+
    };
    (@base $v:ident $base:literal) => { $base };
    (@base $v:ident) => { stringify!($v) };
}

mod bounds;
pub mod builders;
pub mod calls;
pub mod conversions;
pub mod copies;
mod entry;
mod eval_order;
pub mod expr;
pub mod fmt;
pub mod generics;
pub mod indexed;
pub mod into_params;
pub mod items;
pub mod iter;
pub mod iter_params;
mod lengths;
pub mod macros;
pub mod mutret;
pub mod open;
mod pads;
pub mod pat;
pub mod ranges;
pub mod senders;
pub mod shared;
mod slots;
pub mod std_map;
pub mod stmt;
pub mod throws;
pub mod traits;
pub mod tuples;
mod twins;
pub mod values;
pub mod views;
mod visitors;
mod warnings;
pub mod wide;
pub mod writers;

use std::collections::{BTreeSet, HashMap, HashSet};

use ra_ap_hir::{Module, Semantics};
use ra_ap_ide_db::{FileId, RootDatabase};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, ast};

use crate::comments::{self, Comment, Comments};
use crate::frontend::{self, Unit};
use crate::jir::{self, Expr, JavaFile};
use crate::report::Diag;
use crate::ty::Ty;

pub struct Cx<'a, 'db> {
    pub sema: &'a Semantics<'db, RootDatabase>,
    pub db: &'db RootDatabase,
    pub module: Module,
    pub class_name: String,
    // Java name of `Self` while lowering an impl/trait body (defaults to the module class).
    pub self_ty_java: String,
    // What `Self` is while a trait's default function is copied into an impl's class.
    pub self_ty: Option<Ty>,
    // What `self` means in the body being lowered (`this`, or a parameter of a static method).
    pub self_name: String,
    // Inside an `impl Display` body: `?` on `write!` is dropped.
    pub in_display: bool,
    line_starts: Vec<u32>,
    pub imports: BTreeSet<String>,
    pub conversions: conversions::Conversions,
    // A trait default with no `self` copied into an impl: `Self::NAME` is that impl's static.
    pub static_self: Option<String>,
    // The file runs threads or channels: `main` takes the global lock (`thread_helpers.java`).
    pub uses_threads: bool,
    pub shared: shared::Shared,
    pub is_root: bool,
    pub diags: Vec<Diag>,
    // Correct output, but worth knowing (e.g. an operation slower than in Rust).
    pub warnings: Vec<Diag>,
    // Lexical scopes of the current method: Rust name -> Java name.
    scopes: Vec<HashMap<String, String>>,
    // Temporary name aliases: Rust name -> already-rendered Java text (pattern bindings in guards).
    aliases: Vec<HashMap<String, String>>,
    // Java names declared anywhere in the current method (Java forbids shadowing locals).
    method_names: HashSet<String>,
    tmp_counter: u32,
    // Declared return type of the function being lowered.
    pub ret_ty: Option<Ty>,
    // Code appended to the file's last line (entry point, generated records, fields).
    pub file_trailer: Vec<String>,
    // `STDIN` was declared above a static initializer that reads it, not on the last line.
    pub stdin_hoisted: bool,
    // Set when the program uses `Result`, so `Result.java` gets written.
    pub needs_result: bool,
    // Enclosing loops/labeled blocks: (Java label, variable receiving `break value`).
    pub loops: Vec<LoopFrame>,
    // Number of enclosing Java switch statements (affects unlabeled `break`).
    pub switch_depth: u32,
    // Locals stored in one-element arrays (`int[] n = {0}`): `&mut` targets and closure-mutated vars.
    pub cells: HashSet<ra_ap_hir::Local<'db>>,
    // `String` locals appended to in a loop, held in a `StringBuilder`.
    pub builders: HashSet<ra_ap_hir::Local<'db>>,
    // `&str` locals kept as (base, start offset); see `views`.
    pub views: HashMap<ra_ap_hir::Local<'db>, views::View>,
    // Struct/array types changed in place somewhere in the crate (computed on first use; see `values`).
    pub mutated: Option<values::Mutated>,
    // Type parameters some use fills with a type whose copies need their own objects.
    pub copied_params: Option<HashSet<ra_ap_hir::TypeParam>>,
    pub fn_def: Option<ra_ap_hir::Function>,
    // Functions found to copy a `T` without the `UnaryOperator<T>` that does it.
    pub learned: std::cell::RefCell<Learned>,
    pub wide: std::rc::Rc<wide::Wide<'db>>,
    // Expressions being lowered before their value is cast for its place (see `wide`).
    pub uncast: HashSet<SyntaxNode>,
    // `(trait, const)` pairs read through a type parameter or `Self` (computed on first use).
    pub generic_consts: Option<HashSet<(String, String)>>,
    // The statement-level call whose `&mut field` arguments may use a temporary cell, and the
    // write-backs that must follow that statement.
    pub write_back_call: Option<SyntaxNode>,
    pub write_backs: Vec<jir::Stmt>,
    // Lambda parameter names used in the current statement (see `release_param`).
    pub stmt_lambda_names: HashSet<String>,
    param_mode: bool,
    // Locals that *are* a one-element array: `Cell<i32>`/`RefCell<i32>` handles (`int[] c = {0}`).
    pub cell_handles: HashSet<ra_ap_hir::Local<'db>>,
    // >0 while lowering a closure body: statements hoisted to `out` would run only once, outside it.
    pub lambda_depth: u32,
    // This closure becomes a block, so a value used twice may go to a temporary first.
    pub hoist_in_lambda: bool,
    // Iterator locals pulled with `next()`/`peek()`: Java `ListIterator` + the backing list's name.
    pub pulled_iters: HashMap<ra_ap_hir::Local<'db>, String>,
    // `for x in v.iter_mut()` over immutable values: `x` stands for `list.get(idx)`.
    pub elem_aliases: HashMap<ra_ap_hir::Local<'db>, (String, String, ElemAliasKind)>,
    // Whether a local is a `MutRef` or a container of them, as decided so far (`slots`).
    pub known: Learned,
    // The Java classes of the program's modules.
    pub module_names: HashSet<String>,
    // The source file, which `include_str!` paths start from.
    pub path: std::path::PathBuf,
    // Type parameters bounded by a crate trait: only crate types stand for them.
    pub crate_params: HashSet<String>,
    // Matched expressions, and patterns inside `Some(..)`, whose place has a Java name.
    pub scrut_aliases: HashMap<SyntaxNode, (String, String, ElemAliasKind)>,
    // The Java variables a variant pattern binds, by field.
    pub variant_parts: HashMap<SyntaxNode, Vec<Option<String>>>,
    // Lowering a function of `known.slot_fns`: its `&mut T`s are `MutRef<T>`s.
    pub generic_slots: std::cell::Cell<bool>,
    // Type parameters here that compare only through a cast (see `bounds`).
    pub loose_params: Vec<String>,
    // Impls another one stands for (see `twins`).
    pub forwarders: Vec<ra_ap_hir::Impl>,
    pub slot_locals: std::cell::RefCell<HashMap<ra_ap_hir::Local<'db>, bool>>,
    // Range locals stepped by hand; see `ranges`.
    pub stepped: std::cell::RefCell<HashMap<ra_ap_hir::Local<'db>, bool>>,
    // A range being lowered as a value where Rust iterates it.
    pub range_value: Option<SyntaxNode>,
    // Expressions already evaluated into a Java local.
    pub held: HashMap<SyntaxNode, jir::Expr>,
    // What the last declared name stood for before, in the same scope.
    shadowed: Option<String>,
    // The methods of an enum that take only `self`.
    pub getters: std::cell::RefCell<HashMap<ra_ap_hir::Enum, HashSet<String>>>,
    // Operands whose Java text `eval_order` looks for in the call they are lowered into.
    pub watched: HashMap<SyntaxNode, Option<String>>,
    // Whether a function of the crate prints or changes anything.
    pub fn_effects: std::cell::RefCell<HashMap<ra_ap_hir::Function, bool>>,
    // The binder of an `Entry::Occupied(e)` pattern -> its map and key.
    pub entry_aliases: HashMap<ra_ap_hir::Local<'db>, (String, String)>,
    // Every (Rust type, Java class) the crate stores as `dyn Any`; filled at the first downcast.
    pub any_sources: Option<std::collections::HashSet<(String, String)>>,
    // Set while lowering the closure of an `IntStream.range` chain: what its `(a, b)` fields read.
    pub indexed_params: Option<Vec<indexed::Item>>,
    // The chain's index: the Rust name a stage gives it, then the Java name every stage shares.
    pub indexed_index: (Option<String>, Option<String>),
    // Local ADTs implementing Iterator/Deref, recorded for their use sites.
    pub local_traits: HashMap<String, traits::TraitImpls>,
    // macro_rules! arms lowered as static methods: macro name -> Java method name.
    pub macro_methods: HashMap<String, String>,
    // Those methods, placed among the class members by line when the file is done.
    pub macro_method_defs: Vec<crate::jir::Method>,
    // While lowering such a method: expansion tree root and expansion offset -> definition line.
    pub macro_lines: Option<(SyntaxNode, HashMap<u32, u32>)>,
    // `env::args()` was used, so the entry point keeps the command-line arguments.
    pub uses_args: bool,
    // No byte-level reads anywhere in the file: stdin is a `BufferedReader` read by lines.
    pub stdin_lines: bool,
    // No file is opened: a reader typed by a type parameter (`Scanner<R: BufRead>`) is stdin.
    pub generic_reader_stdin: bool,
    // The array literal being lowered initializes a binding that is only ever read: `List.of`.
    pub read_only_literal: bool,
    // `let x = <init>;` where lowering `init` ends in a fresh local (`?`, `parse`): that local is
    // declared as `x` itself. Set by the let, taken via `take_let_target`.
    pub try_let: Option<(SyntaxNode, String)>,
    pub try_let_declared: Option<String>,
    // A name chosen by the caller for the next parse result (see `result_name`).
    pub pending_name: Option<String>,
    // Simple mode: Java names of types whose derived Debug is their `toString()` (no Display).
    pub debug_to_string: HashSet<String>,
    // Simple mode: functions returning their `&mut` primitive parameter (see `mutret`).
    pub mut_returns: HashMap<ra_ap_hir::Function, usize>,
    // Simple mode: `&mut String` parameters and the locals handed to them, as `StringBuilder`s.
    pub builder_params: HashSet<(ra_ap_hir::Function, usize)>,
    pub builder_locals: HashSet<ra_ap_hir::Local<'db>>,
    // Functions needing a `Supplier<T>` per type parameter (`T::default()`), and this method's.
    // Lowering an impl written in another module than its type: everything goes on this line.
    pub fixed_line: Option<u32>,
    // Java names of the constants and functions declared inside function bodies.
    pub local_names: HashMap<ra_ap_hir::ModuleDef, String>,
    pub supplier_fns: HashMap<ra_ap_hir::Function, Vec<(String, generics::Need)>>,
    // Const generics a struct keeps as fields (`lengths`).
    pub carried: HashMap<ra_ap_hir::Struct, Vec<String>>,
    pub suppliers: HashMap<(String, generics::Need), String>,
    // Their parameters, while lowering those functions: `*n` is just `n`.
    pub returned_params: HashSet<ra_ap_hir::Local<'db>>,
    // Every identifier in the Rust file: generated names never take one of these.
    file_idents: HashSet<String>,
    // Java names of `let` locals declared inside macro expansions, and outside them.
    pub macro_locals: HashSet<String>,
    pub user_locals: HashSet<String>,
    // User locals renamed for a clash (`s3` for Rust `s`): Java name, Rust name.
    pub renamed_locals: Vec<(String, String)>,
}

// Per-method state saved around lowering a nested method (a macro method generated mid-body).
pub struct NestedState<'db> {
    method: MethodState,
    tmp_counter: u32,
    cells: HashSet<ra_ap_hir::Local<'db>>,
    cell_handles: HashSet<ra_ap_hir::Local<'db>>,
    pulled_iters: HashMap<ra_ap_hir::Local<'db>, String>,
    elem_aliases: HashMap<ra_ap_hir::Local<'db>, (String, String, ElemAliasKind)>,
    lambda_depth: u32,
    in_display: bool,
    macro_lines: Option<(SyntaxNode, HashMap<u32, u32>)>,
}

#[derive(Clone)]
pub enum ElemAliasKind {
    List,
    Map,
    Entry,
    // A string's char, `s.charAt(i)`: read-only.
    Char,
    // A `MutRef` (see `slots`), read with `get()` and written with `set(v)`.
    Slot,
    // A plain Java place, `s.a`.
    Place,
    // One field of a tuple in a slot (`for (a, b) in v.iter_mut()`): writes rebuild the tuple.
    Field {
        slot: Box<ElemAliasKind>,
        index: usize,
        whole: Ty,
    },
    // The value of an `Optional` in a slot (`Some(n) = &mut self.o`): writes make a new one.
    Some(Box<ElemAliasKind>),
    // One field of an enum value in a slot (`Shape::Circle(r) = &mut self.shape`), likewise.
    Variant {
        slot: Box<ElemAliasKind>,
        payload: Payload,
    },
}

#[derive(Clone)]
pub struct Payload {
    // `new Shape.Circle(..)`, and the type a cast to that variant names.
    pub ctor: String,
    pub cast: String,
    // The variant's Java field names, and which one this is.
    pub fields: Vec<String>,
    pub at: usize,
    // The pattern, whose Java variables hold the other fields (`Cx::variant_parts`).
    pub pat: SyntaxNode,
    // The Java variable holding this field, kept up to date by writes.
    pub var: Option<String>,
}

#[derive(Clone, Debug)]
pub struct LoopFrame {
    pub rust_label: Option<String>,
    pub java_label: Option<String>,
    // Where `break value` sends the value (a local, or the method's return).
    pub value_dest: Option<stmt::Dest>,
    // `cx.switch_depth` when the loop was entered.
    pub switch_depth: u32,
    // Labeled block rather than a loop (unlabeled `break` skips it).
    pub is_block: bool,
}

// Method-scoped state, saved while lowering a nested item (a local `fn`).
pub struct MethodState {
    scopes: Vec<HashMap<String, String>>,
    method_names: HashSet<String>,
    ret_ty: Option<Ty>,
    loops: Vec<LoopFrame>,
    switch_depth: u32,
    fn_def: Option<ra_ap_hir::Function>,
    generic_slots: bool,
}

pub struct Lowered {
    pub file: JavaFile,
    pub comments: Comments,
    pub trailer: String,
    pub last_line: u32,
    pub diags: Vec<Diag>,
    pub warnings: Vec<Diag>,
    pub needs_result: bool,
    // The crate has several files, and threads: they share `ThreadHelpers.java`.
    pub thread_file: bool,
    pub learned: Learned,
    // `FnN` / `ConsumerN` interfaces: name and declaration.
    pub shared_types: Vec<crate::ty::SharedType>,
    // 1-based Rust lines that are empty (simple mode keeps them as blank lines).
    pub blank_lines: HashSet<u32>,
    // Simple mode: macro locals to inline, and clash renames to undo.
    pub hints: crate::javafmt::Hints,
}

// Names each non-std dependency once, at its first use, so later per-call errors have a cause.
fn report_external_crates(cx: &mut Cx, root: &SyntaxNode) {
    let mut seen = HashSet::new();
    for path in root.descendants().filter_map(ast::Path::cast) {
        if path.qualifier().is_some() {
            continue;
        }
        let Some(ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::Module(m))) =
            cx.sema.resolve_path(&path)
        else {
            continue;
        };
        let krate = m.krate(cx.db);
        if !m.is_crate_root(cx.db) || !krate.origin(cx.db).is_lib() {
            continue;
        }
        let name = krate
            .display_name(cx.db)
            .map(|n| n.to_string())
            .unwrap_or_else(|| path.syntax().text().to_string());
        if seen.insert(name.clone()) {
            cx.error(
                path.syntax(),
                format!("external crate `{name}` is not supported (only std)"),
            );
            if let Some(d) = cx.diags.last_mut() {
                d.label = "not in std".into();
                d.help = Some("the Java uses only the JDK: write this part with std".into());
            }
        }
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct Learned {
    // Functions that need a copier for a type parameter.
    pub copiers: Vec<(ra_ap_hir::Function, String)>,
    // Functions whose returned `&mut T` some caller fills with a value Java can't share.
    pub slot_fns: Vec<ra_ap_hir::Function>,
    // Enums a `&mut` is written through.
    pub enums: Vec<ra_ap_hir::Enum>,
    // Functions whose `T: Ord` can't be a Java bound (see `bounds`).
    pub loose_fns: Vec<ra_ap_hir::Function>,
    // Simple mode: error types another file throws, as their own file's class and their name in it.
    pub exceptions: Vec<(String, String)>,
    // Functions whose `Fn(&mut T)` parameters are handed a `MutRef<T>` (see `visitors`).
    pub visit_fns: Vec<ra_ap_hir::Function>,
}

impl Learned {
    pub fn add(&mut self, other: &Learned) {
        for c in &other.copiers {
            if !self.copiers.contains(c) {
                self.copiers.push(c.clone());
            }
        }
        for f in &other.slot_fns {
            if !self.slot_fns.contains(f) {
                self.slot_fns.push(*f);
            }
        }
        for e in &other.exceptions {
            if !self.exceptions.contains(e) {
                self.exceptions.push(e.clone());
            }
        }
        for f in &other.loose_fns {
            if !self.loose_fns.contains(f) {
                self.loose_fns.push(*f);
            }
        }
        for f in &other.visit_fns {
            if !self.visit_fns.contains(f) {
                self.visit_fns.push(*f);
            }
        }
        for e in &other.enums {
            if !self.enums.contains(e) {
                self.enums.push(*e);
            }
        }
    }
}

// `single`: the crate is this one file. `known`: what earlier rounds learned.
pub fn lower_unit<'db>(
    sema: &Semantics<'db, RootDatabase>,
    unit: &Unit,
    single: bool,
    known: &Learned,
    wide: &std::rc::Rc<wide::Wide<'db>>,
) -> Lowered {
    crate::frontend::enter_package(&unit.crates);
    let file = sema.parse(unit.file_id);
    crate::tuples::clear();
    crate::ty::take_big_seen();
    crate::ty::take_shared_types();
    let text = file.syntax().text().to_string();
    let mut line_starts = vec![0u32];
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            line_starts.push(i as u32 + 1);
        }
    }
    let mut cx = Cx {
        sema,
        db: sema.db,
        module: unit.module,
        class_name: unit.class_name.clone(),
        self_ty_java: unit.class_name.clone(),
        self_ty: None,
        self_name: "this".into(),
        in_display: false,
        line_starts,
        imports: BTreeSet::new(),
        conversions: Default::default(),
        static_self: None,
        uses_threads: false,
        shared: shared::Shared::default(),
        is_root: unit.is_root,
        diags: Vec::new(),
        warnings: Vec::new(),
        scopes: Vec::new(),
        aliases: Vec::new(),
        method_names: HashSet::new(),
        tmp_counter: 0,
        ret_ty: None,
        file_trailer: Vec::new(),
        stdin_hoisted: false,
        needs_result: false,
        loops: Vec::new(),
        switch_depth: 0,
        cells: HashSet::new(),
        builders: HashSet::new(),
        views: HashMap::new(),
        mutated: None,
        copied_params: None,
        fn_def: None,
        learned: Default::default(),
        known: known.clone(),
        wide: wide.clone(),
        uncast: HashSet::new(),
        generic_consts: None,
        write_back_call: None,
        write_backs: Vec::new(),
        stmt_lambda_names: HashSet::new(),
        param_mode: false,
        cell_handles: HashSet::new(),
        lambda_depth: 0,
        hoist_in_lambda: false,
        pulled_iters: HashMap::new(),
        elem_aliases: HashMap::new(),
        path: unit.path.clone(),
        crate_params: HashSet::new(),
        module_names: crate::frontend::package_modules(sema.db)
            .into_iter()
            .filter(|m| m.name(sema.db).is_some())
            .map(|m| crate::frontend::module_java_path(sema.db, m))
            .filter_map(|p| p.split('.').next().map(str::to_string))
            .collect(),
        scrut_aliases: HashMap::new(),
        variant_parts: HashMap::new(),
        generic_slots: Default::default(),
        loose_params: Vec::new(),
        forwarders: Vec::new(),
        stepped: Default::default(),
        range_value: None,
        slot_locals: Default::default(),
        watched: HashMap::new(),
        shadowed: None,
        getters: Default::default(),
        fn_effects: Default::default(),
        held: HashMap::new(),
        entry_aliases: HashMap::new(),
        any_sources: None,
        indexed_params: None,
        indexed_index: (None, None),
        local_traits: HashMap::new(),
        macro_methods: HashMap::new(),
        macro_method_defs: Vec::new(),
        macro_lines: None,
        uses_args: false,
        stdin_lines: false,
        generic_reader_stdin: false,
        read_only_literal: false,
        try_let: None,
        try_let_declared: None,
        pending_name: None,
        debug_to_string: HashSet::new(),
        mut_returns: HashMap::new(),
        builder_params: HashSet::new(),
        fixed_line: None,
        local_names: items::local_names(sema, file.syntax()),
        supplier_fns: HashMap::new(),
        carried: HashMap::new(),
        suppliers: HashMap::new(),
        builder_locals: HashSet::new(),
        returned_params: HashSet::new(),
        macro_locals: HashSet::new(),
        user_locals: HashSet::new(),
        renamed_locals: Vec::new(),
        // Names a later Rust binding (or an unqualified const/static) will claim; function, type
        // and field names live in other Java namespaces.
        file_idents: file
            .syntax()
            .descendants()
            .filter_map(|n| {
                use ast::HasName;
                if let Some(ip) = ast::IdentPat::cast(n.clone()) {
                    ip.name()
                } else if let Some(c) = ast::Const::cast(n.clone()) {
                    c.name()
                } else {
                    ast::Static::cast(n).and_then(|s| s.name())
                }
            })
            .map(|n| n.text().to_string())
            // Macro bodies and arguments are token trees: their bindings aren't IdentPats.
            .chain(
                file.syntax()
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| {
                        t.kind() == SyntaxKind::IDENT
                            && t.parent_ancestors()
                                .any(|a| a.kind() == SyntaxKind::TOKEN_TREE)
                    })
                    .map(|t| t.text().to_string()),
            )
            .collect(),
    };
    report_external_crates(&mut cx, file.syntax());
    let crate_files = items::crate_files(&cx);
    cx.shared = shared::analyze(&cx, &crate_files, (!single).then(|| unit.package.clone()));
    cx.stdin_lines = !crate_files
        .iter()
        .any(|f| std_map::io::has_byte_reads(&cx, f));
    if !single && unit.is_root {
        cx.uses_args = cx.shared.args;
        cx.uses_threads = cx.shared.threads;
        if cx.shared.stdin {
            std_map::need_stdin(&mut cx);
        }
    }
    cx.generic_reader_stdin = !std_map::io::opens_files(&cx, file.syntax());
    if crate::mode::simple() {
        crate::mode::set_throws(true);
        let verdict = throws::eligible(&cx, file.syntax());
        // The files of a crate call each other, so one file's Result values keep all of them.
        let agreed = single || throws::all_eligible(&cx, &unit.package, &crate_files);
        crate::mode::set_throws(verdict.is_ok() && agreed);
        if let Err((node, why)) = verdict {
            let d = cx.warn(
                &node,
                "this file keeps `Result` values instead of Java exceptions",
            );
            d.label = why.into();
        }
    }
    let guests = items::guest_files(&cx, unit.file_id);
    // Both modes: `T::default()` needs a `Supplier<T>` handed down from the call sites.
    generics::analyze(&mut cx, &crate_files);
    for (f, name) in &known.copiers {
        let needs = cx.supplier_fns.entry(*f).or_default();
        needs.push((name.clone(), generics::Need::Clone));
    }
    conversions::collect(&mut cx);
    calls::dump_std_calls(&cx, file.syntax());
    senders::report_stored(&mut cx, file.syntax());
    warnings::check(&mut cx, file.syntax());
    for n in wide.cut.iter() {
        if cx.span(n).0 == unit.file_id.file_id(cx.db) {
            let d = cx.warn(n, "this `usize` is too large for a Java `int`");
            d.label = "Java keeps indexes and lengths in an `int`: this one is cut".into();
        }
    }
    if crate::mode::simple() {
        for (home, name) in &known.exceptions {
            if *home == cx.class_name {
                throws::user_exception(&mut cx, name);
            }
        }
        cx.debug_to_string = items::debug_to_string_types(&crate_files);
        cx.mut_returns = mutret::analyze(&cx, file.syntax());
        let b = builders::analyze(&cx, file.syntax());
        cx.builder_params = b.params;
        cx.builder_locals = b.locals;
        for g in &guests {
            let b = builders::analyze(&cx, g);
            cx.builder_params.extend(b.params);
            cx.builder_locals.extend(b.locals);
        }
        if crate::tuples::enabled() {
            tuples::analyze(&mut cx, file.syntax());
        }
    }
    let comments = collect_comments(&cx, file.syntax());
    let last_line = text.trim_end().lines().count().max(1) as u32;
    let class = items::lower_source_file(&mut cx, &file, unit.is_root);
    for imp in ["java.util.*", "java.util.function.*", "java.util.stream.*"] {
        cx.imports.insert(imp.to_string());
    }
    if crate::ty::take_big_seen() {
        cx.import("java.math.BigInteger");
    }
    if crate::ty::take_writer_seen() {
        cx.import("java.io.PrintStream");
    }
    let jf = JavaFile {
        package: unit.package.clone(),
        imports: cx.imports.iter().cloned().collect(),
        class,
    };
    let mut renamed_locals: HashMap<String, Option<String>> = HashMap::new();
    for (java, rust) in &cx.renamed_locals {
        let e = renamed_locals
            .entry(java.clone())
            .or_insert(Some(rust.clone()));
        if e.as_ref() != Some(rust) {
            *e = None;
        }
    }
    let shared_types = crate::ty::take_shared_types();
    fmt::complete_debug_any(&mut cx, &shared_types);
    let mut diags = std::mem::take(&mut cx.diags);
    // Whatever else is wrong in the file may only follow from these.
    let parse = ast::SourceFile::parse(&text, ra_ap_syntax::Edition::Edition2024);
    let broken: Vec<Diag> = parse
        .errors()
        .iter()
        .map(|e| Diag {
            file: unit.file_id.file_id(cx.db),
            range: e.range().into(),
            msg: "syntax error".into(),
            label: e.to_string(),
            also: None,
            help: None,
        })
        .collect();
    if !broken.is_empty() {
        diags = broken;
        cx.warnings.clear();
    }
    let mut seen = Vec::new();
    diags.retain(|d| !seen.contains(d) && (seen.push(d.clone()), true).1);
    Lowered {
        hints: crate::javafmt::Hints {
            macro_locals: cx
                .macro_locals
                .difference(&cx.user_locals)
                .cloned()
                .collect(),
            renamed_locals: renamed_locals
                .into_iter()
                .filter_map(|(j, r)| Some((j, r?)))
                .collect(),
        },
        file: jf,
        comments,
        trailer: cx.file_trailer.join(" "),
        last_line,
        diags,
        warnings: cx.warnings,
        needs_result: cx.needs_result || !single && cx.shared.threads,
        thread_file: !single && cx.shared.threads,
        learned: cx.learned.into_inner(),
        shared_types,
        blank_lines: text
            .lines()
            .enumerate()
            .filter(|(_, l)| l.trim().is_empty())
            .map(|(i, _)| i as u32 + 1)
            .collect(),
    }
}

fn collect_comments(cx: &Cx, root: &SyntaxNode) -> Comments {
    let mut found = Comments::default();
    let tokens = root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token());
    for tok in tokens.filter(|t| t.kind() == SyntaxKind::COMMENT || is_doc(t.kind())) {
        let line = cx.line_of_offset(tok.text_range().start().into());
        let comment = Comment {
            text: comments::to_java(tok.text(), is_doc(tok.kind())),
            alone: tok
                .prev_token()
                .is_none_or(|p| p.kind() == SyntaxKind::WHITESPACE && p.text().contains('\n')),
        };
        found.lines.entry(line).or_default().push(comment);
    }
    if crate::mode::simple() {
        let items = root
            .descendants()
            .filter(|n| ast::Item::can_cast(n.kind()) || ast::Variant::can_cast(n.kind()));
        found.items = items
            .map(|n| {
                let range = n.text_range();
                comments::Item {
                    start: cx.line_of_offset(range.start().into()),
                    own: cx.line(&n),
                    end: cx.line_of_offset(u32::from(range.end()).saturating_sub(1)),
                }
            })
            .collect();
    }
    found
}

fn is_doc(kind: SyntaxKind) -> bool {
    use SyntaxKind::*;
    matches!(kind, INNER_DOC_COMMENT | OUTER_DOC_COMMENT)
}

// The first token of `node` itself, after its doc comments and attributes.
fn first_token(node: &SyntaxNode) -> Option<ra_ap_syntax::SyntaxToken> {
    let above = |p: SyntaxNode| matches!(p.kind(), SyntaxKind::ATTR | SyntaxKind::DOC_COMMENT);
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia() && !is_doc(t.kind()))
        .find(|t| {
            let mut inside = t.parent_ancestors().take_while(|p| p != node);
            !inside.any(above)
        })
}

impl<'a, 'db> Cx<'a, 'db> {
    pub fn line_of_offset(&self, off: u32) -> u32 {
        match self.line_starts.binary_search(&off) {
            Ok(i) => i as u32 + 1,
            Err(i) => i as u32,
        }
    }

    // 1-based line where `node` starts, after its comments and attributes
    // (macro-expanded nodes map to their call site).
    pub fn line(&self, node: &SyntaxNode) -> u32 {
        if let Some(l) = self.fixed_line {
            return l;
        }
        if let Some(l) = self.macro_line(node, false) {
            return l;
        }
        let range = self.sema.original_range(node).range;
        let start: u32 = match first_token(node) {
            Some(t) if range == node.text_range() => t.text_range().start().into(),
            _ => range.start().into(),
        };
        self.line_of_offset(start)
    }

    // Inside a macro method: the line in the macro definition the node (or the macro call
    // containing it) came from.
    fn macro_line(&self, node: &SyntaxNode, last: bool) -> Option<u32> {
        let (root, map) = self.macro_lines.as_ref()?;
        let anc = self
            .sema
            .ancestors_with_macros(node.clone())
            .find(|a| a.ancestors().last().as_ref() == Some(root))?;
        let mut tokens = anc
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia());
        let t = if last { tokens.last() } else { tokens.next() }?;
        map.get(&u32::from(t.text_range().start())).copied()
    }

    pub fn end_line(&self, node: &SyntaxNode) -> u32 {
        if let Some(l) = self.fixed_line {
            return l;
        }
        if let Some(l) = self.macro_line(node, true) {
            return l;
        }
        let range = self.sema.original_range(node).range;
        self.line_of_offset(u32::from(range.end()).saturating_sub(1))
    }

    // Where to show `node`: without the comments and attributes before an item.
    pub fn span(&self, node: &SyntaxNode) -> (FileId, std::ops::Range<usize>) {
        let at = self.sema.original_range(node);
        let mut range: std::ops::Range<usize> = at.range.into();
        if let Some(t) = first_token(node)
            && at.range == node.text_range()
        {
            range.start = t.text_range().start().into();
        }
        (at.file_id.file_id(self.db), range)
    }

    pub fn convert(&self, t: &ra_ap_hir::Type<'db>) -> Ty {
        let ty = frontend::convert(self.sema, self.module, t);
        match &self.self_ty {
            Some(own) => ty.map_params(&|p| (p == "Self").then(|| own.clone())),
            None => ty,
        }
    }

    // Type of an expression before implicit coercions.
    pub fn ty(&self, e: &ast::Expr) -> Ty {
        let ty = self.raw_ty(e);
        if slots::in_container(self, &ty) && slots::holds(self, e) {
            return slots::stored(self, &ty);
        }
        ty
    }

    // `ty` with every `&mut` as Rust has it, also where Java keeps a `MutRef`.
    pub fn raw_ty(&self, e: &ast::Expr) -> Ty {
        self.as_used(e, self.value_ty(e))
    }

    // A range that Rust iterates at `e` is a stream in Java.
    fn as_used(&self, e: &ast::Expr, ty: Ty) -> Ty {
        if matches!(ty.strip_refs(), Ty::Range { .. })
            && self.range_value.as_ref() != Some(e.syntax())
            && ranges::iterated(self, e)
        {
            return ranges::as_iter(ty);
        }
        ty
    }

    // The type of `e` itself: a range stays one where Rust iterates it.
    pub fn value_ty(&self, e: &ast::Expr) -> Ty {
        match self.sema.type_of_expr(e) {
            Some(info) => self.widened(e.syntax(), self.convert(&info.original)),
            None => Ty::Other("{unknown}".into()),
        }
    }

    // Type after coercions (what the surrounding context receives).
    pub fn adjusted_ty(&self, e: &ast::Expr) -> Ty {
        match self.sema.type_of_expr(e) {
            Some(info) => self.as_used(e, self.widened(e.syntax(), self.convert(&info.adjusted()))),
            None => Ty::Other("{unknown}".into()),
        }
    }

    pub fn pat_ty(&self, p: &ast::Pat) -> Ty {
        let ty = self.raw_pat_ty(p);
        match p {
            ast::Pat::IdentPat(ip) if slots::pat_is_slot(self, ip) => slots::stored(self, &ty),
            ast::Pat::TuplePat(t) if slots::binds_slot(self, t) => slots::stored(self, &ty),
            _ => ty,
        }
    }

    pub fn raw_pat_ty(&self, p: &ast::Pat) -> Ty {
        let ty = match self.sema.type_of_pat(p) {
            Some(info) => self.widened(p.syntax(), self.convert(&info.original)),
            None => Ty::Other("{unknown}".into()),
        };
        match p {
            ast::Pat::IdentPat(ip)
                if matches!(ty.strip_refs(), Ty::Range { .. })
                    && self
                        .sema
                        .to_def(ip)
                        .is_some_and(|l| ranges::stepped(self, l)) =>
            {
                ranges::as_iter(ty)
            }
            _ => ty,
        }
    }

    pub fn type_ref(&self, t: &ast::Type) -> Ty {
        match self.sema.resolve_type(t) {
            Some(rust) => self.widened(t.syntax(), self.convert(&rust)),
            None => Ty::Other(t.syntax().text().to_string()),
        }
    }

    // Records an unsupported construct; the placeholder fails javac so the gap can't ship silently.
    pub fn unsupported(&mut self, node: &SyntaxNode, what: &str) -> Expr {
        self.error(node, format!("unsupported: {what}"));
        if let Some(d) = self.diags.last_mut() {
            d.label = "can't be translated to Java".into();
        }
        Expr::raw(format!("/* unsupported: {what} */ UNSUPPORTED"))
    }

    // The same, with what to write instead.
    pub fn unsupported_help(&mut self, node: &SyntaxNode, what: &str, help: &str) -> Expr {
        let e = self.unsupported(node, what);
        if let Some(d) = self.diags.last_mut() {
            d.help = Some(help.into());
        }
        e
    }

    pub fn warn(&mut self, node: &SyntaxNode, msg: impl Into<String>) -> &mut Diag {
        let d = self.diag(node, msg.into());
        self.warnings.push(d);
        self.warnings.last_mut().expect("just added")
    }

    pub fn error(&mut self, node: &SyntaxNode, msg: impl Into<String>) {
        let mut d = self.diag(node, msg.into());
        if d.msg.contains("{unknown}") {
            d.help = Some("its type is unknown: does `cargo check` accept this program?".into());
        }
        self.diags.push(d);
    }

    fn diag(&self, node: &SyntaxNode, msg: String) -> Diag {
        let (file, range) = self.span(node);
        Diag {
            file,
            range,
            msg,
            label: "here".into(),
            also: None,
            help: None,
        }
    }

    // --- naming -------------------------------------------------------------------------

    pub fn enter_method(&mut self) {
        self.scopes = vec![HashMap::new()];
        self.method_names.clear();
        self.tmp_counter = 0;
        self.cells.clear();
        self.stmt_lambda_names.clear();
        self.builders.clear();
        self.suppliers.clear();
        self.fn_def = None;
        self.views.clear();
        self.cell_handles.clear();
        self.pulled_iters.clear();
        self.elem_aliases.clear();
    }

    pub fn local_of_path(&self, e: &ast::Expr) -> Option<ra_ap_hir::Local<'db>> {
        let ast::Expr::PathExpr(pe) = strip_parens(e) else {
            return None;
        };
        match self.sema.resolve_path(&pe.path()?) {
            Some(ra_ap_hir::PathResolution::Local(l)) => Some(l),
            _ => None,
        }
    }

    // --- cells (`&mut` to Java-immutable values) --------------------------------------------

    // Whether a `let` binding must live in a one-element array: its value type is immutable in
    // Java and it is either borrowed `&mut` or (being `mut`) captured by a closure.
    pub fn binding_needs_cell(&self, ip: &ast::IdentPat, ty: &Ty) -> bool {
        let Some(local) = self.sema.to_def(ip) else {
            return false;
        };
        let immutable = is_mut_ref_cell_ty(ty);
        // A shared `StringBuilder` is already the cell.
        if self.builder_locals.contains(&local) {
            return false;
        }
        let Some(scope) = self.enclosing_fn(ip.syntax()) else {
            return false;
        };
        let is_mut = ip.mut_token().is_some();
        for pe in self
            .expanded_descendants(&scope)
            .into_iter()
            .filter_map(ast::PathExpr::cast)
        {
            let Some(path) = pe.path() else { continue };
            if !matches!(self.sema.resolve_path(&path), Some(ra_ap_hir::PathResolution::Local(l)) if l == local)
            {
                continue;
            }
            let borrowed_mut = pe
                .syntax()
                .parent()
                .and_then(ast::RefExpr::cast)
                .is_some_and(|r| {
                    r.mut_token().is_some()
                        && !is_inline_read_arg(&r)
                        && !is_make_mut_arg(&r)
                        && !mutret::is_returned_arg(self, &r)
                });
            let lent = pe.syntax().parent().and_then(ast::RefExpr::cast);
            if !immutable {
                // `set(&mut p, v)` with `fn set<T>(x: &mut T, v: T)` replaces the object itself.
                if lent.is_some_and(|r| slots::is_generic_arg(self, &ast::Expr::RefExpr(r))) {
                    return true;
                }
                continue;
            }
            let received = slots::is_cell_receiver(self, pe.syntax());
            let in_closure = pe
                .syntax()
                .ancestors()
                .take_while(|n| *n != scope)
                .filter_map(ast::ClosureExpr::cast)
                .any(|c| {
                    !c.syntax()
                        .text_range()
                        .contains_range(ip.syntax().text_range())
                        && !iter::closure_is_loop(self, &c)
                });
            if borrowed_mut || received || (is_mut && in_closure) {
                return true;
            }
        }
        false
    }

    // A `let mut s = String..` appended to inside a loop: Java `+=` would copy the whole string
    // per append, so it becomes a `StringBuilder`. Only appends, `clear`, `len`, `is_empty` and
    // reassignment touch the builder; every other use reads `s.toString()`.
    pub fn binding_is_builder(&self, ip: &ast::IdentPat) -> bool {
        if ip.mut_token().is_none() || ip.ref_token().is_some() {
            return false;
        }
        let is_string = self
            .sema
            .type_of_pat(&ast::Pat::IdentPat(ip.clone()))
            .and_then(|t| t.original.as_adt())
            .is_some_and(|a| a.name(self.db).as_str() == "String");
        let (Some(local), Some(scope)) = (self.sema.to_def(ip), self.enclosing_fn(ip.syntax()))
        else {
            return false;
        };
        if self.builder_locals.contains(&local) {
            return true;
        }
        if !is_string {
            return false;
        }
        let Some(home) = ip.syntax().ancestors().find_map(ast::StmtList::cast) else {
            return false;
        };
        let mut appended_in_loop = false;
        for pe in self
            .expanded_descendants(&scope)
            .into_iter()
            .filter_map(ast::PathExpr::cast)
        {
            let Some(path) = pe.path() else { continue };
            if !matches!(self.sema.resolve_path(&path), Some(ra_ap_hir::PathResolution::Local(l)) if l == local)
            {
                continue;
            }
            let ancestors: Vec<SyntaxNode> = self
                .sema
                .ancestors_with_macros(pe.syntax().clone())
                .skip(1)
                .take_while(|n| n != home.syntax())
                .collect();
            if ancestors
                .iter()
                .any(|n| ast::ClosureExpr::can_cast(n.kind()))
            {
                return false;
            }
            // Look through `&mut s` / `(s)` to the expression using the string.
            let mut user = pe.syntax().clone();
            let mut via_mut_ref = false;
            while let Some(parent) = user.parent() {
                if let Some(r) = ast::RefExpr::cast(parent.clone()) {
                    via_mut_ref |= r.mut_token().is_some();
                } else if !ast::ParenExpr::can_cast(parent.kind()) {
                    break;
                }
                user = parent;
            }
            let parent = user.parent();
            let method = parent
                .clone()
                .and_then(ast::MethodCallExpr::cast)
                .filter(|m| m.receiver().is_some_and(|r| r.syntax() == &user))
                .and_then(|m| m.name_ref())
                .map(|n| n.text().to_string());
            let compound = parent.clone().and_then(ast::BinExpr::cast).filter(|b| {
                b.lhs().is_some_and(|l| l.syntax() == &user)
                    && b.op_kind()
                        .is_some_and(|op| matches!(op, ast::BinaryOp::Assignment { .. }))
            });
            let append = match (&method, &compound) {
                (Some(m), _)
                    if matches!(m.as_str(), "push" | "push_str" | "write_fmt" | "write_str") =>
                {
                    true
                }
                (Some(m), _) if matches!(m.as_str(), "clear" | "len" | "is_empty") => false,
                // Other `&mut self` methods (pop, insert, truncate, ..) would need the String.
                (Some(m), _) if self.mutating_str_method(m) => return false,
                (_, Some(b)) => match b.op_kind() {
                    Some(ast::BinaryOp::Assignment {
                        op: Some(ast::ArithOp::Add),
                    }) => true,
                    Some(ast::BinaryOp::Assignment { op: None }) => false,
                    _ => return false,
                },
                _ if via_mut_ref => return false,
                _ => false,
            };
            if append
                && ancestors.iter().any(|n| {
                    ast::ForExpr::can_cast(n.kind())
                        || ast::WhileExpr::can_cast(n.kind())
                        || ast::LoopExpr::can_cast(n.kind())
                })
            {
                appended_in_loop = true;
            }
        }
        appended_in_loop
    }

    fn mutating_str_method(&self, name: &str) -> bool {
        matches!(
            name,
            "pop"
                | "insert"
                | "insert_str"
                | "remove"
                | "retain"
                | "truncate"
                | "drain"
                | "extend"
                | "replace_range"
                | "make_ascii_uppercase"
                | "make_ascii_lowercase"
                | "split_off"
                | "reserve"
                | "shrink_to_fit"
                | "as_mut_str"
        )
    }

    pub fn view_of(&self, e: &ast::Expr) -> Option<views::View> {
        self.local_of_path(e)
            .and_then(|l| self.views.get(&l).cloned())
    }

    // Java name of the `StringBuilder` if `e` is a path to a builder local.
    pub fn builder_path(&self, e: &ast::Expr) -> Option<String> {
        // `*out` of a builder parameter is the builder too.
        let e = match strip_parens(e) {
            ast::Expr::PrefixExpr(p) if p.op_kind() == Some(ast::UnaryOp::Deref) => p.expr()?,
            other => other,
        };
        let ast::Expr::PathExpr(pe) = strip_parens(&e) else {
            return None;
        };
        match self.sema.resolve_path(&pe.path()?) {
            Some(ra_ap_hir::PathResolution::Local(l)) if self.builders.contains(&l) => {
                Some(self.lookup(l.name(self.db).as_str()))
            }
            _ => None,
        }
    }

    // An immutable binding whose value is only read (method receiver, `&x`, `x[i]`, `for .. in x`)
    // and never moved, so it can hold an unmodifiable Java list.
    pub fn binding_read_only(&self, ip: &ast::IdentPat) -> bool {
        if ip.mut_token().is_some() || ip.ref_token().is_some() {
            return false;
        }
        let Some(local) = self.sema.to_def(ip) else {
            return false;
        };
        let Some(scope) = self.enclosing_fn(ip.syntax()) else {
            return false;
        };
        self.expanded_descendants(&scope)
            .into_iter()
            .filter_map(ast::PathExpr::cast)
            .filter(|pe| {
                pe.path().is_some_and(|path| {
                    matches!(self.sema.resolve_path(&path), Some(ra_ap_hir::PathResolution::Local(l)) if l == local)
                })
            })
            .all(|pe| {
                let me = pe.syntax().clone();
                let Some(parent) = me.parent() else {
                    return false;
                };
                if let Some(r) = ast::RefExpr::cast(parent.clone()) {
                    return r.mut_token().is_none();
                }
                if let Some(m) = ast::MethodCallExpr::cast(parent.clone()) {
                    return m.receiver().is_some_and(|r| r.syntax() == &me);
                }
                if let Some(i) = ast::IndexExpr::cast(parent.clone()) {
                    return i.base().is_some_and(|b| b.syntax() == &me);
                }
                // A `{:?}` argument is only streamed by the format helper.
                if ast::FormatArgsArg::can_cast(parent.kind()) {
                    return true;
                }
                if let Some(f) = ast::ForExpr::cast(parent) {
                    return f.iterable().is_some_and(|it| it.syntax() == &me);
                }
                false
            })
    }

    // Whether any closure (not containing the binding itself) refers to this binding.
    pub fn binding_captured(&self, ip: &ast::IdentPat) -> bool {
        let Some(local) = self.sema.to_def(ip) else {
            return false;
        };
        let Some(scope) = self.enclosing_fn(ip.syntax()) else {
            return false;
        };
        self.expanded_descendants(&scope).into_iter().filter_map(ast::ClosureExpr::cast).any(|c| {
            !c.syntax().text_range().contains_range(ip.syntax().text_range())
                && self.expanded_descendants(c.syntax()).into_iter().filter_map(ast::PathExpr::cast).any(|pe| {
                    pe.path().is_some_and(|path| {
                        matches!(self.sema.resolve_path(&path), Some(ra_ap_hir::PathResolution::Local(l)) if l == local)
                    })
                })
        })
    }

    // The `fn` around `node`, looking through macro expansions to their call sites.
    pub fn enclosing_fn(&self, node: &SyntaxNode) -> Option<SyntaxNode> {
        self.sema
            .ancestors_with_macros(node.clone())
            .find(|n| ast::Fn::can_cast(n.kind()))
    }

    // All nodes under `root`, including the expansions of macro calls (whose arguments are only
    // token trees in the original file).
    pub fn expanded_descendants(&self, root: &SyntaxNode) -> Vec<SyntaxNode> {
        let mut out = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(n) = stack.pop() {
            for d in n.descendants() {
                if let Some(mc) = ast::MacroCall::cast(d.clone())
                    && let Some(exp) = self.sema.expand_macro_call(&mc)
                {
                    stack.push(exp.value);
                }
                out.push(d);
            }
        }
        out
    }

    pub fn mark_cell(&mut self, ip: &ast::IdentPat) {
        if let Some(local) = self.sema.to_def(ip) {
            self.cells.insert(local);
        }
    }

    // Marks `x` in `let x: Cell<i32>` as naming the one-element array itself (not its element).
    pub fn mark_cell_handle(&mut self, ip: &ast::IdentPat) {
        if let Some(local) = self.sema.to_def(ip) {
            self.cell_handles.insert(local);
        }
    }

    // Java name of the array if `e` is a path to a `Cell`/`RefCell` handle local.
    pub fn handle_path(&self, e: &ast::Expr) -> Option<String> {
        let ast::Expr::PathExpr(pe) = e else {
            return None;
        };
        match self.sema.resolve_path(&pe.path()?) {
            Some(ra_ap_hir::PathResolution::Local(l)) if self.cell_handles.contains(&l) => {
                Some(self.lookup(l.name(self.db).as_str()))
            }
            _ => None,
        }
    }

    // Java name of the cell array if `e` is a path to a cell local.
    pub fn cell_path(&self, e: &ast::Expr) -> Option<String> {
        let ast::Expr::PathExpr(pe) = e else {
            return None;
        };
        match self.sema.resolve_path(&pe.path()?) {
            Some(ra_ap_hir::PathResolution::Local(l)) if self.cells.contains(&l) => {
                Some(self.lookup(l.name(self.db).as_str()))
            }
            _ => None,
        }
    }

    pub fn save_method_state(&mut self) -> MethodState {
        MethodState {
            scopes: std::mem::take(&mut self.scopes),
            method_names: std::mem::take(&mut self.method_names),
            ret_ty: self.ret_ty.take(),
            loops: std::mem::take(&mut self.loops),
            switch_depth: std::mem::replace(&mut self.switch_depth, 0),
            fn_def: self.fn_def,
            generic_slots: self.generic_slots.get(),
        }
    }

    pub fn save_nested_state(&mut self) -> NestedState<'db> {
        let method = self.save_method_state();
        NestedState {
            method,
            tmp_counter: self.tmp_counter,
            cells: std::mem::take(&mut self.cells),
            cell_handles: std::mem::take(&mut self.cell_handles),
            pulled_iters: std::mem::take(&mut self.pulled_iters),
            elem_aliases: std::mem::take(&mut self.elem_aliases),
            lambda_depth: std::mem::replace(&mut self.lambda_depth, 0),
            in_display: std::mem::replace(&mut self.in_display, false),
            macro_lines: self.macro_lines.take(),
        }
    }

    pub fn restore_nested_state(&mut self, saved: NestedState<'db>) {
        self.restore_method_state(saved.method);
        self.tmp_counter = saved.tmp_counter;
        self.cells = saved.cells;
        self.cell_handles = saved.cell_handles;
        self.pulled_iters = saved.pulled_iters;
        self.elem_aliases = saved.elem_aliases;
        self.lambda_depth = saved.lambda_depth;
        self.in_display = saved.in_display;
        self.macro_lines = saved.macro_lines;
    }

    pub fn restore_method_state(&mut self, saved: MethodState) {
        self.scopes = saved.scopes;
        self.method_names = saved.method_names;
        self.ret_ty = saved.ret_ty;
        self.loops = saved.loops;
        self.switch_depth = saved.switch_depth;
        self.fn_def = saved.fn_def;
        self.generic_slots.set(saved.generic_slots);
    }

    // Names taken so far in the current method; a lambda's own names can be released after it,
    // since Java only forbids lambda names that shadow enclosing locals.
    pub fn taken_names(&self) -> HashSet<String> {
        self.method_names.clone()
    }

    // After a lambda is built, its names are free for sibling lambdas; locals of the same
    // statement (hoisted before it) still avoid them.
    pub fn release_names_since(&mut self, before: &HashSet<String>) {
        let added: Vec<String> = self.method_names.difference(before).cloned().collect();
        for n in added {
            self.release_param(&n);
        }
    }

    // A generated lambda parameter: avoids locals and enclosing lambdas' parameters only.
    // The `let` binding that `node` (the let's initializer) may declare directly.
    pub fn take_let_target(&mut self, node: &SyntaxNode) -> Option<String> {
        match &self.try_let {
            Some((n, _)) if n == node => {}
            _ => return None,
        }
        let (_, rust) = self.try_let.take()?;
        let java = self.declare(&rust);
        self.try_let_declared = Some(java.clone());
        Some(java)
    }

    // The local holding a parse result: the pending `let` name, else a fresh `result`.
    pub fn result_name(&mut self) -> String {
        self.pending_name
            .take()
            .unwrap_or_else(|| self.fresh("res"))
    }

    pub fn fresh_param(&mut self, base: &str) -> String {
        self.param_mode = true;
        let n = self.fresh(base);
        self.param_mode = false;
        n
    }

    pub fn declare_param(&mut self, rust: &str) -> String {
        self.param_mode = true;
        let n = self.declare(rust);
        self.param_mode = false;
        n
    }

    pub fn release_param(&mut self, name: &str) {
        self.method_names.remove(name);
        self.stmt_lambda_names.insert(name.to_string());
    }

    fn name_taken(&self, name: &str) -> bool {
        self.method_names.contains(name)
            || (!self.param_mode && self.stmt_lambda_names.contains(name))
    }

    // The first of `names` not yet used in this method, now taken.
    // Names the Rust file doesn't use come first, so a later Rust `i` keeps its own name.
    pub fn claim_first(&mut self, names: &[&str]) -> Option<String> {
        let name = names
            .iter()
            .find(|n| !self.name_taken(n) && !self.file_idents.contains(**n))
            .or_else(|| names.iter().find(|n| !self.name_taken(n)))?;
        self.method_names.insert(name.to_string());
        Some(name.to_string())
    }

    pub fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    // Declares a Rust binding; returns its Java name (renamed on shadowing / keyword clash).
    pub fn declare(&mut self, rust: &str) -> String {
        let base = escape_keyword(rust);
        let mut name = base.clone();
        let mut n = 2;
        // A shadowed `x` becomes `x2`, skipping names the Rust file uses itself.
        let sep = if base.ends_with(|c: char| c.is_ascii_digit()) {
            "_"
        } else {
            ""
        };
        // `let shelf = shelf::Shelf::new()`: Java would look for the class in the variable.
        while self.name_taken(&name) || self.module_names.contains(&name) {
            name = format!("{base}{sep}{n}");
            n += 1;
            if self.file_idents.contains(&name) {
                name = base.clone();
            }
        }
        self.method_names.insert(name.clone());
        if let Some(s) = self.scopes.last_mut() {
            self.shadowed = s.insert(rust.to_string(), name.clone());
        }
        name
    }

    // `let x = match x { .. }`: Java declares the new `x2` first, but inside `x` is still the old one.
    pub fn declared_after<R>(
        &mut self,
        rust: &str,
        java: &str,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let old = self
            .scopes
            .iter()
            .rev()
            .skip(1)
            .find_map(|s| s.get(rust))
            .cloned();
        let old = self.shadowed.take().or(old);
        if let (Some(s), Some(old)) = (self.scopes.last_mut(), old) {
            s.insert(rust.to_string(), old);
        }
        let r = f(self);
        self.declare_as(rust, java);
        r
    }

    // Makes `rust` stand for existing Java text (e.g. `STDIN`) in the current scope.
    pub fn declare_as(&mut self, rust: &str, java: &str) {
        if let Some(s) = self.scopes.last_mut() {
            s.insert(rust.to_string(), java.to_string());
        }
    }

    pub fn lookup(&self, rust: &str) -> String {
        for a in self.aliases.iter().rev() {
            if let Some(n) = a.get(rust) {
                return n.clone();
            }
        }
        for s in self.scopes.iter().rev() {
            if let Some(n) = s.get(rust) {
                return n.clone();
            }
        }
        escape_keyword(rust)
    }

    // Fresh temporary name, e.g. `tmp_1`.
    // A generated local: a plain word (`item`, `text`, then `text2`, ...) that no Rust identifier in
    // the file, no hard-coded name in generated code and no Java keyword uses.
    pub fn fresh(&mut self, base: &str) -> String {
        let base = natural_name(base);
        let mut n = 1;
        loop {
            let name = match n {
                1 => base.to_string(),
                _ if base.ends_with(|c: char| c.is_ascii_digit()) => format!("{base}_{n}"),
                _ => format!("{base}{n}"),
            };
            n += 1;
            if !self.name_taken(&name)
                && !self.module_names.contains(&name)
                && !self.file_idents.contains(&name)
                && !RESERVED_NAMES.contains(&name.as_str())
                && escape_keyword(&name) == name
            {
                self.tmp_counter += 1;
                self.method_names.insert(name.clone());
                return name;
            }
        }
    }

    // Binds a Rust name to an existing Java name (a `move` closure's copy of a cell).
    pub fn bind_name(&mut self, rust: &str, java: &str) {
        if let Some(s) = self.scopes.last_mut() {
            s.insert(rust.to_string(), java.to_string());
        }
    }

    // Aliases for the duration of one condition (e.g. a pattern binding's value expression).
    pub fn push_alias(&mut self) {
        self.aliases.push(HashMap::new());
    }

    pub fn pop_alias(&mut self) {
        self.aliases.pop();
    }

    pub fn bind_alias(&mut self, rust: &str, java: String) {
        if let Some(a) = self.aliases.last_mut() {
            a.insert(rust.to_string(), java);
        }
    }

    pub fn import(&mut self, imp: &str) {
        self.imports.insert(imp.to_string());
    }
}

// `r.read_line(&mut s)` / `read_to_string(&mut s)` are lowered in place as `s += ...`, so the
// borrow never leaves the statement and `s` can stay a plain local.
fn is_inline_read_arg(r: &ast::RefExpr) -> bool {
    r.syntax()
        .parent()
        .filter(|p| ast::ArgList::can_cast(p.kind()))
        .and_then(|p| p.parent())
        .and_then(ast::MethodCallExpr::cast)
        .and_then(|m| m.name_ref())
        .is_some_and(|n| matches!(&*n.text(), "read_line" | "read_to_string"))
}

// `Rc::make_mut(&mut x)` writes back to `x` itself.
fn is_make_mut_arg(r: &ast::RefExpr) -> bool {
    r.syntax()
        .parent()
        .filter(|p| ast::ArgList::can_cast(p.kind()))
        .and_then(|p| p.parent())
        .and_then(ast::CallExpr::cast)
        .and_then(|c| c.expr())
        .is_some_and(|f| {
            matches!(
                &*f.syntax().text().to_string(),
                "Rc::make_mut" | "Arc::make_mut"
            )
        })
}

// Names written literally into generated Java (`Ok(var v)`, `equals(Object o)`, `l -> l + "\n"`, ...).
const RESERVED_NAMES: &[&str] = &[
    "v", "e", "o", "other", "l", "x0", "args", "ARGS", "STDIN", "this", "it", "_",
];

// Generator-internal base names -> the word a person would write.
fn natural_name(base: &str) -> &str {
    match base {
        "fmt_some" | "some_value" | "ok_value" | "try_value" | "vec_value" | "val"
        | "dbg_value" => "value",
        "fmt_item" | "vec_item" => "item",
        "fmt_entry" => "entry",
        "fmt_char" => "ch",
        "fmt_text" => "text",
        "fmt_ok" => "ok",
        "fmt_err" => "err",
        "fmt_pad" => "pad",
        "fmt_count" => "count",
        "fmt_value" => "value",
        "fmt_arg" => "arg",
        "fmt_f" => "f",
        "err_value" => "err",
        "vec_index" => "index",
        "res" => "result",
        "tmp" => "tmp",
        "unused" | "ignored" => "unused",
        other => other,
    }
}

// A readable name for a temporary holding `e`, taken from the callee, method or field it reads
// (`depth(a)` -> `depth`, `p.speed()` -> `speed`, `words[i]` -> `word`). None when nothing fits.
pub fn name_hint(e: &ast::Expr) -> Option<String> {
    let raw = match strip_parens(e) {
        ast::Expr::MethodCallExpr(m) => {
            let name = m.name_ref()?.text().to_string();
            if matches!(
                name.as_str(),
                "unwrap"
                    | "expect"
                    | "clone"
                    | "cloned"
                    | "copied"
                    | "to_owned"
                    | "as_ref"
                    | "as_mut"
                    | "as_str"
                    | "as_slice"
                    | "borrow"
                    | "borrow_mut"
                    | "unwrap_or"
                    | "unwrap_or_default"
                    | "unwrap_or_else"
                    | "into"
                    | "iter"
                    | "into_iter"
                    | "iter_mut"
                    | "trim"
                    | "ok"
                    | "lock"
                    | "deref"
                    | "to_string"
                    | "rev"
                    | "collect"
                    | "ok_or"
                    | "ok_or_else"
                    | "map_err"
                    | "context"
                    | "with_context"
            ) {
                return m.receiver().and_then(|r| name_hint(&r));
            }
            // Verbs name what they hand back (`stack.pop()` -> `popped`, `words.get(i)` -> `word`).
            match name.as_str() {
                "pop" | "pop_front" | "pop_back" | "pop_first" | "pop_last" => "popped".into(),
                "next" | "next_back" => "next".into(),
                "peek" | "peek_mut" => "peeked".into(),
                "find" | "find_map" => "found".into(),
                "remove" | "swap_remove" => "removed".into(),
                "take" | "replace" => "taken".into(),
                "get" | "get_mut" => {
                    let base = match m.receiver()? {
                        ast::Expr::PathExpr(p) => {
                            p.path()?.segment()?.name_ref()?.text().to_string()
                        }
                        ast::Expr::FieldExpr(f) => f.name_ref()?.text().to_string(),
                        _ => return None,
                    };
                    singular(&base)?
                }
                _ => name,
            }
        }
        ast::Expr::CallExpr(c) => {
            let ast::Expr::PathExpr(p) = c.expr()? else {
                return None;
            };
            let path = p.path()?;
            let last = path.segment()?.name_ref()?.text().to_string();
            match last.as_str() {
                "Some" | "Ok" | "Err" | "Box" | "Rc" | "Arc" | "RefCell" | "Cell" => {
                    use ast::HasArgList;
                    return c.arg_list()?.args().next().and_then(|a| name_hint(&a));
                }
                "new" | "default" | "from" | "with_capacity" | "from_str" => {
                    let owner = path.qualifier()?.segment()?.name_ref()?.text().to_string();
                    snake(&owner)
                }
                l if l.starts_with(char::is_uppercase) => snake(l),
                _ => last,
            }
        }
        ast::Expr::FieldExpr(f) => {
            let name = f.name_ref()?.text().to_string();
            if name.starts_with(|c: char| c.is_ascii_digit()) {
                return f.expr().and_then(|b| name_hint(&b));
            }
            name
        }
        ast::Expr::IndexExpr(ix) => {
            let base = match ix.base()? {
                ast::Expr::PathExpr(p) => p.path()?.segment()?.name_ref()?.text().to_string(),
                b => name_hint(&b)?,
            };
            singular(&base)?
        }
        ast::Expr::TryExpr(t) => return name_hint(&t.expr()?),
        ast::Expr::RefExpr(r) => return name_hint(&r.expr()?),
        ast::Expr::PrefixExpr(p) if p.op_kind() == Some(ast::UnaryOp::Deref) => {
            return name_hint(&p.expr()?);
        }
        ast::Expr::MacroExpr(m) => match m
            .macro_call()?
            .path()?
            .segment()?
            .name_ref()?
            .text()
            .to_string()
            .as_str()
        {
            "format" => "text".into(),
            "vec" => "items".into(),
            _ => return None,
        },
        _ => return None,
    };
    clean_hint(&raw)
}

// A name for a value from where it goes: `tokens.push(<e>)` -> `token`, `P { x: <e> }` -> `x`,
// `return <e>` -> `result`. Used when the value itself (a `match`, an `if`) says nothing.
pub fn context_hint(e: &ast::Expr) -> Option<String> {
    let parent = e.syntax().parent()?;
    if let Some(f) = ast::RecordExprField::cast(parent.clone()) {
        return clean_hint(&f.field_name()?.text());
    }
    if ast::ReturnExpr::can_cast(parent.kind()) {
        return Some("result".into());
    }
    let call = ast::ArgList::cast(parent)?.syntax().parent()?;
    let m = ast::MethodCallExpr::cast(call)?;
    let method = m.name_ref()?.text().to_string();
    if !matches!(
        method.as_str(),
        "push" | "push_back" | "push_front" | "insert" | "add"
    ) {
        return None;
    }
    let base = match m.receiver()? {
        ast::Expr::PathExpr(p) => p.path()?.segment()?.name_ref()?.text().to_string(),
        ast::Expr::FieldExpr(f) => f.name_ref()?.text().to_string(),
        _ => return None,
    };
    singular(&base)
}

// The hint for a Java expression (when the Rust one is gone): the user method or field it reads.
pub fn expr_hint(e: &jir::Expr) -> Option<String> {
    match e {
        jir::Expr::Field(_, f) => clean_hint(f),
        jir::Expr::Call { recv, name, .. } => {
            let own = match recv.as_deref() {
                None | Some(jir::Expr::Name(_)) => true,
                Some(jir::Expr::Raw(r)) => r == "this",
                _ => false,
            };
            // Java library names (`size`, `getKey`, `valueOf`) say little about the value.
            if own
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
                && !matches!(
                    name.as_str(),
                    "get" | "size" | "length" | "of" | "apply" | "test" | "next"
                )
            {
                clean_hint(name)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn clean_hint(raw: &str) -> Option<String> {
    let mut s = raw.trim_end_matches("_mut");
    for prefix in ["get_", "to_", "as_", "into_"] {
        if let Some(rest) = s.strip_prefix(prefix)
            && !rest.is_empty()
        {
            s = rest;
        }
    }
    let ok = !s.is_empty()
        && s.len() <= 24
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !matches!(s, "self" | "new" | "main" | "fmt" | "call" | "default");
    ok.then(|| s.to_string())
}

// `HashMap` -> `hash_map`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

// `words` -> `word`; None when the name isn't a plain plural.
fn singular(name: &str) -> Option<String> {
    let s = name.strip_suffix('s')?;
    (s.len() >= 2 && !s.ends_with('s')).then(|| s.to_string())
}

// The name for a destructured parameter (`|(i, l)|`, `|Point { x, y }|`).
pub fn pat_hint(p: &ast::Pat) -> &'static str {
    match p {
        ast::Pat::TuplePat(t) if t.fields().count() == 2 => "pair",
        ast::Pat::TuplePat(_) => "tuple",
        ast::Pat::RefPat(r) => r.pat().map_or("arg", |p| pat_hint(&p)),
        _ => "arg",
    }
}

pub fn strip_parens(e: &ast::Expr) -> ast::Expr {
    match e {
        ast::Expr::ParenExpr(p) => p
            .expr()
            .map(|i| strip_parens(&i))
            .unwrap_or_else(|| e.clone()),
        _ => e.clone(),
    }
}

// Types whose Java representation is immutable, so `&mut` needs a cell.
// Types a `&mut` local/param must box in a one-element array: Java can't write through them.
// Values Java can't change in place, so a `&mut` to one needs a one-element array: numbers,
// strings, `Optional` and tuples (`Map.Entry` / records).
pub fn is_mut_ref_cell_ty(ty: &Ty) -> bool {
    is_cell_value_ty(ty)
        || matches!(
            ty.strip_refs(),
            Ty::Option(_) | Ty::Adt { written: true, .. }
        )
        || matches!(ty.strip_refs(), Ty::Tuple(ts) if ts.len() >= 2)
        || matches!(ty.strip_refs(), Ty::Range { .. })
}

// What a shared `RefCell` keeps in a one-element array.
pub fn is_array_cell_ty(ty: &Ty) -> bool {
    is_mut_ref_cell_ty(ty)
}

pub fn is_cell_value_ty(ty: &Ty) -> bool {
    matches!(
        ty.strip_refs(),
        Ty::Bool | Ty::Char | Ty::Int(_) | Ty::Big(_) | Ty::F32 | Ty::F64 | Ty::Str
    )
}

const JAVA_KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "try",
    "void",
    "volatile",
    "while",
    "true",
    "false",
    "null",
    "var",
    "record",
    "yield",
    "sealed",
    "permits",
    "String",
    "Object",
    "Integer",
    "Long",
    "Double",
    "List",
    "Map",
    "Optional",
];

pub fn escape_keyword(s: &str) -> String {
    let s = s.strip_prefix("r#").unwrap_or(s);
    if JAVA_KEYWORDS.contains(&s) {
        format!("{s}_")
    } else {
        s.to_string()
    }
}
