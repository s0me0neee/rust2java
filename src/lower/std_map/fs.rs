// `std::path` and the `std::fs` operations beyond reading and writing whole files.
// Paths, `OsStr`s and `path::Display` are Java Strings (see `frontend::convert`).

use super::*;
use crate::lower::strip_parens;

const FS_HELPERS: &str = include_str!("../../support/helpers/fs_helpers.java");

fn helpers(cx: &mut Cx) {
    cx.import("java.nio.file.*");
    cx.import("java.io.*");
    super::super::fmt::file_helper(cx, FS_HELPERS);
}

// Calls whose `.unwrap()` is applied by their own lowering (see `option::is_unwrapped_source`).
pub(super) const UNWRAPPED_FNS: &[&str] = &[
    "fs::remove_file",
    "fs::remove_dir",
    "fs::create_dir",
    "fs::create_dir_all",
    "fs::remove_dir_all",
    "fs::rename",
    "fs::copy",
    "fs::metadata",
];

pub(super) fn is_open_options(m: &ast::MethodCallExpr) -> bool {
    let mut cur = m.receiver();
    while let Some(e) = cur.map(|e| strip_parens(&e)) {
        match e {
            ast::Expr::MethodCallExpr(inner) => cur = inner.receiver(),
            ast::Expr::CallExpr(c) => {
                return c
                    .expr()
                    .is_some_and(|f| f.syntax().text().to_string().ends_with("OpenOptions::new"));
            }
            _ => return false,
        }
    }
    false
}

fn path_of(e: &Expr) -> String {
    format!("Path.of({})", render(e))
}

pub(super) fn fn_call(
    cx: &mut Cx,
    c: &ast::CallExpr,
    key: &str,
    ret: &Ty,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let key = key.strip_prefix("std::").unwrap_or(key);
    let line = cx.line(c.syntax());
    let e = ast::Expr::CallExpr(c.clone());
    let simple = match key {
        "PathBuf::from" | "Path::new" | "OsString::from" | "OsStr::new" => {
            return expr::call_args(cx, c, out).pop();
        }
        "PathBuf::new" | "OsString::new" => return Some(Expr::str_lit("")),
        "env::temp_dir" => {
            helpers(cx);
            return Some(Expr::static_call("path_temp_dir", vec![]));
        }
        "fs::remove_file" | "fs::remove_dir" | "fs::create_dir" | "fs::create_dir_all"
        | "fs::remove_dir_all" | "fs::rename" => true,
        "fs::copy" | "fs::metadata" => false,
        _ => return None,
    };
    helpers(cx);
    let args = expr::call_args(cx, c, out);
    let a = args.first().cloned().unwrap_or_else(|| Expr::raw("null"));
    let b = args.get(1).cloned().unwrap_or_else(|| Expr::raw("null"));
    if simple {
        let op = match key {
            "fs::remove_file" | "fs::remove_dir" => format!("Files.delete({})", path_of(&a)),
            "fs::create_dir" => format!("Files.createDirectory({})", path_of(&a)),
            "fs::create_dir_all" => format!("Files.createDirectories({})", path_of(&a)),
            "fs::remove_dir_all" => format!("fs_remove_all({})", render(&a)),
            _ => format!(
                "Files.move({}, {}, StandardCopyOption.REPLACE_EXISTING)",
                path_of(&a),
                path_of(&b)
            ),
        };
        return Some(void_op(cx, &e, line, ret, &op, out));
    }
    let (java, value) = if key == "fs::copy" {
        ("long", format!("fs_copy({}, {})", render(&a), render(&b)))
    } else {
        (
            "java.nio.file.attribute.BasicFileAttributes",
            format!(
                "Files.readAttributes({}, java.nio.file.attribute.BasicFileAttributes.class)",
                path_of(&a)
            ),
        )
    };
    Some(value_op(cx, &e, line, ret, java, value, out))
}

// An io operation with no value: run it, panicking or keeping the error as `Err`.
fn void_op(cx: &mut Cx, e: &ast::Expr, line: u32, ret: &Ty, op: &str, out: &mut Vec<Stmt>) -> Expr {
    let ex = cx.fresh("ex");
    if unwrapped(cx, e) {
        push_raw(
            out,
            line,
            format!(
                "try {{ {op}; }} catch (IOException {ex}) {{ throw new UncheckedIOException({ex}); }}"
            ),
        );
        return Expr::raw("null");
    }
    cx.needs_result = true;
    let ty = result_java(ret);
    let n = cx.fresh("res");
    push_raw(
        out,
        line,
        format!(
            "{ty} {n}; try {{ {op}; {n} = new Ok<>(null); }} catch (IOException {ex}) {{ {n} = new Err<>({ex}); }}"
        ),
    );
    Expr::name(n)
}

fn value_op(
    cx: &mut Cx,
    e: &ast::Expr,
    line: u32,
    ret: &Ty,
    java: &str,
    value: String,
    out: &mut Vec<Stmt>,
) -> Expr {
    if !unwrapped(cx, e) {
        return wrap_try_ok(cx, line, ret, Expr::raw(value), "IOException", out);
    }
    let n = cx.fresh("value");
    let ex = cx.fresh("ex");
    push_raw(
        out,
        line,
        format!(
            "{java} {n}; try {{ {n} = {value}; }} catch (IOException {ex}) {{ throw new UncheckedIOException({ex}); }}"
        ),
    );
    Expr::name(n)
}

