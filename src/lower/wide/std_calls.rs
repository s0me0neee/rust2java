// What std's functions do with the `usize`s they are given: which part of an argument or a result
// is the same Java type as which other part.

use ra_ap_hir::Function;
use ra_ap_syntax::{AstNode, ast, ast::RangeItem};

use super::is_word;
use super::solve::{self, Link, Op};
use super::walk::{LARGE, Walk, has_slots, item_of, slots_of, strip};
use crate::ty::{Int, Ty};

// Give back the value itself, whatever it is.
const SAME: &[&str] = &[
    "clone",
    "to_owned",
    "to_vec",
    "borrow",
    "borrow_mut",
    "as_ref",
    "as_mut",
    "as_slice",
    "as_mut_slice",
    "as_deref",
    "as_deref_mut",
    "by_ref",
    "deref",
    "deref_mut",
    "into_inner",
    "into_boxed_slice",
    "into_vec",
    "into_sorted_vec",
    "cloned",
    "copied",
    "take",
    "or",
    "xor",
    "rev",
    "peekable",
    "cycle",
    "fuse",
];

// Neither read nor hand out what a collection holds.
const QUIET: &[&str] = &[
    "len",
    "is_empty",
    "count",
    "capacity",
    "clear",
    "reverse",
    "swap",
    "truncate",
    "rotate_left",
    "rotate_right",
    "reserve",
    "shrink_to_fit",
    "sort",
    "sort_unstable",
    "dedup",
    "is_sorted",
    "is_some",
    "is_none",
    "is_ok",
    "is_err",
    "to_string",
    "size_hint",
];

fn boxed(t: &Ty) -> Box<Ty> {
    Box::new(t.clone())
}

fn option(t: &Ty) -> Ty {
    Ty::Option(boxed(t))
}

fn iter(t: &Ty) -> Ty {
    Ty::Iter(boxed(t))
}

