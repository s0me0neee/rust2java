// std macros: println!/print!/eprintln!/format!/panic!/assert!/vec!/... (translated from arguments).

use ra_ap_syntax::{AstNode, ast, ast::HasArgList};

use super::{Cx, expr, fmt};
use crate::jir::{Block, Expr, LambdaBody, Stmt, StmtKind};
use crate::ty::Ty;

pub fn macro_name(mc: &ast::MacroCall) -> String {
    mc.path()
        .and_then(|p| p.segment())
        .and_then(|s| s.name_ref())
        .map(|n| n.text().to_string())
        .unwrap_or_default()
}

pub fn is_diverging(m: &ast::MacroExpr) -> bool {
    m.macro_call().is_some_and(|mc| {
        matches!(
            macro_name(&mc).as_str(),
            "panic" | "unreachable" | "todo" | "unimplemented"
        )
    })
}

// Text of the first comma-separated macro argument (the write target).
pub fn lower_macro_expr(cx: &mut Cx, m: &ast::MacroExpr, out: &mut Vec<Stmt>) -> Expr {
    let Some(mc) = m.macro_call() else {
        return cx.unsupported(m.syntax(), "macro");
    };
    let name = macro_name(&mc);
    match name.as_str() {
        "println" | "print" | "eprintln" | "eprint" => {
            let stream = if name.starts_with('e') {
                "System.err"
            } else {
                "System.out"
            };
            let newline = name.ends_with("ln");
            match fmt::format_args_of(cx, &mc) {
                Some(fa) => {
                    let s = if newline {
                        fmt::lower_format_ln(cx, &fa, out)
                    } else {
                        fmt::lower_format(cx, &fa, out)
                    };
                    let method = if newline { "println" } else { "print" };
                    if newline && fmt::is_empty_string(&s) {
                        return Expr::call(Expr::raw(stream), method, vec![]);
                    }
                    // print/println take any value, so a lone `String.valueOf(x)` is noise.
                    Expr::call(Expr::raw(stream), method, vec![fmt::as_any_value(s)])
                }
                None if newline => Expr::call(Expr::raw(stream), "println", vec![]),
                None => cx.unsupported(mc.syntax(), "print! without arguments"),
            }
        }
        "format" | "format_args" | "format_args_nl" => match fmt::format_args_of(cx, &mc) {
            Some(fa) => fmt::lower_format(cx, &fa, out),
            None => cx.unsupported(mc.syntax(), "format! arguments"),
        },
        "panic" | "unreachable" | "todo" | "unimplemented" => {
            let default = match name.as_str() {
                "unreachable" => "internal error: entered unreachable code",
                "todo" => "not yet implemented",
                "unimplemented" => "not implemented",
                _ => "explicit panic",
            };
            let msg = match fmt::format_args_of(cx, &mc) {
                Some(fa) => fmt::lower_format(cx, &fa, out),
                None => Expr::str_lit(default),
            };
            Expr::New {
                ty: "RuntimeException".into(),
                args: vec![msg],
            }
        }
        "vec" => {
            // The expansion holds typed element expressions: `[a, b]` or `from_elem(x, n)`.
            let Some(exp) = cx.sema.expand_macro_call(&mc) else {
                return cx.unsupported(mc.syntax(), "vec! expansion");
            };
            let from_elem = exp
                .value
                .descendants()
                .filter_map(ast::CallExpr::cast)
                .find(|c| {
                    c.expr()
                        .is_some_and(|f| f.syntax().text().to_string().contains("from_elem"))
                });
            if let Some(c) = from_elem {
                use ra_ap_syntax::ast::HasArgList;
                let args: Vec<ast::Expr> =
                    c.arg_list().map(|a| a.args().collect()).unwrap_or_default();
                if args.len() == 2 {
                    return super::std_map::lower_repeat(cx, mc.syntax(), &args[0], &args[1], out);
                }
            }
            match exp.value.descendants().find_map(ast::ArrayExpr::cast) {
                Some(a) => super::std_map::lower_array_expr(cx, &a, out),
                None => lower_vec(cx, m, &mc, out),
            }
        }
        "assert" | "assert_eq" | "assert_ne" => lower_assert(cx, &mc, &name, out),
        "debug_assert" | "debug_assert_eq" | "debug_assert_ne" => Expr::raw("null"),
        "dbg" => lower_dbg(cx, &mc, out),
        "matches" => lower_matches(cx, &mc, out),
        "write" | "writeln" => lower_write(cx, &mc, out),
        "stringify" if let Some(text) = stringify_source(cx, &mc) => Expr::str_lit(&text),
        // Built-ins that expand to one literal.
        "stringify" | "concat" | "line" | "column" | "file" | "module_path" => {
            match cx
                .sema
                .expand_macro_call(&mc)
                .and_then(|exp| exp.value.descendants().find_map(ast::Literal::cast))
            {
                Some(lit) => expr::lower_expr(cx, &ast::Expr::Literal(lit), out),
                None => cx.unsupported(mc.syntax(), &format!("macro `{name}!`")),
            }
        }
        _ => lower_user_macro(cx, &mc, &name, out),
    }
}

