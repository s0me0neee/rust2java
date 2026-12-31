// Std library calls, methods, paths and constructors -> Java standard library.

use ra_ap_hir::ModuleDef;
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasArgList};

use super::{Cx, expr, traits};
use crate::emit::render_expr as render;
use crate::jir::{Expr, LambdaBody, Stmt, StmtKind};
use crate::ty::{Int, Ty};

pub(crate) mod any;
mod arrays;
pub(crate) mod big;
pub(crate) mod coll;
mod fs;
pub mod io;
mod mem;
pub(crate) mod num;
mod option;
pub(crate) mod ptr;
pub(crate) mod sync;
pub(crate) mod text;

use coll::{
    entry_method, is_entry_recv, lower_deque_method, lower_heap_method, lower_map_method,
    lower_set_method, lower_vec_method,
};
use io::{duration_method, fs_read, fs_write, is_stdin, is_stdout, stdio_method};
use mem::{mem_replace, mem_swap, ref_inner};
use num::{conditional, lower_float_method, lower_int_method, lower_ordering_method};
pub(crate) use option::guarded_some;
use option::{lower_option_method, lower_result_method};
pub(crate) use text::{ESC_HELPER, STR_MATCH_HELPERS};
use text::{lower_small_method, lower_str_method};

pub use coll::{
    lower_array_expr, lower_entry_assign, lower_repeat, lower_slice_range, lower_slot_assign,
};
pub(crate) use io::{
    bytes_stream, is_io_target, is_reader_source, lines_stream, output_handle, write_status,
};
pub(crate) use num::{
    arith, as_int, compare_expr, fit, num_cast, plain_cut, signum, unsigned_arith,
    unsigned_display, unsigned_literal, unsigned_string,
};

type StdFnHook = fn(&mut Cx, &ast::CallExpr, &str, &Ty, &mut Vec<Stmt>) -> Option<Expr>;
type StdMethodHook = fn(&mut Cx, &ast::MethodCallExpr, &Ty, &str, &mut Vec<Stmt>) -> Option<Expr>;

// ---- small helpers ---------------------------------------------------------------------------

fn arg_asts(c: &impl HasArgList) -> Vec<ast::Expr> {
    c.arg_list()
        .map(|al| al.args().collect())
        .unwrap_or_default()
}

fn method_name(m: &ast::MethodCallExpr) -> String {
    m.name_ref()
        .map(|n| n.text().to_string())
        .unwrap_or_default()
}

fn opt_of(v: Expr) -> Expr {
    Expr::call(Expr::raw("Optional"), "of", vec![v])
}

fn opt_empty(inner: Option<&Ty>) -> Expr {
    match inner {
        Some(t) if t.is_nameable() => Expr::raw(format!("Optional.<{}>empty()", t.boxed())),
        _ => Expr::raw("Optional.empty()"),
    }
}

fn opt_inner(ty: &Ty) -> Option<Ty> {
    match ty.strip_refs() {
        Ty::Option(t) => Some((**t).clone()),
        _ => None,
    }
}

fn optional(cond: Expr, value: Expr, ret: &Ty) -> Expr {
    let inner = opt_inner(ret);
    Expr::Ternary(
        Box::new(cond),
        Box::new(opt_of(value)),
        Box::new(opt_empty(inner.as_ref())),
    )
}

fn narrow(v: Expr, i: Int) -> Expr {
    num::fit(v, i)
}

pub(crate) fn push_local(
    cx: &mut Cx,
    line: u32,
    ty: String,
    init: Option<Expr>,
    out: &mut Vec<Stmt>,
    base: &str,
) -> String {
    let name = cx.fresh(base);
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty,
            name: name.clone(),
            init,
        },
    ));
    name
}

pub(super) fn push_raw(out: &mut Vec<Stmt>, line: u32, text: String) {
    out.push(Stmt::new(line, StmtKind::Raw(text)));
}

// `if (cond) place = value;`: a conditional write back to the receiver's place.
fn assign_if(
    cx: &mut Cx,
    place: &ast::Expr,
    cond: &str,
    value: Expr,
    line: u32,
    out: &mut Vec<Stmt>,
) {
    let assign = expr::place_assign(cx, place, "=", value, out);
    push_raw(out, line, format!("if ({cond}) {};", render(&assign)));
}

// `Optional<T>` for a local holding the receiver Option's value.
fn opt_local_ty(cx: &Cx, recv: &ast::Expr) -> String {
    match option::opt_inner_of(cx, recv) {
        Some(t) => format!("Optional<{}>", t.boxed()),
        None => "Optional<Object>".into(),
    }
}

// Re-evaluating `e` must be safe and cheap; otherwise bind it to a temporary on this line.
pub(crate) fn simple(cx: &mut Cx, e: Expr, ty: &Ty, line: u32, out: &mut Vec<Stmt>) -> Expr {
    if is_simple(&e) || (cx.lambda_depth > 0 && !cx.hoist_in_lambda) {
        return e;
    }
    let hint = super::expr_hint(&e).unwrap_or_else(|| "tmp".into());
    let name = push_local(cx, line, super::stmt::decl_type(ty), Some(e), out, &hint);
    Expr::name(name)
}

pub(super) fn is_simple(e: &Expr) -> bool {
    match e {
        Expr::Name(_) => true,
        // `this.src`, `p.pos`: reading a field twice is as cheap and pure as reading a local.
        Expr::Field(base, _) => is_simple(base),
        Expr::Raw(s) => {
            s.starts_with('"')
                || s.starts_with('\'')
                || s.chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '[' | ']'))
        }
        Expr::Call {
            recv: Some(r),
            name,
            args,
        } => {
            matches!(&**r, Expr::Raw(t) if t == "Optional")
                && name == "of"
                && args.len() == 1
                && is_simple(&args[0])
        }
        _ => false,
    }
}

fn consumed_by(cx: &Cx, e: &ast::Expr) -> Option<String> {
    let parent = e.syntax().parent()?;
    // Simple mode: `?` hands over the Ok value like `unwrap`.
    if crate::mode::throws() && ast::TryExpr::can_cast(parent.kind()) {
        return Some("unwrap".into());
    }
    let mc = ast::MethodCallExpr::cast(parent)?;
    let is_recv = mc
        .receiver()
        .is_some_and(|r| r.syntax().text_range() == e.syntax().text_range());
    if is_recv {
        mc.name_ref().map(|n| n.text().to_string())
    } else {
        let _ = cx;
        None
    }
}

fn discarded(m: &ast::MethodCallExpr) -> bool {
    m.syntax()
        .parent()
        .is_some_and(|p| ast::ExprStmt::can_cast(p.kind()))
}

fn result_java(ret: &Ty) -> String {
    match ret.strip_refs() {
        Ty::Result(t, e) => format!("Result<{}, {}>", t.boxed(), e.boxed()),
        _ => "Result<Object, Object>".into(),
    }
}

fn wrap_ok(cx: &mut Cx, line: u32, ret: &Ty, value: Expr, out: &mut Vec<Stmt>) -> Expr {
    cx.needs_result = true;
    let ty = result_java(ret);
    let name = push_local(
        cx,
        line,
        ty,
        Some(Expr::New {
            ty: "Ok<>".into(),
            args: vec![value],
        }),
        out,
        "res",
    );
    Expr::name(name)
}

fn wrap_try_ok(
    cx: &mut Cx,
    line: u32,
    ret: &Ty,
    value: Expr,
    catch: &str,
    out: &mut Vec<Stmt>,
) -> Expr {
    cx.needs_result = true;
    let ty = result_java(ret);
    let name = cx.fresh("res");
    let ex = cx.fresh("ex");
    push_raw(
        out,
        line,
        format!(
            "{ty} {name}; try {{ {name} = new Ok<>({}); }} catch ({catch} {ex}) {{ {name} = new Err<>({ex}); }}",
            render(&value)
        ),
    );
    Expr::name(name)
}

// `new TreeSet<>(cmp)` / `new TreeMap<>(cmp)` when the key needs a comparator for Rust's `Ord`.
pub(crate) fn ordered_new(cx: &mut Cx, ty: &Ty) -> Option<Expr> {
    let (class, key) = match ty.strip_refs() {
        Ty::Set { ordered: true, t } => ("TreeSet<>", t),
        Ty::Map {
            ordered: true, k, ..
        } => ("TreeMap<>", k),
        _ => return None,
    };
    let cmp = coll::ord_comparator(cx, key)?;
    Some(Expr::New {
        ty: class.into(),
        args: vec![Expr::raw(cmp)],
    })
}

// A set/map filled from a list (of pairs, for a map); later duplicate keys win, as in Rust.
fn ordered_from(cx: &mut Cx, src: Expr, ty: &Ty) -> Expr {
    collect_into(cx, Expr::call(src, "stream", vec![]), ty)
}

