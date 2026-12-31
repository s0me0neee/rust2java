// Value-position expressions. Control flow in value position is hoisted into `out`.

use ra_ap_hir::PathResolution;
use ra_ap_syntax::{AstNode, AstToken, SyntaxNode, ast, ast::HasArgList, ast::HasName};

use super::stmt::{self, Dest};
use super::{Cx, calls, items, iter, macros, pat, slots, std_map};
use crate::jir::{Expr, LambdaBody, Stmt, StmtKind, java_char_literal, java_string_literal};
use crate::ty::{Int, Ty};

pub fn lower_expr(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    if let Some(stream) = super::ranges::lower_iterated(cx, e, out) {
        return stream;
    }
    let v = lower_unwatched(cx, e, out);
    // See `eval_order`; what is already in a local can be read any number of times.
    if cx.watched.contains_key(e.syntax()) {
        let text = crate::emit::render_expr(&v);
        if text.contains('(') {
            cx.watched.insert(e.syntax().clone(), Some(text));
        }
    }
    v
}

fn lower_unwatched(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    super::wide::cast_to_place(cx, e, |cx| lower_uncast(cx, e, out))
}

fn lower_uncast(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    if let Some(v) = slots::lower(cx, e, out) {
        return v;
    }
    if let Some(v) = cx.held.get(e.syntax()) {
        return v.clone();
    }
    let v = lower_expr_inner(cx, e, out);
    // A `Copy` struct/array copied out of a place gets its own object if anyone changes one in place.
    super::values::copy_of(cx, e, v)
}

pub(super) fn lower_expr_inner(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    match e {
        ast::Expr::Literal(l) => lower_literal(cx, l, e),
        ast::Expr::ParenExpr(p) => match p.expr() {
            Some(inner) => lower_expr(cx, &inner, out),
            None => Expr::raw("()"),
        },
        ast::Expr::PathExpr(p) => lower_path_expr(cx, p),
        ast::Expr::BinExpr(b) => lower_bin(cx, b, out),
        ast::Expr::PrefixExpr(p) => lower_prefix(cx, p, out),
        ast::Expr::RefExpr(r) if super::mutret::is_returned_arg(cx, r) => match r.expr() {
            Some(inner) => lower_expr(cx, &inner, out),
            None => Expr::raw("null"),
        },
        ast::Expr::RefExpr(r) => match r.expr() {
            // `&mut cell` passes the array itself so the callee can write through it.
            Some(inner) if r.mut_token().is_some() && cx.cell_path(&inner).is_some() => {
                Expr::name(cx.cell_path(&inner).unwrap())
            }
            // A `Cell`/`RefCell` handle is already the shared array.
            Some(inner) if cx.handle_path(&inner).is_some() => lower_expr(cx, &inner, out),
            Some(inner) if std_map::ptr::bare_cell_field(cx, &inner) => cx.unsupported(
                r.syntax(),
                "reference to a `Cell`/`RefCell` field (its Java field is a plain value)",
            ),
            // `&mut 0`: a temporary nobody reads back, so a fresh one-slot array.
            Some(inner)
                if r.mut_token().is_some()
                    && super::is_mut_ref_cell_ty(&cx.ty(&inner))
                    && is_temporary(&inner) =>
            {
                let elem = cx.ty(&inner).strip_refs().java();
                let raw = elem.split('<').next().unwrap_or(&elem).to_string();
                let v = lower_expr(cx, &inner, out);
                Expr::raw(format!("new {raw}[]{{{}}}", crate::emit::render_expr(&v)))
            }
            Some(inner) if r.mut_token().is_some() && super::is_mut_ref_cell_ty(&cx.ty(&inner)) => {
                match write_back_cell(cx, r.syntax(), &inner, out) {
                    Some(cell) => cell,
                    None => cx.unsupported(
                        r.syntax(),
                        "`&mut` to a field/element of immutable Java type",
                    ),
                }
            }
            Some(inner) if super::iter::needs_list_iterator_arg(cx, r, &inner) => {
                let v = lower_expr(cx, &inner, out);
                Expr::call(Expr::call(v, "toList", vec![]), "listIterator", vec![])
            }
            Some(inner) => {
                // Simple mode: `&[1, 2]` / `&vec![..]` is only read, so `List.of(1, 2)`.
                cx.read_only_literal = crate::mode::simple()
                    && r.mut_token().is_none()
                    && super::stmt::is_list_literal(&inner);
                let v = lower_expr(cx, &inner, out);
                cx.read_only_literal = false;
                v
            }
            None => Expr::raw("null"),
        },
        ast::Expr::CallExpr(_) | ast::Expr::MethodCallExpr(_)
            if cx.write_back_call.as_ref() != Some(e.syntax()) =>
        {
            stmt::with_write_backs(cx, e, out)
        }
        ast::Expr::CallExpr(c) => calls::lower_call(cx, c, out),
        ast::Expr::MethodCallExpr(m) => calls::lower_method_call(cx, m, out),
        ast::Expr::MacroExpr(m) if macros::is_diverging(m) => {
            cx.unsupported(m.syntax(), "diverging macro in expression")
        }
        ast::Expr::MacroExpr(m) => macros::lower_macro_expr(cx, m, out),
        ast::Expr::FieldExpr(f) => lower_field(cx, f, out),
        ast::Expr::IndexExpr(i) => lower_index(cx, i, out),
        ast::Expr::CastExpr(c) => lower_cast(cx, c, out),
        ast::Expr::ClosureExpr(c) => lower_closure(cx, c, out),
        ast::Expr::TupleExpr(t) => {
            let ty = cx.ty(e);
            let fields: Vec<ast::Expr> = t.fields().collect();
            let args = in_order(cx, &fields, out, |cx, f, out| lower_expr(cx, &f, out));
            let tuple = tuple_expr(cx, &ty, args);
            match super::strip_parens(e).syntax() {
                node if returned_untyped(node) => typed_variants(&ty, tuple),
                _ => tuple,
            }
        }
        ast::Expr::ArrayExpr(a) => std_map::lower_array_expr(cx, a, out),
        ast::Expr::RecordExpr(r) => items::lower_record_expr(cx, r, out),
        ast::Expr::RangeExpr(r) => iter::lower_range_expr(cx, r, out),
        ast::Expr::TryExpr(t) => pat::lower_try(cx, t, out),
        ast::Expr::IfExpr(i) if is_simple_if(i) => lower_simple_if(cx, i, out),
        ast::Expr::LetExpr(_) => cx.unsupported(e.syntax(), "`let` expression outside if/while"),
        ast::Expr::ReturnExpr(_) | ast::Expr::BreakExpr(_) | ast::Expr::ContinueExpr(_) => {
            // Diverging in value position: emit as a statement; the value is never used.
            stmt::lower_to_dest(cx, e, &Dest::Discard, out);
            Expr::raw("null")
        }
        ast::Expr::IfExpr(_)
        | ast::Expr::MatchExpr(_)
        | ast::Expr::BlockExpr(_)
        | ast::Expr::LoopExpr(_)
        | ast::Expr::WhileExpr(_)
        | ast::Expr::ForExpr(_) => {
            if let ast::Expr::BlockExpr(b) = e
                && let Some(tail) = simple_block_tail(b)
            {
                return lower_expr(cx, &tail, out);
            }
            // `{ let s = f(); g(s) }` (typical of macro expansions): the lets become plain
            // statements before this one, the tail is the value.
            if let ast::Expr::BlockExpr(b) = e
                && let Some((lets, tail)) = let_block(b)
            {
                cx.push_scope();
                for l in &lets {
                    stmt::lower_let(cx, l, out);
                }
                let v = lower_expr(cx, &tail, out);
                cx.pop_scope();
                return v;
            }
            if let ast::Expr::MatchExpr(m) = e
                && let Some(sw) = pat::try_match_expr(cx, m, out)
            {
                return sw;
            }
            hoist(cx, e, out)
        }
        _ => cx.unsupported(e.syntax(), "expression kind"),
    }
}

// A declared local's type target-types its initializer, so javac infers a bare `Optional.empty()`.
pub fn unwitness_empty(v: Expr) -> Expr {
    match v {
        Expr::Ternary(c, a, b) => Expr::Ternary(
            c,
            Box::new(unwitness_empty(*a)),
            Box::new(unwitness_empty(*b)),
        ),
        Expr::Raw(s) if s.starts_with("Optional.<") && s.ends_with(">empty()") => {
            Expr::raw("Optional.empty()")
        }
        _ => v,
    }
}

// Declares a temporary, lowers control flow into it, and yields its name.
pub fn hoist(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    let line = cx.line(e.syntax());
    let ty = cx.ty(e);
    if ty.is_unit() {
        stmt::lower_to_dest(cx, e, &Dest::Discard, out);
        return Expr::raw("null");
    }
    let hint = super::name_hint(e)
        .or_else(|| super::context_hint(e))
        .unwrap_or_else(|| "tmp".into());
    let tmp = cx.fresh(&hint);
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: stmt::decl_type_explicit(&ty),
            name: tmp.clone(),
            init: None,
        },
    ));
    stmt::lower_to_dest(cx, e, &Dest::Assign(tmp.clone()), out);
    Expr::name(tmp)
}

// A plain block made only of `let name = value;` statements and a tail.
fn let_block(b: &ast::BlockExpr) -> Option<(Vec<ast::LetStmt>, ast::Expr)> {
    if b.label().is_some() || b.unsafe_token().is_some() || b.async_token().is_some() {
        return None;
    }
    let list = b.stmt_list()?;
    let lets = list
        .statements()
        .map(|s| match s {
            ast::Stmt::LetStmt(l)
                if l.let_else().is_none()
                    && l.initializer().is_some()
                    && matches!(l.pat(), Some(ast::Pat::IdentPat(_))) =>
            {
                Some(l)
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some((lets, list.tail_expr()?))
}

fn simple_block_tail(b: &ast::BlockExpr) -> Option<ast::Expr> {
    if b.label().is_some() || b.unsafe_token().is_some() || b.async_token().is_some() {
        return None;
    }
    let list = b.stmt_list()?;
    if list.statements().next().is_some() {
        return None;
    }
    list.tail_expr()
}

// `if c { a } else { b }` whose branches are single expressions becomes a ternary.
pub fn is_simple_if(i: &ast::IfExpr) -> bool {
    let cond_ok = i.condition().is_some_and(|c| !contains_let(&c));
    let then_ok = i
        .then_branch()
        .is_some_and(|b| simple_block_tail(&b).is_some_and(|t| is_plain(&t)));
    let else_ok = match i.else_branch() {
        Some(ast::ElseBranch::Block(b)) => simple_block_tail(&b).is_some_and(|t| is_plain(&t)),
        Some(ast::ElseBranch::IfExpr(ei)) => is_simple_if(&ei),
        None => false,
    };
    cond_ok && then_ok && else_ok
}

fn is_plain(e: &ast::Expr) -> bool {
    !matches!(
        e,
        ast::Expr::IfExpr(_)
            | ast::Expr::MatchExpr(_)
            | ast::Expr::BlockExpr(_)
            | ast::Expr::LoopExpr(_)
            | ast::Expr::WhileExpr(_)
            | ast::Expr::ForExpr(_)
            | ast::Expr::ReturnExpr(_)
            | ast::Expr::BreakExpr(_)
            | ast::Expr::ContinueExpr(_)
            | ast::Expr::TryExpr(_)
    ) && !matches!(e, ast::Expr::MacroExpr(m) if macros::is_diverging(m))
        && (crate::mode::throws() || !contains_try(e.syntax()))
}

// `Some(self.block()?)`: the `?` is a statement in Java. A closure's own `?` stays inside it.
fn contains_try(node: &ra_ap_syntax::SyntaxNode) -> bool {
    ast::TryExpr::can_cast(node.kind())
        || !ast::ClosureExpr::can_cast(node.kind()) && node.children().any(|c| contains_try(&c))
}

pub fn contains_let(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::LetExpr(_) => true,
        ast::Expr::BinExpr(b) => {
            b.lhs().is_some_and(|l| contains_let(&l)) || b.rhs().is_some_and(|r| contains_let(&r))
        }
        ast::Expr::ParenExpr(p) => p.expr().is_some_and(|x| contains_let(&x)),
        _ => false,
    }
}

fn lower_simple_if(cx: &mut Cx, i: &ast::IfExpr, out: &mut Vec<Stmt>) -> Expr {
    let c = lower_expr(cx, &i.condition().unwrap(), out);
    let (mut then, mut els) = (Vec::new(), Vec::new());
    let tail = simple_block_tail(&i.then_branch().unwrap()).unwrap();
    let a = lower_expr(cx, &tail, &mut then);
    let b = match i.else_branch().unwrap() {
        ast::ElseBranch::Block(b) => lower_expr(cx, &simple_block_tail(&b).unwrap(), &mut els),
        ast::ElseBranch::IfExpr(ei) => lower_simple_if(cx, &ei, &mut els),
    };
    let ty = cx.ty(&ast::Expr::IfExpr(i.clone()));
    // What a branch needs to run first must not run when the other branch is taken.
    if !then.is_empty() || !els.is_empty() {
        let line = cx.line(i.syntax());
        let name = cx
            .fresh(&super::context_hint(&ast::Expr::IfExpr(i.clone())).unwrap_or("picked".into()));
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: stmt::decl_type_explicit(&ty),
                name: name.clone(),
                init: None,
            },
        ));
        let block = |mut stmts: Vec<Stmt>, v: Expr| {
            let set = Expr::Assign(Box::new(Expr::name(&name)), "=", Box::new(v));
            stmts.push(Stmt::new(line, StmtKind::Expr(set)));
            crate::jir::Block {
                stmts,
                close_line: line,
            }
        };
        let els = Stmt::new(line, StmtKind::Block(block(els, b)));
        out.push(Stmt::new(
            line,
            StmtKind::If {
                cond: c,
                then: block(then, a),
                els: Some(Box::new(els)),
            },
        ));
        return Expr::name(name);
    }
    // javac types a bare `Optional.empty()` branch as Optional<Object>; give it a witness.
    let witness = |e: Expr| match (&e, ty.strip_refs()) {
        (Expr::Raw(s), Ty::Option(t)) if s == "Optional.empty()" => {
            Expr::raw(format!("Optional.<{}>empty()", t.boxed()))
        }
        _ => e,
    };
    Expr::Ternary(Box::new(c), Box::new(witness(a)), Box::new(witness(b)))
}

fn lower_literal(cx: &mut Cx, l: &ast::Literal, e: &ast::Expr) -> Expr {
    let ty = cx.ty(e);
    let v = literal_expr(cx, l, &ty);
    v
}

