// `impl Add for M`, `impl Add<&M> for M`, `impl Add for &M`: one Java method. References are
// erased, so only one of such impls is lowered: the one the others call.

use ra_ap_hir::{Function, Impl};
use ra_ap_syntax::{AstNode, ast};

use super::{Cx, items};

fn erased_trait(name: &str) -> bool {
    let op = name.strip_suffix("Assign").unwrap_or(name);
    matches!(
        op,
        "Add" | "Sub" | "Mul" | "Div" | "Rem" | "BitAnd" | "BitOr" | "BitXor" | "Shl" | "Shr"
    ) || matches!(
        name,
        "Neg" | "Not" | "Sum" | "Product" | "Extend" | "FromIterator" | "PartialEq" | "PartialOrd"
    )
}

// Trait, `Self` and arguments as Java sees them; `None` for traits that are never erased together.
fn signature(cx: &mut Cx, imp: &ast::Impl) -> Option<String> {
    use ast::HasGenericArgs;
    let tr = items::impl_trait(cx, imp)?;
    if tr.module(cx.db).krate(cx.db).origin(cx.db).is_local() {
        return None;
    }
    let name = tr.name(cx.db).as_str().to_string();
    if !erased_trait(&name) {
        return None;
    }
    let me = cx.type_ref(&imp.self_ty()?).strip_refs().java();
    let ast::Type::PathType(pt) = imp.trait_()? else {
        return None;
    };
    let arg = pt
        .path()?
        .segment()?
        .generic_arg_list()
        .and_then(|l| {
            l.generic_args().find_map(|a| match a {
                ast::GenericArg::TypeArg(t) => t.ty(),
                _ => None,
            })
        })
        .map(|t| cx.type_ref(&t).strip_refs().java());
    let arg = arg.unwrap_or_else(|| me.clone());
    Some(format!("{name} {me} {arg}"))
}

fn calls_one_of(cx: &Cx, imp: &ast::Impl, summing: bool, others: &[Impl]) -> bool {
    let hit = |f: Option<Function>| {
        use ra_ap_hir::{AsAssocItem, AssocItemContainer};
        let c = f
            .and_then(|f| f.as_assoc_item(cx.db))
            .map(|a| a.container(cx.db));
        matches!(c, Some(AssocItemContainer::Impl(i)) if others.contains(&i))
    };
    cx.expanded_descendants(imp.syntax()).into_iter().any(|n| {
        match ast::Expr::cast(n) {
            Some(ast::Expr::BinExpr(b)) => hit(cx.sema.resolve_bin_expr(&b)),
            Some(ast::Expr::PrefixExpr(p)) => hit(cx.sema.resolve_prefix_expr(&p)),
            // `iter.copied().sum()` goes to the by-value `Sum`.
            Some(ast::Expr::MethodCallExpr(m)) => {
                let name = super::iter::method_name(&m);
                hit(cx.sema.resolve_method_call(&m))
                    || summing && matches!(name.as_str(), "sum" | "product")
            }
            Some(ast::Expr::CallExpr(c)) => match c.expr() {
                Some(ast::Expr::PathExpr(p)) => {
                    match p.path().and_then(|p| cx.sema.resolve_path(&p)) {
                        Some(ra_ap_hir::PathResolution::Def(ra_ap_hir::ModuleDef::Function(f))) => {
                            hit(Some(f))
                        }
                        _ => false,
                    }
                }
                _ => false,
            },
            _ => false,
        }
    })
}

pub fn drop_forwarders<'a>(cx: &mut Cx, impls: Vec<&'a ast::Impl>) -> Vec<&'a ast::Impl> {
    let keys: Vec<Option<String>> = impls.iter().map(|i| signature(cx, i)).collect();
    let mut keep = vec![true; impls.len()];
    for i in 0..impls.len() {
        let Some(k) = &keys[i] else { continue };
        let group: Vec<usize> = (0..impls.len())
            .filter(|&j| keys[j].as_ref() == Some(k))
            .collect();
        if group.len() < 2 || group[0] != i {
            continue;
        }
        let all: Vec<Impl> = group
            .iter()
            .filter_map(|&j| cx.sema.to_impl_def(impls[j]))
            .collect();
        let summing = k.starts_with("Sum ") || k.starts_with("Product ");
        let real = group
            .iter()
            .copied()
            .find(|&j| !calls_one_of(cx, impls[j], summing, &all))
            .unwrap_or(i);
        for j in group {
            keep[j] = j == real;
            if j != real {
                let def = cx.sema.to_impl_def(impls[j]);
                cx.forwarders.extend(def);
            }
        }
    }
    let mut keep = keep.into_iter();
    impls
        .into_iter()
        .filter(|_| keep.next().unwrap_or(true))
        .collect()
}