// `stream.collect(..)` into the Java collection for `ty` (`X::from_iter` / `From` conversions).
fn collect_into(cx: &mut Cx, stream: Expr, ty: &Ty) -> Expr {
    let new = match ordered_new(cx, ty) {
        Some(e) => format!("() -> {}", render(&e)),
        None => match ty.strip_refs() {
            Ty::Map { ordered, .. } | Ty::Set { ordered, .. } => {
                let kind = if matches!(ty.strip_refs(), Ty::Map { .. }) {
                    "Map"
                } else {
                    "Set"
                };
                format!("{}{kind}::new", if *ordered { "Tree" } else { "Hash" })
            }
            Ty::Deque(_) => "ArrayDeque::new".into(),
            _ => "ArrayList::new".into(),
        },
    };
    let collector = match ty.strip_refs() {
        Ty::Map { .. } => {
            let (a, b) = (cx.fresh("a"), cx.fresh("b"));
            format!(
                "Collectors.toMap(Map.Entry::getKey, Map.Entry::getValue, ({a}, {b}) -> {b}, {new})"
            )
        }
        _ => format!("Collectors.toCollection({new})"),
    };
    Expr::call(stream, "collect", vec![Expr::raw(collector)])
}

fn clone_expr(e: Expr, ty: &Ty) -> Expr {
    let new = |t: &str, e: Expr| Expr::New {
        ty: t.into(),
        args: vec![e],
    };
    match ty.strip_refs() {
        Ty::Vec(_) => new("ArrayList<>", e),
        Ty::Set { ordered, .. } => new(if *ordered { "TreeSet<>" } else { "HashSet<>" }, e),
        Ty::Map { ordered, .. } => new(if *ordered { "TreeMap<>" } else { "HashMap<>" }, e),
        Ty::Deque(_) => new("ArrayDeque<>", e),
        Ty::Heap(_) => new("PriorityQueue<>", e),
        Ty::Adt { .. } => Expr::call(e, "clone", vec![]),
        _ => e,
    }
}

// The type of a call's first argument.
fn arg_type<'db>(cx: &Cx<'_, 'db>, c: &ast::CallExpr) -> Option<ra_ap_hir::Type<'db>> {
    let first = c.arg_list()?.args().next()?;
    Some(cx.sema.type_of_expr(&first)?.original)
}

// Zero value for `Default::default` / `unwrap_or_default` / `or_default`.
fn default_value_cx(cx: &mut Cx, ty: &Ty) -> Expr {
    Expr::raw(crate::lower::items::default_value(cx, ty))
}

// Declares (once) the shared stdin reader on the file's last line.
pub fn need_stdin(cx: &mut Cx) {
    if cx.shared.package.is_some() && !cx.is_root {
        crate::lower::shared::import_from_main(cx, "STDIN");
        cx.import("java.io.*");
        return;
    }
    let decl = if cx.stdin_lines {
        "static final BufferedReader STDIN = new BufferedReader(new InputStreamReader(System.in));"
    } else {
        "static final InputStream STDIN = new BufferedInputStream(System.in);"
    };
    if !cx.stdin_hoisted && !cx.file_trailer.iter().any(|t| t.contains("STDIN")) {
        cx.import("java.io.*");
        cx.file_trailer.push(decl.into());
    }
}

// `v.into()` for a `v` that is already lowered.
pub fn into_value(cx: &mut Cx, node: &SyntaxNode, v: Expr, from: &Ty, to: &Ty) -> Expr {
    let (f, t) = (from.strip_refs(), to.strip_refs());
    if f == t {
        return v;
    }
    if let Ty::Big(_) = t
        && let Some(e) = big::cast(cx, from, to, v.clone())
    {
        return e;
    }
    if let Some(e) = num::num_from(from, to, v.clone()) {
        return e;
    }
    match (f, t) {
        (Ty::Char | Ty::Param(_), Ty::Str) => Expr::call(Expr::raw("String"), "valueOf", vec![v]),
        // A generic number is boxed as its own type.
        (Ty::Param(_), Ty::F64) => {
            let number = Expr::Cast("Number".into(), Box::new(v));
            Expr::call(number, "doubleValue", vec![])
        }
        (_, Ty::Option(inner)) if inner.strip_refs() == f => opt_of(v),
        (_, Ty::Adt { java, .. }) if !matches!(f, Ty::Param(_)) => {
            let (v, from) = match crate::lower::into_params::from_takes(cx, from, java) {
                Some(taken) => (into_value(cx, node, v, from, &taken), taken),
                None => (v, from.clone()),
            };
            let method = crate::lower::conversions::name(cx, "from", t, &from);
            Expr::static_call(format!("{java}.{method}"), vec![v])
        }
        (Ty::Vec(a), Ty::Vec(b)) => {
            let f = into_each(cx, node, a, b);
            // `vec![1, 2]` has no other reader.
            let v = match v {
                Expr::New { ty, mut args } if ty == "ArrayList<>" && args.len() == 1 => {
                    args.remove(0)
                }
                v => v,
            };
            let items = Expr::call(Expr::call(v, "stream", vec![]), "map", vec![f]);
            let list = Expr::call(items, "toList", vec![]);
            // Only an owned `Vec` can be changed.
            match to {
                Ty::Ref { .. } => list,
                _ => Expr::New {
                    ty: "ArrayList<>".into(),
                    args: vec![list],
                },
            }
        }
        (Ty::Option(_), Ty::Option(_)) if matches!(&v, Expr::Raw(s) if s.ends_with("empty()")) => v,
        (Ty::Option(a), Ty::Option(b)) => {
            let f = into_each(cx, node, a, b);
            Expr::call(v, "map", vec![f])
        }
        _ => cx.unsupported(node, "this `into()`"),
    }
}

// The type `e.into()` converts from, keeping apart `&str` and `String`.
pub fn source_of(cx: &Cx, e: &ast::Expr) -> Option<Ty> {
    let ty = cx.sema.type_of_expr(e)?.original;
    let ty = crate::lower::conversions::source_ty(cx, &ty);
    matches!(&ty, Ty::Ref { inner, .. } if **inner == Ty::Str).then_some(ty)
}

fn into_each(cx: &mut Cx, node: &SyntaxNode, from: &Ty, to: &Ty) -> Expr {
    // Held while the body is lowered: a nested list has a lambda of its own.
    let x = cx.fresh_param("x");
    if matches!(to.strip_refs(), Ty::Adt { .. }) {
        crate::lower::conversions::name_of(cx, node, to, from);
    }
    let body = into_value(cx, node, Expr::name(&x), from, to);
    cx.release_param(&x);
    Expr::Lambda {
        params: vec![x],
        body: LambdaBody::Expr(Box::new(body)),
    }
}

// `v` as the argument of an `impl Into<..>` parameter: Java widens numbers by itself.
pub fn into_param(cx: &mut Cx, node: &SyntaxNode, v: Expr, from: &Ty, to: &Ty) -> Expr {
    match (into_value(cx, node, v, from, to), from.strip_refs()) {
        (Expr::Cast(_, inner), Ty::Int(_) | Ty::F32) => *inner,
        (e, _) => e,
    }
}

// ---- std free functions ----------------------------------------------------------------------