// Java literal for a Rust literal of type `ty`; pattern lowering uses this for case labels too.
pub fn literal_expr(cx: &mut Cx, l: &ast::Literal, ty: &Ty) -> Expr {
    let node = l.syntax();
    match l.kind() {
        ast::LiteralKind::IntNumber(n) => {
            let digits = n.text().to_string();
            let (body, _) = split_suffix(&digits);
            let body = body.trim_end_matches('_').to_string();
            match *ty {
                Ty::F32 => Expr::raw(format!("{body}.0f")),
                Ty::F64 => Expr::raw(format!("{body}.0")),
                Ty::Big(_) => std_map::big::lit(&body).unwrap_or_else(|| Expr::raw(body)),
                Ty::Int(i) if i.is_long() => Expr::raw(
                    std_map::unsigned_literal(i, &body).unwrap_or_else(|| format!("{body}L")),
                ),
                Ty::Int(i) if i.is_unsigned() => {
                    Expr::raw(std_map::unsigned_literal(i, &body).unwrap_or(body))
                }
                _ => Expr::raw(body),
            }
        }
        ast::LiteralKind::FloatNumber(n) => {
            let text = n.text().to_string();
            let body = text
                .trim_end_matches("f64")
                .trim_end_matches("f32")
                .trim_end_matches('_');
            let mut body = body.to_string();
            if body.ends_with('.') {
                body.push('0');
            }
            if *ty == Ty::F32 {
                body.push('f');
            }
            Expr::raw(body)
        }
        ast::LiteralKind::Bool(b) => Expr::raw(if b { "true" } else { "false" }),
        ast::LiteralKind::Char(c) => match c.value() {
            // A Java `char` is one UTF-16 unit.
            Ok(ch) if ch as u32 > 0xFFFF => {
                cx.unsupported(node, "char literal outside the BMP (two Java `char`s)")
            }
            Ok(ch) => Expr::raw(java_char_literal(ch)),
            Err(_) => cx.unsupported(node, "char literal"),
        },
        ast::LiteralKind::Byte(b) => match b.value() {
            Ok(v) if v.is_ascii_graphic() || v == b' ' => {
                Expr::raw(format!("(int) {}", java_char_literal(v as char)))
            }
            Ok(v) => Expr::raw(v.to_string()),
            Err(_) => cx.unsupported(node, "byte literal"),
        },
        ast::LiteralKind::String(s) => match s.value() {
            Ok(v) => Expr::raw(java_string_literal(&v)),
            Err(_) => cx.unsupported(node, "string literal"),
        },
        // `b"ab"` is a byte slice: the bytes are already `u8` (Java `int`) values.
        ast::LiteralKind::ByteString(b) => match b.value() {
            Ok(bytes) => {
                let items: Vec<Expr> = bytes.iter().map(|v| Expr::raw(v.to_string())).collect();
                if items.is_empty() {
                    // No elements to infer from: name the type so `b""` isn't a raw list.
                    Expr::New {
                        ty: "ArrayList<Integer>".into(),
                        args: vec![],
                    }
                } else {
                    Expr::New {
                        ty: "ArrayList<>".into(),
                        args: vec![Expr::call(Expr::raw("List"), "of", items)],
                    }
                }
            }
            Err(_) => cx.unsupported(node, "byte string literal"),
        },
        ast::LiteralKind::CString(_) => cx.unsupported(node, "C string literal"),
    }
}

pub(super) fn split_suffix(s: &str) -> (&str, &str) {
    for suf in [
        "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
        "f32", "f64",
    ] {
        if let Some(b) = s.strip_suffix(suf)
            && !s.starts_with("0x")
        {
            return (b, suf);
        }
        if s.starts_with("0x")
            && let Some(b) = s.strip_suffix(suf)
            && suf.starts_with(['i', 'u'])
        {
            return (b, suf);
        }
    }
    (s, "")
}

pub fn lower_path_expr(cx: &mut Cx, p: &ast::PathExpr) -> Expr {
    let Some(path) = p.path() else {
        return Expr::raw("null");
    };
    let text = path.syntax().text().to_string();
    if text == "self" {
        let this = Expr::raw(cx.self_name.clone());
        // In `interface Vecish<Self>` the object itself is only known to be a `Vecish`.
        let is_value = !p
            .syntax()
            .parent()
            .and_then(ast::MethodCallExpr::cast)
            .and_then(|m| m.receiver())
            .is_some_and(|r| r.syntax() == p.syntax());
        if cx.self_name == "this"
            && is_value
            && cx.ty(&ast::Expr::PathExpr(p.clone())).java() == "Self"
        {
            return Expr::Cast("Self".into(), Box::new(this));
        }
        return this;
    }
    match cx.sema.resolve_path(&path) {
        Some(PathResolution::Local(local)) => {
            if let Some((list, idx, kind)) = cx.elem_aliases.get(&local) {
                return alias_read(list, idx, kind);
            }
            let name = cx.lookup(local.name(cx.db).as_str());
            if let Some(view) = cx.views.get(&local) {
                return super::views::view_read(view);
            }
            if cx.builders.contains(&local) {
                return Expr::call(Expr::name(name), "toString", vec![]);
            }
            if cx.cell_handles.contains(&local) {
                Expr::name(name)
            } else if cx.cells.contains(&local) {
                Expr::raw(format!("{name}[0]"))
            } else {
                Expr::name(name)
            }
        }
        Some(PathResolution::Def(def)) => items::lower_def_path(cx, &path, def),
        // `Self` as a value: a unit struct, or a tuple struct's constructor.
        Some(PathResolution::SelfType(imp)) => match imp.self_ty(cx.db).as_adt() {
            Some(adt @ ra_ap_hir::Adt::Struct(_)) => {
                items::lower_def_path(cx, &path, ra_ap_hir::ModuleDef::Adt(adt))
            }
            _ => Expr::raw(cx.self_ty_java.clone()),
        },
        Some(PathResolution::ConstParam(_)) => match super::lengths::value(cx, &text) {
            Some(e) => e,
            None => super::lengths::unknown(cx, p.syntax(), &text),
        },
        None => cx.unsupported_help(
            p.syntax(),
            &format!("path `{text}`"),
            "this name wasn't found: does `cargo check` accept this program?",
        ),
        _ => cx.unsupported(p.syntax(), &format!("path `{text}`")),
    }
}

// `a + b` on a generic `T` holding a boxed number.
const GENERIC_ARITH: &str = include_str!("../support/helpers/generic_arith.java");
const GENERIC_BITS: &str = include_str!("../support/helpers/generic_bits.java");

const GENERIC_BIG_ARITH: &str = include_str!("../support/helpers/generic_big_arith.java");
const GENERIC_NEG: &str = include_str!("../support/helpers/generic_neg.java");

fn generic_arith(cx: &mut Cx, l: Expr, sym: char, r: Expr) -> Expr {
    let (name, helper, ops): (_, _, &[_]) = match sym {
        '&' | '|' | '^' => ("bits", GENERIC_BITS, &["BitAnd", "BitOr", "BitXor"]),
        _ => ("arith", GENERIC_ARITH, &["Add", "Sub", "Mul", "Div", "Rem"]),
    };
    let arms: String = crate_operators(cx, ops)
        .into_iter()
        .map(|(java, methods)| {
            let cases: String = methods
                .iter()
                .map(|(op, m)| format!("case '{op}' -> x.{m}(({java}) b); "))
                .collect();
            format!("case {java} x -> switch (op) {{ {cases}default -> throw new UnsupportedOperationException(); }};\n")
        })
        .collect();
    let mut arms = arms;
    if uses_128_bits(cx) {
        super::fmt::file_helper(cx, GENERIC_BIG_ARITH);
        arms.push_str("case BigInteger x -> big_arith(x, op, (BigInteger) b);\n");
    }
    let helper = helper.replacen("default ->", &format!("{arms}default ->"), 1);
    super::fmt::file_helper(cx, &helper);
    Expr::static_call(name, vec![l, Expr::raw(format!("'{sym}'")), r])
}

fn generic_neg(cx: &mut Cx, v: Expr) -> Expr {
    let arms: String = crate_operators(cx, &["Neg"])
        .into_iter()
        .map(|(java, _)| format!("case {java} x -> x.neg();\n"))
        .collect();
    let mut arms = arms;
    if uses_128_bits(cx) {
        arms.push_str("case BigInteger x -> x.negate();\n");
    }
    let helper = GENERIC_NEG.replacen("default ->", &format!("{arms}default ->"), 1);
    super::fmt::file_helper(cx, &helper);
    Expr::static_call("neg_of", vec![v])
}

fn uses_128_bits(cx: &mut Cx) -> bool {
    let files = super::items::crate_files(cx);
    let uses = files.iter().any(|f| {
        let text = f.text().to_string();
        text.contains("i128") || text.contains("u128")
    });
    if uses {
        cx.import("java.math.BigInteger");
    }
    uses
}

// The crate's types implementing the operator traits `ops`, with their operators and Java methods.
fn crate_operators(cx: &Cx, ops: &[&str]) -> Vec<(String, Vec<(&'static str, &'static str)>)> {
    let mut out: Vec<(String, Vec<_>)> = Vec::new();
    for imp in crate::frontend::package_impls(cx.db) {
        let Some(tr) = imp.trait_ref(cx.db) else {
            continue;
        };
        let name = tr.trait_().name(cx.db).as_str().to_string();
        let ty = imp.self_ty(cx.db);
        let (Some(op), Some(adt)) = (OPERATORS.iter().find(|o| o.0 == name), ty.as_adt()) else {
            continue;
        };
        let own_rhs = tr.get_type_argument(1).is_none_or(|t| t == ty);
        if !ops.contains(&op.0) || !own_rhs {
            continue;
        }
        let java = items::adt_java_name(cx, adt);
        match out.iter_mut().find(|(j, _)| *j == java) {
            Some((_, ms)) => ms.push((op.1, op.2)),
            None => out.push((java, vec![(op.1, op.2)])),
        }
    }
    out.sort();
    out
}

const OPERATORS: [(&str, &str, &str); 9] = [
    ("Add", "+", "add"),
    ("Sub", "-", "sub"),
    ("Mul", "*", "mul"),
    ("Div", "/", "div"),
    ("Rem", "%", "rem"),
    ("BitAnd", "&", "bitand"),
    ("BitOr", "|", "bitor"),
    ("BitXor", "^", "bitxor"),
    ("Neg", "-", "neg"),
];

// `&a & &b`, `|`, `-`, `^` on sets build a new set, like Rust's operator impls.
fn set_op(
    cx: &mut Cx,
    b: &ast::BinExpr,
    a: ast::ArithOp,
    ordered: bool,
    t: &Ty,
    l: Expr,
    r: Expr,
) -> Expr {
    let new = match ordered
        .then(|| std_map::coll::ord_comparator(cx, t))
        .flatten()
    {
        Some(cmp) => format!("() -> new TreeSet<>({cmp})"),
        None if ordered => "TreeSet::new".into(),
        None => "HashSet::new".into(),
    };
    let (ls, rs) = (crate::emit::render_expr(&l), crate::emit::render_expr(&r));
    let stream = match a {
        ast::ArithOp::BitAnd => format!("{ls}.stream().filter({rs}::contains)"),
        ast::ArithOp::BitOr => format!("Stream.concat({ls}.stream(), {rs}.stream())"),
        ast::ArithOp::Sub => format!("{ls}.stream().filter(Predicate.not({rs}::contains))"),
        ast::ArithOp::BitXor if matches!((&l, &r), (Expr::Name(_), Expr::Name(_))) => format!(
            "Stream.concat({ls}.stream().filter(Predicate.not({rs}::contains)), {rs}.stream().filter(Predicate.not({ls}::contains)))"
        ),
        _ => return cx.unsupported(b.syntax(), "this operator on sets"),
    };
    Expr::raw(format!("{stream}.collect(Collectors.toCollection({new}))"))
}

fn lower_bin(cx: &mut Cx, b: &ast::BinExpr, out: &mut Vec<Stmt>) -> Expr {
    use ast::{BinaryOp, CmpOp, LogicOp};
    let (Some(lhs), Some(rhs), Some(op)) = (b.lhs(), b.rhs(), b.op_kind()) else {
        return cx.unsupported(b.syntax(), "binary expression");
    };
    if let BinaryOp::Assignment { op: aop } = op {
        return lower_assign(cx, &lhs, &rhs, aop, out);
    }
    let lt = cx.ty(&lhs);
    let rt = cx.ty(&rhs);
    // `T: Add<Output = T>`: Java has no operators on a type variable, so a helper switches on the
    // boxed number it holds.
    if let BinaryOp::ArithOp(a) = op
        && matches!(lt.strip_refs(), Ty::Param(_))
    {
        let sym = match a {
            ast::ArithOp::Add => '+',
            ast::ArithOp::Sub => '-',
            ast::ArithOp::Mul => '*',
            ast::ArithOp::Div => '/',
            ast::ArithOp::Rem => '%',
            ast::ArithOp::BitAnd => '&',
            ast::ArithOp::BitOr => '|',
            ast::ArithOp::BitXor => '^',
            _ => return cx.unsupported(b.syntax(), "shift of a generic type parameter"),
        };
        let l = lower_expr(cx, &lhs, out);
        let r = lower_expr(cx, &rhs, out);
        return generic_arith(cx, l, sym, r);
    }
    let l = lower_expr(cx, &lhs, out);
    // `a && <rhs needing statements>`: the statements may only run when `a` allows it
    // (`i < v.len() && matches!(v[i], ..)` must not index first).
    if let BinaryOp::LogicOp(lop) = op {
        let mut rhs_out = Vec::new();
        let r = lower_expr(cx, &rhs, &mut rhs_out);
        if rhs_out.is_empty() {
            out.extend(rhs_out);
            let sym = if lop == LogicOp::And { "&&" } else { "||" };
            return Expr::bin(l, sym, r);
        }
        let line = cx.line(b.syntax());
        let t = cx.fresh("cond");
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: "boolean".into(),
                name: t.clone(),
                init: Some(l),
            },
        ));
        rhs_out.push(Stmt::new(
            line,
            StmtKind::Expr(Expr::Assign(Box::new(Expr::name(&t)), "=", Box::new(r))),
        ));
        let cond = if lop == LogicOp::And {
            Expr::name(&t)
        } else {
            Expr::Unary("!", Box::new(Expr::name(&t)))
        };
        out.push(Stmt::new(
            line,
            StmtKind::If {
                cond,
                then: crate::jir::Block {
                    stmts: rhs_out,
                    close_line: line,
                },
                els: None,
            },
        ));
        return Expr::name(t);
    }
    let mut l = l;
    let mark = out.len();
    let r = lower_expr(cx, &rhs, out);
    if out.len() > mark && changes_state(cx, &rhs) {
        read_early(cx, &mut l, &lhs, mark, out);
    }
    // `Cell`/`RefCell` handles compare their contents, not the backing arrays.
    let l = std_map::ptr::content_value(cx, &lhs, l);
    let r = std_map::ptr::content_value(cx, &rhs, r);
    let (l, lt) = slots::plain(cx, &lhs, l, lt);
    let (r, rt) = slots::plain(cx, &rhs, r, rt);
    match op {
        BinaryOp::LogicOp(LogicOp::And) => Expr::bin(l, "&&", r),
        BinaryOp::LogicOp(LogicOp::Or) => Expr::bin(l, "||", r),
        BinaryOp::CmpOp(CmpOp::Eq { negated }) => {
            let l = unboxed_operand(cx, &lhs, &lt, l, &rhs, &r);
            equality(&lt, l, &rt, r, negated)
        }
        BinaryOp::CmpOp(CmpOp::Ord { ordering, strict }) => {
            let sym = match (ordering, strict) {
                (ast::Ordering::Less, true) => "<",
                (ast::Ordering::Less, false) => "<=",
                (ast::Ordering::Greater, true) => ">",
                (ast::Ordering::Greater, false) => ">=",
            };
            if let Ty::Big(_) = lt.strip_refs() {
                return std_map::big::compare(l, sym, r);
            }
            ordered(cx, &lt, l, &rt, r, sym)
        }
        BinaryOp::ArithOp(a) => {
            if let Ty::Big(i) = lt.strip_refs() {
                return std_map::big::arith(cx, a, *i, l, r, &rt);
            }
            if let Ty::Adt { .. } = lt.strip_refs() {
                return Expr::call(l, op_trait_method(a), vec![r]);
            }
            if is_duration(&lt) {
                return duration_op(cx, a, l, r, b.syntax());
            }
            if let Ty::Set { ordered, t } = lt.strip_refs() {
                return set_op(cx, b, a, *ordered, t, l, r);
            }
            // `impl Mul<Money> for i64` is a static method taking both operands.
            if let Some(f) = cx.sema.resolve_bin_expr(b)
                && let Some(call) = super::items::foreign_operator_call(cx, f, &l, &r)
            {
                return call;
            }
            if matches!(rt.strip_refs(), Ty::Adt { .. }) {
                return cx.unsupported(b.syntax(), "a user type on the right of an operator");
            }
            if let Some(e) = std_map::unsigned_arith(&lt, a, l.clone(), r.clone()) {
                return e;
            }
            let sym = arith_symbol(a, &lt);
            // A product landing in a 64-bit `usize` total must not overflow as int first.
            let (l, r) = match (cx.widens(b.syntax()), &rhs) {
                (true, ast::Expr::Literal(_)) if a != ast::ArithOp::Shl => {
                    (l, super::wide::as_long(r))
                }
                (true, _) => (super::wide::as_long(l), r),
                _ => (l, r),
            };
            match lt.strip_refs() {
                Ty::Int(i) => {
                    let wraps = erased_wrapper(cx, &lhs) == Some("Wrapping");
                    std_map::arith(l, sym, r, *i, wraps || std_map::plain_cut(sym))
                }
                _ => Expr::bin(l, sym, r),
            }
        }
        BinaryOp::Assignment { .. } => unreachable!(),
    }
}