// rustc's `stringify!` text is the tokens' source; rust-analyzer re-spaces them (`v . len ()`).
// Used when every token maps back to one contiguous, whitespace-separated stretch of source.
fn stringify_source(cx: &Cx, mc: &ast::MacroCall) -> Option<String> {
    use ra_ap_syntax::{SyntaxKind, TextRange};
    let tt = mc.token_tree()?;
    let mut tokens: Vec<_> = tt
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect();
    if tokens.len() < 2 {
        return None;
    }
    tokens.remove(0);
    tokens.pop();
    let file = cx.sema.hir_file_for(tt.syntax());
    let mut ranges = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        match ra_ap_hir::InFile::new(file, t.clone()).original_file_range_opt(cx.db) {
            Some(r) => ranges.push(r),
            // An expr fragment's invisible parentheses have no source.
            None if matches!(t.kind(), SyntaxKind::L_PAREN | SyntaxKind::R_PAREN)
                && (i == 0 || i == tokens.len() - 1) => {}
            None => return None,
        }
    }
    let first = ranges.first()?;
    if ranges.iter().any(|r| r.file_id != first.file_id) {
        return None;
    }
    let text = cx.sema.parse(first.file_id).syntax().text().to_string();
    for w in ranges.windows(2) {
        let (a, b) = (w[0].range, w[1].range);
        if b.start() < a.end() || !text[TextRange::new(a.end(), b.start())].trim().is_empty() {
            return None;
        }
    }
    let span = TextRange::new(first.range.start(), ranges.last()?.range.end());
    Some(text[span].split_whitespace().collect::<Vec<_>>().join(" "))
}

// A `macro_rules!` of this crate: lower its expansion in place (every node maps to the call line).
fn lower_user_macro(cx: &mut Cx, mc: &ast::MacroCall, name: &str, out: &mut Vec<Stmt>) -> Expr {
    let local = cx
        .sema
        .resolve_macro_call(mc)
        .is_some_and(|m| m.module(cx.db).krate(cx.db).origin(cx.db).is_local());
    let expansion = local.then(|| cx.sema.expand_macro_call(mc)).flatten();
    let Some(exp) = expansion else {
        return cx.unsupported(mc.syntax(), &format!("macro `{name}!`"));
    };
    if let Some(call) = macro_method_call(cx, mc, name, &exp.value) {
        return call;
    }
    if let Some(e) = ast::Expr::cast(exp.value.clone()) {
        return expr::lower_expr(cx, &e, out);
    }
    if let Some(stmts) = ast::MacroStmts::cast(exp.value) {
        for s in stmts.statements() {
            super::stmt::lower_stmt(cx, &s, out);
        }
        return match stmts.expr() {
            Some(e) => expr::lower_expr(cx, &e, out),
            None => Expr::raw("null"),
        };
    }
    cx.unsupported(mc.syntax(), &format!("expansion of macro `{name}!`"))
}

