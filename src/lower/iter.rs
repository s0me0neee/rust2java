// `for` loops, ranges and iterator chains (-> counted loops / java.util.stream).
// Iterator values are `Stream<T>` (ranges are boxed); iterators pulled with `next()`/`peek()`
// become a `ListIterator` over a materialized list.

use ra_ap_syntax::{AstNode, ast, ast::HasArgList, ast::HasLoopBody, ast::HasName};

use super::stmt::{self, Dest};
use super::{Cx, LoopFrame, expr, ranges, strip_parens, traits};
use crate::emit::render_expr as render;
use crate::jir::{Block, Expr, LambdaBody, Stmt, StmtKind};
use crate::ty::{Int, Ty};

// ---- for loops ---------------------------------------------------------------------------

pub fn lower_for(cx: &mut Cx, f: &ast::ForExpr, out: &mut Vec<Stmt>) {
    let line = cx.line(f.syntax());
    let (Some(p), Some(iterable)) = (f.pat(), f.iterable()) else {
        let e = cx.unsupported(f.syntax(), "for loop");
        out.push(Stmt::new(line, StmtKind::Expr(e)));
        return;
    };
    let rust_label = f
        .label()
        .and_then(|l| l.lifetime())
        .map(|l| l.text().to_string());
    cx.loops.push(LoopFrame {
        java_label: rust_label.as_deref().map(stmt::java_label_name),
        rust_label,
        value_dest: None,
        switch_depth: cx.switch_depth,
        is_block: false,
    });
    cx.push_scope();
    let iterable = strip_parens(&iterable);
    let stmt = lower_for_kind(cx, f, &p, &iterable, line, out);
    cx.pop_scope();
    let label = cx.loops.pop().unwrap().java_label;
    let mut after = None;
    out.push(match stmt {
        ForStmt::CountedThen {
            header,
            body,
            after: a,
        } => {
            after = Some(a);
            Stmt::new(
                line,
                StmtKind::For {
                    label,
                    header,
                    body,
                },
            )
        }
        ForStmt::Counted { header, body } => Stmt::new(
            line,
            StmtKind::For {
                label,
                header,
                body,
            },
        ),
        ForStmt::Each {
            ty,
            name,
            iter,
            body,
        } => Stmt::new(
            line,
            StmtKind::ForEach {
                label,
                ty,
                name,
                iter,
                body,
            },
        ),
    });
    if let Some(a) = after {
        out.push(Stmt::new(cx.end_line(f.syntax()), StmtKind::Raw(a)));
    }
}

enum ForStmt {
    Counted {
        header: String,
        body: Block,
    },
    // A counted loop followed by statements (a deque refilled from its edited copy).
    CountedThen {
        header: String,
        body: Block,
        after: String,
    },
    Each {
        ty: String,
        name: String,
        iter: Expr,
        body: Block,
    },
}

fn lower_for_kind(
    cx: &mut Cx,
    f: &ast::ForExpr,
    p: &ast::Pat,
    iterable: &ast::Expr,
    line: u32,
    out: &mut Vec<Stmt>,
) -> ForStmt {
    // `for i in a..b` and `(a..b).rev()` / `.step_by(k)`: counted loops.
    let wildcard = matches!(p, ast::Pat::WildcardPat(_));
    if let Some(name) = simple_ident(p).or_else(|| wildcard.then(|| "i".to_string()))
        && let Some((source, shape)) = range_loop_shape(cx, iterable)
        && let Some(((mut start, mut end, inclusive), from, to)) = loop_bounds(cx, source, out)
    {
        let mut step = match &shape {
            RangeShape::StepBy(k) => Some(expr::lower_expr(cx, k, out)),
            _ => None,
        };
        let ty = cx.pat_ty(p);
        let jt = ty.java();
        // Rust evaluates the bounds once; the Java loop condition re-reads them every iteration.
        let body_ast = f.loop_body().map(|b| b.syntax().clone());
        let mut hoist = |cx: &mut Cx, e: Expr, bound: Option<ast::Expr>, base: &str| match bound {
            Some(b)
                if !body_ast
                    .as_ref()
                    .is_none_or(|body| loop_stable(cx, &b, body)) =>
            {
                let name = cx.fresh(base);
                out.push(Stmt::new(
                    line,
                    StmtKind::Local {
                        ty: jt.clone(),
                        name: name.clone(),
                        init: Some(e),
                    },
                ));
                Expr::name(name)
            }
            _ => e,
        };
        match &shape {
            RangeShape::Rev => start = hoist(cx, start, from, "start"),
            RangeShape::Plain => end = hoist(cx, end, to, "end"),
            RangeShape::StepBy(k) => {
                end = hoist(cx, end, to, "end");
                step = step.map(|e| hoist(cx, e, Some(k.clone()), "step"));
            }
        }
        let captured = matches!(p, ast::Pat::IdentPat(ip) if cx.binding_captured(ip));
        // Lambdas can't capture a mutating loop counter: count with a temp, rebind per iteration.
        // `for _ in` gets a Java-only counter, so it can't capture a Rust `i` from outside.
        let counter = if wildcard && crate::mode::simple() {
            cx.claim_first(&["i", "j", "k", "l", "m", "n"])
                .unwrap_or_else(|| cx.fresh(&name))
        } else if captured || wildcard {
            cx.fresh(&name)
        } else {
            cx.declare(&name)
        };
        // `i < x & 0xFF` would compare first.
        let bound = |e: &Expr| match e {
            Expr::Binary(_, "&" | "|" | "^", _) => format!("({})", render(e)),
            _ => render(e),
        };
        let (s, e) = (bound(&start), bound(&end));
        let cmp = if inclusive { "<=" } else { "<" };
        let big = matches!(ty.strip_refs(), Ty::Big(_));
        let header = match shape {
            // BigInteger counters: `compareTo` and `add`, no `<` or `++`.
            RangeShape::Plain if big => format!(
                "{jt} {counter} = {s}; {counter}.compareTo({e}) {cmp} 0; {counter} = {counter}.add(BigInteger.ONE)"
            ),
            RangeShape::Rev if big => {
                let first = if inclusive {
                    e
                } else {
                    format!("{e}.subtract(BigInteger.ONE)")
                };
                format!(
                    "{jt} {counter} = {first}; {counter}.compareTo({s}) >= 0; {counter} = {counter}.subtract(BigInteger.ONE)"
                )
            }
            RangeShape::StepBy(_) if big => format!(
                "{jt} {counter} = {s}; {counter}.compareTo({e}) {cmp} 0; {counter} = {counter}.add(BigInteger.valueOf({}))",
                render(step.as_ref().unwrap())
            ),
            RangeShape::Plain => format!("{jt} {counter} = {s}; {counter} {cmp} {e}; {counter}++"),
            RangeShape::Rev => {
                let first = if inclusive {
                    e
                } else {
                    render(&Expr::bin(end, "-", Expr::raw("1")))
                };
                format!("{jt} {counter} = {first}; {counter} >= {s}; {counter}--")
            }
            RangeShape::StepBy(_) => {
                format!(
                    "{jt} {counter} = {s}; {counter} {cmp} {e}; {counter} += {}",
                    render(&step.unwrap())
                )
            }
        };
        let rebind = captured.then(|| {
            let var = cx.declare(&name);
            Stmt::new(
                line,
                StmtKind::Local {
                    ty: jt.clone(),
                    name: var,
                    init: Some(Expr::name(counter.clone())),
                },
            )
        });
        let mut body = loop_body(cx, f);
        if let Some(r) = rebind {
            body.stmts.insert(0, r);
        }
        return ForStmt::Counted { header, body };
    }

    // `for (i, x) in v.iter().enumerate()` / `s.chars().enumerate()`, `for (a, b) in
    // v.iter().zip(w.iter().skip(1))`, `for w in v.windows(k)` / `v.chunks(k)`: index loops.
    let forward = super::indexed::reversed(cx, iterable);
    if let Some(shape) = super::indexed::shape(cx, forward.as_ref().unwrap_or(iterable))
        && let Some(fields) = super::indexed::pattern_fields(p, &shape)
    {
        let ix = super::indexed::lower(cx, &shape, line, out);
        // The user's own index name when it's a plain, uncaptured binding.
        let plain_idx = matches!(ix.items[0], super::indexed::Item::Index)
            .then(|| simple_ident(&fields[0]))
            .flatten()
            .filter(|_| !matches!(&fields[0], ast::Pat::IdentPat(ip) if cx.binding_captured(ip)));
        let idx = match &plain_idx {
            Some(n) => cx.declare(n),
            None if crate::mode::simple() => cx
                .claim_first(&["i", "j", "k", "l", "m", "n"])
                .unwrap_or_else(|| cx.fresh("i")),
            None => cx.fresh("i"),
        };
        let header = match forward.is_some() {
            true => ix.reversed_header(&idx),
            false => ix.header(&idx),
        };
        let mut binds = Vec::new();
        for ((field, value), item) in fields
            .iter()
            .zip(super::indexed::item_exprs(&ix, &idx))
            .zip(&ix.items)
        {
            if plain_idx.is_some() && matches!(value, Expr::Name(ref n) if *n == idx) {
                continue;
            }
            // `for (a, b) in v.iter_mut().zip(..)`: `a` names the slot `v[i]`, so `*a += b` writes it.
            if let ast::Pat::IdentPat(ip) = field
                && ip.pat().is_none()
                && matches!(cx.pat_ty(field), Ty::Ref { mutable: true, ref inner } if super::is_mut_ref_cell_ty(&Ty::Ref { mutable: true, inner: inner.clone() }))
                && let super::indexed::Item::Elem {
                    seq, text: false, ..
                } = item
                && let Some(local) = cx.sema.to_def(ip)
            {
                if let Some(n) = simple_ident(field) {
                    cx.declare(&n);
                }
                let at = alias_index(cx, f, item.at(&idx), line, &mut binds);
                cx.elem_aliases
                    .insert(local, (seq.clone(), at, super::ElemAliasKind::List));
                continue;
            }
            // `for (i, (a, _)) in v.iter_mut().enumerate()`: `a` names its part of `v[i]`.
            if let ast::Pat::TuplePat(tp) = field
                && let super::indexed::Item::Elem {
                    seq, text: false, ..
                } = item
                && let Ty::Tuple(ts) = cx.pat_ty(field).strip_refs().clone()
                && tp.fields().any(|p| cx.pat_ty(&p).is_mut_reference())
                && plain_fields(tp, &ts)
            {
                let at = alias_index(cx, f, item.at(&idx), line, &mut binds);
                let slot = super::ElemAliasKind::List;
                bind_slot_fields(cx, tp, &ts, seq, &at, slot, &mut binds);
                continue;
            }
            super::pat::bind_pattern(cx, field, value, &mut binds);
        }
        let mut body = loop_body(cx, f);
        binds.append(&mut body.stmts);
        body.stmts = binds;
        return ForStmt::Counted { header, body };
    }

    // `for x in v.iter_mut()` over immutable Java values: index loop where `*x` reads/writes `v[i]`.
    if let ast::Pat::IdentPat(ip) = p
        && let Some(name) = simple_ident(p)
        && let Some(list_ast) = iter_mut_of_list(cx, iterable, super::stmt::written_through(cx, ip))
    {
        let list = expr::lower_expr(cx, &list_ast, out);
        let list_ty = cx.ty(&list_ast);
        let list = ensure_simple(cx, list, &list_ty, line, out);
        // A deque has no index: edit a list copy, then refill the deque after the loop.
        let (list, after) = match list_ty.strip_refs() {
            Ty::Deque(t) => {
                if deque_loop_escapes(cx, f, &list_ast) {
                    return unsupported_for(
                        cx,
                        f,
                        "`iter_mut` over a deque whose body returns or reads the deque",
                    );
                }
                let items = cx.fresh("items");
                let d = render(&list);
                out.push(Stmt::new(
                    line,
                    StmtKind::Raw(format!(
                        "List<{}> {items} = new ArrayList<>({d});",
                        t.boxed()
                    )),
                ));
                (
                    Expr::name(items.clone()),
                    Some(format!("{d}.clear(); {d}.addAll({items});")),
                )
            }
            _ => (list, None),
        };
        let idx = cx.fresh("i");
        let header = format!("int {idx} = 0; {idx} < {}.size(); {idx}++", render(&list));
        let _ = cx.declare(&name);
        let mut binds = Vec::new();
        let at = alias_index(cx, f, idx, line, &mut binds);
        if let Some(local) = cx.sema.to_def(ip) {
            cx.elem_aliases
                .insert(local, (render(&list), at, super::ElemAliasKind::List));
        }
        let mut body = loop_body(cx, f);
        binds.append(&mut body.stmts);
        body.stmts = binds;
        return match after {
            Some(after) => ForStmt::CountedThen {
                header,
                body,
                after,
            },
            None => ForStmt::Counted { header, body },
        };
    }

    // `for (a, b) in v.iter_mut()` over tuples: index loop, each field naming its part of `v[i]`.
    if let ast::Pat::TuplePat(tp) = p
        && let Some(list_ast) = iter_mut_of_list(cx, iterable, false)
        && let Ty::Vec(t) = cx.ty(&list_ast).strip_refs()
        && let Ty::Tuple(ts) = t.strip_refs().clone()
        && plain_fields(tp, &ts)
    {
        let list = expr::lower_expr(cx, &list_ast, out);
        let list_ty = cx.ty(&list_ast);
        let list = ensure_simple(cx, list, &list_ty, line, out);
        let idx = cx.fresh("i");
        let header = format!("int {idx} = 0; {idx} < {}.size(); {idx}++", render(&list));
        let mut binds = Vec::new();
        let slot = super::ElemAliasKind::List;
        bind_slot_fields(cx, tp, &ts, &render(&list), &idx, slot, &mut binds);
        let mut body = loop_body(cx, f);
        binds.append(&mut body.stmts);
        body.stmts = binds;
        return ForStmt::Counted { header, body };
    }

    if let ast::Expr::MethodCallExpr(call) = iterable
        && matches!(method_name(call).as_str(), "values_mut" | "iter_mut")
        && let Some(map_ast) = call.receiver()
        && matches!(cx.ty(&map_ast).strip_refs(), Ty::Map { .. })
    {
        let name = method_name(call);
        let (key_pat, value_pat) = if name == "iter_mut" {
            let ast::Pat::TuplePat(tuple) = p else {
                return unsupported_for(cx, f, "map iter_mut pattern");
            };
            let fields: Vec<_> = tuple.fields().collect();
            if fields.len() != 2 {
                return unsupported_for(cx, f, "map iter_mut pattern");
            }
            (Some(fields[0].clone()), fields[1].clone())
        } else {
            (None, p.clone())
        };
        // `for (k, (a, b)) in m.iter_mut()`: each field names its part of the entry's value.
        if let ast::Pat::TuplePat(tp) = &value_pat
            && let Ty::Map { v, .. } = cx.ty(&map_ast).strip_refs()
            && let Ty::Tuple(ts) = v.strip_refs().clone()
            && plain_fields(tp, &ts)
        {
            let map = expr::lower_expr(cx, &map_ast, out);
            let entry = cx.fresh("entry");
            let mut binds = Vec::new();
            if let Some(key) = key_pat {
                super::pat::bind_pattern(
                    cx,
                    &key,
                    Expr::call(Expr::name(entry.clone()), "getKey", vec![]),
                    &mut binds,
                );
            }
            let slot = super::ElemAliasKind::Entry;
            bind_slot_fields(cx, tp, &ts, &entry, "", slot, &mut binds);
            let mut body = loop_body(cx, f);
            binds.append(&mut body.stmts);
            body.stmts = binds;
            return ForStmt::Each {
                ty: "var".into(),
                name: entry,
                iter: Expr::call(map, "entrySet", vec![]),
                body,
            };
        }
        let ast::Pat::IdentPat(value) = &value_pat else {
            return unsupported_for(cx, f, "map mutable value pattern");
        };
        let Some(local) = cx.sema.to_def(value) else {
            return unsupported_for(cx, f, "map mutable value binding");
        };
        let map = expr::lower_expr(cx, &map_ast, out);
        let entry = cx.fresh("entry");
        let mut binds = Vec::new();
        if let Some(key) = key_pat {
            super::pat::bind_pattern(
                cx,
                &key,
                Expr::call(Expr::name(entry.clone()), "getKey", vec![]),
                &mut binds,
            );
        }
        if let Some(name) = simple_ident(&value_pat) {
            cx.declare(&name);
        }
        cx.elem_aliases.insert(
            local,
            (entry.clone(), String::new(), super::ElemAliasKind::Entry),
        );
        let mut body = loop_body(cx, f);
        binds.append(&mut body.stmts);
        body.stmts = binds;
        return ForStmt::Each {
            ty: "var".into(),
            name: entry,
            iter: Expr::call(map, "entrySet", vec![]),
            body,
        };
    }

    // Simple mode: `for (i, x) in it.enumerate()` over a stream (map entries, stdin lines) counts
    // with a plain `int` instead of numbering the stream through an `AtomicInteger`.
    if crate::mode::simple()
        && let ast::Expr::MethodCallExpr(m) = iterable
        && method_name(m) == "enumerate"
        && let Some(src) = m.receiver()
        && let ast::Pat::TuplePat(tp) = p
        && let [idx_pat, elem_pat] = tp.fields().collect::<Vec<_>>().as_slice()
        && let ast::Pat::IdentPat(idx_ip) = idx_pat
        && idx_ip.mut_token().is_none()
        && let Some(idx_name) = simple_ident(idx_pat)
    {
        return counted_each(
            cx,
            f,
            idx_ip,
            &idx_name,
            elem_pat,
            &strip_parens(&src),
            line,
            out,
        );
    }
    for_each(cx, f, p, iterable, out)
}

// `for c in &cells` over `Rc<RefCell<i32>>`: each element is its `int[]`.
fn item_ty(cx: &Cx, p: &ast::Pat) -> Ty {
    let cell = match p {
        ast::Pat::IdentPat(ip) => super::std_map::ptr::array_cell_pat(cx, ip),
        _ => None,
    };
    cell.map_or_else(|| cx.pat_ty(p), |inner| Ty::CellArray(Box::new(inner)))
}

