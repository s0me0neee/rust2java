#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Int {
    I8,
    I16,
    I32,
    I64,
    I128,
    Isize,
    U8,
    U16,
    U32,
    U64,
    U128,
    Usize,
    // A `usize` that Java keeps in a `long` (see `lower::wide`).
    Usize64,
    // One in an `int` that may have wrapped below zero: -1 is `usize::MAX`.
    UsizeWrap,
}

impl Int {
    pub fn from_name(s: &str) -> Option<Int> {
        Some(match s {
            "i8" => Int::I8,
            "i16" => Int::I16,
            "i32" => Int::I32,
            "i64" => Int::I64,
            "i128" => Int::I128,
            "isize" => Int::Isize,
            "u8" => Int::U8,
            "u16" => Int::U16,
            "u32" => Int::U32,
            "u64" => Int::U64,
            "u128" => Int::U128,
            "usize" => Int::Usize,
            _ => return None,
        })
    }

    pub fn is_long(self) -> bool {
        matches!(
            self,
            Int::I64 | Int::U32 | Int::U64 | Int::I128 | Int::U128 | Int::Usize64
        )
    }

    // 128-bit integers are `java.math.BigInteger` objects, not primitives.
    pub fn ty(self) -> Ty {
        if matches!(self, Int::I128 | Int::U128) {
            BIG_SEEN.with(|b| b.set(true));
            Ty::Big(self)
        } else {
            Ty::Int(self)
        }
    }

    pub fn is_unsigned(self) -> bool {
        !matches!(
            self,
            Int::I8 | Int::I16 | Int::I32 | Int::I64 | Int::I128 | Int::Isize
        )
    }

    pub fn java(self) -> &'static str {
        if self.is_long() { "long" } else { "int" }
    }

    // Java's number is the value's bit pattern, negative for the upper half.
    pub fn wraps(self) -> bool {
        matches!(self, Int::U64 | Int::U128 | Int::UsizeWrap)
    }

    // Rust's width; Java may hold the value in more.
    pub fn bits(self) -> u32 {
        match self {
            Int::I8 | Int::U8 => 8,
            Int::I16 | Int::U16 => 16,
            Int::I32 | Int::U32 => 32,
            Int::I128 | Int::U128 => 128,
            _ => 64,
        }
    }

    pub fn boxed(self) -> &'static str {
        if self.is_long() { "Long" } else { "Integer" }
    }
}

// What an atomic holds: `AtomicUsize` (or the generic `Atomic<usize>`) is a `usize` cell.
pub fn atomic_inner(name: &str, first_arg: Option<Ty>) -> Option<Ty> {
    match name {
        "Atomic" => first_arg.filter(|t| matches!(t, Ty::Int(_) | Ty::Bool)),
        "AtomicBool" => Some(Ty::Bool),
        n => Int::from_name(&n.strip_prefix("Atomic")?.to_lowercase()).map(Ty::Int),
    }
}