fn lower_write(cx: &mut Cx, mc: &ast::MacroCall, out: &mut Vec<Stmt>) -> Expr {
    let Some(call) = expanded_node::<ast::MethodCallExpr>(cx, mc) else {
        return cx.unsupported(mc.syntax(), "write! expansion");
    };
    let Some(mut target) = call.receiver() else {
        return cx.unsupported(mc.syntax(), "write! target");
    };
    loop {
        let inner = match &target {
            ast::Expr::ParenExpr(p) => p.expr(),
            ast::Expr::RefExpr(r) => r.expr(),
            _ => None,
        };
        match inner {
            Some(e) => target = e,
            None => break,
        }
    }
    let newline = macro_name(mc) == "writeln";
    let target_ty = cx.ty(&target);
    let io_sink = super::std_map::is_io_target(&target_ty);
    let target_value = expr::lower_expr(cx, &target, out);
    let target_value = super::std_map::output_handle(cx, &target_ty, target_value);
    let sink = target_value.clone();
    // `writeln!`'s expansion already ends the template with `\n`; Java's println adds its own.
    let text = match fmt::format_args_of(cx, mc) {
        Some(fa) if newline && io_sink => fmt::lower_format_ln(cx, &fa, out),
        Some(fa) => fmt::lower_format(cx, &fa, out),
        None => Expr::str_lit(""),
    };
    let write = if let Some(b) = cx.builder_path(&target) {
        Expr::call(Expr::name(b), "append", vec![fmt::as_any_value(text)])
    } else if target_ty.is_str() {
        if !matches!(target, ast::Expr::PathExpr(_)) {
            return cx.unsupported(mc.syntax(), "write! non-local String target");
        }
        Expr::Assign(Box::new(target_value), "+=", Box::new(text))
    } else if matches!(target_ty.strip_refs(), Ty::Other(s) if s.contains("Formatter"))
        || matches!(target_ty.strip_refs(), Ty::Adt { name, .. } if name == "Formatter")
    {
        Expr::call(target_value, "append", vec![text])
    } else if io_sink {
        // PrintStream/PrintWriter: `write!` prints without a newline, `writeln!` with one.
        let method = if newline { "println" } else { "print" };
        let args = if newline && fmt::is_empty_string(&text) {
            vec![]
        } else {
            vec![text]
        };
        Expr::call(target_value, method, args)
    } else {
        return cx.unsupported(mc.syntax(), "write! target type");
    };
    out.push(Stmt::new(cx.line(mc.syntax()), StmtKind::Expr(write)));
    if io_sink {
        if write_result_ignored(mc) {
            return Expr::raw("null");
        }
        let ret = Ty::Result(Box::new(Ty::Unit), Box::new(Ty::Other("io::Error".into())));
        let result = super::std_map::write_status(
            cx,
            cx.line(mc.syntax()),
            sink,
            Expr::raw("null"),
            &ret,
            out,
        );
        return if write_result_dropped(mc) {
            Expr::call(result, "unwrap", vec![])
        } else {
            result
        };
    }
    // Inside `impl Display`/`Debug` the `Result` is dropped (even through `?`); so is a bare
    // `writeln!(..)` / `writeln!(..).unwrap()`, whose write is the whole effect.
    if cx.in_display || write_result_dropped(mc) {
        return Expr::raw("null");
    }
    cx.needs_result = true;
    Expr::Cast(
        "Result<Void, Object>".into(),
        Box::new(Expr::New {
            ty: "Ok<Void, Object>".into(),
            args: vec![Expr::raw("null")],
        }),
    )
}

fn write_result_ignored(mc: &ast::MacroCall) -> bool {
    mc.syntax()
        .parent()
        .and_then(|p| p.parent())
        .is_some_and(|p| {
            ast::ExprStmt::can_cast(p.kind())
                || ast::LetStmt::cast(p)
                    .is_some_and(|l| matches!(l.pat(), Some(ast::Pat::WildcardPat(_))))
        })
}