fn for_each(
    cx: &mut Cx,
    f: &ast::ForExpr,
    p: &ast::Pat,
    iterable: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> ForStmt {
    // A line-mode stdin `lines()` stream carries plain Strings, not phantom `Result`s.
    let elem_ty = if super::std_map::io::plain_lines_iterable(cx, iterable) {
        Ty::Str
    } else {
        cx.pat_ty(p)
    };
    let it_ty = cx.ty(iterable);
    let iter = for_each_source(cx, iterable, &it_ty, &elem_ty, out);
    // Leaving early must leave the rest of stdin unread.
    let iter = match iter {
        Expr::Call {
            recv: Some(r),
            name,
            ..
        } if name == "toList" && reads_stdin(&r) && exits_early(cx, f) => Expr::Cast(
            "Iterable<String>".into(),
            Box::new(Expr::raw(format!("{}::iterator", render(&r)))),
        ),
        other => other,
    };
    let (name, mut binds) = match simple_ident(p) {
        Some(n) => (cx.declare(&n), Vec::new()),
        None => {
            let tmp = cx.fresh("item");
            let mut binds = Vec::new();
            super::pat::bind_pattern(cx, p, Expr::name(tmp.clone()), &mut binds);
            (tmp, binds)
        }
    };
    let mut body = loop_body(cx, f);
    binds.append(&mut body.stmts);
    body.stmts = binds;
    let decl_ty = match item_ty(cx, p) {
        Ty::CellArray(t) => Ty::CellArray(t),
        _ => elem_ty,
    };
    ForStmt::Each {
        ty: stmt::decl_type(&decl_ty),
        name,
        iter,
        body,
    }
}

// `int i = 0; for (x : src) { ...; i++; }`, or `int i = index++;` first in the body when the
// increment could be skipped (`continue`), be unreachable, or `i` is captured by a lambda.
#[allow(clippy::too_many_arguments)]
fn counted_each(
    cx: &mut Cx,
    f: &ast::ForExpr,
    idx_ip: &ast::IdentPat,
    idx_name: &str,
    elem_pat: &ast::Pat,
    src: &ast::Expr,
    line: u32,
    out: &mut Vec<Stmt>,
) -> ForStmt {
    let jt = cx.pat_ty(&ast::Pat::IdentPat(idx_ip.clone())).java();
    let captured = cx.binding_captured(idx_ip);
    let skips = continues_loop(f);
    let pos = out.len();
    let idx = cx.declare(idx_name);
    let counter = if captured || skips {
        cx.fresh("index")
    } else {
        idx.clone()
    };
    let ForStmt::Each {
        ty,
        name,
        iter,
        mut body,
    } = for_each(cx, f, elem_pat, src, out)
    else {
        unreachable!()
    };
    let falls_through = body.stmts.last().is_none_or(completes);
    let counter = if counter == idx && !falls_through {
        cx.fresh("index")
    } else {
        counter
    };
    out.insert(
        pos,
        Stmt::new(
            line,
            StmtKind::Local {
                ty: jt.clone(),
                name: counter.clone(),
                init: Some(Expr::raw("0")),
            },
        ),
    );
    if counter == idx {
        let end = body.close_line.max(line);
        body.stmts.push(Stmt::new(
            end,
            StmtKind::Expr(Expr::raw(format!("{idx}++"))),
        ));
    } else {
        body.stmts.insert(
            0,
            Stmt::new(
                line,
                StmtKind::Local {
                    ty: jt,
                    name: idx,
                    init: Some(Expr::raw(format!("{counter}++"))),
                },
            ),
        );
    }
    ForStmt::Each {
        ty,
        name,
        iter,
        body,
    }
}

// A `break`, `return` or `?` in the body (conservatively, at any depth); `line?` on a plain stdin
// line never leaves.
fn exits_early(cx: &Cx, f: &ast::ForExpr) -> bool {
    f.loop_body().is_some_and(|b| {
        b.syntax().descendants().any(|n| {
            ast::BreakExpr::can_cast(n.kind())
                || ast::ReturnExpr::can_cast(n.kind())
                || ast::TryExpr::cast(n).is_some_and(|t| {
                    !t.expr()
                        .is_some_and(|e| super::std_map::io::phantom_line_result(cx, &e))
                })
        })
    })
}

// `STDIN.lines()`: the line reader over stdin.
fn reads_stdin(e: &Expr) -> bool {
    matches!(e, Expr::Call { recv: Some(r), name, .. } if name == "lines" && matches!(&**r, Expr::Raw(s) | Expr::Name(s) if s == "STDIN"))
}

// A `continue` (bare or labeled) that restarts this loop.
fn continues_loop(f: &ast::ForExpr) -> bool {
    let label = f
        .label()
        .and_then(|l| l.lifetime())
        .map(|l| l.text().to_string());
    let Some(body) = f.loop_body() else {
        return false;
    };
    body.syntax()
        .descendants()
        .filter_map(ast::ContinueExpr::cast)
        .any(|c| {
            match c.lifetime() {
                Some(l) => Some(l.text().to_string()) == label,
                // Bare: the innermost loop around it is this one.
                None => c
                    .syntax()
                    .ancestors()
                    .find(|a| {
                        ast::ForExpr::can_cast(a.kind())
                            || ast::WhileExpr::can_cast(a.kind())
                            || ast::LoopExpr::can_cast(a.kind())
                    })
                    .is_some_and(|a| a == *f.syntax()),
            }
        })
}

// Whether control can reach the statement after `s`.
fn completes(s: &Stmt) -> bool {
    match &s.kind {
        StmtKind::Return(_) | StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Throw(_) => {
            false
        }
        StmtKind::If {
            then, els: Some(e), ..
        } => then.stmts.last().is_none_or(completes) || completes(e),
        StmtKind::Block(b) => b.stmts.last().is_none_or(completes),
        StmtKind::Switch { arms, .. } => arms.iter().any(|a| match &a.body {
            crate::jir::ArmBody::Expr(_) => true,
            crate::jir::ArmBody::Throw(_) => false,
            crate::jir::ArmBody::Block(b) => b.stmts.last().is_none_or(completes),
        }),
        StmtKind::While { cond, .. } => !matches!(cond, Expr::Raw(t) if t == "true"),
        _ => true,
    }
}

fn unsupported_for(cx: &mut Cx, f: &ast::ForExpr, reason: &str) -> ForStmt {
    let value = cx.unsupported(f.syntax(), reason);
    ForStmt::Each {
        ty: "var".into(),
        name: cx.fresh("unsupported"),
        iter: value,
        body: Block::default(),
    }
}

fn loop_body(cx: &mut Cx, f: &ast::ForExpr) -> Block {
    f.loop_body()
        .map(|b| stmt::lower_block(cx, &b, &Dest::Discard))
        .unwrap_or_default()
}

enum RangeShape {
    Plain,
    Rev,
    StepBy(ast::Expr),
}

// The bounds, and for each what it reads that the loop body could change.
#[allow(clippy::type_complexity)]
fn loop_bounds(
    cx: &mut Cx,
    source: RangeSource,
    out: &mut Vec<Stmt>,
) -> Option<((Expr, Expr, bool), Option<ast::Expr>, Option<ast::Expr>)> {
    use ast::RangeItem;
    Some(match source {
        RangeSource::Literal(r) => (range_bounds(cx, &r, out), r.start(), r.end()),
        RangeSource::Value(v) => {
            let bounds = ranges::value_bounds(cx, &v, out)?;
            let place = Some(ranges::place(v)).filter(expr::stable_place);
            (bounds, place.clone(), place)
        }
    })
}

// What a counted loop runs over: `a..b`, or a range kept as a value.
enum RangeSource {
    Literal(ast::RangeExpr),
    Value(ast::Expr),
}

fn range_loop_shape(cx: &Cx, e: &ast::Expr) -> Option<(RangeSource, RangeShape)> {
    use ast::RangeItem;
    let source = |e: &ast::Expr| match strip_parens(e) {
        ast::Expr::RangeExpr(r) if r.start().is_some() && r.end().is_some() => {
            Some(RangeSource::Literal(r))
        }
        ast::Expr::RangeExpr(_) => None,
        v => ranges::is_value(cx, &v).then_some(RangeSource::Value(v)),
    };
    if let Some(r) = source(e) {
        return Some((r, RangeShape::Plain));
    }
    let ast::Expr::MethodCallExpr(m) = strip_parens(e) else {
        return None;
    };
    let shape = match method_name(&m).as_str() {
        "rev" => RangeShape::Rev,
        "step_by" => RangeShape::StepBy(m.arg_list()?.args().next()?),
        _ => return None,
    };
    Some((source(&m.receiver()?)?, shape))
}

// The copy is stale inside the body, and an early exit would skip the refill.
fn deque_loop_escapes(cx: &Cx, f: &ast::ForExpr, deque: &ast::Expr) -> bool {
    let Some(body) = f.loop_body() else {
        return false;
    };
    let local = cx.local_of_path(deque);
    body.syntax().descendants().any(|n| {
        ast::ReturnExpr::can_cast(n.kind())
            || ast::TryExpr::can_cast(n.kind())
            || ast::PathExpr::cast(n).is_some_and(|p| {
                local.is_some() && cx.local_of_path(&ast::Expr::PathExpr(p)) == local
            })
    })
}

// `written`: the loop variable is written through, so a list of Optionals needs its slots too.
fn iter_mut_of_list(cx: &Cx, e: &ast::Expr, written: bool) -> Option<ast::Expr> {
    let target = match strip_parens(e) {
        ast::Expr::MethodCallExpr(m) if method_name(&m) == "iter_mut" => m.receiver()?,
        ast::Expr::RefExpr(r) if r.mut_token().is_some() => r.expr()?,
        // `for c in row` with `row: &mut Vec<_>`
        place @ (ast::Expr::PathExpr(_) | ast::Expr::FieldExpr(_))
            if cx.raw_ty(&place).is_mut_reference() =>
        {
            place
        }
        _ => return None,
    };
    match cx.ty(&target).strip_refs() {
        Ty::Vec(t) | Ty::Deque(t) if super::is_cell_value_ty(t) => Some(target),
        Ty::Vec(t)
            if written
                && (matches!(
                    t.strip_refs(),
                    Ty::Option(_) | Ty::Adt { written: true, .. }
                ) || cx.generic_slots.get() && matches!(t.strip_refs(), Ty::Param(_))) =>
        {
            Some(target)
        }
        // A tuple field write rebuilds the tuple, so it goes back through `v.set(i, ..)`.
        Ty::Vec(t) if crate::tuples::parts(t).is_some() => Some(target),
        _ => None,
    }
}

// `v.iter_mut().for_each(|x| *x += k);` over numbers/Strings: the index loop that
// `for x in v.iter_mut()` becomes, with the closure body as the loop body.
fn iter_mut_for_each(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ast: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    if cx.lambda_depth > 0
        || !m.syntax().parent().is_some_and(|p| {
            ast::ExprStmt::can_cast(p.kind())
                || ast::MatchArm::can_cast(p.kind())
                || ast::StmtList::can_cast(p.kind())
        })
    {
        return None;
    }
    let list_ast = iter_mut_of_list(cx, recv_ast, true)?;
    let Some(ast::Expr::ClosureExpr(c)) = arg_exprs(m).into_iter().next() else {
        return None;
    };
    let params: Vec<ast::Param> = c.param_list()?.params().collect();
    let [param] = params.as_slice() else {
        return None;
    };
    let pat = param.pat()?;
    let tuple = match (&pat, cx.ty(&list_ast).strip_refs()) {
        (ast::Pat::IdentPat(_), _) => None,
        (ast::Pat::TuplePat(tp), Ty::Vec(t)) => match t.strip_refs() {
            Ty::Tuple(ts) if plain_fields(tp, ts) => Some((tp.clone(), ts.clone())),
            _ => return None,
        },
        _ => return None,
    };
    let body = c.body()?;
    // A `return` would leave the closure call, which is a `continue` here; keep it simple.
    if body
        .syntax()
        .descendants()
        .any(|n| ast::ReturnExpr::can_cast(n.kind()))
    {
        return None;
    }
    let line = cx.line(m.syntax());
    let list = expr::lower_expr(cx, &list_ast, out);
    let list_ty = cx.ty(&list_ast);
    let list = ensure_simple(cx, list, &list_ty, line, out);
    let idx = cx.fresh("i");
    let header = format!("int {idx} = 0; {idx} < {}.size(); {idx}++", render(&list));
    cx.push_scope();
    let mut stmts = Vec::new();
    if let Some((tp, ts)) = tuple {
        let slot = super::ElemAliasKind::List;
        bind_slot_fields(cx, &tp, &ts, &render(&list), &idx, slot, &mut stmts);
    } else if let ast::Pat::IdentPat(ip) = &pat {
        let _ = cx.declare(&ip.name()?.text());
        if let Some(local) = cx.sema.to_def(ip) {
            cx.elem_aliases
                .insert(local, (render(&list), idx, super::ElemAliasKind::List));
        }
    }
    stmt::lower_to_dest(cx, &body, &Dest::Discard, &mut stmts);
    cx.pop_scope();
    let close_line = cx.end_line(body.syntax());
    out.push(Stmt::new(
        line,
        StmtKind::For {
            label: None,
            header,
            body: Block { stmts, close_line },
        },
    ));
    Some(Expr::raw("null"))
}

// The index an element alias reads: a closure in the body (`s.spawn(move || *slot = ..)`) can
// only capture a copy that stays fixed for the iteration.
fn alias_index(
    cx: &mut Cx,
    f: &ast::ForExpr,
    at: String,
    line: u32,
    binds: &mut Vec<Stmt>,
) -> String {
    let captured = f.loop_body().is_some_and(|b| {
        b.syntax()
            .descendants()
            .any(|n| ast::ClosureExpr::can_cast(n.kind()))
    });
    if !captured {
        return at;
    }
    let name = cx.fresh("at");
    binds.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: "int".into(),
            name: name.clone(),
            init: Some(Expr::raw(at)),
        },
    ));
    name
}

// The bounds of a range, written out or kept as a value.
fn read_bounds(
    cx: &mut Cx,
    e: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Option<(Option<Expr>, Option<Expr>, bool)> {
    if let Some((start, end, inclusive)) = range_parts(e) {
        let mut lower = |b: Option<ast::Expr>| b.map(|b| lower_arg(cx, &b, out));
        return Some((lower(start), lower(end), inclusive));
    }
    let (start, end, inclusive) = ranges::value_bounds(cx, e, out)?;
    Some((Some(start), Some(end), inclusive))
}

// The bounds of a range written as `a..b` / `a..=b` / `RangeInclusive::new(a, b)`.
pub(super) fn range_parts(e: &ast::Expr) -> Option<(Option<ast::Expr>, Option<ast::Expr>, bool)> {
    use ast::RangeItem;
    match strip_parens(e) {
        ast::Expr::RangeExpr(r) => Some((
            r.start(),
            r.end(),
            r.op_kind() == Some(ast::RangeOp::Inclusive),
        )),
        ast::Expr::CallExpr(c)
            if c.expr().is_some_and(|f| {
                f.syntax()
                    .text()
                    .to_string()
                    .ends_with("RangeInclusive::new")
            }) =>
        {
            let mut args = c.arg_list()?.args();
            Some((args.next(), args.next(), true))
        }
        _ => None,
    }
}

// `v.iter()` / `v.iter_mut()` / `v.into_iter()` / `&v` where v is a list: returns `v`.
pub(super) fn list_receiver_of_iter(cx: &Cx, e: &ast::Expr) -> Option<ast::Expr> {
    let target = match strip_parens(e) {
        ast::Expr::MethodCallExpr(m)
            if matches!(method_name(&m).as_str(), "iter" | "iter_mut" | "into_iter") =>
        {
            m.receiver()?
        }
        ast::Expr::RefExpr(r) => r.expr()?,
        other => other,
    };
    matches!(cx.ty(&target).strip_refs(), Ty::Vec(_)).then_some(target)
}

// Right-hand side of `for (T x : ...)`.
fn for_each_source(
    cx: &mut Cx,
    iterable: &ast::Expr,
    it_ty: &Ty,
    elem_ty: &Ty,
    out: &mut Vec<Stmt>,
) -> Expr {
    // `for v in rx` / `&rx` / `rx.iter()`: received values, until every Sender is gone.
    let rx = match strip_parens(iterable) {
        ast::Expr::RefExpr(r) => r.expr(),
        ast::Expr::MethodCallExpr(m)
            if matches!(method_name(&m).as_str(), "iter" | "into_iter") =>
        {
            m.receiver()
        }
        e => Some(e),
    };
    if let Some(rx) = rx.filter(|r| super::std_map::sync::is_receiver(&cx.ty(r))) {
        let v = expr::lower_expr(cx, &rx, out);
        let stream = Expr::call(v, "iter", vec![]);
        return Expr::Cast(
            format!("Iterable<{}>", elem_ty.boxed()),
            Box::new(Expr::raw(format!("{}::iterator", render(&stream)))),
        );
    }
    // `&v`, `v.iter()`, `v.into_iter()` over a collection: iterate the collection itself.
    let collection = match iterable {
        ast::Expr::MethodCallExpr(m)
            if matches!(method_name(m).as_str(), "iter" | "iter_mut" | "into_iter") =>
        {
            m.receiver()
        }
        ast::Expr::RefExpr(r) => r.expr(),
        _ => None,
    };
    if let Some(c) = collection {
        let cty = cx.ty(&c);
        if !matches!(cty.strip_refs(), Ty::Iter(_)) {
            let v = expr::lower_expr(cx, &c, out);
            // `for x in &ring` through a user `IntoIterator`: its iterator's `stream()`.
            if matches!(iterable, ast::Expr::RefExpr(_))
                && traits::into_iter_item(cx, &cty).is_some()
            {
                let stream = Expr::call(Expr::call(v, "into_iter", vec![]), "stream", vec![]);
                return Expr::Cast(
                    format!("Iterable<{}>", elem_ty.boxed()),
                    Box::new(Expr::raw(format!("{}::iterator", render(&stream)))),
                );
            }
            // A Deref newtype iterates its target (`for x in w.iter()`).
            if let Some(target) = traits::deref_target(cx, &cty) {
                return collection_iterable(Expr::call(v, "deref", vec![]), &target);
            }
            return collection_iterable(v, &cty);
        }
    }
    if let ast::Expr::MethodCallExpr(m) = iterable
        && method_name(m) == "chars"
        && let Some(r) = m.receiver()
        && cx.ty(&r).is_str()
    {
        let s = expr::lower_expr(cx, &r, out);
        return Expr::call(s, "toCharArray", vec![]);
    }
    if let Some(local) = cx.local_of_path(iterable)
        && cx.pulled_iters.contains_key(&local)
    {
        let it = expr::lower_expr(cx, iterable, out);
        return Expr::Cast(
            format!("Iterable<{}>", elem_ty.boxed()),
            Box::new(Expr::raw(format!("() -> {}", render(&it)))),
        );
    }
    // Simple mode: `for x in [a, b]` only reads the literal, so `List.of(a, b)` will do.
    cx.read_only_literal = crate::mode::simple()
        && matches!(iterable, ast::Expr::ArrayExpr(a) if a.semicolon_token().is_none());
    let src = expr::lower_expr(cx, iterable, out);
    cx.read_only_literal = false;
    // A user type with `impl Iterator` iterates through its generated `stream()`.
    if let Some(item) = traits::iter_item(cx, it_ty) {
        let own = cx.sema.type_of_expr(iterable).map(|t| t.original);
        let own = own.and_then(|t| t.strip_references().iterator_item(cx.db));
        // `Item = (I::Item, usize)` spells out what `I` is here.
        let item = match own {
            Some(t) if super::tuples::has_param(&item) => cx.convert(&t),
            _ => item,
        };
        let stream = Expr::call(src, "stream", vec![]);
        return Expr::Cast(
            format!("Iterable<{}>", item.boxed()),
            Box::new(Expr::raw(format!("{}::iterator", render(&stream)))),
        );
    }
    // A collection lowered to `c.stream()` is iterable as `c` itself.
    if let Some(list) = collection_stream(&src) {
        return list;
    }
    if crate::mode::simple()
        && let Some(plain) = simple_loop_source(&src)
    {
        return plain;
    }
    match it_ty.strip_refs() {
        Ty::Iter(t) => {
            let t = if super::std_map::io::plain_lines_iterable(cx, iterable) {
                elem_ty.clone()
            } else {
                (**t).clone()
            };
            Expr::Cast(
                format!("Iterable<{}>", t.boxed()),
                Box::new(Expr::raw(format!("{}::iterator", render(&src)))),
            )
        }
        other => collection_iterable(src, other),
    }
}

// Simple mode: a split's `Arrays.stream(parts)` iterates `parts`, and a bare `lines()` stream its
// `toList()` (stdin is read up front, which piped input doesn't notice).
fn simple_loop_source(src: &Expr) -> Option<Expr> {
    let Expr::Call {
        recv: Some(recv),
        name,
        args,
    } = src
    else {
        return None;
    };
    match (name.as_str(), args.as_slice()) {
        ("stream", [arr]) if matches!(&**recv, Expr::Raw(r) if r == "Arrays") => Some(arr.clone()),
        ("lines", []) => Some(Expr::call(src.clone(), "toList", vec![])),
        _ => None,
    }
}

// `c.stream()` where `c` is a collection: the collection is already `Iterable`.
fn collection_stream(e: &Expr) -> Option<Expr> {
    let Expr::Call {
        recv: Some(recv),
        name,
        args,
    } = e
    else {
        return None;
    };
    if name != "stream" || !args.is_empty() {
        return None;
    }
    match &**recv {
        Expr::Name(_) => Some((**recv).clone()),
        Expr::Call { name, .. }
            if matches!(name.as_str(), "values" | "keySet" | "entrySet" | "reversed") =>
        {
            Some((**recv).clone())
        }
        _ => None,
    }
}

// Simple mode: `v.iter().for_each(|x| { .. })` as a statement over a list, set or deque is a
// for-each loop, so the body may assign outer locals without one-element-array cells.
pub fn closure_is_loop(cx: &Cx, c: &ast::ClosureExpr) -> bool {
    if !crate::mode::simple() {
        return false;
    }
    let Some(call) = c
        .syntax()
        .parent()
        .filter(|a| ast::ArgList::can_cast(a.kind()))
        .and_then(|a| a.parent())
        .and_then(ast::MethodCallExpr::cast)
    else {
        return false;
    };
    let statement = call
        .syntax()
        .parent()
        .is_some_and(|p| ast::ExprStmt::can_cast(p.kind()));
    let Some(ast::Expr::MethodCallExpr(src)) = call.receiver().map(|r| strip_parens(&r)) else {
        return false;
    };
    let collection = matches!(method_name(&src).as_str(), "iter" | "into_iter")
        && src.receiver().is_some_and(|v| {
            matches!(
                cx.ty(&v).strip_refs(),
                Ty::Vec(_) | Ty::Set { .. } | Ty::Deque(_)
            )
        });
    let one_param = c.param_list().is_some_and(|pl| pl.params().count() == 1);
    // `return` in the closure body means `continue`; `?` would leave the enclosing function.
    let plain_body = c.body().is_some_and(|b| {
        !b.syntax().descendants().any(|n| {
            (ast::ReturnExpr::can_cast(n.kind()) || ast::TryExpr::can_cast(n.kind()))
                && !n
                    .ancestors()
                    .take_while(|a| a != c.syntax())
                    .any(|a| ast::ClosureExpr::can_cast(a.kind()))
        })
    });
    method_name(&call) == "for_each" && statement && collection && one_param && plain_body
}

fn for_each_loop(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv: &ast::Expr,
    c: &ast::ClosureExpr,
    out: &mut Vec<Stmt>,
) {
    let line = cx.line(m.syntax());
    let (Some(ast::Expr::MethodCallExpr(src)), Some(p)) = (
        Some(strip_parens(recv)),
        c.param_list()
            .and_then(|pl| pl.params().next())
            .and_then(|p| p.pat()),
    ) else {
        return;
    };
    let Some(coll) = src.receiver() else { return };
    let cty = cx.ty(&coll);
    let v = expr::lower_expr(cx, &coll, out);
    let iter = collection_iterable(v, &cty);
    cx.push_scope();
    let ty = item_ty(cx, &p);
    let jty = if ty.is_nameable() {
        ty.strip_refs().java()
    } else {
        "var".into()
    };
    let mut prelude = Vec::new();
    let name = match simple_ident(&p) {
        Some(n) => cx.declare(&n),
        None => {
            let tmp = cx.fresh("item");
            super::pat::bind_pattern(cx, &p, Expr::name(&tmp), &mut prelude);
            tmp
        }
    };
    let mut body = match c.body() {
        Some(ast::Expr::BlockExpr(b)) => stmt::lower_block(cx, &b, &Dest::Discard),
        Some(e) => {
            let mut stmts = Vec::new();
            stmt::lower_to_dest(cx, &e, &Dest::Discard, &mut stmts);
            Block {
                stmts,
                close_line: cx.end_line(e.syntax()),
            }
        }
        None => Block::default(),
    };
    cx.pop_scope();
    prelude.append(&mut body.stmts);
    body.stmts = prelude;
    out.push(Stmt::new(
        line,
        StmtKind::ForEach {
            label: None,
            ty: jty,
            name,
            iter,
            body,
        },
    ));
}

fn collection_iterable(v: Expr, ty: &Ty) -> Expr {
    match ty.strip_refs() {
        Ty::Map { .. } => Expr::call(v, "entrySet", vec![]),
        Ty::Option(inner) => {
            // `None` lowers to an untyped `Optional.empty()`.
            let untyped = matches!(&v, Expr::Raw(s) if s == "Optional.empty()");
            let v = if untyped {
                Expr::Cast(
                    format!("Optional<{}>", inner.boxed()),
                    Box::new(Expr::Cast("Optional".into(), Box::new(v))),
                )
            } else {
                v
            };
            Expr::call(Expr::call(v, "stream", vec![]), "toList", vec![])
        }
        Ty::Result(..) => Expr::call(
            Expr::call(Expr::call(v, "ok", vec![]), "stream", vec![]),
            "toList",
            vec![],
        ),
        _ => v,
    }
}

// A tuple pattern of plain names and `_`, one per field.
fn plain_fields(tp: &ast::TuplePat, ts: &[Ty]) -> bool {
    let fields: Vec<_> = tp.fields().collect();
    fields.len() == ts.len()
        && fields.iter().all(|p| match p {
            ast::Pat::IdentPat(ip) => ip.pat().is_none() && ip.ref_token().is_none(),
            ast::Pat::WildcardPat(_) => true,
            _ => false,
        })
}

// Binds each field of a `&mut` tuple in a slot: values Java can't change in place alias the
// slot's field (writes rebuild the tuple), the rest are plain locals read from it.
fn bind_slot_fields(
    cx: &mut Cx,
    tp: &ast::TuplePat,
    ts: &[Ty],
    list: &str,
    idx: &str,
    slot: super::ElemAliasKind,
    binds: &mut Vec<Stmt>,
) {
    for (index, field) in tp.fields().enumerate() {
        let ast::Pat::IdentPat(ip) = &field else {
            continue;
        };
        if super::is_mut_ref_cell_ty(&ts[index])
            && let Some(local) = cx.sema.to_def(ip)
        {
            if let Some(n) = simple_ident(&field) {
                cx.declare(&n);
            }
            let kind = super::ElemAliasKind::Field {
                slot: Box::new(slot.clone()),
                index,
                whole: Ty::Tuple(ts.to_vec()),
            };
            cx.elem_aliases
                .insert(local, (list.to_string(), idx.to_string(), kind));
            continue;
        }
        let value = Expr::call(
            expr::alias_read(list, idx, &slot),
            crate::tuples::accessor(ts, index),
            vec![],
        );
        super::pat::bind_pattern(cx, &field, value, binds);
    }
}

fn simple_ident(p: &ast::Pat) -> Option<String> {
    match p {
        ast::Pat::IdentPat(ip) if ip.pat().is_none() => ip.name().map(|n| n.text().to_string()),
        ast::Pat::RefPat(r) => r.pat().and_then(|p| simple_ident(&p)),
        _ => None,
    }
}

pub(crate) fn method_name(m: &ast::MethodCallExpr) -> String {
    m.name_ref()
        .map(|n| n.text().to_string())
        .unwrap_or_default()
}

fn range_bounds(cx: &mut Cx, r: &ast::RangeExpr, out: &mut Vec<Stmt>) -> (Expr, Expr, bool) {
    use ast::RangeItem;
    let start = r
        .start()
        .map(|s| expr::lower_expr(cx, &s, out))
        .unwrap_or(Expr::raw("0"));
    let end = r
        .end()
        .map(|e| expr::lower_expr(cx, &e, out))
        .unwrap_or(Expr::raw("Integer.MAX_VALUE"));
    let inclusive = r.op_kind() == Some(ast::RangeOp::Inclusive);
    (start, end, inclusive)
}

// Whether a loop bound reads the same on every iteration of `body`: literals, constants, and
// locals (or their fields and `len()`) that the body never writes.
fn loop_stable(cx: &Cx, e: &ast::Expr, body: &ra_ap_syntax::SyntaxNode) -> bool {
    bound_stable(cx, e, body, false)
}

// `shallow`: only a write to the value itself counts (`v[i] = x` keeps `v.len()`).
fn bound_stable(cx: &Cx, e: &ast::Expr, body: &ra_ap_syntax::SyntaxNode, shallow: bool) -> bool {
    let deep = |x: &ast::Expr| bound_stable(cx, x, body, false);
    match strip_parens(e) {
        ast::Expr::Literal(_) => true,
        ast::Expr::PrefixExpr(p) => p.expr().is_some_and(|x| deep(&x)),
        ast::Expr::BinExpr(b) => {
            !matches!(b.op_kind(), Some(ast::BinaryOp::Assignment { .. }))
                && b.lhs().is_some_and(|x| deep(&x))
                && b.rhs().is_some_and(|x| deep(&x))
        }
        ast::Expr::CastExpr(c) => c.expr().is_some_and(|x| deep(&x)),
        ast::Expr::FieldExpr(fe) => fe.expr().is_some_and(|x| deep(&x)),
        ast::Expr::IndexExpr(ix) => {
            ix.base().is_some_and(|x| deep(&x)) && ix.index().is_some_and(|x| deep(&x))
        }
        ast::Expr::MethodCallExpr(m) => {
            let name = method_name(&m);
            matches!(name.as_str(), "len" | "count_ones" | "abs" | "min" | "max")
                && m.receiver()
                    .is_some_and(|x| bound_stable(cx, &x, body, name == "len"))
                && m.arg_list().is_some_and(|a| a.args().all(|x| deep(&x)))
        }
        e @ ast::Expr::PathExpr(_) => match cx.local_of_path(&e) {
            Some(local) => !local_written(cx, local, body, shallow),
            None => {
                let ast::Expr::PathExpr(pe) = &e else {
                    return false;
                };
                matches!(
                    pe.path().and_then(|p| cx.sema.resolve_path(&p)),
                    Some(ra_ap_hir::PathResolution::Def(
                        ra_ap_hir::ModuleDef::Const(_) | ra_ap_hir::ModuleDef::Static(_)
                    ))
                )
            }
        },
        _ => false,
    }
}

// Whether `body` assigns `local` (or a field or element of it), borrows it mutably, or calls a
// `&mut self` method on it.
fn local_written(
    cx: &Cx,
    local: ra_ap_hir::Local,
    body: &ra_ap_syntax::SyntaxNode,
    shallow: bool,
) -> bool {
    for pe in cx
        .expanded_descendants(body)
        .into_iter()
        .filter_map(ast::PathExpr::cast)
    {
        if cx.local_of_path(&ast::Expr::PathExpr(pe.clone())) != Some(local) {
            continue;
        }
        let place = pe
            .syntax()
            .ancestors()
            .take_while(|a| {
                a == pe.syntax()
                    || ast::FieldExpr::can_cast(a.kind())
                    || ast::IndexExpr::cast(a.clone())
                        .and_then(|i| i.base())
                        .is_some_and(|b| {
                            b.syntax()
                                .text_range()
                                .contains_range(pe.syntax().text_range())
                        })
            })
            .last()
            .unwrap_or_else(|| pe.syntax().clone());
        if shallow && &place != pe.syntax() {
            continue;
        }
        let Some(parent) = place.parent() else {
            continue;
        };
        if let Some(b) = ast::BinExpr::cast(parent.clone())
            && matches!(b.op_kind(), Some(ast::BinaryOp::Assignment { .. }))
            && b.lhs().is_some_and(|l| l.syntax() == &place)
        {
            return true;
        }
        if ast::RefExpr::cast(parent.clone()).is_some_and(|r| r.mut_token().is_some()) {
            return true;
        }
        if let Some(m) = ast::MethodCallExpr::cast(parent)
            && m.receiver().is_some_and(|r| r.syntax() == &place)
        {
            let access = cx
                .sema
                .resolve_method_call(&m)
                .and_then(|f| f.self_param(cx.db))
                .map(|s| s.access(cx.db));
            if access.is_none_or(|a| a == ra_ap_hir::Access::Exclusive) {
                return true;
            }
        }
    }
    false
}

fn range_is_long(cx: &Cx, r: &ast::RangeExpr) -> bool {
    matches!(cx.ty(&ast::Expr::RangeExpr(r.clone())), Ty::Iter(ref t) if matches!(**t, Ty::Int(i) if i.is_long()))
}

// A range used as a value: a boxed stream, so it composes like any other iterator.
pub fn lower_range_expr(cx: &mut Cx, r: &ast::RangeExpr, out: &mut Vec<Stmt>) -> Expr {
    use ast::RangeItem;
    let class = if range_is_long(cx, r) {
        "LongStream"
    } else {
        "IntStream"
    };
    if r.end().is_none() {
        // `a..` is unbounded.
        let start = r
            .start()
            .map(|s| expr::lower_expr(cx, &s, out))
            .unwrap_or(Expr::raw("0"));
        let i = cx.fresh("i");
        return boxed(Expr::call(
            Expr::raw(class),
            "iterate",
            vec![start, Expr::raw(format!("{i} -> {i} + 1"))],
        ));
    }
    let (s, e, inclusive) = range_bounds(cx, r, out);
    match cx.ty(&ast::Expr::RangeExpr(r.clone())) {
        ty @ Ty::Range { .. } => ranges::new(&ty, s, e),
        Ty::Iter(t) => range_stream(cx, &t, s, e, inclusive),
        _ => range_stream(cx, &Ty::Int(Int::I32), s, e, inclusive),
    }
}

pub fn range_stream(cx: &mut Cx, item: &Ty, start: Expr, end: Expr, inclusive: bool) -> Expr {
    let class = match item {
        Ty::Int(i) if i.is_long() => "LongStream",
        _ => "IntStream",
    };
    let m = if inclusive { "rangeClosed" } else { "range" };
    let range = Expr::call(Expr::raw(class), m, vec![start, end]);
    if *item != Ty::Char {
        return boxed(range);
    }
    lambda_params!(cx; c);
    Expr::call(
        range,
        "mapToObj",
        vec![Expr::raw(format!("{c} -> (char) {c}"))],
    )
}

fn boxed(e: Expr) -> Expr {
    Expr::call(e, "boxed", vec![])
}

// Re-evaluating `e` must be safe and cheap; otherwise bind it to a temporary on this line.
pub(super) fn ensure_simple(cx: &mut Cx, e: Expr, ty: &Ty, line: u32, out: &mut Vec<Stmt>) -> Expr {
    fn plain(e: &Expr) -> bool {
        match e {
            Expr::Name(_) => true,
            Expr::Raw(s) => {
                s.starts_with('"')
                    || s.starts_with('\'')
                    || s.chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '[' | ']'))
            }
            // `this.data`, `o.data`: Rust's borrow keeps the field unchanged meanwhile.
            Expr::Field(base, _) => plain(base),
            _ => false,
        }
    }
    let simple = plain(&e);
    if simple || (cx.lambda_depth > 0 && !cx.hoist_in_lambda) {
        return e;
    }
    let tmp = cx.fresh("src");
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: stmt::decl_type(ty),
            name: tmp.clone(),
            init: Some(e),
        },
    ));
    Expr::name(tmp)
}

