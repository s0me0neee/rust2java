# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`rust2java`: a transpiler from Rust (1.95+, edition 2024) to readable Java 21. `DESIGN.md` is the spec
(goals, type mapping, line rules, simple mode in §22, known differences in §21). `tasks/COMMON.md` is the
brief written for parallel worker agents; its hard rules, code map and std-hook notes still apply. The
other `tasks/*.md` files are finished task briefs, kept for history.

## Commands

```sh
cargo build                                    # ra_ap_* deps build at opt-level 2; the first build is slow
./target/debug/rust2java file.rs -o /tmp/x --run    # transpile, javac, run; prints Java errors or output
./target/debug/rust2java file.rs -o -          # print the Java to stdout
./target/debug/rust2java -s file.rs -o -       # simple mode (DESIGN §22)
cargo fmt --all                                # the tree is rustfmt-clean; run before committing
```

Tests use **nextest** (`cargo nextest run`), not `cargo test`. Env-var filters still work:

```sh
CASE=coll_,fmt_ cargo nextest run --test cases --no-capture      # cases whose name contains any of these
UPDATE_EXPECTED=1 CASE=<name> cargo nextest run --test cases      # record rustc's NAME.expected / NAME.exit
SIMPLE=1 CASE=<name> cargo nextest run --test cases --no-capture  # same cases through -s
NEEDS=1 ...                                    # also run *_needs_<area>_* cases (skipped by default)
PROG=<name> cargo nextest run --test programs  # multi-file cargo projects in tests/programs/ (SIMPLE=1 too)
UPDATE_GOLDEN=1 cargo nextest run --test simple   # rewrite tests/simple/*.java golden files
cargo nextest run --test core_coverage         # every item in tests/core_api.txt must be called by some case
tests/corpus/run.sh [name ...]                 # corpus programs, rustc vs exact vs simple; needs `cargo build --release`
tasks/size.sh '<regex>' ...                    # total bytes of generated Java + regex match counts
```

- The full differential suite is slow (~1–2 min). After a change, run the affected `CASE=` prefixes plus a
  quick `tests/corpus/run.sh` over the relevant `cf_*` programs. Run the full suite only when asked.
- Run `javac`/`java` one at a time. Don't fan out JVMs in parallel: it has overwhelmed the machine before.
  If you need parallelism, cap it with `xargs -P 2`.

### Test layout

- `tests/cases/NAME.rs` (+ optional `.stdin`, recorded `.expected`/`.exit`): complete programs. `tests/cases.rs`
  transpiles them all in one call, then compiles and runs each. Stdout and exit code must match rustc exactly.
  It also reports line drift from `--line-report`. Output must be deterministic, so it can't depend on
  HashMap order. Name cases `<area>_<topic>.rs`.
- `tests/cases/simple-skip` and `simple-diffs` list the cases that `SIMPLE=1` excuses from the exit-code
  check or the stdout check.
- `tests/simple/`: golden Java for `-s`. `tests/programs/`: multi-module cargo projects. `tests/corpus/`:
  programs written without regard to what the transpiler supports (cf_/aoc_/ex_/app_/gen_/std_ …).
  They run outside `cargo test`. `tests/*_diagnostics.rs`: assert specific `unsupported` messages.
- `R2J_STD_CALLS=<file>` makes the transpiler append each std key it lowers. `core_coverage` relies on this.

## Hard rules

- **Only stdout and the exit code must match Rust.** A panic exits 101. Don't mimic Rust's mechanism when
  plain Java prints the same text. Exotic gaps (NaN text, stderr, exact panic messages) are fine; mark each
  with a one-line comment where it is accepted.
- **Line numbers**: every JIR `Stmt` carries its Rust line (`cx.line(node)`). Extra Java for one Rust line
  goes on that same line (several `Stmt`s with the same line), never on new lines.
- **Java std only.** The only generated non-std code is `Result`/`Ok`/`Err` (`src/support/Result.java`),
  `TupleN` and `Range` records, the user's own types, and the small per-file helpers in `src/support/helpers/*.java`.
  Those are pulled in via `include_str!` and emitted only when used. Adding a helper is a user decision.
  Show before/after Java when proposing one.
- **Never silently mistranslate**: unsupported constructs call `cx.unsupported(node, "what")`. The Java
  file is still written, with a `#error` first line and `UNSUPPORTED` placeholders. The run exits with 1.
- Keep Rust names (`snake_case` stays). Java keywords get a `_` suffix (`escape_keyword`).
  Shadowed locals get `_1`, `_2`.
- The ra_ap_* crates are pinned to exactly `=0.0.373`, all at the same version. Bump them deliberately and
  together.

## Architecture

Pipeline: `frontend::load` (rust-analyzer via `ra_ap_load-cargo`; a bare `.rs` is wrapped in a temp cargo
project) → `lower::lower_unit` per module (Rust syntax + `Semantics` → JIR) → `emit` (line-aware printer) →
in simple mode, `javafmt.rs` (tree-sitter-java post-pass: re-layout and syntactic cleanup), then the `javafmt` crate
(google-java-format; named `google-java-format` in `Cargo.toml`), which wraps lines at 100 columns.

- `src/frontend.rs`: the only place that loads projects. It also does `convert()` from RA types to `Ty`.
  `ra_ap_hir`/`ra_ap_syntax` are still used throughout `lower/` (`cx.sema`, `cx.db`, `ast::*`).