thread_local! {
    // Any `Ty::Big` built while lowering a file: it needs `import java.math.BigInteger`.
    static BIG_SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    // A `Write` parameter or field: `import java.io.PrintStream`.
    static WRITER_SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    // The functional interfaces with 3+ parameters a file names: (parameters, returns unit).
    static FN_SEEN: std::cell::RefCell<std::collections::BTreeSet<(usize, bool)>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

thread_local! {
    static MUT_REF_SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn use_mut_ref() {
    MUT_REF_SEEN.with(|s| s.set(true));
}

const MUT_REF: &str = include_str!("support/helpers/mut_ref.java");

thread_local! {
    // Whether `Range` and `RangeInclusive` are used, and whether the program has its own type
    // of such a name.
    static RANGES_SEEN: std::cell::Cell<[bool; 2]> = const { std::cell::Cell::new([false; 2]) };
}
static RANGE_TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const RANGES: [(&str, &str); 2] = [
    ("Range", include_str!("support/helpers/range.java")),
    (
        "RangeInclusive",
        include_str!("support/helpers/range_inclusive.java"),
    ),
];

pub fn set_range_taken(taken: bool) {
    RANGE_TAKEN.store(taken, std::sync::atomic::Ordering::Relaxed);
}

fn range_prefix() -> &'static str {
    match RANGE_TAKEN.load(std::sync::atomic::Ordering::Relaxed) {
        true => "Std",
        false => "",
    }
}

// The record a range kept as a value is.
pub fn range_class(inclusive: bool) -> String {
    RANGES_SEEN.with(|s| {
        let mut seen = s.get();
        seen[inclusive as usize] = true;
        s.set(seen);
    });
    format!("{}{}", range_prefix(), RANGES[inclusive as usize].0)
}

// A Java type of ours that every file of a package shares.
pub struct SharedType {
    pub name: String,
    // What goes before the declaration, `public` included or not.
    pub head: &'static str,
    pub decl: String,
}

impl SharedType {
    // A range may be asked for and then only iterated.
    pub fn is_named_in(&self, java: &str) -> bool {
        !self.name.contains("Range") || java.contains(&format!("{}<", self.name))
    }
}

// The `FnN` / `ConsumerN` interfaces and `MutRef` used since the last call.
pub fn take_shared_types() -> Vec<SharedType> {
    let seen = FN_SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
    let mut out: Vec<SharedType> = seen
        .into_iter()
        .map(|(n, unit)| {
            let tys: Vec<String> = (0..n).map(|i| format!("T{i}")).collect();
            let params: Vec<String> = (0..n).map(|i| format!("T{i} a{i}")).collect();
            let (tys, params) = (tys.join(", "), params.join(", "));
            let (name, decl) = if unit {
                let name = format!("Consumer{n}");
                let decl = format!("interface {name}<{tys}> {{ void accept({params}); }}");
                (name, decl)
            } else {
                let name = format!("Fn{n}");
                let decl = format!("interface {name}<{tys}, R> {{ R apply({params}); }}");
                (name, decl)
            };
            SharedType {
                name,
                head: "@FunctionalInterface",
                decl,
            }
        })
        .collect();
    if MUT_REF_SEEN.with(|s| s.replace(false)) {
        let (head, decl) = MUT_REF.split_at(MUT_REF.find("record ").unwrap_or(0));
        out.push(SharedType {
            name: "MutRef".into(),
            head: head.trim_end(),
            decl: decl.trim_end().into(),
        });
    }
    let seen = RANGES_SEEN.with(|s| s.replace([false; 2]));
    for ((name, java), _) in RANGES.iter().zip(seen).filter(|(_, seen)| *seen) {
        let (head, decl) = java.split_at(java.find("record ").unwrap_or(0));
        let name = format!("{}{name}", range_prefix());
        out.push(SharedType {
            decl: format!(
                "record {name}<{}",
                decl.split_once('<').unwrap_or_default().1
            )
            .trim_end()
            .into(),
            name,
            head: head.trim_end(),
        });
    }
    out
}

pub fn take_big_seen() -> bool {
    BIG_SEEN.with(|b| b.replace(false))
}

pub fn take_writer_seen() -> bool {
    WRITER_SEEN.with(|b| b.replace(false))
}

// Simplified view of a Rust type, as far as Java emission cares.
#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Unit,
    Never,
    Bool,
    Char,
    Int(Int),
    // `i128` / `u128`: a `BigInteger`, wrapped back into 128 bits where Rust would wrap.
    Big(Int),
    // `Rc<RefCell<i32>>` inside a collection: the one-element array it shares (`List<int[]>`).
    CellArray(Box<Ty>),
    // A `&mut` to a value Java can't share, kept in a field, a container or a return value.
    MutRef(Box<Ty>),
    F32,
    F64,
    // `String`, `&str`, `Box<str>`
    Str,
    // `Vec<T>`, `[T; N]`, `[T]`
    Vec(Box<Ty>),
    Map {
        ordered: bool,
        k: Box<Ty>,
        v: Box<Ty>,
    },
    Set {
        ordered: bool,
        t: Box<Ty>,
    },
    Deque(Box<Ty>),
    Heap(Box<Ty>),
    Option(Box<Ty>),
    Result(Box<Ty>, Box<Ty>),
    Tuple(Vec<Ty>),
    Ref {
        mutable: bool,
        inner: Box<Ty>,
    },
    // A type defined in the transpiled crate. `java` is its Java name as seen from the current file.
    Adt {
        name: String,
        java: String,
        args: Vec<Ty>,
        // An enum some `&mut` writes through: Java's never change, so it is passed like a number.
        written: bool,
    },
    // Anything implementing `Iterator`, with its item type.
    Iter(Box<Ty>),
    // `a..b` / `a..=b` kept as a value; one that is only iterated is an `Iter` (`lower/ranges.rs`).
    Range {
        inclusive: bool,
        t: Box<Ty>,
    },
    Fn {
        params: Vec<Ty>,
        ret: Box<Ty>,
    },
    Ordering,
    Param(String),
    // Unsupported or unknown; carries Rust's rendering for diagnostics.
    Other(String),
    // A `usize` whose Java width is still open: only inside `lower::wide`.
    Slot(u32),
}

