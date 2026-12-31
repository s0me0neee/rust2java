// `f.pad(..)`, delegated `self.0.fmt(f)` calls, and which `Display` impls honour a width.

use ra_ap_hir::{Function, HasSource, Trait};
use ra_ap_syntax::ast::HasArgList;
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

use super::{Cx, expr, fmt, items, strip_parens};
use crate::jir::{Expr, Stmt, StmtKind};
use crate::ty::Ty;

// What `{:>8}` does with a user type: `write!` ignores the width, `f.pad` applies it.
pub enum Pads {
    No,
    Text,
    Number { signed: bool },
    // `f.pad("NULL")` in some arms, `n.fmt(f)` in others: the variants shown as numbers, if known.
    Any(Option<Vec<String>>),
    // `f.pad("none")` in these variants' arms, `write!` in the others.
    Arms(Vec<String>),
    // The whole impl is `self.field.fmt(f)`.
    Field(String, Ty),
    Mixed,
}

pub fn of(cx: &Cx, ty: &Ty) -> Pads {
    of_type(cx, ty, 0)
}

fn of_type(cx: &Cx, ty: &Ty, depth: u32) -> Pads {
    match ty.strip_refs() {
        Ty::Str | Ty::Char | Ty::Bool => Pads::Text,
        Ty::Int(_) | Ty::Big(_) => Pads::Number { signed: true },
        // Its precision matters too.
        Ty::F32 | Ty::F64 => Pads::Mixed,
        Ty::Adt { java, .. } if depth < 4 => match display_fn(cx, java) {
            Some(f) => of_fn(cx, &f, depth),
            None => Pads::No,
        },
        _ => Pads::Mixed,
    }
}

fn display_fn(cx: &Cx, java: &str) -> Option<ast::Fn> {
    let imp = crate::frontend::package_impls(cx.db)
        .into_iter()
        .find(|i| {
            i.trait_(cx.db).is_some_and(|t| is_fmt_trait(cx, t))
                && i.trait_(cx.db)
                    .is_some_and(|t| t.name(cx.db).as_str() == "Display")
                && matches!(cx.convert(&i.self_ty(cx.db)).strip_refs(), Ty::Adt { java: j, .. } if j == java)
        })?;
    let f = imp.items(cx.db).into_iter().find_map(|i| match i {
        ra_ap_hir::AssocItem::Function(f) => Some(f),
        _ => None,
    })?;
    cx.sema.source(f).map(|s| s.value)
}

fn is_fmt_trait(cx: &Cx, t: Trait) -> bool {
    matches!(t.name(cx.db).as_str(), "Display" | "Debug")
        && t.module(cx.db).krate(cx.db).origin(cx.db).is_lang()
}

fn of_fn(cx: &Cx, f: &ast::Fn, depth: u32) -> Pads {
    let Some(body) = f.body() else {
        return Pads::No;
    };
    let list = body.stmt_list();
    if list
        .as_ref()
        .is_some_and(|l| l.statements().next().is_none())
        && let Some(tail) = list.and_then(|l| l.tail_expr())
        && let Some((shown, _)) = delegate(cx, &tail)
        && let Some((name, ty)) = self_field(cx, &shown)
    {
        return Pads::Field(name, ty);
    }
    let mut found: Option<Pads> = None;
    let mut numbers = Vec::new();
    let (mut padded, mut plain) = (Vec::new(), Vec::new());
    for n in cx.expanded_descendants(body.syntax()) {
        let Some(e) = ast::Expr::cast(n) else {
            continue;
        };
        let here = match &e {
            ast::Expr::MethodCallExpr(m) if on_formatter(cx, m) => {
                match m.name_ref().map(|n| n.text().to_string()).as_deref() {
                    Some("pad") => Pads::Text,
                    Some("pad_integral") => {
                        let first = m.arg_list().and_then(|a| a.args().next());
                        let signed = first.is_none_or(|a| a.syntax().text() != "true");
                        Pads::Number { signed }
                    }
                    Some("width" | "precision" | "fill" | "align") => Pads::Mixed,
                    Some("alternate" | "sign_plus") => continue,
                    _ => Pads::No,
                }
            }
            _ => match delegate(cx, &e) {
                Some((shown, _)) => match of_type(cx, &cx.ty(&shown), depth + 1) {
                    Pads::Field(_, t) => of_type(cx, &t, depth + 1),
                    p => p,
                },
                None => continue,
            },
        };
        if matches!(here, Pads::Number { .. }) {
            numbers.push(arm_variants(cx, e.syntax()));
        }
        match here {
            Pads::No => plain.push(arm_variants(cx, e.syntax())),
            Pads::Text => padded.push(arm_variants(cx, e.syntax())),
            _ => {}
        }
        found = Some(match (found, here) {
            (None, p) => p,
            (Some(Pads::No), Pads::No) => Pads::No,
            (Some(Pads::Text), Pads::Text) => Pads::Text,
            (Some(Pads::Number { signed: a }), Pads::Number { signed: b }) => {
                Pads::Number { signed: a || b }
            }
            (Some(Pads::Text | Pads::Any(_)), Pads::Number { .. } | Pads::Text)
            | (Some(Pads::Number { .. }), Pads::Text) => Pads::Any(None),
            (Some(Pads::No | Pads::Arms(_)), Pads::Text)
            | (Some(Pads::Text | Pads::Arms(_)), Pads::No) => Pads::Arms(Vec::new()),
            _ => Pads::Mixed,
        });
    }
    match found {
        Some(Pads::Any(_)) => {
            let known: Option<Vec<Vec<String>>> = numbers.into_iter().collect();
            Pads::Any(known.map(|v| v.concat()))
        }
        Some(Pads::Arms(_)) => {
            let known = |v: Vec<Option<Vec<String>>>| -> Option<Vec<String>> {
                Some(v.into_iter().collect::<Option<Vec<_>>>()?.concat())
            };
            match (known(padded), known(plain)) {
                (Some(mut a), Some(b)) if a.iter().all(|v| !b.contains(v)) => {
                    a.dedup();
                    Pads::Arms(a)
                }
                _ => Pads::Mixed,
            }
        }
        p => p.unwrap_or(Pads::No),
    }
}