// Whether nothing observes `write!`'s `Result` (statement position or `.unwrap()`).
fn write_result_dropped(mc: &ast::MacroCall) -> bool {
    if write_result_ignored(mc) {
        return true;
    }
    let Some(me) = mc.syntax().parent().and_then(ast::MacroExpr::cast) else {
        return false;
    };
    let Some(parent) = me.syntax().parent() else {
        return false;
    };
    if ast::ExprStmt::can_cast(parent.kind()) {
        return true;
    }
    ast::MethodCallExpr::cast(parent).is_some_and(|m| {
        m.receiver()
            .is_some_and(|r| r.syntax().text_range() == me.syntax().text_range())
            && matches!(
                m.name_ref().map(|n| n.text().to_string()).as_deref(),
                Some("unwrap" | "expect")
            )
    })
}

fn expanded_node<T: AstNode>(cx: &Cx, mc: &ast::MacroCall) -> Option<T> {
    fn search<T: AstNode>(cx: &Cx, node: &ra_ap_syntax::SyntaxNode, depth: u32) -> Option<T> {
        if depth > 4 {
            return None;
        }
        for n in node.descendants() {
            if let Some(found) = T::cast(n.clone()) {
                return Some(found);
            }
            if let Some(call) = ast::MacroCall::cast(n)
                && let Some(expansion) = cx.sema.expand_macro_call(&call)
                && let Some(found) = search(cx, &expansion.value, depth + 1)
            {
                return Some(found);
            }
        }
        None
    }
    search(cx, &cx.sema.expand_macro_call(mc)?.value, 0)
}

fn lower_vec(cx: &mut Cx, m: &ast::MacroExpr, mc: &ast::MacroCall, out: &mut Vec<Stmt>) -> Expr {
    let Some(expansion) = cx.sema.expand_macro_call(mc) else {
        return cx.unsupported(mc.syntax(), "vec! expansion");
    };
    let Some(call) = expansion.value.descendants().find_map(ast::CallExpr::cast) else {
        return cx.unsupported(mc.syntax(), "vec! expansion");
    };
    let is_repeat = call
        .expr()
        .is_some_and(|e| e.syntax().text().to_string().ends_with("from_elem_global"));
    if !is_repeat && let Some(array) = expansion.value.descendants().find_map(ast::ArrayExpr::cast)
    {
        let mut elements = Vec::new();
        for element in array.exprs() {
            let ty = cx.ty(&element);
            let value = expr::lower_expr(cx, &element, out);
            let temp = cx.fresh("vec_item");
            out.push(Stmt::new(
                cx.line(mc.syntax()),
                StmtKind::Local {
                    ty: if matches!(ty.strip_refs(), Ty::Unit) {
                        "Void".into()
                    } else {
                        super::stmt::decl_type(&ty)
                    },
                    name: temp.clone(),
                    init: Some(value),
                },
            ));
            elements.push(Expr::name(temp));
        }
        return Expr::New {
            ty: "ArrayList<>".into(),
            args: vec![Expr::call(Expr::raw("Arrays"), "asList", elements)],
        };
    }
    let args: Vec<_> = call.arg_list().into_iter().flat_map(|a| a.args()).collect();
    if args.is_empty() {
        return Expr::New {
            ty: "ArrayList<>".into(),
            args: vec![],
        };
    }
    if args.len() != 2 {
        return cx.unsupported(mc.syntax(), "vec! repetition");
    }
    let ty = cx.ty(&ast::Expr::MacroExpr(m.clone()));
    let Ty::Vec(inner) = ty.strip_refs() else {
        return cx.unsupported(mc.syntax(), "vec! element type");
    };
    let value = expr::lower_expr(cx, &args[0], out);
    let name = cx.fresh("vec_value");
    let line = cx.line(mc.syntax());
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: if matches!(inner.strip_refs(), Ty::Unit) {
                "Void".into()
            } else {
                super::stmt::decl_type(inner)
            },
            name: name.clone(),
            init: Some(value),
        },
    ));
    let count = expr::lower_expr(cx, &args[1], out);
    if inner.is_primitive() || inner.is_str() || matches!(inner.strip_refs(), Ty::Unit) {
        let copies = Expr::call(
            Expr::raw("Collections"),
            "nCopies",
            vec![count, Expr::name(name)],
        );
        return Expr::New {
            ty: "ArrayList<>".into(),
            args: vec![copies],
        };
    }
    let Some(copy) = clone_value(cx, Expr::name(name), inner) else {
        return cx.unsupported(mc.syntax(), "vec! repetition of this mutable type");
    };
    let index = cx.fresh("vec_index");
    let range = Expr::call(Expr::raw("IntStream"), "range", vec![Expr::raw("0"), count]);
    let mapped = Expr::call(
        range,
        "mapToObj",
        vec![Expr::Lambda {
            params: vec![index],
            body: LambdaBody::Expr(Box::new(copy)),
        }],
    );
    let collector = Expr::call(
        Expr::raw("Collectors"),
        "toCollection",
        vec![Expr::raw("ArrayList::new")],
    );
    Expr::call(mapped, "collect", vec![collector])
}