impl Ty {
    pub fn strip_refs(&self) -> &Ty {
        match self {
            Ty::Ref { inner, .. } => inner.strip_refs(),
            t => t,
        }
    }

    pub fn is_primitive(&self) -> bool {
        matches!(
            self.strip_refs(),
            Ty::Bool | Ty::Char | Ty::Int(_) | Ty::F32 | Ty::F64
        )
    }

    pub fn is_float(&self) -> bool {
        matches!(self.strip_refs(), Ty::F32 | Ty::F64)
    }

    pub fn is_str(&self) -> bool {
        matches!(self.strip_refs(), Ty::Str)
    }

    pub fn is_unit(&self) -> bool {
        matches!(self.strip_refs(), Ty::Unit | Ty::Never)
    }

    // Readable name for diagnostics: Rust's rendering when unsupported, else the Java type.
    pub fn describe(&self) -> String {
        match self.strip_refs() {
            Ty::Other(s) => s.clone(),
            t => t.java(),
        }
    }

    // Java type in declaration position (primitives unboxed).
    pub fn java(&self) -> String {
        match self {
            Ty::Unit | Ty::Never => "void".into(),
            Ty::Bool => "boolean".into(),
            Ty::Char => "char".into(),
            Ty::Int(i) => i.java().into(),
            Ty::F32 => "float".into(),
            Ty::F64 => "double".into(),
            Ty::Ordering => "int".into(),
            Ty::Ref { inner, .. } => inner.java(),
            t => t.boxed(),
        }
    }