// ---- iterator `let` bindings ---------------------------------------------------------------

// `let mut it = s.chars().peekable();` used with `next()`/`peek()`: materialize into a list and
// walk it with a ListIterator. Returns false if the binding should stay a plain stream.
pub fn lower_iter_let(
    cx: &mut Cx,
    l: &ast::LetStmt,
    ip: &ast::IdentPat,
    rust_name: &str,
    ty: &Ty,
    out: &mut Vec<Stmt>,
) -> bool {
    let Ty::Iter(item) = ty.strip_refs() else {
        return false;
    };
    let Some(init) = l.initializer() else {
        return false;
    };
    let Some(local) = cx.sema.to_def(ip) else {
        return false;
    };
    let Some(scope) = cx.enclosing_fn(ip.syntax()) else {
        return false;
    };
    if !is_pulled(cx, local, &scope) {
        return false;
    }
    let line = cx.line(l.syntax());
    let plain = super::std_map::io::plain_iterator(cx, &init, local, &scope);
    let src = expr::lower_expr(cx, &init, out);
    let name = cx.declare(rust_name);
    let b = if plain { Ty::Str.boxed() } else { item.boxed() };
    if is_endless(&init) {
        if lent_to_call(cx, local, &scope) {
            cx.unsupported(init.syntax(), "passing on an endless iterator as `&mut`");
        }
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: format!("Iterator<{b}>"),
                name,
                init: Some(Expr::call(src, "iterator", vec![])),
            },
        ));
        cx.pulled_iters.insert(local, String::new());
        return true;
    }
    let items = cx.fresh(&format!("{name}_items"));
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: format!("List<{b}>"),
            name: items.clone(),
            init: Some(Expr::call(src, "toList", vec![])),
        },
    ));
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: format!("ListIterator<{b}>"),
            name,
            init: Some(Expr::call(
                Expr::name(items.clone()),
                "listIterator",
                vec![],
            )),
        },
    ));
    cx.pulled_iters.insert(local, items);
    true
}

// `1..`, `repeat(x)`, `v.iter().cycle()`, `successors(..)`: Java can't list its items first.
fn is_endless(e: &ast::Expr) -> bool {
    match strip_parens(e) {
        ast::Expr::RangeExpr(r) => {
            use ast::RangeItem;
            r.end().is_none()
        }
        ast::Expr::CallExpr(c) => c.expr().is_some_and(|f| {
            let f = f.syntax().text().to_string();
            let name = f.rsplit("::").next().unwrap_or_default();
            matches!(name, "repeat" | "repeat_with" | "from_fn" | "successors")
        }),
        ast::Expr::MethodCallExpr(m) => match method_name(&m).as_str() {
            "cycle" => true,
            "take" | "take_while" | "map_while" | "scan" | "zip" | "collect" => false,
            _ => m.receiver().is_some_and(|r| is_endless(&r)),
        },
        _ => false,
    }
}

// `read(&mut it)`
fn lent_to_call(cx: &Cx, local: ra_ap_hir::Local, scope: &ra_ap_syntax::SyntaxNode) -> bool {
    let nodes = cx.expanded_descendants(&scope).into_iter();
    nodes.filter_map(ast::RefExpr::cast).any(|r| {
        let in_call = r
            .syntax()
            .parent()
            .is_some_and(|p| ast::ArgList::can_cast(p.kind()));
        r.mut_token().is_some()
            && in_call
            && r.expr().and_then(|e| cx.local_of_path(&e)) == Some(local)
    })
}

// Whether `local` is stepped by hand somewhere in `scope`, so a one-shot stream won't do.
pub(super) fn is_pulled(
    cx: &Cx,
    local: ra_ap_hir::Local,
    scope: &ra_ap_syntax::SyntaxNode,
) -> bool {
    let descendants = cx.expanded_descendants(&scope);
    descendants
        .iter()
        .cloned()
        .filter_map(ast::MethodCallExpr::cast)
        .any(|m| {
            matches!(
                method_name(&m).as_str(),
                "next" | "peek" | "next_if" | "next_if_eq"
            ) && m.receiver().and_then(|r| cx.local_of_path(&r)) == Some(local)
        })
        // `read(&mut it)`: the callee pulls from it, and the rest stays for later calls.
        || lent_to_call(cx, local, scope)
        // `it.by_ref().take(n)` / `(&mut it).take(n)`: an adaptor that leaves the rest in `it`.
        || descendants.iter().cloned().filter_map(ast::MethodCallExpr::cast).any(|m| {
            m.receiver().is_some_and(|r| {
                let inner = match strip_parens(&r) {
                    ast::Expr::MethodCallExpr(b) if method_name(&b) == "by_ref" => b.receiver(),
                    ast::Expr::RefExpr(b) if b.mut_token().is_some() => b.expr(),
                    _ => None,
                };
                inner.and_then(|e| cx.local_of_path(&e)) == Some(local)
            })
        })
}

// A by-value iterator parameter the body steps by hand: walk its items with a ListIterator.
// Returns the name that replaces the parameter's.
pub fn pull_param<'db>(
    cx: &mut Cx<'_, 'db>,
    local: ra_ap_hir::Local<'db>,
    scope: &ra_ap_syntax::SyntaxNode,
    java: &str,
    ty: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Option<String> {
    let (item, java) = match ty {
        Ty::Iter(item) => (item, java.to_string()),
        Ty::Range { t, inclusive } if ranges::stepped(cx, local) => {
            let bound = |b: &str| Expr::raw(format!("{java}.{b}()"));
            let items = range_stream(cx, t, bound("start"), bound("end"), *inclusive);
            (t, render(&items))
        }
        _ => return None,
    };
    if !is_pulled(cx, local, scope) {
        return None;
    }
    let items = cx.fresh("items");
    let it = cx.fresh("it");
    let b = item.boxed();
    super::std_map::push_raw(
        out,
        line,
        format!(
            "List<{b}> {items} = {java}.toList(); ListIterator<{b}> {it} = {items}.listIterator();"
        ),
    );
    cx.pulled_iters.insert(local, items);
    Some(it)
}

// ---- iterator methods ------------------------------------------------------------------------

fn arg_exprs(m: &ast::MethodCallExpr) -> Vec<ast::Expr> {
    m.arg_list()
        .map(|al| al.args().collect())
        .unwrap_or_default()
}

fn lower_arg(cx: &mut Cx, a: &ast::Expr, out: &mut Vec<Stmt>) -> Expr {
    expr::lower_expr(cx, a, out)
}

// Iterator sources, adaptors and consumers. Returns None when the method isn't iterator-related.
pub fn lower_iter_method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    // `Result::unwrap`/`Option::map` can hand back an iterator; they belong to std_map.
    if key.starts_with("Option::") || key.starts_with("Result::") {
        return None;
    }
    let name = method_name(m);
    let recv_ast = m.receiver()?;
    let ret_ty = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
    if name == "for_each"
        && let Some(e) = iter_mut_for_each(cx, m, &recv_ast, out)
    {
        return Some(e);
    }
    if name == "for_each"
        && let Some(ast::Expr::ClosureExpr(c)) = arg_exprs(m).first().map(strip_parens)
        && closure_is_loop(cx, &c)
    {
        for_each_loop(cx, m, &recv_ast, &c, out);
        return Some(Expr::raw("null"));
    }
    let range_method = key.starts_with("Range");
    if let Some(v) = ranges::step(cx, m, &recv_ast, out) {
        return Some(v);
    }
    if ranges::leaves_rest(cx, m, &recv_ast) {
        return Some(cx.unsupported(m.syntax(), "using up part of a range that is read later"));
    }
    if matches!(name.as_str(), "clone" | "to_owned") && ranges::is_value(cx, &recv_ast) {
        return Some(ranges::value(cx, &recv_ast, out));
    }
    if name == "len"
        && let Some((start, end, inclusive)) = ranges::value_bounds(cx, &recv_ast, out)
    {
        let count = Expr::bin(end, "-", start);
        let count = match inclusive {
            true => Expr::bin(count, "+", Expr::raw("1")),
            false => count,
        };
        let count = Expr::static_call("Math.max", vec![Expr::raw("0"), count]);
        let wide = matches!(cx.value_ty(&recv_ast).strip_refs(),
            Ty::Range { t, .. } if matches!(**t, Ty::Int(i) if i.is_long()));
        let to = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
        return Some(match wide && !matches!(to, Ty::Int(i) if i.is_long()) {
            true => Expr::Cast("int".into(), Box::new(count)),
            false => count,
        });
    }
    if range_method
        && matches!(name.as_str(), "start" | "end")
        && let Some(bound) = ranges::value_bound(cx, &recv_ast, name == "start", out)
    {
        return Some(bound);
    }
    // A range's own methods read its bounds: `(a..=b).end()` is `b`.
    if range_method
        && matches!(name.as_str(), "is_empty" | "start" | "end" | "into_inner")
        && let Some((s, e, inclusive)) = read_bounds(cx, &recv_ast, out)
    {
        let line = cx.line(m.syntax());
        let ty = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
        return match (name.as_str(), s, e) {
            ("start", Some(s), _) => Some(s),
            ("end", _, Some(e)) => Some(e),
            ("into_inner", Some(s), Some(e)) => Some(expr::tuple_expr(cx, &ty, vec![s, e])),
            ("is_empty", Some(s), Some(e)) => {
                let elem = match cx.value_ty(&recv_ast).strip_refs() {
                    Ty::Range { t, .. } => (**t).clone(),
                    _ => Ty::Int(Int::I32),
                };
                let s = ensure_simple(cx, s, &elem, line, out);
                let e = ensure_simple(cx, e, &elem, line, out);
                Some(Expr::Unary(
                    "!",
                    Box::new(Expr::bin(s, if inclusive { "<=" } else { "<" }, e)),
                ))
            }
            _ => None,
        };
    }
    // `(a..b).contains(&x)`: two comparisons.
    if range_method
        && name == "contains"
        && let Some(x) = arg_exprs(m).first()
        && ranges::has_bounds(cx, &recv_ast)
    {
        let line = cx.line(m.syntax());
        let ty = cx.ty(x).strip_refs().clone();
        let xv = lower_arg(cx, x, out);
        let xv = ensure_simple(cx, xv, &ty, line, out);
        let cmp = |a: Expr, op: &'static str, b: Expr| match super::std_map::num::compare_expr(
            &ty,
            a.clone(),
            b.clone(),
        ) {
            Some(c) => Expr::bin(c, op, Expr::raw("0")),
            None => Expr::bin(a, op, b),
        };
        let (start, end, inclusive) = read_bounds(cx, &recv_ast, out)?;
        let mut conds = Vec::new();
        if let Some(s) = start {
            conds.push(cmp(xv.clone(), ">=", s));
        }
        if let Some(e) = end {
            conds.push(cmp(xv.clone(), if inclusive { "<=" } else { "<" }, e));
        }
        return Some(
            conds
                .into_iter()
                .reduce(|a, b| Expr::bin(a, "&&", b))
                .unwrap_or_else(|| Expr::raw("true")),
        );
    }
    // `v.chunks_exact(k).remainder()`: the last `len % k` elements.
    // `rchunks_exact`: the first `len % k`.
    if name == "remainder"
        && let ast::Expr::MethodCallExpr(chunks) = strip_parens(&recv_ast)
        && matches!(
            method_name(&chunks).as_str(),
            "chunks_exact" | "rchunks_exact"
        )
        && let (Some(v), Some(k)) = (chunks.receiver(), arg_exprs(&chunks).first().cloned())
    {
        let line = cx.line(m.syntax());
        let vt = cx.ty(&v);
        let v = expr::lower_expr(cx, &v, out);
        let v = ensure_simple(cx, v, &vt, line, out);
        let k = lower_arg(cx, &k, out);
        let k = ensure_simple(cx, k, &Ty::Int(Int::Usize), line, out);
        let (vs, ks) = (render(&v), render(&k));
        if method_name(&chunks) == "rchunks_exact" {
            return Some(Expr::raw(format!("{vs}.subList(0, {vs}.size() % {ks})")));
        }
        return Some(Expr::raw(format!(
            "{vs}.subList({vs}.size() - {vs}.size() % {ks}, {vs}.size())"
        )));
    }
    if name == "take"
        && let Some(inner) = borrowed_pulled(cx, &recv_ast)
    {
        return Some(take_from_pulled(cx, m, &inner, out));
    }
    if let Some(local) = cx.local_of_path(&recv_ast)
        && let Some(items) = cx.pulled_iters.get(&local).cloned()
    {
        return Some(lower_pulled(
            cx,
            m,
            &name,
            &recv_ast,
            Some(&items),
            recv_ty,
            out,
        ));
    }
    if is_iter_field(cx, &recv_ast) || is_mut_iter_param(cx, &recv_ast) {
        return Some(lower_pulled(cx, m, &name, &recv_ast, None, recv_ty, out));
    }
    // Set algebra streams: std_map builds the stream from the two sets.
    if matches!(recv_ty.strip_refs(), Ty::Set { .. })
        && matches!(
            name.as_str(),
            "union" | "intersection" | "difference" | "symmetric_difference"
        )
    {
        return None;
    }
    // `ExactSizeIterator` takes the length from the type's own `size_hint`.
    if key == "ExactSizeIterator::len" && matches!(recv_ty.strip_refs(), Ty::Adt { .. }) {
        let hint = Expr::call(expr::lower_expr(cx, &recv_ast, out), "size_hint", vec![]);
        let parts = traits::own_size_hint(cx, &recv_ast).unwrap_or_else(|| {
            let count = Ty::Int(Int::Usize);
            vec![count.clone(), Ty::Option(Box::new(count))]
        });
        return Some(Expr::call(hint, crate::tuples::accessor(&parts, 0), vec![]));
    }
    // A user type with `impl Iterator`: stream() then the usual adaptor lowering.
    if matches!(recv_ty.strip_refs(), Ty::Adt { .. })
        && (key.starts_with("Iterator::") || key.starts_with("IntoIterator::"))
        && let Some(item) = traits::iter_item(cx, recv_ty)
    {
        let recv = expr::lower_expr(cx, &recv_ast, out);
        if key == "IntoIterator::into_iter" {
            return Some(recv);
        }
        // `it.by_ref()` already lowered to `it.stream()`.
        let src = match strip_parens(&recv_ast) {
            ast::Expr::MethodCallExpr(r) if method_name(&r) == "by_ref" => recv,
            _ => Expr::call(recv, "stream", vec![]),
        };
        let line = cx.line(m.syntax());
        return Some(lower_adaptor_core(
            cx, m, &name, src, item, &ret_ty, line, out,
        ));
    }
    if !matches!(recv_ty.strip_refs(), Ty::Iter(_)) {
        if let (Ty::Vec(t), "join" | "concat") = (recv_ty.strip_refs(), name.as_str())
            && t.is_str()
        {
            let v = expr::lower_expr(cx, &recv_ast, out);
            let sep = match arg_exprs(m).first() {
                Some(a) => lower_arg(cx, a, out),
                None => Expr::str_lit(""),
            };
            return Some(Expr::call(Expr::raw("String"), "join", vec![sep, v]));
        }
        if !matches!(ret_ty, Ty::Iter(_)) {
            return None;
        }
        return Some(lower_source(cx, m, &name, recv_ty, &recv_ast, out));
    }
    Some(lower_adaptor(
        cx, m, &name, &recv_ast, recv_ty, &ret_ty, out,
    ))
}

