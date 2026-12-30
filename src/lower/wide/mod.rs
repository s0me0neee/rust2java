// `usize`/`isize` are Java ints, but Rust's are 64-bit. A value that is multiplied or summed is kept
// in a `long`; indexes, lengths and counts stay `int`. Every `usize` in a type gets a slot: `walk`
// links the slots of the whole program, `solve` picks their widths.

mod solve;
mod std_calls;
mod walk;

use std::collections::{HashMap, HashSet};

use ra_ap_hir::{Field, Function, Local, ModuleDef, Param};
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

use super::Cx;
use crate::jir::Expr;
use crate::ty::{Int, Ty};

pub use walk::analyze;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Width {
    Int,
    Long,
    // Also wraps at 64 bits (a hash), so all of them count: an unsigned `long`.
    Bits,
    // An `int` that may have wrapped below zero (`i.wrapping_sub(1)`, `-1i32 as usize`).
    Wrapped,
}

// One width per `usize` of a type, left to right.
type Widths = Vec<Width>;

#[derive(Default)]
pub struct Wide<'db> {
    locals: HashMap<Local<'db>, Widths>,
    fields: HashMap<Field, Widths>,
    params: HashMap<(Function, usize), Widths>,
    rets: HashMap<Function, Widths>,
    items: HashMap<ModuleDef, Widths>,
    // Expressions, patterns and written types.
    nodes: HashMap<SyntaxNode, Widths>,
    // Expressions whose Java value needs a cast for the place it lands in.
    casts: HashMap<SyntaxNode, Width>,
    // Products and sums of ints computed as `long`.
    ops: HashSet<SyntaxNode>,
    // Values too large for the `int` they are cast to.
    pub cut: Vec<SyntaxNode>,
}

fn is_word(t: &Ty) -> bool {
    matches!(t, Ty::Int(Int::Usize | Int::Isize))
}

fn apply(ty: Ty, widths: Option<&Widths>) -> Ty {
    let Some(widths) = widths else { return ty };
    let mut n = 0;
    let wide = ty.map(&mut |t| {
        let Ty::Int(i) = t else { return None };
        if !is_word(t) {
            return None;
        }
        n += 1;
        let i = match (widths.get(n - 1)?, i) {
            (Width::Int, i) => *i,
            (Width::Wrapped, Int::Isize) => Int::Isize,
            (Width::Wrapped, _) => Int::UsizeWrap,
            (_, Int::Isize) => Int::I64,
            (Width::Long, _) => Int::Usize64,
            (Width::Bits, _) => Int::U64,
        };
        Some(Ty::Int(i))
    });
    if n == widths.len() { wide } else { ty }
}