// The records of the `match self` arm that `node` is in.
fn arm_variants(cx: &Cx, node: &SyntaxNode) -> Option<Vec<String>> {
    // `write!(..)` is seen expanded.
    let mut around = cx.sema.ancestors_with_macros(node.clone());
    let arm = around.find_map(ast::MatchArm::cast)?;
    let scrutinee = arm.syntax().ancestors().find_map(ast::MatchExpr::cast)?;
    let text = scrutinee.expr()?.syntax().text().to_string();
    if !matches!(text.as_str(), "self" | "*self") || arm.guard().is_some() {
        return None;
    }
    let pats: Vec<ast::Pat> = match arm.pat()? {
        ast::Pat::OrPat(o) => o.pats().collect(),
        p => vec![p],
    };
    let variant = |p: ast::Pat| {
        let path = match p {
            ast::Pat::TupleStructPat(p) => p.path(),
            ast::Pat::RecordPat(p) => p.path(),
            ast::Pat::PathPat(p) => p.path(),
            _ => None,
        }?;
        match cx.sema.resolve_path(&path)? {
            ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::EnumVariant(v))
                if !crate::frontend::is_written(v.parent_enum(cx.db)) =>
            {
                Some(items::variant_java_name(cx, v))
            }
            _ => None,
        }
    };
    pats.into_iter().map(variant).collect()
}

// `self.0` / `&self.name`: the field's Java name and type, unless generic.
fn self_field(cx: &Cx, e: &ast::Expr) -> Option<(String, Ty)> {
    match strip_parens(e) {
        ast::Expr::RefExpr(r) => self_field(cx, &r.expr()?),
        ast::Expr::FieldExpr(f) if f.expr()?.syntax().text() == "self" => {
            let field = cx.sema.resolve_field(&f)?.left()?;
            let ty = cx.ty(e);
            let name = items::java_field_names(cx, &[field]).pop()?;
            (!matches!(ty.strip_refs(), Ty::Param(_) | Ty::Other(_))).then_some((name, ty))
        }
        _ => None,
    }
}

fn on_formatter(cx: &Cx, m: &ast::MethodCallExpr) -> bool {
    m.receiver().is_some_and(|r| is_formatter(&cx.ty(&r)))
}

pub fn is_formatter(ty: &Ty) -> bool {
    matches!(ty.strip_refs(), Ty::Adt { name, java, .. } if name == "Formatter" && java == "StringBuilder")
}

// `x.fmt(f)` / `fmt::Display::fmt(&x, f)`: the value shown, and whether through `Debug`.
fn delegate(cx: &Cx, e: &ast::Expr) -> Option<(ast::Expr, bool)> {
    let (shown, f, target): (ast::Expr, ast::Expr, Function) = match strip_parens(e) {
        ast::Expr::MethodCallExpr(m) if m.name_ref()?.text() == "fmt" => {
            let f = m.arg_list()?.args().next()?;
            (m.receiver()?, f, cx.sema.resolve_method_call(&m)?)
        }
        ast::Expr::CallExpr(c) => {
            let mut args = c.arg_list()?.args();
            let (shown, f) = (args.next()?, args.next()?);
            let ast::Expr::PathExpr(p) = c.expr()? else {
                return None;
            };
            let ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::Function(target)) =
                cx.sema.resolve_path(&p.path()?)?
            else {
                return None;
            };
            (shown, f, target)
        }
        _ => return None,
    };
    if !is_formatter(&cx.ty(&f)) {
        return None;
    }
    use ra_ap_hir::AsAssocItem;
    let tr = target
        .as_assoc_item(cx.db)?
        .container_or_implemented_trait(cx.db)?;
    is_fmt_trait(cx, tr).then(|| (shown, tr.name(cx.db).as_str() == "Debug"))
}