// `l == r` / `l != r` (also `a.eq(&b)`).
pub(super) fn equality(lt: &Ty, l: Expr, rt: &Ty, r: Expr, negated: bool) -> Expr {
    if is_ordering(lt) || is_ordering(rt) {
        // `compareTo` may return any difference; only its sign is the Ordering.
        let (l, r) = ordering_operands(l, lt, r, rt);
        return Expr::bin(l, if negated { "!=" } else { "==" }, r);
    }
    if lt.is_primitive() && rt.is_primitive() {
        // Two boxed operands (`list.get(i) == list.get(j)`) would compare references.
        let l = if maybe_boxed(&l) && maybe_boxed(&r) {
            Expr::Cast(lt.strip_refs().java(), Box::new(l))
        } else {
            l
        };
        return Expr::bin(l, if negated { "!=" } else { "==" }, r);
    }
    // Simple mode: `v.get(i) == Some(c)` is `i < v.size() && v.get(i) == c`.
    let of = |e: &Expr| match e {
        Expr::Call {
            recv: Some(o),
            name,
            args,
        } if matches!(&**o, Expr::Raw(s) if s == "Optional")
            && name.ends_with("of")
            && args.len() == 1 =>
        {
            Some(args[0].clone())
        }
        _ => None,
    };
    let eq = match (
        crate::mode::simple(),
        std_map::guarded_some(&l),
        of(&r),
        lt.strip_refs(),
    ) {
        (true, Some((cond, v)), Some(c), Ty::Option(inner)) => {
            let same = if inner.is_primitive() {
                let v = if maybe_boxed(&v) && maybe_boxed(&c) {
                    Expr::Cast(inner.strip_refs().java(), Box::new(v))
                } else {
                    v
                };
                Expr::bin(v, "==", c)
            } else {
                Expr::call(v, "equals", vec![c])
            };
            Expr::bin(cond, "&&", same)
        }
        _ => Expr::call(l, "equals", vec![r]),
    };
    if negated {
        Expr::Unary("!", Box::new(eq))
    } else {
        eq
    }
}

// `nr < h` where `nr` may have wrapped to a huge `usize`, a negative `int`: `nr >= 0 && nr < h`.
fn wrapped_order(lt: &Ty, l: &Expr, rt: &Ty, r: &Expr, sym: &'static str) -> Option<Expr> {
    let wraps = |t: &Ty| matches!(t.strip_refs(), Ty::Int(Int::UsizeWrap));
    let plain = |e: &Expr| match e {
        Expr::Name(_) | Expr::Raw(_) => true,
        Expr::Field(o, _) => matches!(&**o, Expr::Name(_) | Expr::Raw(_)),
        _ => false,
    };
    let literal = |e: &Expr| matches!(e, Expr::Raw(s) if s.parse::<u32>().is_ok());
    let (a, b) = (wraps(lt) && !literal(l), wraps(rt) && !literal(r));
    if !a && !b {
        return (wraps(lt) || wraps(rt)).then(|| Expr::bin(l.clone(), sym, r.clone()));
    }
    let test = Expr::bin(l.clone(), sym, r.clone());
    let (side, less) = if a {
        (l, sym.starts_with('<'))
    } else {
        (r, sym.starts_with('>'))
    };
    // Java widens an int with its sign, which gives the right 64 bits.
    let long = |t: &Ty| matches!(t.strip_refs(), Ty::Int(i) if i.is_long());
    let bits = |t: &Ty| matches!(t.strip_refs(), Ty::Int(i) if i.is_long() && i.wraps());
    if a && b || !plain(side) || bits(lt) || bits(rt) {
        let cls = if long(lt) || long(rt) {
            "Long"
        } else {
            "Integer"
        };
        let cmp = Expr::static_call(
            &format!("{cls}.compareUnsigned"),
            vec![l.clone(), r.clone()],
        );
        return Some(Expr::bin(cmp, sym, Expr::raw("0")));
    }
    let zero = |op| Expr::bin(side.clone(), op, Expr::raw("0"));
    Some(if less {
        Expr::bin(zero(">="), "&&", test)
    } else {
        Expr::bin(zero("<"), "||", test)
    })
}

// `l < r` and the other orderings (also `a.lt(&b)`).
pub(super) fn ordered(cx: &mut Cx, lt: &Ty, l: Expr, rt: &Ty, r: Expr, sym: &'static str) -> Expr {
    if is_ordering(lt) || is_ordering(rt) {
        let (l, r) = ordering_operands(l, lt, r, rt);
        return Expr::bin(l, sym, r);
    }
    if let Some(e) = wrapped_order(lt, &l, rt, &r, sym) {
        return e;
    }
    // `limit < hash as usize`: one side that may use all 64 bits is enough.
    let unsigned = |t: &&Ty| matches!(t.strip_refs(), Ty::Int(i) if i.wraps());
    let ty = Some(rt).filter(unsigned).unwrap_or(lt);
    if let Some(cmp) = std_map::compare_expr(ty, l.clone(), r.clone()) {
        return Expr::bin(cmp, sym, Expr::raw("0"));
    }
    if lt.is_primitive() {
        return Expr::bin(l, sym, r);
    }
    let cmp = std_map::coll::ord_compare(cx, lt.strip_refs(), l, r);
    Expr::bin(cmp, sym, Expr::raw("0"))
}

// `a.lt(&b)`, `a.eq(&b)`, …: the comparison traits' methods are their operators.
pub fn lower_cmp_method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    f: ra_ap_hir::Function,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let name = f.name(cx.db).as_str().to_string();
    let sym = match name.as_str() {
        "lt" => "<",
        "le" => "<=",
        "gt" => ">",
        "ge" => ">=",
        "eq" | "ne" => "",
        _ => return None,
    };
    let assoc = ra_ap_hir::AsAssocItem::as_assoc_item(f, cx.db)?;
    let tr = match assoc.container(cx.db) {
        ra_ap_hir::AssocItemContainer::Trait(t) => t,
        ra_ap_hir::AssocItemContainer::Impl(i) => i.trait_(cx.db)?,
    };
    if !matches!(tr.name(cx.db).as_str(), "PartialOrd" | "PartialEq") {
        return None;
    }
    let lhs = m.receiver()?;
    let rhs = m.arg_list()?.args().next()?;
    let (lt, rt) = (cx.ty(&lhs), cx.ty(&rhs));
    let l = lower_expr(cx, &lhs, out);
    let r = lower_expr(cx, &rhs, out);
    let l = std_map::ptr::content_value(cx, &lhs, l);
    let r = std_map::ptr::content_value(cx, &rhs, r);
    let (l, lt) = slots::plain(cx, &lhs, l, lt);
    let (r, rt) = slots::plain(cx, &rhs, r, rt);
    Some(match name.as_str() {
        "eq" | "ne" => {
            let l = unboxed_operand(cx, &lhs, &lt, l, &rhs, &r);
            equality(&lt, l, &rt, r, name == "ne")
        }
        _ => ordered(cx, &lt, l, &rt, r, sym),
    })
}

// Calls that hand back a collection element or other boxed value.
// `|a, b| a == b`: two lambda parameters are boxed, and Java's `==` would compare references.
fn unboxed_operand(cx: &Cx, lhs: &ast::Expr, lt: &Ty, l: Expr, rhs: &ast::Expr, r: &Expr) -> Expr {
    let boxed = |a: &ast::Expr, e: &Expr| maybe_boxed(e) || is_lambda_param(cx, a);
    let param = is_lambda_param(cx, lhs) || is_lambda_param(cx, rhs);
    if lt.is_primitive() && param && boxed(lhs, &l) && boxed(rhs, r) {
        return Expr::Cast(lt.strip_refs().java(), Box::new(l));
    }
    l
}

fn is_lambda_param(cx: &Cx, e: &ast::Expr) -> bool {
    let e = match super::strip_parens(e) {
        ast::Expr::RefExpr(r) => r.expr(),
        ast::Expr::PrefixExpr(p) if p.op_kind() == Some(ast::UnaryOp::Deref) => p.expr(),
        e => return is_closure_binding(cx, &e),
    };
    e.is_some_and(|e| is_lambda_param(cx, &e))
}

// `x` or `&x` as a whole closure parameter; a destructured one is a typed local by then.
fn is_closure_binding(cx: &Cx, e: &ast::Expr) -> bool {
    let Some(src) = cx.local_of_path(e).and_then(|l| {
        let s = l.primary_source(cx.db);
        s.as_ident_pat().cloned()
    }) else {
        return false;
    };
    let mut node = src.syntax().parent();
    while let Some(n) = node {
        if ast::RefPat::can_cast(n.kind()) || ast::ParenPat::can_cast(n.kind()) {
            node = n.parent();
            continue;
        }
        return ast::Param::can_cast(n.kind())
            && n.ancestors()
                .nth(2)
                .is_some_and(|c| ast::ClosureExpr::can_cast(c.kind()));
    }
    false
}

pub(super) fn maybe_boxed(e: &Expr) -> bool {
    match e {
        Expr::Call { name, .. } => {
            matches!(
                name.as_str(),
                "get"
                    | "getKey"
                    | "getValue"
                    | "getFirst"
                    | "getLast"
                    | "peek"
                    | "peekFirst"
                    | "peekLast"
                    | "next"
                    | "orElseThrow"
                    | "orElse"
                    | "orElseGet"
                    | "getOrDefault"
                    | "apply"
                    | "unwrap"
                    | "removeLast"
                    | "removeFirst"
            ) || name.starts_with('_')
        }
        _ => false,
    }
}

// `std::cmp::Ordering` is an int whose sign is what matters.
fn is_ordering(t: &Ty) -> bool {
    matches!(t.strip_refs(), Ty::Ordering)
}

fn ordering_sign(e: Expr, t: &Ty) -> Expr {
    // An `Ordering` constant is already -1/0/1.
    let constant = matches!(&e, Expr::Raw(s) if s == "-1" || s == "0" || s == "1");
    if is_ordering(t) && !constant {
        std_map::signum(e)
    } else {
        e
    }
}

// Against 0 only the sign matters, so the raw int and the signum compare the same.
fn ordering_operands(l: Expr, lt: &Ty, r: Expr, rt: &Ty) -> (Expr, Expr) {
    let zero = |e: &Expr| matches!(e, Expr::Raw(s) if s == "0");
    if zero(&l) || zero(&r) {
        return (l, r);
    }
    (ordering_sign(l, lt), ordering_sign(r, rt))
}

pub fn arith_symbol(a: ast::ArithOp, lt: &Ty) -> &'static str {
    use ast::ArithOp::*;
    match a {
        Add => "+",
        Sub => "-",
        Mul => "*",
        Div => "/",
        Rem => "%",
        Shl => "<<",
        Shr => {
            if matches!(lt.strip_refs(), Ty::Int(i) if i.is_unsigned()) {
                ">>>"
            } else {
                ">>"
            }
        }
        BitXor => "^",
        BitOr => "|",
        BitAnd => "&",
    }
}

fn op_trait_method(a: ast::ArithOp) -> &'static str {
    use ast::ArithOp::*;
    match a {
        Add => "add",
        Sub => "sub",
        Mul => "mul",
        Div => "div",
        Rem => "rem",
        Shl => "shl",
        Shr => "shr",
        BitXor => "bitxor",
        BitOr => "bitor",
        BitAnd => "bitand",
    }
}

// Option methods whose `&mut` result points into the Option itself.
pub(super) fn option_ref_method(name: &str) -> bool {
    matches!(
        name,
        "as_mut"
            | "get_or_insert"
            | "get_or_insert_with"
            | "get_or_insert_default"
            | "insert"
            | "get_mut"
            | "get_or_init"
    )
}