// `std::iter` sources: `repeat`, `once`, `empty`, `from_fn`, `repeat_with`, `successors`.
fn iter_fn(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let fn_name = key.rsplit("::").next().unwrap_or(key);
    // `Sum::sum(it)` / `Product::product(it)`: the iterator's own `sum()` / `product()`.
    if matches!(fn_name, "sum" | "product")
        && let Some(a) = c.arg_list().and_then(|l| l.args().next())
        && let aty = cx.ty(&a)
        && matches!(aty, Ty::Iter(_))
    {
        let src = super::iter::into_stream(expr::lower_expr(cx, &a, out), &aty);
        return Some(super::iter::lower_sum_product(
            cx,
            c.syntax(),
            fn_name == "product",
            src,
            ret,
        ));
    }
    let Ty::Iter(item) = ret else { return None };
    let t = item.boxed();
    let stream = || Expr::raw("Stream");
    let streams = |cx: &mut Cx, out: &mut Vec<Stmt>| -> Vec<Expr> {
        c.arg_list()
            .map(|l| {
                l.args()
                    .map(|a| {
                        let aty = cx.ty(&a);
                        super::iter::into_stream(expr::lower_expr(cx, &a, out), &aty)
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(match key {
        "empty::empty" => Expr::raw(format!("Stream.<{t}>empty()")),
        "once::once" => Expr::call(stream(), "of", expr::call_args(cx, c, out)),
        // `iter::chain(a, b)` / `iter::zip(a, b)` are the methods on `a.into_iter()`.
        _ if fn_name == "chain" => Expr::call(stream(), "concat", streams(cx, out)),
        _ if fn_name == "zip" => {
            let mut s = streams(cx, out).into_iter();
            let (a, b) = (s.next()?, s.next()?);
            let (ia, ib) = (cx.fresh("a"), cx.fresh("b"));
            push_raw(
                out,
                line,
                format!(
                    "Iterator<{}> {ia} = {}.iterator();",
                    match item.as_ref() {
                        Ty::Tuple(p) => p[0].boxed(),
                        _ => "Object".into(),
                    },
                    render(&a)
                ),
            );
            push_raw(
                out,
                line,
                format!(
                    "Iterator<{}> {ib} = {}.iterator();",
                    match item.as_ref() {
                        Ty::Tuple(p) => p[1].boxed(),
                        _ => "Object".into(),
                    },
                    render(&b)
                ),
            );
            lambda_params!(cx; x);
            let pair = expr::tuple_expr(
                cx,
                item,
                vec![
                    Expr::raw(format!("{ia}.next()")),
                    Expr::raw(format!("{ib}.next()")),
                ],
            );
            Expr::raw(format!(
                "Stream.generate(() -> 0).takeWhile({x} -> {ia}.hasNext() && {ib}.hasNext()).map({x} -> {})",
                render(&pair)
            ))
        }
        // UTF-16 units back to chars; a lone surrogate is an error holding its code.
        _ if fn_name == "decode_utf16" => {
            cx.needs_result = true;
            let src = streams(cx, out).into_iter().next()?;
            let (u, ch) = (cx.fresh_param("u"), cx.fresh("ch"));
            cx.release_param(&u);
            Expr::call(
                src,
                &format!("<{t}>map"),
                vec![Expr::raw(format!(
                    "{u} -> {{ char {ch} = (char) ((Number) {u}).intValue(); return Character.isSurrogate({ch}) ? new Err<>((int) {ch}) : new Ok<>({ch}); }}"
                ))],
            )
        }
        // Lazy and called once.
        _ if fn_name == "once_with" => {
            let f = expr::call_args(cx, c, out).into_iter().next()?;
            Expr::call(
                Expr::call(stream(), &format!("<{t}>generate"), vec![f]),
                "limit",
                vec![Expr::raw("1")],
            )
        }
        _ if fn_name == "repeat_n" => {
            let mut args = expr::call_args(cx, c, out).into_iter();
            let (v, n) = (args.next()?, args.next()?);
            Expr::call(
                Expr::call(Expr::raw("Collections"), "nCopies", vec![n, v]),
                "stream",
                vec![],
            )
        }
        "repeat::repeat" => {
            let first = c.arg_list()?.args().next()?;
            let v = expr::lower_expr(cx, &first, out);
            // The supplier captures the value, so it must be a constant or a fresh final local.
            let v = if matches!(first, ast::Expr::Literal(_)) {
                v
            } else {
                let tmp = cx.fresh("item");
                out.push(Stmt::new(
                    line,
                    StmtKind::Local {
                        ty: crate::lower::stmt::decl_type(item),
                        name: tmp.clone(),
                        init: Some(v),
                    },
                ));
                Expr::name(tmp)
            };
            let v = match arg_type(cx, c) {
                Some(t) => super::copies::copy_part(cx, v, &t),
                None => v,
            };
            Expr::call(
                stream(),
                "generate",
                vec![Expr::Lambda {
                    params: vec![],
                    body: LambdaBody::Expr(Box::new(v)),
                }],
            )
        }
        // Explicit type arguments: a block lambda's `Optional.empty()` branch infers `? extends Object`.
        "repeat_with::repeat_with" => Expr::call(
            stream(),
            &format!("<{t}>generate"),
            expr::call_args(cx, c, out),
        ),
        "from_fn::from_fn" => {
            let f = expr::call_args(cx, c, out).into_iter().next()?;
            let generated = Expr::call(stream(), &format!("<Optional<{t}>>generate"), vec![f]);
            let present = Expr::call(
                generated,
                "takeWhile",
                vec![Expr::raw("Optional::isPresent")],
            );
            Expr::call(present, "map", vec![Expr::raw("Optional::get")])
        }
        "successors::successors" => {
            let mut args = expr::call_args(cx, c, out).into_iter();
            let (first, f) = (args.next()?, args.next()?);
            lambda_params!(cx; o);
            let step = Expr::Lambda {
                params: vec![o.clone()],
                body: LambdaBody::Expr(Box::new(Expr::call(Expr::name(o), "flatMap", vec![f]))),
            };
            let it = Expr::call(
                stream(),
                "iterate",
                vec![first, Expr::raw("Optional::isPresent"), step],
            );
            Expr::call(it, "map", vec![Expr::raw("Optional::get")])
        }
        _ => return None,
    })
}

// A hook that declines may have lowered an argument first: what that hoisted must not run twice.
pub(super) fn attempt(
    cx: &mut Cx,
    out: &mut Vec<Stmt>,
    hook: impl FnOnce(&mut Cx, &mut Vec<Stmt>) -> Option<Expr>,
) -> Option<Expr> {
    let marks = (out.len(), cx.write_backs.len());
    let e = hook(cx, out);
    if e.is_none() {
        out.truncate(marks.0);
        cx.write_backs.truncate(marks.1);
    }
    e
}

pub fn lower_std_fn_call(cx: &mut Cx, c: &ast::CallExpr, key: &str, out: &mut Vec<Stmt>) -> Expr {
    let line = cx.line(c.syntax());
    let ret = cx.ty(&ast::Expr::CallExpr(c.clone()));
    // Per-area hooks first; each returns None without lowering anything when the key isn't its own.
    let hooks: [StdFnHook; 9] = [
        sync::fn_call,
        fs::fn_call,
        text::fn_call,
        num::fn_call,
        option::fn_call,
        coll::fn_call,
        io::fn_call,
        mem::fn_call,
        ptr::fn_call,
    ];
    for hook in hooks {
        if let Some(e) = attempt(cx, out, |cx, out| hook(cx, c, key, &ret, out)) {
            return e;
        }
    }
    if let Some(e) = attempt(cx, out, |cx, out| iter_fn(cx, c, key, &ret, line, out)) {
        return e;
    }
    match key {
        "mem::swap" => return mem_swap(cx, c, out),
        // A `&[T]` is only read.
        "raw::from_ref" | "array::from_ref" => {
            let one = expr::call_args(cx, c, out);
            return Expr::call(Expr::raw("List"), "of", one);
        }
        "mem::replace" => return mem_replace(cx, c, &ret, false, out),
        "mem::take" => return mem_replace(cx, c, &ret, true, out),
        "f64::from_bits" | "f32::from_bits" => {
            let bits = expr::call_args(cx, c, out)
                .pop()
                .unwrap_or_else(|| Expr::raw("0"));
            return if key == "f64::from_bits" {
                Expr::call(Expr::raw("Double"), "longBitsToDouble", vec![bits])
            } else {
                Expr::call(Expr::raw("Float"), "intBitsToFloat", vec![as_int(cx, bits)])
            };
        }
        "OnceCell::new" => return Expr::raw("Optional.empty()"),
        // Storage for `format_into`, which Java's `String.valueOf` doesn't need.
        "NumBuffer::new" => return Expr::raw("new Object()"),
        "OnceCell::from" => {
            let v = expr::call_args(cx, c, out)
                .pop()
                .unwrap_or_else(|| Expr::raw("null"));
            return Expr::call(Expr::raw("Optional"), "of", vec![v]);
        }
        // `RangeInclusive::new(a, b)` is `a..=b`.
        "RangeInclusive::new" => {
            let mut args = expr::call_args(cx, c, out).into_iter();
            let (a, b) = (
                args.next().unwrap_or(Expr::raw("0")),
                args.next().unwrap_or(Expr::raw("0")),
            );
            return match &ret {
                Ty::Iter(t) => super::iter::range_stream(cx, t, a, b, true),
                _ => super::ranges::new(&ret, a, b),
            };
        }
        "identity" | "convert::identity" => {
            return expr::call_args(cx, c, out)
                .pop()
                .unwrap_or_else(|| Expr::raw("null"));
        }
        "mem::drop" | "mem::forget" => {
            // A dropped Sender/Receiver tells the other side (see `sync`).
            if key == "mem::drop"
                && let Some(a) = arg_asts(c).first()
                && matches!(cx.ty(a).strip_refs(), Ty::Adt { java, .. } if java == "Sender" || java == "Receiver")
            {
                let v = expr::lower_expr(cx, a, out);
                out.push(Stmt::new(
                    line,
                    StmtKind::Expr(Expr::call(v, "drop", vec![])),
                ));
                return Expr::raw("null");
            }
            let mut args = expr::call_args(cx, c, out);
            if let Some(v) = args.pop()
                && v.is_statement_expr()
            {
                out.push(Stmt::new(line, StmtKind::Expr(v)));
            }
            return Expr::raw("null");
        }
        "fs::read_to_string" => {
            let mut args = expr::call_args(cx, c, out);
            return fs_read(cx, c, &ret, args.remove(0), out);
        }
        "fs::write" => {
            let mut args = expr::call_args(cx, c, out);
            let contents = args.pop().unwrap_or_else(|| Expr::raw("null"));
            let path = args.pop().unwrap_or_else(|| Expr::raw("null"));
            return fs_write(cx, c, &ret, path, contents, out);
        }
        "io::stdin" | "stdio::stdin" => {
            need_stdin(cx);
            return Expr::raw("STDIN");
        }
        "io::stdout" | "stdio::stdout" => return Expr::raw("System.out"),
        "io::stderr" | "stdio::stderr" => return Expr::raw("System.err"),
        "env::args" | "env::args_os" => {
            if cx.is_root {
                cx.uses_args = true;
            } else {
                crate::lower::shared::import_from_main(cx, "ARGS");
            }
            return Expr::raw("Stream.concat(Stream.of(\"main\"), Arrays.stream(ARGS))");
        }
        "env::var" => {
            let args = expr::call_args(cx, c, out);
            let key = args.first().cloned().unwrap_or_else(|| Expr::str_lit(""));
            cx.needs_result = true;
            let ty = result_java(&ret);
            let name = cx.fresh("val");
            let res = cx.fresh("env");
            push_raw(
                out,
                line,
                format!(
                    "String {name} = System.getenv({}); {ty} {res}; if ({name} != null) {res} = new Ok<>({name}); else {res} = new Err<>(\"environment variable not found\");",
                    render(&key)
                ),
            );
            return Expr::name(res);
        }
        "env::var_os" => {
            let args = expr::call_args(cx, c, out);
            let key = args.first().cloned().unwrap_or_else(|| Expr::str_lit(""));
            let call = Expr::call(Expr::raw("System"), "getenv", vec![key]);
            return Expr::call(Expr::raw("Optional"), "ofNullable", vec![call]);
        }
        "Instant::now" => return Expr::raw("System.nanoTime()"),
        k if k.starts_with("Duration::") => {
            let args = expr::call_args(cx, c, out);
            if let Some(e) = io::duration_fn(cx, k, args) {
                return e;
            }
        }
        "process::id" => return Expr::raw("(int) ProcessHandle.current().pid()"),
        _ => {}
    }
    let args = expr::call_args(cx, c, out);
    let arg_asts = arg_asts(c);
    match key {
        "String::new" | "String::with_capacity" => Expr::str_lit(""),
        "String::from" | "ToString::to_string" | "ToOwned::to_owned" => {
            args.into_iter().next().unwrap_or_else(|| Expr::str_lit(""))
        }
        "String::from_utf8"
        | "String::from_utf8_lossy"
        | "String::from_utf8_unchecked"
        | "str::from_utf8"
        | "str::from_utf8_unchecked" => {
            let src = args.first().cloned().unwrap_or_else(|| Expr::raw("null"));
            let b = cx.fresh("b");
            let joined = Expr::raw(format!(
                "{}.stream().map({b} -> String.valueOf((char) (int) {b})).collect(Collectors.joining())",
                render(&src)
            ));
            // Only the checked forms have a `Result` to keep.
            let fallible = matches!(key, "String::from_utf8" | "str::from_utf8");
            if fallible
                && consumed_by(cx, &ast::Expr::CallExpr(c.clone()))
                    .as_deref()
                    .is_none_or(|u| !matches!(u, "unwrap" | "expect"))
            {
                return wrap_ok(cx, line, &ret, joined, out);
            }
            joined
        }
        // A receiver (`Vec::<i32>::new().iter()`) has no target type for the diamond.
        "Vec::new" | "Vec::with_capacity" => {
            let receiver = c
                .syntax()
                .parent()
                .and_then(ast::MethodCallExpr::cast)
                .and_then(|m| m.receiver())
                .is_some_and(|r| r.syntax() == c.syntax());
            let ty = match &ret {
                Ty::Vec(t) if receiver && t.is_nameable() => format!("ArrayList<{}>", t.boxed()),
                _ => "ArrayList<>".into(),
            };
            Expr::New { ty, args: vec![] }
        }
        // `Vec::from(&v[..])` duplicates the elements, `Vec::from(array)` moves them.
        "Vec::from" => {
            let of = arg_type(cx, c).filter(|t| t.is_reference());
            match of.map(|t| t.strip_references()) {
                Some(t) if super::copies::element(cx, &t).is_some() => {
                    super::copies::copy(cx, args[0].clone(), &t)
                }
                _ => Expr::New {
                    ty: "ArrayList<>".into(),
                    args: vec![args[0].clone()],
                },
            }
        }
        "HashSet::from_iter"
        | "BTreeSet::from_iter"
        | "HashMap::from_iter"
        | "BTreeMap::from_iter"
        | "VecDeque::from_iter" => collect_into(cx, args[0].clone(), &ret),
        "Vec::from_iter" | "Vec::collect" => Expr::call(
            args[0].clone(),
            "collect",
            vec![Expr::raw("Collectors.toCollection(ArrayList::new)")],
        ),
        "HashMap::new" | "HashMap::with_capacity" => Expr::New {
            ty: "HashMap<>".into(),
            args: vec![],
        },
        "BTreeMap::new" | "BTreeSet::new" if ordered_new(cx, &ret).is_some() => {
            ordered_new(cx, &ret).unwrap()
        }
        "BTreeMap::new" => Expr::New {
            ty: "TreeMap<>".into(),
            args: vec![],
        },
        "HashSet::new" | "HashSet::with_capacity" => Expr::New {
            ty: "HashSet<>".into(),
            args: vec![],
        },
        "BTreeSet::new" => Expr::New {
            ty: "TreeSet<>".into(),
            args: vec![],
        },
        "VecDeque::new" | "VecDeque::with_capacity" => Expr::New {
            ty: "ArrayDeque<>".into(),
            args: vec![],
        },
        "BinaryHeap::new" => {
            if heap_is_reverse(c) {
                Expr::New {
                    ty: "PriorityQueue<>".into(),
                    args: vec![],
                }
            } else {
                Expr::New {
                    ty: "PriorityQueue<>".into(),
                    args: vec![Expr::raw("Comparator.reverseOrder()")],
                }
            }
        }
        "BinaryHeap::from" => {
            let src = args[0].clone();
            if heap_is_reverse(c) {
                Expr::New {
                    ty: "PriorityQueue<>".into(),
                    args: vec![src],
                }
            } else {
                let name = push_local(
                    cx,
                    line,
                    "PriorityQueue<>".into(),
                    Some(Expr::New {
                        ty: "PriorityQueue<>".into(),
                        args: vec![Expr::raw("Comparator.reverseOrder()")],
                    }),
                    out,
                    "heap",
                );
                out.push(Stmt::new(
                    line,
                    StmtKind::Expr(Expr::call(Expr::name(name.clone()), "addAll", vec![src])),
                ));
                Expr::name(name)
            }
        }
        // Java can't produce a value from a type parameter (no static dispatch on `T`).
        // The `Supplier<T>` parameter the function was given for this type parameter.
        "Default::default" if matches!(ret.strip_refs(), Ty::Param(_)) => {
            let Ty::Param(p) = ret.strip_refs() else {
                unreachable!()
            };
            match cx
                .suppliers
                .get(&(p.clone(), super::generics::Need::Default))
                .cloned()
            {
                Some(java) => Expr::call(Expr::name(java), "get", vec![]),
                None => cx.unsupported(c.syntax(), "`T::default()` for a generic type parameter"),
            }
        }
        "Default::default" => default_value_cx(cx, &ret),
        k if k.ends_with("::default")
            && matches!(
                ret.strip_refs(),
                Ty::Vec(_)
                    | Ty::Deque(_)
                    | Ty::Heap(_)
                    | Ty::Set { .. }
                    | Ty::Map { .. }
                    | Ty::Str
                    | Ty::Option(_)
            ) =>
        {
            default_value_cx(cx, &ret)
        }
        "From::from" | "Into::into" => match ret.strip_refs() {
            Ty::Set { ordered: true, .. } | Ty::Map { ordered: true, .. }
                if ordered_new(cx, &ret).is_some() =>
            {
                ordered_from(cx, args[0].clone(), &ret)
            }
            Ty::Vec(_) | Ty::Set { .. } | Ty::Map { .. } | Ty::Deque(_) | Ty::Heap(_) => {
                clone_expr(args[0].clone(), &ret)
            }
            _ => args.into_iter().next().unwrap_or_else(|| Expr::raw("null")),
        },
        "Clone::clone" => {
            let a = args.into_iter().next().unwrap_or_else(|| Expr::raw("null"));
            match arg_type(cx, c).map(|t| t.strip_references()) {
                Some(t) if super::copies::deep(cx, &t) => super::copies::copy(cx, a, &t),
                _ => clone_expr(a, &ret),
            }
        }
        "Box::new" | "Rc::new" | "Arc::new" | "RefCell::new" | "Cell::new" | "Pin::new" => {
            args.into_iter().next().unwrap_or_else(|| Expr::raw("null"))
        }
        "cmp::min" | "cmp::max" => cmp_min_max(cx, key == "cmp::max", &arg_asts, args, line, out),
        // Equal values: `max_by` returns the second, `min_by` the first.
        "cmp::min_by" | "cmp::max_by" | "cmp::min_by_key" | "cmp::max_by_key"
            if args.len() == 3 =>
        {
            let ty = arg_asts
                .first()
                .map(|e| cx.ty(e))
                .unwrap_or(Ty::Other("?".into()));
            let mut it = args.into_iter();
            let (a, b, f) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
            let (a, b) = (simple(cx, a, &ty, line, out), simple(cx, b, &ty, line, out));
            let (ra, rb) = (render(&a), render(&b));
            let cmp = if key.ends_with("_key") {
                let kty = match arg_asts.get(2) {
                    Some(ast::Expr::ClosureExpr(c)) => c.body().map(|b| cx.ty(&b)),
                    _ => None,
                }
                .unwrap_or(Ty::Other("?".into()));
                let f = render(&Expr::Cast(
                    format!("Function<{}, {}>", ty.boxed(), kty.boxed()),
                    Box::new(f),
                ));
                coll::compare_call(
                    cx,
                    &kty,
                    &format!("({f}).apply({ra})"),
                    &format!("({f}).apply({rb})"),
                )
            } else {
                let f = render(&Expr::Cast(
                    format!("Comparator<{}>", ty.boxed()),
                    Box::new(f),
                ));
                format!("({f}).compare({ra}, {rb})")
            };
            let greater = Expr::raw(format!("{cmp} > 0"));
            if key.contains("max") {
                Expr::Ternary(Box::new(greater), Box::new(a), Box::new(b))
            } else {
                Expr::Ternary(Box::new(greater), Box::new(b), Box::new(a))
            }
        }
        "char::from_u32" => {
            let n = args.first().cloned().unwrap_or_else(|| Expr::raw("0"));
            // Surrogates (0xD800..=0xDFFF) are not `char`s in Rust.
            let surrogate = Expr::call(
                Expr::raw("Character"),
                "isSurrogate",
                vec![Expr::Cast("char".into(), Box::new(n.clone()))],
            );
            let cond = Expr::bin(
                Expr::bin(
                    Expr::bin(n.clone(), ">=", Expr::raw("0")),
                    "&&",
                    Expr::bin(n.clone(), "<=", Expr::raw("0xFFFF")),
                ),
                "&&",
                Expr::Unary("!", Box::new(surrogate)),
            );
            optional(cond, Expr::Cast("char".into(), Box::new(n)), &ret)
        }
        "char::from_u32_unchecked" => Expr::Cast(
            "char".into(),
            Box::new(args.first().cloned().unwrap_or_else(|| Expr::raw("0"))),
        ),
        "char::from_digit" => {
            let d = num::as_int(cx, args.first().cloned().unwrap_or_else(|| Expr::raw("0")));
            let d = simple(cx, d, &Ty::Int(Int::I32), line, out);
            let r = num::as_int(cx, args.get(1).cloned().unwrap_or_else(|| Expr::raw("10")));
            let r = simple(cx, r, &Ty::Int(Int::I32), line, out);
            let (ds, rs) = (render(&d), render(&r));
            Expr::raw(format!(
                "(Character.forDigit({ds}, {rs}) == '\\0' ? Optional.<Character>empty() : Optional.of(Character.forDigit({ds}, {rs})))"
            ))
        }
        "ExitCode::from" if let Some(code) = args.first() => code.clone(),
        "process::exit" => Expr::call(Expr::raw("System"), "exit", args),
        "thread::sleep" => {
            let ms = args.first().cloned().unwrap_or_else(|| Expr::raw("0"));
            let ex = cx.fresh("ex");
            push_raw(
                out,
                line,
                format!(
                    "try {{ Thread.sleep({}); }} catch (InterruptedException {ex}) {{ throw new RuntimeException({ex}); }}",
                    render(&ms)
                ),
            );
            Expr::raw("null")
        }
        k if k.contains("::from_str_radix") => from_str_radix(cx, c, k, &ret, args, out),
        k if k.ends_with("::from_be_bytes")
            || k.ends_with("::from_le_bytes")
            || k.ends_with("::from_ne_bytes") =>
        {
            let (owner, name) = k.split_once("::").unwrap_or_default();
            if let Some(i @ (Int::I128 | Int::U128)) = Int::from_name(owner)
                && let Some(bytes) = args.first().cloned()
            {
                return big::from_bytes(cx, i, name, bytes);
            }
            match args
                .into_iter()
                .next()
                .and_then(|b| num::from_bytes(cx, k, b))
            {
                Some(e) => e,
                None => cx.unsupported(c.syntax(), &format!("std function `{key}`")),
            }
        }
        _ => match primitive_method_call(cx, c, key, args, &ret, line, out) {
            Some(e) => e,
            None => {
                // As written: the resolved key names std's internal module (`functions::spawn`).
                let shown = c
                    .expr()
                    .map_or(key.to_string(), |e| e.syntax().text().to_string());
                cx.unsupported(c.syntax(), &format!("std function `{shown}`"))
            }
        },
    }
}

fn heap_is_reverse(c: &ast::CallExpr) -> bool {
    if c.syntax().text().to_string().contains("Reverse") {
        return true;
    }
    c.syntax()
        .ancestors()
        .find_map(ast::LetStmt::cast)
        .and_then(|l| l.ty())
        .is_some_and(|t| t.syntax().text().to_string().contains("Reverse"))
}

fn cmp_min_max(
    cx: &mut Cx,
    max: bool,
    arg_asts: &[ast::Expr],
    mut args: Vec<Expr>,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    let (a, b) = (args.remove(0), args.remove(0));
    let ty = arg_asts
        .first()
        .map(|e| cx.ty(e))
        .unwrap_or_else(|| Ty::Int(Int::I32));
    let method = if max { "max" } else { "min" };
    match ty.strip_refs() {
        Ty::Int(i)
            if i.is_unsigned()
                && !matches!(i, Int::U8 | Int::Usize64)
                && !crate::mode::simple() =>
        {
            num::min_max(cx, a, b, *i, max, line, out)
        }
        Ty::Int(_) | Ty::F32 | Ty::F64 => Expr::call(Expr::raw("Math"), method, vec![a, b]),
        Ty::Big(_) => Expr::call(a, method, vec![b]),
        Ty::Bool => {
            let op = if max { "||" } else { "&&" };
            Expr::bin(a, op, b)
        }
        Ty::Char => {
            let (a, b) = (simple(cx, a, &ty, line, out), simple(cx, b, &ty, line, out));
            Expr::Ternary(
                Box::new(Expr::bin(
                    a.clone(),
                    if max { ">=" } else { "<=" },
                    b.clone(),
                )),
                Box::new(a),
                Box::new(b),
            )
        }
        _ => {
            // `Ordering` is an int, so it compares by sign rather than `compareTo`.
            if let Some(_) = num::compare_expr(&ty, a.clone(), b.clone()) {
                let (a, b) = (simple(cx, a, &ty, line, out), simple(cx, b, &ty, line, out));
                let cmp = num::compare_expr(&ty, a.clone(), b.clone()).unwrap();
                let cond = Expr::bin(cmp, if max { ">" } else { "<=" }, Expr::raw("0"));
                return Expr::Ternary(Box::new(cond), Box::new(a), Box::new(b));
            }
            coll::ord_pick(cx, max, ty.strip_refs(), a, b, line, out)
        }
    }
}

fn from_str_radix(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    ret: &Ty,
    args: Vec<Expr>,
    out: &mut Vec<Stmt>,
) -> Expr {
    let line = cx.line(c.syntax());
    let owner = key.split("::").next().unwrap_or("i32");
    let s = args.first().cloned().unwrap_or_else(|| Expr::str_lit(""));
    let radix = args.get(1).cloned().unwrap_or_else(|| Expr::raw("10"));
    let radix = num::as_int(cx, radix);
    if let Some(d) = text::direct_parse(cx, &ast::Expr::CallExpr(c.clone())) {
        return text::lower_direct_parse(cx, d, vec![s, radix], line, out);
    }
    let i = Int::from_name(owner).unwrap_or(Int::I32);
    option::parse_int(cx, s, ret, i, Some(radix), true, line, out)
}

// `f64::max(a, b)` / `char::to_digit(c, 10)`: a primitive method called through its type.
fn primitive_method_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    args: Vec<Expr>,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let (owner, name) = key.split_once("::")?;
    let t = match owner {
        "f32" => Ty::F32,
        "f64" => Ty::F64,
        "char" => Ty::Char,
        "bool" => Ty::Bool,
        _ => Int::from_name(owner)?.ty(),
    };
    // A `usize` argument may be a `long` here.
    let first = c.arg_list().and_then(|a| a.args().next());
    let t = match (owner, first.map(|a| cx.ty(&a))) {
        ("usize" | "isize", Some(a)) if matches!(a.strip_refs(), Ty::Int(_)) => {
            a.strip_refs().clone()
        }
        _ => t,
    };
    let ast::Expr::PathExpr(p) = c.expr()? else {
        return None;
    };
    let Some(ra_ap_hir::PathResolution::Def(ModuleDef::Function(f))) =
        cx.sema.resolve_path(&p.path()?)
    else {
        return None;
    };
    // `i32::from_be(x)` takes the value as its argument, like a method's receiver.
    if f.self_param(cx.db).is_none() && !matches!(name, "from_be" | "from_le") {
        return None;
    }
    if args.is_empty() {
        return None;
    }
    primitive_method(cx, &t, args, name, ret, line, out)
}

// A primitive's method on already lowered operands, the receiver first.
fn primitive_method(
    cx: &mut Cx,
    t: &Ty,
    mut args: Vec<Expr>,
    name: &str,
    ret: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let recv = args.remove(0);
    match t {
        Ty::F32 | Ty::F64 => {
            lower_float_method(cx, recv, args, *t == Ty::F32, name, ret, line, out)
        }
        Ty::Int(i) => lower_int_method(cx, recv, args, *i, name, ret, line, out),
        Ty::Big(i) => big::method(cx, recv, args, *i, name),
        _ => lower_small_method(cx, recv, &args, t, name, ret, line, out),
    }
}

// ---- std paths (consts and unit variants) ----------------------------------------------------

pub fn lower_std_path(cx: &mut Cx, path: &ast::Path, def: ModuleDef) -> Expr {
    let text = path.syntax().text().to_string();
    let parts: Vec<&str> = text.split("::").collect();
    // `None::<T>` and `<i32>::MAX`: the last segment's name skips generic arguments.
    let last = path
        .segment()
        .and_then(|s| s.name_ref())
        .map(|n| n.text().to_string())
        .unwrap_or_else(|| parts.last().copied().unwrap_or("").to_string());
    let last = last.as_str();
    // `Ordering::Less` can be imported unqualified, so resolve it instead of trusting the text.
    if let ModuleDef::EnumVariant(v) = def
        && v.parent_enum(cx.db).name(cx.db).as_str() == "Ordering"
    {
        match last {
            "Less" => return Expr::raw("-1"),
            "Equal" => return Expr::raw("0"),
            "Greater" => return Expr::raw("1"),
            _ => {}
        }
    }
    let ty_tok = parts
        .iter()
        .rev()
        .find(|p| {
            matches!(
                **p,
                "i8" | "i16"
                    | "i32"
                    | "i64"
                    | "i128"
                    | "isize"
                    | "u8"
                    | "u16"
                    | "u32"
                    | "u64"
                    | "u128"
                    | "usize"
                    | "f32"
                    | "f64"
                    | "char"
            )
        })
        .copied();
    match last {
        // A receiver (`None::<i32>.map(..)`) has no target type to infer the witness from.
        "None" => {
            let pe = path.syntax().parent().and_then(ast::PathExpr::cast);
            let receiver = pe.as_ref().is_some_and(|pe| {
                pe.syntax()
                    .parent()
                    .and_then(ast::MethodCallExpr::cast)
                    .and_then(|m| m.receiver())
                    .is_some_and(|r| r.syntax() == pe.syntax())
            });
            if receiver
                && let Some(Ty::Option(t)) = pe.map(|pe| cx.ty(&ast::Expr::PathExpr(pe)))
                && t.is_nameable()
            {
                return Expr::raw(format!("Optional.<{}>empty()", t.boxed()));
            }
            return Expr::raw("Optional.empty()");
        }
        "ZERO" | "MAX" | "SECOND" | "MILLISECOND" | "MICROSECOND" | "NANOSECOND"
            if text.contains("Duration") =>
        {
            cx.import("java.time.Duration");
            return Expr::raw(match last {
                "ZERO" => "Duration.ZERO",
                "MAX" => "Duration.ofSeconds(Long.MAX_VALUE, 999_999_999)",
                "SECOND" => "Duration.ofSeconds(1)",
                "MILLISECOND" => "Duration.ofMillis(1)",
                "MICROSECOND" => "Duration.ofNanos(1000)",
                _ => "Duration.ofNanos(1)",
            });
        }
        // An `io::ErrorKind` is its variant name (see `fs::io_error_kind`).
        _ if text.contains("ErrorKind::")
            && last.chars().next().is_some_and(char::is_uppercase) =>
        {
            return Expr::str_lit(last);
        }
        // A `FpCategory` is its variant name (see `f64::classify`).
        "Nan" | "Infinite" | "Zero" | "Subnormal" | "Normal" if text.contains("FpCategory") => {
            return Expr::str_lit(last);
        }
        // An `ExitCode` is its number.
        "SUCCESS" if text.contains("ExitCode") => return Expr::raw("0"),
        "FAILURE" if text.contains("ExitCode") => return Expr::raw("1"),
        // A zero-sized marker: nothing to hold at runtime.
        "PhantomData" => {
            // It carries a `U` for the trait consts read through it (see `generics`).
            let arg = path
                .syntax()
                .parent()
                .and_then(ast::PathExpr::cast)
                .and_then(|pe| super::generics::phantom_arg(cx, &pe));
            let witness = arg.and_then(|t| match t.as_type_param(cx.db) {
                Some(tp) => {
                    super::generics::witness_expr(cx, path.syntax(), tp.name(cx.db).as_str())
                }
                None => super::generics::concrete_witness(cx, &t),
            });
            return witness.unwrap_or_else(|| Expr::raw("null"));
        }
        "Less" if text.contains("Ordering") => return Expr::raw("-1"),
        "Equal" if text.contains("Ordering") => return Expr::raw("0"),
        "Greater" if text.contains("Ordering") => return Expr::raw("1"),
        "MAX" | "MIN" | "BITS"
            if let Some(i @ (Int::I128 | Int::U128)) = ty_tok.and_then(Int::from_name)
                && let Some(e) = big::constant(cx, i, last) =>
        {
            return e;
        }
        "MAX" | "MIN" | "BITS" => {
            let whole = path.syntax().parent().and_then(ast::PathExpr::cast);
            let own = whole.map(|p| cx.ty(&ast::Expr::PathExpr(p)));
            let long = matches!(own, Some(Ty::Int(Int::Usize64 | Int::I64)));
            let ty_tok = match ty_tok {
                Some("usize") if last == "MAX" && matches!(own, Some(Ty::Int(Int::UsizeWrap))) => {
                    return Expr::raw("-1");
                }
                Some("usize") if last == "MAX" && matches!(own, Some(Ty::Int(Int::U64))) => {
                    Some("u64")
                }
                Some("usize") if long && last == "MAX" => Some("i64"),
                Some("isize") if long => Some("i64"),
                t => t,
            };
            if let Some(e) = int_const(ty_tok, last) {
                return Expr::raw(e);
            }
        }
        "PI" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "(float) Math.PI"
            } else {
                "Math.PI"
            });
        }
        "E" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "(float) Math.E"
            } else {
                "Math.E"
            });
        }
        "TAU" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "(float) Math.TAU"
            } else {
                "Math.TAU"
            });
        }
        "SQRT_2" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "(float) Math.sqrt(2)"
            } else {
                "Math.sqrt(2)"
            });
        }
        "LN_2" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "(float) Math.log(2)"
            } else {
                "Math.log(2)"
            });
        }
        "LN_10" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "(float) Math.log(10)"
            } else {
                "Math.log(10)"
            });
        }
        "EPSILON" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "Math.ulp(1.0f)"
            } else {
                "Math.ulp(1.0)"
            });
        }
        "INFINITY" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "Float.POSITIVE_INFINITY"
            } else {
                "Double.POSITIVE_INFINITY"
            });
        }
        "NEG_INFINITY" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "Float.NEGATIVE_INFINITY"
            } else {
                "Double.NEGATIVE_INFINITY"
            });
        }
        "NAN" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "Float.NaN"
            } else {
                "Double.NaN"
            });
        }
        "MIN_POSITIVE" => {
            return Expr::raw(if ty_tok == Some("f32") {
                "Float.MIN_NORMAL"
            } else {
                "Double.MIN_NORMAL"
            });
        }
        _ => {}
    }
    // Constructors and numeric functions used as values: `.map(Some)`, `fold(0.0, f64::max)`.
    if let ModuleDef::EnumVariant(_) = def {
        match last {
            "Some" => return Expr::raw("Optional::of"),
            "Ok" | "Err" => {
                cx.needs_result = true;
                return Expr::raw(format!("{last}::new"));
            }
            _ => {}
        }
    }
    // `Reverse` and `Wrapping` are erased, so `.map(Reverse)` keeps the value; so does `identity`.
    if (matches!(last, "Reverse" | "Wrapping") && matches!(def, ModuleDef::Adt(_)))
        || (last == "identity" && matches!(def, ModuleDef::Function(_)))
    {
        lambda_params!(cx; x);
        return Expr::Lambda {
            params: vec![x.clone()],
            body: LambdaBody::Expr(Box::new(Expr::name(x))),
        };
    }
    // `get_or_insert_with(String::new)`, `or_insert_with(Vec::new)`: constructor references.
    if last == "new" && matches!(def, ModuleDef::Function(_)) {
        let owner = parts.iter().rev().nth(1).copied().unwrap_or("");
        let java = match owner {
            "String" => Some("String::new"),
            "Vec" => Some("ArrayList::new"),
            "HashMap" => Some("HashMap::new"),
            "HashSet" => Some("HashSet::new"),
            "BTreeMap" => Some("TreeMap::new"),
            "BTreeSet" => Some("TreeSet::new"),
            "VecDeque" => Some("ArrayDeque::new"),
            _ => None,
        };
        if let Some(j) = java {
            return Expr::raw(j);
        }
    }
    let signed_or_float = matches!(
        ty_tok,
        Some("i8" | "i16" | "i32" | "i64" | "isize" | "f32" | "f64")
    );
    if signed_or_float && matches!(def, ModuleDef::Function(_)) {
        let float = matches!(ty_tok, Some("f32" | "f64"));
        let math = match last {
            "max" | "min" | "abs" => Some(last),
            "sqrt" | "cbrt" | "floor" | "ceil" | "sin" | "cos" | "tan" | "exp" | "log10"
                if float =>
            {
                Some(last)
            }
            "ln" if float => Some("log"),
            "powf" | "powi" if float => Some("pow"),
            "hypot" | "atan2" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" if float => {
                Some(last)
            }
            _ => None,
        };
        if let Some(m) = math {
            return Expr::raw(format!("Math::{m}"));
        }
    }
    // Function values (`map(String::from)`), before the const/unit-variant paths above.
    if let Some(e) = text::path(cx, path, def) {
        return e;
    }
    // `Default::default` as a value (`resize_with(n, Default::default)`): a supplier of the zero.
    if last == "default"
        && matches!(def, ModuleDef::Function(_))
        && let Some(pe) = path.syntax().parent().and_then(ast::PathExpr::cast)
        && let Ty::Fn { params, ret } = cx.ty(&ast::Expr::PathExpr(pe))
        && params.is_empty()
    {
        let zero = crate::lower::items::default_value(cx, &ret);
        return Expr::raw(format!("() -> {zero}"));
    }
    cx.unsupported(path.syntax(), &format!("std path `{text}`"))
}