fn lower_source(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    name: &str,
    recv_ty: &Ty,
    recv_ast: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    let line = cx.line(m.syntax());
    let mut recv = expr::lower_expr(cx, recv_ast, out);
    let mut recv_ty = recv_ty.clone();
    if let Some(target) = traits::deref_target(cx, &recv_ty) {
        recv = Expr::call(recv, "deref", vec![]);
        recv_ty = target;
    }
    let args = arg_exprs(m);
    match (recv_ty.strip_refs(), name) {
        (t @ (Ty::Map { ordered: true, .. } | Ty::Set { ordered: true, .. }), "range") => {
            let is_map = matches!(t, Ty::Map { .. });
            let Some(view) = ordered_range_view(cx, m, recv, is_map, out) else {
                return cx.unsupported(m.syntax(), "BTreeMap/BTreeSet range bounds");
            };
            if is_map {
                Expr::call(Expr::call(view, "entrySet", vec![]), "stream", vec![])
            } else {
                Expr::call(view, "stream", vec![])
            }
        }
        (Ty::Map { .. }, "iter" | "into_iter" | "iter_mut") => {
            Expr::call(Expr::call(recv, "entrySet", vec![]), "stream", vec![])
        }
        (Ty::Map { .. }, "keys" | "into_keys") => {
            Expr::call(Expr::call(recv, "keySet", vec![]), "stream", vec![])
        }
        (Ty::Map { .. }, "values" | "into_values") => {
            Expr::call(Expr::call(recv, "values", vec![]), "stream", vec![])
        }
        // Objects are changed in place through the stream; numbers and Strings would need put().
        (Ty::Map { v, .. }, "values_mut") if !super::is_cell_value_ty(v) => {
            Expr::call(Expr::call(recv, "values", vec![]), "stream", vec![])
        }
        (
            Ty::Vec(_) | Ty::Set { .. } | Ty::Deque(_) | Ty::Heap(_) | Ty::Option(_),
            "iter" | "into_iter",
        ) => Expr::call(recv, "stream", vec![]),
        (Ty::Result(..), "iter") => Expr::call(Expr::call(recv, "ok", vec![]), "stream", vec![]),
        // Received values block until the last Sender is gone (`thread_helpers.java`).
        (t, "iter" | "into_iter" | "try_iter") if super::std_map::sync::is_receiver(t) => {
            let java = if name == "try_iter" {
                "try_iter"
            } else {
                "iter"
            };
            Expr::call(recv, java, vec![])
        }
        (Ty::Vec(t) | Ty::Deque(t), "iter_mut") if !super::is_cell_value_ty(t) => {
            Expr::call(recv, "stream", vec![])
        }
        // Copy the drained part, clear it from the source, then stream the copy; `splice` then
        // inserts its replacement where the part was.
        (Ty::Vec(t), "drain" | "splice") => {
            cx.hoist_in_lambda = true;
            let recv = ensure_simple(cx, recv, &recv_ty, line, out);
            let some = args.first().filter(|a| a.syntax().text() != "..");
            let (start, part) = match some {
                Some(range) => {
                    let Some(cut) = super::std_map::coll::cut_of(cx, range, out) else {
                        return cx.unsupported(range.syntax(), "drain() by this range");
                    };
                    let s = cut.from.unwrap_or_else(|| Expr::raw("0"));
                    let s = ensure_simple(cx, s, &Ty::Int(crate::ty::Int::Usize), line, out);
                    let size = || Expr::call(recv.clone(), "size", vec![]);
                    let e = cut.to.unwrap_or_else(size);
                    let view = cx.fresh("part");
                    out.push(Stmt::new(
                        line,
                        StmtKind::Local {
                            ty: format!("List<{}>", t.boxed()),
                            name: view.clone(),
                            init: Some(Expr::call(recv.clone(), "subList", vec![s.clone(), e])),
                        },
                    ));
                    (s, Expr::name(view))
                }
                None => (Expr::raw("0"), recv.clone()),
            };
            let tmp = cx.fresh("drained");
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: format!("List<{}>", t.boxed()),
                    name: tmp.clone(),
                    init: Some(Expr::New {
                        ty: "ArrayList<>".into(),
                        args: vec![part.clone()],
                    }),
                },
            ));
            out.push(Stmt::new(
                line,
                StmtKind::Expr(Expr::call(part, "clear", vec![])),
            ));
            if name == "splice"
                && let Some(with_ast) = args.get(1)
            {
                let with = lower_arg(cx, with_ast, out);
                let with = match cx.ty(with_ast).strip_refs() {
                    Ty::Iter(_) => {
                        Expr::call(with, "collect", vec![Expr::raw("Collectors.toList()")])
                    }
                    _ => with,
                };
                out.push(Stmt::new(
                    line,
                    StmtKind::Expr(Expr::call(recv, "addAll", vec![start, with])),
                ));
            }
            Expr::call(Expr::name(tmp), "stream", vec![])
        }
        // A whole-collection drain: copy, clear, stream the copy (map entries copied as pairs).
        (
            Ty::Map { ordered: false, .. } | Ty::Set { ordered: false, .. } | Ty::Deque(_),
            "drain",
        ) if cx.lambda_depth == 0
            && args
                .first()
                .is_none_or(|a| strip_parens(a).syntax().text() == "..") =>
        {
            let recv = ensure_simple(cx, recv, &recv_ty, line, out);
            let rs = render(&recv);
            let (elem, copy) = match recv_ty.strip_refs() {
                Ty::Map { k, v, .. } => {
                    let e = cx.fresh("e");
                    (
                        format!("Map.Entry<{}, {}>", k.boxed(), v.boxed()),
                        format!(
                            "{rs}.entrySet().stream().map({e} -> Map.entry({e}.getKey(), {e}.getValue())).collect(Collectors.toList())"
                        ),
                    )
                }
                Ty::Set { t, .. } | Ty::Deque(t) => (t.boxed(), format!("new ArrayList<>({rs})")),
                _ => unreachable!(),
            };
            let tmp = cx.fresh("drained");
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: format!("List<{elem}>"),
                    name: tmp.clone(),
                    init: Some(Expr::raw(copy)),
                },
            ));
            out.push(Stmt::new(
                line,
                StmtKind::Expr(Expr::call(recv, "clear", vec![])),
            ));
            Expr::call(Expr::name(tmp), "stream", vec![])
        }
        // `s.drain(a..b)`: the removed text's chars; the rest is reassigned to `s`.
        (Ty::Str, "drain") if cx.lambda_depth == 0 => {
            let p = ensure_simple(cx, recv, &recv_ty, line, out);
            let ps = render(&p);
            let (start, end) = match args.first().map(strip_parens) {
                Some(ast::Expr::RangeExpr(r)) => {
                    use ast::RangeItem;
                    let usize_ty = Ty::Int(crate::ty::Int::Usize);
                    let s = r.start().map(|s| expr::lower_expr(cx, &s, out));
                    let s = s.map(|s| ensure_simple(cx, s, &usize_ty, line, out));
                    let e = r.end().map(|e| expr::lower_expr(cx, &e, out));
                    let e = e.map(|e| ensure_simple(cx, e, &usize_ty, line, out));
                    let e = match e {
                        Some(e) if r.op_kind() == Some(ast::RangeOp::Inclusive) => {
                            format!("{} + 1", render(&e))
                        }
                        Some(e) => render(&e),
                        None => format!("{ps}.length()"),
                    };
                    (s.map(|s| render(&s)).unwrap_or_else(|| "0".into()), e)
                }
                Some(r) if let Some((s, e, inclusive)) = ranges::value_bounds(cx, &r, out) => {
                    let past = if inclusive { " + 1" } else { "" };
                    (render(&s), format!("{}{past}", render(&e)))
                }
                _ => return cx.unsupported(m.syntax(), "`String::drain` by this range"),
            };
            let tmp = cx.fresh("drained");
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: "String".into(),
                    name: tmp.clone(),
                    init: Some(Expr::raw(format!("{ps}.substring({start}, {end})"))),
                },
            ));
            let rest = Expr::raw(format!(
                "{ps}.substring(0, {start}) + {ps}.substring({end})"
            ));
            let assign = expr::place_assign(cx, recv_ast, "=", rest, out);
            out.push(Stmt::new(line, StmtKind::Expr(assign)));
            let c = cx.fresh("c");
            Expr::call(
                Expr::call(Expr::name(tmp), "chars", vec![]),
                "mapToObj",
                vec![Expr::raw(format!("{c} -> (char) {c}"))],
            )
        }
        // `subList` views write through, so the `_mut` forms are the same.
        (Ty::Vec(_), "chunks_mut" | "chunks_exact_mut") => {
            let name = name.trim_end_matches("_mut");
            let v = ensure_simple(cx, recv.clone(), &recv_ty, line, out);
            let k = lower_arg(cx, &args[0], out);
            let k = ensure_simple(cx, k, &Ty::Int(Int::Usize), line, out);
            let i = cx.fresh("i");
            let (vs, ks) = (render(&v), render(&k));
            let count = if name == "chunks" {
                format!("({vs}.size() + {ks} - 1) / {ks}")
            } else {
                format!("{vs}.size() / {ks}")
            };
            Expr::raw(format!(
                "IntStream.range(0, {count}).mapToObj({i} -> {vs}.subList({i} * {ks}, Math.min({i} * {ks} + {ks}, {vs}.size())))"
            ))
        }
        (Ty::Vec(_), "array_windows") => {
            let Some(n) = super::std_map::coll::const_arg(m) else {
                return cx.unsupported(m.syntax(), "array_windows without a `::<N>` length");
            };
            let v = ensure_simple(cx, recv.clone(), &recv_ty, line, out);
            let i = cx.fresh("i");
            let vs = render(&v);
            Expr::raw(format!(
                "IntStream.rangeClosed(0, {vs}.size() - {n}).mapToObj({i} -> {vs}.subList({i}, {i} + {n}))"
            ))
        }
        (Ty::Vec(_), "rchunks" | "rchunks_mut" | "rchunks_exact" | "rchunks_exact_mut") => {
            super::fmt::file_helper(cx, super::std_map::coll::SLICE_VIEW_HELPERS);
            let k = lower_arg(cx, &args[0], out);
            let exact = Expr::raw(if name.contains("exact") {
                "true"
            } else {
                "false"
            });
            Expr::call(
                Expr::static_call("rchunks", vec![recv, k, exact]),
                "stream",
                vec![],
            )
        }
        (Ty::Vec(_), "chunk_by" | "chunk_by_mut") => {
            super::fmt::file_helper(cx, super::std_map::coll::SLICE_VIEW_HELPERS);
            let f = lower_arg(cx, &args[0], out);
            Expr::call(
                Expr::static_call("chunk_by", vec![recv, f]),
                "stream",
                vec![],
            )
        }
        // Splits at the items a predicate picks: `split`, `splitn`, `rsplit`, `rsplitn`,
        // `split_inclusive`, and their `_mut` forms.
        (
            Ty::Vec(_),
            "split"
            | "split_mut"
            | "splitn"
            | "splitn_mut"
            | "rsplit"
            | "rsplit_mut"
            | "rsplitn"
            | "rsplitn_mut"
            | "split_inclusive"
            | "split_inclusive_mut",
        ) => {
            super::fmt::file_helper(cx, super::std_map::coll::SLICE_VIEW_HELPERS);
            let base = name.trim_end_matches("_mut");
            let (n, p) = if base.ends_with('n') {
                (lower_arg(cx, &args[0], out), lower_arg(cx, &args[1], out))
            } else {
                (Expr::raw("-1"), lower_arg(cx, &args[0], out))
            };
            let parts = if base.starts_with('r') {
                Expr::static_call("slice_rsplit", vec![recv, p, n])
            } else {
                let inclusive = (base == "split_inclusive").to_string();
                Expr::static_call("slice_split", vec![recv, p, n, Expr::raw(inclusive)])
            };
            Expr::call(parts, "stream", vec![])
        }
        // `[u8]::escape_ascii` yields the bytes of the escaped text.
        (Ty::Vec(_), "escape_ascii") => {
            super::std_map::coll::bytes_helpers(cx);
            Expr::call(
                Expr::call(Expr::static_call("esc_ascii", vec![recv]), "chars", vec![]),
                "boxed",
                vec![],
            )
        }
        (Ty::Vec(_), "utf8_chunks") => {
            super::std_map::coll::bytes_helpers(cx);
            let chunks = Expr::call(
                Expr::static_call("utf8_chunks", vec![recv]),
                "stream",
                vec![],
            );
            // Simple mode names the pair type: rebuild each entry as that record.
            let parts = [Ty::Str, Ty::Vec(Box::new(Ty::Int(Int::U8)))];
            match crate::tuples::named(&parts) {
                Some(n) => {
                    lambda_params!(cx; e);
                    Expr::call(
                        chunks,
                        "map",
                        vec![Expr::raw(format!(
                            "{e} -> new {}({e}.getKey(), {e}.getValue())",
                            n.name
                        ))],
                    )
                }
                None => chunks,
            }
        }
        (Ty::Vec(_), "windows" | "chunks" | "chunks_exact") => {
            let v = ensure_simple(cx, recv.clone(), &recv_ty, line, out);
            let k = lower_arg(cx, &args[0], out);
            let k = ensure_simple(cx, k, &Ty::Int(Int::Usize), line, out);
            let i = cx.fresh("i");
            let (vs, ks) = (render(&v), render(&k));
            if name == "windows" {
                Expr::raw(format!(
                    "IntStream.rangeClosed(0, {vs}.size() - {ks}).mapToObj({i} -> {vs}.subList({i}, {i} + {ks}))"
                ))
            } else if name == "chunks_exact" {
                Expr::raw(format!(
                    "IntStream.range(0, {vs}.size() / {ks}).mapToObj({i} -> {vs}.subList({i} * {ks}, {i} * {ks} + {ks}))"
                ))
            } else {
                Expr::raw(format!(
                    "IntStream.range(0, ({vs}.size() + {ks} - 1) / {ks}).mapToObj({i} -> {vs}.subList({i} * {ks}, Math.min({vs}.size(), {i} * {ks} + {ks})))"
                ))
            }
        }
        (Ty::Str, "chars") => {
            let c = cx.fresh("c");
            Expr::call(
                Expr::call(recv, "chars", vec![]),
                "mapToObj",
                vec![Expr::raw(format!("{c} -> (char) {c}"))],
            )
        }
        (Ty::Str, "bytes") => boxed(Expr::call(recv, "chars", vec![])),
        // `c.to_uppercase()` iterates the (possibly several) chars of the case mapping.
        (Ty::Char, "to_uppercase" | "to_lowercase") => {
            let c = cx.fresh("c");
            let f = if name == "to_uppercase" {
                "toUpperCase"
            } else {
                "toLowerCase"
            };
            let text = Expr::call(
                Expr::call(Expr::raw("String"), "valueOf", vec![recv]),
                f,
                vec![Expr::raw("Locale.ROOT")],
            );
            Expr::call(
                Expr::call(text, "chars", vec![]),
                "mapToObj",
                vec![Expr::raw(format!("{c} -> (char) {c}"))],
            )
        }
        (Ty::Str, "char_indices") => {
            let s = ensure_simple(cx, recv.clone(), &recv_ty, line, out);
            let i = cx.fresh("i");
            let ss = render(&s);
            Expr::raw(format!(
                "IntStream.range(0, {ss}.length()).mapToObj({i} -> Map.entry({i}, {ss}.charAt({i})))"
            ))
        }
        (Ty::Str, "lines") => Expr::call(recv, "lines", vec![]),
        (Ty::Param(_), "lines") if super::std_map::io::is_line_stdin(cx, &recv_ast) => {
            let recv = Expr::raw(format!("((BufferedReader) {})", render(&recv)));
            let plain = super::std_map::io::plain_lines(cx, m);
            super::std_map::lines_stream(cx, recv, true, plain)
        }
        (Ty::Other(_), "lines" | "bytes") if super::std_map::is_reader_source(&recv_ty) => {
            if name == "bytes" {
                let plain = super::std_map::io::plain_bytes(cx, m);
                super::std_map::bytes_stream(cx, recv, plain)
            } else {
                let line_mode = super::std_map::io::is_line_stdin(cx, &recv_ast);
                let plain = super::std_map::io::plain_lines(cx, m);
                super::std_map::lines_stream(cx, recv, line_mode, plain)
            }
        }
        (Ty::Str, "split_whitespace" | "split_ascii_whitespace") => {
            let w = cx.fresh("w");
            let parts = Expr::call(
                Expr::call(recv, "strip", vec![]),
                "split",
                vec![Expr::str_lit("\\s+")],
            );
            Expr::call(
                Expr::call(Expr::raw("Arrays"), "stream", vec![parts]),
                "filter",
                vec![Expr::raw(format!("{w} -> !{w}.isEmpty()"))],
            )
        }
        // `escape_*` iterate the chars of the escaped text.
        (Ty::Char | Ty::Str, "escape_debug" | "escape_default" | "escape_unicode") => {
            super::fmt::file_helper(cx, super::fmt::ESC_CHAR);
            super::fmt::file_helper(cx, super::std_map::ESC_HELPER);
            let text = if recv_ty.strip_refs() == &Ty::Char {
                Expr::call(Expr::raw("String"), "valueOf", vec![recv])
            } else {
                recv
            };
            lambda_params!(cx; c);
            let escaped = Expr::static_call(name, vec![text]);
            Expr::call(
                Expr::call(escaped, "chars", vec![]),
                "mapToObj",
                vec![Expr::raw(format!("{c} -> (char) {c}"))],
            )
        }
        (Ty::Str, "encode_utf16") => {
            lambda_params!(cx; c);
            Expr::call(
                Expr::call(recv, "chars", vec![]),
                "mapToObj",
                vec![Expr::raw(format!("{c} -> (short) {c}"))],
            )
        }
        // Matches of a string, char or char predicate: positions, pieces, or the text split there.
        (
            Ty::Str,
            "match_indices" | "rmatch_indices" | "rmatches" | "split_inclusive"
            | "rsplit_terminator",
        ) => {
            super::fmt::file_helper(cx, super::std_map::STR_MATCH_HELPERS);
            let pat = match char_predicate(cx, &args[0], out) {
                Some(p) => p,
                None => match text_pattern(cx, &args[0], out) {
                    Ok(p) => p,
                    Err(_) => return cx.unsupported(m.syntax(), &format!("{name}() pattern")),
                },
            };
            let s = ensure_simple(cx, recv, &recv_ty, line, out);
            match name {
                "split_inclusive" => Expr::call(str_split(s, pat, true), "stream", vec![]),
                "rsplit_terminator" => {
                    let parts = super::std_map::push_local(
                        cx,
                        line,
                        "List<String>".into(),
                        Some(str_split(s, pat, false)),
                        out,
                        "parts",
                    );
                    Expr::raw(format!(
                        "({parts}.getLast().isEmpty() ? {parts}.subList(0, {parts}.size() - 1) : {parts}).reversed().stream()"
                    ))
                }
                _ => {
                    lambda_params!(cx; mm = "m");
                    let piece = Expr::raw(format!("{}.substring({mm}[0], {mm}[1])", render(&s)));
                    let item = if name == "rmatches" {
                        piece
                    } else {
                        let item_ty = match cx.ty(&ast::Expr::MethodCallExpr(m.clone())) {
                            Ty::Iter(t) => *t,
                            t => t,
                        };
                        expr::tuple_expr(cx, &item_ty, vec![Expr::raw(format!("{mm}[0]")), piece])
                    };
                    let found = Expr::static_call(
                        if name.starts_with('r') {
                            "str_rmatches"
                        } else {
                            "str_matches"
                        },
                        vec![s, pat],
                    );
                    Expr::call(
                        Expr::call(found, "stream", vec![]),
                        "map",
                        vec![Expr::Lambda {
                            params: vec![mm],
                            body: LambdaBody::Expr(Box::new(item)),
                        }],
                    )
                }
            }
        }
        // Non-overlapping occurrences of a literal pattern, or the chars a predicate accepts.
        (Ty::Str, "matches") => {
            let pat_ast = args[0].clone();
            if let Some(p) = char_predicate(cx, &pat_ast, out) {
                lambda_params!(cx; c);
                let chars = Expr::call(
                    Expr::call(recv, "chars", vec![]),
                    "mapToObj",
                    vec![Expr::raw(format!("{c} -> (char) {c}"))],
                );
                let kept = Expr::call(chars, "filter", vec![p]);
                return Expr::call(kept, "map", vec![Expr::raw("String::valueOf")]);
            }
            let Ok(pat) = text_pattern(cx, &pat_ast, out) else {
                return cx.unsupported(m.syntax(), "matches() pattern");
            };
            let quoted = regex_of(cx, literal_pattern(&pat_ast), pat);
            cx.import("java.util.regex.Pattern");
            let matcher = Expr::call(
                Expr::call(Expr::raw("Pattern"), "compile", vec![quoted]),
                "matcher",
                vec![recv],
            );
            lambda_params!(cx; r);
            Expr::call(
                Expr::call(matcher, "results", vec![]),
                "map",
                vec![Expr::raw(format!("{r} -> {r}.group()"))],
            )
        }
        // `rsplit`: the `split` pieces, last first.
        (Ty::Str, "rsplit") => {
            let list = match split_by(cx, &args[0], out) {
                SplitBy::Regex(r) => Expr::call(
                    Expr::raw("Arrays"),
                    "asList",
                    vec![Expr::call(recv, "split", vec![r, Expr::raw("-1")])],
                ),
                SplitBy::Pred(p) => split_predicate(cx, recv, p, Expr::raw("-1"), line, out),
                SplitBy::Other => return cx.unsupported(m.syntax(), "rsplit() pattern"),
            };
            Expr::call(Expr::call(list, "reversed", vec![]), "stream", vec![])
        }
        // `rsplitn(n, sep)`: split the reversed text by the reversed separator, then un-reverse.
        (Ty::Str, "rsplitn") => {
            let limit = lower_arg(cx, &args[0], out);
            let pat_ast = args[1].clone();
            let pat_ty = cx.ty(&pat_ast);
            if let Some(p) = char_predicate(cx, &pat_ast, out) {
                return rsplitn_predicate(cx, recv, p, limit, line, out);
            }
            let p = lower_arg(cx, &pat_ast, out);
            let rev = |e: Expr| {
                Expr::call(
                    Expr::call(
                        Expr::New {
                            ty: "StringBuilder".into(),
                            args: vec![e],
                        },
                        "reverse",
                        vec![],
                    ),
                    "toString",
                    vec![],
                )
            };
            let pat = match pat_ty.strip_refs() {
                Ty::Str => rev(p),
                Ty::Char => Expr::call(Expr::raw("String"), "valueOf", vec![p]),
                _ => return cx.unsupported(m.syntax(), "rsplitn() pattern"),
            };
            let reversed = literal_pattern(&pat_ast).map(|s| s.chars().rev().collect());
            let quoted = regex_of(cx, reversed, pat);
            let parts = Expr::call(rev(recv), "split", vec![quoted, limit]);
            let x = cx.fresh_param("part");
            let back = Expr::Lambda {
                params: vec![x.clone()],
                body: LambdaBody::Expr(Box::new(rev(Expr::name(&x)))),
            };
            cx.release_param(&x);
            Expr::call(
                Expr::call(Expr::raw("Arrays"), "stream", vec![parts]),
                "map",
                vec![back],
            )
        }
        // `split_terminator`: `split` without one trailing empty piece.
        (Ty::Str, "split_terminator") if cx.lambda_depth == 0 => {
            let quoted = match split_by(cx, &args[0], out) {
                SplitBy::Regex(r) => r,
                SplitBy::Pred(p) => {
                    let parts = split_predicate(cx, recv, p, Expr::raw("-1"), line, out);
                    let text = render(&parts);
                    out.push(Stmt::new(
                        line,
                        StmtKind::Raw(format!(
                            "if ({text}.getLast().isEmpty()) {text}.removeLast();"
                        )),
                    ));
                    return Expr::call(parts, "stream", vec![]);
                }
                SplitBy::Other => return cx.unsupported(m.syntax(), "split_terminator() pattern"),
            };
            let parts = super::std_map::push_local(
                cx,
                line,
                "String[]".into(),
                Some(Expr::call(recv, "split", vec![quoted, Expr::raw("-1")])),
                out,
                "parts",
            );
            let n = format!("{parts}.length");
            Expr::raw(format!(
                "Arrays.stream({parts}, 0, {parts}[{n} - 1].isEmpty() ? {n} - 1 : {n})"
            ))
        }
        (Ty::Str, "split" | "splitn") => {
            let (limit, pat_ast) = if name == "splitn" {
                (lower_arg(cx, &args[0], out), args[1].clone())
            } else {
                (Expr::raw("-1"), args[0].clone())
            };
            match split_by(cx, &pat_ast, out) {
                SplitBy::Regex(r) => Expr::call(
                    Expr::raw("Arrays"),
                    "stream",
                    vec![Expr::call(recv, "split", vec![r, limit])],
                ),
                SplitBy::Pred(p) => {
                    let parts = split_predicate(cx, recv, p, limit, line, out);
                    Expr::call(parts, "stream", vec![])
                }
                SplitBy::Other => cx.unsupported(m.syntax(), "split() pattern"),
            }
        }
        _ => cx.unsupported(
            m.syntax(),
            &format!("iterator source `{name}` on `{}`", recv_ty.describe()),
        ),
    }
}