// A `&mut` binding aliasing an `Option` place: `if let Some(ref mut x) = o`,
// `if let Some(x) = o.as_mut()`, or `let x = o.get_or_insert(v)`.
fn option_ref_place(cx: &mut Cx, inner: &ast::Expr, out: &mut Vec<Stmt>) -> Option<(Expr, Ty)> {
    let local = cx.local_of_path(inner)?;
    let scope = cx.enclosing_fn(inner.syntax())?;
    let ip = cx
        .expanded_descendants(&scope)
        .into_iter()
        .filter_map(ast::IdentPat::cast)
        .find(|ip| cx.sema.to_def(ip) == Some(local))?;
    let ty = cx.pat_ty(&ast::Pat::IdentPat(ip.clone()));
    if !matches!(ty, Ty::Ref { mutable: true, .. }) {
        return None;
    }
    let init = ip.syntax().ancestors().find_map(|n| {
        if let Some(l) = ast::LetStmt::cast(n.clone()) {
            return l.initializer();
        }
        if let Some(le) = ast::LetExpr::cast(n) {
            return le.expr();
        }
        None
    })?;
    let target_ast = match &init {
        ast::Expr::MethodCallExpr(mc) if option_ref_method(&mc.name_ref()?.text()) => {
            mc.receiver()?
        }
        ast::Expr::MethodCallExpr(_) => return None,
        e if ip.ref_token().is_some() && ip.mut_token().is_some() => e.clone(),
        _ => return None,
    };
    if !plain_place(&target_ast) {
        return None;
    }
    let inner_ty = match cx.ty(&target_ast).strip_refs() {
        Ty::Option(t) => (**t).clone(),
        _ => return None,
    };
    let target = lower_expr(cx, &target_ast, out);
    Some((target, inner_ty))
}

// The Option place of `o.get_or_insert(..)` / `get_or_insert_with` / `insert` when its value is
// immutable in Java (writes must replace the Optional's content).
fn option_fill_target(cx: &Cx, call: &ast::MethodCallExpr) -> Option<ast::Expr> {
    let name = call.name_ref()?.text().to_string();
    if !matches!(
        name.as_str(),
        "get_or_insert" | "get_or_insert_with" | "insert"
    ) {
        return None;
    }
    let o = call.receiver()?;
    match cx.ty(&o).strip_refs() {
        Ty::Option(t) if super::is_cell_value_ty(t) && plain_place(&o) => Some(o),
        _ => None,
    }
}

fn option_write(
    cx: &mut Cx,
    o: ast::Expr,
    lhs: &ast::Expr,
    sym: &'static str,
    r: Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    let elem_ty = match cx.ty(&o).strip_refs() {
        Ty::Option(t) => (**t).clone(),
        _ => Ty::Other("?".into()),
    };
    let target = lower_expr(cx, &o, out);
    let value = if sym == "=" {
        r
    } else {
        let cur = Expr::call(target.clone(), "get", vec![]);
        narrow_if_needed(
            Expr::bin(cur, static_op(sym.trim_end_matches('=')), r),
            &elem_ty,
        )
    };
    let _ = lhs;
    place_assign(
        cx,
        &o,
        "=",
        Expr::call(Expr::raw("Optional"), "of", vec![value]),
        out,
    )
}

fn plain_place(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::PathExpr(_) => true,
        ast::Expr::FieldExpr(f) => f.expr().is_some_and(|b| plain_place(&b)),
        ast::Expr::ParenExpr(p) => p.expr().is_some_and(|i| plain_place(&i)),
        _ => false,
    }
}

// `v`, an operation on a `ty`, cut back to what the type holds.
pub fn narrow_if_needed(v: Expr, ty: &Ty) -> Expr {
    let Ty::Int(i) = ty.strip_refs() else {
        return v;
    };
    match v {
        Expr::Binary(l, op, r) => {
            let cut = std_map::plain_cut(op) && !counts_up(*i, op, &r);
            std_map::arith(*l, op, *r, *i, cut)
        }
        v => v,
    }
}

// The operator of `x op= r` when Java's own `op=` would leave the type's range.
fn cut_assign(
    cx: &Cx,
    lhs: &ast::Expr,
    op: Option<ast::ArithOp>,
    r: &Expr,
    lt: &Ty,
) -> Option<&'static str> {
    let Ty::Int(i @ (Int::I8 | Int::I16 | Int::U8 | Int::U16 | Int::U32)) = lt.strip_refs() else {
        return None;
    };
    let op = arith_symbol(op?, lt);
    let wraps = erased_wrapper(cx, lhs) == Some("Wrapping");
    let cut = std_map::plain_cut(op) && !counts_up(*i, op, r);
    (matches!(op, "+" | "-" | "*" | "<<") && (wraps || cut)).then_some(op)
}

// `count += 1`: four billion steps of a `u32` counter are not checked.
fn counts_up(i: Int, op: &str, r: &Expr) -> bool {
    i == Int::U32 && op == "+" && matches!(r, Expr::Raw(s) if s == "1L")
}

fn lower_assign(
    cx: &mut Cx,
    lhs: &ast::Expr,
    rhs: &ast::Expr,
    op: Option<ast::ArithOp>,
    out: &mut Vec<Stmt>,
) -> Expr {
    if op.is_none()
        && let Some(e) = destructuring_assign(cx, lhs, rhs, out)
    {
        return e;
    }
    if let Some(place) = std_map::ptr::make_mut_place(cx, lhs) {
        return lower_assign(cx, &place, rhs, op, out);
    }
    if op.is_none() && std_map::sync::wait_assign(cx, lhs, rhs, out) {
        return Expr::raw("null");
    }
    if op.is_none()
        && let Some(e) = slots::repoint(cx, lhs, rhs, out)
    {
        return e;
    }
    // `*m.entry(k).or_insert(v) += x` is a map update, not an assignment to a value.
    if let Some(e) = std_map::lower_entry_assign(cx, lhs, op, rhs, out) {
        return e;
    }
    if op.is_none()
        && let Some(view) = cx.view_of(lhs)
        && let Some(e) = super::views::view_assign(cx, &view, rhs, out)
    {
        return e;
    }
    let mut held = match op {
        Some(_) => slots::hold_call(cx, lhs, out),
        None => Vec::new(),
    };
    let e = lower_plain_assign(cx, lhs, rhs, op, &mut held, out);
    slots::release(cx, held);
    e
}

fn lower_plain_assign(
    cx: &mut Cx,
    lhs: &ast::Expr,
    rhs: &ast::Expr,
    op: Option<ast::ArithOp>,
    held: &mut Vec<ra_ap_syntax::SyntaxNode>,
    out: &mut Vec<Stmt>,
) -> Expr {
    let lt = cx.ty(lhs);
    let mut r = lower_expr(cx, rhs, out);
    let overloaded = op.is_some() && matches!(lt.strip_refs(), Ty::Adt { .. });
    if !overloaded && super::eval_order::runs_first(cx, lhs, rhs) {
        let at = out.len();
        read_early(cx, &mut r, rhs, at, out);
    }
    let in_tuple = matches!(super::strip_parens(lhs), ast::Expr::FieldExpr(f)
        if f.expr().is_some_and(|b| matches!(cx.ty(&b).strip_refs(), Ty::Tuple(_) | Ty::Range { .. })));
    if !overloaded && (op.is_some() || in_tuple) {
        held.extend(super::eval_order::hold_indexes(cx, lhs, out));
    }
    let sym: &'static str = match op {
        None => "=",
        Some(a) => match arith_symbol(a, &lt) {
            "+" => "+=",
            "-" => "-=",
            "*" => "*=",
            "/" => "/=",
            "%" => "%=",
            "<<" => "<<=",
            ">>" => ">>=",
            ">>>" => ">>>=",
            "^" => "^=",
            "|" => "|=",
            _ => "&=",
        },
    };
    if let (Some(a), Ty::Adt { .. }) = (op, lt.strip_refs()) {
        let place = lower_expr(cx, lhs, out);
        let m = format!("{}_assign", op_trait_method(a));
        return Expr::call(place, m, vec![r]);
    }
    // `t += x` on a type parameter: `t = arith(t, '+', x)`.
    if op.is_some() && matches!(lt.strip_refs(), Ty::Param(_)) {
        let sym = sym.chars().next().unwrap_or('+');
        if sym == '<' || sym == '>' {
            return cx.unsupported(lhs.syntax(), "shift of a generic type parameter");
        }
        let cur = lower_expr(cx, lhs, out);
        let v = generic_arith(cx, cur, sym, r);
        return place_assign(cx, lhs, "=", v, out);
    }
    // `d += x` on an immutable java.time.Duration: `d = d.plus(x)`.
    if let Some(a) = op
        && is_duration(&lt)
    {
        let cur = lower_expr(cx, lhs, out);
        let v = duration_op(cx, a, cur, r, lhs.syntax());
        return place_assign(cx, lhs, "=", v, out);
    }
    // `x += y` on an immutable BigInteger: `x = x.add(y)`.
    if let Some(a) = op
        && let Ty::Big(i) = lt.strip_refs()
    {
        let i = *i;
        let cur = lower_expr(cx, lhs, out);
        let v = std_map::big::arith(cx, a, i, cur, r, &cx.ty(rhs));
        return place_assign(cx, lhs, "=", v, out);
    }
    // Java's `x += y` would carry a `u8` past 255: `x = (x + y) & 0xFF`.
    if let Some(sym) = cut_assign(cx, lhs, op, &r, &lt)
        && let Ty::Int(i) = lt.strip_refs()
    {
        let cur = lower_expr(cx, lhs, out);
        return place_assign(cx, lhs, "=", std_map::arith(cur, sym, r, *i, true), out);
    }
    // `x /= y` and `x %= y` on a `u64` need Java's unsigned methods.
    if let Some(a) = op
        && matches!(lt.strip_refs(), Ty::Int(i) if i.wraps())
        && matches!(a, ast::ArithOp::Div | ast::ArithOp::Rem)
    {
        let cur = lower_expr(cx, lhs, out);
        let v = std_map::unsigned_arith(&lt, a, cur, r).expect("a u64 division");
        return place_assign(cx, lhs, "=", v, out);
    }
    place_assign(cx, lhs, sym, r, out)
}

// `(a, b) = (b, a + b)` / `[x, y] = arr`: one assignment per place, all values read first.
fn destructuring_assign(
    cx: &mut Cx,
    lhs: &ast::Expr,
    rhs: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let places: Vec<ast::Expr> = match super::strip_parens(lhs) {
        ast::Expr::TupleExpr(t) => t.fields().collect(),
        ast::Expr::ArrayExpr(a) => a.exprs().collect(),
        _ => return None,
    };
    let line = cx.line(lhs.syntax());
    let is_hole = |p: &ast::Expr| matches!(p, ast::Expr::UnderscoreExpr(_));
    let values: Vec<ast::Expr> = match super::strip_parens(rhs) {
        ast::Expr::TupleExpr(t) => t.fields().collect(),
        ast::Expr::ArrayExpr(a) => a.exprs().collect(),
        _ => Vec::new(),
    };
    let mut lowered: Vec<Option<Expr>> = Vec::new();
    if values.len() == places.len() {
        let names = |e: &ast::Expr| -> Vec<String> {
            e.syntax()
                .descendants()
                .filter_map(ast::NameRef::cast)
                .map(|n| n.text().to_string())
                .collect()
        };
        let calls = |e: &ast::Expr| {
            e.syntax().descendants().any(|n| {
                ast::CallExpr::can_cast(n.kind()) || ast::MethodCallExpr::can_cast(n.kind())
            })
        };
        // A value reading a place assigned before it is read into a temporary first; so is an
        // earlier call, to keep Rust's evaluation order.
        let mut temp: Vec<bool> = (0..values.len())
            .map(|i| {
                let read = names(&values[i]);
                places[..i]
                    .iter()
                    .any(|q| !is_hole(q) && names(q).iter().any(|n| read.contains(n)))
            })
            .collect();
        for i in 0..temp.len() {
            if temp[i + 1..].contains(&true) && calls(&values[i]) {
                temp[i] = true;
            }
        }
        for (i, (p, v)) in places.iter().zip(&values).enumerate() {
            if is_hole(p) {
                let e = lower_expr(cx, v, out);
                if calls(v) {
                    stmt::push_discard(cx, out, line, e);
                }
                lowered.push(None);
                continue;
            }
            let ty = cx.ty(p);
            let e = lower_expr(cx, v, out);
            if !temp[i] {
                lowered.push(Some(e));
                continue;
            }
            let base = match super::strip_parens(p) {
                ast::Expr::PathExpr(pe) => format!("next_{}", pe.syntax().text()),
                ast::Expr::FieldExpr(f) => {
                    format!(
                        "next_{}",
                        f.name_ref()
                            .map(|n| n.text().to_string())
                            .unwrap_or_default()
                    )
                }
                _ => "next".to_string(),
            };
            let t = cx.fresh(&base);
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: stmt::decl_type(&ty),
                    name: t.clone(),
                    init: Some(e),
                },
            ));
            lowered.push(Some(Expr::name(t)));
        }
    } else {
        // Any other value: evaluate it once, then take it apart.
        let rt = cx.ty(rhs);
        let v = lower_expr(cx, rhs, out);
        let t = cx.fresh("parts");
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: stmt::decl_type(&rt),
                name: t.clone(),
                init: Some(v),
            },
        ));
        for (i, p) in places.iter().enumerate() {
            if is_hole(p) {
                lowered.push(None);
                continue;
            }
            lowered.push(Some(match rt.strip_refs() {
                Ty::Tuple(ts) => tuple_field(Expr::name(t.clone()), i, ts),
                Ty::Vec(_) => {
                    Expr::call(Expr::name(t.clone()), "get", vec![Expr::raw(i.to_string())])
                }
                _ => {
                    return cx
                        .unsupported(rhs.syntax(), "destructuring assignment from this value")
                        .into();
                }
            }));
        }
    }
    for (p, v) in places.iter().zip(lowered) {
        let Some(v) = v else { continue };
        let e = place_assign(cx, p, "=", v, out);
        out.push(Stmt::new(line, StmtKind::Expr(e)));
    }
    Some(Expr::raw(""))
}

pub(super) fn is_duration(t: &Ty) -> bool {
    matches!(t.strip_refs(), Ty::Other(n) if n == "Duration")
}

// `Duration` arithmetic: + and - with another Duration, * and / by an integer.
fn duration_op(
    cx: &mut Cx,
    a: ast::ArithOp,
    l: Expr,
    r: Expr,
    node: &ra_ap_syntax::SyntaxNode,
) -> Expr {
    let m = match a {
        ast::ArithOp::Add => "plus",
        ast::ArithOp::Sub => "minus",
        ast::ArithOp::Mul => "multipliedBy",
        ast::ArithOp::Div => "dividedBy",
        _ => return cx.unsupported(node, "this operator on a Duration"),
    };
    Expr::call(l, m, vec![r])
}

// Assignment to a Rust place expression. Index places use `set`/`put`.
// `x` in `**x` with `x: &mut Box<i32>`: Java has no Box.
fn unboxed(cx: &Cx, e: ast::Expr) -> ast::Expr {
    let boxed = cx.sema.type_of_expr(&e).and_then(|t| t.original.as_adt());
    match super::strip_parens(&e) {
        ast::Expr::PrefixExpr(p)
            if p.op_kind() == Some(ast::UnaryOp::Deref)
                && boxed.is_some_and(|a| a.name(cx.db).as_str() == "Box") =>
        {
            p.expr().unwrap_or(e)
        }
        _ => e,
    }
}