fn clone_value(cx: &mut Cx, value: Expr, ty: &Ty) -> Option<Expr> {
    match ty.strip_refs() {
        t if t.is_primitive() || t.is_str() => Some(value),
        Ty::Vec(inner) => {
            let name = cx.fresh("vec_item");
            let copy = clone_value(cx, Expr::name(&name), inner)?;
            let stream = Expr::call(value, "stream", vec![]);
            let mapped = Expr::call(
                stream,
                "map",
                vec![Expr::Lambda {
                    params: vec![name],
                    body: LambdaBody::Expr(Box::new(copy)),
                }],
            );
            let collector = Expr::call(
                Expr::raw("Collectors"),
                "toCollection",
                vec![Expr::raw("ArrayList::new")],
            );
            Some(Expr::call(mapped, "collect", vec![collector]))
        }
        Ty::Adt { .. } => Some(Expr::call(value, "clone", vec![])),
        _ => None,
    }
}

fn lower_assert(cx: &mut Cx, mc: &ast::MacroCall, name: &str, out: &mut Vec<Stmt>) -> Expr {
    let line = cx.line(mc.syntax());
    let mut failure = Vec::new();
    let (cond, default) = if name == "assert" {
        let Some(if_expr) = expanded_node::<ast::IfExpr>(cx, mc) else {
            return cx.unsupported(mc.syntax(), "assert! expansion");
        };
        let Some(ast::Expr::PrefixExpr(not)) = if_expr.condition() else {
            return cx.unsupported(mc.syntax(), "assert! condition");
        };
        let Some(condition) = not.expr() else {
            return cx.unsupported(mc.syntax(), "assert! condition");
        };
        let value = expr::lower_expr(cx, &condition, out);
        (
            Expr::Unary("!", Box::new(value)),
            Expr::str_lit("assertion failed"),
        )
    } else {
        let Some(matched) = expanded_node::<ast::MatchExpr>(cx, mc) else {
            return cx.unsupported(mc.syntax(), "assert comparison expansion");
        };
        let Some(ast::Expr::TupleExpr(tuple)) = matched.expr() else {
            return cx.unsupported(mc.syntax(), "assert comparison arguments");
        };
        let args: Vec<_> = tuple
            .fields()
            .filter_map(|e| match e {
                ast::Expr::RefExpr(r) => r.expr(),
                _ => None,
            })
            .collect();
        if args.len() != 2 {
            return cx.unsupported(mc.syntax(), "assert comparison arguments");
        }
        let mut values = Vec::new();
        for arg in &args {
            let value = expr::lower_expr(cx, arg, out);
            let temp = cx.fresh("assert_value");
            let ty = cx.ty(arg);
            out.push(Stmt::new(
                line,
                StmtKind::Local {
                    ty: if matches!(ty.strip_refs(), Ty::Unit) {
                        "Void".into()
                    } else {
                        super::stmt::decl_type(&ty)
                    },
                    name: temp.clone(),
                    init: Some(value),
                },
            ));
            values.push(Expr::name(temp));
        }
        let left_ty = cx.ty(&args[0]);
        let right_ty = cx.ty(&args[1]);
        if !fmt::debug_supported(&left_ty) || !fmt::debug_supported(&right_ty) {
            return cx.unsupported(mc.syntax(), "assert comparison Debug type");
        }
        let eq = if left_ty.is_primitive() && right_ty.is_primitive() {
            Expr::bin(values[0].clone(), "==", values[1].clone())
        } else {
            Expr::call(Expr::raw("Objects"), "equals", values.clone())
        };
        let cond = if name == "assert_eq" {
            Expr::Unary("!", Box::new(eq))
        } else {
            eq
        };
        let left = fmt::debug(cx, values[0].clone(), &left_ty);
        let right = fmt::debug(cx, values[1].clone(), &right_ty);
        let op = if name == "assert_eq" { "==" } else { "!=" };
        let message = Expr::bin(
            Expr::bin(
                Expr::bin(
                    Expr::str_lit(&format!("assertion `left {op} right` failed\n  left: ")),
                    "+",
                    left,
                ),
                "+",
                Expr::str_lit("\n right: "),
            ),
            "+",
            right,
        );
        (cond, message)
    };
    let message = if let Some(fa) = fmt::format_args_of(cx, mc) {
        let custom = fmt::lower_format(cx, &fa, &mut failure);
        Expr::bin(Expr::bin(default, "+", Expr::str_lit(": ")), "+", custom)
    } else {
        default
    };
    failure.push(Stmt::new(
        line,
        StmtKind::Throw(Expr::New {
            ty: "RuntimeException".into(),
            args: vec![message],
        }),
    ));
    out.push(Stmt::new(
        line,
        StmtKind::If {
            cond,
            then: Block {
                stmts: failure,
                close_line: line,
            },
            els: None,
        },
    ));
    Expr::raw("null")
}