    // Java type in generic-argument position.
    pub fn boxed(&self) -> String {
        match self {
            Ty::Unit | Ty::Never => "Void".into(),
            Ty::Bool => "Boolean".into(),
            Ty::Char => "Character".into(),
            Ty::Int(i) => i.boxed().into(),
            Ty::Big(_) => "BigInteger".into(),
            Ty::CellArray(t) => format!("{}[]", t.java()),
            Ty::MutRef(t) => {
                use_mut_ref();
                format!("MutRef<{}>", t.boxed())
            }
            Ty::F32 => "Float".into(),
            Ty::F64 => "Double".into(),
            Ty::Ordering => "Integer".into(),
            Ty::Str => "String".into(),
            Ty::Vec(t) => format!("List<{}>", t.boxed()),
            Ty::Map { ordered, k, v } => format!(
                "{}<{}, {}>",
                if *ordered { "TreeMap" } else { "HashMap" },
                k.boxed(),
                v.boxed()
            ),
            Ty::Set { ordered, t } => {
                format!(
                    "{}<{}>",
                    if *ordered { "TreeSet" } else { "HashSet" },
                    t.boxed()
                )
            }
            Ty::Deque(t) => format!("ArrayDeque<{}>", t.boxed()),
            Ty::Heap(t) => format!("PriorityQueue<{}>", t.boxed()),
            // `Some(())` holds the text "()", since an Optional can't hold a null.
            Ty::Option(t) if *t.strip_refs() == Ty::Unit => "Optional<Object>".into(),
            Ty::Option(t) => format!("Optional<{}>", t.boxed()),
            Ty::Result(t, e) => format!("Result<{}, {}>", t.boxed(), e.boxed()),
            Ty::Tuple(ts) if ts.is_empty() => "Void".into(),
            Ty::Tuple(ts) if let Some(n) = crate::tuples::named(ts) => n.name,
            Ty::Tuple(ts) if ts.len() == 2 => {
                format!("Map.Entry<{}, {}>", ts[0].boxed(), ts[1].boxed())
            }
            Ty::Tuple(ts) => format!(
                "Tuple{}<{}>",
                ts.len(),
                ts.iter().map(Ty::boxed).collect::<Vec<_>>().join(", ")
            ),
            Ty::Ref { inner, .. } => inner.boxed(),
            Ty::Adt { java, args, .. } if args.is_empty() => {
                if java == "PrintStream" {
                    WRITER_SEEN.with(|b| b.set(true));
                }
                java.clone()
            }
            Ty::Adt { java, args, .. } => format!(
                "{}<{}>",
                java,
                args.iter().map(Ty::boxed).collect::<Vec<_>>().join(", ")
            ),
            Ty::Iter(t) => format!("Stream<{}>", t.boxed()),
            Ty::Range { inclusive, t } => format!("{}<{}>", range_class(*inclusive), t.boxed()),
            Ty::Fn { params, ret } => fn_interface(params, ret),
            Ty::Param(p) => p.clone(),
            // Simple mode: parse errors are what Java throws for them.
            Ty::Other(n) if simple_parse_error(n) => "NumberFormatException".into(),
            Ty::Other(_) | Ty::Slot(_) => "Object".into(),
        }
    }

    // This type with each type parameter `f` knows replaced.
    pub fn map_params(&self, f: &dyn Fn(&str) -> Option<Ty>) -> Ty {
        self.map(&mut |t| match t {
            Ty::Param(p) | Ty::Other(p) => f(p),
            _ => None,
        })
    }

    // This type with every part `f` answers for replaced, visited left to right.
    pub fn map(&self, f: &mut dyn FnMut(&Ty) -> Option<Ty>) -> Ty {
        if let Some(t) = f(self) {
            return t;
        }
        let mut go = |t: &Ty| Box::new(t.map(f));
        match self {
            Ty::Vec(t) => Ty::Vec(go(t)),
            Ty::Deque(t) => Ty::Deque(go(t)),
            Ty::Heap(t) => Ty::Heap(go(t)),
            Ty::Option(t) => Ty::Option(go(t)),
            Ty::MutRef(t) => Ty::MutRef(go(t)),
            Ty::Iter(t) => Ty::Iter(go(t)),
            Ty::Range { inclusive, t } => Ty::Range {
                inclusive: *inclusive,
                t: go(t),
            },
            Ty::Set { ordered, t } => Ty::Set {
                ordered: *ordered,
                t: go(t),
            },
            Ty::Map { ordered, k, v } => Ty::Map {
                ordered: *ordered,
                k: go(k),
                v: go(v),
            },
            Ty::Result(a, b) => Ty::Result(go(a), go(b)),
            Ty::Tuple(ts) => Ty::Tuple(ts.iter().map(|t| t.map(f)).collect()),
            Ty::Ref { mutable, inner } => Ty::Ref {
                mutable: *mutable,
                inner: go(inner),
            },
            Ty::Adt {
                name,
                java,
                args,
                written,
            } => Ty::Adt {
                name: name.clone(),
                java: java.clone(),
                args: args.iter().map(|t| t.map(f)).collect(),
                written: *written,
            },
            Ty::Fn { params, ret } => Ty::Fn {
                params: params.iter().map(|t| t.map(f)).collect(),
                ret: Box::new(ret.map(f)),
            },
            _ => self.clone(),
        }
    }

    pub fn is_mut_reference(&self) -> bool {
        matches!(self, Ty::Ref { mutable: true, .. })
    }