pub fn place_assign(
    cx: &mut Cx,
    lhs: &ast::Expr,
    sym: &'static str,
    r: Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    slots::note_enum_write(cx, lhs);
    if lhs.syntax().text() == "self" && cx.self_name == "this" {
        return cx.unsupported(lhs.syntax(), "assigning to `self`");
    }
    // `t.0 += 1`: Java tuples (`Map.Entry`, records) are immutable, so the place gets a new tuple.
    if let ast::Expr::FieldExpr(f) = super::strip_parens(lhs)
        && let Some(base) = f.expr()
        && let whole = cx.ty(&base).strip_refs().clone()
        && let Some(ts) = crate::tuples::parts(&whole)
    {
        return tuple_field_assign(cx, lhs, &base, &f, &whole, &ts, sym, r, out);
    }
    // `o.get_or_insert_with(f).push(c)` on a `String`/number: the receiver was lowered (and
    // filled) by the caller; the new value goes back into the Optional.
    if let ast::Expr::MethodCallExpr(call) = super::strip_parens(lhs)
        && let Some(o) = option_fill_target(cx, &call)
    {
        return option_write(cx, o, lhs, sym, r, out);
    }
    if let Some(b) = cx.builder_path(lhs) {
        return match sym {
            "+=" => Expr::call(Expr::name(b), "append", vec![super::fmt::as_any_value(r)]),
            "=" => {
                let args = if is_empty_string_expr(&r) {
                    vec![]
                } else {
                    vec![r]
                };
                let fresh = Expr::New {
                    ty: "StringBuilder".into(),
                    args,
                };
                Expr::Assign(Box::new(Expr::name(b)), "=", Box::new(fresh))
            }
            _ => cx.unsupported(
                lhs.syntax(),
                "compound assignment to a StringBuilder string",
            ),
        };
    }
    let alias_place = match lhs {
        ast::Expr::PrefixExpr(p) if p.op_kind() == Some(ast::UnaryOp::Deref) => {
            p.expr().map(|e| unboxed(cx, e))
        }
        ast::Expr::PathExpr(_) => Some(lhs.clone()),
        _ => None,
    };
    let slot = match alias_place.and_then(|e| cx.local_of_path(&e)) {
        Some(local) => cx.elem_aliases.get(&local).cloned(),
        None => super::entry::written_slot(cx, lhs)
            .map(|(map, key)| (map, key, super::ElemAliasKind::Map)),
    }
    .or_else(|| slots::written(cx, lhs, out));
    if let Some((place, _, super::ElemAliasKind::Place)) = slot {
        return Expr::Assign(Box::new(Expr::name(place)), sym, Box::new(r));
    }
    // `n += 1; self[0] = new St.Run(n);`: the variable holding the field stays current.
    if let Some((list, idx, kind)) = &slot
        && let super::ElemAliasKind::Variant { payload, .. } = kind
        && let Some(v) = &payload.var
    {
        let set = Expr::Assign(Box::new(Expr::name(v)), sym, Box::new(r));
        out.push(Stmt::new(cx.line(lhs.syntax()), StmtKind::Expr(set)));
        return alias_write(cx, list, idx, kind, Expr::name(v)).expect("a variant can be rebuilt");
    }
    if let Some((list, idx, kind)) = slot {
        let value = if sym == "=" {
            r
        } else {
            let elem_ty = cx.ty(lhs);
            let cur = alias_read(&list, &idx, &kind);
            narrow_if_needed(
                Expr::bin(cur, static_op(sym.trim_end_matches('=')), r),
                &elem_ty,
            )
        };
        return match alias_write(cx, &list, &idx, &kind, value) {
            Some(e) => e,
            None => cx.unsupported(lhs.syntax(), "assignment to a string's char"),
        };
    }
    match lhs {
        ast::Expr::IndexExpr(ix) => {
            let (Some(base), Some(index)) = (ix.base(), ix.index()) else {
                return cx.unsupported(lhs.syntax(), "index assignment");
            };
            let bt = cx.ty(&base);
            let mut b = lower_expr(cx, &base, out);
            let i = lower_expr(cx, &index, out);
            // `impl Deref` newtypes assign through their target.
            let mut bt = bt.clone();
            if let Some(target) = super::traits::deref_target(cx, &bt) {
                b = Expr::call(b, "deref", vec![]);
                bt = target;
            }
            if matches!(bt.strip_refs(), Ty::Adt { .. }) {
                let value = if sym == "=" {
                    r
                } else {
                    let cur = Expr::call(b.clone(), "index", vec![i.clone()]);
                    let elem_ty = cx.ty(lhs);
                    narrow_if_needed(
                        Expr::bin(cur, static_op(sym.trim_end_matches('=')), r),
                        &elem_ty,
                    )
                };
                return Expr::call(b, "index_mut_set", vec![i, value]);
            }
            if matches!(bt.strip_refs(), Ty::Deque(_)) {
                return cx.unsupported(lhs.syntax(), "assigning through `VecDeque` index");
            }
            let setter = if matches!(bt.strip_refs(), Ty::Map { .. }) {
                "put"
            } else {
                "set"
            };
            let value = if sym == "=" {
                r
            } else {
                let op = sym.trim_end_matches('=');
                let getter = Expr::call(b.clone(), "get", vec![i.clone()]);
                let elem_ty = cx.ty(lhs);
                narrow_if_needed(Expr::bin(getter, static_op(op), r), &elem_ty)
            };
            Expr::call(b, setter, vec![i, value])
        }
        ast::Expr::PrefixExpr(p) if p.op_kind() == Some(ast::UnaryOp::Deref) => {
            let inner = p.expr().unwrap();
            // `*v[0] += 1` on a `Vec<Box<i32>>`: the element is the number.
            let boxed = cx
                .sema
                .type_of_expr(&inner)
                .and_then(|t| t.original.as_adt());
            if boxed.is_some_and(|a| a.name(cx.db).as_str() == "Box")
                && matches!(super::strip_parens(&inner), ast::Expr::IndexExpr(_))
            {
                return place_assign(cx, &super::strip_parens(&inner), sym, r, out);
            }
            // `*n += 1` on a parameter the function returns (`mutret`): a plain local write.
            if cx
                .local_of_path(&inner)
                .is_some_and(|l| cx.returned_params.contains(&l))
            {
                let target = lower_expr(cx, &inner, out);
                return Expr::Assign(Box::new(target), sym, Box::new(r));
            }
            // `*o.get_or_insert(v) += 1`: fill `o`, then write the new value into it.
            if let ast::Expr::MethodCallExpr(call) = super::strip_parens(&inner)
                && let Some(o) = option_fill_target(cx, &call)
            {
                let _ = lower_expr(cx, &inner, out);
                return option_write(cx, o, lhs, sym, r, out);
            }
            if let Some((target, elem_ty)) = option_ref_place(cx, &inner, out) {
                let value = if sym == "=" {
                    r
                } else {
                    let cur = Expr::call(target.clone(), "get", vec![]);
                    narrow_if_needed(
                        Expr::bin(cur, static_op(sym.trim_end_matches('=')), r),
                        &elem_ty,
                    )
                };
                let value = narrow_if_needed(value, &elem_ty);
                return Expr::Assign(
                    Box::new(target),
                    "=",
                    Box::new(Expr::call(Expr::raw("Optional"), "of", vec![value])),
                );
            }
            // A struct behind `&mut`: Java can't swap the object, so its fields are overwritten.
            let line = cx.line(lhs.syntax());
            if sym == "="
                && let Some(e) = super::values::assign_through(cx, lhs, r.clone(), line, out)
            {
                return e;
            }
            if slots::is_guard(cx, &inner)
                && is_call_result(&inner)
                && std_map::ptr::opened(cx, &inner).is_none()
                && super::is_mut_ref_cell_ty(&cx.ty(&inner))
            {
                return cx.unsupported(lhs.syntax(), "a guard returned by a function");
            }
            if slots::is_guard(cx, &inner)
                && std_map::ptr::opened(cx, &inner)
                    .is_some_and(|c| std_map::ptr::shared_object(cx, &c))
            {
                slots::note_shared_write(cx, &inner);
                return cx.unsupported(lhs.syntax(), "replacing a shared object through a guard");
            }
            // A Java local holding a copy of an immutable value: the write would be lost.
            if cx.local_of_path(&inner).is_some()
                && cx.cell_path(&inner).is_none()
                && matches!(cx.ty(&inner), Ty::Ref { mutable: true, ref inner } if super::is_mut_ref_cell_ty(inner))
            {
                let what = slots::lost_write(cx, &inner);
                return cx.unsupported(lhs.syntax(), what);
            }
            if let Some(e) = std_map::lower_slot_assign(cx, &inner, sym, r.clone(), out) {
                return e;
            }
            if is_call_result(&inner)
                && matches!(cx.ty(&inner), Ty::Ref { mutable: true, ref inner } if super::is_mut_ref_cell_ty(inner))
            {
                return cx.unsupported(
                    lhs.syntax(),
                    "writing through a `&mut` returned by a call to a value Java can't share",
                );
            }
            // Java would only re-point its own variable.
            if sym == "="
                && cx
                    .local_of_path(&inner)
                    .is_some_and(|l| !cx.cells.contains(&l))
                && (cx.raw_ty(&inner).is_mut_reference() || slots::is_guard(cx, &inner))
            {
                return cx
                    .unsupported(lhs.syntax(), "replacing the whole value behind this `&mut`");
            }
            let place = lower_expr(cx, &inner, out);
            Expr::Assign(
                Box::new(super::calls::deref_place(cx, &inner, place)),
                sym,
                Box::new(r),
            )
        }
        _ => {
            // `if let Some(s) = o.as_mut() { s.push('!') }`: `s` holds a copy of an immutable
            // value, so the new value goes back into the Optional too.
            if matches!(lhs, ast::Expr::PathExpr(_))
                && let Some((target, elem_ty)) = option_ref_place(cx, lhs, out)
                && super::is_mut_ref_cell_ty(&elem_ty)
            {
                let place = lower_expr(cx, lhs, out);
                let updated = Expr::Assign(Box::new(place), sym, Box::new(r));
                return Expr::Assign(
                    Box::new(target),
                    "=",
                    Box::new(Expr::call(Expr::raw("Optional"), "of", vec![updated])),
                );
            }
            let place = lower_expr(cx, lhs, out);
            Expr::Assign(Box::new(place), sym, Box::new(r))
        }
    }
}

// `Wrapping` / `Reverse` from std, which Java erases to the value they hold.
pub(super) fn erased_wrapper(cx: &Cx, e: &ast::Expr) -> Option<&'static str> {
    let adt = cx
        .sema
        .type_of_expr(e)?
        .original
        .strip_references()
        .as_adt()?;
    if adt.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
        return None;
    }
    match adt.name(cx.db).as_str() {
        "Wrapping" => Some("Wrapping"),
        "Reverse" => Some("Reverse"),
        _ => None,
    }
}

// A closure's own parameter (`take_if(|x| *x > 10)`), or a never-written binding out of a call's
// result (`let (_, mid, _) = v.select_nth_unstable(i)`): it holds the value, so reads are fine.
// A pattern's `&mut` binding nothing writes through holds the value itself; borrows keep it current.
fn read_only_binding(cx: &Cx, e: &ast::Expr) -> bool {
    cx.local_of_path(e)
        .and_then(|l| l.primary_source(cx.db).into_ident_pat())
        .is_some_and(|ip| {
            ip.syntax()
                .parent()
                .is_some_and(|p| !ast::LetStmt::can_cast(p.kind()))
                && !super::stmt::written_through(cx, &ip)
        })
}

fn closure_param(cx: &Cx, e: &ast::Expr) -> bool {
    if let ast::Expr::PrefixExpr(p) = super::strip_parens(e) {
        return p.expr().is_some_and(|i| closure_param(cx, &i));
    }
    let Some(ip) = cx
        .local_of_path(e)
        .and_then(|l| l.primary_source(cx.db).into_ident_pat())
    else {
        return false;
    };
    let in_closure = ip
        .syntax()
        .ancestors()
        .find_map(ast::Param::cast)
        .and_then(|p| p.syntax().parent()?.parent())
        .is_some_and(|n| ast::ClosureExpr::can_cast(n.kind()));
    in_closure
        || ip
            .syntax()
            .ancestors()
            .find_map(ast::LetStmt::cast)
            .and_then(|l| l.initializer())
            .is_some_and(|i| is_call_result(&i))
            && !super::stmt::written_through(cx, &ip)
}

// A value produced by a call (`f()?`, `m.get_mut(k).unwrap()`), not a place Java could share.
pub fn is_call_result(e: &ast::Expr) -> bool {
    match super::strip_parens(e) {
        ast::Expr::CallExpr(_) | ast::Expr::MethodCallExpr(_) => true,
        ast::Expr::TryExpr(t) => t.expr().is_some_and(|i| is_call_result(&i)),
        _ => false,
    }
}

fn static_op(op: &str) -> &'static str {
    match op {
        "+" => "+",
        "-" => "-",
        "*" => "*",
        "/" => "/",
        "%" => "%",
        "<<" => "<<",
        ">>" => ">>",
        ">>>" => ">>>",
        "^" => "^",
        "|" => "|",
        _ => "&",
    }
}