fn lower_dbg(cx: &mut Cx, mc: &ast::MacroCall, out: &mut Vec<Stmt>) -> Expr {
    let discarded = mc
        .syntax()
        .parent()
        .and_then(|p| p.parent())
        .is_some_and(|p| ast::ExprStmt::can_cast(p.kind()));
    // The arguments as written (the expansion has lost their spacing: `x*2`).
    let labels = mc
        .token_tree()
        .map(|t| split_args(&t.syntax().text().to_string()))
        .unwrap_or_default();
    // `dbg!(a, b)` expands to `(dbg!(a), dbg!(b))` (in a statement, wrapped in an expr stmt).
    if let Some(expansion) = cx.sema.expand_macro_call(mc)
        && let Some(tuple) = expansion
            .value
            .descendants()
            .find_map(ast::TupleExpr::cast)
            .filter(|t| t.fields().all(|f| matches!(f, ast::Expr::MacroExpr(_))))
    {
        let mut values = Vec::new();
        for (i, field) in tuple.fields().enumerate() {
            let inner = match &field {
                ast::Expr::MacroExpr(m) => m.macro_call(),
                _ => None,
            };
            values.push(match inner {
                Some(inner) => dbg_one(cx, &inner, labels.get(i).cloned(), discarded, out),
                None => expr::lower_expr(cx, &field, out),
            });
        }
        if discarded {
            return Expr::raw("null");
        }
        let ty = cx.ty(&ast::Expr::TupleExpr(tuple));
        return expr::tuple_expr(cx, &ty, values);
    }
    dbg_one(cx, mc, labels.into_iter().next(), discarded, out)
}

