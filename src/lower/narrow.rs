// `5` as a `u16`, `i16` or `i8`: Java narrows an int constant only when it's assigned, so
// `Some(5)` needs `Optional.of((short) 5)`.

use ra_ap_syntax::{AstNode, ast};

use super::{Cx, expr, strip_parens};
use crate::jir::Expr;
use crate::ty::{Int, Ty};

pub fn literal(cx: &Cx, e: &ast::Expr, v: Expr) -> Expr {
    let ty = cx.ty(e);
    let Ty::Int(i @ (Int::I8 | Int::I16 | Int::U16)) = ty.strip_refs() else {
        return v;
    };
    // `(short) 65535` has its cast already.
    let done = matches!(&v, Expr::Raw(s) if s.starts_with('('));
    match !done && needs_cast(cx, e) {
        true => Expr::Cast(i.java().into(), Box::new(v)),
        false => v,
    }
}

fn is_primitive(cx: &Cx, e: &ast::Expr) -> bool {
    matches!(
        cx.ty(e).strip_refs(),
        Ty::Int(_) | Ty::Big(_) | Ty::F32 | Ty::F64 | Ty::Char
    )
}

fn needs_cast(cx: &Cx, e: &ast::Expr) -> bool {
    let mut node = e.syntax().clone();
    while let Some(parent) = node.parent() {
        if let Some(b) = ast::BinExpr::cast(parent.clone()) {
            // `list[i] = 5` is a `set` call, `x = 5` an assignment.
            return b.op_kind() == Some(ast::BinaryOp::Assignment { op: None })
                && !b.lhs().is_some_and(|l| {
                    matches!(
                        strip_parens(&l),
                        ast::Expr::PathExpr(_) | ast::Expr::FieldExpr(_)
                    )
                });
        }
        if ast::ArrayExpr::can_cast(parent.kind())
            || ast::TupleExpr::can_cast(parent.kind())
            || ast::RecordExprField::can_cast(parent.kind())
            || ast::ClosureExpr::can_cast(parent.kind())
        {
            return true;
        }
        if ast::ArgList::can_cast(parent.kind()) {
            let call = parent.parent();
            // `x.max(5)` is arithmetic.
            return !call
                .and_then(ast::MethodCallExpr::cast)
                .and_then(|m| m.receiver())
                .is_some_and(|r| is_primitive(cx, &r));
        }
        if ast::ReturnExpr::can_cast(parent.kind()) {
            return parent
                .ancestors()
                .find(|n| ast::Fn::can_cast(n.kind()) || ast::ClosureExpr::can_cast(n.kind()))
                .is_some_and(|f| ast::ClosureExpr::can_cast(f.kind()));
        }
        if let Some(i) = ast::IfExpr::cast(parent.clone()) {
            // It may become `c ? 5 : 6`, which is an int.
            if expr::is_simple_if(&i) {
                return true;
            }
        }
        // `map.get(&1)`
        let through = ast::ParenExpr::can_cast(parent.kind())
            || ast::RefExpr::can_cast(parent.kind())
            || ast::IfExpr::can_cast(parent.kind())
            || ast::BlockExpr::can_cast(parent.kind())
            || ast::StmtList::can_cast(parent.kind())
            || ast::MatchArm::can_cast(parent.kind())
            || ast::MatchArmList::can_cast(parent.kind())
            || ast::MatchExpr::can_cast(parent.kind());
        if !through {
            return false;
        }
        node = parent;
    }
    false
}