fn lower_prefix(cx: &mut Cx, p: &ast::PrefixExpr, out: &mut Vec<Stmt>) -> Expr {
    let Some(inner) = p.expr() else {
        return cx.unsupported(p.syntax(), "prefix expression");
    };
    let ty = cx.ty(&inner);
    let v = lower_expr(cx, &inner, out);
    match p.op_kind() {
        Some(ast::UnaryOp::Neg) => {
            if let Ty::Big(i) = ty.strip_refs() {
                // `-123i128` is one literal, not a negated one.
                if let ast::Expr::Literal(l) = super::strip_parens(&inner)
                    && let ast::LiteralKind::IntNumber(n) = l.kind()
                    && let Some(e) = std_map::big::lit(&format!("-{}", split_suffix(n.text()).0))
                {
                    return e;
                }
                return std_map::big::neg(cx, *i, v);
            }
            if let Ty::Param(_) = ty.strip_refs() {
                generic_neg(cx, v)
            } else if let Ty::Adt { .. } = ty.strip_refs() {
                Expr::call(v, "neg", vec![])
            } else {
                let literal = matches!(super::strip_parens(&inner), ast::Expr::Literal(_));
                let wraps = erased_wrapper(cx, &inner) == Some("Wrapping");
                match ty.strip_refs() {
                    Ty::Int(i) if !literal && (wraps || std_map::plain_cut("-")) => {
                        std_map::fit(Expr::Unary("-", Box::new(v)), *i)
                    }
                    _ => Expr::Unary("-", Box::new(v)),
                }
            }
        }
        Some(ast::UnaryOp::Not) => {
            // `!view.is_empty()` on int offsets: `start < length` reads better than `!(start >= length)`.
            if let ast::Expr::MethodCallExpr(m) = super::strip_parens(&inner)
                && m.name_ref().is_some_and(|n| n.text() == "is_empty")
                && m.receiver().is_some_and(|r| cx.view_of(&r).is_some())
                && let Expr::Binary(a, ">=", b) = v
            {
                return Expr::Binary(a, "<", b);
            }
            if ty.strip_refs() == &Ty::Bool {
                Expr::Unary("!", Box::new(v))
            } else if let Ty::Big(i) = ty.strip_refs() {
                std_map::big::not(cx, *i, v)
            } else if matches!(ty.strip_refs(), Ty::Adt { .. }) {
                Expr::call(v, "not", vec![])
            } else if let Ty::Int(i) = ty.strip_refs() {
                // A `u8` is a Java int: `~5` is -6, not 250.
                std_map::fit(Expr::Unary("~", Box::new(v)), *i)
            } else {
                Expr::Unary("~", Box::new(v))
            }
        }
        Some(ast::UnaryOp::Deref) => {
            if let Some((target, _)) = option_ref_place(cx, &inner, out) {
                return Expr::call(target, "get", vec![]);
            }
            // `*c` on a `Cell`/`RefCell` handle: the array's only element.
            if std_map::ptr::is_array(cx, &inner).is_some() && std_map::ptr::is_handle(cx, &inner) {
                return Expr::raw(format!("{}[0]", crate::emit::render_expr(&v)));
            }
            // Cells (`n[0]`) and iter_mut aliases (`v.get(i)`) were resolved when lowering `inner`.
            let resolved = |cx: &Cx| {
                cx.cell_path(&inner).is_some()
                    || cx.handle_path(&inner).is_some()
                    || cx.local_of_path(&inner).is_some_and(|l| {
                        cx.returned_params.contains(&l) || cx.elem_aliases.contains_key(&l)
                    })
                    || closure_param(cx, &inner)
                    || slots::holds(cx, &inner)
            };
            if let Ty::Ref {
                mutable: true,
                inner: t,
            } = &ty
                && (t.is_primitive() || t.is_str())
                && !is_call_result(&inner)
                && !resolved(cx)
                && !read_only_binding(cx, &inner)
            {
                return cx.unsupported(p.syntax(), "deref of a `&mut` primitive/String (cell)");
            }
            super::calls::deref_place(cx, &inner, v)
        }
        None => cx.unsupported(p.syntax(), "prefix operator"),
    }
}

fn lower_field(cx: &mut Cx, f: &ast::FieldExpr, out: &mut Vec<Stmt>) -> Expr {
    let Some(base) = f.expr() else {
        return cx.unsupported(f.syntax(), "field access");
    };
    let bt = cx.ty(&base);
    let first = f.name_ref().is_some_and(|n| n.text() == "start");
    if matches!(bt.strip_refs(), Ty::Range { .. })
        && let Some(bound) = super::ranges::value_bound(cx, &base, first, out)
    {
        return bound;
    }
    let b = lower_expr(cx, &base, out);
    if let Some(idx) = f.index_token() {
        let i: usize = idx.text().parse().unwrap_or(0);
        if let Ty::Tuple(ts) = bt.strip_refs() {
            return tuple_field(b, i, ts);
        }
        return Expr::Field(Box::new(b), format!("_{i}"));
    }
    let name = f
        .name_ref()
        .map(|n| n.text().to_string())
        .unwrap_or_default();
    if matches!(bt.strip_refs(), Ty::Iter(_)) && matches!(name.as_str(), "start" | "end") {
        return cx.unsupported(f.syntax(), "a bound of a range kept as a value");
    }
    let name = if !name.is_empty() && name.chars().all(|c| c.is_ascii_digit()) {
        // rust-analyzer reports `t.1` as a name_ref; tuples are Map.Entry/TupleN, not records.
        if let Ty::Tuple(ts) = bt.strip_refs() {
            return tuple_field(b, name.parse().unwrap_or(0), ts);
        }
        // `Wrapping(x).0` / `Reverse(x).0`: the wrapper is erased to `x`.
        if erased_wrapper(cx, &base).is_some() {
            return b;
        }
        format!("_{name}")
    } else {
        super::escape_keyword(&name)
    };
    let owner = match cx.sema.resolve_field(f).and_then(|r| r.left()) {
        Some(fd) => match fd.parent_def(cx.db) {
            ra_ap_hir::Variant::Struct(s) => Some(s),
            _ => None,
        },
        None => None,
    };
    let field = if owner.is_some_and(|s| items::foreign_record(cx, s)) {
        Expr::call(b, name, vec![])
    } else {
        Expr::Field(Box::new(b), name)
    };
    // In `impl Wrap<i32>` the Java field is still `T value`: cast it to the concrete type.
    let generic_field = matches!(&base, ast::Expr::PathExpr(p) if p.syntax().text() == "self")
        && cx
            .sema
            .resolve_field(f)
            .and_then(|r| r.left())
            .is_some_and(|fd| fd.ty(cx.db).as_type_param(cx.db).is_some());
    let actual = cx.ty(&ast::Expr::FieldExpr(f.clone()));
    if generic_field
        && actual.is_nameable()
        && !matches!(actual.strip_refs(), Ty::Param(_) | Ty::Iter(_))
    {
        return Expr::Cast(actual.strip_refs().boxed(), Box::new(field));
    }
    field
}

pub fn tuple_field(b: Expr, i: usize, ts: &[Ty]) -> Expr {
    Expr::call(b, crate::tuples::accessor(ts, i), vec![])
}

// The result of a closure passed to a method, `Some(..)` around it or not.
fn returned_untyped(node: &SyntaxNode) -> bool {
    for n in node.ancestors().skip(1) {
        if let Some(c) = ast::ClosureExpr::cast(n.clone()) {
            let call = c.syntax().parent().and_then(|a| a.parent());
            return call.is_some_and(|m| ast::MethodCallExpr::can_cast(m.kind()));
        }
        let wraps = match ast::Expr::cast(n.clone()) {
            Some(ast::Expr::CallExpr(c)) => c.expr().is_some_and(|f| {
                matches!(f.syntax().text().to_string().as_str(), "Some" | "Reverse")
            }),
            Some(e) => matches!(
                e,
                ast::Expr::ParenExpr(_)
                    | ast::Expr::BlockExpr(_)
                    | ast::Expr::IfExpr(_)
                    | ast::Expr::MatchExpr(_)
                    | ast::Expr::ReturnExpr(_)
            ),
            None => !ast::Stmt::can_cast(n.kind()) || ast::ExprStmt::can_cast(n.kind()),
        };
        if !wraps {
            return false;
        }
    }
    false
}

// `.map(x -> new Tuple3<>(1, 2, new Node.Leaf(x)))` would infer a tuple of `Leaf`, not of `Node`.
fn typed_variants(ty: &Ty, tuple: Expr) -> Expr {
    let Ty::Tuple(ts) = ty.strip_refs() else {
        return tuple;
    };
    let args = match &tuple {
        Expr::New { args, .. } | Expr::Call { args, .. } => args,
        _ => return tuple,
    };
    let variant = args.iter().zip(ts).any(|(a, t)| {
        matches!((a, t.strip_refs()), (Expr::New { ty, .. }, Ty::Adt { java, .. })
            if ty.strip_prefix(java.as_str()).is_some_and(|r| r.starts_with('.')))
    });
    if !variant || !ty.is_nameable() {
        return tuple;
    }
    let types: Vec<String> = ts.iter().map(Ty::boxed).collect();
    let types = types.join(", ");
    match tuple {
        Expr::New { ty, args } if ty.ends_with("<>") => Expr::New {
            ty: format!("{}<{types}>", ty.trim_end_matches("<>")),
            args,
        },
        Expr::Call { recv, name, args } if name == "entry" => Expr::Call {
            recv,
            name: format!("<{types}>entry"),
            args,
        },
        t => t,
    }
}

pub fn tuple_expr(cx: &mut Cx, ty: &Ty, args: Vec<Expr>) -> Expr {
    if matches!(ty.strip_refs(), Ty::Range { .. })
        && let [start, end] = args.as_slice()
    {
        return super::ranges::new(ty, start.clone(), end.clone());
    }
    if let Ty::Tuple(ts) = ty.strip_refs()
        && let Some(n) = crate::tuples::named(ts)
    {
        return Expr::New { ty: n.name, args };
    }
    match args.len() {
        0 => Expr::raw("null"),
        2 => Expr::Call {
            recv: Some(Box::new(Expr::raw("Map"))),
            name: "entry".into(),
            args,
        },
        n => {
            items::need_tuple(cx, n);
            let _ = ty;
            Expr::New {
                ty: format!("Tuple{n}<>"),
                args,
            }
        }
    }
}

// The current value behind an element alias.
pub(super) fn alias_read(list: &str, idx: &str, kind: &super::ElemAliasKind) -> Expr {
    use super::ElemAliasKind as K;
    let (l, i) = (Expr::name(list.to_string()), Expr::name(idx.to_string()));
    match kind {
        K::Entry => Expr::call(l, "getValue", vec![]),
        K::Char => Expr::call(l, "charAt", vec![i]),
        K::Slot => Expr::call(l, "get", vec![]),
        K::Place => l,
        K::Some(slot) => Expr::call(alias_read(list, idx, slot), "get", vec![]),
        K::List | K::Map => Expr::call(l, "get", vec![i]),
        K::Variant { slot, payload } => match &payload.var {
            Some(v) => Expr::name(v),
            None => {
                let whole = alias_read(list, idx, slot);
                variant_field(whole, payload, payload.at)
            }
        },
        K::Field { slot, index, whole } => Expr::call(
            alias_read(list, idx, slot),
            crate::tuples::part_name(whole, *index),
            vec![],
        ),
    }
}

fn variant_field(whole: Expr, p: &super::Payload, at: usize) -> Expr {
    let cast = Expr::Cast(p.cast.clone(), Box::new(whole));
    Expr::call(cast, p.fields[at].clone(), vec![])
}

// Stores `value` through an element alias; `None` for a read-only one.
pub(super) fn alias_write(
    cx: &mut Cx,
    list: &str,
    idx: &str,
    kind: &super::ElemAliasKind,
    value: Expr,
) -> Option<Expr> {
    use super::ElemAliasKind as K;
    let (l, i) = (Expr::name(list.to_string()), Expr::name(idx.to_string()));
    Some(match kind {
        K::Entry => Expr::call(l, "setValue", vec![value]),
        K::Map => Expr::call(l, "put", vec![i, value]),
        K::List => Expr::call(l, "set", vec![i, value]),
        K::Char => return None,
        K::Slot => Expr::call(l, "set", vec![value]),
        K::Place => Expr::Assign(Box::new(l), "=", Box::new(value)),
        K::Some(slot) => {
            let filled = Expr::call(Expr::raw("Optional"), "of", vec![value]);
            return alias_write(cx, list, idx, slot, filled);
        }
        K::Variant { slot, payload } => {
            let cur = alias_read(list, idx, slot);
            let parts = cx.variant_parts.get(&payload.pat);
            let parts = parts.cloned().unwrap_or_default();
            let args = (0..payload.fields.len())
                .map(|j| match parts.get(j).cloned().flatten() {
                    _ if j == payload.at => value.clone(),
                    Some(v) => Expr::name(v),
                    None => variant_field(cur.clone(), payload, j),
                })
                .collect();
            let ty = payload.ctor.clone();
            return alias_write(cx, list, idx, slot, Expr::New { ty, args });
        }
        K::Field { slot, index, whole } => {
            let cur = alias_read(list, idx, slot);
            let count = crate::tuples::parts(whole).map_or(0, |ts| ts.len());
            let fields = (0..count)
                .map(|j| match j {
                    _ if j == *index => value.clone(),
                    _ => Expr::call(cur.clone(), crate::tuples::part_name(whole, j), vec![]),
                })
                .collect();
            let rebuilt = tuple_expr(cx, whole, fields);
            return alias_write(cx, list, idx, slot, rebuilt);
        }
    })
}

// True for an index expression of the shape `v[v.len() - 1]`.
fn last_index(base: &ast::Expr, index: &ast::Expr) -> bool {
    let ast::Expr::BinExpr(b) = index else {
        return false;
    };
    if !matches!(b.op_kind(), Some(ast::BinaryOp::ArithOp(ast::ArithOp::Sub))) {
        return false;
    }
    let (Some(lhs), Some(rhs)) = (b.lhs(), b.rhs()) else {
        return false;
    };
    if rhs.syntax().text().to_string() != "1" {
        return false;
    }
    let ast::Expr::MethodCallExpr(m) = lhs else {
        return false;
    };
    m.name_ref().is_some_and(|n| n.text() == "len")
        && m.receiver()
            .is_some_and(|r| r.syntax().text().to_string() == base.syntax().text().to_string())
}

pub fn is_empty_string_expr(e: &Expr) -> bool {
    matches!(e, Expr::Raw(s) if s == "\"\"")
}

// `f(&mut node.left)` as a whole statement: the field goes into a one-element array for the call
// and is written back right after the statement (Rust's borrow keeps everything else off it).
// A value with no place behind it (`0`, `x + 1`, `f()`).
pub(super) fn is_temporary(e: &ast::Expr) -> bool {
    match super::strip_parens(e) {
        ast::Expr::Literal(_)
        | ast::Expr::BinExpr(_)
        | ast::Expr::CallExpr(_)
        | ast::Expr::MethodCallExpr(_)
        | ast::Expr::MacroExpr(_)
        | ast::Expr::CastExpr(_) => true,
        ast::Expr::PrefixExpr(p) => p.op_kind() != Some(ast::UnaryOp::Deref),
        _ => false,
    }
}

pub(super) fn write_back_cell(
    cx: &mut Cx,
    arg: &ra_ap_syntax::SyntaxNode,
    inner: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let call = cx.write_back_call.clone()?;
    let list = arg.parent()?;
    // An argument, or the receiver of a method taking its `self` in an array.
    if list != call && (!ast::ArgList::can_cast(list.kind()) || list.parent()? != call) {
        return None;
    }
    let mut held = slots::hold_call(cx, inner, out);
    slots::hold(cx, inner, out, &mut held);
    let cell = write_back_place(cx, arg, inner, out);
    slots::release(cx, held);
    Some(cell)
}

fn write_back_place(
    cx: &mut Cx,
    arg: &ra_ap_syntax::SyntaxNode,
    inner: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    let line = cx.line(arg);
    let elem = cx.ty(inner).strip_refs().java();
    let current = lower_expr(cx, inner, out);
    let base = match inner {
        ast::Expr::FieldExpr(f) => f
            .name_ref()
            .map(|n| n.text().to_string())
            .filter(|n| !n.starts_with(|c: char| c.is_ascii_digit()))
            .unwrap_or_else(|| "cell".into()),
        _ => "cell".into(),
    };
    let name = cx.fresh(&base);
    // Java can't create `Optional<T>[]`; the raw array is the usual workaround.
    let raw = elem.split('<').next().unwrap_or(&elem).to_string();
    let init = if raw == elem {
        format!("{{{}}}", crate::emit::render_expr(&current))
    } else {
        format!("new {raw}[]{{{}}}", crate::emit::render_expr(&current))
    };
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: format!("{elem}[]"),
            name: name.clone(),
            init: Some(Expr::raw(init)),
        },
    ));
    let mut back = Vec::new();
    let assign = place_assign(cx, inner, "=", Expr::raw(format!("{name}[0]")), &mut back);
    back.push(Stmt::new(line, StmtKind::Expr(assign)));
    cx.write_backs.extend(back);
    Expr::name(name)
}

