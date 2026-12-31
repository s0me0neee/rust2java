// Walks every body of the program and links the `usize` slots of what flows where.

use std::collections::{HashMap, HashSet};

use ra_ap_hir::{
    Adt, AssocItem, AssocItemContainer, Field, Function, Impl, Local, Module, ModuleDef,
    PathResolution, ScopeDef, Semantics, Type, Variant,
};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{
    AstNode, SyntaxNode, ast,
    ast::{HasArgList, HasLoopBody, HasName, RangeItem},
};

use super::solve::{self, Cast, Link, Op, Slots};
use super::{Wide, Width, Widths, is_word};
use crate::frontend::{self, Unit};
use crate::ty::{Int, Ty};

#[derive(Clone)]
pub struct Sig {
    pub params: Vec<Ty>,
    pub ret: Ty,
}

pub struct Walk<'a, 'db> {
    pub sema: &'a Semantics<'db, RootDatabase>,
    pub db: &'db RootDatabase,
    module: Module,
    pub slots: Slots,
    nodes: HashMap<SyntaxNode, Ty>,
    locals: HashMap<Local<'db>, Ty>,
    fields: HashMap<Field, Ty>,
    sigs: HashMap<Function, Sig>,
    items: HashMap<ModuleDef, Ty>,
    // Values known from the source: `let n = 10;`, `for i in 0..5`.
    known: HashMap<Local<'db>, u128>,
    rets: Vec<(Ty, bool)>,
    loops: Vec<(Option<String>, Option<(Ty, bool)>)>,
    // `map.entry(k)`: the map's key and value.
    pub entries: HashMap<SyntaxNode, (Ty, Ty)>,
    // The associated types of the program's own traits, and the width each has per Rust type.
    assoc_names: HashSet<String>,
    assocs: HashMap<(String, String), Ty>,
}

const PLACES: u32 = solve::PLACE | solve::BOXED;

// Below this an `int` holds the value, and its sum with another one.
pub const LARGE: u128 = 1 << 30;

const FORMATS: &[&str] = &[
    "println",
    "print",
    "eprintln",
    "eprint",
    "format",
    "format_args",
    "write",
    "writeln",
    "panic",
    "todo",
    "unimplemented",
    "unreachable",
];

const OPERATORS: &[&str] = &[
    "add", "sub", "mul", "div", "rem", "neg", "not", "bitand", "bitor", "bitxor", "shl", "shr",
];

pub fn analyze<'db>(sema: &Semantics<'db, RootDatabase>, units: &[Unit]) -> Wide<'db> {
    let Some(first) = units.first() else {
        return Wide::default();
    };
    let mut w = Walk {
        sema,
        db: sema.db,
        module: first.module,
        slots: Slots::default(),
        nodes: HashMap::new(),
        locals: HashMap::new(),
        fields: HashMap::new(),
        sigs: HashMap::new(),
        items: HashMap::new(),
        known: HashMap::new(),
        rets: Vec::new(),
        loops: Vec::new(),
        entries: HashMap::new(),
        assoc_names: HashSet::new(),
        assocs: HashMap::new(),
    };
    for unit in units {
        let file = sema.parse(unit.file_id);
        let traits = file.syntax().descendants().filter_map(ast::Trait::cast);
        let items = traits.filter_map(|t| t.assoc_item_list());
        let names = items.flat_map(|l| l.assoc_items()).filter_map(|i| match i {
            ast::AssocItem::TypeAlias(a) => Some(a.name()?.text().to_string()),
            _ => None,
        });
        w.assoc_names.extend(names);
    }
    for unit in units {
        frontend::enter_package(&unit.crates);
        w.module = unit.module;
        let file = sema.parse(unit.file_id);
        w.file(file.syntax());
    }
    w.finish()
}

pub fn has_slots(t: &Ty) -> bool {
    !slots_of(t).is_empty()
}

pub fn slots_of(t: &Ty) -> Vec<u32> {
    let mut out = Vec::new();
    t.map(&mut |t| {
        if let Ty::Slot(s) = t {
            out.push(*s);
        }
        None
    });
    out
}

fn has_params(t: &Ty) -> bool {
    let mut found = false;
    t.map(&mut |t| {
        found |= matches!(t, Ty::Param(_));
        None
    });
    found
}

pub fn strip(e: &ast::Expr) -> ast::Expr {
    match e {
        ast::Expr::ParenExpr(p) => p.expr().map_or(e.clone(), |i| strip(&i)),
        ast::Expr::RefExpr(r) => r.expr().map_or(e.clone(), |i| strip(&i)),
        _ => e.clone(),
    }
}

pub fn macro_name(mc: &ast::MacroCall) -> String {
    mc.path()
        .and_then(|p| p.segment())
        .map(|s| s.syntax().text().to_string())
        .unwrap_or_default()
}