enum SplitBy {
    Regex(Expr),
    Pred(Expr),
    Other,
}

fn split_by(cx: &mut Cx, pat: &ast::Expr, out: &mut Vec<Stmt>) -> SplitBy {
    // `&['-', '_']` is a set of separators, i.e. one regex character class.
    if let Some(chars) = char_set(pat) {
        return SplitBy::Regex(Expr::str_lit(&char_class(&chars)));
    }
    if let Some(p) = char_predicate(cx, pat, out) {
        return SplitBy::Pred(p);
    }
    match text_pattern(cx, pat, out) {
        Ok(p) => SplitBy::Regex(regex_of(cx, literal_pattern(pat), p)),
        Err(_) => SplitBy::Other,
    }
}

// A closure, `char::is_whitespace` or set of chars as a `Predicate<Character>`.
pub(super) fn char_predicate(cx: &mut Cx, pat: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    if let Some(chars) = char_set(pat) {
        let set = render(&Expr::str_lit(&chars.iter().collect::<String>()));
        lambda_params!(cx; c);
        return Some(Expr::raw(format!("{c} -> {set}.indexOf({c}) >= 0")));
    }
    let ty = cx.ty(pat);
    let by_fn = matches!(strip_parens(pat), ast::Expr::ClosureExpr(_))
        || matches!(ty.strip_refs(), Ty::Fn { .. });
    let by_set = matches!(ty.strip_refs(), Ty::Vec(e) if **e == Ty::Char);
    if !by_fn && !by_set {
        return None;
    }
    let p = lower_arg(cx, pat, out);
    Some(if by_set {
        Expr::raw(format!("{}::contains", render(&p)))
    } else {
        as_predicate(cx, pat, p)
    })
}

pub(super) fn as_predicate(cx: &Cx, pat: &ast::Expr, p: Expr) -> Expr {
    let pat = match strip_parens(pat) {
        ast::Expr::RefExpr(r) => r.expr().unwrap_or_else(|| pat.clone()),
        p => p,
    };
    if cx.local_of_path(&pat).is_some() || matches!(pat, ast::Expr::FieldExpr(_)) {
        Expr::raw(format!("{}::apply", render(&p)))
    } else {
        p
    }
}

// Literal chars of `&['-', '_']` / `['-', '_']` / `&['-', '_'][..]`, if it is one.
pub(super) fn char_set(e: &ast::Expr) -> Option<Vec<char>> {
    use ast::RangeItem;
    let e = match strip_parens(e) {
        ast::Expr::RefExpr(r) => r.expr()?,
        other => other,
    };
    let array = match strip_parens(&e) {
        ast::Expr::IndexExpr(ix) => match ix.index().map(|i| strip_parens(&i)) {
            Some(ast::Expr::RangeExpr(r)) if r.start().is_none() && r.end().is_none() => {
                ix.base()?
            }
            _ => return None,
        },
        other => other,
    };
    let ast::Expr::ArrayExpr(array) = array else {
        return None;
    };
    let mut chars = Vec::new();
    for item in array.exprs() {
        let ast::Expr::Literal(lit) = strip_parens(&item) else {
            return None;
        };
        let ast::LiteralKind::Char(c) = lit.kind() else {
            return None;
        };
        chars.push(c.value().ok()?);
    }
    (!chars.is_empty()).then_some(chars)
}

// A `&str` / `char` pattern as Java text, or `Err` with the lowered closure / char set.
fn text_pattern(cx: &mut Cx, pat: &ast::Expr, out: &mut Vec<Stmt>) -> Result<Expr, Expr> {
    let ty = cx.ty(pat);
    let p = lower_arg(cx, pat, out);
    match ty.strip_refs() {
        Ty::Str => Ok(p),
        Ty::Char => Ok(Expr::call(Expr::raw("String"), "valueOf", vec![p])),
        _ => Err(p),
    }
}

// The text of a string or char literal pattern (`","`, `&","`, `' '`).
pub(super) fn literal_pattern(e: &ast::Expr) -> Option<String> {
    let e = match strip_parens(e) {
        ast::Expr::RefExpr(r) => strip_parens(&r.expr()?),
        other => other,
    };
    let ast::Expr::Literal(lit) = e else {
        return None;
    };
    match lit.kind() {
        ast::LiteralKind::Char(c) => c.value().ok().map(String::from),
        ast::LiteralKind::String(s) => s.value().ok().map(|v| v.to_string()),
        _ => None,
    }
}

// A literal with no regex metacharacters is its own regex; anything else goes through `Pattern.quote`.
fn regex_of(cx: &mut Cx, literal: Option<String>, pat: Expr) -> Expr {
    if let Some(s) = literal
        && !s.is_empty()
        && !s.chars().any(|c| "\\^$.|?*+()[]{}".contains(c))
    {
        return Expr::str_lit(&s);
    }
    cx.import("java.util.regex.Pattern");
    Expr::call(Expr::raw("Pattern"), "quote", vec![pat])
}

// Regex character class matching any of `chars`.
pub(super) fn char_class(chars: &[char]) -> String {
    let mut text = String::from("[");
    for c in chars {
        match c {
            '\\' | ']' | '^' | '-' => {
                text.push('\\');
                text.push(*c);
            }
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            c if (*c as u32) < 0x20 => text.push_str(&format!("\\x{:02x}", *c as u32)),
            c => text.push(*c),
        }
    }
    text.push(']');
    text
}

// `s.split(|c| ...)`: cut the string wherever the predicate holds (no regex for that).
fn split_predicate(
    cx: &mut Cx,
    recv: Expr,
    pred: Expr,
    limit: Expr,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    cx.hoist_in_lambda = true;
    let s = ensure_simple(cx, recv, &Ty::Str, line, out);
    let parts = cx.fresh("parts");
    let from = cx.fresh("from");
    let i = cx.fresh("i");
    let sv = render(&s);
    let pv = format!("((Predicate<Character>) {})", render(&pred));
    // `splitn` keeps the rest of the string in its last element.
    let cap = if matches!(&limit, Expr::Raw(l) if l == "-1") {
        String::new()
    } else {
        let n = ensure_simple(cx, limit, &Ty::Int(Int::Usize), line, out);
        format!(" && {parts}.size() < {} - 1", render(&n))
    };
    out.push(Stmt::new(
        line,
        StmtKind::Raw(format!(
            "List<String> {parts} = new ArrayList<>(); int {from} = 0;"
        )),
    ));
    out.push(Stmt::new(line, StmtKind::Raw(format!(
        "for (int {i} = 0; {i} < {sv}.length(){cap}; {i}++) if ({pv}.test({sv}.charAt({i}))) {{ {parts}.add({sv}.substring({from}, {i})); {from} = {i} + 1; }}"
    ))));
    out.push(Stmt::new(
        line,
        StmtKind::Raw(format!("{parts}.add({sv}.substring({from}));")),
    ));
    Expr::name(parts)
}

fn rsplitn_predicate(
    cx: &mut Cx,
    recv: Expr,
    pred: Expr,
    limit: Expr,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    cx.hoist_in_lambda = true;
    let s = render(&ensure_simple(cx, recv, &Ty::Str, line, out));
    let n = render(&ensure_simple(cx, limit, &Ty::Int(Int::Usize), line, out));
    let (parts, to, i) = (cx.fresh("parts"), cx.fresh("to"), cx.fresh("i"));
    let pred = render(&pred);
    out.push(Stmt::new(
        line,
        StmtKind::Raw(format!(
            "List<String> {parts} = new ArrayList<>(); int {to} = {s}.length();"
        )),
    ));
    out.push(Stmt::new(line, StmtKind::Raw(format!(
        "for (int {i} = {to} - 1; {i} >= 0 && {parts}.size() < {n} - 1; {i}--) if (((Predicate<Character>) {pred}).test({s}.charAt({i}))) {{ {parts}.add({s}.substring({i} + 1, {to})); {to} = {i}; }}"
    ))));
    out.push(Stmt::new(
        line,
        StmtKind::Raw(format!("{parts}.add({s}.substring(0, {to}));")),
    ));
    Expr::call(Expr::name(parts), "stream", vec![])
}

// The explicit type a `map` needs when its closure builds different variants (`new Op.Addx(..)`
// and `new Op.Noop()`, `new Ok<>(..)` and `new Err<>(..)`): javac would infer their intersection.
pub(super) fn map_witness(out_item: &Ty, f: &Expr) -> Option<String> {
    let text = render(f);
    let needed = match out_item.strip_refs() {
        Ty::Adt { java, args, .. } if args.is_empty() => text.contains(&format!("new {java}.")),
        Ty::Result(..) => text.contains("new Ok<") || text.contains("new Err<"),
        // `{ ..; return new ArrayList<>(..); }` gives a Stream<ArrayList<T>>, not a Stream<List<T>>.
        Ty::Vec(_) | Ty::Set { .. } | Ty::Map { .. } | Ty::Deque(_) => {
            matches!(
                f,
                Expr::Lambda {
                    body: LambdaBody::Block(_),
                    ..
                }
            ) && text.split("return ").skip(1).any(|r| {
                let e = r.split(';').next().unwrap_or_default();
                ["ArrayList", "Hash", "Tree", "ArrayDeque"]
                    .iter()
                    .any(|c| e.starts_with(&format!("new {c}")))
                    || e.ends_with("::new))")
            })
        }
        _ => false,
    };
    (needed && out_item.is_nameable()).then(|| out_item.strip_refs().boxed())
}

fn item_of(t: &Ty) -> Ty {
    match t.strip_refs() {
        Ty::Iter(i) => (**i).clone(),
        _ => Ty::Other("?".into()),
    }
}

// The string in `s.chars().rev()`, if `e` is exactly that.
fn chars_rev_of(cx: &Cx, e: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::MethodCallExpr(rev) = strip_parens(e) else {
        return None;
    };
    if method_name(&rev) != "rev" {
        return None;
    }
    let ast::Expr::MethodCallExpr(chars) = strip_parens(&rev.receiver()?) else {
        return None;
    };
    if method_name(&chars) != "chars" {
        return None;
    }
    let s = chars.receiver()?;
    cx.ty(&s).is_str().then_some(s)
}

fn lower_adaptor(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    name: &str,
    recv_ast: &ast::Expr,
    recv_ty: &Ty,
    ret_ty: &Ty,
    out: &mut Vec<Stmt>,
) -> Expr {
    use ast::RangeItem;
    let line = cx.line(m.syntax());
    let args = arg_exprs(m);
    let item = item_of(recv_ty);

    // `a.iter().zip(&b).map(|(x, y)| ..)`: an index stream whose closure reads the lists.
    if let Some(e) = super::indexed::fused(cx, m, name, recv_ast, out) {
        return e;
    }

    // `s.chars().rev().collect::<String>()`: reverse the string itself.
    if name == "collect"
        && matches!(ret_ty.strip_refs(), Ty::Str)
        && let Some(s) = chars_rev_of(cx, recv_ast)
    {
        let s = expr::lower_expr(cx, &s, out);
        let reversed = Expr::call(
            Expr::New {
                ty: "StringBuilder".into(),
                args: vec![s],
            },
            "reverse",
            vec![],
        );
        return Expr::call(reversed, "toString", vec![]);
    }

    // Range specials, before the receiver is turned into a stream.
    if let ast::Expr::RangeExpr(r) = strip_parens(recv_ast)
        && r.end().is_some()
        && matches!(name, "rev" | "step_by")
    {
        let class = if range_is_long(cx, &r) {
            "LongStream"
        } else {
            "IntStream"
        };
        let (s, e, inclusive) = range_bounds(cx, &r, out);
        let i = cx.fresh("i");
        let (ss, es) = (render(&s), render(&e));
        return if name == "rev" {
            let first = if inclusive { es } else { format!("{es} - 1") };
            boxed(Expr::raw(format!(
                "{class}.iterate({first}, {i} -> {i} >= {ss}, {i} -> {i} - 1)"
            )))
        } else {
            let k = render(&lower_arg(cx, &args[0], out));
            let cmp = if inclusive { "<=" } else { "<" };
            boxed(Expr::raw(format!(
                "{class}.iterate({ss}, {i} -> {i} {cmp} {es}, {i} -> {i} + {k})"
            )))
        };
    }
    let direct_list = matches!(strip_parens(recv_ast), ast::Expr::MethodCallExpr(_))
        .then(|| list_receiver_of_iter(cx, recv_ast))
        .flatten();
    // A slice iterator's `nth`/`last`/`skip` are O(1) in Rust; a stream would walk the list.
    // (`skip` only matters when what follows stops early.)
    let short_after_skip = || {
        m.syntax()
            .parent()
            .and_then(ast::MethodCallExpr::cast)
            .is_some_and(|p| {
                matches!(
                    method_name(&p).as_str(),
                    "next" | "nth" | "take" | "find" | "any" | "position" | "take_while"
                )
            })
    };
    if (matches!(name, "nth" | "last") || (name == "skip" && short_after_skip()))
        && let Some(list_ast) = &direct_list
    {
        let v = expr::lower_expr(cx, list_ast, out);
        if name == "last" {
            return Expr::call(
                Expr::call(Expr::call(v, "reversed", vec![]), "stream", vec![]),
                "findFirst",
                vec![],
            );
        }
        let lt = cx.ty(list_ast);
        let v = ensure_simple(cx, v, &lt, line, out);
        let args = arg_exprs(m);
        let i = lower_arg(cx, &args[0], out);
        let size = Expr::call(v.clone(), "size", vec![]);
        if name == "skip" {
            let from = Expr::call(Expr::raw("Math"), "min", vec![i, size.clone()]);
            return Expr::call(Expr::call(v, "subList", vec![from, size]), "stream", vec![]);
        }
        let i = ensure_simple(cx, i, &Ty::Int(crate::ty::Int::Usize), line, out);
        let empty = match ret_ty.strip_refs() {
            Ty::Option(t) if t.is_nameable() => format!("Optional.<{}>empty()", t.boxed()),
            _ => "Optional.empty()".into(),
        };
        return Expr::Ternary(
            Box::new(Expr::bin(i.clone(), "<", size)),
            Box::new(Expr::call(
                Expr::raw("Optional"),
                "of",
                vec![Expr::call(v, "get", vec![i])],
            )),
            Box::new(Expr::raw(empty)),
        );
    }
    // `v.iter().rev()` on a list: reversed view.
    if name == "rev"
        && let Some(list_ast) = &direct_list
    {
        let v = expr::lower_expr(cx, list_ast, out);
        return Expr::call(Expr::call(v, "reversed", vec![]), "stream", vec![]);
    }
    if name == "next_back"
        && let ast::Expr::MethodCallExpr(source_call) = strip_parens(recv_ast)
        && let Some(source) = source_call.receiver()
    {
        let source_name = method_name(&source_call);
        let source_ty = cx.ty(&source);
        let view = match (source_ty.strip_refs(), source_name.as_str()) {
            (Ty::Map { ordered: true, .. }, "iter" | "keys" | "values") => {
                let map = expr::lower_expr(cx, &source, out);
                let map = Expr::call(map, "descendingMap", vec![]);
                Some(Expr::call(
                    map,
                    match source_name.as_str() {
                        "keys" => "keySet",
                        "values" => "values",
                        _ => "entrySet",
                    },
                    vec![],
                ))
            }
            (Ty::Set { ordered: true, .. }, "iter") => {
                let set = expr::lower_expr(cx, &source, out);
                Some(Expr::call(set, "descendingSet", vec![]))
            }
            (t @ (Ty::Map { ordered: true, .. } | Ty::Set { ordered: true, .. }), "range") => {
                let is_map = matches!(t, Ty::Map { .. });
                let recv = expr::lower_expr(cx, &source, out);
                ordered_range_view(cx, &source_call, recv, is_map, out).map(|v| {
                    if is_map {
                        Expr::call(Expr::call(v, "descendingMap", vec![]), "entrySet", vec![])
                    } else {
                        Expr::call(v, "descendingSet", vec![])
                    }
                })
            }
            (Ty::Vec(_), "iter" | "into_iter") => {
                let list = expr::lower_expr(cx, &source, out);
                Some(Expr::call(list, "reversed", vec![]))
            }
            _ => None,
        };
        if let Some(view) = view {
            return Expr::call(Expr::call(view, "stream", vec![]), "findFirst", vec![]);
        }
    }
    // `v.iter().enumerate()` on a list: index stream.
    if name == "enumerate"
        && let Some(list_ast) = &direct_list
    {
        let v = expr::lower_expr(cx, list_ast, out);
        let lt = cx.ty(list_ast);
        let v = ensure_simple(cx, v, &lt, line, out);
        let i = cx.fresh("i");
        let vs = render(&v);
        return Expr::raw(format!(
            "IntStream.range(0, {vs}.size()).mapToObj({i} -> Map.entry({i}, {vs}.get({i})))"
        ));
    }

    let src = expr::lower_expr(cx, recv_ast, out);
    // `lines().flatten()`, `lines().map(|l| l.unwrap())`: the items are already plain Strings.
    if super::std_map::io::plain_adaptor(cx, name, m, recv_ast) {
        return src;
    }
    lower_adaptor_core(cx, m, name, src, item, ret_ty, line, out)
}