fn int_const(ty: Option<&str>, which: &str) -> Option<&'static str> {
    let max = which == "MAX";
    if which == "BITS" {
        return None;
    }
    Some(match (ty?, max) {
        ("i8", true) => "127",
        ("i8", false) => "-128",
        ("i16", true) => "32767",
        ("i16", false) => "-32768",
        ("i32" | "isize", true) => "Integer.MAX_VALUE",
        ("i32" | "isize", false) => "Integer.MIN_VALUE",
        ("i64" | "i128", true) => "Long.MAX_VALUE",
        ("i64" | "i128", false) => "Long.MIN_VALUE",
        ("u8", true) => "255",
        ("u8", false) => "0",
        ("u16", true) => "65535",
        ("u16", false) => "0",
        ("u32", true) => "4294967295L",
        ("u32", false) => "0L",
        ("u64" | "u128", true) => "-1L",
        ("u64" | "u128", false) => "0L",
        ("usize", true) => "Integer.MAX_VALUE",
        ("usize", false) => "0",
        ("f32", true) => "Float.MAX_VALUE",
        ("f32", false) => "-Float.MAX_VALUE",
        ("f64", true) => "Double.MAX_VALUE",
        ("f64", false) => "-Double.MAX_VALUE",
        ("char", true) => "'\\uFFFF'",
        ("char", false) => "'\\0'",
        _ => return None,
    })
}