impl<'db> Walk<'_, 'db> {
    // Walks a closure (or function) that is handed `given`, and gives what it returns.
    fn callback(&mut self, f: &ast::Expr, given: &[Ty]) -> Ty {
        let t = self.expr(f);
        match t.strip_refs() {
            Ty::Fn { params, ret } if params.len() == given.len() => {
                for (g, p) in given.iter().zip(params) {
                    self.same(g, p);
                }
                (**ret).clone()
            }
            t => {
                given.iter().for_each(|g| self.pin(g));
                self.pin(t);
                Ty::Other("?".into())
            }
        }
    }

    // `v.collect()` of items `item` into a value of type `to`.
    fn collect(&mut self, item: &Ty, to: &Ty) {
        match (to.strip_refs(), item.strip_refs()) {
            (Ty::Option(c), Ty::Option(x)) => self.collect(x, c),
            (Ty::Result(c, e), Ty::Result(x, f)) => {
                self.collect(x, c);
                self.same(e, f);
            }
            (to, item) => match item_of(to) {
                Some(own) => self.same(&own, item),
                None => {
                    self.pin(to);
                    self.pin(item);
                }
            },
        }
    }

    pub fn std_method(
        &mut self,
        e: &ast::Expr,
        name: &str,
        recv: &ast::Expr,
        args: &[ast::Expr],
        f: Option<Function>,
    ) -> Ty {
        let t = self.expr(recv);
        if let Some(t) = self.entry(e, name, recv, args) {
            return t;
        }
        let r = t.strip_refs().clone();
        let out = self.shape_of(e);
        let cell = self.sema.type_of_expr(recv);
        if cell.is_some_and(|t| self.is_cell(&t.original)) && self.cell_method(name, &r, args, &out)
        {
            return out;
        }
        if name == "try_into" && r.is_primitive() {
            self.mark(&out, solve::PARSED | solve::SOURCE);
            return out;
        }
        if let Ty::Slot(s) = r {
            return self.int_method(name, recv, s, args, out);
        }
        let guard = matches!(
            name,
            "lock" | "read" | "write" | "try_lock" | "try_read" | "try_write" | "into_inner"
        );
        let done = match &r {
            // The data behind a `Mutex` is the value itself in Java.
            _ if guard
                && args.is_empty()
                && let Ty::Result(x, _) = &out =>
            {
                self.same(&r, x);
                true
            }
            Ty::Option(x) => self.option_method(name, &r, x, args, &out),
            Ty::Result(x, err) => self.result_method(name, x, err, args, &out),
            Ty::Map { k, v, .. } => self.map_method(e, name, &r, k, v, args, &out),
            Ty::Vec(x) | Ty::Set { t: x, .. } | Ty::Deque(x) | Ty::Heap(x) => {
                self.collection_method(name, &r, x, args, &out)
            }
            Ty::Iter(x) => self.iter_method(name, x, args, &out),
            Ty::Range { t: x, .. } => match name {
                "contains" => {
                    self.into_all(args, x);
                    true
                }
                "start" | "end" => {
                    self.same(x, &out);
                    true
                }
                "clone" | "to_owned" => {
                    self.same(&r, &out);
                    true
                }
                "into_inner" => {
                    self.same(&Ty::Tuple(vec![(**x).clone(), (**x).clone()]), &out);
                    true
                }
                "is_empty" => true,
                _ => self.iter_method(name, x, args, &out),
            },
            Ty::Adt { args: held, .. } => match (name, &held[..]) {
                ("send" | "try_send", [x]) => {
                    self.into_all(args, x);
                    true
                }
                ("recv" | "try_recv" | "recv_timeout" | "join", [x]) => {
                    args.iter().for_each(|a| self.lose(a));
                    if let Ty::Result(y, _) = &out {
                        self.same(x, y);
                    }
                    true
                }
                ("iter" | "into_iter" | "try_iter", [x]) => {
                    self.same(&iter(x), &out);
                    true
                }
                ("clone" | "to_owned" | "as_ref" | "as_mut" | "borrow" | "borrow_mut", _) => {
                    self.same(&r, &out);
                    true
                }
                ("cmp" | "partial_cmp" | "eq" | "ne" | "max" | "min", _) if args.len() == 1 => {
                    let a = self.expr(&args[0]);
                    self.same(&a, &r);
                    if has_slots(&out) {
                        self.same(&r, &out);
                    }
                    true
                }
                _ => match self.item_type(recv, &r) {
                    Some(x) => self.iter_method(name, &x, args, &out),
                    None => false,
                },
            },
            Ty::Bool => match (name, args) {
                ("then", [f]) => {
                    let x = self.callback(f, &[]);
                    self.same(&option(&x), &out);
                    true
                }
                ("then_some", [x]) => {
                    if let Ty::Option(to) = &out {
                        self.into(x, to, true);
                    }
                    true
                }
                _ => false,
            },
            Ty::Str if name == "parse" => {
                self.mark(&out, solve::PARSED | solve::SOURCE);
                true
            }
            _ => match args {
                [] if SAME.contains(&name) => {
                    self.same(&r, &out);
                    true
                }
                [a] if matches!(name, "cmp" | "partial_cmp" | "eq" | "ne" | "max" | "min") => {
                    let t = self.expr(a);
                    self.same(&t, &r);
                    if has_slots(&out) {
                        self.same(&r, &out);
                    }
                    true
                }
                _ => false,
            },
        };
        if !done {
            self.unknown(name, &r, args, f, &out);
        }
        out
    }

    // `r` is what the cell holds.
    fn cell_method(&mut self, name: &str, r: &Ty, args: &[ast::Expr], out: &Ty) -> bool {
        // `Ok(value)`: `lock()`, `try_borrow()`.
        let inner = match out {
            Ty::Result(x, _) => (**x).clone(),
            t => t.clone(),
        };
        match (name, args) {
            (
                "get" | "load" | "borrow" | "borrow_mut" | "lock" | "read" | "write" | "get_mut"
                | "into_inner" | "take" | "as_ptr" | "try_lock" | "try_read" | "try_write"
                | "try_borrow" | "try_borrow_mut",
                _,
            ) => {
                for a in args {
                    self.expr(a);
                }
                self.same(r, &inner);
            }
            ("set" | "store", [v, ..]) => self.into(v, r, false),
            ("replace" | "swap", [v, ..]) => {
                self.into(v, r, false);
                if has_slots(out) {
                    self.same(r, out);
                }
            }
            ("update" | "replace_with", [f]) => {
                let t = self.callback(f, std::slice::from_ref(r));
                self.same(&t, r);
                if has_slots(out) {
                    self.same(r, out);
                }
            }
            (n, [v, ..]) if n.starts_with("fetch_") && n != "fetch_update" => {
                self.into(v, r, false);
                self.same(r, out);
                if n == "fetch_add" && self.most(v).is_none_or(|v| v >= LARGE) {
                    self.mark(r, solve::GROWS);
                }
            }
            ("compare_exchange" | "compare_exchange_weak", [a, b, ..]) => {
                self.into(a, r, false);
                self.into(b, r, false);
                if let Ty::Result(x, y) = out {
                    self.same(r, x);
                    self.same(r, y);
                }
            }
            _ => return false,
        }
        true
    }

    // Nothing here says what the method does with the numbers: they stay as they are.
    fn unknown(&mut self, name: &str, r: &Ty, args: &[ast::Expr], f: Option<Function>, out: &Ty) {
        if !QUIET.contains(&name) {
            self.pin(r);
        }
        self.unknown_args(args, f, f.is_some_and(|f| f.has_self_param(self.db)));
        self.mark(out, solve::INT | solve::LENGTH);
    }

    fn unknown_args(&mut self, args: &[ast::Expr], f: Option<Function>, method: bool) {
        let params = match f {
            Some(f) if method => f.params_without_self(self.db),
            Some(f) => f.assoc_fn_params(self.db),
            None => Vec::new(),
        };
        for (i, a) in args.iter().enumerate() {
            let counts = params
                .get(i)
                .is_some_and(|p| is_word(self.convert(p.ty()).strip_refs()));
            if counts || matches!(strip(a), ast::Expr::RangeExpr(_)) {
                self.index_or_range(a);
            } else {
                self.lose(a);
            }
        }
    }

    fn into_all(&mut self, args: &[ast::Expr], t: &Ty) {
        for a in args {
            self.into(a, t, true);
        }
    }

    // The bounds of a range over keys.
    fn key_range(&mut self, a: &ast::Expr, k: &Ty) {
        match strip(a) {
            ast::Expr::RangeExpr(r) => {
                for b in [r.start(), r.end()].into_iter().flatten() {
                    self.into(&b, k, true);
                }
            }
            _ => {
                self.pin(k);
                self.lose(a);
            }
        }
    }

    // --- `map.entry(k).or_insert(v)` -----------------------------------------------------------

    fn entry(
        &mut self,
        e: &ast::Expr,
        name: &str,
        recv: &ast::Expr,
        args: &[ast::Expr],
    ) -> Option<Ty> {
        let (k, v) = self.entries.remove(recv.syntax())?;
        match (name, args) {
            ("or_insert", [x]) => self.into(x, &v, true),
            ("or_insert_with", [f]) => {
                let t = self.callback(f, &[]);
                self.same(&t, &v);
            }
            ("or_insert_with_key", [f]) => {
                let t = self.callback(f, &[k]);
                self.same(&t, &v);
            }
            ("or_default", []) => {}
            ("and_modify", [f]) => {
                let slot = Ty::Ref {
                    mutable: true,
                    inner: Box::new(v.clone()),
                };
                self.callback(f, &[slot]);
                self.keep_entry(e, k, v);
                return Some(self.shape_of(e));
            }
            ("key", []) => return Some(k),
            _ => {
                self.pin(&k);
                self.pin(&v);
                args.iter().for_each(|a| self.lose(a));
                let out = self.shape_of(e);
                self.pin(&out);
                return Some(out);
            }
        }
        Some(Ty::Ref {
            mutable: true,
            inner: Box::new(v),
        })
    }

    // Only a chain is followed: an `Entry` kept in a variable has lost its types.
    fn keep_entry(&mut self, e: &ast::Expr, k: Ty, v: Ty) {
        let used = e
            .syntax()
            .parent()
            .and_then(ast::MethodCallExpr::cast)
            .is_some_and(|m| m.receiver().is_some_and(|r| r.syntax() == e.syntax()));
        if used {
            self.entries.insert(e.syntax().clone(), (k, v));
        } else {
            self.pin(&k);
            self.pin(&v);
        }
    }

    // --- numbers -------------------------------------------------------------------------------

    fn int_method(
        &mut self,
        name: &str,
        recv: &ast::Expr,
        s: u32,
        args: &[ast::Expr],
        out: Ty,
    ) -> Ty {
        let own = Ty::Slot(s);
        let first = slots_of(&out).first().copied();
        match name {
            _ if SAME.contains(&name) && args.is_empty() => return own,
            "to_string" | "count_ones" | "count_zeros" | "leading_zeros" | "trailing_zeros"
            | "ilog2" | "ilog10" | "is_power_of_two" | "is_multiple_of" | "try_into" | "eq"
            | "ne" | "lt" | "le" | "gt" | "ge" | "is_positive" | "is_negative" => {
                for a in args {
                    self.expr(a);
                }
            }
            "into" if !has_slots(&out) && out.is_primitive() => {}
            // `a.max(b)` is `Math.max(a, b)`, which takes either width.
            "min" | "max" | "clamp" if let Some(o) = first => {
                self.link(s, o, Link::Keep);
                // `best = best.min(x)`: the largest value only stands for "none yet".
                let marker = if name == "min" { solve::MARKER } else { 0 };
                self.slots.mark(s, marker);
                for a in args {
                    let t = self.expr(a);
                    self.mark(&t, marker);
                    if let Ty::Slot(x) = t.strip_refs() {
                        self.link(*x, o, Link::Keep);
                    }
                    self.compared(recv, &own, a, &t);
                }
            }
            "cmp" | "partial_cmp" => {
                let both = Ty::Slot(self.slots.add(0));
                self.flow(recv, &own, &both, true);
                self.into_width(args, &both, false);
            }
            // The receiver's type picks the Java method, so it has the width of the result.
            "pow"
            | "isqrt"
            | "abs"
            | "signum"
            | "abs_diff"
            | "div_ceil"
            | "div_euclid"
            | "rem_euclid"
            | "midpoint"
            | "next_multiple_of"
            | "next_power_of_two"
            | "unsigned_abs"
            | "checked_add"
            | "checked_sub"
            | "checked_mul"
            | "checked_pow"
            | "checked_div"
            | "checked_rem"
            | "saturating_add"
            | "saturating_sub"
            | "saturating_mul"
            | "saturating_pow"
            | "wrapping_add"
            | "wrapping_sub"
            | "wrapping_mul"
            | "wrapping_pow"
            | "wrapping_neg"
            | "wrapping_shl"
            | "wrapping_shr"
            | "overflowing_add"
            | "overflowing_sub"
            | "overflowing_mul"
            | "rotate_left"
            | "rotate_right"
            | "swap_bytes"
            | "reverse_bits"
            | "wrapping_abs"
            | "saturating_abs"
            | "saturating_neg"
            | "checked_abs"
            | "checked_neg"
            | "wrapping_add_signed"
            | "checked_add_signed"
            | "saturating_add_signed"
                if let Some(o) = first =>
            {
                let to = Ty::Slot(o);
                self.flow(recv, &own, &to, true);
                let small = match (name, args) {
                    ("pow", [n]) => match (self.most(recv), self.most(n)) {
                        (Some(a), Some(n)) => a.checked_pow(n as u32).is_some_and(|v| v < 1 << 30),
                        _ => false,
                    },
                    _ => false,
                };
                if (name.ends_with("mul") || name.ends_with("pow")) && !small {
                    self.slots.mark(o, solve::GROWS);
                    // Its low bits are not those of the product: a mask needs the `long` too.
                    if name.starts_with("saturating_") || name.starts_with("checked_") {
                        self.slots.mark(o, solve::PLACE);
                    }
                }
                if name.starts_with("wrapping_")
                    || name.starts_with("overflowing_")
                    || name.starts_with("rotate_")
                    || matches!(name, "swap_bytes" | "reverse_bits")
                {
                    self.slots.mark(o, solve::BITS);
                }
                // The upper half of all 64 bits.
                if name.starts_with("rotate_") || matches!(name, "swap_bytes" | "reverse_bits") {
                    self.slots.mark(o, solve::LONG);
                }
                let given = self.into_width(args, &to, name == "rem_euclid");
                if self.slots.has(o, solve::GROWS) {
                    self.slots.ops.push(Op {
                        node: recv.syntax().clone(),
                        result: o,
                        operands: std::iter::once(s).chain(given).collect(),
                        product: true,
                        sum: false,
                        within: false,
                        timid: false,
                    });
                }
            }
            _ => {
                let to = Ty::Slot(self.slots.add(solve::INT));
                self.flow(recv, &own, &to, false);
                args.iter().for_each(|a| self.lose(a));
                self.pin(&out);
            }
        }
        out
    }

    // Operands computed in the width of `to`; an exponent or shift is an `int` of its own.
    fn into_width(&mut self, args: &[ast::Expr], to: &Ty, boxed: bool) -> Vec<u32> {
        let mut own = Vec::new();
        for a in args {
            let t = self.expr(a);
            if let Ty::Slot(s) = t.strip_refs() {
                self.flow(a, &t, to, boxed);
                own.push(*s);
            }
        }
        own
    }

    // --- `Option` and `Result` -----------------------------------------------------------------

    fn option_method(&mut self, name: &str, r: &Ty, x: &Ty, args: &[ast::Expr], out: &Ty) -> bool {
        match (name, args) {
            (_, []) if SAME.contains(&name) => self.same(r, out),
            ("unwrap" | "unwrap_or_default", []) | ("expect", [_]) => {
                args.iter().for_each(|a| self.lose(a));
                self.same(x, out);
            }
            ("unwrap_or", [d]) | ("insert" | "get_or_insert", [d]) => {
                self.into(d, x, true);
                self.same(x, out);
            }
            ("unwrap_or_else" | "get_or_insert_with", [f]) => {
                let t = self.callback(f, &[]);
                self.same(&t, x);
                self.same(x, out);
            }
            ("replace", [v]) => {
                self.into(v, x, true);
                self.same(r, out);
            }
            ("or" | "xor", [o]) => {
                let t = self.expr(o);
                self.same(&t, r);
                self.same(r, out);
            }
            ("and", [o]) => {
                let t = self.expr(o);
                self.same(&t, out);
            }
            ("or_else", [f]) => {
                let t = self.callback(f, &[]);
                self.same(&t, r);
                self.same(r, out);
            }
            ("filter" | "inspect" | "take_if", [f]) => {
                self.callback(f, &[x.clone()]);
                self.same(r, out);
            }
            ("map", [f]) => {
                let t = self.callback(f, &[x.clone()]);
                self.same(&option(&t), out);
            }
            ("and_then", [f]) => {
                let t = self.callback(f, &[x.clone()]);
                self.same(&t, out);
            }
            ("map_or", [d, f]) => {
                self.into(d, out, true);
                let t = self.callback(f, &[x.clone()]);
                self.same(&t, out);
            }
            ("map_or_else", [d, f]) => {
                let t = self.callback(d, &[]);
                self.same(&t, out);
                let t = self.callback(f, &[x.clone()]);
                self.same(&t, out);
            }
            ("is_some_and" | "is_none_or", [f]) => {
                self.callback(f, &[x.clone()]);
            }
            ("ok_or", [e]) => {
                let Ty::Result(y, err) = out else {
                    return false;
                };
                self.same(x, y);
                self.into(e, err, true);
            }
            ("ok_or_else", [f]) => {
                let Ty::Result(y, err) = out else {
                    return false;
                };
                self.same(x, y);
                let t = self.callback(f, &[]);
                self.same(&t, err);
            }
            ("zip", [o]) => {
                let t = self.expr(o);
                let Ty::Option(y) = t.strip_refs() else {
                    return false;
                };
                self.same(&option(&Ty::Tuple(vec![x.clone(), (**y).clone()])), out);
            }
            ("flatten", []) => self.same(x, out),
            ("iter" | "iter_mut" | "into_iter", []) => self.same(&iter(x), out),
            ("eq" | "ne" | "cmp" | "partial_cmp" | "max" | "min", [o]) => {
                let t = self.expr(o);
                self.same(&t, r);
                if has_slots(out) {
                    self.same(r, out);
                }
            }
            _ => return false,
        }
        true
    }

    fn result_method(
        &mut self,
        name: &str,
        x: &Ty,
        err: &Ty,
        args: &[ast::Expr],
        out: &Ty,
    ) -> bool {
        let both = Ty::Result(boxed(x), boxed(err));
        match (name, args) {
            (_, []) if SAME.contains(&name) => self.same(&both, out),
            ("unwrap" | "unwrap_or_default", []) => self.same(x, out),
            ("expect", [m]) => {
                self.lose(m);
                self.same(x, out);
            }
            ("unwrap_err", []) => self.same(err, out),
            ("expect_err", [m]) => {
                self.lose(m);
                self.same(err, out);
            }
            ("unwrap_or", [d]) => {
                self.into(d, x, true);
                self.same(x, out);
            }
            ("unwrap_or_else", [f]) => {
                let t = self.callback(f, &[err.clone()]);
                self.same(&t, x);
                self.same(x, out);
            }
            ("map", [f]) => {
                let t = self.callback(f, &[x.clone()]);
                self.same(&Ty::Result(Box::new(t), boxed(err)), out);
            }
            ("map_err", [f]) => {
                let t = self.callback(f, &[err.clone()]);
                self.same(&Ty::Result(boxed(x), Box::new(t)), out);
            }
            ("and_then", [f]) => {
                let t = self.callback(f, &[x.clone()]);
                self.same(&t, out);
            }
            ("or_else", [f]) => {
                let t = self.callback(f, &[err.clone()]);
                self.same(&t, out);
                if let Ty::Result(y, _) = out {
                    self.same(x, y);
                }
            }
            ("map_or", [d, f]) => {
                self.into(d, out, true);
                let t = self.callback(f, &[x.clone()]);
                self.same(&t, out);
            }
            ("map_or_else", [d, f]) => {
                let t = self.callback(d, &[err.clone()]);
                self.same(&t, out);
                let t = self.callback(f, &[x.clone()]);
                self.same(&t, out);
            }
            ("ok", []) => self.same(&option(x), out),
            ("err", []) => self.same(&option(err), out),
            ("is_ok_and" | "inspect", [f]) => {
                self.callback(f, &[x.clone()]);
                if has_slots(out) {
                    self.same(&both, out);
                }
            }
            ("iter" | "into_iter", []) => self.same(&iter(x), out),
            ("eq" | "ne", [o]) => {
                let t = self.expr(o);
                self.same(&t, &both);
            }
            _ => return false,
        }
        true
    }

    // --- collections ---------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn map_method(
        &mut self,
        e: &ast::Expr,
        name: &str,
        r: &Ty,
        k: &Ty,
        v: &Ty,
        args: &[ast::Expr],
        out: &Ty,
    ) -> bool {
        let pair = Ty::Tuple(vec![k.clone(), v.clone()]);
        match (name, args) {
            (_, []) if SAME.contains(&name) => self.same(r, out),
            ("insert", [a, b]) => {
                self.into(a, k, true);
                self.into(b, v, true);
                self.same(&option(v), out);
            }
            ("get" | "get_mut" | "remove", [a]) => {
                self.into(a, k, true);
                self.same(&option(v), out);
            }
            ("contains_key", [a]) => self.into(a, k, true),
            ("get_key_value" | "remove_entry", [a]) => {
                self.into(a, k, true);
                self.same(&option(&pair), out);
            }
            ("first_key_value" | "last_key_value" | "pop_first" | "pop_last", []) => {
                self.same(&option(&pair), out)
            }
            ("entry", [a]) => {
                self.into(a, k, true);
                self.keep_entry(e, k.clone(), v.clone());
            }
            ("keys" | "into_keys", []) => self.same(&iter(k), out),
            ("values" | "values_mut" | "into_values", []) => self.same(&iter(v), out),
            ("iter" | "iter_mut" | "into_iter" | "drain", []) => self.same(&iter(&pair), out),
            ("range" | "range_mut", [a]) => {
                self.key_range(a, k);
                self.same(&iter(&pair), out);
            }
            ("retain", [f]) => {
                self.callback(f, &[k.clone(), v.clone()]);
            }
            ("extend" | "append" | "eq" | "ne", [a]) => {
                let t = self.expr(a);
                self.gives(a, &t, &pair);
            }
            _ => return false,
        }
        true
    }

    // Iterating `a`, of type `t`, gives values of type `item`.
    fn gives(&mut self, a: &ast::Expr, t: &Ty, item: &Ty) {
        match self.item_type(a, t) {
            Some(own) => self.same(&own, item),
            None => {
                self.pin(t);
                self.pin(item);
            }
        }
    }

    fn collection_method(
        &mut self,
        name: &str,
        r: &Ty,
        x: &Ty,
        args: &[ast::Expr],
        out: &Ty,
    ) -> bool {
        let list = Ty::Vec(boxed(x));
        let set = matches!(r, Ty::Set { .. });
        match (name, args) {
            ("into_sorted_vec" | "into_vec" | "into_boxed_slice" | "to_vec", []) => {
                self.same(&list, out)
            }
            (_, []) if SAME.contains(&name) => self.same(r, out),
            // `[1, 2].map(..)`.
            ("map", [f]) => {
                let t = self.callback(f, std::slice::from_ref(x));
                self.same(&Ty::Vec(Box::new(t)), out);
            }
            ("push" | "push_back" | "push_front" | "fill" | "contains", [a]) => {
                self.into(a, x, true)
            }
            ("insert", [a]) => self.into(a, x, true),
            ("insert" | "resize", [n, a]) => {
                self.index(n);
                self.into(a, x, true);
            }
            ("fill_with", [f]) => {
                let t = self.callback(f, &[]);
                self.same(&t, x);
            }
            ("resize_with", [n, f]) => {
                self.index(n);
                let t = self.callback(f, &[]);
                self.same(&t, x);
            }
            ("get" | "remove" | "take" | "replace", [a]) if set => {
                self.into(a, x, true);
                if has_slots(out) {
                    self.same(&option(x), out);
                }
            }
            ("get" | "get_mut", [a]) => {
                self.index_or_range(a);
                match strip(a) {
                    ast::Expr::RangeExpr(_) => self.same(&option(&list), out),
                    _ => self.same(&option(x), out),
                }
            }
            ("remove" | "swap_remove" | "swap_remove_back" | "swap_remove_front", [a]) => {
                self.index(a);
                match out {
                    Ty::Option(_) => self.same(&option(x), out),
                    _ => self.same(x, out),
                }
            }
            (
                "first" | "last" | "pop" | "pop_front" | "pop_back" | "front" | "back" | "peek"
                | "first_mut" | "last_mut" | "front_mut" | "back_mut" | "pop_first" | "pop_last",
                [],
            ) => self.same(&option(x), out),
            ("pop_if", [f]) => {
                self.callback(f, &[x.clone()]);
                self.same(&option(x), out);
            }
            ("iter" | "iter_mut" | "into_iter" | "drain", []) => self.same(&iter(x), out),
            ("drain", [a]) => {
                self.index_or_range(a);
                self.same(&iter(x), out);
            }
            ("range", [a]) if set => {
                self.key_range(a, x);
                self.same(&iter(x), out);
            }
            ("extend" | "extend_from_slice" | "append", [a]) => {
                let t = self.expr(a);
                self.gives(a, &t, x);
            }
            ("concat", []) => match item_of(x) {
                Some(y) => self.same(&Ty::Vec(Box::new(y)), out),
                None => return !has_slots(x),
            },
            ("split_at" | "split_at_mut", [n]) => {
                self.index(n);
                self.same(&Ty::Tuple(vec![list.clone(), list]), out);
            }
            ("split_off", [n]) => {
                self.index(n);
                self.same(r, out);
            }
            ("split_first" | "split_last", []) => {
                self.same(&option(&Ty::Tuple(vec![x.clone(), list])), out)
            }
            ("chunks" | "chunks_exact" | "rchunks" | "windows" | "chunks_mut", [n]) => {
                self.index(n);
                self.same(&iter(&list), out);
            }
            ("split" | "chunk_by", [f]) => {
                let given = if name == "split" { 1 } else { 2 };
                self.callback(f, &vec![x.clone(); given]);
                self.same(&iter(&list), out);
            }
            ("binary_search", [a]) => {
                self.into(a, x, true);
                self.mark(out, solve::INT | solve::LENGTH);
            }
            ("partition_point" | "binary_search_by", [f]) => {
                self.callback(f, &[x.clone()]);
                self.mark(out, solve::INT | solve::LENGTH);
            }
            ("binary_search_by_key", [b, f]) => {
                let t = self.callback(f, &[x.clone()]);
                self.into(b, &t, true);
                self.mark(out, solve::INT | solve::LENGTH);
            }
            ("sort_by" | "sort_unstable_by" | "dedup_by", [f]) => {
                self.callback(f, &[x.clone(), x.clone()]);
            }
            (
                "sort_by_key"
                | "sort_unstable_by_key"
                | "sort_by_cached_key"
                | "retain"
                | "retain_mut"
                | "dedup_by_key"
                | "is_sorted_by_key",
                [f],
            ) => {
                self.callback(f, &[x.clone()]);
            }
            (
                "starts_with" | "ends_with" | "copy_from_slice" | "clone_from_slice" | "is_subset"
                | "is_superset" | "is_disjoint" | "eq" | "ne" | "cmp" | "partial_cmp",
                [a],
            ) => {
                let t = self.expr(a);
                self.gives(a, &t, x);
            }
            ("union" | "intersection" | "difference" | "symmetric_difference", [a]) => {
                let t = self.expr(a);
                self.same(&t, r);
                self.same(&iter(x), out);
            }
            _ => return false,
        }
        true
    }

    // --- iterators -----------------------------------------------------------------------------

    fn iter_method(&mut self, name: &str, x: &Ty, args: &[ast::Expr], out: &Ty) -> bool {
        let one = std::slice::from_ref(x);
        match (name, args) {
            (_, []) if SAME.contains(&name) => self.same(&iter(x), out),
            ("iter" | "into_iter", []) => self.same(&iter(x), out),
            ("map", [f]) => {
                let t = self.callback(f, one);
                self.same(&iter(&t), out);
            }
            ("filter" | "inspect" | "take_while" | "skip_while", [f]) => {
                self.callback(f, one);
                self.same(&iter(x), out);
            }
            ("filter_map" | "map_while" | "flat_map", [f]) => {
                let t = self.callback(f, one);
                match (item_of(&t), out) {
                    (Some(y), Ty::Iter(o)) => self.same(&y, o),
                    _ => {
                        self.pin(&t);
                        self.pin(out);
                    }
                }
            }
            ("flatten", []) => match (item_of(x), out) {
                (Some(y), Ty::Iter(o)) => self.same(&y, o),
                _ => return false,
            },
            ("enumerate", []) => {
                let Ty::Iter(o) = out else { return false };
                let Ty::Tuple(ts) = &**o else { return false };
                let [i, y] = &ts[..] else { return false };
                self.mark(i, solve::INT | solve::LENGTH);
                self.same(x, y);
            }
            ("zip", [a]) => {
                let Ty::Iter(o) = out else { return false };
                let Ty::Tuple(ts) = &**o else { return false };
                let [l, r] = &ts[..] else { return false };
                self.same(x, l);
                let t = self.expr(a);
                self.gives(a, &t, r);
            }
            ("chain", [a]) => {
                let t = self.expr(a);
                self.gives(a, &t, x);
                self.same(&iter(x), out);
            }
            ("skip" | "take" | "step_by", [n]) => {
                self.index(n);
                self.same(&iter(x), out);
            }
            ("nth", [n]) => {
                self.index(n);
                self.same(&option(x), out);
            }
            ("max" | "min" | "last" | "next" | "next_back" | "peek" | "peek_mut", []) => {
                self.same(&option(x), out)
            }
            ("max_by_key" | "min_by_key" | "find" | "rfind" | "next_if", [f]) => {
                self.callback(f, one);
                self.same(&option(x), out);
            }
            ("next_if_eq", [a]) => {
                self.into(a, x, true);
                self.same(&option(x), out);
            }
            ("max_by" | "min_by", [f]) => {
                self.callback(f, &[x.clone(), x.clone()]);
                self.same(&option(x), out);
            }
            ("reduce", [f]) => {
                let t = self.callback(f, &[x.clone(), x.clone()]);
                self.same(&t, x);
                self.same(&option(x), out);
            }
            ("find_map", [f]) => {
                let t = self.callback(f, one);
                self.same(&t, out);
            }
            ("any" | "all" | "for_each", [f]) => {
                self.callback(f, one);
            }
            ("position" | "rposition", [f]) => {
                self.callback(f, one);
                self.mark(out, solve::INT | solve::LENGTH);
            }
            ("sum" | "product", []) => match (x.strip_refs(), out) {
                (Ty::Slot(a), Ty::Slot(o)) => {
                    self.slots.mark(*o, solve::GROWS);
                    self.link(*a, *o, Link::Part);
                    self.slots.summed.push(*a);
                }
                // Java adds up the `Result`s themselves: items and total are one type.
                (Ty::Result(a, _), Ty::Result(o, _)) | (Ty::Option(a), Ty::Option(o)) => {
                    if let Ty::Slot(o) = o.strip_refs() {
                        self.slots.mark(*o, solve::GROWS);
                    }
                    self.same(a, o);
                }
                _ => {
                    self.pin(x);
                    self.pin(out);
                }
            },
            ("fold" | "rfold", [init, f]) => {
                let acc = match out {
                    Ty::Slot(s) => {
                        // The lambda's own accumulator is a boxed one.
                        self.slots.mark(*s, solve::BOXED);
                        out.clone()
                    }
                    t => t.clone(),
                };
                self.into(init, &acc, true);
                let t = self.callback(f, &[acc.clone(), x.clone()]);
                self.same(&t, &acc);
            }
            ("scan", [init, f]) => {
                let t = self.expr(f);
                let Ty::Fn { params, ret } = t.strip_refs() else {
                    return false;
                };
                let [state, y] = &params[..] else {
                    return false;
                };
                self.into(init, &state.strip_refs().clone(), true);
                self.same(y, x);
                match (&**ret, out) {
                    (Ty::Option(a), Ty::Iter(b)) => self.same(a, b),
                    _ => return false,
                }
            }
            ("collect", []) => self.collect(x, out),
            ("partition", [f]) => {
                self.callback(f, one);
                let Ty::Tuple(ts) = out else { return false };
                ts.iter().for_each(|t| self.collect(x, t));
            }
            ("unzip", []) => {
                let (Ty::Tuple(xs), Ty::Tuple(ts)) = (x.strip_refs(), out) else {
                    return false;
                };
                for (x, t) in xs.iter().zip(ts) {
                    self.collect(x, t);
                }
            }
            ("cmp" | "partial_cmp" | "eq" | "ne" | "lt" | "le" | "gt" | "ge", [a]) => {
                let t = self.expr(a);
                self.gives(a, &t, x);
            }
            _ => return false,
        }
        true
    }

    // --- functions -----------------------------------------------------------------------------

    pub fn std_call(&mut self, e: &ast::Expr, f: Function, args: &[ast::Expr]) -> Ty {
        let name = f.name(self.db).as_str().to_string();
        // `usize::pow(a, 2)`, `Iterator::sum(it)`.
        if let ([recv, rest @ ..], true) = (args, f.has_self_param(self.db)) {
            return self.std_method(e, &name, recv, rest, Some(f));
        }
        let out = self.shape_of(e);
        match (name.as_str(), args) {
            ("min" | "max", [a, b]) => match &out {
                Ty::Slot(o) => {
                    let (x, y) = (self.expr(a), self.expr(b));
                    for t in [&x, &y] {
                        if let Ty::Slot(s) = t.strip_refs() {
                            self.link(*s, *o, Link::Keep);
                        }
                    }
                    self.compared(a, &x, b, &y);
                }
                _ => {
                    for a in args {
                        let t = self.expr(a);
                        self.same(&t, &out);
                    }
                }
            },
            ("swap", [a, b]) => {
                let (x, y) = (self.expr(a), self.expr(b));
                self.same(&x, &y);
            }
            ("take", [a]) => {
                let t = self.expr(a);
                self.same(&t, &out);
            }
            ("replace", [a, v]) => {
                let t = self.expr(a);
                self.into(v, &t.strip_refs().clone(), true);
                self.same(&t, &out);
            }
            ("new", [a]) if has_slots(&out) => self.into(a, &out, true),
            ("new" | "default" | "empty", []) => {}
            ("with_capacity", [n]) => self.index(n),
            ("from" | "from_iter", [a]) => {
                let t = self.expr(a);
                match (&out, t.strip_refs()) {
                    (Ty::Slot(_), _) => {}
                    (Ty::Str, _) => self.pin(&t),
                    (_, t) if item_of(&out).is_some() => {
                        let item = item_of(t).unwrap_or_else(|| t.clone());
                        self.collect(&item, &out);
                    }
                    (_, t) => self.same(t, &out),
                }
            }
            ("try_from", [a]) => {
                self.expr(a);
                let full = matches!(self.raw(a).strip_refs(), Ty::Int(Int::U64));
                let bits = if full { solve::BITS } else { 0 };
                self.mark(&out, solve::PARSED | solve::SOURCE | bits);
            }
            ("once" | "repeat", [a]) => match &out {
                Ty::Iter(x) => self.into(a, x, true),
                _ => self.lose(a),
            },
            ("repeat_n", [a, n]) => {
                if let Ty::Iter(x) = &out {
                    self.into(a, x, true);
                }
                self.index(n);
            }
            ("from_fn", [f]) if let Ty::Vec(x) = &out => {
                let at = Ty::Slot(self.slots.add(solve::INT | solve::LENGTH));
                let t = self.callback(f, &[at]);
                self.same(&t, x);
            }
            ("from_fn", [f]) if let Ty::Iter(x) = &out => {
                let t = self.callback(f, &[]);
                self.same(&t, &option(x));
            }
            ("successors", [a, f]) if let Ty::Iter(x) = &out => {
                let t = self.expr(a);
                self.same(&t, &option(x));
                let t = self.callback(f, &[(**x).clone()]);
                self.same(&t, &option(x));
            }
            ("zip", [a, b]) if let Ty::Iter(x) = &out => {
                let Ty::Tuple(ts) = &**x else { return out };
                for (a, x) in args.iter().zip(ts) {
                    let t = self.expr(a);
                    self.gives(a, &t, x);
                }
                let _ = b;
            }
            ("spawn", [f]) => {
                let t = self.callback(f, &[]);
                if let Ty::Adt { args, .. } = &out
                    && let [x] = &args[..]
                {
                    self.same(&t, x);
                }
            }
            ("channel" | "sync_channel", _) => {
                args.iter().for_each(|a| self.index(a));
                if let Ty::Tuple(ts) = &out
                    && let [Ty::Adt { args: a, .. }, Ty::Adt { args: b, .. }] = &ts[..]
                {
                    for (x, y) in a.iter().zip(b) {
                        self.same(x, y);
                    }
                }
            }
            ("drop", [a]) => {
                self.expr(a);
            }
            _ => {
                self.unknown_args(args, Some(f), false);
                self.mark(&out, solve::INT | solve::LENGTH);
            }
        }
        out
    }
}