// Top-level comma-separated pieces of `(a, f(b, c), "x,y")`, trimmed, without a trailing empty one.
fn split_args(tree: &str) -> Vec<String> {
    let inner = tree
        .trim()
        .strip_prefix('(')
        .and_then(|t| t.strip_suffix(')'))
        .unwrap_or(tree);
    let (mut out, mut cur, mut depth, mut quote) = (Vec::new(), String::new(), 0i32, None);
    let mut escaped = false;
    for ch in inner.chars() {
        match quote {
            Some(q) => {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '"' => quote = Some('"'),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    out.push(cur.trim().to_string());
                    cur.clear();
                    continue;
                }
                _ => {}
            },
        }
        cur.push(ch);
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

// One `dbg!(x)`: prints `x = <value>` to stderr (no `[file:line:col]`) and yields the value.
fn dbg_one(
    cx: &mut Cx,
    mc: &ast::MacroCall,
    label: Option<String>,
    discarded: bool,
    out: &mut Vec<Stmt>,
) -> Expr {
    // A bare `dbg!()` only prints its location, which isn't kept.
    let Some(matched) = expanded_node::<ast::MatchExpr>(cx, mc) else {
        return Expr::raw("null");
    };
    let Some(value) = matched.expr() else {
        return cx.unsupported(mc.syntax(), "dbg! value");
    };
    // dbg! writes to stderr, which is never compared: Java's own toString is enough.
    let ty = cx.ty(&value);
    let lowered = expr::lower_expr(cx, &value, out);
    let line = cx.line(mc.syntax());
    let text = label.unwrap_or_else(|| value.syntax().text().to_string());
    let label = Expr::str_lit(&format!("{text} = "));
    let print = |v: Expr| {
        Stmt::new(
            line,
            StmtKind::Expr(Expr::call(
                Expr::raw("System.err"),
                "println",
                vec![Expr::bin(label.clone(), "+", v)],
            )),
        )
    };
    if discarded {
        out.push(print(lowered));
        return Expr::raw("null");
    }
    let name = cx.fresh("dbg_value");
    out.push(Stmt::new(
        line,
        StmtKind::Local {
            ty: if matches!(ty.strip_refs(), Ty::Unit) {
                "Void".into()
            } else {
                super::stmt::decl_type(&ty)
            },
            name: name.clone(),
            init: Some(lowered),
        },
    ));
    out.push(print(Expr::name(&name)));
    Expr::name(name)
}

fn lower_matches(cx: &mut Cx, mc: &ast::MacroCall, out: &mut Vec<Stmt>) -> Expr {
    let Some(matched) = expanded_node::<ast::MatchExpr>(cx, mc) else {
        return cx.unsupported(mc.syntax(), "matches! expansion");
    };
    let Some(value) = matched.expr() else {
        return cx.unsupported(mc.syntax(), "matches! value");
    };
    let Some(arm) = matched.match_arm_list().and_then(|l| l.arms().next()) else {
        return cx.unsupported(mc.syntax(), "matches! pattern");
    };
    let Some(pattern) = arm.pat() else {
        return cx.unsupported(mc.syntax(), "matches! pattern");
    };
    let lowered = expr::lower_expr(cx, &value, out);
    match arm.guard() {
        Some(g) => super::pat::guarded_pattern_test(cx, &pattern, &g, lowered, out),
        None => super::pat::pattern_test(cx, &pattern, lowered, out),
    }
}

// `name!()` whose arm takes no input: the expansion is the same for every call, so it becomes
// one static method written on the macro's own lines, and each call is `name()`.
fn macro_method_call(
    cx: &mut Cx,
    mc: &ast::MacroCall,
    name: &str,
    expansion: &ra_ap_syntax::SyntaxNode,
) -> Option<Expr> {
    use ra_ap_hir::HasSource;
    if significant_tokens(mc.token_tree()?.syntax()).len() != 2 {
        return None;
    }
    if let Some(java) = cx.macro_methods.get(name) {
        return Some(Expr::static_call(java.clone(), vec![]));
    }
    let body = ast::Expr::cast(expansion.clone())?;
    let src = cx.sema.resolve_macro_call(mc)?.source(cx.db)?;
    if src.file_id.file_id() != Some(cx.sema.original_range(mc.syntax()).file_id) {
        return None;
    }
    let Some(ast::Macro::MacroRules(rules)) = src.value.left() else {
        return None;
    };
    let lines = arm_lines(cx, &rules, expansion)?;
    let java = method_name_for(&rules, name);
    let ret = cx.ty(&body);
    let saved = cx.save_nested_state();
    cx.enter_method();
    cx.macro_lines = Some((expansion.ancestors().last()?, lines));
    cx.ret_ty = Some(ret.clone());
    let line = cx.line(body.syntax());
    let block = match &body {
        ast::Expr::BlockExpr(b) => super::stmt::lower_block(cx, b, &super::stmt::Dest::Return),
        other => {
            let mut stmts = Vec::new();
            super::stmt::lower_to_dest(cx, other, &super::stmt::Dest::Return, &mut stmts);
            Block {
                stmts,
                close_line: cx.end_line(other.syntax()),
            }
        }
    };
    cx.restore_nested_state(saved);
    let ret_java = if ret.is_unit() {
        "void".to_string()
    } else {
        ret.java()
    };
    cx.macro_method_defs.push(crate::jir::Method {
        line,
        header: format!("static {ret_java} {java}()"),
        body: Some(block),
    });
    cx.macro_methods.insert(name.to_string(), java.clone());
    Some(Expr::static_call(java, vec![]))
}

fn significant_tokens(node: &ra_ap_syntax::SyntaxNode) -> Vec<ra_ap_syntax::SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

// Finds the empty-matcher arm whose body is token-for-token the expansion, and maps each
// expansion token offset to the definition line it was written on.
fn arm_lines(
    cx: &Cx,
    rules: &ast::MacroRules,
    expansion: &ra_ap_syntax::SyntaxNode,
) -> Option<std::collections::HashMap<u32, u32>> {
    use ra_ap_syntax::NodeOrToken;
    let exp = significant_tokens(expansion);
    let trees: Vec<ast::TokenTree> = rules
        .token_tree()?
        .syntax()
        .children_with_tokens()
        .filter_map(|e| match e {
            NodeOrToken::Node(n) => ast::TokenTree::cast(n),
            NodeOrToken::Token(_) => None,
        })
        .collect();
    // Arms alternate matcher, body.
    for pair in trees.chunks(2) {
        let [matcher, body] = pair else { continue };
        if significant_tokens(matcher.syntax()).len() != 2 {
            continue;
        }
        let def = significant_tokens(body.syntax());
        if def.len() < 2 {
            continue;
        }
        if let Some(map) = align(cx, &def[1..def.len() - 1], &exp) {
            return Some(map);
        }
    }
    None
}

// Token trees split `::`/`->`/`==` into single-char puncts; the expansion joins them, so each
// expansion token consumes definition tokens until their texts spell it.
fn align(
    cx: &Cx,
    def: &[ra_ap_syntax::SyntaxToken],
    exp: &[ra_ap_syntax::SyntaxToken],
) -> Option<std::collections::HashMap<u32, u32>> {
    let mut map = std::collections::HashMap::new();
    let mut i = 0;
    for e in exp {
        let first = def.get(i)?;
        let mut text = String::new();
        while text.len() < e.text().len() {
            text.push_str(def.get(i)?.text());
            i += 1;
        }
        if text != e.text() {
            return None;
        }
        map.insert(
            u32::from(e.text_range().start()),
            cx.line_of_offset(first.text_range().start().into()),
        );
    }
    (i == def.len()).then_some(map)
}

// The macro's name, unless a function in the same file already uses it.
fn method_name_for(rules: &ast::MacroRules, name: &str) -> String {
    use ra_ap_syntax::ast::HasName;
    let taken = rules.syntax().ancestors().last().is_some_and(|root| {
        root.descendants()
            .filter_map(ast::Fn::cast)
            .any(|f| f.name().is_some_and(|n| n.text() == name))
    });
    let base = if taken {
        format!("{name}_macro")
    } else {
        name.to_string()
    };
    crate::lower::escape_keyword(&base)
}