#[allow(clippy::too_many_arguments)]
fn tuple_field_assign(
    cx: &mut Cx,
    lhs: &ast::Expr,
    base: &ast::Expr,
    f: &ast::FieldExpr,
    whole: &Ty,
    ts: &[Ty],
    sym: &'static str,
    r: Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    let index = f.name_ref().and_then(|n| match &*n.text() {
        "start" => Some(0),
        "end" => Some(1),
        n => n.parse::<usize>().ok(),
    });
    // `m.entry(k).or_insert((0, 0)).0 += 1`
    if let Some(index) = index
        && is_call_result(base)
        && !slots::holds(cx, base)
        && let Some((list, at, slot)) = stmt::slot_source(cx, base, whole, out)
    {
        let kind = super::ElemAliasKind::Field {
            slot: Box::new(slot),
            index,
            whole: whole.clone(),
        };
        let value = match sym {
            "=" => r,
            _ => {
                let cur = alias_read(&list, &at, &kind);
                let op = static_op(sym.trim_end_matches('='));
                narrow_if_needed(Expr::bin(cur, op, r), &ts[index])
            }
        };
        return alias_write(cx, &list, &at, &kind, value)
            .unwrap_or_else(|| cx.unsupported(lhs.syntax(), "assigning a tuple field here"));
    }
    let through_ref = matches!(cx.ty(base), Ty::Ref { .. })
        && cx.cell_path(base).is_none()
        && !slots::holds(cx, base)
        && cx
            .local_of_path(base)
            .is_some_and(|l| !cx.elem_aliases.contains_key(&l));
    let same_place = stable_place(base) || super::eval_order::is_repeatable(cx, base);
    let Some(index) = index.filter(|i| *i < ts.len() && same_place && !through_ref) else {
        return cx.unsupported(lhs.syntax(), "assigning a tuple field here");
    };
    let b = crate::emit::render_expr(&lower_expr(cx, base, out));
    let getter = |j: usize| Expr::raw(format!("{b}.{}()", crate::tuples::part_name(whole, j)));
    let fields = (0..ts.len())
        .map(|j| match j {
            _ if j != index => getter(j),
            _ if sym == "=" => r.clone(),
            _ => narrow_if_needed(
                Expr::bin(getter(j), static_op(sym.trim_end_matches('=')), r.clone()),
                &ts[j],
            ),
        })
        .collect();
    let rebuilt = tuple_expr(cx, whole, fields);
    place_assign(cx, base, "=", rebuilt, out)
}

// A place that can be read now and assigned after the call: fields/indexes over a local or `self`.
pub(super) fn stable_place(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::PathExpr(_) => true,
        ast::Expr::FieldExpr(f) => f.expr().is_some_and(|b| stable_place(&b)),
        ast::Expr::IndexExpr(i) => {
            i.base().is_some_and(|b| stable_place(&b))
                && i.index()
                    .is_some_and(|ix| matches!(ix, ast::Expr::PathExpr(_) | ast::Expr::Literal(_)))
        }
        ast::Expr::ParenExpr(p) => p.expr().is_some_and(|x| stable_place(&x)),
        // `self.vars.borrow_mut()` is the map itself in Java.
        ast::Expr::MethodCallExpr(m) => {
            m.name_ref().is_some_and(|n| n.text() == "borrow_mut")
                && m.receiver().is_some_and(|r| stable_place(&r))
        }
        _ => false,
    }
}

// The string `s` of an `s.as_bytes()` expression (bytes and Java char codes agree for ASCII).
pub fn as_bytes_receiver(cx: &Cx, e: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::MethodCallExpr(m) = super::strip_parens(e) else {
        return None;
    };
    let recv = m.receiver()?;
    (m.name_ref()?.text() == "as_bytes" && cx.ty(&recv).is_str()).then_some(recv)
}

fn lower_index(cx: &mut Cx, i: &ast::IndexExpr, out: &mut Vec<Stmt>) -> Expr {
    let (Some(base), Some(index)) = (i.base(), i.index()) else {
        return cx.unsupported(i.syntax(), "index expression");
    };
    let bt = cx.ty(&base);
    if let (ast::Expr::RangeExpr(r), Some(view)) = (&index, cx.view_of(&base)) {
        return super::views::view_slice(cx, &view, r, out);
    }
    // `s.as_bytes()[i]` reads one char code instead of copying the string into a list.
    if !matches!(index, ast::Expr::RangeExpr(_))
        && !super::ranges::is_value(cx, &index)
        && let Some(s) = as_bytes_receiver(cx, &base)
    {
        let s = lower_expr(cx, &s, out);
        let ix = lower_expr(cx, &index, out);
        return Expr::Cast("int".into(), Box::new(Expr::call(s, "charAt", vec![ix])));
    }
    // `v[v.len() - 1]` is the last element, which Java 21 spells `getLast()`.
    if last_index(&base, &index) && matches!(bt.strip_refs(), Ty::Vec(_) | Ty::Deque(_)) {
        let b = lower_expr(cx, &base, out);
        return Expr::call(b, "getLast", vec![]);
    }
    // `dq[0]`: ArrayDeque has no random access, but its ends are O(1).
    if matches!(bt.strip_refs(), Ty::Deque(_)) && index.syntax().text() == "0" {
        let b = lower_expr(cx, &base, out);
        return Expr::call(b, "getFirst", vec![]);
    }
    let by_range = matches!(index, ast::Expr::RangeExpr(_)) || super::ranges::is_value(cx, &index);
    if by_range && !matches!(bt.strip_refs(), Ty::Adt { .. } | Ty::Map { .. }) {
        let b = lower_expr(cx, &base, out);
        return std_map::lower_slice_range(cx, b, &bt, &index, out);
    }
    // `impl Deref` newtypes index through their target.
    if let Some(target) = super::traits::deref_target(cx, &bt) {
        let b = Expr::call(lower_expr(cx, &base, out), "deref", vec![]);
        let ix = lower_expr(cx, &index, out);
        return match target.strip_refs() {
            Ty::Str => Expr::call(b, "charAt", vec![ix]),
            _ => Expr::call(b, "get", vec![ix]),
        };
    }
    if matches!(bt.strip_refs(), Ty::Adt { .. }) {
        let b = lower_expr(cx, &base, out);
        let ix = lower_expr(cx, &index, out);
        return Expr::call(b, "index", vec![ix]);
    }
    if !matches!(
        bt.strip_refs(),
        Ty::Vec(_) | Ty::Deque(_) | Ty::Map { .. } | Ty::Str
    ) {
        return cx.unsupported(i.syntax(), "indexing this type");
    }
    let b = lower_expr(cx, &base, out);
    let ix = lower_expr(cx, &index, out);
    match bt.strip_refs() {
        Ty::Str => Expr::call(b, "charAt", vec![ix]),
        Ty::Deque(_) => {
            let d = cx.warn(i.syntax(), "indexing a `VecDeque` takes O(i) in Java");
            d.label = "`ArrayDeque` has no random access".into();
            d.help = Some("use a `Vec`, or `front()` and `back()` for the ends".into());
            Expr::call(
                Expr::call(
                    Expr::call(Expr::call(b, "stream", vec![]), "skip", vec![ix]),
                    "findFirst",
                    vec![],
                ),
                "orElseThrow",
                vec![],
            )
        }
        _ => Expr::call(b, "get", vec![ix]),
    }
}

// A `long` as an `int`; a boxed one has to be unboxed first.
pub fn narrowed(cx: &Cx, e: &ast::Expr, v: Expr) -> Expr {
    let boxed = maybe_boxed(&v) || (matches!(v, Expr::Name(_)) && closure_param(cx, e));
    let v = match boxed {
        true => Expr::Cast("long".into(), Box::new(v)),
        false => v,
    };
    Expr::Cast("int".into(), Box::new(v))
}

fn lower_cast(cx: &mut Cx, c: &ast::CastExpr, out: &mut Vec<Stmt>) -> Expr {
    let (Some(inner), Some(t)) = (c.expr(), c.ty()) else {
        return cx.unsupported(c.syntax(), "cast");
    };
    let from = cx.ty(&inner);
    let to = cx.widened(c.syntax(), cx.type_ref(&t));
    let v = lower_expr(cx, &inner, out);
    let (from, to) = (from.strip_refs().clone(), to.strip_refs().clone());
    // `ord as i32` is -1/0/1; a Java comparison result may be any difference.
    if from == Ty::Ordering && matches!(to, Ty::Int(_)) {
        return ordering_sign(v, &from);
    }
    // A boxed `Long` (`it.next()`) can't be narrowed to `int` in one cast (unbox, then widen is
    // fine): unbox it first.
    let rank = |t: &str| match t {
        "byte" => 1,
        "short" | "char" => 2,
        "int" => 3,
        "long" => 4,
        "float" => 5,
        "double" => 6,
        _ => 0,
    };
    let (fj, tj) = (from.java(), to.java());
    let small = matches!(to.strip_refs(), Ty::Int(i) if i.bits() < 32);
    let narrowing = rank(&tj) > 0 && (rank(&fj) > rank(&tj) || small && fj == "int")
        || (tj == "char" && fj != "char");
    // Closure parameters are boxed too (`n -> cache.get((int) (long) n)` in a `Function<Long, _>`).
    let boxed = maybe_boxed(&v) || (matches!(v, Expr::Name(_)) && closure_param(cx, &inner));
    let unbox = boxed && from.is_primitive() && to.is_primitive() && narrowing;
    // Only a cast applied to the boxed value itself needs it (`(char) (x & 0xFF)` already unboxes).
    let fix = |e: Expr| match e {
        Expr::Cast(t, inner)
            if unbox && crate::emit::render_expr(&inner) == crate::emit::render_expr(&v) =>
        {
            Expr::Cast(t, Box::new(Expr::Cast(fj.clone(), inner)))
        }
        // `(int) (short) (int) opt.orElse(p)`
        Expr::Cast(t, inner) if unbox => match *inner {
            Expr::Cast(n, x) if crate::emit::render_expr(&x) == crate::emit::render_expr(&v) => {
                let x = Box::new(Expr::Cast(fj.clone(), x));
                Expr::Cast(t, Box::new(Expr::Cast(n, x)))
            }
            x => Expr::Cast(t, Box::new(x)),
        },
        e => e,
    };
    // `as` casts need the source type: `300i32 as u8` truncates even though both are Java `int`.
    if let Some(e) = std_map::big::cast(cx, &from, &to, v.clone()) {
        return e;
    }
    if let Some(e) = std_map::num_cast(&from, &to, v.clone()) {
        return fix(e);
    }
    // `Box::new(|x| ..) as Box<dyn Fn(i32)>`: the cast gives javac the lambda's target type
    // (a closure returning this one can't be inferred otherwise).
    if matches!(to, Ty::Fn { .. }) && matches!(v, Expr::Lambda { .. }) {
        return Expr::Cast(to.java(), Box::new(v));
    }
    if from.java() == to.java() {
        return v;
    }
    match (&from, &to) {
        // Plain enums carry their Rust discriminant in a `value` field.
        (Ty::Adt { .. }, Ty::Int(_)) => Expr::Field(Box::new(v), "value".into()),
        _ => fix(Expr::Cast(to.java(), Box::new(v.clone()))),
    }
}

pub fn lower_closure(cx: &mut Cx, c: &ast::ClosureExpr, out: &mut Vec<Stmt>) -> Expr {
    // `move` takes immutable captures by value; Java lambdas would share the cell array.
    let mut copies = moved_cell_copies(cx, c, out);
    copies.extend(reassigned_snapshots(cx, c, out));
    cx.push_scope();
    for (rust, java) in copies {
        cx.bind_name(&rust, &java);
    }
    let before = cx.taken_names();
    cx.lambda_depth += 1;
    let hoist = std::mem::replace(&mut cx.hoist_in_lambda, false);
    let e = lower_closure_inner(cx, c);
    cx.hoist_in_lambda = hoist;
    cx.lambda_depth -= 1;
    cx.pop_scope();
    // Sibling lambdas may reuse `value`, `item`, ...: Java scopes each lambda's names to itself.
    cx.release_names_since(&before);
    e
}

fn moved_cell_copies(
    cx: &mut Cx,
    c: &ast::ClosureExpr,
    out: &mut Vec<Stmt>,
) -> Vec<(String, String)> {
    if c.move_token().is_none() {
        return Vec::new();
    }
    let line = cx.line(c.syntax());
    let mut seen = std::collections::HashSet::new();
    let mut copies = Vec::new();
    let nodes = cx.expanded_descendants(c.syntax());
    // A closure's own parameters and local bindings are not free captures, even if
    // they become cells when a nested closure captures them.
    let bound: std::collections::HashSet<_> = nodes
        .iter()
        .filter_map(|n| ast::IdentPat::cast(n.clone()))
        .filter_map(|p| cx.sema.to_def(&p))
        .collect();
    for pe in nodes.into_iter().filter_map(ast::PathExpr::cast) {
        let Some(local) = cx.local_of_path(&ast::Expr::PathExpr(pe.clone())) else {
            continue;
        };
        if bound.contains(&local) || !cx.cells.contains(&local) || !seen.insert(local) {
            continue;
        }
        let ty = cx.local_ty(local);
        // A `&mut` reference is copied as the same array; only plain values are copied.
        if matches!(ty, Ty::Ref { .. }) {
            continue;
        }
        let name = cx.lookup(local.name(cx.db).as_str());
        let copy = cx.fresh(&format!("{name}_moved"));
        // Java can't create a generic array (`Map.Entry<A, B>[]`); the raw one is the workaround.
        let elem = ty.java();
        let raw_elem = elem.split('<').next().unwrap_or(&elem);
        let init = if raw_elem == elem {
            format!("{{{name}[0]}}")
        } else {
            format!("new {raw_elem}[]{{{name}[0]}}")
        };
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: format!("{elem}[]"),
                name: copy.clone(),
                init: Some(Expr::raw(init)),
            },
        ));
        copies.push((local.name(cx.db).as_str().to_string(), copy));
    }
    copies
}