// Lexicographic comparison of two iterators; a `null` element comparison (NaN) makes the whole
// comparison undefined, like Rust's `partial_cmp`.
fn str_split(s: Expr, pat: Expr, inclusive: bool) -> Expr {
    let matches = Expr::static_call("str_matches", vec![s.clone(), pat]);
    let inclusive = Expr::raw(inclusive.to_string());
    Expr::static_call("str_split", vec![s, matches, inclusive])
}

const LEX_CMP: &str = include_str!("../support/helpers/lex_cmp.java");

pub(crate) const IS_SORTED: &str = include_str!("../support/helpers/is_sorted.java");

// `is_sorted`'s `<=` on `t`; typed parameters, since an empty `Vec::new()` source is a `List<Object>`.
pub(crate) fn sorted_le(cx: &mut Cx, t: &Ty) -> Expr {
    lambda_params!(cx; x, y);
    let b = t.boxed();
    Expr::raw(match t.strip_refs() {
        t if t.is_primitive() => format!("({b} {x}, {b} {y}) -> {x} <= {y}"),
        t => format!(
            "({b} {x}, {b} {y}) -> {} <= 0",
            super::std_map::coll::compare_call(cx, t, &x, &y)
        ),
    })
}

// Display of a char iterator (case maps, escapes) or of `escape_ascii`'s ASCII bytes: the text.
pub(crate) fn char_iter_text(cx: &mut Cx, stream: Expr, item: &Ty) -> Expr {
    let to_text = if item.strip_refs() == &Ty::Char {
        "String::valueOf".to_string()
    } else {
        lambda_params!(cx; b);
        format!("{b} -> String.valueOf((char) (int) {b})")
    };
    Expr::call(
        Expr::call(stream, "map", vec![Expr::raw(to_text)]),
        "collect",
        vec![Expr::raw("Collectors.joining()")],
    )
}

// The type a key closure returns (`|p| p.1`).
pub(crate) fn closure_body_ty(cx: &Cx, e: &ast::Expr) -> Option<Ty> {
    match strip_parens(e) {
        ast::Expr::ClosureExpr(c) => c.body().map(|b| cx.ty(&b)),
        _ => None,
    }
}

// `try_fold` stops at the first `None` / `Err` the closure returns.
const TRY_FOLD_OPT: &str = include_str!("../support/helpers/try_fold_opt.java");

const TRY_FOLD_RES: &str = include_str!("../support/helpers/try_fold_res.java");

const TRY_FOR_EACH: &str = include_str!("../support/helpers/try_for_each.java");

// `(x, y) -> ..` comparing two items as `partial_cmp` would: an Integer, or null for NaN.
fn partial_cmp_fn(cx: &mut Cx, item: &Ty) -> String {
    lambda_params!(cx; x, y);
    let body = match item.strip_refs() {
        Ty::F64 => format!("{x}.isNaN() || {y}.isNaN() ? null : Double.compare({x}, {y})"),
        Ty::F32 => format!("{x}.isNaN() || {y}.isNaN() ? null : Float.compare({x}, {y})"),
        t => super::std_map::coll::compare_call(cx, t, &x, &y),
    };
    format!("({x}, {y}) -> {body}")
}

// Rust's `size_hint()` of an iterator chain, from its source size and each adapter's rule, as Java
// int expressions; `None` for chains whose hint depends on the items (`flat_map`).
fn size_hint(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<(String, Option<String>)> {
    let e = strip_parens(e);
    // A collection passed to `zip` / `chain` iterates all its items.
    if matches!(
        cx.ty(&e).strip_refs(),
        Ty::Vec(_) | Ty::Deque(_) | Ty::Map { .. } | Ty::Set { .. }
    ) {
        let n = format!("{}.size()", render(&expr::lower_expr(cx, &e, out)));
        return Some((n.clone(), Some(n)));
    }
    if let ast::Expr::RangeExpr(r) = &e {
        let (a, b, inclusive) = range_bounds(cx, r, out);
        let (a, b) = (render(&a), render(&b));
        let n = if inclusive {
            format!("Math.max(0, {b} - {a} + 1)")
        } else {
            format!("Math.max(0, {b} - {a})")
        };
        return Some((n.clone(), Some(n)));
    }
    let ast::Expr::MethodCallExpr(m) = &e else {
        return None;
    };
    let name = method_name(m);
    let recv = m.receiver()?;
    let arg = |cx: &mut Cx, out: &mut Vec<Stmt>| -> Option<String> {
        let a = m.arg_list()?.args().next()?;
        let k = render(&expr::lower_expr(cx, &a, out));
        // Goes into `lo - k`.
        Some(if k.contains(" & ") {
            format!("({k})")
        } else {
            k
        })
    };
    let rty = cx.ty(&recv);
    let collection = matches!(
        rty.strip_refs(),
        Ty::Vec(_) | Ty::Deque(_) | Ty::Map { .. } | Ty::Set { .. } | Ty::Heap(_)
    );
    match name.as_str() {
        "iter" | "iter_mut" | "into_iter" | "keys" | "values" | "values_mut" if collection => {
            let n = format!("{}.size()", render(&expr::lower_expr(cx, &recv, out)));
            Some((n.clone(), Some(n)))
        }
        "chars" | "char_indices" | "bytes" if rty.is_str() => {
            cx.import("java.nio.charset.StandardCharsets");
            let b = format!(
                "{}.getBytes(StandardCharsets.UTF_8).length",
                render(&expr::lower_expr(cx, &recv, out))
            );
            if name == "bytes" {
                Some((b.clone(), Some(b)))
            } else {
                Some((format!("({b} + 3) / 4"), Some(b)))
            }
        }
        "map" | "inspect" | "rev" | "copied" | "cloned" | "enumerate" | "fuse" | "by_ref"
        | "peekable" => size_hint(cx, &recv, out),
        "filter" | "filter_map" | "take_while" | "skip_while" | "map_while" | "scan" => {
            let (_, hi) = size_hint(cx, &recv, out)?;
            Some(("0".into(), hi))
        }
        "skip" => {
            let (lo, hi) = size_hint(cx, &recv, out)?;
            let k = arg(cx, out)?;
            Some((
                format!("Math.max(0, {lo} - {k})"),
                hi.map(|h| format!("Math.max(0, {h} - {k})")),
            ))
        }
        "take" => {
            let (lo, hi) = size_hint(cx, &recv, out)?;
            let k = arg(cx, out)?;
            let hi = match hi {
                Some(h) => format!("Math.min({h}, {k})"),
                None => k.clone(),
            };
            Some((format!("Math.min({lo}, {k})"), Some(hi)))
        }
        "step_by" => {
            let (lo, hi) = size_hint(cx, &recv, out)?;
            let s = arg(cx, out)?;
            let step = |n: String| format!("({n} == 0 ? 0 : 1 + ({n} - 1) / {s})");
            Some((step(lo), hi.map(step)))
        }
        "chain" | "zip" => {
            let (lo1, hi1) = size_hint(cx, &recv, out)?;
            let other = m.arg_list()?.args().next()?;
            let (lo2, hi2) = size_hint(cx, &other, out)?;
            if name == "chain" {
                let hi = hi1.zip(hi2).map(|(a, b)| format!("{a} + {b}"));
                return Some((format!("{lo1} + {lo2}"), hi));
            }
            let hi = match (hi1, hi2) {
                (Some(a), Some(b)) => Some(format!("Math.min({a}, {b})")),
                (a, b) => a.or(b),
            };
            Some((format!("Math.min({lo1}, {lo2})"), hi))
        }
        _ => None,
    }
}

fn lower_adaptor_core(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    name: &str,
    src: Expr,
    item: Ty,
    ret_ty: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    let args = arg_exprs(m);
    let call = |name: &str, args: Vec<Expr>| Expr::call(src.clone(), name, args);
    match name {
        "map" | "filter" | "for_each" | "inspect" | "take_while" | "skip_while" | "any" | "all" => {
            let f = lower_arg(cx, &args[0], out);
            // `.map(Into::into)` where the caller converted already.
            if name == "map"
                && let Expr::Lambda {
                    params,
                    body: LambdaBody::Expr(body),
                } = &f
                && let ([p], Expr::Name(n)) = (params.as_slice(), &**body)
                && p == n
                && is_into(&args[0])
            {
                return src;
            }
            let jname = match name {
                "for_each" => "forEach",
                "inspect" => "peek",
                "take_while" => "takeWhile",
                "skip_while" => "dropWhile",
                "any" => "anyMatch",
                "all" => "allMatch",
                n => n,
            };
            // `|c| c.to_vec()` makes a Stream<ArrayList<T>>, which won't collect into List<List<T>>.
            if name == "map"
                && let Expr::Lambda {
                    body: LambdaBody::Expr(body),
                    ..
                } = &f
                && (matches!(&**body, Expr::New { ty, .. } if ty.starts_with("ArrayList") || ty.starts_with("Hash") || ty.starts_with("Tree") || ty.starts_with("ArrayDeque"))
                    || render(body).ends_with("::new))"))
                && let Ty::Iter(out_item) = ret_ty.strip_refs()
                && out_item.is_nameable()
            {
                return call(&format!("<{}>map", out_item.boxed()), vec![f]);
            }
            if name == "map"
                && let Ty::Iter(out_item) = ret_ty.strip_refs()
                && let Some(w) = map_witness(out_item, &f)
            {
                return call(&format!("<{w}>map"), vec![f]);
            }
            call(jname, vec![f])
        }
        "filter_map" => {
            let f = lower_arg(cx, &args[0], out);
            // A block returning a bare `Optional.empty()` (from `?`) leaves javac inferring Object.
            let map = match ret_ty.strip_refs() {
                Ty::Iter(out_item)
                    if out_item.is_nameable()
                        && matches!(
                            &f,
                            Expr::Lambda {
                                body: LambdaBody::Block(_),
                                ..
                            }
                        )
                        && render(&f).contains("return Optional.empty()") =>
                {
                    format!("<Optional<{}>>map", out_item.boxed())
                }
                _ => "map".to_string(),
            };
            Expr::call(
                call(&map, vec![f]),
                "flatMap",
                vec![Expr::raw("Optional::stream")],
            )
        }
        "map_while" => {
            let f = lower_arg(cx, &args[0], out);
            let mapped = Expr::call(
                call("map", vec![f]),
                "takeWhile",
                vec![Expr::raw("Optional::isPresent")],
            );
            Expr::call(mapped, "map", vec![Expr::raw("Optional::get")])
        }
        "flat_map" => {
            let inner_ty = match strip_parens(&args[0]) {
                ast::Expr::ClosureExpr(c) => {
                    c.body().map(|b| cx.ty(&b)).unwrap_or(Ty::Other("?".into()))
                }
                // `flat_map(leaves)`: a function's return type.
                f => match cx.ty(&f) {
                    Ty::Fn { ret, .. } => *ret,
                    _ => Ty::Other("?".into()),
                },
            };
            let f = lower_arg(cx, &args[0], out);
            match to_stream_fn(cx, &inner_ty) {
                Some(ts) => Expr::call(call("map", vec![f]), "flatMap", vec![ts]),
                None => cx.unsupported(m.syntax(), "flat_map result type"),
            }
        }
        "flatten" => match item.strip_refs() {
            // `vec![Some(1), None]` infers `List<Optional<Object>>`; pin the element type.
            Ty::Option(inner) => {
                let raw = Expr::Cast("Stream".into(), Box::new(src.clone()));
                let src = Expr::Cast(
                    format!("Stream<Optional<{}>>", inner.boxed()),
                    Box::new(raw),
                );
                Expr::call(src, "flatMap", vec![Expr::raw("Optional::stream")])
            }
            // A `Result` yields its `Ok` value and drops the error, like Rust's `flatten`.
            Ty::Result(..) => {
                let r = cx.fresh("r");
                let ok = call("filter", vec![Expr::raw(format!("{r} -> {r}.is_ok()"))]);
                Expr::call(ok, "map", vec![Expr::raw(format!("{r} -> {r}.unwrap()"))])
            }
            _ => match to_stream_fn(cx, &item) {
                Some(ts) => call("flatMap", vec![ts]),
                None => cx.unsupported(m.syntax(), "flatten item type"),
            },
        },
        "enumerate" => {
            cx.hoist_in_lambda = true;
            cx.import("java.util.concurrent.atomic.AtomicInteger");
            let idx = cx.fresh("index");
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: "AtomicInteger".into(),
                    name: idx.clone(),
                    init: Some(Expr::New {
                        ty: "AtomicInteger".into(),
                        args: vec![],
                    }),
                },
            ));
            let x = cx.fresh("x");
            call(
                "map",
                vec![Expr::raw(format!(
                    "{x} -> Map.entry({idx}.getAndIncrement(), {x})"
                ))],
            )
        }
        "zip" => lower_zip(cx, &args[0], src, &item, line, out),
        "rev" => Expr::call(
            Expr::call(call("toList", vec![]), "reversed", vec![]),
            "stream",
            vec![],
        ),
        "skip" => call("skip", vec![lower_arg(cx, &args[0], out)]),
        "take" => call("limit", vec![lower_arg(cx, &args[0], out)]),
        "step_by" => {
            let k = lower_arg(cx, &args[0], out);
            cx.hoist_in_lambda = true;
            // A counter keeps it lazy: the source may be endless (`Fib.step_by(2).take(5)`).
            let k = if matches!(&k, Expr::Raw(r) if r.chars().all(|c| c.is_ascii_digit())) {
                k
            } else {
                Expr::name(super::std_map::push_local(
                    cx,
                    line,
                    "int".into(),
                    Some(k),
                    out,
                    "step",
                ))
            };
            let seen = super::std_map::push_local(
                cx,
                line,
                "int[]".into(),
                Some(Expr::raw("{0}")),
                out,
                "seen",
            );
            lambda_params!(cx; x);
            call(
                "filter",
                vec![Expr::raw(format!(
                    "{x} -> {seen}[0]++ % {} == 0",
                    render(&k)
                ))],
            )
        }
        // The state lives in a local (a one-element array for numbers/strings/tuples) that the
        // closure's `&mut` state parameter names; the first `None` ends the iteration.
        "scan" => {
            let ast::Expr::ClosureExpr(closure) = strip_parens(&args[1]) else {
                return cx.unsupported(m.syntax(), "scan without a closure");
            };
            let Some(ast::Pat::IdentPat(st)) = closure
                .param_list()
                .and_then(|pl| pl.params().next())
                .and_then(|p| p.pat())
            else {
                return cx.unsupported(m.syntax(), "scan state pattern");
            };
            let state_ty = cx.ty(&args[0]);
            let init = lower_arg(cx, &args[0], out);
            let cell = super::is_mut_ref_cell_ty(&state_ty);
            let (ty, init) = if cell {
                let elem = state_ty.java();
                let raw = elem.split('<').next().unwrap_or(&elem).to_string();
                (
                    format!("{elem}[]"),
                    Expr::raw(format!("new {raw}[]{{{}}}", render(&init))),
                )
            } else {
                (stmt::decl_type(&state_ty), init)
            };
            let state = super::std_map::push_local(cx, line, ty, Some(init), out, "state");
            if cell {
                cx.mark_cell(&st);
            }
            let Expr::Lambda { params, body } = lower_arg(cx, &args[1], out) else {
                return cx.unsupported(m.syntax(), "scan closure");
            };
            let bind = Stmt::new(
                line,
                StmtKind::Local {
                    ty: "var".into(),
                    name: params[0].clone(),
                    init: Some(Expr::name(state)),
                },
            );
            let mut stmts = vec![bind];
            let close_line = match body {
                crate::jir::LambdaBody::Expr(e) => {
                    stmts.push(Stmt::new(line, StmtKind::Return(Some(*e))));
                    line
                }
                crate::jir::LambdaBody::Block(b) => {
                    stmts.extend(b.stmts);
                    b.close_line
                }
            };
            let step = Expr::Lambda {
                params: params[1..].to_vec(),
                body: crate::jir::LambdaBody::Block(crate::jir::Block { stmts, close_line }),
            };
            let present = Expr::call(
                call("map", vec![step]),
                "takeWhile",
                vec![Expr::raw("Optional::isPresent")],
            );
            Expr::call(present, "map", vec![Expr::raw("Optional::get")])
        }
        // `(Vec, Vec)` is a `Map.Entry` of two lists.
        "partition" => {
            let f = lower_arg(cx, &args[0], out);
            lambda_params!(cx; p = "parts");
            let parts = format!(
                "Collectors.collectingAndThen(Collectors.partitioningBy({}), {p} -> Map.entry({p}.get(true), {p}.get(false)))",
                render(&f)
            );
            call("collect", vec![Expr::raw(parts)])
        }
        "unzip" => {
            lambda_params!(cx; e);
            let side = |get: &str| {
                format!(
                    "Collectors.mapping({e} -> {e}.{get}(), Collectors.toCollection(ArrayList::new))"
                )
            };
            let both = format!(
                "Collectors.teeing({}, {}, Map::entry)",
                side("getKey"),
                side("getValue")
            );
            call("collect", vec![Expr::raw(both)])
        }
        // Element-wise equality of two iterators.
        "eq" | "ne" => {
            let other_ty = cx.ty(&args[0]);
            let other = into_stream(lower_arg(cx, &args[0], out), &other_ty);
            let same = Expr::call(
                call("toList", vec![]),
                "equals",
                vec![Expr::call(other, "toList", vec![])],
            );
            if name == "eq" {
                same
            } else {
                Expr::Unary("!", Box::new(same))
            }
        }
        "chain" => {
            let other_ty = cx.ty(&args[0]);
            let other = lower_arg(cx, &args[0], out);
            Expr::call(
                Expr::raw("Stream"),
                "concat",
                vec![src, into_stream(other, &other_ty)],
            )
        }
        // Lexicographic order against another iterator.
        "cmp" | "partial_cmp" | "lt" | "le" | "gt" | "ge" => {
            let other_ty = cx.ty(&args[0]);
            let other = into_stream(lower_arg(cx, &args[0], out), &other_ty);
            super::fmt::file_helper(cx, LEX_CMP);
            let c = partial_cmp_fn(cx, &item);
            let r = Expr::static_call(
                "lex_cmp",
                vec![
                    call("toList", vec![]),
                    Expr::call(other, "toList", vec![]),
                    Expr::raw(c),
                ],
            );
            match name {
                "cmp" => r,
                "partial_cmp" => Expr::call(Expr::raw("Optional"), "ofNullable", vec![r]),
                _ => {
                    let sym = match name {
                        "lt" => "<",
                        "le" => "<=",
                        "gt" => ">",
                        _ => ">=",
                    };
                    let v = cx.fresh("order");
                    Expr::raw(format!(
                        "({} instanceof Integer {v} && {v} {sym} 0)",
                        render(&r)
                    ))
                }
            }
        }
        // The items again and again; none at all if there are none.
        "cycle" => {
            cx.hoist_in_lambda = true;
            let t = item.boxed();
            let items = super::std_map::push_local(
                cx,
                line,
                format!("List<{t}>"),
                Some(call("toList", vec![])),
                out,
                "items",
            );
            Expr::raw(format!(
                "({items}.isEmpty() ? Stream.<{t}>empty() : Stream.generate(() -> {items}).flatMap(List::stream))"
            ))
        }
        "size_hint" => match m.receiver().and_then(|r| size_hint(cx, &r, out)) {
            Some((lo, hi)) => {
                let hi = match hi {
                    Some(h) => format!("Optional.of({h})"),
                    None => "Optional.<Integer>empty()".into(),
                };
                expr::tuple_expr(cx, ret_ty, vec![Expr::raw(lo), Expr::raw(hi)])
            }
            None => cx.unsupported(m.syntax(), "size_hint() of this iterator"),
        },
        "is_sorted" | "is_sorted_by" | "is_sorted_by_key" => {
            super::fmt::file_helper(cx, IS_SORTED);
            let (items, test) = match name {
                "is_sorted" => (call("toList", vec![]), sorted_le(cx, &item)),
                "is_sorted_by" => (call("toList", vec![]), lower_arg(cx, &args[0], out)),
                _ => {
                    let Some(key) = closure_body_ty(cx, &args[0]) else {
                        return cx.unsupported(m.syntax(), "is_sorted_by_key without a closure");
                    };
                    let le = sorted_le(cx, &key);
                    let f = lower_arg(cx, &args[0], out);
                    let keys = Expr::call(
                        call(&format!("<{}>map", key.boxed()), vec![f]),
                        "toList",
                        vec![],
                    );
                    (keys, le)
                }
            };
            Expr::static_call("is_sorted", vec![items, test])
        }
        "try_fold" => {
            let init = lower_arg(cx, &args[0], out);
            let f = lower_arg(cx, &args[1], out);
            let (helper, java) = match ret_ty.strip_refs() {
                Ty::Option(_) => (TRY_FOLD_OPT, "try_fold_some"),
                Ty::Result(..) => {
                    cx.needs_result = true;
                    (TRY_FOLD_RES, "try_fold_ok")
                }
                _ => return cx.unsupported(m.syntax(), "try_fold() returning this type"),
            };
            super::fmt::file_helper(cx, helper);
            Expr::static_call(java, vec![src.clone(), init, f])
        }
        "try_for_each" => {
            if !matches!(ret_ty.strip_refs(), Ty::Result(..)) {
                return cx.unsupported(m.syntax(), "try_for_each() returning this type");
            }
            cx.needs_result = true;
            super::fmt::file_helper(cx, TRY_FOR_EACH);
            let f = lower_arg(cx, &args[0], out);
            Expr::static_call("try_for_each", vec![src.clone(), f])
        }
        // From the back: the forward method on the reversed items.
        "nth_back" | "rfind" | "rfold" | "try_rfold" => {
            let rev = Expr::call(
                Expr::call(call("toList", vec![]), "reversed", vec![]),
                "stream",
                vec![],
            );
            let fwd = match name {
                "nth_back" => "nth",
                "rfind" => "find",
                "rfold" => "fold",
                _ => "try_fold",
            };
            lower_adaptor_core(cx, m, fwd, rev, item, ret_ty, line, out)
        }
        "copied" | "cloned" => {
            let copied = cx
                .sema
                .type_of_expr(&ast::Expr::MethodCallExpr(m.clone()))
                .and_then(|t| t.original.iterator_item(cx.db));
            match copied {
                Some(t) if super::copies::fresh(cx, &t) => {
                    super::copies::map_each(cx, src, &t, true)
                }
                _ => src,
            }
        }
        "into_iter" | "iter" | "by_ref" | "peekable" | "fuse" => src,
        "count" | "len" => Expr::Cast("int".into(), Box::new(call("count", vec![]))),
        // `c.to_uppercase().to_string()`: the Display text of a char iterator.
        "to_string" if matches!(item.strip_refs(), Ty::Char | Ty::Int(Int::U8)) => {
            char_iter_text(cx, src, &item)
        }
        "sum" | "product" => lower_sum_product(cx, m.syntax(), name == "product", src, ret_ty),
        "min" | "max" => {
            if item.is_primitive() || item.is_str() || name == "min" {
                let cmp = super::std_map::coll::ord_comparator(cx, &item)
                    .unwrap_or_else(|| super::std_map::coll::natural_order(cx, &item));
                call(name, vec![Expr::raw(cmp)])
            } else {
                // Rust's max returns the last of equal maxima; Java's returns the first.
                let (a, b) = (cx.fresh("a"), cx.fresh("b"));
                let cmp = super::std_map::coll::compare_call(cx, &item, &b, &a);
                call(
                    "reduce",
                    vec![Expr::raw(format!("({a}, {b}) -> {cmp} >= 0 ? {b} : {a}"))],
                )
            }
        }
        "min_by_key" | "max_by_key" if expr::changes_state(cx, &args[0]) => {
            let keyed = keyed_entries(cx, &args[0], &item, out);
            let key = match cx.ty(&args[0]) {
                Ty::Fn { ret, .. } => *ret,
                _ => Ty::Other("?".into()),
            };
            lambda_params!(cx; a, b);
            let (x, y) = (format!("{a}.getValue()"), format!("{b}.getValue()"));
            // The first of equal minima, the last of equal maxima.
            let pick = if name == "min_by_key" {
                let cmp = super::std_map::coll::compare_call(cx, &key, &x, &y);
                format!("({a}, {b}) -> {cmp} <= 0 ? {a} : {b}")
            } else {
                let cmp = super::std_map::coll::compare_call(cx, &key, &y, &x);
                format!("({a}, {b}) -> {cmp} >= 0 ? {b} : {a}")
            };
            let best = Expr::call(call("map", vec![keyed]), "reduce", vec![Expr::raw(pick)]);
            Expr::call(best, "map", vec![Expr::raw("Map.Entry::getKey")])
        }
        "min_by_key" | "max_by_key" => {
            let f = typed_lambda(cx, &args[0], &item, out);
            let order = match strip_parens(&args[0]) {
                ast::Expr::ClosureExpr(c) => c.body().and_then(|b| {
                    let t = cx.ty(&b);
                    super::std_map::coll::key_comparator(cx, &b, &t)
                }),
                _ => None,
            };
            let cmp = match order {
                Some(o) => format!("Comparator.comparing({}, {o})", render(&f)),
                None => format!("Comparator.comparing({})", render(&f)),
            };
            // Simple mode takes Java's `max`, which keeps the first of equal maxima, not the last.
            if name == "min_by_key" || crate::mode::simple() {
                call(
                    if name == "min_by_key" { "min" } else { "max" },
                    vec![Expr::raw(cmp)],
                )
            } else {
                let (a, b) = (cx.fresh("a"), cx.fresh("b"));
                call(
                    "reduce",
                    vec![Expr::raw(format!(
                        "({a}, {b}) -> ({cmp}).compare({b}, {a}) >= 0 ? {b} : {a}"
                    ))],
                )
            }
        }
        "min_by" | "max_by" => {
            let f = lower_arg(cx, &args[0], out);
            if name == "min_by" || crate::mode::simple() {
                call(if name == "min_by" { "min" } else { "max" }, vec![f])
            } else {
                let cmp = render(&Expr::Cast(
                    format!("Comparator<{}>", item.boxed()),
                    Box::new(f),
                ));
                let (a, b) = (cx.fresh("a"), cx.fresh("b"));
                call(
                    "reduce",
                    vec![Expr::raw(format!(
                        "({a}, {b}) -> ({cmp}).compare({b}, {a}) >= 0 ? {b} : {a}"
                    ))],
                )
            }
        }
        "fold" => {
            let init_ty = cx.ty(&args[0]);
            let init = match expr::lower_expr(cx, &args[0], out) {
                // `fold(HashMap::new(), ..)`: `reduce` gives the diamond no target type.
                Expr::New { ty, args } if ty.ends_with("<>") && init_ty.is_nameable() => {
                    let java = init_ty.java();
                    let targs = java.find('<').map(|i| &java[i..]).unwrap_or("<>");
                    Expr::New {
                        ty: format!("{}{targs}", ty.trim_end_matches("<>")),
                        args,
                    }
                }
                e => e,
            };
            let f = lower_arg(cx, &args[1], out);
            let (a, b) = (cx.fresh("a"), cx.fresh("b"));
            // The combiner is never called on a sequential stream.
            call(
                "reduce",
                vec![init, f, Expr::raw(format!("({a}, {b}) -> {a}"))],
            )
        }
        "find" => Expr::call(
            call("filter", vec![lower_arg(cx, &args[0], out)]),
            "findFirst",
            vec![],
        ),
        "find_map" => {
            let f = lower_arg(cx, &args[0], out);
            // Several `return`s in the lambda leave javac nothing to infer the result from.
            let map = match &f {
                Expr::Lambda {
                    body: LambdaBody::Block(_),
                    ..
                } if ret_ty.is_nameable() => format!("<{}>map", ret_ty.boxed()),
                _ => "map".into(),
            };
            let mapped = Expr::call(
                call(&map, vec![f]),
                "flatMap",
                vec![Expr::raw("Optional::stream")],
            );
            Expr::call(mapped, "findFirst", vec![])
        }
        "position" | "rposition" => {
            let f = lower_arg(cx, &args[0], out);
            let find = if name == "position" {
                "indexOf"
            } else {
                "lastIndexOf"
            };
            let idx = Expr::call(
                Expr::call(call("map", vec![f]), "toList", vec![]),
                find,
                vec![Expr::raw("true")],
            );
            let i = cx.fresh("i");
            Expr::call(
                Expr::call(Expr::raw("Optional"), "of", vec![idx]),
                "filter",
                vec![Expr::raw(format!("{i} -> {i} >= 0"))],
            )
        }
        "last" => {
            let (a, b) = (cx.fresh("a"), cx.fresh("b"));
            call("reduce", vec![Expr::raw(format!("({a}, {b}) -> {b}"))])
        }
        // Both return the fold of all items, empty for no items.
        "reduce" => call("reduce", vec![lower_arg(cx, &args[0], out)]),
        "nth" => Expr::call(
            call("skip", vec![lower_arg(cx, &args[0], out)]),
            "findFirst",
            vec![],
        ),
        // `next()` on a temporary iterator: its first element.
        "next" => call("findFirst", vec![]),
        "collect" => lower_collect(cx, m, src, &item, ret_ty, line, out),
        // The user's own `From<Range<i32>>`.
        "into" if matches!(ret_ty.strip_refs(), Ty::Adt { .. }) => {
            super::std_map::into_value(cx, m.syntax(), src, &cx.ty(&m.receiver().unwrap()), ret_ty)
        }
        _ => cx.unsupported(m.syntax(), &format!("iterator method `{name}`")),
    }
}