// ---- std constructors -----------------------------------------------------------------------

pub fn lower_std_ctor(
    cx: &mut Cx,
    c: &ast::CallExpr,
    path: &ast::Path,
    args: &[Expr],
) -> Option<Expr> {
    let last = path.segment()?.name_ref()?.text().to_string();
    // As a receiver it has no target type, and the side that isn't given would be `Object`.
    let targs = match cx.ty(&ast::Expr::CallExpr(c.clone())) {
        Ty::Result(ok, err)
            if super::calls::is_chained(c) && ok.is_nameable() && err.is_nameable() =>
        {
            format!("{}, {}", ok.boxed(), err.boxed())
        }
        _ => String::new(),
    };
    match last.as_str() {
        "Some" => Some(opt_of(
            args.first().cloned().unwrap_or_else(|| Expr::raw("null")),
        )),
        "Ok" if crate::mode::throws() => args.first().cloned(),
        "Ok" => {
            cx.needs_result = true;
            Some(Expr::New {
                ty: format!("Ok<{targs}>"),
                args: args.to_vec(),
            })
        }
        "Err" => {
            cx.needs_result = true;
            Some(Expr::New {
                ty: format!("Err<{targs}>"),
                args: args.to_vec(),
            })
        }
        // Newtypes are erased; so is `Cow`, as the value it holds either way.
        "Reverse" | "Wrapping" | "Saturating" | "Borrowed" | "Owned" => args.first().cloned(),
        _ => None,
    }
}