- `src/ty.rs`: the `Ty` model and Java type rendering (`java()`, `boxed()`). Mapping: `i8 i16 i32 u8 u16`→`int`;
  `u32 i64 u64`→`long`; `usize`→`int`, or `long` (DESIGN §6.1); `i128 u128`→`BigInteger`;
  `Vec`/slices/arrays → `List`; `Option`→`Optional`; pairs → `Map.Entry`; 3+-tuples → `TupleN`.
- `src/jir.rs`: the Java IR (`Expr`, `Stmt{line, kind}`, `Block`, `Method`, `Member`, `Class`, `JavaFile`).
  `Expr::Raw` text is opaque to later passes. That's why `javafmt` reparses the printed Java.
- `src/comments.rs`: Rust comments as Java ones, with the lines of the items they belong to. In simple mode the printer
  holds an item's comments back until the item itself is printed.
- `src/report.rs`: prints errors and warnings with `ariadne`. `cx.unsupported`/`unsupported_help`/`error` add errors;
  `cx.warn` returns the `Diag`, to set its `label`, `help` or a second place (`also`). `lower/warnings.rs` looks for
  Rust that becomes Java with other output or speed.
- `src/mode.rs`: process-wide `simple()`/`throws()` flags. They are global because `Ty::java()` and the
  printers have no `Cx`. `src/tuples.rs` is a per-file registry of named tuple records, used in simple mode.
- `src/lower/mod.rs`: `Cx` holds `ty(e)`, `pat_ty(p)`, `line(node)`, `declare`/`lookup`/`fresh`,
  `unsupported`, `import`, plus file-level needs like `needs_result`.
- `lower/expr.rs`: `lower_expr(cx, e, out)`. `out` collects hoisted statements that run before the current
  one, on the same line.
- `lower/stmt.rs`: `lower_to_dest(cx, e, &Dest, out)` lowers an expression in statement context
  (`Dest::{Discard, Return, Assign, Yield}`). Blocks, `if`, `match` and `loop` that can't be Java
  expressions go through here.
- `lower/items.rs`: items and class spans. A type's Java body runs from its `struct`/`enum` line to its
  last `impl`'s closing brace. The enum/struct **representation contract** shared with `pat.rs` is a
  comment block near the end of the file.
- `lower/pat.rs`: patterns, `match`, `if let`, `?`. `lower/iter.rs`: `for`, ranges, iterator chains →
  streams. `lower/fmt.rs` and `macros.rs`: format strings and std macros. `lower/calls.rs`: call routing;
  `std_fn_key` makes the keys such as `str::split_once`.
- `lower/ranges.rs`: a Rust range is a `Ty::Range` record when it is kept as a value and a `Ty::Iter` where Rust iterates it;
  `iterated` decides from the context, and `cx.ty` / `lower_expr` follow it.
- `lower/conversions.rs`: the Java method name of each `From` / `TryFrom` impl. Call sites must ask `conversions::name`,
  not write `from`: sources with one Java type (`i32` and `u8`) can't overload.
- `lower/wide/`: decides which `usize`/`isize` values are Java `long`s, once, over all files, before lowering.
  `walk.rs` links what flows where, `std_calls.rs` knows the std methods, `solve.rs` picks the widths. Lowering
  must ask `cx.ty`/`local_ty`/`field_ty`/`param_ty`/`ret_ty_of`, not `cx.convert`, or it sees the plain `int`.
- Integers (`std_map/num.rs`): types up to 32 bits always hold their true value; `u64` and a wrapped `usize`
  (`Int::wraps()`) are bit patterns that need the unsigned Java methods. Every result that can leave its type's
  range goes through `fit`; `plain_cut` decides whether plain `+ - *` do (exact mode only).
  `tests/cases/num_ops_<type>.rs` runs about 100 operations per type over boundary values.
- `lower/std_map/mod.rs`: std dispatch (`lower_std_fn_call`/`lower_std_method`/`lower_std_path`/
  `lower_std_ctor`) and shared helpers. Each area file (`text`, `num`, `option`, `coll`, `io`, `mem`, `ptr`,
  `sync`, `fs`, `big`, `arrays`) has a `fn_call` and a `method` hook. The dispatcher tries them first. To add std
  support, extend the area's hook and return `None`, without lowering anything, when the key isn't yours.
  `lower/eval_order.rs` may run a hook a second time with its operands in locals, when their Java would
  otherwise run twice, out of order, or only sometimes.
- Cells and guards (`std_map/ptr.rs`, `slots.rs`, DESIGN §8): a `Cell`/`RefCell`/`Mutex` of a value Java can't
  change in place (`is_mut_ref_cell_ty`) is a one-element array, except as a bare struct field. A `let` or
  pattern that binds a guard must name that array or field; a copy would lose the write.
- Simple-mode-only lowering: `lower/throws.rs` (Result as exceptions, decided per file by a pre-pass),
  `mutret.rs` (`&mut` primitive params become return values), `builders.rs` (`&mut String` →
  `StringBuilder`), `tuples.rs` (named tuple records). Mode checks belong at these choke points, not
  scattered through general lowering.
- Threads (`std_map/sync.rs`, `support/helpers/thread_helpers.java`): real Java threads under one global
  lock, released only while a thread blocks. Channel disconnection works by counting live `Sender`s. A
  `Sender` the count can't track (for example, one stored in a struct field) gets a diagnostic.

## Style

- Comments: one line max, and they say *why*. No `///` docs. Generated Java should read as hand-written,
  with no needless temps, casts, or `String.valueOf` wrappers.
- `// ` comments are allowed in `src/support/helpers/*.java`. `file_helper` strips them line by line. The files keep
  google-java-format layout: `UPDATE_HELPERS=1 cargo nextest run helpers_are_formatted` rewrites them.