    pub fn mentions_mut_ref(&self) -> bool {
        match self {
            Ty::MutRef(_) => true,
            Ty::Vec(t)
            | Ty::Set { t, .. }
            | Ty::Deque(t)
            | Ty::Heap(t)
            | Ty::Option(t)
            | Ty::Iter(t)
            | Ty::Range { t, .. }
            | Ty::Ref { inner: t, .. } => t.mentions_mut_ref(),
            Ty::Map { k, v, .. } | Ty::Result(k, v) => k.mentions_mut_ref() || v.mentions_mut_ref(),
            Ty::Tuple(ts) => ts.iter().any(Ty::mentions_mut_ref),
            _ => false,
        }
    }

    // Whether a Java declaration can spell this type (otherwise use `var`).
    pub fn is_nameable(&self) -> bool {
        match self {
            Ty::Other(n) if simple_parse_error(n) || is_any(n) => true,
            Ty::Other(_) | Ty::Never => false,
            Ty::Vec(t)
            | Ty::Set { t, .. }
            | Ty::Deque(t)
            | Ty::Heap(t)
            | Ty::Option(t)
            | Ty::MutRef(t)
            | Ty::Range { t, .. }
            | Ty::Iter(t) => t.is_nameable(),
            Ty::Map { k, v, .. } | Ty::Result(k, v) => k.is_nameable() && v.is_nameable(),
            Ty::Tuple(ts) => ts.iter().all(Ty::is_nameable),
            Ty::Ref { inner, .. } => inner.is_nameable(),
            Ty::Adt { args, .. } => args.iter().all(Ty::is_nameable),
            Ty::Fn { params, ret } => params.iter().all(Ty::is_nameable) && ret.is_nameable(),
            _ => true,
        }
    }
}

// Method that invokes a value of the functional interface chosen by `fn_interface`.
pub fn fn_call_method(params: usize, ret_unit: bool) -> &'static str {
    match (params, ret_unit) {
        (0, true) => "run",
        (0, false) => "get",
        (_, true) => "accept",
        _ => "apply",
    }
}

// The std `FromStr` errors: a `NumberFormatException` holding rustc's Display text.
pub fn is_parse_error_name(name: &str) -> bool {
    // A generic parse's error is handed down from a std type's parser.
    name.ends_with(" as FromStr>::Err")
        || [
            "ParseIntError",
            "ParseFloatError",
            "ParseBoolError",
            "ParseCharError",
            "TryFromIntError",
        ]
        .iter()
        .any(|e| name.contains(e))
}

// A parse error in simple mode, spelled as Java's `NumberFormatException`.
fn simple_parse_error(name: &str) -> bool {
    crate::mode::simple() && is_parse_error_name(name)
}

fn fn_interface(params: &[Ty], ret: &Ty) -> String {
    // A `&mut i32` parameter is a one-element array here too.
    let b = |t: &Ty| match t.is_mut_reference() && crate::lower::is_mut_ref_cell_ty(t) {
        true => format!("{}[]", t.strip_refs().java()),
        false => t.boxed(),
    };
    match (params.len(), ret.is_unit()) {
        (0, true) => "Runnable".into(),
        (0, false) => format!("Supplier<{}>", b(ret)),
        (1, true) => format!("Consumer<{}>", b(&params[0])),
        (1, false) => format!("Function<{}, {}>", b(&params[0]), b(ret)),
        (2, true) => format!("BiConsumer<{}, {}>", b(&params[0]), b(&params[1])),
        (2, false) => format!(
            "BiFunction<{}, {}, {}>",
            b(&params[0]),
            b(&params[1]),
            b(ret)
        ),
        (n, unit) => {
            FN_SEEN.with(|s| s.borrow_mut().insert((n, unit)));
            let mut args: Vec<String> = params.iter().map(b).collect();
            if unit {
                return format!("Consumer{n}<{}>", args.join(", "));
            }
            args.push(b(ret));
            format!("Fn{n}<{}>", args.join(", "))
        }
    }
}

// `dyn Any` holds anything, as `Object` does.
fn is_any(name: &str) -> bool {
    name.starts_with("dyn Any")
}