// The Formatter is the `StringBuilder` being written, so each of its writers is an `append`.
pub fn lower_write(cx: &mut Cx, e: &ast::Expr, out: &mut Vec<Stmt>) -> Option<Expr> {
    let line = cx.line(e.syntax());
    let (builder, text) = if let Some((shown, debug)) = delegate(cx, e) {
        let ty = cx.ty(&shown);
        let v = expr::lower_expr(cx, &shown, out);
        let text = match debug {
            true => fmt::debug(cx, v, &ty),
            false => fmt::display(cx, e.syntax(), v, &ty, out),
        };
        let f = match strip_parens(e) {
            ast::Expr::MethodCallExpr(m) => m.arg_list()?.args().next()?,
            ast::Expr::CallExpr(c) => c.arg_list()?.args().nth(1)?,
            _ => return None,
        };
        (expr::lower_expr(cx, &f, out), text)
    } else {
        let ast::Expr::MethodCallExpr(m) = strip_parens(e) else {
            return None;
        };
        if !on_formatter(cx, &m) {
            return None;
        }
        let name = m.name_ref()?.text().to_string();
        let args: Vec<ast::Expr> = m.arg_list()?.args().collect();
        if !matches!(
            (name.as_str(), args.len()),
            ("write_str" | "write_char" | "pad", 1) | ("pad_integral", 3)
        ) {
            return None;
        }
        let builder = expr::lower_expr(cx, &m.receiver()?, out);
        let mut texts = args
            .iter()
            .map(|a| expr::lower_expr(cx, a, out))
            .collect::<Vec<_>>();
        let text = texts.pop()?;
        // The prefix only shows under `{:#}`.
        let text = match texts.first() {
            Some(Expr::Raw(b)) if b == "true" => text,
            Some(nonneg) => {
                let sign = Expr::Ternary(
                    Box::new(nonneg.clone()),
                    Box::new(Expr::str_lit("")),
                    Box::new(Expr::str_lit("-")),
                );
                Expr::bin(sign, "+", text)
            }
            None => text,
        };
        (builder, text)
    };
    out.push(Stmt::new(
        line,
        StmtKind::Expr(Expr::call(builder, "append", vec![text])),
    ));
    Some(done(cx, e.syntax()))
}

// The writer's `fmt::Result`, which never fails: nothing where no one looks at it.
fn done(cx: &mut Cx, node: &SyntaxNode) -> Expr {
    let ignored = node.parent().is_some_and(|p| {
        ast::ExprStmt::can_cast(p.kind())
            || ast::TryExpr::can_cast(p.kind())
            || ast::LetStmt::cast(p)
                .is_some_and(|l| matches!(l.pat(), Some(ast::Pat::WildcardPat(_))))
    });
    if cx.in_display || ignored {
        return Expr::raw("null");
    }
    cx.needs_result = true;
    Expr::New {
        ty: "Ok<>".into(),
        args: vec![Expr::raw("null")],
    }
}

// `write!(f, ..)?` and friends: a `fmt::Result` that can't fail unless the file makes its own error.
pub fn cannot_fail(cx: &Cx, e: &ast::Expr) -> bool {
    let Some(ty) = cx.sema.type_of_expr(e).map(|t| t.original) else {
        return false;
    };
    let fmt_error = ty
        .type_arguments()
        .nth(1)
        .and_then(|e| e.as_adt())
        .is_some_and(|a| {
            let m = a.module(cx.db);
            a.name(cx.db).as_str() == "Error"
                && m.name(cx.db).is_some_and(|n| n.as_str() == "fmt")
                && m.krate(cx.db).origin(cx.db).is_lang()
        });
    let file = e.syntax().ancestors().last();
    fmt_error && !file.is_some_and(|f| f.text().to_string().contains("fmt::Error"))
}

// Whether `{:?}` prints a unit-only enum's variant names through the derive.
pub fn bare_debug(cx: &Cx, ty: &Ty) -> bool {
    let Ty::Adt { java, .. } = ty.strip_refs() else {
        return false;
    };
    let found = cx
        .module
        .krate(cx.db)
        .modules(cx.db)
        .iter()
        .flat_map(|m| m.declarations(cx.db))
        .any(|d| {
            matches!(d, ra_ap_hir::ModuleDef::Adt(ra_ap_hir::Adt::Enum(e))
            if items::adt_java_name(cx, e.into()) == *java && items::enum_is_plain(cx, e))
        });
    let written = crate::frontend::package_impls(cx.db).into_iter().any(|i| {
        i.trait_(cx.db)
            .is_some_and(|t| t.name(cx.db).as_str() == "Debug" && is_fmt_trait(cx, t))
            && i.source(cx.db).is_some()
            && matches!(cx.convert(&i.self_ty(cx.db)).strip_refs(), Ty::Adt { java: j, .. } if j == java)
    });
    found && !written
}