fn unwrapped(cx: &Cx, e: &ast::Expr) -> bool {
    matches!(consumed_by(cx, e).as_deref(), Some("unwrap" | "expect"))
}

pub(super) fn method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let (owner, name) = key.split_once("::")?;
    if owner == "OpenOptions" && name == "open" {
        return Some(open_options(cx, m, out));
    }
    if owner == "Error" && name == "kind" {
        helpers(cx);
        let recv = expr::lower_expr(cx, &m.receiver()?, out);
        return Some(Expr::static_call("io_error_kind", vec![recv]));
    }
    if !matches!(owner, "Path" | "PathBuf" | "OsStr" | "OsString") {
        return None;
    }
    let _ = recv_ty;
    let helper = match name {
        "file_name" => "path_file_name",
        "extension" => "path_extension",
        "file_stem" => "path_file_stem",
        "parent" => "path_parent",
        "join" | "push" | "exists" | "is_file" | "is_dir" | "is_absolute" | "is_relative"
        | "display" | "to_string_lossy" | "to_path_buf" | "as_path" | "as_os_str"
        | "into_os_string" | "to_os_string" | "into_path_buf" | "to_str" | "into_string" => "",
        _ => return None,
    };
    helpers(cx);
    let recv_ast = m.receiver()?;
    let recv = expr::lower_expr(cx, &recv_ast, out);
    if !helper.is_empty() {
        return Some(Expr::static_call(helper, vec![recv]));
    }
    let line = cx.line(m.syntax());
    let arg = |cx: &mut Cx, out: &mut Vec<Stmt>| {
        arg_asts(m)
            .first()
            .map(|a| expr::lower_expr(cx, &ref_inner(a), out))
            .unwrap_or_else(|| Expr::str_lit(""))
    };
    Some(match name {
        "join" => {
            let b = arg(cx, out);
            Expr::static_call("path_join", vec![recv, b])
        }
        "push" => {
            let b = arg(cx, out);
            let joined = Expr::static_call("path_join", vec![recv, b]);
            expr::place_assign(cx, &recv_ast, "=", joined, out)
        }
        "exists" => Expr::raw(format!("Files.exists({})", path_of(&recv))),
        "is_file" => Expr::raw(format!("Files.isRegularFile({})", path_of(&recv))),
        "is_dir" => Expr::raw(format!("Files.isDirectory({})", path_of(&recv))),
        "is_absolute" => Expr::call(recv, "startsWith", vec![Expr::str_lit("/")]),
        "is_relative" => Expr::Unary(
            "!".into(),
            Box::new(Expr::call(recv, "startsWith", vec![Expr::str_lit("/")])),
        ),
        "to_str" => opt_of(recv),
        "into_string" => {
            let ret = cx.ty(&ast::Expr::MethodCallExpr(m.clone()));
            wrap_ok(cx, line, &ret, recv, out)
        }
        _ => recv,
    })
}

// `OpenOptions::new().append(true).create(true).open(p)`: the flags become `StandardOpenOption`s.
fn open_options(cx: &mut Cx, m: &ast::MethodCallExpr, out: &mut Vec<Stmt>) -> Expr {
    let mut flags = Vec::new();
    let mut cur = m.receiver();
    loop {
        match cur.map(|e| strip_parens(&e)) {
            Some(ast::Expr::MethodCallExpr(inner)) => {
                let on = arg_asts(&inner)
                    .first()
                    .is_some_and(|a| a.syntax().text() == "true");
                if on {
                    flags.push(method_name(&inner));
                }
                cur = inner.receiver();
            }
            Some(ast::Expr::CallExpr(c))
                if c.expr().is_some_and(|f| {
                    f.syntax().text().to_string().ends_with("OpenOptions::new")
                }) =>
            {
                break;
            }
            _ => return cx.unsupported(m.syntax(), "`OpenOptions` not built in one chain"),
        }
    }
    helpers(cx);
    let line = cx.line(m.syntax());
    let path = arg_asts(m)
        .first()
        .map(|a| expr::lower_expr(cx, &ref_inner(a), out))
        .unwrap_or_else(|| Expr::raw("null"));
    let opt = |f: &str| match f {
        "read" => "READ",
        "write" => "WRITE",
        "append" => "APPEND",
        "create" => "CREATE",
        "create_new" => "CREATE_NEW",
        _ => "TRUNCATE_EXISTING",
    };
    let opts: Vec<String> = flags
        .iter()
        .rev()
        .map(|f| format!("StandardOpenOption.{}", opt(f)))
        .collect();
    let writes = flags.iter().any(|f| f != "read");
    let call = if writes {
        format!(
            "new PrintStream(Files.newOutputStream({}, {}), false, java.nio.charset.StandardCharsets.UTF_8)",
            path_of(&path),
            opts.join(", ")
        )
    } else {
        format!(
            "new BufferedInputStream(Files.newInputStream({}))",
            path_of(&path)
        )
    };
    io::open_handle(
        cx,
        &ast::Expr::MethodCallExpr(m.clone()),
        line,
        writes,
        call,
        out,
    )
}