// Whether code under `root` assigns the Java local; `s.push(c)` on a String does.
pub(super) fn reassigned_in(
    cx: &Cx,
    root: &ra_ap_syntax::SyntaxNode,
    local: ra_ap_hir::Local,
) -> bool {
    cx.expanded_descendants(root).into_iter().any(|n| {
        if let Some(b) = ast::BinExpr::cast(n.clone()) {
            return matches!(b.op_kind(), Some(ast::BinaryOp::Assignment { .. }))
                && b.lhs().is_some_and(|l| cx.local_of_path(&l) == Some(local));
        }
        ast::MethodCallExpr::cast(n)
            .and_then(|m| m.receiver())
            .is_some_and(|r| {
                cx.local_of_path(&r) == Some(local)
                    && !cx.builders.contains(&local)
                    && super::is_mut_ref_cell_ty(&cx.ty(&r))
                    && cx
                        .sema
                        .type_of_expr(&r)
                        .is_some_and(|t| t.adjusted().is_mutable_reference())
            })
    })
}

// A captured local that is reassigned elsewhere isn't effectively final, which Java lambdas need.
// Rust's borrow keeps it unchanged while the closure lives, so the lambda can read a snapshot.
fn reassigned_snapshots(
    cx: &mut Cx,
    c: &ast::ClosureExpr,
    out: &mut Vec<Stmt>,
) -> Vec<(String, String)> {
    let Some(scope) = cx.enclosing_fn(c.syntax()) else {
        return Vec::new();
    };
    let line = cx.line(c.syntax());
    let nodes = cx.expanded_descendants(c.syntax());
    let bound: std::collections::HashSet<_> = nodes
        .iter()
        .filter_map(|n| ast::IdentPat::cast(n.clone()))
        .filter_map(|p| cx.sema.to_def(&p))
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut copies = Vec::new();
    for pe in nodes.into_iter().filter_map(ast::PathExpr::cast) {
        let Some(local) = cx.local_of_path(&ast::Expr::PathExpr(pe.clone())) else {
            continue;
        };
        if bound.contains(&local)
            || cx.cells.contains(&local)
            || cx.cell_handles.contains(&local)
            || !seen.insert(local)
            || reassigned_in(cx, c.syntax(), local)
            || !reassigned_in(cx, &scope, local)
        {
            continue;
        }
        let name = cx.lookup(local.name(cx.db).as_str());
        let copy = cx.fresh(&name);
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: "var".into(),
                name: copy.clone(),
                init: Some(Expr::name(&name)),
            },
        ));
        copies.push((local.name(cx.db).as_str().to_string(), copy));
    }
    copies
}

fn strip_ref_pats(p: ast::Pat) -> ast::Pat {
    match &p {
        ast::Pat::RefPat(r) => r.pat().map(strip_ref_pats).unwrap_or(p),
        _ => p,
    }
}

fn lower_closure_inner(cx: &mut Cx, c: &ast::ClosureExpr) -> Expr {
    cx.push_scope();
    let mut params = Vec::new();
    let mut prelude = Vec::new();
    let indexed = cx
        .indexed_params
        .take()
        .and_then(|items| super::indexed::closure_params(cx, c, &items));
    if let Some(idx) = indexed {
        params.push(idx);
    } else if let Some(pl) = c.param_list() {
        for (at, p) in pl.params().enumerate() {
            match p.pat().map(strip_ref_pats) {
                Some(ast::Pat::IdentPat(ip)) if ip.pat().is_none() => {
                    if slots::closure_takes_cell(cx, c, at, &ip) {
                        cx.mark_cell(&ip);
                    }
                    let n = ip
                        .name()
                        .map(|n| n.text().to_string())
                        .unwrap_or_else(|| "_".into());
                    let ty = cx.raw_pat_ty(&ast::Pat::IdentPat(ip.clone()));
                    if slots::is_ref(cx, &ty) {
                        super::visitors::note_closure(cx, c, at, &ip);
                    } else if super::visitors::is_handed(cx, c, at) {
                        // An object behind the `MutRef` is used as itself.
                        let tmp = cx.fresh(&format!("{n}_ref"));
                        params.push(tmp.clone());
                        let line = cx.line(ip.syntax());
                        let java = cx.declare(&n);
                        prelude.push(Stmt::new(
                            line,
                            StmtKind::Local {
                                ty: ty.strip_refs().java(),
                                name: java,
                                init: Some(Expr::call(Expr::name(tmp), "get", vec![])),
                            },
                        ));
                        continue;
                    }
                    params.push(cx.declare_param(&n));
                }
                Some(ast::Pat::WildcardPat(_)) | None => params.push(cx.fresh("unused")),
                Some(other) => {
                    // Destructuring parameter: bind a fresh name, unpack inside the body.
                    let tmp = cx.fresh(super::pat_hint(&other));
                    params.push(tmp.clone());
                    pat::bind_pattern(cx, &other, Expr::name(tmp), &mut prelude);
                }
            }
        }
    }
    let body = match c.body() {
        Some(b) => b,
        None => {
            cx.pop_scope();
            return cx.unsupported(c.syntax(), "closure without body");
        }
    };
    // A diverging body (`{ ..; process::exit(2); }`) still returns the closure's declared type.
    let body_ty = match (cx.ty(&body), cx.ty(&ast::Expr::ClosureExpr(c.clone()))) {
        (Ty::Never, Ty::Fn { ret, .. }) if !ret.is_unit() => *ret,
        (t, _) => t,
    };
    let ret_unit = body_ty.is_unit();
    let saved_ret = cx.ret_ty.replace(body_ty);
    let saved_loops = std::mem::take(&mut cx.loops);
    let mut hoisted = Vec::new();
    let result = if prelude.is_empty()
        && !stmt::is_control_flow(&body)
        && !matches!(body, ast::Expr::BlockExpr(_))
    {
        let v = lower_expr(cx, &body, &mut hoisted);
        if hoisted.is_empty() { Some(v) } else { None }
    } else {
        None
    };
    let lambda_body = match result {
        Some(v) if !(ret_unit && !v.is_statement_expr()) => LambdaBody::Expr(Box::new(v)),
        _ => {
            let mut stmts = prelude;
            let dest = if ret_unit {
                Dest::Discard
            } else {
                Dest::Return
            };
            stmt::lower_to_dest(cx, &body, &dest, &mut stmts);
            let close_line = cx.end_line(c.syntax());
            let stmts = match (stmts.len(), stmts.first().map(|s| &s.kind)) {
                (1, Some(StmtKind::Block(b))) => b.stmts.clone(),
                _ => stmts,
            };
            LambdaBody::Block(crate::jir::Block { stmts, close_line })
        }
    };
    cx.loops = saved_loops;
    cx.ret_ty = saved_ret;
    cx.pop_scope();
    Expr::Lambda {
        params,
        body: lambda_body,
    }
}

// Argument expressions of a call, coerced to the callee's parameter types when known.
pub fn lower_args(
    cx: &mut Cx,
    args: impl Iterator<Item = ast::Expr>,
    out: &mut Vec<Stmt>,
) -> Vec<Expr> {
    let args: Vec<ast::Expr> = args.collect();
    in_order(cx, &args, out, lower_arg)
}

// Lowers `es` left to right; what a later one's statements might change is read before them.
pub(super) fn in_order(
    cx: &mut Cx,
    es: &[ast::Expr],
    out: &mut Vec<Stmt>,
    lower: impl Fn(&mut Cx, ast::Expr, &mut Vec<Stmt>) -> Expr,
) -> Vec<Expr> {
    let mut done: Vec<Expr> = Vec::new();
    for e in es {
        let mark = out.len();
        let v = lower(cx, e.clone(), out);
        if out.len() > mark && changes_state(cx, e) {
            let mut at = mark;
            for (v, e) in done.iter_mut().zip(es) {
                at += usize::from(read_early(cx, v, e, at, out));
            }
        }
        done.push(v);
    }
    done
}

// Moves the value of `e` into a local declared at `out[at]`, unless nothing can change it.
fn read_early(cx: &mut Cx, v: &mut Expr, e: &ast::Expr, at: usize, out: &mut Vec<Stmt>) -> bool {
    let ty = cx.ty(e);
    if settled(v) || ty.is_unit() || matches!(ty, Ty::Fn { .. }) {
        return false;
    }
    let hint = super::name_hint(e).unwrap_or_else(|| "left".into());
    let name = cx.fresh(&hint);
    let init = std::mem::replace(v, Expr::name(&name));
    let init = super::wide::for_variable(cx, e, init);
    out.insert(
        at,
        Stmt::new(
            cx.line(e.syntax()),
            StmtKind::Local {
                ty: stmt::decl_type(&ty),
                name,
                init: Some(init),
            },
        ),
    );
    true
}

// A literal, a local, or something read out of a local that is itself immutable.
fn settled(v: &Expr) -> bool {
    match v {
        Expr::Name(n) | Expr::Raw(n) => !n.contains(['.', '[', '(']) || n.starts_with('"'),
        Expr::Lambda { .. } => true,
        Expr::Unary(_, a) | Expr::Cast(_, a) => settled(a),
        Expr::Binary(a, _, b) => settled(a) && settled(b),
        Expr::Call {
            recv: Some(r),
            name,
            args,
        } => {
            args.is_empty()
                && matches!(name.as_str(), "get" | "getKey" | "getValue" | "orElseThrow")
                && matches!(r.as_ref(), Expr::Name(_))
                && settled(r)
        }
        _ => false,
    }
}

// Whether evaluating `e` may change something another operand reads: it calls something `&mut`.
pub(super) fn changes_state(cx: &Cx, e: &ast::Expr) -> bool {
    let mutable = |e: &ast::Expr| {
        cx.sema
            .type_of_expr(e)
            .is_some_and(|t| t.adjusted().is_mutable_reference())
    };
    cx.expanded_descendants(e.syntax()).into_iter().any(|n| {
        if let Some(m) = ast::MethodCallExpr::cast(n.clone()) {
            return m.receiver().is_some_and(|r| mutable(&r))
                || m.arg_list().is_some_and(|a| a.args().any(|a| mutable(&a)));
        }
        if let Some(c) = ast::CallExpr::cast(n.clone()) {
            return c.arg_list().is_some_and(|a| a.args().any(|a| mutable(&a)));
        }
        ast::BinExpr::cast(n)
            .is_some_and(|b| matches!(b.op_kind(), Some(ast::BinaryOp::Assignment { .. })))
    })
}

fn lower_arg(cx: &mut Cx, a: ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    super::visitors::note_passed(cx, &a);
    {
        // `&mut s` / `out` of a `StringBuilder` hands over the builder itself.
        if matches!(cx.ty(&a), Ty::Ref { mutable: true, .. }) {
            let inner = match super::strip_parens(&a) {
                ast::Expr::RefExpr(r) => r.expr().unwrap_or_else(|| a.clone()),
                other => other,
            };
            if let Some(b) = cx.builder_path(&inner) {
                return Expr::name(b);
            }
        }
        // Re-passing a `&mut` cell parameter (`bump(n)` inside `fn f(n: &mut i32)`) passes the array.
        if matches!(cx.ty(&a), Ty::Ref { mutable: true, .. })
            && matches!(cx.adjusted_ty(&a), Ty::Ref { mutable: true, .. })
            && let Some(cell) = cx.cell_path(&a)
            && !slots::wants(cx, &a)
        {
            return Expr::name(cell);
        }
        if (calls_local_fn(cx, &a) || slots::calls_closure(cx, &a))
            && let Some(place) = slots::passed_on(cx, &a)
        {
            return match write_back_cell(cx, a.syntax(), &place, out) {
                Some(cell) => cell,
                None => cx.unsupported(a.syntax(), "passing on this `&mut`"),
            };
        }
        if slots::has_no_place(cx, &a) {
            return cx.unsupported(
                a.syntax(),
                "passing on this `&mut` to a value Java can't share",
            );
        }
        let want = cx.adjusted_ty(&a);
        if super::writers::is_misfit(cx, &a) {
            return cx.unsupported(
                a.syntax(),
                "this as a `Write` (only the program's output is)",
            );
        }
        if let Some(to) = super::into_params::wanted(cx, &a)
            && to.strip_refs() != want.strip_refs()
        {
            let v = lower_expr(cx, &a, out);
            let from = super::std_map::source_of(cx, &a).unwrap_or(want);
            return super::std_map::into_param(cx, a.syntax(), v, &from, &to);
        }
        if stream_param(cx, &a)
            && let Some(rest) = super::iter::rest_of_pulled(cx, &a)
        {
            return rest;
        }
        // A collection passed as `I: IntoIterator` (or a crate iterator struct passed as
        // `impl Iterator`) goes in as its stream.
        if !matches!(want.strip_refs(), Ty::Iter(_))
            && calls_local_fn(cx, &a)
            && stream_param(cx, &a)
        {
            // Streaming a `v.clone()` reads `v` itself.
            let src = match super::strip_parens(&a) {
                ast::Expr::MethodCallExpr(m) if super::iter::method_name(&m) == "clone" => {
                    m.receiver().unwrap_or_else(|| a.clone())
                }
                other => other,
            };
            let v = match lower_expr(cx, &src, out) {
                // `Vec::new()`: the diamond has no target once it's a receiver.
                Expr::New { ty, args } if ty.ends_with("<>") && want.is_nameable() => {
                    let java = want.java();
                    let targs = java.find('<').map_or("", |i| &java[i..]);
                    Expr::New {
                        ty: format!("{}{targs}", ty.trim_end_matches("<>")),
                        args,
                    }
                }
                v => v,
            };
            return match want.strip_refs() {
                Ty::Map { .. } => Expr::call(Expr::call(v, "entrySet", vec![]), "stream", vec![]),
                _ => Expr::call(v, "stream", vec![]),
            };
        }
        lower_expr(cx, &a, out)
    }
}

// Whether argument `a` fills a parameter that is a Java `Stream`: `I: IntoIterator<..>`,
// `impl Iterator<..>` and the like.
fn stream_param(cx: &Cx, a: &ast::Expr) -> bool {
    super::visitors::parameter(cx, a).is_some_and(|(_, t)| matches!(cx.convert(&t), Ty::Iter(_)))
}

// Whether argument `a` is passed to a function defined in the transpiled crate.
fn calls_local_fn(cx: &Cx, a: &ast::Expr) -> bool {
    let Some(call) = a.syntax().parent().and_then(|p| p.parent()) else {
        return false;
    };
    let f = if let Some(m) = ast::MethodCallExpr::cast(call.clone()) {
        cx.sema.resolve_method_call(&m)
    } else if let Some(ast::Expr::PathExpr(p)) = ast::CallExpr::cast(call).and_then(|c| c.expr()) {
        match p.path().and_then(|p| cx.sema.resolve_path(&p)) {
            Some(ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::Function(f))) => Some(f),
            _ => None,
        }
    } else {
        None
    };
    f.is_some_and(|f| f.module(cx.db).krate(cx.db).origin(cx.db).is_local())
}

pub fn call_args(cx: &mut Cx, c: &impl HasArgList, out: &mut Vec<Stmt>) -> Vec<Expr> {
    match c.arg_list() {
        Some(al) => lower_args(cx, al.args(), out),
        None => vec![],
    }
}