// ---- std methods ----------------------------------------------------------------------------

pub fn lower_std_method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Expr {
    let recv_ast = m.receiver().unwrap();
    let name = key.rsplit("::").next().unwrap_or(key).to_string();
    let line = cx.line(m.syntax());
    // A `Box<dyn Error>` is its payload: `downcast_ref::<T>()` / `is::<T>()` test its class.
    use ast::HasGenericArgs;
    if matches!(name.as_str(), "downcast_ref" | "is")
        && matches!(recv_ty.strip_refs(), Ty::Other(n) if n.contains("dyn Error") || n.contains("dyn std::error::Error"))
        && let Some(target) = m
            .generic_arg_list()
            .and_then(|l| l.generic_args().next())
            .and_then(|a| match a {
                ast::GenericArg::TypeArg(t) => t.ty(),
                _ => None,
            })
    {
        let t = cx.type_ref(&target).boxed();
        let v = expr::lower_expr(cx, &recv_ast, out);
        let v = simple(cx, v, recv_ty, line, out);
        let vs = render(&v);
        return Expr::raw(if name == "is" {
            format!("({vs} instanceof {t})")
        } else {
            format!("({vs} instanceof {t} ? Optional.of(({t}) {vs}) : Optional.<{t}>empty())")
        });
    }
    if name == "into" && super::into_params::is_converted(cx, &recv_ast) {
        return expr::lower_expr(cx, &recv_ast, out);
    }
    // Per-area hooks run before the receiver is lowered (e.g. `rc.borrow_mut().push(x)`).
    let hooks: [StdMethodHook; 11] = [
        any::method,
        arrays::method,
        sync::method,
        fs::method,
        text::method,
        num::method,
        option::method,
        coll::method,
        io::method,
        mem::method,
        ptr::method,
    ];
    if let Some(e) = attempt(cx, out, |cx, out| super::entry::method(cx, m, out))
        .or_else(|| attempt(cx, out, |cx, out| ptr::unwrap_or_cloned(cx, m, out)))
        .or_else(|| attempt(cx, out, |cx, out| super::copies::method(cx, m, out)))
    {
        return e;
    }
    for hook in hooks {
        if let Some(e) = attempt(cx, out, |cx, out| hook(cx, m, recv_ty, key, out)) {
            return e;
        }
    }
    // `m.entry(k).or_insert*` must be handled before the `entry()` receiver is lowered.
    if matches!(name.as_str(), "or_insert" | "or_insert_with" | "or_default")
        && is_entry_recv(&recv_ast)
    {
        let args = if name == "or_insert" {
            match m.arg_list() {
                Some(al) => expr::lower_args(cx, al.args(), out),
                None => vec![],
            }
        } else {
            vec![]
        };
        if let Some(e) = entry_method(cx, m, &name, &args, out) {
            return e;
        }
    }
    let before = out.len();
    let recv = expr::lower_expr(cx, &recv_ast, out);
    let recv_stmts = before..out.len();
    let arg_asts = arg_asts(m);
    let args = match m.arg_list() {
        Some(al) => expr::lower_args(cx, al.args(), out),
        None => vec![],
    };
    let ret = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));

    // Stdin / stdout chains don't look like ordinary methods' receivers.
    if is_stdin(cx, &recv_ast) {
        if let Some(e) = stdio_method(cx, m, &name, &recv_ast, &ret, line, out) {
            return e;
        }
    }
    if name == "flush" && is_stdout(cx, &recv_ast) {
        return Expr::raw("System.out.flush()");
    }
    if let Some(e) = entry_method(cx, m, &name, &args, out) {
        return e;
    }
    if name == "elapsed" && key.starts_with("Instant::") {
        cx.import("java.time.Duration");
        return Expr::call(
            Expr::raw("Duration"),
            "ofNanos",
            vec![Expr::bin(Expr::raw("System.nanoTime()"), "-", recv)],
        );
    }
    if key.starts_with("Duration::")
        && let Some(e) = duration_method(cx, &name, recv.clone(), &args)
    {
        return e;
    }
    // `Cow` is erased to the value it holds.
    if key == "Cow::into_owned" {
        return recv;
    }
    if let Some(i) = match key {
        "Utf8Chunk::valid" => Some(0),
        "Utf8Chunk::invalid" => Some(1),
        _ => None,
    } {
        let parts = [Ty::Str, Ty::Vec(Box::new(Ty::Int(Int::U8)))];
        return Expr::call(recv, crate::tuples::accessor(&parts, i), vec![]);
    }

    // `impl Deref for W { type Target = T; }`: method calls forward to `w.deref()`.
    let t = recv_ty.strip_refs().clone();
    let deref_forward = !matches!(
        name.as_str(),
        "to_string"
            | "clone"
            | "into"
            | "try_into"
            | "from"
            | "eq"
            | "ne"
            | "cmp"
            | "partial_cmp"
            | "hash"
            | "default"
            | "next"
            | "deref"
            | "borrow"
            | "borrow_mut"
            | "as_ref"
            | "as_mut"
    );
    let (recv, t) = match traits::deref_target(cx, recv_ty) {
        Some(target) if deref_forward => (Expr::call(recv.clone(), "deref", vec![]), target),
        _ => (recv.clone(), t),
    };
    // In-place updates of a primitive write the new value back: `b.toggle()` is `b = !b`.
    let updated = match (&t, name.as_str()) {
        (Ty::Bool, "toggle") => Some(Expr::Unary("!", Box::new(recv.clone()))),
        (Ty::Char | Ty::Int(Int::U8), "make_ascii_uppercase" | "make_ascii_lowercase") => {
            let to = name.replace("make_", "to_");
            lower_small_method(cx, recv.clone(), &args, &t, &to, &t, line, out)
        }
        // `a.clone_from(&b)` is `a = b.clone()`.
        (_, "clone_from") => args.first().cloned().map(|b| match &t {
            Ty::Vec(elem) => coll::clone_list(cx, b, elem),
            _ => clone_expr(b, &t),
        }),
        _ => None,
    };
    if let Some(v) = updated {
        return expr::place_assign(cx, &recv_ast, "=", v, out);
    }
    let found = match &t {
        // `u8` ASCII tests and case maps share the char forms (a Java char is an int).
        Ty::Int(Int::U8)
            if name.starts_with("is_ascii")
                || name.starts_with("to_ascii_")
                || name == "eq_ignore_ascii_case" =>
        {
            lower_small_method(cx, recv.clone(), &args, &t, &name, &ret, line, out)
        }
        Ty::Int(i) => {
            let i = arg_asts
                .iter()
                .fold(*i, |i, a| num::meeting(i, &cx.ty(a), &name));
            lower_int_method(cx, recv.clone(), args.clone(), i, &name, &ret, line, out)
        }
        Ty::Big(i) => big::method(cx, recv.clone(), args.clone(), *i, &name),
        Ty::F32 | Ty::F64 => lower_float_method(
            cx,
            recv.clone(),
            args.clone(),
            t == Ty::F32,
            &name,
            &ret,
            line,
            out,
        ),
        Ty::Bool | Ty::Char => {
            lower_small_method(cx, recv.clone(), &args, &t, &name, &ret, line, out)
        }
        Ty::Str => lower_str_method(
            cx,
            m,
            &recv_ast,
            recv.clone(),
            args.clone(),
            &arg_asts,
            &name,
            &ret,
            line,
            out,
        ),
        Ty::Option(_) => lower_option_method(
            cx,
            m,
            &recv_ast,
            recv.clone(),
            args.clone(),
            &name,
            &ret,
            line,
            out,
        ),
        Ty::Result(..) => lower_result_method(
            cx,
            m,
            &recv_ast,
            recv.clone(),
            recv_stmts,
            args.clone(),
            &name,
            &ret,
            line,
            out,
        ),
        Ty::Vec(elem) => lower_vec_method(
            cx,
            m,
            &recv_ast,
            recv.clone(),
            elem,
            args.clone(),
            &arg_asts,
            &name,
            &ret,
            line,
            out,
        ),
        Ty::Map { ordered, k, v } => lower_map_method(
            cx,
            m,
            &recv_ast,
            recv.clone(),
            *ordered,
            k,
            v,
            args.clone(),
            &arg_asts,
            &name,
            &ret,
            line,
            out,
        ),
        Ty::Set { ordered, t: elem } => lower_set_method(
            cx,
            &recv_ast,
            recv.clone(),
            *ordered,
            elem,
            args.clone(),
            &arg_asts,
            &name,
            line,
            out,
        ),
        Ty::Deque(elem) => lower_deque_method(
            cx,
            m,
            &recv_ast,
            recv.clone(),
            elem,
            args.clone(),
            &name,
            &ret,
            line,
            out,
        ),
        Ty::Heap(_) => lower_heap_method(
            cx,
            m,
            &recv_ast,
            recv.clone(),
            args.clone(),
            &name,
            &ret,
            line,
            out,
        ),
        Ty::Ordering => lower_ordering_method(cx, recv.clone(), args.clone(), &name, line, out),
        _ => None,
    };
    if let Some(e) = found {
        return e;
    }

    // Generic fallbacks.
    if name == "clone" {
        return clone_expr(recv, &t);
    }
    if name == "to_string"
        && let Some(e) = super::fmt::std_error_display(cx, recv.clone(), recv_ty)
    {
        return e;
    }
    if name == "into" || name == "try_into" || name == "from" {
        let target = match ret.strip_refs() {
            Ty::Result(ok, _) if name == "try_into" => (**ok).clone(),
            other => other.clone(),
        };
        if let Ty::Adt { java, .. } = target.strip_refs() {
            // The user's own `From`/`TryFrom` impl shows up as a static method on the target.
            let method = if name == "try_into" {
                "try_from"
            } else {
                "from"
            };
            let own = source_of(cx, &recv_ast).unwrap_or_else(|| recv_ty.clone());
            let (recv, from) = match super::into_params::from_takes(cx, &own, java) {
                Some(taken) if name == "into" => {
                    let v = into_value(cx, m.syntax(), recv.clone(), &own, &taken);
                    (v, taken)
                }
                _ => (recv, own),
            };
            let mut args = vec![recv];
            args.extend(super::lengths::into_args(cx, m, method, &target));
            let method = super::conversions::name(cx, method, &target, &from);
            return Expr::static_call(format!("{java}.{method}"), args);
        }
        if name == "into" && matches!(t, Ty::Param(_)) {
            return into_value(cx, m.syntax(), recv, recv_ty, &ret);
        }
        if matches!(t, Ty::Adt { .. }) {
            return cx.unsupported(m.syntax(), "`into()` from a user type");
        }
        if name == "try_into"
            && let Some(len) = arrays::length(cx, m)
        {
            let list = simple(cx, recv, recv_ty, line, out);
            return arrays::checked(cx, m, list, len);
        }
        // `[(k, v), ..].into()` is `HashMap::from`.
        if matches!((ret.strip_refs(), t), (Ty::Map { .. }, Ty::Vec(_))) {
            return ordered_from(cx, recv, &ret);
        }
        return clone_expr(recv, &ret);
    }
    // `Ord` provided methods on user types: Rust's max keeps `other` on ties, min keeps `self`.
    if matches!(recv_ty.strip_refs(), Ty::Adt { .. } | Ty::Param(_))
        && matches!(name.as_str(), "max" | "min" | "clamp")
    {
        let a = simple(cx, recv, recv_ty, line, out);
        let mut args = args.into_iter().map(|b| simple(cx, b, recv_ty, line, out));
        let (Some(b), c) = (args.next(), args.next()) else {
            return cx.unsupported(m.syntax(), &format!("std method `{key}`"));
        };
        let mut cmp = |x: &Expr, y: &Expr| coll::ord_compare(cx, recv_ty, x.clone(), y.clone());
        return match (name.as_str(), c) {
            ("max", _) => conditional(Expr::bin(cmp(&a, &b), ">", Expr::raw("0")), a, b),
            ("min", _) => conditional(Expr::bin(cmp(&a, &b), "<=", Expr::raw("0")), a, b),
            (_, Some(hi)) => conditional(
                Expr::bin(cmp(&a, &b), "<", Expr::raw("0")),
                b,
                conditional(Expr::bin(cmp(&a, &hi), ">", Expr::raw("0")), hi, a),
            ),
            _ => cx.unsupported(m.syntax(), "clamp"),
        };
    }
    match (recv_ty.strip_refs(), name.as_str()) {
        (t, "to_string") if t.is_str() => recv,
        (t, "to_string") if t.is_primitive() => {
            Expr::call(Expr::raw("String"), "valueOf", vec![recv])
        }
        // A generic value may be a float: Display text, not Java's `2.0`.
        (Ty::Param(_), "to_string") => super::fmt::display(cx, m.syntax(), recv, recv_ty, out),
        (Ty::Adt { .. }, "to_string") => Expr::call(recv, "toString", vec![]),
        (Ty::Adt { .. } | Ty::Param(_), "eq") => Expr::call(recv, "equals", args),
        (Ty::Adt { .. } | Ty::Param(_), "ne") => {
            Expr::Unary("!", Box::new(Expr::call(recv, "equals", args)))
        }
        // `T: Ord` is `T extends Comparable<T>`.
        (Ty::Param(_), "cmp" | "partial_cmp") if args.len() == 1 => {
            let cmp = coll::ord_compare(cx, recv_ty, recv, args[0].clone());
            match name.as_str() {
                "cmp" => cmp,
                _ => opt_of(cmp),
            }
        }
        // `a.as_ref()` on an `A: AsRef<[T]>` parameter, already the list itself.
        (Ty::Vec(_) | Ty::Str, "as_ref") => recv,
        (Ty::Option(_) | Ty::Result(..), "to_string") => Expr::call(recv, "toString", vec![]),
        _ => cx.unsupported(m.syntax(), &format!("std method `{key}`")),
    }
}