impl<'db> Cx<'_, 'db> {
    pub fn local_ty(&self, l: Local<'db>) -> Ty {
        apply(self.convert(&l.ty(self.db)), self.wide.locals.get(&l))
    }

    pub fn field_ty(&self, f: Field) -> Ty {
        apply(self.convert(&f.ty(self.db)), self.wide.fields.get(&f))
    }

    pub fn ret_ty_of(&self, f: Function) -> Ty {
        apply(self.convert(&f.ret_type(self.db)), self.wide.rets.get(&f))
    }

    pub fn param_ty(&self, p: &Param<'db>) -> Ty {
        let key = match p.parent_fn() {
            Some(f) => self.wide.params.get(&(f, p.index())),
            None => None,
        };
        apply(self.convert(p.ty()), key)
    }

    pub fn item_ty(&self, item: ModuleDef, ty: Ty) -> Ty {
        apply(ty, self.wide.items.get(&item))
    }

    // `ty` as `node` really has it in Java.
    pub fn widened(&self, node: &SyntaxNode, ty: Ty) -> Ty {
        if self.wide.nodes.is_empty() {
            return ty;
        }
        if let Some(w) = self.wide.casts.get(node)
            && !self.uncast.contains(node)
        {
            return apply(ty, Some(&vec![*w]));
        }
        apply(ty, self.wide.nodes.get(node))
    }

    // Whether the product or sum `node` has to be made a `long` by hand.
    pub fn widens(&self, node: &SyntaxNode) -> bool {
        self.wide.ops.contains(node)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Limit {
    // `v.iter().take(e)`, `for i in 0..e`
    Count,
    // `len.min(e)`: a number of its own.
    Number,
}

fn limit_of(cx: &Cx, e: &ast::Expr) -> Option<Limit> {
    let parent = e.syntax().parent()?;
    if let Some(r) = ast::RangeExpr::cast(parent.clone()) {
        let mut up = r.syntax().ancestors().skip(1);
        let outer =
            up.find(|n| !ast::ParenExpr::can_cast(n.kind()) && !ast::RefExpr::can_cast(n.kind()));
        return (!ast::IndexExpr::can_cast(outer?.kind())).then_some(Limit::Count);
    }
    let m = ast::MethodCallExpr::cast(ast::ArgList::cast(parent)?.syntax().parent()?)?;
    match super::iter::method_name(&m).as_str() {
        "take" | "skip" | "truncate" | "nth" | "nth_back" => {
            let own = cx.sema.resolve_method_call(&m);
            let own = own.is_some_and(|f| walk::is_local(cx.db, f.module(cx.db)));
            (!own).then_some(Limit::Count)
        }
        "min" | "saturating_sub" => {
            let plain = cx.ty(&m.receiver()?).strip_refs() == &Ty::Int(Int::Usize);
            plain.then_some(Limit::Number)
        }
        _ => None,
    }
}

// A limit Java's `int` can't hold is past every length: one that wrapped below zero as well.
fn as_limit(cx: &mut Cx, e: &ast::Expr, v: Expr, kind: Limit) -> Option<Expr> {
    let most = Expr::raw("Integer.MAX_VALUE");
    match cx.ty(e).strip_refs() {
        Ty::Int(Int::UsizeWrap) if matches!(&v, Expr::Raw(s) if s == "-1") => Some(most),
        Ty::Int(Int::UsizeWrap) => Some(Expr::bin(v, "&", most)),
        Ty::Int(i)
            if i.is_long() && kind == Limit::Count && cx.wide.casts.contains_key(e.syntax()) =>
        {
            let v = match i.wraps() {
                true => Expr::bin(v, "&", Expr::raw("Long.MAX_VALUE")),
                false => v,
            };
            let v = Expr::static_call("Math.min", vec![v, most]);
            Some(Expr::Cast("int".into(), Box::new(v)))
        }
        _ => None,
    }
}

// `v`, the value of `e`, in the width of the place it lands in.
pub fn cast_to_place(cx: &mut Cx, e: &ast::Expr, lower: impl FnOnce(&mut Cx) -> Expr) -> Expr {
    if !cx.wide.nodes.is_empty()
        && !cx.uncast.contains(e.syntax())
        && !cx.held.contains_key(e.syntax())
        && let Some(kind) = limit_of(cx, e)
    {
        let to = cx.wide.casts.get(e.syntax()).copied();
        cx.uncast.insert(e.syntax().clone());
        let v = lower(cx);
        let limit = as_limit(cx, e, v.clone(), kind);
        cx.uncast.remove(e.syntax());
        return match (limit, to) {
            (Some(limit), _) => limit,
            (None, Some(to)) => in_width(cx, e, v, to),
            (None, None) => v,
        };
    }
    let Some(to) = cx.wide.casts.get(e.syntax()).copied() else {
        return lower(cx);
    };
    if cx.uncast.contains(e.syntax()) {
        return lower(cx);
    }
    // Its variable has the width already.
    if let Some(v) = cx.held.get(e.syntax()) {
        return v.clone();
    }
    cx.uncast.insert(e.syntax().clone());
    let v = lower(cx);
    cx.uncast.remove(e.syntax());
    in_width(cx, e, v, to)
}

fn in_width(cx: &mut Cx, e: &ast::Expr, v: Expr, to: Width) -> Expr {
    match to {
        Width::Int | Width::Wrapped => super::expr::narrowed(cx, e, v),
        _ => as_long(v),
    }
}

// `v` for a variable of its own: a `long` one takes an `int` as it is.
pub fn for_variable(cx: &Cx, e: &ast::Expr, v: Expr) -> Expr {
    match v {
        Expr::Cast(t, inner) if t == "long" && cx.wide.casts.contains_key(e.syntax()) => *inner,
        v => v,
    }
}

// An int as a `long`: `2` is `2L`.
pub fn as_long(v: Expr) -> Expr {
    match v {
        Expr::Raw(s) if s.starts_with(|c: char| c.is_ascii_digit()) && !s.ends_with('L') => {
            Expr::raw(s + "L")
        }
        v => Expr::Cast("long".into(), Box::new(v)),
    }
}
