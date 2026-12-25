// The files of one crate share one global lock, one stdin reader and one `args`. In a crate of
// several files the lock lives in `ThreadHelpers.java` and the other two in `Main`.

use ra_ap_hir::{HasCrate, ModuleDef, PathResolution};
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

use super::Cx;

#[derive(Default)]
pub struct Shared {
    // The package, when the crate has several files.
    pub package: Option<String>,
    pub threads: bool,
    pub stdin: bool,
    pub args: bool,
}

pub fn analyze(cx: &Cx, files: &[SyntaxNode], package: Option<String>) -> Shared {
    let mut shared = Shared {
        package,
        ..Shared::default()
    };
    for path in files
        .iter()
        .flat_map(|f| cx.expanded_descendants(f))
        .filter_map(ast::Path::cast)
    {
        let Some(name) = path.segment().and_then(|s| s.name_ref()) else {
            continue;
        };
        let name = name.text().to_string();
        let flag = match name.as_str() {
            "spawn" | "scope" | "channel" | "sync_channel" | "Builder" | "Condvar" | "Barrier" => {
                &mut shared.threads
            }
            "stdin" => &mut shared.stdin,
            "args" | "args_os" => &mut shared.args,
            _ => continue,
        };
        *flag |= is_std(cx, &path);
    }
    shared
}

fn is_std(cx: &Cx, path: &ast::Path) -> bool {
    let krate = match cx.sema.resolve_path(path) {
        Some(PathResolution::Def(ModuleDef::Function(f))) => f.krate(cx.db),
        Some(PathResolution::Def(ModuleDef::Adt(a))) => a.krate(cx.db),
        _ => return false,
    };
    krate.origin(cx.db).is_lang()
}

// `STDIN` / `ARGS` of `Main`, seen from another file.
pub fn import_from_main(cx: &mut Cx, name: &str) {
    if let Some(package) = &cx.shared.package {
        let import = format!("static {package}.Main.{name}");
        cx.import(&import);
    }
}