fn is_into(f: &ast::Expr) -> bool {
    match f {
        ast::Expr::PathExpr(p) => p.syntax().text().to_string().ends_with("::into"),
        ast::Expr::ClosureExpr(c) => matches!(
            c.body(),
            Some(ast::Expr::MethodCallExpr(m)) if method_name(&m) == "into"
        ),
        _ => false,
    }
}

pub(super) fn lower_sum_product(
    cx: &mut Cx,
    node: &ra_ap_syntax::SyntaxNode,
    product: bool,
    src: Expr,
    ret_ty: &Ty,
) -> Expr {
    let call = |name: &str, args: Vec<Expr>| Expr::call(src.clone(), name, args);
    match ret_ty.strip_refs() {
        Ty::Int(i) if !product => {
            let to = if i.is_long() { "mapToLong" } else { "mapToInt" };
            let x = cx.fresh("x");
            Expr::call(
                call(to, vec![Expr::raw(format!("{x} -> {x}"))]),
                "sum",
                vec![],
            )
        }
        Ty::Int(i) => {
            let (to, one) = if i.is_long() {
                ("mapToLong", "1L")
            } else {
                ("mapToInt", "1")
            };
            let (x, a, b) = (cx.fresh("x"), cx.fresh("a"), cx.fresh("b"));
            Expr::call(
                call(to, vec![Expr::raw(format!("{x} -> {x}"))]),
                "reduce",
                vec![
                    Expr::raw(one),
                    Expr::raw(format!("({a}, {b}) -> {a} * {b}")),
                ],
            )
        }
        // Plain left fold: DoubleStream.sum() uses compensated summation and can differ.
        Ty::F64 if !product => call("reduce", vec![Expr::raw("0.0"), Expr::raw("Double::sum")]),
        Ty::F32 if !product => call("reduce", vec![Expr::raw("0.0f"), Expr::raw("Float::sum")]),
        t @ (Ty::F64 | Ty::F32) => {
            let one = if *t == Ty::F32 { "1.0f" } else { "1.0" };
            let (a, b) = (cx.fresh("a"), cx.fresh("b"));
            call(
                "reduce",
                vec![
                    Expr::raw(one),
                    Expr::raw(format!("({a}, {b}) -> {a} * {b}")),
                ],
            )
        }
        Ty::Big(i) => {
            let (unit, op) = if product {
                ("ONE", ast::ArithOp::Mul)
            } else {
                ("ZERO", ast::ArithOp::Add)
            };
            let f = if crate::mode::simple() {
                Expr::raw(if product {
                    "BigInteger::multiply"
                } else {
                    "BigInteger::add"
                })
            } else {
                lambda_params!(cx; a, b);
                let v =
                    super::std_map::big::arith(cx, op, *i, Expr::name(&a), Expr::name(&b), ret_ty);
                Expr::Lambda {
                    params: vec![a, b],
                    body: LambdaBody::Expr(Box::new(v)),
                }
            };
            call("reduce", vec![Expr::raw(format!("BigInteger.{unit}")), f])
        }
        // `Result<i64, E>` items: the first `Err` wins, like Rust's short-circuiting sum.
        Ty::Result(inner, _)
            if matches!(inner.java().as_str(), "int" | "long" | "double" | "float")
                && !crate::mode::throws() =>
        {
            let java = inner.java();
            let unit = match (java.as_str(), product) {
                ("long", false) => "0L",
                ("long", true) => "1L",
                ("double", false) => "0.0",
                ("double", true) => "1.0",
                ("float", false) => "0.0f",
                ("float", true) => "1.0f",
                (_, false) => "0",
                (_, true) => "1",
            };
            let op = if product { "*" } else { "+" };
            cx.needs_result = true;
            lambda_params!(cx; a, b);
            call(
                "reduce",
                vec![
                    Expr::raw(format!("new Ok<>({unit})")),
                    Expr::raw(format!(
                        "({a}, {b}) -> {a}.is_err() ? {a} : {b}.is_err() ? {b} : new Ok<>({a}.unwrap() {op} {b}.unwrap())"
                    )),
                ],
            )
        }
        // `Option<i32>` items: any `None` makes the whole result empty.
        Ty::Option(inner)
            if matches!(inner.java().as_str(), "int" | "long" | "double" | "float") =>
        {
            let java = inner.java();
            let unit = match (java.as_str(), product) {
                ("long", false) => "0L",
                ("long", true) => "1L",
                ("double", false) => "0.0",
                ("double", true) => "1.0",
                ("float", false) => "0.0f",
                ("float", true) => "1.0f",
                (_, false) => "0",
                (_, true) => "1",
            };
            let op = if product { "*" } else { "+" };
            lambda_params!(cx; a, b, x, y);
            call(
                "reduce",
                vec![
                    Expr::raw(format!("Optional.of({unit})")),
                    Expr::raw(format!(
                        "({a}, {b}) -> {a}.flatMap({x} -> {b}.map({y} -> {x} {op} {y}))"
                    )),
                ],
            )
        }
        // A crate type implements `Sum`/`Product` itself: its static `sum(Stream)` / `product(Stream)`.
        Ty::Adt { java, .. } => Expr::call(
            Expr::raw(java.clone()),
            if product { "product" } else { "sum" },
            vec![src.clone()],
        ),
        _ => cx.unsupported(node, "sum/product of this type"),
    }
}

// Function turning a value of `ty` into a Stream, for flatMap.
fn to_stream_fn(cx: &mut Cx, ty: &Ty) -> Option<Expr> {
    Some(match ty.strip_refs() {
        Ty::Vec(_) | Ty::Set { .. } | Ty::Deque(_) => Expr::raw("Collection::stream"),
        Ty::Option(_) => Expr::raw("Optional::stream"),
        // A Result iterates its Ok value.
        Ty::Result(..) => {
            lambda_params!(cx; r);
            Expr::raw(format!("{r} -> {r}.ok().stream()"))
        }
        Ty::Iter(_) => {
            let s = cx.fresh("s");
            Expr::raw(format!("{s} -> {s}"))
        }
        Ty::Range { inclusive, t } => {
            lambda_params!(cx; r);
            let bound = |b: &str| Expr::raw(format!("{r}.{b}()"));
            let items = range_stream(cx, t, bound("start"), bound("end"), *inclusive);
            Expr::raw(format!("{r} -> {}", render(&items)))
        }
        _ => return None,
    })
}

pub(crate) fn into_stream(v: Expr, ty: &Ty) -> Expr {
    match ty.strip_refs() {
        Ty::Iter(_) => v,
        Ty::Map { .. } => Expr::call(Expr::call(v, "entrySet", vec![]), "stream", vec![]),
        _ => Expr::call(v, "stream", vec![]),
    }
}

// Closure argument with explicit parameter types, for contexts where javac can't infer them
// (e.g. `Comparator.comparing`).
// `x -> Map.entry(x, key)`: a key that changes something must run once per item, like Rust's.
fn keyed_entries(cx: &mut Cx, key: &ast::Expr, item: &Ty, out: &mut Vec<Stmt>) -> Expr {
    match lower_arg(cx, key, out) {
        Expr::Lambda {
            params,
            body: LambdaBody::Expr(e),
        } if params.len() == 1 => {
            let entry = Expr::static_call("Map.entry", vec![Expr::name(&params[0]), *e]);
            Expr::Lambda {
                params,
                body: LambdaBody::Expr(Box::new(entry)),
            }
        }
        f => {
            let ret = match cx.ty(key) {
                Ty::Fn { ret, .. } => ret.boxed(),
                _ => "Object".into(),
            };
            lambda_params!(cx; x);
            let f = Expr::Cast(format!("Function<{}, {ret}>", item.boxed()), Box::new(f));
            Expr::raw(format!(
                "{x} -> Map.entry({x}, ({}).apply({x}))",
                render(&f)
            ))
        }
    }
}

fn typed_lambda(cx: &mut Cx, a: &ast::Expr, param: &Ty, out: &mut Vec<Stmt>) -> Expr {
    match lower_arg(cx, a, out) {
        Expr::Lambda { params, body } if params.len() == 1 => Expr::Lambda {
            params: vec![format!("{} {}", param.boxed(), params[0])],
            body,
        },
        other => other,
    }
}

fn lower_zip(
    cx: &mut Cx,
    other_ast: &ast::Expr,
    src: Expr,
    item: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    use ast::RangeItem;
    let other_ty = cx.ty(other_ast);
    // `.zip(a..)`: pair each element with a counter.
    if let ast::Expr::RangeExpr(r) = strip_parens(other_ast)
        && r.end().is_none()
    {
        cx.hoist_in_lambda = true;
        let start = r
            .start()
            .map(|s| expr::lower_expr(cx, &s, out))
            .unwrap_or(Expr::raw("0"));
        cx.import("java.util.concurrent.atomic.AtomicInteger");
        let idx = cx.fresh("index");
        out.push(Stmt::new(
            line,
            StmtKind::Local {
                ty: "AtomicInteger".into(),
                name: idx.clone(),
                init: Some(Expr::New {
                    ty: "AtomicInteger".into(),
                    args: vec![start],
                }),
            },
        ));
        let x = cx.fresh("x");
        return Expr::call(
            src,
            "map",
            vec![Expr::raw(format!(
                "{x} -> Map.entry({x}, {idx}.getAndIncrement())"
            ))],
        );
    }
    cx.hoist_in_lambda = true;
    let other = lower_arg(cx, other_ast, out);
    let other_stream = into_stream(other, &other_ty);
    let other_item = match other_ty.strip_refs() {
        Ty::Iter(t) | Ty::Vec(t) => (**t).clone(),
        // A user type implementing `Iterator`.
        t if let Some(item) = traits::iter_item(cx, t) => item,
        _ => Ty::Other("?".into()),
    };
    // Pulled in step through iterators, so an endless side (`fib().zip(..)`) stays lazy.
    let (a, b) = (cx.fresh("zip_a"), cx.fresh("zip_b"));
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: format!("Iterator<{}>", item.boxed()),
            name: a.clone(),
            init: Some(Expr::call(src, "iterator", vec![])),
        },
    ));
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: format!("Iterator<{}>", other_item.boxed()),
            name: b.clone(),
            init: Some(Expr::call(other_stream, "iterator", vec![])),
        },
    ));
    let i = cx.fresh("i");
    Expr::raw(format!(
        "Stream.iterate(0, {i} -> {a}.hasNext() && {b}.hasNext(), {i} -> {i}).map({i} -> Map.entry({a}.next(), {b}.next()))"
    ))
}