impl<'db> Walk<'_, 'db> {
    // --- slots ---------------------------------------------------------------------------------

    pub fn convert(&self, t: &Type<'db>) -> Ty {
        frontend::convert(self.sema, self.module, t)
    }

    pub fn raw(&self, e: &ast::Expr) -> Ty {
        match self.sema.type_of_expr(e) {
            Some(t) => self.convert(&t.original),
            None => Ty::Other("{unknown}".into()),
        }
    }

    // `t` with a new slot for every `usize`.
    pub fn shape(&mut self, t: &Ty) -> Ty {
        let top = matches!(t.strip_refs(), Ty::Int(_));
        let slots = &mut self.slots;
        t.map(&mut |t| {
            let marks = if top { 0 } else { solve::BOXED };
            is_word(t).then(|| Ty::Slot(slots.add(marks)))
        })
    }

    // The type of a local, field, parameter or return value.
    fn place(&mut self, rust: &Type<'db>) -> Ty {
        let t = self.shape(&self.convert(rust));
        if let Ty::Slot(s) = t.strip_refs() {
            self.slots.mark(*s, solve::PLACE);
        }
        t
    }

    fn is_guard(&self, t: &Type<'db>) -> bool {
        let Some(adt) = t.strip_references().as_adt() else {
            return false;
        };
        let name = adt.name(self.db).as_str().to_string();
        !is_local(self.db, adt.module(self.db))
            && (name.ends_with("Guard") || matches!(name.as_str(), "Ref" | "RefMut"))
    }

    // A `Cell`, `Mutex`, atomic, ..: in Java the value itself.
    pub fn is_cell(&self, t: &Type<'db>) -> bool {
        let t = t.strip_references();
        let Some(adt) = t.as_adt() else { return false };
        if is_local(self.db, adt.module(self.db)) {
            return false;
        }
        let name = adt.name(self.db).as_str().to_string();
        match name.as_str() {
            "Box" | "Rc" | "Arc" | "Cow" | "Reverse" | "ManuallyDrop" | "Pin" => t
                .type_arguments()
                .next()
                .is_some_and(|inner| self.is_cell(&inner)),
            "Cell" | "RefCell" | "Mutex" | "RwLock" => true,
            n => n.starts_with("Atomic"),
        }
    }

    pub fn shape_of(&mut self, e: &ast::Expr) -> Ty {
        self.shape(&self.raw(e))
    }

    pub fn mark(&mut self, t: &Ty, marks: u32) {
        for s in slots_of(t) {
            self.slots.mark(s, marks);
        }
    }

    pub fn pin(&mut self, t: &Ty) {
        self.mark(t, solve::INT);
    }

    // `a` and `b` are one Java type.
    pub fn same(&mut self, a: &Ty, b: &Ty) {
        match (a.strip_refs(), b.strip_refs()) {
            (Ty::Slot(x), Ty::Slot(y)) => self.slots.union(*x, *y),
            (Ty::Never, _) | (_, Ty::Never) => {}
            (Ty::Vec(x), Ty::Vec(y))
            | (Ty::Set { t: x, .. }, Ty::Set { t: y, .. })
            | (Ty::Deque(x), Ty::Deque(y))
            | (Ty::Heap(x), Ty::Heap(y))
            | (Ty::Option(x), Ty::Option(y))
            | (Ty::MutRef(x), Ty::MutRef(y))
            | (Ty::Iter(x), Ty::Iter(y)) => self.same(x, y),
            (Ty::Map { k: a, v: b, .. }, Ty::Map { k: c, v: d, .. })
            | (Ty::Result(a, b), Ty::Result(c, d)) => {
                self.same(a, c);
                self.same(b, d);
            }
            (Ty::Range { t: x, .. }, Ty::Range { t: y, .. }) => self.same(x, y),
            (Ty::Tuple(xs), Ty::Tuple(ys)) if xs.len() == ys.len() => self.all_same(xs, ys),
            (Ty::Adt { args: xs, .. }, Ty::Adt { args: ys, .. }) if xs.len() == ys.len() => {
                self.all_same(xs, ys)
            }
            (Ty::Fn { params: xs, ret: a }, Ty::Fn { params: ys, ret: b })
                if xs.len() == ys.len() =>
            {
                self.all_same(xs, ys);
                self.same(a, b);
            }
            // A collection handed to an `impl IntoIterator`.
            (Ty::Iter(x), other) | (other, Ty::Iter(x)) if let Some(item) = item_of(other) => {
                self.same(x, &item)
            }
            (x, y) => {
                self.pin(x);
                self.pin(y);
            }
        }
    }

    fn all_same(&mut self, xs: &[Ty], ys: &[Ty]) {
        for (x, y) in xs.iter().zip(ys) {
            self.same(x, y);
        }
    }

    pub fn link(&mut self, from: u32, to: u32, link: Link) {
        self.slots.links.push((from, to, link));
    }

    // Records `t` as the type of `e`, unless the rules lost track of it.
    pub fn note(&mut self, e: &ast::Expr, t: Ty) -> Ty {
        let raw = self.raw(e);
        let mut words = 0;
        raw.map(&mut |t| {
            words += usize::from(is_word(t));
            None
        });
        let t = if slots_of(&t).len() == words {
            t
        } else {
            self.pin(&t);
            let t = self.shape(&raw);
            self.pin(&t);
            t
        };
        if words > 0 {
            self.nodes.insert(e.syntax().clone(), t.clone());
        }
        t
    }

    // --- places --------------------------------------------------------------------------------

    pub fn local(&mut self, l: Local<'db>) -> Ty {
        if let Some(t) = self.locals.get(&l) {
            return t.clone();
        }
        let t = self.place(&l.ty(self.db));
        self.locals.insert(l, t.clone());
        t
    }

    pub fn field(&mut self, f: Field) -> Ty {
        if let Some(t) = self.fields.get(&f) {
            return t.clone();
        }
        let t = self.place(&f.ty(self.db));
        self.fields.insert(f, t.clone());
        t
    }

    pub fn sig(&mut self, f: Function) -> Sig {
        if let Some(s) = self.sigs.get(&f) {
            return s.clone();
        }
        let params = f
            .assoc_fn_params(self.db)
            .iter()
            .map(|p| match p.as_local(self.db) {
                Some(l) => self.local(l),
                None => self.place(p.ty()),
            })
            .collect();
        let ret = self.place(&f.ret_type(self.db));
        let sig = Sig { params, ret };
        self.sigs.insert(f, sig.clone());
        let mut all = sig.params.clone();
        all.push(sig.ret.clone());
        match self.trait_fn(f) {
            Some(Ok(decl)) => {
                let decl = self.sig(decl);
                for (a, b) in decl.params.iter().zip(&sig.params) {
                    // `Self` is each type's own.
                    if !matches!(a.strip_refs(), Ty::Param(p) if p == "Self") {
                        self.implements(a, b);
                    }
                }
                self.implements(&decl.ret, &sig.ret);
            }
            // What calls it is Java's own code, or an operator.
            Some(Err(name))
                if !matches!(
                    name.as_str(),
                    "next" | "next_back" | "from" | "index" | "index_mut" | "default" | "from_str"
                ) && !OPERATORS.contains(&name.trim_end_matches("_assign")) =>
            {
                all.iter().for_each(|t| self.pin(t))
            }
            _ => {}
        }
        sig
    }

    fn implements(&mut self, decl: &Ty, own: &Ty) {
        if !has_params(decl) {
            return self.same(decl, own);
        }
        let mut given = HashMap::new();
        self.fit(None, own, decl, &mut given);
        for (name, t) in given {
            if self.assoc(&name, &t).is_none() {
                self.pin(&t);
            }
        }
    }

    // What `Out` (or `R::Out`, named `ROut`) is where it stands for `t`: one Java type for all.
    fn assoc(&mut self, param: &str, t: &Ty) -> Option<Ty> {
        let names = self.assoc_names.iter();
        let name = names
            .filter(|n| param.ends_with(n.as_str()))
            .max_by_key(|n| n.len())?;
        let plain = t
            .strip_refs()
            .map(&mut |t| (is_word(t) || matches!(t, Ty::Slot(_))).then_some(Ty::Slot(0)));
        let key = (name.clone(), format!("{plain:?}"));
        if !self.assocs.contains_key(&key) {
            let slots = &mut self.slots;
            let own = plain
                .map(&mut |t| matches!(t, Ty::Slot(_)).then(|| Ty::Slot(slots.add(solve::BOXED))));
            self.assocs.insert(key.clone(), own);
        }
        self.assocs.get(&key).cloned()
    }

    // The trait method `f` implements, or its name when the trait is std's.
    fn trait_fn(&self, f: Function) -> Option<Result<Function, String>> {
        use ra_ap_hir::AsAssocItem;
        let AssocItemContainer::Impl(i) = f.as_assoc_item(self.db)?.container(self.db) else {
            return None;
        };
        let tr = i.trait_(self.db)?;
        let name = f.name(self.db);
        if !is_local(self.db, tr.module(self.db)) {
            return Some(Err(name.as_str().to_string()));
        }
        tr.items(self.db).into_iter().find_map(|i| match i {
            AssocItem::Function(d) if d.name(self.db) == name => Some(Ok(d)),
            _ => None,
        })
    }

    fn item(&mut self, def: ModuleDef) -> Ty {
        use ra_ap_hir::AsAssocItem;
        if let Some(t) = self.items.get(&def) {
            return t.clone();
        }
        let (rust, assoc) = match def {
            ModuleDef::Const(c) => (c.ty(self.db), c.as_assoc_item(self.db)),
            ModuleDef::Static(s) => (s.ty(self.db), None),
            _ => return Ty::Unit,
        };
        let t = self.place(&rust);
        self.items.insert(def, t.clone());
        // A trait's const is read through whichever type stands for `Self`: one Java type for all.
        if let (ModuleDef::Const(c), Some(AssocItemContainer::Impl(i))) =
            (def, assoc.map(|a| a.container(self.db)))
            && let Some(tr) = i.trait_(self.db)
        {
            let decl = tr.items(self.db).into_iter().find_map(|x| match x {
                AssocItem::Const(d) if d.name(self.db) == c.name(self.db) => Some(d),
                _ => None,
            });
            match decl {
                Some(d) if is_local(self.db, tr.module(self.db)) => {
                    let whole = self.item(ModuleDef::Const(d));
                    self.same(&whole, &t);
                }
                _ => self.pin(&t),
            }
        }
        t
    }

    // `T` -> what the value's type has for it.
    fn adt_args(&mut self, adt: Adt, t: &Ty) -> HashMap<String, Ty> {
        let mut out = HashMap::new();
        if let (Ty::Adt { args: names, .. }, Ty::Adt { args, .. }) =
            (self.convert(&adt.ty(self.db)), t.strip_refs())
            && names.len() == args.len()
        {
            for (n, a) in names.into_iter().zip(args) {
                if let Ty::Param(p) = n {
                    out.insert(p, a.clone());
                }
            }
        }
        out
    }

    // --- files and functions -------------------------------------------------------------------

    fn file(&mut self, root: &SyntaxNode) {
        let mut stack = vec![root.clone()];
        while let Some(n) = stack.pop() {
            for d in n.descendants() {
                if let Some(mc) = ast::MacroCall::cast(d.clone()) {
                    if let Some(exp) = self.sema.expand_macro_call(&mc) {
                        stack.push(exp.value);
                    }
                } else if let Some(f) = ast::Fn::cast(d.clone()) {
                    self.function(&f);
                } else if let Some(c) = ast::Const::cast(d.clone()) {
                    if let Some(def) = self.sema.to_def(&c) {
                        self.item_decl(ModuleDef::Const(def), c.ty(), c.body());
                    }
                } else if let Some(s) = ast::Static::cast(d.clone()) {
                    if let Some(def) = self.sema.to_def(&s) {
                        self.item_decl(ModuleDef::Static(def), s.ty(), s.body());
                    }
                } else if let Some(i) = ast::Impl::cast(d.clone()) {
                    self.iterator_items(&i);
                    self.assoc_items(&i);
                } else if let Some(f) = ast::RecordField::cast(d.clone()) {
                    if let Some(def) = self.sema.to_def(&f) {
                        let t = self.field(def);
                        self.note_type(f.ty(), &t);
                    }
                } else if let Some(f) = ast::TupleField::cast(d.clone())
                    && let Some(def) = self.sema.to_def(&f)
                {
                    let t = self.field(def);
                    self.note_type(f.ty(), &t);
                }
            }
        }
    }

    // `type Item = usize;` is what `next` returns.
    fn iterator_items(&mut self, i: &ast::Impl) {
        let items: Vec<_> = i
            .assoc_item_list()
            .into_iter()
            .flat_map(|l| l.assoc_items())
            .collect();
        let ret = items.iter().find_map(|x| match x {
            ast::AssocItem::Fn(f) => {
                let def = self.sema.to_def(f)?;
                let name = def.name(self.db);
                matches!(name.as_str(), "next" | "into_iter").then_some(def)
            }
            _ => None,
        });
        let Some(whole) = ret.map(|f| self.sig(f).ret) else {
            return;
        };
        for x in items {
            let ast::AssocItem::TypeAlias(a) = x else {
                continue;
            };
            match a.name().map(|n| n.text().to_string()).as_deref() {
                Some("Item") if let Some(item) = item_of(&whole) => self.note_type(a.ty(), &item),
                Some("IntoIter") => self.note_type(a.ty(), &whole),
                _ => {}
            }
        }
    }

    fn assoc_items(&mut self, i: &ast::Impl) {
        let own = self.sema.to_def(i).and_then(|i| i.trait_(self.db));
        if !own.is_some_and(|t| is_local(self.db, t.module(self.db))) {
            return;
        }
        for x in i.assoc_item_list().iter().flat_map(|l| l.assoc_items()) {
            if let ast::AssocItem::TypeAlias(a) = x
                && let (Some(name), Some(ty)) = (a.name(), a.ty())
                && let Some(rust) = self.sema.resolve_type(&ty)
                && let Some(t) = self.assoc(&name.text(), &self.convert(&rust))
            {
                self.note_type(Some(ty), &t);
            }
        }
    }

    fn item_decl(&mut self, def: ModuleDef, ty: Option<ast::Type>, body: Option<ast::Expr>) {
        let t = self.item(def);
        self.note_type(ty, &t);
        if let Some(body) = body {
            self.into(&body, &t, false);
        }
    }

    // A type as the program writes it.
    fn note_type(&mut self, ty: Option<ast::Type>, t: &Ty) {
        if let Some(ty) = ty
            && has_slots(t)
        {
            self.nodes.insert(ty.syntax().clone(), t.clone());
        }
    }

    fn function(&mut self, f: &ast::Fn) {
        let Some(def) = self.sema.to_def(f) else {
            return;
        };
        let sig = self.sig(def);
        for (p, t) in f.param_list().into_iter().flat_map(|l| l.params()).zip(
            sig.params
                .iter()
                .skip(usize::from(def.has_self_param(self.db))),
        ) {
            if let Some(pat) = p.pat() {
                self.bind(&pat, t);
            }
            self.note_type(p.ty(), t);
        }
        self.note_type(f.ret_type().and_then(|r| r.ty()), &sig.ret);
        if let Some(body) = f.body() {
            self.rets.push((sig.ret.clone(), false));
            let loops = std::mem::take(&mut self.loops);
            self.into(&ast::Expr::BlockExpr(body), &sig.ret, false);
            self.loops = loops;
            self.rets.pop();
        }
    }

    // --- patterns ------------------------------------------------------------------------------

    fn note_pat(&mut self, p: &ast::Pat, t: &Ty) {
        if has_slots(t) {
            self.nodes.insert(p.syntax().clone(), t.clone());
        }
    }

    pub fn bind(&mut self, p: &ast::Pat, t: &Ty) {
        self.note_pat(p, t);
        let t = t.strip_refs().clone();
        match p {
            ast::Pat::IdentPat(ip) => {
                if let Some(l) = self.sema.to_def(ip) {
                    let own = self.local(l);
                    self.same(&own, &t);
                }
                if let Some(inner) = ip.pat() {
                    self.bind(&inner, &t);
                }
            }
            ast::Pat::ParenPat(q) => q.pat().iter().for_each(|q| self.bind(q, &t)),
            ast::Pat::RefPat(q) => q.pat().iter().for_each(|q| self.bind(q, &t)),
            ast::Pat::BoxPat(q) => q.pat().iter().for_each(|q| self.bind(q, &t)),
            ast::Pat::OrPat(q) => q.pats().for_each(|q| self.bind(&q, &t)),
            ast::Pat::TuplePat(q) => match &t {
                Ty::Tuple(ts) => self.bind_all(q.fields().collect(), ts),
                _ => self.lose_pat(p),
            },
            ast::Pat::SlicePat(q) => {
                for q in q.pats() {
                    let rest = match &q {
                        ast::Pat::IdentPat(ip) => {
                            matches!(ip.pat(), Some(ast::Pat::RestPat(_)))
                        }
                        _ => false,
                    };
                    match (&q, item_of(&t)) {
                        (ast::Pat::RestPat(_), _) => {}
                        (ast::Pat::IdentPat(ip), Some(_)) if rest => {
                            if let Some(l) = self.sema.to_def(ip) {
                                let own = self.local(l);
                                self.same(&own, &t);
                            }
                        }
                        (_, Some(item)) => self.bind(&q, &item),
                        _ => self.lose_pat(&q),
                    }
                }
            }
            ast::Pat::TupleStructPat(q) => {
                let fields: Vec<_> = q.fields().collect();
                let def = q.path().and_then(|p| self.sema.resolve_path(&p));
                let name = q
                    .path()
                    .and_then(|p| p.segment())
                    .map(|s| s.syntax().text().to_string())
                    .unwrap_or_default();
                match (&t, name.as_str(), self.variant_of(def)) {
                    (Ty::Option(x), "Some", None) => self.bind_all(fields, &[(**x).clone()]),
                    (Ty::Result(x, _), "Ok", None) => self.bind_all(fields, &[(**x).clone()]),
                    (Ty::Result(_, x), "Err", None) => self.bind_all(fields, &[(**x).clone()]),
                    (_, "Reverse" | "Wrapping", None) => {
                        self.bind_all(fields, std::slice::from_ref(&t))
                    }
                    (_, _, Some(v)) => {
                        let ts = self.field_types(v, &t);
                        self.bind_all(fields, &ts);
                    }
                    _ => self.lose_pat(p),
                }
            }
            ast::Pat::RecordPat(q) => {
                for f in q
                    .record_pat_field_list()
                    .into_iter()
                    .flat_map(|l| l.fields())
                {
                    let (Some((def, _)), Some(inner)) =
                        (self.sema.resolve_record_pat_field(&f), f.pat())
                    else {
                        continue;
                    };
                    let args = self.adt_args(def.parent_def(self.db).adt(self.db), &t);
                    let ft = self.field(def).map_params(&|p| args.get(p).cloned());
                    self.bind(&inner, &ft);
                }
            }
            ast::Pat::MacroPat(_) => self.lose_pat(p),
            // `usize::MAX => ..`
            ast::Pat::PathPat(q) => {
                let def = q.path().and_then(|p| self.sema.resolve_path(&p));
                if let Some(PathResolution::Def(def @ ModuleDef::Const(_))) = def {
                    let own = def.module(self.db).is_some_and(|m| is_local(self.db, m));
                    match (own.then(|| self.item(def)), t.strip_refs()) {
                        (Some(Ty::Slot(c)), Ty::Slot(s)) => self.slots.named.push((*s, c)),
                        (None, _) => self.mark(&t, solve::MARKER),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    // The fields of `Some(a, .., z)`, whatever `..` leaves out.
    fn bind_all(&mut self, pats: Vec<ast::Pat>, ts: &[Ty]) {
        let rest = pats.iter().position(|p| matches!(p, ast::Pat::RestPat(_)));
        let after = rest.map_or(0, |r| pats.len() - r - 1);
        for (i, p) in pats.iter().enumerate() {
            let at = match rest {
                Some(r) if i == r => continue,
                Some(r) if i > r => ts.len().checked_sub(after - (i - r - 1)),
                _ => Some(i),
            };
            if let Some(t) = at.and_then(|i| ts.get(i)) {
                self.bind(p, &t.clone());
            }
        }
    }

    fn lose_pat(&mut self, p: &ast::Pat) {
        for ip in p.syntax().descendants().filter_map(ast::IdentPat::cast) {
            if let Some(l) = self.sema.to_def(&ip) {
                let t = self.local(l);
                self.pin(&t);
            }
        }
    }

    // A struct or variant of the program (std's `Some` and the like are `None`).
    fn variant_of(&self, def: Option<PathResolution<'db>>) -> Option<Variant> {
        let v = match def? {
            PathResolution::Def(ModuleDef::EnumVariant(v)) => Variant::EnumVariant(v),
            PathResolution::Def(ModuleDef::Adt(Adt::Struct(s))) => Variant::Struct(s),
            PathResolution::Def(ModuleDef::TypeAlias(a)) => match a.ty(self.db).as_adt()? {
                Adt::Struct(s) => Variant::Struct(s),
                _ => return None,
            },
            PathResolution::SelfType(i) => match i.self_ty(self.db).as_adt()? {
                Adt::Struct(s) => Variant::Struct(s),
                _ => return None,
            },
            _ => return None,
        };
        is_local(self.db, v.module(self.db)).then_some(v)
    }

    fn field_types(&mut self, v: Variant, t: &Ty) -> Vec<Ty> {
        let args = self.adt_args(v.adt(self.db), t);
        v.fields(self.db)
            .into_iter()
            .map(|f| self.field(f).map_params(&|p| args.get(p).cloned()))
            .collect()
    }

    // --- values --------------------------------------------------------------------------------

    // The biggest value `e` can have, when the source says so.
    pub fn most(&self, e: &ast::Expr) -> Option<u128> {
        use ast::ArithOp::*;
        match e {
            ast::Expr::Literal(l) => match l.kind() {
                ast::LiteralKind::IntNumber(n) => n.value().ok(),
                ast::LiteralKind::Byte(_) => Some(255),
                _ => None,
            },
            ast::Expr::ParenExpr(p) => self.most(&p.expr()?),
            ast::Expr::RefExpr(r) => self.most(&r.expr()?),
            ast::Expr::PathExpr(p) => match self.sema.resolve_path(&p.path()?)? {
                PathResolution::Local(l) => self.known.get(&l).copied(),
                PathResolution::Def(ModuleDef::Const(c)) => {
                    use ra_ap_hir::HasSource;
                    // `i32::MAX as usize + 1`
                    if !is_local(self.db, c.module(self.db)) {
                        let text = p.syntax().text().to_string();
                        return match text.rsplit("::").nth(1)? {
                            _ if !text.ends_with("::MAX") => None,
                            "u8" => Some(u8::MAX as u128),
                            "i32" => Some(i32::MAX as u128),
                            "u32" => Some(u32::MAX as u128),
                            "i64" => Some(i64::MAX as u128),
                            "u64" => Some(u64::MAX as u128),
                            _ => None,
                        };
                    }
                    let src = is_local(self.db, c.module(self.db)).then(|| c.source(self.db))??;
                    self.most(&src.value.body()?)
                }
                _ => None,
            },
            ast::Expr::CastExpr(c) => {
                let inner = c.expr()?;
                match self.raw(&inner).strip_refs() {
                    Ty::Int(Int::U8) => Some(self.most(&inner).unwrap_or(255)),
                    Ty::Int(Int::U16) | Ty::Char => Some(0x10_FFFF),
                    Ty::Bool => Some(1),
                    // `(x as i8) as u32`
                    Ty::Int(i) if !i.is_unsigned() && self.maybe_negative(&inner, 3) => {
                        let to = self.raw(e);
                        let signed = matches!(to.strip_refs(), Ty::Int(i) if !i.is_unsigned());
                        self.most(&inner).filter(|_| signed)
                    }
                    _ => self.most(&inner),
                }
            }
            ast::Expr::IfExpr(i) => {
                let other = match i.else_branch()? {
                    ast::ElseBranch::Block(b) => ast::Expr::BlockExpr(b),
                    ast::ElseBranch::IfExpr(i) => ast::Expr::IfExpr(i),
                };
                let then = self.most(&ast::Expr::BlockExpr(i.then_branch()?))?;
                Some(then.max(self.most(&other)?))
            }
            ast::Expr::BlockExpr(b) => self.most(&b.stmt_list()?.tail_expr()?),
            ast::Expr::BinExpr(b) => {
                let ast::BinaryOp::ArithOp(op) = b.op_kind()? else {
                    return None;
                };
                let (l, r) = (self.most(&b.lhs()?), self.most(&b.rhs()?));
                match op {
                    Add => l?.checked_add(r?),
                    Mul => l?.checked_mul(r?),
                    Shl => l?.checked_shl(u32::try_from(r?).ok()?),
                    Sub | Div | Shr => l,
                    Rem => r.map(|r| r.saturating_sub(1)).or(l),
                    BitAnd => match (l, r) {
                        (Some(l), Some(r)) => Some(l.min(r)),
                        (l, r) => l.or(r),
                    },
                    BitOr | BitXor => None,
                }
            }
            _ => None,
        }
    }

    // Whether `usize::MAX` at `e` is computed with or shown, not just compared or stored.
    // The expression `e` is an operand or argument of.
    fn user(e: &ast::Expr) -> Option<ast::Expr> {
        let mut at = e.syntax().parent()?;
        while let Some(p) = ast::Expr::cast(at.clone()) {
            let same = match &p {
                ast::Expr::ParenExpr(_) | ast::Expr::RefExpr(_) => true,
                ast::Expr::PrefixExpr(x) => x.op_kind() == Some(ast::UnaryOp::Deref),
                _ => false,
            };
            if !same {
                break;
            }
            at = p.syntax().parent()?;
        }
        if ast::ArgList::can_cast(at.kind()) {
            at = at.parent()?;
        }
        ast::Expr::cast(at)
    }

    // The low 32 bits of `e` are not enough for what is done with it.
    fn needs_whole(&self, e: &ast::Expr) -> bool {
        use ast::ArithOp::{Div, Rem, Shr};
        use ast::BinaryOp::{ArithOp, Assignment, CmpOp};
        match Self::user(e) {
            Some(ast::Expr::BinExpr(b)) => match b.op_kind() {
                Some(CmpOp(_) | ArithOp(Div | Rem)) => true,
                Some(Assignment {
                    op: Some(Div | Rem),
                }) => true,
                Some(ArithOp(Shr) | Assignment { op: Some(Shr) }) => {
                    b.lhs().is_some_and(|l| strip(&l) == strip(e))
                }
                _ => false,
            },
            Some(ast::Expr::CastExpr(c)) => {
                !matches!(self.raw(&ast::Expr::CastExpr(c)), Ty::Int(i) if !i.is_long())
            }
            Some(ast::Expr::MatchExpr(_)) => true,
            Some(ast::Expr::MethodCallExpr(m)) => {
                let number =
                    (m.receiver()).is_some_and(|r| matches!(self.raw(&r).strip_refs(), Ty::Int(_)));
                let name = m.name_ref().map(|n| n.text().to_string());
                let low = matches!(
                    name.as_deref(),
                    Some(
                        "wrapping_add"
                            | "wrapping_sub"
                            | "wrapping_mul"
                            | "wrapping_neg"
                            | "wrapping_shl"
                            | "clone"
                    )
                );
                number && !low
            }
            _ => false,
        }
    }

    fn computes_with(&self, e: &ast::Expr) -> bool {
        match Self::user(e) {
            Some(ast::Expr::CastExpr(_) | ast::Expr::PrefixExpr(_)) => true,
            Some(ast::Expr::BinExpr(b)) => matches!(
                b.op_kind(),
                Some(ast::BinaryOp::ArithOp(_) | ast::BinaryOp::Assignment { op: Some(_) })
            ),
            Some(ast::Expr::MethodCallExpr(m)) => {
                let number =
                    (m.receiver()).is_some_and(|r| matches!(self.raw(&r).strip_refs(), Ty::Int(_)));
                // These work the same on Java's own maximum.
                let name = m
                    .name_ref()
                    .map(|n| n.text().to_string())
                    .unwrap_or_default();
                number
                    && !name.starts_with("saturating_")
                    && !matches!(
                        name.as_str(),
                        "min"
                            | "max"
                            | "clamp"
                            | "cmp"
                            | "partial_cmp"
                            | "eq"
                            | "ne"
                            | "lt"
                            | "le"
                            | "gt"
                            | "ge"
                            | "clone"
                            | "to_owned"
                            | "into"
                            | "borrow"
                    )
            }
            _ => false,
        }
    }

    // The numbers a `{}` or `{:?}` shows, with those in the fields of the program's own types.
    fn printed(&mut self, t: &Ty, rust: &ra_ap_hir::Type<'db>, seen: &mut Vec<Adt>) {
        self.mark(t, solve::READ | solve::WHOLE);
        let rust = rust.strip_references();
        let inner: Vec<_> = rust.type_arguments().collect();
        for x in inner {
            self.printed(&Ty::Unit, &x, seen);
        }
        let Some(Adt::Struct(s)) = rust.as_adt() else {
            return;
        };
        let own = is_local(self.db, s.module(self.db));
        if own && !seen.contains(&Adt::Struct(s)) {
            seen.push(Adt::Struct(s));
            for f in s.fields(self.db) {
                let ft = self.field(f);
                self.printed(&ft, &f.ty(self.db), seen);
            }
        }
    }

    // A `u64` that may have its top bit set: not `h % n`, `h >> 1` or `h & 0xFF`.
    fn fills_u64(&self, t: &Ty, e: &ast::Expr) -> bool {
        use ast::ArithOp::*;
        let fills = |e: Option<ast::Expr>| {
            e.is_some_and(|e| {
                self.most(&e).is_none_or(|v| v > i64::MAX as u128) && self.fills_u64(t, &e)
            })
        };
        matches!(t, Ty::Int(Int::U64))
            && match strip(e) {
                ast::Expr::BinExpr(b) => match b.op_kind() {
                    Some(ast::BinaryOp::ArithOp(Rem | Shr | Div)) => false,
                    Some(ast::BinaryOp::ArithOp(BitAnd)) => fills(b.lhs()) && fills(b.rhs()),
                    _ => true,
                },
                _ => true,
            }
    }

    // A signed number that may be below zero, as far as its source shows.
    fn maybe_negative(&self, e: &ast::Expr, depth: u32) -> bool {
        use ast::ArithOp::*;
        let or = |x: Option<ast::Expr>| x.is_some_and(|x| self.maybe_negative(&x, depth));
        match strip(e) {
            ast::Expr::Literal(_) => false,
            ast::Expr::PathExpr(p) if p.syntax().text().to_string().ends_with("::MAX") => false,
            // `v.len() as i32`
            ast::Expr::CastExpr(c) => c.expr().is_some_and(|i| match self.raw(&i).strip_refs() {
                Ty::Int(t) => {
                    // `200u8 as i8`; a length fits every type from 32 bits on.
                    let to = match self.raw(&strip(e)).strip_refs() {
                        Ty::Int(to) => to.bits(),
                        _ => 128,
                    };
                    let cut = t.bits() > to || t.is_unsigned() && t.bits() == to;
                    let length = matches!(t, Int::Usize) && to >= 32;
                    let fits = || self.most(&i).is_some_and(|v| v < 1 << (to - 1));
                    cut && !length && !fits() || !t.is_unsigned() && self.maybe_negative(&i, depth)
                }
                Ty::F32 | Ty::F64 => true,
                _ => false,
            }),
            ast::Expr::MethodCallExpr(m) => {
                let name = m
                    .name_ref()
                    .map(|n| n.text().to_string())
                    .unwrap_or_default();
                match name.as_str() {
                    "min" | "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "clone" => true,
                    "signum" | "wrapping_neg" => true,
                    _ => false,
                }
            }
            ast::Expr::CallExpr(_) | ast::Expr::TryExpr(_) | ast::Expr::MacroExpr(_) => false,
            ast::Expr::BinExpr(b) => match b.op_kind() {
                Some(ast::BinaryOp::ArithOp(Sub)) => true,
                Some(ast::BinaryOp::ArithOp(Add | Mul | BitOr | BitXor)) => {
                    // `127i16 * 1009` wraps.
                    let over = match self.raw(e).strip_refs() {
                        Ty::Int(t) => self.most(e).is_some_and(|v| v >= 1 << (t.bits() - 1)),
                        _ => false,
                    };
                    over || or(b.lhs()) || or(b.rhs())
                }
                Some(ast::BinaryOp::ArithOp(BitAnd)) => or(b.lhs()) && or(b.rhs()),
                _ => or(b.lhs()),
            },
            ast::Expr::PathExpr(p) => {
                let Some(PathResolution::Local(l)) =
                    p.path().and_then(|p| self.sema.resolve_path(&p))
                else {
                    return false;
                };
                let Some(ip) = l.primary_source(self.db).into_ident_pat() else {
                    return true;
                };
                match ip.syntax().parent() {
                    Some(n) if ast::LetStmt::can_cast(n.kind()) => {
                        let init = ast::LetStmt::cast(n).and_then(|l| l.initializer());
                        ip.mut_token().is_some()
                            || depth > 0 && init.is_none_or(|i| self.maybe_negative(&i, depth - 1))
                    }
                    // `for i in 0..n`
                    Some(n) if let Some(f) = ast::ForExpr::cast(n.clone()) => {
                        !matches!(f.iterable(), Some(ast::Expr::RangeExpr(r))
                            if r.start().is_some_and(|s| !self.maybe_negative(&s, depth)))
                    }
                    _ => true,
                }
            }
            _ => true,
        }
    }

    // `usize::MAX`, `x as usize` from 64 bits, a parsed number: as wide as the place wants it.
    fn is_elastic(&self, e: &ast::Expr) -> bool {
        match e {
            ast::Expr::ParenExpr(p) => p.expr().is_some_and(|i| self.is_elastic(&i)),
            ast::Expr::PathExpr(p) => p.path().is_some_and(|p| {
                let text = p.syntax().text().to_string();
                (text.ends_with("::MAX") || text.ends_with("::MIN"))
                    && matches!(
                        self.sema.resolve_path(&p),
                        Some(PathResolution::Def(ModuleDef::Const(c)))
                            if !is_local(self.db, c.module(self.db))
                    )
            }),
            ast::Expr::CastExpr(c) => c.expr().is_some_and(|i| match self.raw(&i).strip_refs() {
                Ty::Int(i) => i.is_long(),
                Ty::F32 | Ty::F64 | Ty::Big(_) => true,
                _ => false,
            }),
            ast::Expr::TryExpr(t) => t.expr().is_some_and(|i| self.is_elastic(&i)),
            ast::Expr::MethodCallExpr(m) => {
                let name = m.name_ref().map(|n| n.text().to_string());
                match name.as_deref() {
                    Some("parse") => true,
                    Some(
                        "unwrap" | "expect" | "unwrap_or" | "unwrap_or_default" | "unwrap_or_else"
                        | "ok" | "map_err",
                    ) => m.receiver().is_some_and(|r| self.is_elastic(&r)),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    // `from`, the type of `e`, lands in a place of type `to`.
    pub fn flow(&mut self, e: &ast::Expr, from: &Ty, to: &Ty, boxed: bool) {
        // A cell or its guard is one Java array, whatever name it goes by.
        let held = self.sema.type_of_expr(e);
        let shared = from.is_mut_reference() && to.is_mut_reference()
            || held.is_some_and(|t| self.is_cell(&t.original) || self.is_guard(&t.original));
        match (from.strip_refs(), to.strip_refs()) {
            (Ty::Slot(a), Ty::Slot(b)) if shared || self.is_elastic(e) => self.slots.union(*a, *b),
            (Ty::Slot(a), Ty::Slot(b)) => {
                match self.most(e) {
                    Some(v) if v > 1 << 30 => self.slots.mark(*b, solve::LONG),
                    Some(v) if v >= LARGE => self.slots.mark(*b, solve::GROWS),
                    _ => {}
                }
                self.link(*a, *b, Link::Into);
                self.slots.casts.push(Cast {
                    node: e.syntax().clone(),
                    from: *a,
                    to: *b,
                    boxed,
                });
            }
            _ => self.same(from, to),
        }
    }

    // Walks `e`, whose value goes to a place of type `to`.
    pub fn into(&mut self, e: &ast::Expr, to: &Ty, boxed: bool) {
        match e {
            ast::Expr::ParenExpr(p) if let Some(i) = p.expr() => self.into(&i, to, boxed),
            ast::Expr::RefExpr(r)
                if r.mut_token().is_none()
                    && let Some(i) = r.expr() =>
            {
                self.into(&i, &to.strip_refs().clone(), boxed)
            }
            ast::Expr::IfExpr(_)
            | ast::Expr::MatchExpr(_)
            | ast::Expr::BlockExpr(_)
            | ast::Expr::LoopExpr(_) => self.branches(e, to, boxed),
            _ => {
                let t = self.expr(e);
                self.flow(e, &t, to, boxed);
                return;
            }
        }
        if has_slots(to) {
            self.nodes.insert(e.syntax().clone(), to.clone());
        }
    }

    // `e` is a position, size or count.
    pub fn index(&mut self, e: &ast::Expr) {
        let to = Ty::Slot(self.slots.add(solve::INT | solve::INDEX));
        let t = self.expr(e);
        match t.strip_refs() {
            Ty::Slot(_) => self.flow(e, &t, &to, false),
            _ => self.pin(&t),
        }
    }

    pub fn index_or_range(&mut self, e: &ast::Expr) {
        match strip(e) {
            ast::Expr::RangeExpr(r) => {
                for b in [r.start(), r.end()].into_iter().flatten() {
                    self.index(&b);
                }
            }
            _ => self.index(e),
        }
    }

    // `e` goes where nothing here follows it.
    pub fn lose(&mut self, e: &ast::Expr) {
        let t = self.expr(e);
        if let Ty::Slot(_) = t.strip_refs() {
            let to = Ty::Slot(self.slots.add(solve::INT));
            self.flow(e, &t, &to, false);
        } else {
            self.pin(&t);
        }
    }

    // --- expressions ---------------------------------------------------------------------------

    pub fn expr(&mut self, e: &ast::Expr) -> Ty {
        let t = self.typed(e);
        if has_slots(&t) {
            if self.computes_with(e) {
                self.mark(&t, solve::READ);
            }
            if self.needs_whole(e) {
                self.mark(&t, solve::WHOLE);
            }
        }
        self.note(e, t)
    }

    fn typed(&mut self, e: &ast::Expr) -> Ty {
        match e {
            ast::Expr::Literal(_) => {
                let t = self.shape_of(e);
                match self.most(e) {
                    Some(v) if v > i64::MAX as u128 => self.mark(&t, solve::LONG | solve::BITS),
                    // Two of them may not fit; `1_000_000_007` twice does.
                    Some(v) if v > 1 << 30 => self.mark(&t, solve::LONG),
                    _ => {}
                }
                t
            }
            ast::Expr::ParenExpr(p) => match p.expr() {
                Some(i) => self.expr(&i),
                None => Ty::Unit,
            },
            ast::Expr::PathExpr(p) => self.path(e, p),
            ast::Expr::IfExpr(_)
            | ast::Expr::MatchExpr(_)
            | ast::Expr::BlockExpr(_)
            | ast::Expr::LoopExpr(_) => {
                let t = self.shape_of(e);
                self.branches(e, &t, false);
                t
            }
            ast::Expr::WhileExpr(w) => {
                self.each([w.condition()]);
                self.body(w.label(), w.loop_body(), None);
                Ty::Unit
            }
            ast::Expr::ForExpr(f) => {
                self.for_loop(f);
                Ty::Unit
            }
            ast::Expr::RefExpr(r) => match r.expr() {
                Some(i) => Ty::Ref {
                    mutable: r.mut_token().is_some(),
                    inner: Box::new(self.expr(&i)),
                },
                None => Ty::Unit,
            },
            ast::Expr::PrefixExpr(p) => {
                let Some(i) = p.expr() else { return Ty::Unit };
                let t = self.expr(&i);
                match (p.op_kind(), t.strip_refs()) {
                    (Some(ast::UnaryOp::Deref), t) => t.clone(),
                    (Some(op), Ty::Slot(s)) => {
                        let bits = if op == ast::UnaryOp::Not {
                            solve::BITS | solve::SOURCE
                        } else {
                            0
                        };
                        let r = self.slots.add(bits);
                        self.link(*s, r, Link::Keep);
                        self.slots.ops.push(Op {
                            node: e.syntax().clone(),
                            result: r,
                            operands: vec![*s],
                            product: false,
                            sum: false,
                            within: false,
                            timid: false,
                        });
                        Ty::Slot(r)
                    }
                    _ => self.shape_of(e),
                }
            }
            ast::Expr::BinExpr(b) => self.binary(e, b),
            ast::Expr::CallExpr(c) => self.call(e, c),
            ast::Expr::MethodCallExpr(m) => self.method(e, m),
            ast::Expr::FieldExpr(f) => self.field_expr(e, f),
            ast::Expr::IndexExpr(i) => self.index_expr(e, i),
            ast::Expr::RangeExpr(r) => {
                let t = self.shape_of(e);
                match &t {
                    Ty::Iter(item) | Ty::Range { t: item, .. } => {
                        self.range(r, &item.clone(), false)
                    }
                    _ => self.each([r.start(), r.end()]),
                }
                t
            }
            ast::Expr::CastExpr(c) => self.cast(e, c),
            ast::Expr::TupleExpr(t) => {
                let shape = self.shape_of(e);
                if let Ty::Tuple(ts) = &shape {
                    for (f, t) in t.fields().zip(ts) {
                        self.into(&f, t, true);
                    }
                }
                shape
            }
            ast::Expr::ArrayExpr(a) => {
                let shape = self.shape_of(e);
                let item = item_of(&shape).unwrap_or(Ty::Unit);
                match a.kind() {
                    ast::ArrayExprKind::ElementList(es) => {
                        es.for_each(|x| self.into(&x, &item, true))
                    }
                    ast::ArrayExprKind::Repeat {
                        initializer,
                        repeat,
                    } => {
                        initializer.iter().for_each(|x| self.into(x, &item, true));
                        repeat.iter().for_each(|x| self.index(x));
                    }
                }
                shape
            }
            ast::Expr::RecordExpr(r) => self.record(e, r),
            ast::Expr::ClosureExpr(c) => self.closure(e, c),
            ast::Expr::ReturnExpr(r) => {
                if let Some(x) = r.expr() {
                    let (t, boxed) = self.rets.last().cloned().unwrap_or((Ty::Unit, false));
                    self.into(&x, &t, boxed);
                }
                Ty::Never
            }
            ast::Expr::BreakExpr(b) => {
                if let Some(x) = b.expr() {
                    let label = b.lifetime().map(|l| l.text().to_string());
                    let to = self
                        .loops
                        .iter()
                        .rev()
                        .find(|(l, _)| label.is_none() || *l == label)
                        .and_then(|(_, t)| t.clone());
                    let (t, boxed) = to.unwrap_or((Ty::Unit, false));
                    self.into(&x, &t, boxed);
                }
                Ty::Never
            }
            ast::Expr::ContinueExpr(_) => Ty::Never,
            ast::Expr::TryExpr(t) => {
                let Some(i) = t.expr() else { return Ty::Unit };
                match self.expr(&i).strip_refs() {
                    Ty::Option(x) => (**x).clone(),
                    Ty::Result(x, err) => {
                        if let Some((Ty::Result(_, own), _)) = self.rets.last().cloned()
                            && has_slots(err)
                        {
                            self.same(err, &own);
                        }
                        (**x).clone()
                    }
                    t => {
                        self.pin(t);
                        self.shape_of(e)
                    }
                }
            }
            ast::Expr::LetExpr(l) => {
                if let (Some(p), Some(x)) = (l.pat(), l.expr()) {
                    let t = self.expr(&x);
                    self.bind(&p, &t);
                }
                Ty::Bool
            }
            ast::Expr::MacroExpr(m) => match m.macro_call() {
                Some(mc) => self.macro_call(e, &mc),
                None => Ty::Unit,
            },
            _ => {
                for x in e.syntax().children().filter_map(ast::Expr::cast) {
                    self.lose(&x);
                }
                let t = self.shape_of(e);
                self.pin(&t);
                t
            }
        }
    }

    fn each<const N: usize>(&mut self, es: [Option<ast::Expr>; N]) {
        for e in es.into_iter().flatten() {
            self.expr(&e);
        }
    }

    // `if`, `match`, `loop` and blocks: each of their values goes to `to`.
    fn branches(&mut self, e: &ast::Expr, to: &Ty, boxed: bool) {
        match e {
            ast::Expr::IfExpr(i) => {
                self.each([i.condition()]);
                if let Some(b) = i.then_branch() {
                    self.into(&ast::Expr::BlockExpr(b), to, boxed);
                }
                match i.else_branch() {
                    Some(ast::ElseBranch::Block(b)) => {
                        self.into(&ast::Expr::BlockExpr(b), to, boxed)
                    }
                    Some(ast::ElseBranch::IfExpr(i)) => self.into(&ast::Expr::IfExpr(i), to, boxed),
                    None => {}
                }
            }
            ast::Expr::MatchExpr(m) => {
                let t = m.expr().map_or(Ty::Unit, |x| self.expr(&x));
                for arm in m.match_arm_list().into_iter().flat_map(|l| l.arms()) {
                    if let Some(p) = arm.pat() {
                        self.bind(&p, &t);
                    }
                    self.each([arm.guard().and_then(|g| g.condition())]);
                    if let Some(x) = arm.expr() {
                        self.into(&x, to, boxed);
                    }
                }
            }
            ast::Expr::LoopExpr(l) => {
                self.body(l.label(), l.loop_body(), Some((to.clone(), boxed)))
            }
            ast::Expr::BlockExpr(b) => {
                let label = b
                    .label()
                    .and_then(|l| l.lifetime())
                    .map(|l| l.text().to_string());
                if label.is_some() {
                    self.loops.push((label.clone(), Some((to.clone(), boxed))));
                }
                if let Some(list) = b.stmt_list() {
                    list.statements().for_each(|s| self.stmt(&s));
                    if let Some(tail) = list.tail_expr() {
                        self.into(&tail, to, boxed);
                    }
                }
                if label.is_some() {
                    self.loops.pop();
                }
            }
            _ => {}
        }
    }

    fn body(
        &mut self,
        label: Option<ast::Label>,
        body: Option<ast::BlockExpr>,
        value: Option<(Ty, bool)>,
    ) {
        let label = label
            .and_then(|l| l.lifetime())
            .map(|l| l.text().to_string());
        self.loops.push((label, value));
        if let Some(b) = body {
            self.branches(&ast::Expr::BlockExpr(b), &Ty::Unit, false);
        }
        self.loops.pop();
    }

    fn stmt(&mut self, s: &ast::Stmt) {
        match s {
            ast::Stmt::ExprStmt(x) => self.each([x.expr()]),
            ast::Stmt::LetStmt(l) => self.let_stmt(l),
            // `file` visits items by itself.
            ast::Stmt::Item(ast::Item::MacroCall(mc)) => {
                self.expansion(mc);
            }
            ast::Stmt::Item(_) => {}
        }
    }

    fn let_stmt(&mut self, l: &ast::LetStmt) {
        let Some(p) = l.pat() else { return };
        if let Some(b) = l.let_else().and_then(|e| e.block_expr()) {
            self.branches(&ast::Expr::BlockExpr(b), &Ty::Never, false);
        }
        let own = match &p {
            ast::Pat::IdentPat(ip) if ip.pat().is_none() && ip.ref_token().is_none() => {
                self.sema.to_def(ip)
            }
            _ => None,
        };
        let (Some(own), init) = (own, l.initializer()) else {
            match (&p, l.initializer()) {
                (ast::Pat::TuplePat(tp), Some(ast::Expr::TupleExpr(te)))
                    if l.ty().is_none() && tp.fields().count() == te.fields().count() =>
                {
                    self.let_pairs(tp, te)
                }
                (_, Some(init)) => {
                    let t = self.expr(&init);
                    self.bind(&p, &t);
                }
                _ => {}
            }
            return;
        };
        let t = self.local(own);
        self.note_pat(&p, &t);
        self.note_type(l.ty(), &t);
        if let Some(init) = init {
            let wraps = matches!(self.raw(&init).strip_refs(), Ty::Int(Int::U64));
            if !own.is_mut(self.db)
                && !(wraps && subtracts(&init))
                && let Some(v) = self.most(&init)
            {
                self.known.insert(own, v);
            }
            self.into(&init, &t, false);
            if !own.is_mut(self.db)
                && let Some(Ty::Slot(s)) = self.nodes.get(init.syntax())
                && self.slots.has(*s, solve::LENGTH)
            {
                self.mark(&t, solve::LENGTH);
            }
        }
    }

    // `let (a, b) = (0, 1);` is two variables.
    fn let_pairs(&mut self, tp: &ast::TuplePat, te: ast::TupleExpr) {
        let whole = self.shape_of(&ast::Expr::TupleExpr(te.clone()));
        let Ty::Tuple(ts) = &whole else { return };
        // A `&mut a` later on keeps the pair one Java value, whose parts are boxed.
        let body = tp.syntax().ancestors().find_map(ast::Fn::cast);
        let body = body.map_or(String::new(), |f| f.syntax().text().to_string());
        for (i, (p, x)) in tp.fields().zip(te.fields()).enumerate() {
            let own = match &p {
                ast::Pat::IdentPat(ip) if ip.pat().is_none() => self.sema.to_def(ip),
                _ => None,
            };
            match own {
                Some(l) => {
                    let t = self.local(l);
                    self.note_pat(&p, &t);
                    let borrowed = body.contains(&format!("&mut {}", l.name(self.db).as_str()));
                    self.into(&x, &t, borrowed);
                    self.same(&ts[i], &t);
                }
                None => {
                    let t = self.expr(&x);
                    self.bind(&p, &t);
                    self.same(&ts[i], &t);
                }
            }
        }
        self.nodes.insert(te.syntax().clone(), whole.clone());
        self.nodes.insert(tp.syntax().clone(), whole);
    }

    fn for_loop(&mut self, f: &ast::ForExpr) {
        let (Some(p), Some(it)) = (f.pat(), f.iterable()) else {
            return;
        };
        match counted(&it) {
            Some((r, back, chain))
                if matches!(p, ast::Pat::IdentPat(_) | ast::Pat::WildcardPat(_)) =>
            {
                let own = match &p {
                    ast::Pat::IdentPat(ip) => self.sema.to_def(ip),
                    _ => None,
                };
                let t = match own {
                    Some(l) => self.local(l),
                    None => self.shape(&match self.raw(&ast::Expr::RangeExpr(r.clone())) {
                        Ty::Iter(t) | Ty::Range { t, .. } => *t,
                        t => t,
                    }),
                };
                self.note_pat(&p, &t);
                let last = r.end().and_then(|e| self.most(&e));
                if last.is_none_or(|v| v < LARGE) {
                    self.mark(&t, solve::LENGTH);
                }
                self.range(&r, &t, !back);
                if let (Some(l), Some(v)) = (own, last) {
                    self.known.insert(l, v);
                }
                let whole = Ty::Iter(Box::new(t));
                self.nodes.insert(r.syntax().clone(), whole.clone());
                for m in chain {
                    for a in m.arg_list().into_iter().flat_map(|l| l.args()) {
                        self.index(&a);
                    }
                    self.nodes.insert(m.syntax().clone(), whole.clone());
                }
            }
            _ => {
                let t = self.expr(&it);
                let item = self.item_type(&it, &t);
                match item {
                    Some(item) => self.bind(&p, &item),
                    None => {
                        self.pin(&t);
                        self.lose_pat(&p);
                    }
                }
            }
        }
        self.body(f.label(), f.loop_body(), None);
    }

    // `counted`: a loop that only compares with its end, so the variable can be narrower.
    fn range(&mut self, r: &ast::RangeExpr, item: &Ty, counted: bool) {
        if let Some(s) = r.start() {
            self.into(&s, item, false);
        }
        let Some(end) = r.end() else { return };
        let t = self.expr(&end);
        match (t.strip_refs(), item.strip_refs()) {
            (Ty::Slot(a), Ty::Slot(b)) => {
                self.slots.mark(*a, solve::LOOSE);
                if counted {
                    self.link(*a, *b, Link::Bound);
                } else {
                    self.flow(&end, &t, item, false);
                }
            }
            _ => self.same(&t, item),
        }
    }

    // What iterating a value of type `t` gives; `e` is that value.
    pub fn item_type(&mut self, e: &ast::Expr, t: &Ty) -> Option<Ty> {
        let t = t.strip_refs();
        if let Some(i) = item_of(t) {
            return Some(i);
        }
        let Ty::Adt { name, args, .. } = t else {
            return None;
        };
        if name == "Receiver" {
            return args.first().cloned();
        }
        let rust = self.sema.type_of_expr(e)?.original.strip_references();
        for i in Impl::all_for_type(self.db, rust) {
            let Some(tr) = i.trait_(self.db) else {
                continue;
            };
            let want = match tr.name(self.db).as_str() {
                "Iterator" => "next",
                "IntoIterator" => "into_iter",
                _ => continue,
            };
            let f = i.items(self.db).into_iter().find_map(|x| match x {
                AssocItem::Function(f) if f.name(self.db).as_str() == want => Some(f),
                _ => None,
            })?;
            let ret = self.sig(f).ret;
            return (!has_params(&ret)).then(|| item_of(&ret)).flatten();
        }
        None
    }

    fn path(&mut self, e: &ast::Expr, p: &ast::PathExpr) -> Ty {
        match p.path().and_then(|p| self.sema.resolve_path(&p)) {
            Some(PathResolution::Local(l)) => self.local(l),
            Some(PathResolution::Def(def @ (ModuleDef::Const(_) | ModuleDef::Static(_)))) => {
                match def.module(self.db) {
                    Some(m) if is_local(self.db, m) => self.item(def),
                    _ => {
                        let t = self.shape_of(e);
                        let text = e.syntax().text().to_string();
                        if text.ends_with("usize::MAX") {
                            self.mark(&t, solve::MAXED);
                        } else if text.ends_with("isize::MAX") || text.ends_with("isize::MIN") {
                            self.mark(&t, solve::EDGE);
                        }
                        t
                    }
                }
            }
            Some(PathResolution::Def(ModuleDef::Function(f))) => {
                let shape = self.shape_of(e);
                if !is_local(self.db, f.module(self.db)) {
                    // `usize::max`, `usize::wrapping_add`: numbers of one kind.
                    let kinds: Vec<Ty> = match &shape {
                        Ty::Fn { params, ret } => params.iter().chain([&**ret]).cloned().collect(),
                        _ => Vec::new(),
                    };
                    if kinds.iter().all(|k| matches!(k.strip_refs(), Ty::Slot(_))) {
                        for k in kinds.iter().skip(1) {
                            self.same(&kinds[0], k);
                        }
                    } else {
                        self.pin(&shape);
                    }
                    return shape;
                }
                let sig = self.sig(f);
                let own = Ty::Fn {
                    params: sig.params,
                    ret: Box::new(sig.ret),
                };
                self.same(&own, &shape);
                shape
            }
            def => {
                let shape = self.shape_of(e);
                let Ty::Fn { params, ret } = &shape else {
                    return shape;
                };
                match (self.variant_of(def), &**ret, &params[..]) {
                    (Some(v), ret, _) => {
                        let ts = self.field_types(v, ret);
                        self.all_same(&ts, params);
                    }
                    (None, Ty::Option(x), [p]) => self.same(x, p),
                    (None, Ty::Result(x, y), [p]) => {
                        let text = e.syntax().text().to_string();
                        self.same(if text.ends_with("Err") { y } else { x }, p)
                    }
                    _ => self.pin(&shape),
                }
                shape
            }
        }
    }

    fn field_expr(&mut self, e: &ast::Expr, f: &ast::FieldExpr) -> Ty {
        let Some(base) = f.expr() else {
            return Ty::Unit;
        };
        let t = self.expr(&base);
        if let Some(def) = self.sema.resolve_field(f).and_then(|f| f.left()) {
            let adt = def.parent_def(self.db).adt(self.db);
            // `r.start`
            if let Ty::Range { t, .. } = t.strip_refs() {
                return (**t).clone();
            }
            if !is_local(self.db, adt.module(self.db)) {
                // `Reverse(x).0`, `Wrapping(x).0`: Java has only the number.
                return t;
            }
            let args = self.adt_args(adt, &t);
            return self.field(def).map_params(&|p| args.get(p).cloned());
        }
        let at = f.name_ref().and_then(|n| n.text().parse::<usize>().ok());
        match (t.strip_refs(), at) {
            (Ty::Tuple(ts), Some(i)) if i < ts.len() => ts[i].clone(),
            (t, _) => {
                self.pin(t);
                let t = self.shape_of(e);
                self.pin(&t);
                t
            }
        }
    }

    fn index_expr(&mut self, e: &ast::Expr, i: &ast::IndexExpr) -> Ty {
        let (Some(base), Some(at)) = (i.base(), i.index()) else {
            return Ty::Unit;
        };
        if let Some(f) = self.sema.resolve_index_expr(i)
            && is_local(self.db, f.module(self.db))
        {
            return self.call_own(e, f, &[base, at]).strip_refs().clone();
        }
        let t = self.expr(&base);
        match t.strip_refs() {
            Ty::Map { k, v, .. } => {
                self.into(&at, k, true);
                (**v).clone()
            }
            Ty::Vec(x) | Ty::Deque(x) => {
                self.index_or_range(&at);
                if matches!(strip(&at), ast::Expr::RangeExpr(_))
                    || matches!(self.raw(&at).strip_refs(), Ty::Iter(_) | Ty::Range { .. })
                {
                    t.strip_refs().clone()
                } else {
                    (**x).clone()
                }
            }
            Ty::Str => {
                self.index_or_range(&at);
                Ty::Str
            }
            t => {
                self.pin(t);
                self.lose(&at);
                self.shape_of(e)
            }
        }
    }

    fn cast(&mut self, e: &ast::Expr, c: &ast::CastExpr) -> Ty {
        let Some(inner) = c.expr() else {
            return Ty::Unit;
        };
        let from = self.expr(&inner);
        let to = self.shape_of(e);
        match (from.strip_refs(), &to) {
            (Ty::Slot(a), Ty::Slot(b)) => {
                self.link(*a, *b, Link::Keep);
                let signed =
                    |w: &Self, e: &ast::Expr| matches!(w.raw(e).strip_refs(), Ty::Int(Int::Isize));
                if signed(self, &inner) && !signed(self, e) && self.maybe_negative(&inner, 3) {
                    self.slots.mark(*b, solve::BITS);
                }
            }
            // The low bits of a product are the same either way.
            (Ty::Slot(a), Ty::Int(i)) if !i.is_long() && only_low_bits(&inner) => {
                self.slots.mark(*a, solve::LOOSE)
            }
            (Ty::Int(i), Ty::Slot(b)) if !i.is_unsigned() && self.maybe_negative(&inner, 3) => {
                let long = if i.is_long() {
                    solve::PARSED | solve::SOURCE
                } else {
                    0
                };
                self.slots.mark(*b, solve::BITS | long);
                if i.is_long() {
                    self.slots.elastic.insert(*b);
                }
            }
            (from, Ty::Slot(b)) if self.is_elastic(e) => {
                // Java has a `long` already: only an index needs the cast.
                let large = self.most(&inner).is_none_or(|v| v >= LARGE)
                    || matches!(from, Ty::Int(i) if i.is_long()) && subtracts(&inner);
                let long = !matches!(from, Ty::Slot(_)) && large;
                let mut marks = if long { solve::SOURCE } else { 0 };
                // Past `i64::MAX`: a hash, or a negative `i128`.
                if long && (matches!(from, Ty::Big(_)) || self.fills_u64(from, &inner)) {
                    marks |= solve::BITS;
                }
                self.slots.mark(*b, solve::PARSED | marks);
                self.slots.elastic.insert(*b);
            }
            _ => {}
        }
        to
    }

    fn record(&mut self, e: &ast::Expr, r: &ast::RecordExpr) -> Ty {
        let shape = self.shape_of(e);
        let list = r.record_expr_field_list();
        for f in list.iter().flat_map(|l| l.fields()) {
            let Some(value) = f.expr() else { continue };
            let Some((def, _, _)) = self.sema.resolve_record_field(&f) else {
                self.lose(&value);
                continue;
            };
            let args = self.adt_args(def.parent_def(self.db).adt(self.db), &shape);
            let own = self.field(def);
            let boxed = matches!(own.strip_refs(), Ty::Param(_));
            self.into(&value, &own.map_params(&|p| args.get(p).cloned()), boxed);
        }
        if let Some(rest) = list.and_then(|l| l.spread()) {
            let t = self.expr(&rest);
            self.same(&t, &shape);
        }
        shape
    }

    fn closure(&mut self, e: &ast::Expr, c: &ast::ClosureExpr) -> Ty {
        let shape = self.shape_of(e);
        let Ty::Fn { params, ret } = &shape else {
            return shape;
        };
        for (p, t) in c
            .param_list()
            .into_iter()
            .flat_map(|l| l.params())
            .zip(params)
        {
            if let Some(pat) = p.pat() {
                self.bind(&pat, t);
            }
            self.note_type(p.ty(), t);
        }
        if let Some(body) = c.body() {
            self.rets.push(((**ret).clone(), true));
            let loops = std::mem::take(&mut self.loops);
            self.into(&body, ret, true);
            self.loops = loops;
            self.rets.pop();
        }
        shape
    }

    // --- operators -----------------------------------------------------------------------------

    fn binary(&mut self, e: &ast::Expr, b: &ast::BinExpr) -> Ty {
        let (Some(l), Some(r), Some(op)) = (b.lhs(), b.rhs(), b.op_kind()) else {
            return Ty::Unit;
        };
        match op {
            ast::BinaryOp::LogicOp(_) => {
                self.each([Some(l), Some(r)]);
                Ty::Bool
            }
            ast::BinaryOp::CmpOp(_) => {
                let (lt, rt) = (self.expr(&l), self.expr(&r));
                self.compared(&l, &lt, &r, &rt);
                if let (Ty::Slot(a), Ty::Slot(b)) = (lt.strip_refs(), rt.strip_refs()) {
                    if self.is_constant(&r) {
                        self.slots.named.push((*a, *b));
                    }
                    if self.is_constant(&l) {
                        self.slots.named.push((*b, *a));
                    }
                }
                Ty::Bool
            }
            ast::BinaryOp::Assignment { op } => {
                self.assign(&l, &r, op);
                Ty::Unit
            }
            ast::BinaryOp::ArithOp(op) => {
                let (lt, rt) = (self.expr(&l), self.expr(&r));
                let shape = self.shape_of(e);
                match (lt.strip_refs(), &shape) {
                    (Ty::Slot(a), Ty::Slot(o)) => {
                        let c = match rt.strip_refs() {
                            Ty::Slot(c) => Some(*c),
                            _ => None,
                        };
                        self.arith(e, op, (&l, *a), (&r, c), *o);
                    }
                    (Ty::Set { .. }, Ty::Set { .. }) => {
                        self.same(&lt, &rt);
                        self.same(&lt, &shape);
                    }
                    _ if let Some(f) = self.own_operator(b) => return self.call_own(e, f, &[l, r]),
                    _ => {
                        if let Ty::Slot(_) = lt.strip_refs() {
                            let to = Ty::Slot(self.slots.add(solve::INT));
                            self.flow(&l, &lt, &to, false);
                        }
                        if let Ty::Slot(_) = rt.strip_refs() {
                            let to = Ty::Slot(self.slots.add(solve::INT));
                            self.flow(&r, &rt, &to, false);
                        }
                        self.pin(&shape);
                    }
                }
                shape
            }
        }
    }

    fn is_constant(&self, e: &ast::Expr) -> bool {
        let ast::Expr::PathExpr(p) = strip(e) else {
            return false;
        };
        let def = p.path().and_then(|p| self.sema.resolve_path(&p));
        matches!(def, Some(PathResolution::Def(ModuleDef::Const(_))))
    }

    fn own_operator(&self, b: &ast::BinExpr) -> Option<Function> {
        let f = self.sema.resolve_bin_expr(b)?;
        is_local(self.db, f.module(self.db)).then_some(f)
    }

    pub fn compared(&mut self, l: &ast::Expr, lt: &Ty, r: &ast::Expr, rt: &Ty) {
        match (lt.strip_refs(), rt.strip_refs()) {
            (Ty::Slot(a), Ty::Slot(b)) => {
                // `d == usize::MAX`: the same maximum as `d` starts with.
                let fixed = |w: &Self, e: &ast::Expr| {
                    matches!(strip(e), ast::Expr::PathExpr(_)) && w.is_elastic(e)
                };
                if fixed(self, l) || fixed(self, r) {
                    self.slots.union(*a, *b);
                }
                self.slots.pairs.extend([(*a, *b), (*b, *a)]);
                // `cells.len() == rows * cols`: a length as well.
                for (one, other) in [(*a, *b), (*b, *a)] {
                    // `(x as usize) < v.len()` compares the `long` as it is.
                    let cast = if other == *a { l } else { r };
                    let cast =
                        matches!(strip(cast), ast::Expr::CastExpr(_)) && self.is_elastic(cast);
                    if self.slots.has(one, solve::LENGTH) && !self.slots.has(other, PLACES) && !cast
                    {
                        self.slots.mark(other, solve::LOOSE);
                    }
                }
            }
            (a, b) => self.same(a, b),
        }
    }

    fn arith(
        &mut self,
        e: &ast::Expr,
        op: ast::ArithOp,
        (l, a): (&ast::Expr, u32),
        (r, c): (&ast::Expr, Option<u32>),
        o: u32,
    ) {
        use ast::ArithOp::*;
        let small = self.most(e).is_some_and(|v| v < LARGE);
        let fixed = |w: &Self, x: &ast::Expr| w.most(x).is_some_and(|v| v < LARGE);
        // `hash as usize % n`: the hash has all 64 bits.
        if matches!(op, Div | Rem)
            && let ast::Expr::CastExpr(c) = strip(l)
            && let Some(from) = c.expr()
            && matches!(self.raw(&from).strip_refs(), Ty::Int(Int::U64))
        {
            self.slots.mark(a, solve::BITS);
        }
        // `h >> 40`: an `int` would be shifted by 8.
        if matches!(op, Shl | Shr) && self.most(r).is_some_and(|v| v >= 32) {
            self.slots.mark(a, solve::LONG);
        }
        let mut operands = vec![a];
        let link = |w: &mut Self, s: Option<u32>, link: Link| {
            if let Some(s) = s {
                w.link(s, o, link);
            }
        };
        match op {
            Add | Sub | Mul | BitOr | BitXor => {
                link(self, Some(a), Link::Keep);
                link(self, c, Link::Keep);
                operands.extend(c);
            }
            Div => {
                let half = if fixed(self, r) {
                    Link::Half
                } else {
                    Link::Part
                };
                link(self, Some(a), half);
                link(self, c, Link::Within);
            }
            Rem | BitAnd => {
                link(self, Some(a), Link::Within);
                link(self, c, Link::Within);
                operands.extend(c);
                if op == BitAnd {
                    self.slots.masks.extend(c.map(|c| (a, c, o)));
                    self.slots.mark(a, solve::LOOSE);
                    c.iter().for_each(|c| self.slots.mark(*c, solve::LOOSE));
                }
            }
            Shl => link(self, Some(a), Link::Keep),
            Shr => {
                let half = if fixed(self, r) {
                    Link::Half
                } else {
                    Link::Part
                };
                link(self, Some(a), half);
            }
        }
        // `len * 2 + 1` is still a length.
        let length = |w: &Self, x: &ast::Expr, s: Option<u32>| {
            fixed(w, x) || s.is_some_and(|s| w.slots.has(s, solve::LENGTH))
        };
        let both = length(self, l, Some(a)) && length(self, r, c);
        let few = |w: &Self, x: &ast::Expr| w.most(x).is_some_and(|v| v <= 16);
        let length = both
            && match op {
                Mul => few(self, l) || few(self, r),
                Shl => false,
                _ => true,
            };
        if length && self.most(e).is_none() {
            self.slots.mark(o, solve::LENGTH);
        }
        let past = self.most(e).is_some_and(|v| v > i32::MAX as u128);
        if past {
            self.slots.mark(o, solve::LONG);
        }
        self.slots.ops.push(Op {
            node: e.syntax().clone(),
            result: o,
            operands,
            product: matches!(op, Mul | Shl) && !small && !length || op == Add && past,
            sum: op == Add && !small && !fixed(self, l) && !fixed(self, r),
            within: matches!(op, Rem | BitAnd),
            timid: op == Mul && length,
        });
    }

    fn assign(&mut self, l: &ast::Expr, r: &ast::Expr, op: Option<ast::ArithOp>) {
        use ast::ArithOp::*;
        // `(a, b) = (b, a + b);`
        if let (None, ast::Expr::TupleExpr(ls), ast::Expr::TupleExpr(rs)) = (op, l, r)
            && ls.fields().count() == rs.fields().count()
        {
            let mut ts = Vec::new();
            for (l, r) in ls.fields().zip(rs.fields()) {
                let t = self.expr(&l);
                self.into(&r, &t, false);
                ts.push(t);
            }
            let whole = Ty::Tuple(ts);
            self.nodes.insert(ls.syntax().clone(), whole.clone());
            self.nodes.insert(rs.syntax().clone(), whole);
            return;
        }
        let t = if matches!(l, ast::Expr::UnderscoreExpr(_)) {
            self.shape_of(r)
        } else {
            self.expr(l)
        };
        // An element is set through a method of its collection.
        let plain = match l {
            ast::Expr::PathExpr(_) => true,
            ast::Expr::FieldExpr(_) => !matches!(self.raw(l).strip_refs(), Ty::Param(_)),
            _ => false,
        };
        let Some(op) = op else {
            // `best = x`: it started as `usize::MAX` for "none yet".
            let fresh = !r
                .syntax()
                .text()
                .to_string()
                .contains(&l.syntax().text().to_string());
            if fresh && !self.is_constant(r) {
                self.mark(&t, solve::MARKER);
            }
            return self.into(r, &t, !plain);
        };
        let Ty::Slot(s) = t.strip_refs() else {
            // `money += n` calls the program's own operator.
            let whole = l.syntax().parent().and_then(ast::BinExpr::cast);
            if let Some((f, e)) = whole.and_then(|b| Some((self.own_operator(&b)?, b))) {
                self.call_own(&ast::Expr::BinExpr(e), f, &[l.clone(), r.clone()]);
                return;
            }
            return match t.strip_refs() {
                Ty::Adt { .. } => self.lose(r),
                _ => {
                    self.expr(r);
                }
            };
        };
        let grows = match op {
            Add => self.most(r).is_none_or(|v| v >= LARGE),
            Mul | Shl => true,
            _ => false,
        };
        if grows {
            self.slots.mark(*s, solve::GROWS);
        }
        if matches!(op, Shl | Shr) {
            if self.most(r).is_some_and(|v| v >= 32) {
                self.slots.mark(*s, solve::LONG);
            }
            self.expr(r);
        } else {
            // `*map.entry(k).or_insert(0) += n` is `map.merge(k, n, Long::sum)`.
            self.into(r, &t, l.syntax().text().to_string().contains(".or_"));
            if grows && let Some(Ty::Slot(r)) = self.nodes.get(r.syntax()) {
                self.slots.summed.push(*r);
            }
        }
    }

    // --- calls ---------------------------------------------------------------------------------

    fn call(&mut self, e: &ast::Expr, c: &ast::CallExpr) -> Ty {
        let args: Vec<ast::Expr> = c.arg_list().map(|a| a.args().collect()).unwrap_or_default();
        let Some(callee) = c.expr() else {
            return Ty::Unit;
        };
        let def = match &callee {
            ast::Expr::PathExpr(p) => p.path().and_then(|p| self.sema.resolve_path(&p)),
            _ => None,
        };
        if let Some(PathResolution::Def(ModuleDef::Function(f))) = def {
            return if is_local(self.db, f.module(self.db)) {
                self.call_own(e, f, &args)
            } else {
                self.std_call(e, f, &args)
            };
        }
        let variant = self.variant_of(def);
        let ctor = matches!(
            def,
            Some(
                PathResolution::Def(ModuleDef::EnumVariant(_) | ModuleDef::Adt(_))
                    | PathResolution::SelfType(_)
            )
        );
        if ctor || variant.is_some() {
            let shape = self.shape_of(e);
            let Some(v) = variant else {
                let text = callee.syntax().text().to_string();
                let inner = match (&shape, text.rsplit("::").next().unwrap_or_default()) {
                    (Ty::Option(x), _) => (**x).clone(),
                    (Ty::Result(_, x), "Err") => (**x).clone(),
                    (Ty::Result(x, _), _) => (**x).clone(),
                    (t, _) => t.clone(),
                };
                args.iter().for_each(|a| self.into(a, &inner, true));
                return shape;
            };
            let given = self.adt_args(v.adt(self.db), &shape);
            for (f, a) in v.fields(self.db).into_iter().zip(&args) {
                let own = self.field(f);
                let boxed = matches!(own.strip_refs(), Ty::Param(_));
                self.into(a, &own.map_params(&|p| given.get(p).cloned()), boxed);
            }
            return shape;
        }
        // A closure: its Java interface takes and gives boxed numbers.
        match self.expr(&callee).strip_refs() {
            Ty::Fn { params, ret } if params.len() == args.len() => {
                for (a, p) in args.iter().zip(params) {
                    self.into(a, p, true);
                }
                (**ret).clone()
            }
            _ => {
                args.iter().for_each(|a| self.lose(a));
                let t = self.shape_of(e);
                self.pin(&t);
                t
            }
        }
    }

    // `args` starts with the receiver of a method.
    pub fn call_own(&mut self, e: &ast::Expr, f: Function, args: &[ast::Expr]) -> Ty {
        let sig = self.sig(f);
        let mut given = HashMap::new();
        for (a, p) in args.iter().zip(&sig.params) {
            if has_params(p) {
                let t = self.expr(a);
                self.fit(Some(a), &t, p, &mut given);
            } else {
                self.into(a, p, false);
            }
        }
        // `Stack::new()`: what is pushed later says what `T` is.
        if self.makes_self(f) {
            let out = self.shape_of(e);
            self.fit(None, &out, &sig.ret, &mut given);
        } else if has_params(&sig.ret) && !self.assoc_names.is_empty() {
            let out = self.shape_of(e);
            let mut open = given.clone();
            self.fit(None, &out, &sig.ret, &mut open);
            for (name, t) in open {
                if self.assoc(&name, &t).is_some() {
                    given.entry(name).or_insert(t);
                }
            }
        }
        sig.ret.map_params(&|p| given.get(p).cloned())
    }

    // Whether `f` only names type parameters of the type it belongs to.
    fn makes_self(&self, f: Function) -> bool {
        use ra_ap_hir::{AsAssocItem, GenericDef};
        let ret = self.convert(&f.ret_type(self.db));
        let method = matches!(
            f.as_assoc_item(self.db).map(|a| a.container(self.db)),
            Some(AssocItemContainer::Impl(_))
        );
        let own = GenericDef::Function(f)
            .type_or_const_params(self.db)
            .into_iter()
            .any(|p| p.as_type_param(self.db).is_some());
        method && !own && has_params(&ret) && matches!(ret, Ty::Adt { .. })
    }

    // Matches an argument's type with a generic parameter's, recording what `T` stands for.
    fn fit(&mut self, e: Option<&ast::Expr>, t: &Ty, p: &Ty, given: &mut HashMap<String, Ty>) {
        match (p.strip_refs(), t.strip_refs()) {
            (Ty::Param(n), t) => {
                let to = match given.get(n) {
                    Some(to) => to.clone(),
                    None => {
                        let to = match (self.assoc(n, t), t) {
                            (Some(own), _) => own,
                            (None, Ty::Slot(_)) => Ty::Slot(self.slots.add(solve::BOXED)),
                            (None, t) => t.clone(),
                        };
                        given.insert(n.clone(), to.clone());
                        to
                    }
                };
                match e {
                    Some(e) => self.flow(e, t, &to, true),
                    None => self.same(t, &to),
                }
            }
            (Ty::Vec(p), Ty::Vec(t))
            | (Ty::Set { t: p, .. }, Ty::Set { t, .. })
            | (Ty::Deque(p), Ty::Deque(t))
            | (Ty::Heap(p), Ty::Heap(t))
            | (Ty::Option(p), Ty::Option(t))
            | (Ty::Range { t: p, .. }, Ty::Range { t, .. })
            | (Ty::Iter(p), Ty::Iter(t)) => self.fit(None, t, p, given),
            (Ty::Iter(p), t) if let Some(item) = item_of(t) => self.fit(None, &item, p, given),
            (Ty::Map { k: a, v: b, .. }, Ty::Map { k: c, v: d, .. })
            | (Ty::Result(a, b), Ty::Result(c, d)) => {
                self.fit(None, c, a, given);
                self.fit(None, d, b, given);
            }
            (Ty::Tuple(ps), Ty::Tuple(ts))
            | (Ty::Adt { args: ps, .. }, Ty::Adt { args: ts, .. })
                if ps.len() == ts.len() =>
            {
                for (p, t) in ps.iter().zip(ts) {
                    self.fit(None, t, p, given);
                }
            }
            (Ty::Fn { params: ps, ret: p }, Ty::Fn { params: ts, ret: t })
                if ps.len() == ts.len() =>
            {
                for (p, t) in ps.iter().zip(ts) {
                    self.fit(None, t, p, given);
                }
                self.fit(None, t, p, given);
            }
            (p, t) => self.same(p, t),
        }
    }

    fn method(&mut self, e: &ast::Expr, m: &ast::MethodCallExpr) -> Ty {
        let Some(recv) = m.receiver() else {
            return Ty::Unit;
        };
        let args: Vec<ast::Expr> = m.arg_list().map(|a| a.args().collect()).unwrap_or_default();
        let f = self.sema.resolve_method_call(m);
        if let Some(f) = f
            && is_local(self.db, f.module(self.db))
        {
            let all: Vec<ast::Expr> = std::iter::once(recv).chain(args).collect();
            return self.call_own(e, f, &all);
        }
        let name = m
            .name_ref()
            .map(|n| n.text().to_string())
            .unwrap_or_default();
        self.std_method(e, &name, &recv, &args, f)
    }

    // --- macros --------------------------------------------------------------------------------

    fn macro_call(&mut self, e: &ast::Expr, mc: &ast::MacroCall) -> Ty {
        let name = macro_name(mc);
        let never = ["panic", "todo", "unimplemented", "unreachable"];
        if FORMATS.contains(&name.as_str()) {
            if name.starts_with("write")
                && let Some(m) = self.expanded::<ast::MethodCallExpr>(mc)
            {
                self.each([m.receiver()]);
            }
            self.format_args(mc);
            return match name.as_str() {
                n if never.contains(&n) => Ty::Never,
                _ => self.shape_of(e),
            };
        }
        match name.as_str() {
            "assert" => {
                if let Some(ast::Expr::PrefixExpr(not)) =
                    self.expanded::<ast::IfExpr>(mc).and_then(|i| i.condition())
                {
                    self.each([not.expr()]);
                }
                self.format_args(mc);
                Ty::Unit
            }
            "assert_eq" | "assert_ne" => {
                if let Some(ast::Expr::TupleExpr(t)) =
                    self.expanded::<ast::MatchExpr>(mc).and_then(|m| m.expr())
                    && let [ast::Expr::RefExpr(l), ast::Expr::RefExpr(r)] =
                        &t.fields().collect::<Vec<_>>()[..]
                    && let (Some(l), Some(r)) = (l.expr(), r.expr())
                {
                    let (lt, rt) = (self.expr(&l), self.expr(&r));
                    self.compared(&l, &lt, &r, &rt);
                }
                self.format_args(mc);
                Ty::Unit
            }
            // These never run in the Java program.
            "debug_assert" | "debug_assert_eq" | "debug_assert_ne" => Ty::Unit,
            "vec" => {
                let shape = self.shape_of(e);
                let item = item_of(&shape).unwrap_or(Ty::Unit);
                let repeat = self
                    .expanded_all::<ast::CallExpr>(mc)
                    .into_iter()
                    .find(|c| {
                        c.expr()
                            .is_some_and(|f| f.syntax().text().to_string().contains("from_elem"))
                    });
                if let Some(c) = repeat {
                    let args: Vec<_> = c.arg_list().map(|a| a.args().collect()).unwrap_or_default();
                    if let [x, n] = &args[..] {
                        self.into(x, &item, true);
                        self.index(n);
                    }
                } else if let Some(a) = self.expanded::<ast::ArrayExpr>(mc) {
                    let t = self.expr(&ast::Expr::ArrayExpr(a));
                    self.same(&t, &shape);
                }
                shape
            }
            "matches" => {
                if let Some(m) = self.expanded::<ast::MatchExpr>(mc)
                    && let Some(x) = m.expr()
                {
                    let t = self.expr(&x);
                    if let Some(arm) = m.match_arm_list().and_then(|l| l.arms().next()) {
                        if let Some(p) = arm.pat() {
                            self.bind(&p, &t);
                        }
                        self.each([arm.guard().and_then(|g| g.condition())]);
                    }
                }
                Ty::Bool
            }
            "dbg" => {
                let shape = self.shape_of(e);
                match self.expanded::<ast::MatchExpr>(mc).and_then(|m| m.expr()) {
                    Some(x) => {
                        let t = self.expr(&x);
                        self.same(&t, &shape);
                    }
                    None => self.pin(&shape),
                }
                shape
            }
            _ => match self.expansion(mc) {
                Some(t) => t,
                None => {
                    let t = self.shape_of(e);
                    self.pin(&t);
                    t
                }
            },
        }
    }

    // A macro of the program's own: whatever it expands to.
    fn expansion(&mut self, mc: &ast::MacroCall) -> Option<Ty> {
        let node = self.sema.expand_macro_call(mc)?.value;
        if let Some(e) = ast::Expr::cast(node.clone()) {
            return Some(self.expr(&e));
        }
        let stmts = ast::MacroStmts::cast(node)?;
        stmts.statements().for_each(|s| self.stmt(&s));
        Some(match stmts.expr() {
            Some(e) => self.expr(&e),
            None => Ty::Unit,
        })
    }

    fn expanded_all<N: AstNode>(&self, mc: &ast::MacroCall) -> Vec<N> {
        match self.sema.expand_macro_call(mc) {
            Some(exp) => exp.value.descendants().filter_map(N::cast).collect(),
            None => Vec::new(),
        }
    }

    fn expanded<N: AstNode>(&self, mc: &ast::MacroCall) -> Option<N> {
        self.expanded_all(mc).into_iter().next()
    }

    fn format_args(&mut self, mc: &ast::MacroCall) {
        let Some(fa) = crate::lower::fmt::find_format_args(self.sema, mc) else {
            return;
        };
        let (counts, captured, values) = crate::lower::fmt::counts_of(&fa);
        // Messages of a panic go to stderr.
        let shown = matches!(
            macro_name(mc).as_str(),
            "print" | "println" | "format" | "write" | "writeln" | "format_args"
        );
        for (i, a) in fa.args().enumerate() {
            match a.expr() {
                Some(e) if counts.contains(&i) => self.index(&e),
                Some(e) => {
                    let t = self.expr(&e);
                    if shown && let Some(rust) = self.sema.type_of_expr(&e) {
                        self.printed(&t, &rust.original, &mut Vec::new());
                    }
                }
                None => {}
            }
        }
        let mut found = HashMap::new();
        if !(captured.is_empty() && values.is_empty())
            && let Some(scope) = self.sema.scope(fa.syntax())
        {
            scope.process_all_names(&mut |name, def| {
                if let ScopeDef::Local(l) = def
                    && captured.iter().chain(&values).any(|c| *c == name.as_str())
                {
                    found.entry(name.as_str().to_string()).or_insert(l);
                }
            });
        }
        for (name, l) in found {
            let t = self.local(l);
            if captured.contains(&name) {
                self.mark(&t, solve::INDEX);
            }
            if shown && values.contains(&name) {
                self.printed(&t, &l.ty(self.db), &mut Vec::new());
            }
        }
    }

    // --- the result ----------------------------------------------------------------------------

    fn finish(mut self) -> Wide<'db> {
        let slots = std::mem::take(&mut self.slots);
        let s = slots.solve();
        let width = |slot: u32| match (s.is_long(slot), s.is_bits(slot)) {
            (false, _) if s.is_wrapped(slot) => Width::Wrapped,
            (false, _) => Width::Int,
            (true, false) => Width::Long,
            (true, true) => Width::Bits,
        };
        let widths = |t: &Ty| -> Option<Widths> {
            let ws: Widths = slots_of(t).into_iter().map(width).collect();
            ws.iter().any(|w| *w != Width::Int).then_some(ws)
        };
        fn keep<K: std::hash::Hash + Eq>(
            from: HashMap<K, Ty>,
            widths: impl Fn(&Ty) -> Option<Widths>,
        ) -> HashMap<K, Widths> {
            from.into_iter()
                .filter_map(|(k, t)| Some((k, widths(&t)?)))
                .collect()
        }
        let mut params = HashMap::new();
        let mut rets = HashMap::new();
        for (f, sig) in &self.sigs {
            for (i, p) in sig.params.iter().enumerate() {
                if let Some(w) = widths(p) {
                    params.insert((*f, i), w);
                }
            }
            if let Some(w) = widths(&sig.ret) {
                rets.insert(*f, w);
            }
        }
        let mut casts = HashMap::new();
        let mut cut = Vec::new();
        for c in &s.casts {
            let most = ast::Expr::cast(c.node.clone()).and_then(|e| self.most(&e));
            if most.is_some_and(|v| v > i32::MAX as u128)
                && s.is_long(c.from)
                && !s.is_long(c.to)
                && !is_clamped(&c.node)
            {
                cut.push(c.node.clone());
            }
            match (s.is_long(c.from), s.is_long(c.to)) {
                (true, false) => casts.insert(c.node.clone(), Width::Int),
                (false, true) if c.boxed => casts.insert(c.node.clone(), width(c.to)),
                _ => None,
            };
        }
        Wide {
            locals: keep(self.locals, widths),
            fields: keep(self.fields, widths),
            params,
            rets,
            items: keep(self.items, widths),
            nodes: keep(self.nodes, widths),
            casts,
            ops: s.by_hand,
            cut,
        }
    }
}

// `iter.take(n)` stops at Java's largest `int` instead of cutting `n`.
fn is_clamped(arg: &SyntaxNode) -> bool {
    arg.parent()
        .and_then(|p| p.parent())
        .and_then(ast::MethodCallExpr::cast)
        .and_then(|m| m.name_ref())
        .is_some_and(|n| matches!(&*n.text(), "take" | "skip" | "nth" | "min"))
}

// What iterating a std collection gives.
pub fn item_of(t: &Ty) -> Option<Ty> {
    Some(match t.strip_refs() {
        Ty::Vec(x) | Ty::Set { t: x, .. } | Ty::Deque(x) | Ty::Heap(x) | Ty::Option(x) => {
            (**x).clone()
        }
        Ty::Iter(x) | Ty::Range { t: x, .. } => (**x).clone(),
        Ty::Map { k, v, .. } => Ty::Tuple(vec![(**k).clone(), (**v).clone()]),
        _ => return None,
    })
}

pub fn is_local(db: &RootDatabase, m: Module) -> bool {
    m.krate(db).origin(db).is_local()
}

// `a..b`, `(a..b).rev()`, `(a..b).step_by(n)`: the range, whether it runs backwards, the calls.
fn counted(e: &ast::Expr) -> Option<(ast::RangeExpr, bool, Vec<ast::MethodCallExpr>)> {
    match e {
        ast::Expr::ParenExpr(p) => counted(&p.expr()?),
        ast::Expr::RangeExpr(r) if r.end().is_some() => Some((r.clone(), false, Vec::new())),
        ast::Expr::MethodCallExpr(m) => {
            let name = m.name_ref()?.text().to_string();
            if !matches!(name.as_str(), "rev" | "step_by") {
                return None;
            }
            let (r, back, mut chain) = counted(&m.receiver()?)?;
            chain.push(m.clone());
            Some((r, back || name == "rev", chain))
        }
        _ => None,
    }
}

// `(a - b) as u64`, `(-x) as u64`: past every bound `most` finds, if it went below zero.
fn subtracts(e: &ast::Expr) -> bool {
    e.syntax().descendants().any(|n| match ast::Expr::cast(n) {
        Some(ast::Expr::BinExpr(b)) => {
            b.op_kind() == Some(ast::BinaryOp::ArithOp(ast::ArithOp::Sub))
        }
        Some(ast::Expr::PrefixExpr(p)) => p.op_kind() == Some(ast::UnaryOp::Neg),
        _ => false,
    })
}

fn only_low_bits(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::ParenExpr(p) => p.expr().is_some_and(|i| only_low_bits(&i)),
        ast::Expr::BinExpr(b) => {
            matches!(
                b.op_kind(),
                Some(ast::BinaryOp::ArithOp(
                    ast::ArithOp::Add | ast::ArithOp::Sub | ast::ArithOp::Mul
                ))
            ) && [b.lhs(), b.rhs()]
                .into_iter()
                .flatten()
                .all(|s| only_low_bits(&s))
        }
        ast::Expr::Literal(_) | ast::Expr::PathExpr(_) | ast::Expr::FieldExpr(_) => true,
        _ => false,
    }
}
