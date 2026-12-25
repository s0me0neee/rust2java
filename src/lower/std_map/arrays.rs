// A slice turned into an array: `bytes[..4].try_into()` checks the length.

use super::*;
use crate::lower::iter::method_name;
use crate::lower::strip_parens;

const MISMATCH: &str = "could not convert slice to array";

// The `4` of `let head: Result<[u8; 4], _> = bytes.try_into()`.
pub(super) fn length(cx: &Cx, m: &ast::MethodCallExpr) -> Option<usize> {
    let made = cx
        .sema
        .type_of_expr(&ast::Expr::MethodCallExpr(m.clone()))?;
    let array = made.original.type_arguments().next()?;
    Some(array.as_array(cx.db)?.1)
}

pub(super) fn checked(cx: &mut Cx, m: &ast::MethodCallExpr, list: Expr, len: usize) -> Expr {
    if crate::mode::throws() {
        return cx.unsupported(m.syntax(), "slice `try_into()` that isn't unwrapped");
    }
    cx.needs_result = true;
    let made = cx.ty(&ast::Expr::MethodCallExpr(m.clone())).java();
    let targs = made.find('<').map_or("<>", |i| &made[i..]).to_string();
    let new = |name: &str, v: Expr| Expr::New {
        ty: format!("{name}{targs}"),
        args: vec![v],
    };
    let size = Expr::call(list.clone(), "size", vec![]);
    Expr::Ternary(
        Box::new(Expr::bin(size, "==", Expr::raw(len.to_string()))),
        Box::new(new("Ok", list)),
        Box::new(new("Err", Expr::str_lit(MISMATCH))),
    )
}

// `v[1..5]`, `v[i..i + 4]`: the length is the array's for sure.
fn has_length(e: &ast::Expr, len: usize) -> bool {
    let ast::Expr::IndexExpr(i) = strip_parens(e) else {
        return false;
    };
    let Some(ast::Expr::RangeExpr(r)) = i.index() else {
        return false;
    };
    use ast::RangeItem;
    let number = |e: &ast::Expr| e.syntax().text().to_string().parse::<usize>().ok();
    let start = r.start();
    let Some(end) = r
        .end()
        .filter(|_| r.op_kind() == Some(ast::RangeOp::Exclusive))
    else {
        return false;
    };
    match (&start, number(&end)) {
        (None, Some(n)) => n == len,
        (Some(s), Some(n)) => number(s).is_some_and(|s| s + len == n),
        (Some(s), None) => match end {
            ast::Expr::BinExpr(b) => {
                b.op_kind() == Some(ast::BinaryOp::ArithOp(ast::ArithOp::Add))
                    && b.lhs()
                        .is_some_and(|l| l.syntax().text() == s.syntax().text())
                    && b.rhs().and_then(|r| number(&r)) == Some(len)
            }
            _ => false,
        },
        _ => false,
    }
}

// `bytes[..4].try_into().unwrap()`
pub(super) fn method(
    cx: &mut Cx,
    m: &ast::MethodCallExpr,
    _recv_ty: &Ty,
    key: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    if !matches!(key, "Result::unwrap" | "Result::expect") {
        return None;
    }
    let ast::Expr::MethodCallExpr(conv) = strip_parens(&m.receiver()?) else {
        return None;
    };
    let source = conv.receiver()?;
    let from = cx.ty(&source);
    if method_name(&conv) != "try_into" || !matches!(from.strip_refs(), Ty::Vec(_)) {
        return None;
    }
    let len = length(cx, &conv)?;
    let mut list = expr::lower_expr(cx, &source, out);
    if !has_length(&source, len) {
        let line = cx.line(m.syntax());
        list = simple(cx, list, &from, line, out);
        push_raw(
            out,
            line,
            format!(
                "if ({}.size() != {len}) throw new RuntimeException(\"{MISMATCH}\");",
                render(&list)
            ),
        );
    }
    // The array is a copy, which only a call's argument can do without.
    let passed = m
        .syntax()
        .parent()
        .is_some_and(|p| ast::ArgList::can_cast(p.kind()));
    Some(match passed {
        true => list,
        false => Expr::New {
            ty: "ArrayList<>".into(),
            args: vec![list],
        },
    })
}