fn lower_collect(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    src: Expr,
    item: &Ty,
    target: &Ty,
    line: u32,
    out: &mut Vec<Stmt>,
) -> Expr {
    let collect = |c: String| Expr::call(src.clone(), "collect", vec![Expr::raw(c)]);
    match target.strip_refs() {
        Ty::Vec(_) => {
            if collected_read_only(cx, m) {
                Expr::call(src, "toList", vec![])
            } else {
                collect("Collectors.toCollection(ArrayList::new)".into())
            }
        }
        Ty::Str => match item.strip_refs() {
            Ty::Char => Expr::call(
                Expr::call(src, "map", vec![Expr::raw("String::valueOf")]),
                "collect",
                vec![Expr::raw("Collectors.joining()")],
            ),
            _ => collect("Collectors.joining()".into()),
        },
        Ty::Map { ordered, k, .. } => {
            let (a, b) = (cx.fresh("a"), cx.fresh("b"));
            let new = match ordered
                .then(|| super::std_map::coll::ord_comparator(cx, k))
                .flatten()
            {
                Some(cmp) => format!("() -> new TreeMap<>({cmp})"),
                None if *ordered => "TreeMap::new".into(),
                None => "HashMap::new".into(),
            };
            collect(format!(
                "Collectors.toMap(Map.Entry::getKey, Map.Entry::getValue, ({a}, {b}) -> {b}, {new})"
            ))
        }
        Ty::Set { ordered, t } => {
            let new = match ordered
                .then(|| super::std_map::coll::ord_comparator(cx, t))
                .flatten()
            {
                Some(cmp) => format!("() -> new TreeSet<>({cmp})"),
                None if *ordered => "TreeSet::new".into(),
                None => "HashSet::new".into(),
            };
            collect(format!("Collectors.toCollection({new})"))
        }
        Ty::Deque(_) => collect("Collectors.toCollection(ArrayDeque::new)".into()),
        Ty::Heap(t) => {
            // `Reverse` is erased from the type: its place shows in the let type or the mapped value.
            let let_elem = m
                .syntax()
                .ancestors()
                .find_map(ast::LetStmt::cast)
                .and_then(|l| l.ty())
                .and_then(|ty| super::std_map::coll::generic_arg(&ty, "BinaryHeap"));
            let mapped = match m.receiver().map(|r| strip_parens(&r)) {
                Some(ast::Expr::MethodCallExpr(r)) if method_name(&r) == "map" => {
                    match arg_exprs(&r).first().map(strip_parens) {
                        Some(ast::Expr::ClosureExpr(c)) => c.body(),
                        _ => None,
                    }
                }
                _ => None,
            };
            let order = if let Some(e) = let_elem {
                super::std_map::coll::type_comparator(cx, &e, t)
            } else if let Some(body) = mapped {
                super::std_map::coll::key_comparator(cx, &body, t)
            } else if m.syntax().text().to_string().contains("Reverse") {
                Some(super::std_map::coll::reversed_comparator(
                    super::std_map::coll::ord_comparator(cx, t),
                ))
            } else {
                super::std_map::coll::ord_comparator(cx, t)
            };
            let cmp = super::std_map::coll::reversed_comparator(order);
            // Explicit element type: `reverseOrder()` gives the diamond nothing to infer from.
            collect(format!(
                "Collectors.toCollection(() -> new PriorityQueue<{}>({cmp}))",
                t.boxed()
            ))
        }
        Ty::Result(ok, err) if let Some(c) = Filled::of(cx, ok) => {
            cx.hoist_in_lambda = true;
            cx.needs_result = true;
            let (tb, eb) = (c.item.clone(), err.boxed());
            let (list, res, it) = (cx.fresh("items"), cx.fresh("collected"), cx.fresh("r"));
            let e = cx.fresh("e");
            let (made, add) = (
                c.declared(&list),
                c.add(cx, &list, &format!("{it}.unwrap()")),
            );
            let whole = if c.new.is_empty() { "null" } else { &list };
            out.push(Stmt::new(line, StmtKind::Raw(format!(
                "{made}Result<{}, {eb}> {res} = new Ok<>({whole}); \
                 for (Result<{tb}, {eb}> {it} : (Iterable<Result<{tb}, {eb}>>) {}::iterator) {{ \
                 if ({it} instanceof Err<{tb}, {eb}>(var {e})) {{ {res} = new Err<>({e}); break; }}{add} }}",
                c.ty,
                render(&src)
            ))));
            Expr::name(res)
        }
        // `Result<String, E>` from `Result<char | String, E>` items: append until the first Err.
        Ty::Result(ok, err) if ok.is_str() => {
            cx.hoist_in_lambda = true;
            cx.needs_result = true;
            let Ty::Result(piece, _) = item.strip_refs() else {
                return cx.unsupported(
                    m.syntax(),
                    "collect into Result<String> from non-Result items",
                );
            };
            let (tb, eb) = (piece.boxed(), err.boxed());
            let (text, res, it) = (cx.fresh("text"), cx.fresh("collected"), cx.fresh("r"));
            let e = cx.fresh("e");
            out.push(Stmt::new(line, StmtKind::Raw(format!(
                "StringBuilder {text} = new StringBuilder(); Result<String, {eb}> {res} = null; \
                 for (Result<{tb}, {eb}> {it} : (Iterable<Result<{tb}, {eb}>>) {}::iterator) {{ \
                 if ({it} instanceof Err<{tb}, {eb}>(var {e})) {{ {res} = new Err<>({e}); break; }} {text}.append({it}.unwrap()); }} \
                 if ({res} == null) {res} = new Ok<>({text}.toString());",
                render(&src)
            ))));
            Expr::name(res)
        }
        Ty::Option(inner)
            if !inner.is_unit()
                && let Some(c) = Filled::of(cx, inner) =>
        {
            cx.hoist_in_lambda = true;
            let tb = c.item.clone();
            let (list, res, it) = (cx.fresh("items"), cx.fresh("collected"), cx.fresh("o"));
            let (made, add) = (c.declared(&list), c.add(cx, &list, &format!("{it}.get()")));
            out.push(Stmt::new(
                line,
                StmtKind::Raw(format!(
                    "{made}Optional<{}> {res} = Optional.of({list}); \
                 for (Optional<{tb}> {it} : (Iterable<Optional<{tb}>>) {}::iterator) {{ \
                 if ({it}.isEmpty()) {{ {res} = Optional.empty(); break; }}{add} }}",
                    c.ty,
                    render(&src)
                )),
            ));
            Expr::name(res)
        }
        // A crate type's own `FromIterator`: its static `from_iter(Stream)`.
        Ty::Adt { java, .. } if !super::std_map::sync::is_runtime_class(java) => {
            Expr::static_call(format!("{java}.from_iter"), vec![src])
        }
        _ => cx.unsupported(m.syntax(), &format!("collect into `{}`", target.describe())),
    }
}

// The collection inside a `Result<C, E>` or `Option<C>`, filled item by item until the first failure.
struct Filled {
    ty: String,
    // How an empty one is made; `""` for `()`, which holds nothing.
    new: String,
    item: String,
    map: bool,
}

impl Filled {
    fn of(cx: &mut Cx, ty: &Ty) -> Option<Filled> {
        use super::std_map::coll::ord_comparator;
        let sorted = |cx: &mut Cx, class: &str, t: &Ty| match ord_comparator(cx, t) {
            Some(cmp) => format!("new {class}<>({cmp})"),
            None => format!("new {class}<>()"),
        };
        let ty = ty.strip_refs();
        let (new, item, map) = match ty {
            Ty::Vec(t) => ("new ArrayList<>()".into(), t.boxed(), false),
            Ty::Deque(t) => ("new ArrayDeque<>()".into(), t.boxed(), false),
            Ty::Set { ordered: false, t } => ("new HashSet<>()".into(), t.boxed(), false),
            Ty::Set { t, .. } => (sorted(cx, "TreeSet", t), t.boxed(), false),
            Ty::Map { ordered, k, v } => {
                let new = match ordered {
                    true => sorted(cx, "TreeMap", k),
                    false => "new HashMap<>()".into(),
                };
                let item = format!("Map.Entry<{}, {}>", k.boxed(), v.boxed());
                (new, item, true)
            }
            Ty::Unit => (String::new(), ty.boxed(), false),
            _ => return None,
        };
        let ty = if ty.is_unit() { ty.boxed() } else { ty.java() };
        Some(Filled { ty, new, item, map })
    }

    fn declared(&self, name: &str) -> String {
        match self.new.as_str() {
            "" => String::new(),
            new => format!("{} {name} = {new}; ", self.ty),
        }
    }

    fn add(&self, cx: &mut Cx, name: &str, item: &str) -> String {
        if self.new.is_empty() {
            return String::new();
        }
        if !self.map {
            return format!(" {name}.add({item});");
        }
        let kv = cx.fresh("entry");
        format!(
            " {} {kv} = {item}; {name}.put({kv}.getKey(), {kv}.getValue());",
            self.item
        )
    }
}

// A collect result that is never mutated can be the unmodifiable `toList()`.
fn collected_read_only(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    let Some(parent) = m.syntax().parent() else {
        return false;
    };
    if let Some(l) = ast::LetStmt::cast(parent.clone()) {
        return matches!(l.pat(), Some(ast::Pat::IdentPat(ip)) if cx.binding_read_only(&ip));
    }
    // A `{:?}` argument is only streamed by the format helper.
    if ast::FormatArgsArg::can_cast(parent.kind()) {
        return true;
    }
    // A temporary receiver is only read by methods that cannot mutate it.
    ast::MethodCallExpr::cast(parent).is_some_and(|p| {
        p.receiver().is_some_and(|r| r.syntax() == m.syntax())
            && matches!(
                method_name(&p).as_str(),
                "join"
                    | "concat"
                    | "len"
                    | "is_empty"
                    | "iter"
                    | "into_iter"
                    | "first"
                    | "last"
                    | "get"
                    | "contains"
            )
    })
}

// `self.chars`: an iterator stored in a struct field, which is a `ListIterator` (see items).
fn is_iter_field(cx: &Cx, e: &ast::Expr) -> bool {
    matches!(strip_parens(e), ast::Expr::FieldExpr(_))
        && matches!(cx.ty(e).strip_refs(), Ty::Iter(_))
}

// The item type of a `&mut impl Iterator<Item = T>` parameter, which Java takes as a
// `ListIterator<T>` so the caller sees what the callee pulled.
pub fn mut_iter_param(ty: &Ty) -> Option<&Ty> {
    match ty {
        Ty::Ref {
            mutable: true,
            inner,
        } => match inner.strip_refs() {
            Ty::Iter(t) => Some(t),
            _ => None,
        },
        _ => None,
    }
}

fn is_mut_iter_param(cx: &Cx, e: &ast::Expr) -> bool {
    cx.local_of_path(e).is_some_and(|l| {
        l.is_param(cx.db)
            && !cx.pulled_iters.contains_key(&l)
            && mut_iter_param(&cx.ty(e)).is_some()
    })
}

// `f(&mut s.split_whitespace())`: a stream handed to a `&mut` iterator parameter.
pub fn needs_list_iterator_arg(cx: &Cx, r: &ast::RefExpr, inner: &ast::Expr) -> bool {
    r.mut_token().is_some()
        && r.syntax()
            .parent()
            .is_some_and(|p| ast::ArgList::can_cast(p.kind()))
        && matches!(cx.ty(inner), Ty::Iter(_))
        && !cx
            .local_of_path(inner)
            .is_some_and(|l| cx.pulled_iters.contains_key(&l))
        && !is_iter_field(cx, inner)
}

// `it.next().unwrap()` on a pulled iterator: `ListIterator.next()` already throws when empty.
pub fn is_unwrapped_next(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    method_name(m) == "next"
        && m.receiver().is_some_and(|r| {
            cx.local_of_path(&r)
                .is_some_and(|l| cx.pulled_iters.contains_key(&l))
                || is_iter_field(cx, &r)
                || is_mut_iter_param(cx, &r)
        })
        && m.syntax()
            .parent()
            .and_then(ast::MethodCallExpr::cast)
            .is_some_and(|p| {
                matches!(method_name(&p).as_str(), "unwrap" | "expect")
                    && p.receiver().is_some_and(|r| r.syntax() == m.syntax())
            })
}

// Methods on an iterator materialized as `ListIterator` (`items` is the backing list).
// `it.by_ref()` / `&mut it` where `it` is a ListIterator also pulled with next().
fn borrowed_pulled(cx: &Cx, e: &ast::Expr) -> Option<ast::Expr> {
    let inner = match strip_parens(e) {
        ast::Expr::MethodCallExpr(b) if method_name(&b) == "by_ref" => b.receiver()?,
        ast::Expr::RefExpr(r) if r.mut_token().is_some() => r.expr()?,
        _ => return None,
    };
    let pulled = cx
        .local_of_path(&inner)
        .is_some_and(|l| cx.pulled_iters.contains_key(&l))
        || is_iter_field(cx, &inner)
        || is_mut_iter_param(cx, &inner);
    pulled.then_some(inner)
}

// What `it` hasn't given yet, pulled only as far as the stream needs.
fn rest_stream(it: &str) -> Expr {
    Expr::raw(format!(
        "StreamSupport.stream(Spliterators.spliteratorUnknownSize({it}, Spliterator.ORDERED), false)"
    ))
}

fn outer_kind(m: &ast::MethodCallExpr) -> ra_ap_syntax::SyntaxKind {
    let outer = m.syntax().parent();
    outer.map_or(ra_ap_syntax::SyntaxKind::SOURCE_FILE, |p| p.kind())
}

// A pulled iterator moved into a `Stream` parameter: the items still to come.
pub fn rest_of_pulled(cx: &mut Cx, e: &ast::Expr) -> Option<Expr> {
    let local = cx.local_of_path(&strip_parens(e))?;
    let items = cx.pulled_iters.get(&local).cloned()?;
    let it = render(&expr::lower_expr(cx, e, &mut Vec::new()));
    if items.is_empty() {
        return Some(rest_stream(&it));
    }
    Some(Expr::raw(format!(
        "{items}.subList({it}.nextIndex(), {items}.size()).stream()"
    )))
}

// `it.by_ref().take(n)`: pull up to `n` items now, so `it` keeps the rest.
fn take_from_pulled(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    inner: &ast::Expr,
    out: &mut Vec<Stmt>,
) -> Expr {
    let line = cx.line(m.syntax());
    let t = item_of(&cx.ty(inner)).boxed();
    let it = render(&expr::lower_expr(cx, inner, out));
    let Some(n) = arg_exprs(m).into_iter().next() else {
        return cx.unsupported(m.syntax(), "`take` without a count");
    };
    let n = lower_arg(cx, &n, out);
    let n = render(&ensure_simple(cx, n, &Ty::Int(Int::Usize), line, out));
    let taken = cx.fresh("taken");
    let k = cx.fresh("k");
    out.push(Stmt::new(
        line,
        StmtKind::Raw(format!(
            "List<{t}> {taken} = new ArrayList<>(); for (int {k} = 0; {k} < {n} && {it}.hasNext(); {k}++) {taken}.add({it}.next());"
        )),
    ));
    Expr::call(Expr::name(taken), "stream", vec![])
}

fn lower_pulled(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    name: &str,
    recv_ast: &ast::Expr,
    items: Option<&str>,
    recv_ty: &Ty,
    out: &mut Vec<Stmt>,
) -> Expr {
    let it = render(&expr::lower_expr(cx, recv_ast, out));
    let item = item_of(recv_ty);
    // Explicit type arguments: the `?:` has no target type at a call's receiver.
    let t = item.boxed();
    let args = arg_exprs(m);
    // `it.next();` only skips an item: a guarded call, not a discarded Optional.
    if name == "next"
        && m.syntax()
            .parent()
            .is_some_and(|p| ast::ExprStmt::can_cast(p.kind()))
    {
        let line = cx.line(m.syntax());
        out.push(Stmt::new(
            line,
            StmtKind::Raw(format!("if ({it}.hasNext()) {it}.next();")),
        ));
        return Expr::raw("");
    }
    // A field's ListIterator has no backing list in scope: step forward and back to peek.
    let endless = items == Some("");
    let Some(items) = items.filter(|_| !endless) else {
        return match name {
            "peek" | "next_if" | "next_if_eq" | "as_str" if endless => {
                cx.unsupported(m.syntax(), &format!("`{name}` on an endless iterator"))
            }
            "next" if is_unwrapped_next(cx, m) => Expr::call(Expr::raw(it), "next", vec![]),
            "next" => Expr::raw(format!(
                "({it}.hasNext() ? Optional.<{t}>of({it}.next()) : Optional.<{t}>empty())"
            )),
            "peek" => {
                lambda_params!(cx; x);
                Expr::raw(format!(
                    "({it}.hasNext() ? Optional.<{t}>of({it}.next()).map({x} -> {it}.previous()) : Optional.<{t}>empty())"
                ))
            }
            // Peek, test, then really step over it.
            "next_if" | "next_if_eq" => {
                lambda_params!(cx; x, y);
                let arg = lower_arg(cx, &args[0], out);
                let test = match name {
                    "next_if" => arg,
                    _ => Expr::raw(format!("{x} -> {x}.equals({})", render(&arg))),
                };
                Expr::raw(format!(
                    "({it}.hasNext() ? Optional.<{t}>of({it}.next()).map({x} -> {it}.previous()) : Optional.<{t}>empty()).filter({}).map({y} -> {it}.next())",
                    render(&test)
                ))
            }
            // `it.by_ref().skip(2)`: the adaptor needs a stream.
            "by_ref" if ast::MethodCallExpr::can_cast(outer_kind(m)) => rest_stream(&it),
            "by_ref" | "peekable" => Expr::raw(it),
            // `it.take(n).collect()`, `it.sum()`: stream the items not yet pulled.
            _ if !matches!(
                name,
                "nth" | "any" | "all" | "find" | "find_map" | "position"
            ) =>
            {
                let src = rest_stream(&it);
                let ret_ty = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
                let line = cx.line(m.syntax());
                lower_adaptor_core(cx, m, name, src, item, &ret_ty, line, out)
            }
            _ => cx.unsupported(
                m.syntax(),
                &match endless {
                    true => format!("`{name}` on an endless iterator that is stepped by hand"),
                    false => format!("`{name}` on an iterator kept in a struct field"),
                },
            ),
        };
    };
    let peeked = format!("{items}.get({it}.nextIndex())");
    // `it.hasNext() ? Optional.<T>of(v) : Optional.<T>empty()`, which `unwrap_or` and friends
    // can take apart (`option::guarded_some`).
    let guarded = |v: String| {
        Expr::Ternary(
            Box::new(Expr::call(Expr::raw(&it), "hasNext", vec![])),
            Box::new(Expr::call(
                Expr::raw("Optional"),
                &format!("<{t}>of"),
                vec![Expr::raw(v)],
            )),
            Box::new(Expr::raw(format!("Optional.<{t}>empty()"))),
        )
    };
    match name {
        "next" if is_unwrapped_next(cx, m) => Expr::call(Expr::raw(it), "next", vec![]),
        "next" => guarded(format!("{it}.next()")),
        "peek" => guarded(peeked),
        "next_if_eq" => {
            let x = render(&lower_arg(cx, &args[0], out));
            Expr::raw(format!(
                "({it}.hasNext() && {peeked}.equals({x}) ? Optional.<{t}>of({it}.next()) : Optional.<{t}>empty())"
            ))
        }
        "next_if" => {
            let f = lower_arg(cx, &args[0], out);
            let p = render(&Expr::Cast(
                format!("Predicate<{}>", item.boxed()),
                Box::new(f),
            ));
            Expr::raw(format!(
                "({it}.hasNext() && ({p}).test({peeked}) ? Optional.<{t}>of({it}.next()) : Optional.<{t}>empty())"
            ))
        }
        // These take `&mut self` and leave the rest of the iterator usable afterwards.
        // Sequential streams pull only as far as the pipeline needs, like Rust's adaptors.
        "by_ref" => rest_stream(&it),
        "nth" | "any" | "all" | "find" | "find_map" | "position" | "try_fold" | "try_for_each" => {
            cx.unsupported(
                m.syntax(),
                &format!("`{name}` on an iterator that is also pulled with next()"),
            )
        }
        // `chars.as_str()`: the text not yet pulled.
        "as_str" => Expr::raw(format!(
            "{items}.subList({it}.nextIndex(), {items}.size()).stream().map(String::valueOf).collect(Collectors.joining())"
        )),
        // By-value methods consume the iterator: stream what is left of the backing list.
        _ => {
            let rest = Expr::raw(format!("{items}.subList({it}.nextIndex(), {items}.size())"));
            let src = Expr::call(rest, "stream", vec![]);
            let ret_ty = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
            let line = cx.line(m.syntax());
            lower_adaptor_core(cx, m, name, src, item, &ret_ty, line, out)
        }
    }
}

// `m.range(a..b)` as a NavigableMap/NavigableSet view: subMap/tailMap/headMap (or the Set forms).
fn ordered_range_view(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv: Expr,
    is_map: bool,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    use ast::RangeItem;
    let args = arg_exprs(m);
    let (start, end) = match args.first().map(strip_parens) {
        Some(ast::Expr::RangeExpr(range)) => {
            let incl = range.op_kind() == Some(ast::RangeOp::Inclusive);
            let start = range.start().map(|e| (lower_arg(cx, &e, out), true));
            let end = range.end().map(|e| (lower_arg(cx, &e, out), incl));
            (start, end)
        }
        Some(r) if ranges::is_value(cx, &r) => {
            let (start, end, incl) = ranges::value_bounds(cx, &r, out)?;
            (Some((start, true)), Some((end, incl)))
        }
        // `(Bound, Bound)` pairs: `Unbounded` is None, otherwise the key and whether it is included.
        Some(ast::Expr::TupleExpr(t)) if t.fields().count() == 2 => {
            let mut bounds = Vec::new();
            for f in t.fields() {
                bounds.push(bound_arg(cx, &f, out)?);
            }
            let end = bounds.pop()?;
            (bounds.pop()?, end)
        }
        _ => return None,
    };
    let (sub, tail, head) = if is_map {
        ("subMap", "tailMap", "headMap")
    } else {
        ("subSet", "tailSet", "headSet")
    };
    let flag = |b: bool| Expr::raw(b.to_string());
    Some(match (start, end) {
        (Some((start, si)), Some((end, ei))) => {
            Expr::call(recv, sub, vec![start, flag(si), end, flag(ei)])
        }
        (Some((start, si)), None) => Expr::call(recv, tail, vec![start, flag(si)]),
        (None, Some((end, ei))) => Expr::call(recv, head, vec![end, flag(ei)]),
        (None, None) => recv,
    })
}

fn bound_arg(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Option<(Expr, bool)>> {
    let last = |p: Option<ast::Path>| {
        p.and_then(|p| p.segment())
            .map(|s| s.syntax().text().to_string())
    };
    match strip_parens(e) {
        ast::Expr::PathExpr(p) if last(p.path()).as_deref() == Some("Unbounded") => Some(None),
        ast::Expr::CallExpr(c) => {
            let ast::Expr::PathExpr(f) = c.expr()? else {
                return None;
            };
            let included = match last(f.path()).as_deref()? {
                "Included" => true,
                "Excluded" => false,
                _ => return None,
            };
            let arg = c.arg_list()?.args().next()?;
            Some(Some((lower_arg(cx, &arg, out), included)))
        }
        _ => None,
    }
}
