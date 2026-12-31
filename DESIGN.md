# rust2java — Design

A source-to-source transpiler that turns Rust (1.95+, edition 2021/2024) into readable Java 21. Each Rust construct becomes one Java construct, and each Rust statement lands on the same line number in the Java file.

---

## 1. Goals and non-goals

### Goals (in priority order)

1. **Same program output.** A transpiled program prints the same **stdout** as the Rust program on the same input and exits with the same code. A panic exits with 101.
2. **Line correspondence.** A Rust statement on line *L* of `foo.rs` is emitted on line *L* of `Foo.java`. Where that can't be done, the drift stays local and is reported (§4).
3. **Readable, plain Java.** The output uses the **Java standard library** (`java.util`, `java.util.stream`, `java.nio.file`). Names are kept exactly as written in Rust. When Java has no direct equivalent, the fallback is a stream pipeline. There is **no helper library**. The non-std code emitted is a `Result` type, records for tuples with 3+ elements, and a few small per-file static helpers where std has no one-line form, each only when the program needs it (§13).
4. **std first.** Cover the parts of Rust's `std` that light programs use (§14). External crates are out of scope for now.

### Assumptions

- The input already compiles and runs under `rustc` ≥ 1.95. The transpiler does no borrow checking or validation of its own and never needs to reason about invalid code.
- There are **two modes**. The default (exact) mode is everything in this document up to §21. `-s` (simple mode, planned in §22) trades exact behavior for Java a person would write.

### Non-goals

- Rust's integer type names. Several Rust types share a Java type (§6.1), but operations give Rust's numbers, apart from the gaps in §21.
- Memory layout, allocation, and `Drop` timing. Constant-factor performance is not a goal, but the Java must not be asymptotically slower than the Rust (§12.1): competitive-programming input must still finish in time.
- `unsafe`, raw pointers, FFI, `async`, `static mut`, `catch_unwind`, proc macros other than std derives, and external crates.
- `HashMap`/`HashSet` iteration order. Rust randomises it per run, so programs whose output depends on it are already nondeterministic.
- Byte-exact stderr. Only the panic exit code (101) is guaranteed. The panic message text is best-effort; Java exceptions keep their Java messages.

---

## 2. Usage and output

```
rust2java <cargo project dir | file.rs ...> [-o dir | file.java | -] [-q] [-s] [--run [-- program args]]
```

`-s` / `--simple` switches to simple mode (§22, planned).

A bare `file.rs` is wrapped in a temporary cargo project so the frontend can load it. `-o` defaults to the
current directory; `-o Foo.java` names the file (one program only), `-o -` prints the Java to stdout (single-file
programs only). `--run` exits with the program's exit code and passes everything after `--` to it.

A crate that is one source file (every `.rs` input) becomes one Java file: `<dir>/<name>.java`, holding a
package-private `final class Main` with no package line, plus `Result`/`Ok`/`Err` appended after the
class when the program uses Result (§13). Run it with `java <name>.java`, or `--run` (classes go to a temp dir). The hidden
`--line-report` flag also writes `<dir>/<name>.lines.json` (statement line-match report, for the tests).

A cargo project with several module files keeps one class per module in a package:

```
out/src/<crate>/Main.java       from src/main.rs
out/src/<crate>/Geometry.java   from src/geometry.rs (mod geometry)
out/src/<crate>/Result.java     only if the program uses Result (§13)
```

A project with a `lib.rs` too: each program's package also holds the libraries it uses, a library's root being named after its crate (`geo_tools` → `GeoTools.java`). `tests/` and `benches/` targets are skipped.

To build and run that: `javac -d out/classes $(fd -e java . out/src) && java -cp out/classes <crate>.Main`. `--run` does both.

---

## 3. Architecture

```
Rust source (cargo project)
   │  ra_ap_load-cargo  (std types come from the rust-src component)
   ▼
Frontend ─ lossless syntax tree: comments, exact line/col
         ─ Semantics: type of every expr/pattern, resolved paths & method calls,
                      macro expansions, trait impls
   │  lower/*  — one lowering fn per Rust construct; std calls via std_map/* hooks
   │             (renaming, cells, hoisting, idioms and imports happen here, §3.3)
   ▼
JIR  (Java-shaped AST; every stmt carries `line`)
   ▼
Line-aware printer (emit.rs) → .java files + lines.json
   │  simple mode only: javafmt.rs, a tree-sitter-java post-pass (§22.6)
   ▼
re-laid-out .java
```

### 3.1 Frontend: rust-analyzer as a library (`ra_ap_*`)

`syn` has no type information, and Rust method calls can't be translated without types: `x.len()` means something different on a `Vec`, a `String` and a `HashMap`. `rustc_private` has exact types, but it requires a pinned nightly and only exposes code after `println!`, `for` and `?` have been desugared. rust-analyzer combines a lossless syntax tree that keeps macro calls intact with a semantic layer (`Semantics::type_of_expr`, `resolve_method_call`, `resolve_path`, `expand`), and it runs on stable.

- **Version.** Pin every `ra_ap_*` crate to the same exact version (`=0.0.N`), choosing a release from after Rust 1.95 so the parser and type checker understand 1.95+ syntax (let chains and edition 2024 rules). Bump the pin deliberately whenever newer Rust syntax needs to be supported. The pin is 0.0.373: older releases can't type an overloaded `==` against a Rust 1.102 sysroot, which renamed `PartialEq`'s lang item.
- **Loading and types.** `src/frontend.rs` loads the project and converts RA types into `Ty` (`convert()`). There is no façade: the lowering code uses `ra_ap_hir::Semantics` and `ra_ap_syntax::ast` directly through `Cx` (`cx.sema`, `cx.db`, `cx.ty(e)`), so an ra upgrade can touch `lower/` too.
- **Unknown types.** If the frontend reports `{unknown}`, emit a diagnostic and stop. Never guess.

### 3.2 JIR (Java IR)

A small Java AST. It exists only for emitting code, not for analysing it.

```rust
// src/jir.rs
struct Stmt { line: u32, kind: StmtKind }
enum StmtKind { Local, Expr, If, While, For, ForEach, Switch, Return, Break, Continue, Throw, Try, Block, Labeled, Raw }
enum Expr { Raw, Name, Field, Call, New, Unary, Binary, Assign, Ternary, Cast, Lambda, InstanceOf, Switch }
enum Member { Field { line, text }, Method(Method), Class(Class), Raw { line, text } }
struct Class { .. }  struct JavaFile { .. }
```

`Expr::Raw` / `StmtKind::Raw` hold already-rendered Java (literals, method refs, generated helpers). Later code can't see into them, which is why the simple-mode cleanup reparses the printed text (§22.6).

### 3.3 Done during lowering

There are no separate JIR passes; each step happens while lowering:

1. **Shadow rename.** `Cx::declare` gives `let x = …; let x = …;` in the same Java method the names `x`, then `x_1`. This is the only renaming besides keyword escapes.
2. **Cell-boxing.** At each `let`, `Cx::binding_needs_cell` scans the function for `&mut` borrows and closure captures of the binding and boxes it in a mutable cell if needed (§8).
3. **Hoisting.** A block, `if`, `match` or `loop` that can't be a Java expression is lowered into statements that assign to a destination variable (`stmt::lower_to_dest`, §9). Temporaries go into the `out` list and are printed on the same line.
4. **Idioms.** Recognised at the lowering site of the construct (§9, §11.1). The generic lowering is always correct on its own.
5. **Imports.** `cx.import(..)` records what the file needs; line 1 prints them.

---

## 4. Line preservation

### 4.1 Printer

The printer tracks `cur_line`. For each node tagged `line`:

- `line > cur_line`: it emits newlines until `cur_line == line`.
- `line <= cur_line`: it emits the node on the current line. Java allows several statements on one line, so when Java needs more code than Rust, the extra goes sideways and lines further down are not shifted.

Closing braces go on the Rust closing brace's line. Chained method calls and argument lists that span several lines in Rust keep their line breaks. Long Java lines are accepted.

### 4.2 Fixed placements

| Rust | Java |
|---|---|
| line 1 | `import java.util.*; import java.util.stream.*; final class Main {` (followed by whatever Rust line 1 contains; multi-module crates add `package <crate>;` and `public`) |
| `use …;` | blank line. Imports are emitted on line 1. |
| `#[derive(…)]` and other attributes | blank line. Derived methods are emitted on the type's closing-brace line (§7.2). |
| comments (`//`, `/* */`) | copied to the same line. `\u` becomes `\\u`, which Java would otherwise read as an escape, and a nested `*/` becomes `* /` |
| doc comments (`///`, `//!`, `/** */`) | plain comments (`//`, `/* */`) on the same line, not Javadoc |
| `fn main()` | `static void main() {…}`. The Java entry point (§9.3), any file-level fields it needs (`ARGS`, `STDIN`), and the class's closing `}` are appended to the last line of the file. |

### 4.3 Item placement

Java requires methods inside their class body, while Rust lets `impl` blocks appear anywhere. A type's Java body therefore spans from its `struct`/`enum` line to the closing brace of its last `impl` in the same file. Inside that span, the struct's own closing brace and the `impl X {` header lines become blank lines. The usual layout (`struct S`, `impl S`, `impl Trait for S`, then the next type) has **zero drift**. An unrelated item inside a span moves to just after it, and trait impls in other files move into the type's file. Both moves are recorded in `lines.json`.

### 4.4 Measuring

The test harness reports, for every Rust statement, whether it landed on its exact line, plus the maximum drift. **Target: ≥ 95% of statements on their exact line.**

---

## 5. Mapping principles

1. **Java std directly** when the semantics already match: `ArrayList.add`, `HashMap.put`, `String.startsWith`, `Math.max`.
2. **Java std with an adapter** when only the shape differs: `Optional.ofNullable(m.get(k))`, `s.split(Pattern.quote(sep), -1)`.
3. **Stream pipeline** when Java has no single method for it: iterator adaptors, `windows`, `chunks`, `filter_map`, `position`.
4. **Inline statements** when steps 1–3 would evaluate an operand twice or let a checked exception escape. The operand goes into a hoisted temporary, or the call into a one-line `try`/`catch`, on the same Rust line.
5. **Generated types** only where Java std has no equivalent *type*: `Result`, tuples with 3+ elements, and functional interfaces with 3+ parameters (§13). Helper functions are a last resort: small per-file statics for what has no one-line std form (§13).

**Names.** Every identifier is kept exactly as written (`snake_case` stays `snake_case`). Exceptions:
- Java keywords get a `_` suffix (`new` → `new_`, `default` → `default_`, `final` → `final_`).
- Shadowed bindings get `_1`, `_2`, ….
- Module files become PascalCase class names, because Java requires a class per file (`geometry.rs` → `Geometry`).
- `Display::fmt` becomes `toString()` so it plugs into Java's string conversion (§7.3).

---

## 6. Type mapping

| Rust | Java |
|---|---|
| `i8`, `i16`, `i32`, `u8`, `u16` | `int` |
| `u32`, `i64` | `long` |
| `u64` | `long` holding the same 64 bits, with Java's unsigned divide, compare and print (§6.1) |
| `usize`, `isize` | `int` for indexes and lengths, `long` otherwise (§6.1) |
| `i128`/`u128` | `java.math.BigInteger` (`Ty::Big`); exact mode wraps results back into 128 bits like `rustc -O` |
| `f32`/`f64` | `float`/`double` |
| `bool` | `boolean` |
| `char` | `char` (characters outside the BMP are unsupported) |
| `&str`, `String`, `Box<str>` | `String` |
| `()` | `void` (`Void` in generic positions) |
| `Vec<T>`, `[T; N]`, `&[T]`, `&mut [T]` | `List<T>`, constructed as `ArrayList`. Sub-slices are `subList` views. |
| `HashMap`/`HashSet` | `HashMap`/`HashSet` |
| `BTreeMap`/`BTreeSet` | `TreeMap`/`TreeSet` |
| `VecDeque<T>` | `ArrayDeque<T>` |
| `BinaryHeap<T>` | `PriorityQueue<T>(Comparator.reverseOrder())`; for `BinaryHeap<Reverse<T>>`, natural order with the `Reverse` wrapper dropped. A `Reverse` inside a tuple (`(usize, Reverse<&str>)`, from the let type or the mapped value) reverses that field's comparator. |
| `Option<T>` | `Optional<T>` |
| `Result<T, E>` | generated `Result<T, E>`: a sealed interface with records `Ok(T value)` and `Err(E error)` (§13). Java has no equivalent. |
| `Range<T>`, `RangeInclusive<T>` kept as a value | the record `Range<T>(T start, T end)` / `RangeInclusive<T>` (§13), when a range is stored, passed or returned. One that Rust only iterates stays a loop or a stream. |
| pairs `(A, B)` | `Map.Entry<A, B>`, built with `Map.entry(a, b)`. `t.0` and `t.1` become `getKey()` and `getValue()`. This also lines up with map iteration, which already yields entries. |
| tuples `(A, B, C, …)` | a generated `record Tuple3<A, B, C>(A _0, B _1, C _2)`, emitted only for the arities the program uses |
| `Box<T>`, `Rc<T>`, `Arc<T>` | `T` |
| `Weak<T>` | `T` as well: `Rc::downgrade(&r)` is `r`, `w.upgrade()` is `Optional.ofNullable(w)` (empty only for `Weak::new()`). The GC keeps the target alive, so Rust's dropped-target `None` is never observed. |
| `RefCell<T>`, `Cell<T>`, `Mutex<T>`, `RwLock<T>` | `T`, or a one-element array cell (§8). `borrow()`, `borrow_mut()` and `lock()` disappear. |
| `&T`, `&mut T` | `T`, or a cell when `&mut` points at a primitive or `String` (§8) |
| `std::cmp::Ordering` | `int` from `compare`/`compareTo`. `Less`/`Equal`/`Greater` become `< 0`, `== 0`, `> 0`, and `match` on it becomes an `if` chain. |
| closures, `fn` pointers, `impl Fn`, `Box<dyn Fn>` | `java.util.function` interfaces (`Function`, `BiFunction`, `Supplier`, `Consumer`, `BiConsumer`, `Predicate`, `IntBinaryOperator`, `Runnable`, …). Higher arities use a generated `@FunctionalInterface`. |
| `dyn Trait`, `impl Trait` | the trait's interface, or a type parameter |

### 6.1 Integers

- **The Java type holds every value of the Rust type.** `int` covers the types up to 32 bits except `u32`, which needs a `long`; the 128-bit types are `BigInteger`. No value of these is ever stored as a negative stand-in.
- **`u64` is a `long` with the same 64 bits.** Java's `+ - * <<` and bit operators give Rust's bits already. Division, `%`, comparison, printing and parsing go through `Long.divideUnsigned`, `remainderUnsigned`, `compareUnsigned`, `toUnsignedString` and `parseUnsignedLong`. By a power of two they are `n & 7` and `n >>> 3`. `BigInteger` would be exact too, but it was 5 to 20 times slower on hashing and modular arithmetic.
- **Results are cut back to the type's width**: `(a + b) & 0xFF` for `u8`, `& 0xFFFF` for `u16`, `& 0xFFFFFFFFL` for `u32`, `(int) (byte) v` and `(int) (short) v` for `i8` and `i16`. `i32` and `i64` need nothing.
  - Exact mode cuts plain `+ - *` as well, like `rustc -O`. A `count += 1` on a `u32` isn't cut: that takes four billion steps.
  - Simple mode leaves plain `+ - *` uncut, because Rust's debug build panics where it would matter. `wrapping_*`, `<<`, `!`, `as` and `Wrapping<T>` drop bits on purpose, so both modes cut them.
  - 128-bit results go through the `i128`/`u128` helpers in the same places.
- **64-bit `usize` values.** Rust's `usize` is 64-bit, Java's index type is `int`. A `usize`/`isize` that is multiplied or summed (`*`, `<<`, `pow`, `sum()`, `product()`, `+=` of a non-literal), read from input, cast from a wider type, or starts as a literal no `int` holds, is a `long`. So is everything it flows into: locals, parameters, returns, fields, tuple parts, container elements, cells and atomics, closure arguments, trait constants and associated types, across files. Whatever is used as an index, a length, a count or a loop bound stays `int`.
  - `long area(int w, int h) { return (long) w * h; }`, `ans += (long) v.get(i) * v.get(i);`, `List<Long> size`, `mapToLong(..).sum()`.
  - A `long` that has to be an index is cast there: `v.get((int) (h % v.size()))`.
  - `len * 2` and products of small literals stay `int`, unless they land in a `long`.
  - `hash as usize` is a `long` where all its bits count (divided, compared, printed, shifted by 32 or more). Where only the low bits are used, as in `(hash as usize) & mask` for an index, it's an `int`.
  - A `long` that may use all 64 bits (`hash as usize`, `!x`, `wrapping_mul`) gets the unsigned methods of `u64`.
  - An `int` that may have wrapped below zero is checked for it: `let nr = (r as i32 + dr) as usize; nr < rows` is `nr >= 0 && nr < rows`, and `-1` stands for `usize::MAX`.
  - As a count, one that wrapped is past every length, so `v.iter().take(r.wrapping_sub(1))` is `limit((r - 1) & Integer.MAX_VALUE)`. The same goes for `skip`, `nth`, `truncate`, `len.min(i)` and the ends of a range.
  - `usize::MAX` that only means "none yet" (compared with `==`, or replaced by smaller values) is `Integer.MAX_VALUE` or `Long.MAX_VALUE`. Where it's printed or computed with, it's the real one: `-1L`, shown with `toUnsignedString`.
  - A `usize` known to be past 2^31 and still used as an index or length gets a warning (§16).
  - One analysis over the whole program decides this before any file is lowered (`lower/wide/`). A value it can't follow stays `int`; §21 lists those.
- Division and remainder truncate the same way in both languages. Dividing by zero throws `ArithmeticException`, which becomes a panic with exit code 101.
- `as` casts cut or extend like Rust's: `x as u8` is `x & 0xFF`, `x as i8` is `(int) (byte) x`, `x as u32` is `x & 0xFFFFFFFFL`. Casting a float to an integer saturates in both languages, with NaN → 0. Byte literals `b'a'` become `'a'`.
- Methods map to `Math`, `Integer` and `Long`:

  | Rust | Java |
  |---|---|
  | `abs`, `min`, `max` | `Math.abs`, `Math.min`, `Math.max` |
  | `pow` | `x * x` and `x * x * x` for the exponents 2 and 3; folded when both operands are literals; else `BigInteger.valueOf(a).pow(b).intValue()` (`longValue()`), which wraps like Rust. Simple mode keeps `(int) Math.pow(a, b)` for 32-bit types |
  | `rem_euclid` | `Math.floorMod(a, Math.abs(b))` |
  | `count_ones`, `leading_zeros`, `trailing_zeros` | `Integer.bitCount`, `Integer.numberOfLeadingZeros`, `Integer.numberOfTrailingZeros`, adjusted to the Rust type's width; the `Long` versions for 64 bits |
  | `checked_sub` on unsigned, `checked_div` | `a >= b ? Optional.of(a - b) : Optional.empty()`, `b != 0 ? Optional.of(a / b) : Optional.empty()` |
  | `checked_add`, `checked_mul` | a range check where the `int` or `long` can't overflow (`a + b <= 255 ? Optional.of(a + b) : Optional.empty()`), else `Math.addExact`/`multiplyExact` in a one-line `try`/`catch (ArithmeticException)` |
  | `wrapping_*` | plain operators, cut to the type's width |
  | `saturating_sub` on unsigned, `saturating_add` | `Math.max(a - b, 0)`, `(int) Math.min((long) a + b, Integer.MAX_VALUE)` |
  | `i32::MAX`, `u32::MAX`, `u64::MAX` | `Integer.MAX_VALUE`, `4294967295L`, `-1L` |

- Numeric literal suffixes are dropped. `1_000` stays `1_000`, because Java also allows underscores in number literals.

### 6.2 Strings and chars

- Strings are Java `String`, and lengths and indices are Java `char` positions. That's identical to Rust's byte offsets for ASCII; other text is best-effort.
- **Mutation.** A Java `String` is immutable, so mutating methods become assignments to the place: `s.push_str(t)` → `s += t;`, `s.push(c)` → `s += c;`, `s.clear()` → `s = "";`, `s.insert(i, c)` → `s = s.substring(0, i) + c + s.substring(i);`. A `&mut String` parameter is a cell (§8).

| Rust | Java |
|---|---|
| `len`, `is_empty` | `length()`, `isEmpty()` |
| `&s[a..b]`, `&s[a..]` | `substring(a, b)`, `substring(a)` |
| `contains`, `starts_with`, `ends_with`, `find(str)`, `replace`, `repeat` | `contains`, `startsWith`, `endsWith`, `indexOf` wrapped as `Optional` (−1 → empty), `replace`, `repeat` |
| `trim`, `trim_start`, `trim_end` | `strip`, `stripLeading`, `stripTrailing` |
| `to_uppercase`, `to_lowercase` | `toUpperCase(Locale.ROOT)`, `toLowerCase(Locale.ROOT)` |
| `split(sep)` | `Arrays.stream(s.split(Pattern.quote(sep), -1))`. The `-1` keeps trailing empty strings, like Rust. |
| `split_whitespace` | `Arrays.stream(s.strip().split("\\s+")).filter(w -> !w.isEmpty())` |
| `lines` | `s.lines()` (a Java 11 `Stream<String>`) |
| `chars` | `s.chars().mapToObj(c -> (char) c)`. `for c in s.chars()` → `for (char c : s.toCharArray())` |
| `bytes`, `as_bytes()[i]` | `s.chars()`, `s.charAt(i)` (the same values for ASCII, since `u8` is `int`) |
| `char_indices` | `IntStream.range(0, s.length()).mapToObj(i -> Map.entry(i, s.charAt(i)))` |
| `parse::<T>()` | `.unwrap()`, `.expect()` and `?` become a direct call: `Integer.parseInt(s)`, `Double.parseDouble(s)`. When the `Result` is actually used, the call is wrapped in a one-line `try { r = new Ok<>(Integer.parseInt(s)); } catch (NumberFormatException e) { r = new Err<>(e); }` |
| `to_string`, `to_owned`, `String::from`, `into` | `s` for strings; `String.valueOf(x)` for numbers and `char`; `x.toString()` for `Display` types; the float form from §10 for floats |
| `==`, `<` | `.equals`, `compareTo` (chosen from the static type) |
| `format!` | §10 |
| `char::is_alphabetic`, `is_numeric`, `is_alphanumeric`, `is_whitespace`, `is_ascii_digit`, `to_ascii_uppercase`, … | `Character.isLetter`, `Character.isDigit`, `Character.isLetterOrDigit`, `Character.isWhitespace`, `(c >= '0' && c <= '9')`, `Character.toUpperCase` |
| `c.to_digit(r)` | `Character.digit(c, r)` wrapped as `Optional` |
| `char::from_digit`, `b'a'` | `Character.forDigit`, `'a'` |

---

## 7. Structs, enums, traits, generics

### 7.1 Structs and enums

- **Structs** become `static final class` nested inside the module class. Fields stay where they are, and `pub` → `public`. Each struct gets a canonical constructor, emitted on the struct's closing-brace line.
- **Struct literals** `S { b: 2, a: 1 }` become `new S(1, 2)`. If reordering the fields would change the order of side effects, the field expressions are hoisted into temporaries on the same line. `..base` copies the remaining fields from `base`, which is evaluated once.
- **Tuple structs** get fields `_0`, `_1`, …. **Unit structs** get a single static instance.
- **Fieldless enums** become Java `enum`. Explicit discriminants become a constructor field, and `as i32` reads that field.
- **Data enums** become a `sealed interface E` with one nested `record` per variant. `match` then becomes `switch` with record patterns.
- **Variant fields named like a method** (`Circle { radius }` next to `fn radius(&self)`, `source` in an `impl Error`): a record's accessor would override the method, so the component is `radius_`. In simple mode a struct with such a method is a record only when the method just returns the field.
- **Changed enums.** An enum value never changes in Java. An enum the program writes through a `&mut` (`*self = St::Done`, `St::Run(n) => *n += 1`, `mem::take(self)`) is therefore handled like a number: a `&mut St` is a one-element array or a `MutRef` (§8), and a payload write rebuilds the variant in its place.
  - Its inherent `&mut self` methods are static: `static boolean step(St[] self) { switch (self[0]) { case St.Run(var n) -> { n += 1; self[0] = new St.Run(n); … } } }`, called as `St.step(s)` on a local or `St[] st = {m.st}; St.step(st); m.st = st[0];` on a field.
  - Which enums these are is only known once every file is lowered, so `main` lowers again until no round learns anything new (`Learned`).
  - `*self` can't be written in a trait's `&mut self` method, since an interface method has only `this`. That is a diagnostic.
- **Copy aggregates.** A `Copy` struct or array that is mutated in place somewhere in the crate is copied wherever Rust would implicitly copy it: `new ArrayList<>(a)` for arrays and a generated copy constructor for structs. Copy types that are never mutated need no copies. A method that takes a `Copy` value as `mut self` works on its own `P self = this.clone();`.

### 7.2 Derives

Derived methods are emitted on the type's closing-brace line:

| derive | Java |
|---|---|
| `Debug` | `public String debug()`, producing Rust's format (`Point { x: 1, y: 2 }`, `Circle(1.0)`) |
| `Clone` | a copy constructor plus `public S clone()`. `.clone()` calls stay `.clone()`. For std types, `.clone()` becomes `new ArrayList<>(v)`, `new HashMap<>(m)`, …; a nested value is copied too when the crate changes its type in place somewhere, and shared otherwise (`lower::copies`). `Rc`, `Arc` and references are always shared. On `String`, primitives and `Optional` of them it's dropped. |
| `PartialEq`, `Eq`, `Hash` | `equals`, `hashCode` (records get them for free) |
| `PartialOrd`, `Ord` | `implements Comparable<S>`, comparing fields in declaration order; for enums, variant index first |
| `Default` | `public static S default_()`; a `[T; N]` field starts with `N` defaults |
| `Copy` | no code; it drives the copy rule in §7.1 |

### 7.3 Traits and impls

- A **trait** becomes an `interface`, with default methods as `default` methods and associated consts as `static final` fields. `impl Trait for UserType` adds `implements Trait` to the class header.
- **Generic traits and associated types**: `trait Conv<T> { type Out; }` becomes `interface Conv<T, Out>`, and `impl Conv<i64> for S { type Out = i32; }` becomes `implements Conv<Long, Integer>`. Methods whose return or parameters are such a slot take and return the boxed type, and call sites cast the result back (`(int) s.area()`). `Self::Out` is the interface's type parameter, with its bounds (`type Node: Ord` → `Node extends Comparable<Node>`); an impl that sets such a type to a tuple or list, which Java can't compare, is reported. `G::Node` in `fn walk<G: Graph>` is a type parameter of the method: `<G extends Graph<GNode>, GNode extends Comparable<GNode>>`.
- **One trait implemented twice for a type** (`impl Conv<i32> for S`, `impl Conv<String> for S`): Java allows one `Conv<…>` per class, so `S` implements neither and the methods are overloads. It is reported when the program needs the trait itself (a bound, a `dyn`, a default method) or when the overloads would have the same Java parameters.
- **Bounds only on the impl** (`impl<K, P: Policy<K>> Cache<K, P>`) go on the class (`Cache<K, P extends Policy<K>>`) when the impl calls the trait's methods.
- **Parameters only the operand has** (`impl<T, U> Add<Tag<U>> for Tag<T>`, `impl<T> From<Vec<T>> for Data`) are declared by the method: `<U> Tag<T> add(Tag<U> o)`. For other traits the class would have to declare them, which is reported.
- **Associated consts through a type parameter** (`U::PER_METER` with no `U` value): the consts are instance methods, so the function gets a hidden `Object w_u` parameter (a witness), and callers pass a unit struct's `INSTANCE` or their own witness. A `PhantomData<U>` field holds the witness instead of `null`, so `impl<U: Unit> Length<U>` methods read `((Unit) this.unit).PER_METER()`. A witness for a non-unit type is a diagnostic.
- **Trait default functions with no `self`** (`fn note() -> String { … Self::TAG … }`) are copied as a static method into every impl that doesn't override them, since Java interfaces don't inherit statics.
- **Inherent impls** become instance methods for `&self`, `&mut self` and `self` receivers, and `static` methods for associated functions. `Self` becomes the class name.
- **`impl Display`** emits `public String toString()`. Inside it, `f` is a `StringBuilder`, `write!(f, …)` → `f.append(…)`, `?` and the final `Ok(())` disappear, and `return f.toString();` goes on the closing line. String concatenation, `%s`, and padding like `{:>10}` then work on these types through plain Java. A manual `impl Debug` likewise becomes `public String debug()`.
- **`impl Display` on a data enum**: a Java interface cannot default `toString`, so the interface gets `default String display() { … }` and every variant record gets `public String toString() { return display(); }`. `impl Debug` on a data enum becomes `default String debug()`.
- **Trait impls on std types and primitives** (`impl Shape for i32`) become static methods in a `TraitNameImpls` class, and calls are dispatched statically because the types are known. A trait implemented for std types is **open**: a call on a type parameter or `dyn Trait` goes through a static `TraitNameImpls.m(self)` that picks the impl by the runtime class, and `T`/`dyn Trait` is `Object` in Java. Two impls that Java can't tell apart (`i32` and `u32` are both `Integer`) are a diagnostic, unless they do the same. `&mut self` on a primitive or `String` takes `self` in an array (`BumpImpls.bump(n)`, §8); through a type parameter or `dyn` it is a diagnostic.
- **`Self` in a trait's parameters** (`fn plus(self, o: Self) -> Self`) makes the interface generic in it: `interface Vecish<Self>`, `class V2 implements Vecish<V2>`, `<T extends Vecish<T>>`.
- **Iterator extension traits** (`trait Ext: Iterator { … } impl<I: Iterator> Ext for I {}`) are only static methods over a `Stream<Item>`.
- **Operator traits** (`Add`, `Sub`, `Mul<f64>`, `Div`, `Rem`, `Neg`, `Not`, `BitAnd/BitOr/BitXor`, `Shl/Shr`, `AddAssign`, …) become methods named after the Rust method (`add`, `sub`, `mul`, `rem`, `neg`, `not`, …). `a + b` becomes `a.add(b)`; `a += b` becomes `a.add_assign(b)`. The operand type decides the direction, so `impl Mul<V> for f64` (a user type on the right of an operator) is a diagnostic.
- **`impl Index`/`IndexMut`**: `g[i]` becomes `g.index(i)`, which also covers tuple indices (`g[(r, c)]` → `g.index(Map.entry(r, c))`). Java cannot assign through a method call, so an `impl IndexMut` whose body is `&mut <place>` additionally emits `void index_mut_set(<params>, Output value) { <place> = value; }`; `g[i] = v` becomes `g.index_mut_set(i, v)` and `g[i] += v` becomes `g.index_mut_set(i, g.index(i) + v)`. The Rust `index_mut` method itself is not emitted.
- **Manual std-trait impls** map onto their Java counterparts: `PartialEq` → `equals` (the parameter is matched with `instanceof`, so `impl PartialEq<Other> for S` works too), `Eq` → nothing, `Hash` → `hashCode` (`Objects.hash(…)` over the `self.f.hash(state)` calls), `Ord`/`PartialOrd` → `implements Comparable<S>` plus `compareTo` delegating to the Rust-named `cmp`/`partial_cmp` (where `Ordering` is the Java int -1/0/1), `Clone` → `clone`, `Default` → `default_`, `Debug` → `debug`. `PartialOrd` is only used for `compareTo` when there is no `Ord` impl for the same type.
- **`derive(PartialOrd, Ord)` on a data enum** compares variant order first: each record gets `variantIndex()` and `compareTo`, and the interface extends `Comparable<E>`.
- **`impl Iterator for T`** emits `next()` returning `Optional<Item>` plus `Stream<Item> stream() { return Stream.generate(() -> next().orElse(null)).takeWhile(Objects::nonNull); }`. `for x in t`, `t.take(…).collect()`, `t.sum()` and the other adaptors go through `t.stream()`. Calls to derived methods (`cmp`, `partial_cmp`, `eq`, `ne`) are redirected to the generated Java method names.
- **`From`/`Into`/`TryFrom`/`FromStr`**: `impl From<A> for B` emits `static B from(A)` on B, overloaded by parameter type. Sources with one Java type (`i32` and `u8`, `String` and `&str`) share a method when their bodies do the same, else each gets a name (`from_i64`, `from_u64`, `from_ref_str`). `impl<T: Into<B>> From<Vec<T>> for B` takes a `List<B>`, and the caller converts the elements; `B::from(a)` and `a.into()` (target taken from the expected type) both become `B.from(a)`. `TryFrom` is the same with `try_from` returning `Result`, and `x.try_into()` becomes `B.try_from(x)`. `impl FromStr for B` emits `static Result<B, E> from_str(String)`, so `s.parse::<B>()` becomes `B.from_str(s)`.
- **`impl Deref`/`DerefMut` for a newtype** emits the `deref`/`deref_mut` method; method calls, indexing and `for` loops on the wrapper forward through `w.deref()` (Java shares the reference, so `DerefMut` needs no separate path).

### 7.4 Generics

Rust generics become Java generics, with primitives boxed in type arguments. Std trait bounds:

| bound | Java |
|---|---|
| `Ord`/`PartialOrd` | `T extends Comparable<T>` |
| `Display`, `Debug`, `PartialEq`, `Hash`, `Clone` | no bound needed (methods dispatch through `Object`) |
| `Fn*` | functional interface |
| arithmetic (`T: Add`) on generic `T` | `arith(a, '+', b)`: one generated static helper switching on the boxed number. Bit operations use `bits(a, '&', b)` and negation `neg_of(a)` the same way. A user type with the operator is tried first. |
| `T: Clone` | nothing, unless some call or type fills `T` with a type the crate changes in place. Then the functions that clone a `T` take a `UnaryOperator<T>` (`copy_t`), and callers pass `P::clone`, `x -> x`, …; the derived `clone()` of a generic type takes them too. A trait method has no room for the parameter, so a clone there is a diagnostic. |
| `I: Iterator` | `I` stands for its item: `struct Dedup<I: Iterator> { inner: I, last: Option<I::Item> }` → `class Dedup<I> { ListIterator<I> inner; Optional<I> last; }`, and `fn f<I: Iterator>(it: I)` → `<I> f(Stream<I> it)`. A bound that names the item (`Iterator<Item = char>`) leaves no type parameter. The bound may sit on the impl only. |
| `T: Into<X>` used only as `x.into()` | the parameter is an `X` and the caller converts (`lower/into_params.rs`) |
| `W: io::Write` | `PrintStream`. Passing anything but the program's own output (a `Vec<u8>`) is reported. |
| `F: Fn(&mut T)` that a caller fills with a number or `String` | the closure takes a `MutRef<T>` (§8, `lower/visitors.rs`) |
| `const N: usize` | not a Java type parameter. Its value is read off an array that has it (`a.size()`), else kept in a field of the struct (`Board(int used, int W, int H)`), else passed as a hidden `int N`. |
| `T::default()`, `unwrap_or_default()` into `T` | a `Supplier<T>` parameter (`def_t`) passed down from the call sites; `() -> 0` / `() -> 0L` / `() -> ""` … where the type is concrete. Instantiations with no default literal (a struct, a list) are unsupported. |
| `s.parse::<T>()`, `T::from_str(s)` (`T: FromStr`) | a parser parameter (`parse_t`) passed down the same way. Exact mode: `Function<String, Result<T, Object>>`, a lambda building the exact Result per concrete type. Simple mode: `Function<String, T>`, e.g. `sc.next(Integer::parseInt)`. `T` is found from the call's arguments or its result type (`let n: usize = sc.next()`). A user `FromStr` type passes its own `from_str` (`P::from_str` in simple mode). |

---

## 8. `&mut`, cells, closures

- `&x` and `&mut x` on objects (lists, maps, structs) are just `x`, since Java already shares the reference.
- `&mut x` where `x` is a primitive or `String` needs a mutable cell. `x` is declared for its whole lifetime as a **one-element array**, a common Java idiom:
  ```java
  int[] count = {0};          // let mut count = 0;   (taken as &mut later)
  bump(count);                // bump(&mut count);
  static void bump(int[] n) { n[0] += 1; }   // fn bump(n: &mut i32) { *n += 1; }
  ```
- `&mut v[i]` / `&mut s.f` on a primitive or `String` element: a temporary cell, the call, then a write-back, all on the same line. Inside a bigger expression the call runs first, into a local, and operands it could change are read before it.
- `Option<T>`, tuples and changed enums (§7.1) are immutable in Java like `String`, so a `&mut` to one uses the same cells.
- `let p = &mut s.a;` / `for x in v.iter_mut()` / `if let Some(n) = &mut self.o`: the binding is another name for the place. A write goes there (`s.a += 1`, `v.set(i, ..)`, `this.o = Optional.of(this.o.get() + 1)`).
- **`Cell<T>`, `RefCell<T>`** (also `Mutex`, `RwLock`, atomics) of such a value are the same one-element array wherever others can reach them: a local, a parameter, a return value, an element or tuple part, and a field of type `Rc<…>`, `Arc<…>` or `&…`. A bare `Cell`/`Mutex` field is a plain Java field.
  ```java
  int[] count;                                       // count: Arc<Mutex<i32>>,
  int[] c = this.count; c[0] += i;                   // let mut c = self.count.lock().unwrap(); *c += i;
  this.n += 1;                                       // let mut g = self.n.lock().unwrap(); *g += 1;   (n: Mutex<i32>)
  ```
  - `if let Ok(mut g) = m.lock()` and `match m.lock()` keep only the `Ok` body, and `.unwrap_or_else(|e| e.into_inner())` disappears: no lock is ever poisoned.
  - `*g = value`, `*c.borrow_mut() = value`, `c.replace(..)`, `c.take()` and `a.swap(&b)` on an object others hold refill it, like `*r = value` below.
  - A guard of a number that Java can't tie to its cell is reported: one passed to or returned by a function, or bound to the value of a block or `match`.
- **`MutRef<T>`** (`src/support/helpers/mut_ref.java`) stands for a `&mut` to such a value that is returned, kept in a field or collection, or re-pointed (`cur = &mut node.next`). It is a getter and a setter lambda (`lower/slots.rs`):
  ```java
  MutRef<Integer> slot(int i) { return new MutRef<>(() -> this.v.get(i), v2 -> this.v.set(i, v2)); }
  MutRef<Integer> slot = g.slot(2); slot.set(slot.get() + 1);       // *g.slot(2) += 1;
  ```
  - A parameter the function hands back is a `MutRef` too (`fn pick<'a>(a: &'a mut i32, ..) -> &'a mut i32`): an array filled for the call would be gone by the time the result is written.
  - `&mut T` of a type parameter becomes a `MutRef<T>` only when it needs its place: a caller uses it with such a value (`stack.peek_mut()` on a `Stack<i32>`), or the function replaces it (`*x = v`). Other callers get the object (`p.top().get().x = 5`).
- `*r = value` where `r: &mut Obj`: lists become `r.clear(); r.addAll(value);`, maps similar, arrays `Collections.copy(r, value);`, and a struct gets the
  value's fields copied in (`var value = ..; r.x = value.x; r.y = value.y;`, also for `*self = ..` and `iter_mut`).
  `mem::take(r)` / `mem::replace` / `mem::swap` do the same and return a copy of the old contents.
- A write Java would lose is reported, never dropped: `*r = ..` through a `&mut Box<dyn Trait>`, `&mut Rc<T>` or `&mut &[T]`, a `&mut self` call on a type parameter or `dyn` that may be a number, and a closure over `iter_mut()` that hands its number to a `&mut` parameter.
- `Some(())` holds the text `"()"`, because an `Optional` can't hold `null`.
- A `Copy` struct copied out of a place (`let a = b`, an argument, a return) gets `.clone()` when that struct, or one
  it contains, is changed in place anywhere in the crate (`lower::values`); otherwise sharing is unobservable.
- `std::mem::swap`, `replace` and `take` of places are expanded into temp + assign sequences on the same line.
- **Closures** become lambdas, and `move` makes no difference. A local that a closure mutates becomes a one-element array, because Java requires captured locals to be effectively final.

---

## 9. Expressions, control flow, patterns

- **`var`.** A non-`mut` `let` with a generic std type (`List<…>`, `Map.Entry<…>`, `Optional<…>`) is declared `var` when the initializer alone infers exactly that type: no diamond, lambda, ternary or `empty()`, no user types, and no `Long`/`Short`/`Byte`/`Float` arguments (literals would infer `Integer`). Other locals keep their explicit type.
- **Values from blocks.** `let x = { stmts; e };` → `int x; { stmts; x = e; }`. The same destination-passing lowering applies to `if`, `match` and `loop` in value position.
- **`if`/`else` as a value** becomes `c ? a : b` when both branches are plain expressions.
- **`match` as a value** becomes a switch expression, unless an arm contains `return`, `break`, `continue` or `?`. Java forbids jumping out of a switch expression, so those cases become a switch statement that assigns to a destination.
- **Tail expressions** become `return`.
- **Loops.**
  - `loop` → `while (true)`.
  - Labels map directly (`'outer:` → `outer:`), and `break value` assigns the loop's destination first.
  - `for i in a..b` → `for (int i = a; i < b; i++)`, with `..=` → `<=`. `.rev()` and `.step_by(k)` become counted loops. Bounds that aren't pure are evaluated once.
  - `for x in &v` / `v.iter()` → `for (var x : v)`.
  - `for (i, x) in v.iter().enumerate()` → `for (int i = 0; i < v.size(); i++) { var x = v.get(i);`, on the same line (`lower/indexed.rs`). The same index loop serves:
    - `s.chars().enumerate()`, with `s.charAt(i)`;
    - `s.lines()`/`split*()` `.enumerate()`, over the pieces collected first (`List<String> lines = s.lines().toList();`);
    - `a.iter().zip(b.iter())` up to the shorter list, `v.iter().zip(v.iter().skip(1))` as `i + 1 < v.size()`;
    - `v.windows(k)` (`v.subList(i, i + k)`) and `v.chunks(k)` (`i += k`, clamped).
  - Simple mode, `for part in s.split(',')` iterates the split array (`for (String part : s.split(",", -1))`), and `for line in stdin.lines()` / `s.lines()` iterates `lines().toList()`. Stdin is read up front; piped input doesn't notice. A stdin loop that can leave early (`break`, `return`, a real `?`) keeps the lazy `(Iterable<String>) STDIN.lines()::iterator`, so later reads still see the rest.
  - Simple mode, `enumerate()` over anything else (map entries, stdin lines): `int i = 0;` before the for-each and `i++;` as its last statement. When a `continue` could skip that, it would be unreachable, or a lambda captures `i`, it's `int index = 0;` and `int i = index++;` first in the body.
  - Map iteration becomes `for (var e : m.entrySet()) { var k = e.getKey(); var v = e.getValue();`.
  - Any other iterator becomes `for (var it = <stream>.iterator(); it.hasNext();) { var x = it.next();`. That keeps `break`/`continue`/`return` working, which `forEach` would not.
- **Let chains (edition 2024).** `if let Some(x) = a && x > 3` → `if (a.isPresent() && a.get() > 3) { var x = a.get();`. `a` is hoisted first if it isn't a plain place. With record patterns it becomes `if (r instanceof Ok(var x) && x > 3)`, since Java scopes the binding the same way.
- **`let … else`** → `if (!cond) { diverge }`, followed by the bindings.
- **Shadowing** is handled by renaming (§3.3).
- **Evaluation order.** Rust and Java both evaluate left to right, each operand once. Where that isn't enough (`lower/eval_order.rs`):
  - For `a[i()] = f()` and a primitive `a[i()] += f()`, Rust evaluates `f()` first, so it is hoisted. An index with side effects goes into a local, because `list.set(i, list.get(i) + 1)` names it twice.
  - What a std call becomes may repeat, reorder or guard its operands. When one of them calls the crate's own functions or changes something, the printed Java is checked for that, and lowered again with the operands in locals if it shows.
  - Statements a branch of an `if` value needs (`if c { Some(self.num()?) } else { None }`) stay inside that branch.
  - `println!("{v:?} {}", v.pop())` reads the captured `v` after the explicit arguments.

### 9.1 Patterns

| Rust | Java 21 |
|---|---|
| literals, `A \| B` | `case 1, 2 ->` / `case A, B ->` |
| enum variants with fields | record patterns `case Circle(var r) ->` (type arguments are inferred) |
| `_` inside a record pattern | `var _N`, a fresh name (unnamed patterns are preview-only in Java 21) |
| a whole variant ignored | `case Circle c ->` |
| guard `if cond` | `when cond`. A local that changes elsewhere is read from a copy (`var total2 = total;` before the switch), as Java requires. |
| `Some(x)`, `None` on `Optional` | `if (o.isPresent()) { var x = o.get(); … } else { … }` (`Optional` isn't a record, so it can't be matched with a record pattern) |
| `Ok(v)`, `Err(e)` | record patterns on the generated `Result` |
| ranges `1..=5`, slice patterns, `x @ p`, nested ORs that bind | an `if`/`else if` chain on a temporary |
| tuple destructuring `let (a, b) = t;` | `var a = t._0(); var b = t._1();` on the same line |
| `while let Some(x) = stack.pop()` | idiom `while (!stack.isEmpty()) { var x = stack.removeLast();`. Generic form: `for (Optional<T> o; (o = e).isPresent();) { var x = o.get();` |

Exhaustiveness was already checked by rustc. Switches over sealed types need no `default`. Other switches get `default -> throw new IllegalStateException("unreachable")`.

### 9.2 `Optional` (Rust `Option`)

| Rust | Java |
|---|---|
| `Some(x)`, `None` | `Optional.of(x)`, `Optional.empty()` |
| `is_some`, `is_none` | `isPresent`, `isEmpty` |
| `unwrap`, `expect(m)` | `orElseThrow()`, `orElseThrow(() -> new RuntimeException(m))` |
| `unwrap_or`, `unwrap_or_else`, `unwrap_or_default` | `orElse`, `orElseGet`, `orElse(<default>)` |
| `map`, `and_then`, `filter`, `or`, `or_else` | `map`, `flatMap`, `filter`, `or(() -> …)`, `or` |
| `ok_or(e)` | `o.<Result<T, E>>map(Ok::new).orElse(new Err<>(e))` |
| `iter`, `copied`, `cloned`, `as_ref`, `as_mut`, `as_deref` | `stream()`, or dropped |
| `take()` on a place | `var t = p; p = Optional.empty();` |

### 9.3 Panics, `Result`, `?`

- A panic is `throw new RuntimeException(msg)`. Because `throw` is a statement, a panic in expression position such as a `match` arm becomes `-> throw new RuntimeException(…)`, which Java allows inside switch arms.
- **The Java entry point** is written inline on the file's last line:
  ```java
  static String[] ARGS; public static void main(String[] args) { ARGS = args; try { main(); } catch (RuntimeException e) { System.out.flush(); System.err.println("thread 'main' panicked:\n" + e.getMessage()); System.exit(101); } } }
  ```
  When a function in the file calls itself, `main` runs on a thread with a 512 MB stack instead (Rust's main thread has 8 MB; Java's default overflows around 10k frames), and a `StackOverflowError` exits with 134 like Rust's abort.
  Std exceptions (`NoSuchElementException` from `orElseThrow`, `IndexOutOfBoundsException`, `ArithmeticException`) keep their Java messages. Only the exit code, 101, is guaranteed (§1).
- **`main` returning `Result`.** The call inside the entry point becomes `if (main() instanceof Err<?, ?>(var e)) { System.err.println("Error: " + <debug of e>); System.exit(1); }`. `std::process::exit(n)` → `System.exit(n)`. An `ExitCode` is an `int`, and the entry point is `System.exit(main());`.
- **`?` operator.** Java can't return early from inside an expression, so each `?` operand is hoisted into a statement before its use, on the same line. A switch *statement* is allowed to `return`:
  ```java
  Config cfg; switch (read_config(path)) { case Ok(var v) -> cfg = v; case Err(var e) -> { return new Err<>(e); } }
  int n; switch (parse_num(s)) { case Ok(var v) -> n = v; case Err(var e) -> { return new Err<>(MyErr.from(e)); } }   // with From conversion
  if (opt.isEmpty()) return Optional.empty(); var v = opt.get();                                                       // Option ?
  ```
  - Several `?` in one expression are hoisted left to right, which keeps Rust's evaluation order.
  - A `?` in a loop condition turns the loop into `while (true) { …; if (!cond) break; … }`.
  - A closure containing `?` uses a block lambda with the same lowering.
  - There's no exception and no helper involved.

---

## 10. Formatting and printing

The format string is compiled at transpile time into plain Java:

| Rust | Java |
|---|---|
| `println!("x = {}, y = {}", x, y)` (Display of ints, strings, chars, bools) | `System.out.println("x = " + x + ", y = " + y);` |
| `{}` of `f32`/`f64` | `display_float(f)`: per-file static helper (like `debug_float`). Shortest digits via `BigDecimal(..).stripTrailingZeros().toPlainString()`, so `1.0` prints `1` and there is never exponent notation; `NaN`, `inf`, `-inf` and `-0` as in Rust. |
| `{}` of a `Display` user type | concatenated directly (its `toString()`) |
| `{}` of a generic `T: Display` | `display_any(x)`: per-file helper; a `Double` or `Float` goes through `display_float`, anything else `String.valueOf` |
| `{:?}` | a type-directed inline expression (below) |
| `{:#?}` | `debug_pretty(<compact debug>)`: per-file static helper that re-indents the compact text the way Rust's alternate form does (one item per line, trailing commas), skipping quoted strings/chars. A manual `impl Debug` built with `write!` gets re-indented too (Rust would print it unchanged). |
| width, precision, alignment, `+`, `0`, `x`, `X`, `o`, `b` | `System.out.printf("%5d\n", n)` / `String.format`. Alignment is type-aware: Rust left-aligns strings by default and right-aligns numbers. `{:>8}` → `%8s`, `{:<8}` → `%-8s`, `{:08.3}` → `%08.3f` in simple mode, `{:x}` → `%x`, `{:b}` → `Integer.toBinaryString`. |
| dynamic `{:w$}` / `{:.*}` | a format string built at runtime: `String.format("%" + w + "s", s)` |
| `^` centering | `" ".repeat(l) + t + " ".repeat(r)`, with `t`, `l` and `r` hoisted. Rust puts the odd space on the right. |
| `{:e}` | `sci_float(..)` per-file helper (below) |
| `print!`, `eprintln!`, `eprint!` | `System.out.print`, `System.err.println`, `System.err.print` |
| `format!` | the same expression without printing |
| `write!(f, …)`, `writeln!` | `f.append(…)` |

- Inline arguments `{name}` read the variable directly. Positional `{0}` and named `{x}` arguments are resolved at transpile time.
- `{:e}`/`{:E}` (and `{:.Ne}`) use a per-file `sci_float` helper built on `BigDecimal`: shortest round-trip digits, or N digits rounded half-to-even like Rust.
- A width or flag on a user type follows its `Display`: `f.pad(..)`, `f.pad_integral(..)` and delegating to a field pad, `write!(f, ..)` ignores it. An impl that does both picks by variant (`v instanceof Fault.Limit ? <padded> : v.toString()`), or is reported when one arm does both. When some `match self` arms pad text and others a number, `{v:8}` picks the side by variant: `v instanceof Value.Int ? <right> : <left>`.
- `{:.N}` of a float is `fixed_float(x, n)` in exact mode, a per-file helper on `BigDecimal`: Rust rounds the exact binary value, ties to even, while Java's `%.Nf` rounds the shortest decimal form half-up (`1.005` → `1.01`, Rust `1.00`). Of 50,000 three-decimal values printed with two decimals, 2,500 differ. Simple mode keeps `String.format("%.2f", x)`. A width around it is `%8s`.

### 10.1 `{:?}` without helpers

The transpiler knows the static type, so it builds the Debug string inline. Nested types compose recursively.

| Type | Java expression |
|---|---|
| integers, `bool`, `List` of those | `x`, or `v.toString()` (Java's `[1, 2, 3]` is the same as Rust's) |
| `String`/`&str`, `char` | `debug_str(s, '"')`, `debug_str(String.valueOf(c), '\'')`: one static helper per file, on the trailer line, with Rust's exact escaping |
| floats | `debug_float(f)`: per-file static helper; Display plus a forced `.0`, exponent form outside 1e-4..1e16 |
| `List<T>` | `v.stream().map(x -> <debug x>).collect(Collectors.joining(", ", "[", "]"))` |
| `HashSet`/`BTreeSet` | the same, with `"{", "}"` |
| `HashMap`/`BTreeMap` | `m.entrySet().stream().map(e -> <debug k> + ": " + <debug v>).collect(Collectors.joining(", ", "{", "}"))` |
| `Optional<T>` | `o.map(x -> "Some(" + <debug x> + ")").orElse("None")` |
| pair (`Map.Entry`) | `"(" + <debug k> + ", " + <debug v> + ")"` |
| user types, `Result`, `TupleN` | their generated `debug()` method (§7.2, §13) |
| a generic `T: Debug` | `debug_any(x)`: per-file helper choosing by runtime class (String, Character, Double, Optional, Map.Entry, Map, Set, other Collection), else the value's `debug()` method by reflection, else `String.valueOf`. Unsigned integers print signed. |

---

## 11. Iterators → streams

Iterator chains become `java.util.stream` pipelines. Both are lazy and process one element at a time, so side effects inside `map`/`filter` happen in the same order as in Rust.

| Rust | Java |
|---|---|
| `v.iter()`, `into_iter()`, `iter_mut()` | `v.stream()` |
| `a..b`, `a..=b` | `IntStream.range(a, b)`, `IntStream.rangeClosed(a, b)` (`.boxed()` when mapped to objects). For a stored range `r`: `for (int i = r.start(); i < r.end(); i++)`, `v.subList(r.start(), r.end())`, `r.contains(&x)` as two comparisons. Changing a bound or calling `r.next()` replaces the record. |
| `.map`, `.filter`, `.flat_map`, `.skip`, `.take`, `.take_while`, `.skip_while`, `.inspect` | `.map`, `.filter`, `.flatMap`, `.skip`, `.limit`, `.takeWhile`, `.dropWhile`, `.peek` |
| `.filter_map(f)` | `.map(f).flatMap(Optional::stream)` |
| `.flatten()` on Options | `.flatMap(Optional::stream)` |
| `.flatten()` on collections | `.flatMap(List::stream)` |
| `.copied()`, `.cloned()` | dropped (or a clone for mutable structs) |
| `.enumerate()` | `IntStream.range(0, v.size()).mapToObj(i -> Map.entry(i, v.get(i)))` on lists; on other streams, a hoisted `var i = new AtomicInteger();` then `.map(x -> Map.entry(i.getAndIncrement(), x))` |
| `.zip(other)` | `IntStream.range(0, Math.min(a.size(), b.size())).mapToObj(i -> Map.entry(a.get(i), b.get(i)))`. Sources that aren't lists are collected with `.toList()` first. |
| `.map(|(a, b)| ..)` / `.any` / `.all` on a list `zip` or `enumerate`, or `s.lines()`/`split*()` `.enumerate()`, after any `.filter(|(a, b)| ..)` stages | `IntStream.range(0, n).filter(i -> p(a.get(i))).mapToObj(i -> f(a.get(i), b.get(i)))`: the closures' fields read the lists, with no `Map.entry` pairs. Every stage names the index alike (the user's name if a stage gives one), and a map back to the index is `.boxed()`. |
| `.rev()` | `v.reversed().stream()` (Java 21 `List.reversed`); on ranges, a descending `IntStream.iterate` |
| `.step_by(k)` on ranges | `IntStream.iterate(a, i -> i < b, i -> i + k)` |
| `.chain(o)` | `Stream.concat(a, o)` |
| `.windows(k)`, `.chunks(k)` | `IntStream.rangeClosed(0, n - k).mapToObj(i -> v.subList(i, i + k))`, and the analogous form for chunks |
| `.count()` | `(int) s.count()` |
| `.sum()` | `.mapToInt(x -> x).sum()` for integers. Floats use `.reduce(0.0, Double::sum)`: `DoubleStream.sum()` uses compensated summation and can differ from Rust's plain left fold. |
| `.product()` | `.reduce(1, (a, b) -> a * b)` |
| `.min()`, `.min_by_key(f)` | `.min(Comparator.naturalOrder())`, `.min(Comparator.comparing(f))`. Both return the first minimum, like Rust. |
| `.max()`, `.max_by_key(f)`, `.max_by(c)` | Rust returns the **last** maximum and Java returns the first, so these become `.reduce((a, b) -> cmp(a, b) > 0 ? a : b)`. Plain `.max()` on primitives stays `.max(...)` because equal values are indistinguishable. |
| `.fold(init, f)` | `.reduce(init, f, (a, b) -> a)` |
| `.any`, `.all`, `.find` | `.anyMatch`, `.allMatch`, `.filter(p).findFirst()` |
| `.position(p)` | `IntStream.range(0, v.size()).filter(i -> p(v.get(i))).boxed().findFirst()` |
| `.last()`, `.nth(n)` | `.reduce((a, b) -> b)`, `.skip(n).findFirst()` |
| `.for_each(f)` | `.forEach(f)` |
| `.collect::<Vec<_>>()` | `.toList()` if the result is never mutated (not bound `mut` and not moved into something mutable); otherwise `.collect(Collectors.toCollection(ArrayList::new))` |
| `.collect::<String>()` | `.map(String::valueOf).collect(Collectors.joining())` |
| `.collect::<HashSet<_>>()`, `BTreeSet` | `Collectors.toCollection(HashSet::new)` / `TreeSet::new` |
| `.collect::<HashMap<_, _>>()` | `Collectors.toMap(Map.Entry::getKey, Map.Entry::getValue, (a, b) -> b, HashMap::new)`. Later keys win, as in Rust. |
| `.collect::<Result<Vec<_>, _>>()` | lowered to statements on the same line: `List<T> out = new ArrayList<>(); Result<List<T>, E> r = new Ok<>(out); for (var x : (Iterable<Result<T, E>>) s::iterator) { if (x instanceof Err<T, E>(var e)) { r = new Err<>(e); break; } out.add(((Ok<T, E>) x).value()); }` |
| `v.join(sep)`, `concat()` | `String.join(sep, v)` |
| an iterator held in a variable (`let mut it = …; it.next()`) | `var it = <stream>.iterator();`, with `it.next()` → `(it.hasNext() ? Optional.of(it.next()) : Optional.empty())` |
| `.peekable()`, `peek()`, `next_if` | collect the source once into a hoisted list `xs`, then `var it = xs.listIterator();`. `peek()` → `(it.hasNext() ? Optional.of(xs.get(it.nextIndex())) : Optional.empty())`. This covers the common case of a tokenizer over `s.chars()`. |

### 11.1 Collections

| Rust | Java |
|---|---|
| `Vec::new()`, `vec![a, b]`, `vec![x; n]` | `new ArrayList<>()`, `new ArrayList<>(List.of(a, b))`, `new ArrayList<>(Collections.nCopies(n, x))` (fresh copies for mutable `x`) |
| `[0; 3]`, `[1, 2, 3]`, `[[0; 3]; 3]` | the same `ArrayList` forms. 2-D arrays become nested lists with an independent copy per row. |
| `v.push(x)`, `v.pop()`, `v.len()`, `v[i]`, `v[i] = x` | `add`, `v.isEmpty() ? Optional.empty() : Optional.of(v.removeLast())`, `size()`, `get(i)`, `set(i, x)` |
| `v.get(i)`, `first`, `last` | `i < v.size() ? Optional.of(v.get(i)) : Optional.empty()`, `v.stream().findFirst()`, `v.isEmpty() ? Optional.empty() : Optional.of(v.getLast())` |
| `insert`, `remove`, `swap`, `clear`, `truncate`, `extend`, `retain`, `dedup` | `add(i, x)`, `remove(i)`, `Collections.swap`, `clear`, `subList(n, size).clear()`, `addAll`, `removeIf(x -> !p)`, `for (int i = v.size() - 1; i > 0; i--) if (v.get(i).equals(v.get(i - 1))) v.remove(i);` |
| `contains`, `sort`, `sort_by`, `sort_by_key`, `sort_unstable`, `reverse` | `contains`, `v.sort(null)`, `v.sort(c)`, `v.sort(Comparator.comparing(f))`, `v.sort(null)`, `Collections.reverse` |
| `binary_search` | `Collections.binarySearch` mapped to `Result` (a negative result `-(i+1)` → `Err(i)`) |
| `swap_remove(i)` | `T removed = v.get(i); v.set(i, v.getLast()); v.removeLast();` |
| `&v[a..b]`, `split_at` | `v.subList(a, b)`, two `subList` calls |
| `m.insert(k, v)`, `m.get(&k)`, `m.remove(&k)` | `put`, `Optional.ofNullable(m.get(k))`, `Optional.ofNullable(m.remove(k))`. When the result is unused, the bare call is emitted. |
| `contains_key`, `keys`, `values`, `len`, `iter()` | `containsKey`, `keySet().stream()`, `values().stream()`, `size()`, `entrySet().stream()` (entries are already the pair type) |
| `*m.entry(k).or_insert(0) += 1` | `m.merge(k, 1, Integer::sum);` |
| `m.entry(k).or_insert_with(Vec::new).push(x)` | `m.computeIfAbsent(k, __ -> new ArrayList<>()).add(x);` |
| `m.entry(k).or_insert(v)` | `m.putIfAbsent(k, v); m.get(k)` |
| `HashSet` `insert`, `contains`, `remove`, `union`, `intersection` | `add` (returns boolean, same as Rust), `contains`, `remove`, stream `filter`/`concat` |
| `&a & &b`, `&a \| &b`, `&a - &b`, `&a ^ &b` on sets | the same stream `filter`/`concat`, collected into a new `HashSet`/`TreeSet` |
| `BTreeMap`/`BTreeSet` `range(a..b)`, `range((Excluded(a), Unbounded))`, `split_off(&k)` | `subMap`/`tailMap`/`headMap` (`subSet`/…) with each bound's inclusive flag; `new TreeSet<>(s.tailSet(k, true))` then `s.tailSet(k, true).clear()` |
| `VecDeque` `push_back`, `push_front`, `pop_front`, `pop_back`, `front`, `back` | `addLast`, `addFirst`, `Optional.ofNullable(pollFirst())`, `Optional.ofNullable(pollLast())`, `Optional.ofNullable(peekFirst())`, `Optional.ofNullable(peekLast())`. `dq[i]` → `dq.stream().skip(i).findFirst().orElseThrow()`. `retain` is `removeIf`; `rotate_left(n)` moves n elements with `addLast(pollFirst())`. |
| `BinaryHeap` `push`, `pop`, `peek` | `add`, `Optional.ofNullable(poll())`, `Optional.ofNullable(peek())` |

---

## 12. I/O, process, environment

| Rust | Java |
|---|---|
When a program reads stdin, one shared reader is declared on the file's last line: `static final BufferedReader STDIN = new BufferedReader(new InputStreamReader(System.in));`.

| Rust | Java |
|---|---|
| `std::env::args()` | `Stream.concat(Stream.of("<crate>"), Arrays.stream(ARGS))`. Rust includes the program name as `args[0]`; Java doesn't. |
| `io::stdin().read_line(&mut s)` | `s += STDIN.lines().findFirst().map(l -> l + "\n").orElse("");`. `findFirst` pulls exactly one line, and `lines()` throws no checked exception. When the returned byte count is used, the line goes into a temporary first. `STDIN` is a `BufferedReader` unless the file also reads stdin bytes (`read`, `bytes`, `read_to_end`, …); then it is an `InputStream` and lines are split byte-exactly. |
| `io::stdin().lines()` | `STDIN.lines()`. The usual `.map(\|l\| l.unwrap())` / `.map_while(Result::ok)` is dropped. |
| `io::stdin().read_to_string(&mut s)` | `s += STDIN.lines().map(l -> l + "\n").collect(Collectors.joining());` |
| `fs::read_to_string(p)` with `.unwrap()`/`.expect()` | `String text; try { text = Files.readString(Path.of(p)); } catch (IOException e) { throw new UncheckedIOException(e); }` (one line) |
| the same, with `?` | `… catch (IOException e) { return new Err<>(e); }` |
| the same, with the `Result` kept | `… { r = new Ok<>(…); } catch (IOException e) { r = new Err<>(e); }` |
| `fs::write(p, s)` | `Files.writeString(Path.of(p), s)`, wrapped in the same one-line `try` |
| `File::open` + `BufReader::new(f).lines()` | `Files.lines(Path.of(p))`, wrapped in the same one-line `try` |
| `Path`, `PathBuf`, `OsStr`, `path.display()` | `String`. `join`/`push`, `file_name`, `extension`, `file_stem` and `parent` are small helpers that follow Rust's component rules. `env::temp_dir()` is `$TMPDIR` or `/tmp`, as in Rust. |
| `fs::{create_dir, create_dir_all, remove_file, remove_dir, remove_dir_all, rename, copy, metadata}` | The matching `Files` call, wrapped in the same one-line `try`. `Metadata` is a `BasicFileAttributes`. |
| `OpenOptions::new().append(true).create(true).open(p)` | `Files.newOutputStream(Path.of(p), APPEND, CREATE)`. It must be built in one chain. |
| `e.kind()`, `io::ErrorKind::NotFound` | the variant name as a `String`, mapped from the exception class (`NoSuchFileException` → `"NotFound"`) |
| `std::process::exit(n)` | `System.exit(n)` |
| `Instant::now()`, `.elapsed()`, `Duration` | `System.nanoTime()`, `java.time.Duration` |
| `io::stdout().flush()` | `System.out.flush()` |

Checked exceptions never leave the line that caused them, so generated method signatures never need `throws`.

### 12.1 Strings without quadratic copies

Rust slices and appends are O(1) amortized; the naive Java (`substring`, `s += x`, `s.chars()...get(i)`) copies.
- `let mut s = String..` appended to in a loop (`push`, `push_str`, `+=`, `write!`) is a `StringBuilder`; appends,
  `clear`, `len`, `is_empty` and reassignment use it directly, every other use reads `s.toString()`
  (`Cx::binding_is_builder`). Strings borrowed `&mut`, captured by closures or changed by other methods stay `String`.
- A `&str` local that is always a suffix of one string (`&s[k..]`, `.trim_start()`, a cursor `rest = &rest[k..]`) is
  kept as the base string plus `int <name>_start` (`lower::views`). `len`/`is_empty`/`find`/`rfind`/`starts_with`/slices
  work from the offset; other uses read `base.substring(start)`. It applies when no use needs the copy, or when the
  local is a cursor moved inside a loop, so ordinary slicing still reads like plain Java.
- `s.as_bytes()[i]` is `(int) s.charAt(i)` and `s.as_bytes().len()` is `s.length()`.

### 12.2 Threads

Spawned threads are real Java threads, but a global fair lock (`GIL`) lets only one run at a time. `main` takes it first, a spawned thread takes it before its closure runs, and a thread lets it go only while it blocks (`join`, `recv`, a full `sync_channel`, `sleep`) or yields (an atomic `load`, `yield_now`, `try_recv`). Rust programs are data-race free, so this gives the same results without translating each lock. It also means there is no parallel speedup.

| Rust | Java |
|---|---|
| `thread::spawn(move \|\| …)`, `h.join()` | `thr_spawn(() -> …)` returns a `JoinHandle<T>`, and `join()` returns `Result<T, Object>`. A panicking thread prints its message and its `join()` is an `Err`. Threads are daemons: as in Rust, `main` returning ends the program. |
| `thread::scope(\|s\| … s.spawn(…) …)` | `thr_scope(s -> …)`: the scope's threads are joined when it ends, and borrows are ordinary Java captures |
| `Mutex<T>`, `RwLock<T>` | the same as `RefCell<T>` (§8): `lock()`/`write()` are `borrow_mut()`, `read()` is `borrow()`, and the `LockResult` is never an `Err`. A guard of a number names the cell array or the field. |
| `AtomicUsize` etc., `Arc<AtomicBool>` | a `Cell` of the number (a `static` one is a one-element array); `fetch_add` and friends read, then write, and `compare_exchange` returns a `Result`. The `Ordering` arguments are dropped. |
| `Condvar`, `Barrier` | a `Condition` of the global lock (`wait` → `awaitUninterruptibly()`), a `Phaser` |
| `mpsc::channel()`, `sync_channel(n)` | a `Chan` with a `Sender` and a `Receiver`. `recv()`/`iter()` end once the queue is empty and no `Sender` is left. |

Rust disconnects a channel when the last `Sender` is dropped, so senders are counted. `clone()` adds one. These drop one (a second drop of the same `Sender` does nothing):
- `drop(tx)`;
- the end of a `move` closure passed to `spawn` that captures it;
- the end of the scope of a `let` binding or by-value parameter whose every use only borrows it (`tx.send(..)`, `&tx`), emitted as `try { … } finally { tx.drop(); }`.

Any other use moves the `Sender`, and the new owner drops it. A `Sender` stored in a field or collection is a diagnostic: its drop can't be tracked. A mutex held across a blocking call no longer excludes other threads, and `sync_channel(0)` holds one message instead of handing it over directly.

---

## 13. Non-std code the transpiler emits

There is **no helper library**. Apart from translations of the user's own types, the code emitted that doesn't come from Java std is the **types** that Java std lacks and a few small static helpers. Each is emitted only when the program uses it:

| Emitted | When | Contents |
|---|---|---|
| `Result` (after the class; `Result.java` for multi-module crates) | the program uses `Result` | `sealed interface Result<T, E>` with records `Ok(T value)` and `Err(E error)`, plus the Rust methods that would otherwise be multi-line switches: `unwrap`, `expect`, `is_ok`, `is_err`, `ok`, `err`, `map`, `map_err`, `and_then`, `unwrap_or`, `unwrap_or_else`, `debug`. About 40 lines. |
| `record Tuple3<A, B, C>(…)` etc. | a 3+-element tuple is used | a nested record with a `debug()` method, on the module class's last line. Pairs use `Map.Entry`. |
| `record Range<T>(T start, T end)`, `RangeInclusive<T>` | a range is kept as a value | one record after the program's class (its own file in multi-module crates), printing `a..b`. It is `StdRange` when the program has a `Range` of its own. |
| `@FunctionalInterface interface Fn3<…>`, `Consumer3<…>` etc. | a closure with 3+ parameters is used | one line after the program's class (its own file in multi-module crates) |
| `static String[] ARGS`, `static final BufferedReader STDIN`, the Java `main` | always / when args or stdin are used | on the last line of the file that contains `fn main` (§9.3, §12). Other files of the crate import them from `Main`. |
| `GIL`, `JoinHandle`, `Scope`, `Chan`/`Sender`/`Receiver` (`thread_helpers.java`) | the program spawns threads or uses channels | about 40 lines on the last line (§12.2). A crate of several files has them once, in `ThreadHelpers.java`: they must share one lock. |
| per-file static helpers, one file per group in `src/support/helpers/*.java` (`debug_str`, `debug_float`, `display_float`, `debug_any`, `debug_pretty`, …; 128-bit math, ASCII char/str, paths and fs, slices, durations, `try_fold`, generic arithmetic, …) | a call needs one; there is no exact one-line std form | on the last line, via `fmt::file_helper`. The simple-mode post-pass drops the ones nothing calls. The files are in google-java-format layout, which a unit test checks (`UPDATE_HELPERS=1` rewrites them). |

---

## 14. std coverage

**Phase A (core):**
- primitives, arithmetic, `String`/`&str`, `char`
- `Vec`, `Option`, `Result`, `?`
- structs, enums, `impl`, `match`, `if let`/`while let`/let chains, loops, closures, shadowing, block expressions
- `println!`/`format!` (`{}`, `{:?}`, width, precision)
- derives (`Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`)
- panics, `process::exit`, `env::args`, stdin `read_line`/`lines`

**Phase B (common std):**
- traits, generics, trait objects, operator traits, `Display` impls
- `HashMap`/`HashSet`/`BTreeMap`/`BTreeSet`/`VecDeque`/`BinaryHeap`
- the full iterator table (§11), the full `str`/`char` table (§6.2), the full format spec
- `Ord`/`Hash`/`Default` derives, `From`/`Into`/`FromStr`/`parse`
- `Rc<RefCell<T>>`, `mem::{swap, replace, take}`, `cmp::{min, max, Ordering, Reverse}`
- `fs`, multi-file modules, `macro_rules!`

**Phase C (later):**
- `Drop`
- `#[test]` → a runnable test main

---

## 15. Macros

- **std macros** are translated from their arguments, not their expansion: `println!`, `print!`, `eprintln!`, `eprint!`, `format!`, `write!`, `writeln!`, `panic!`, `assert!`, `assert_eq!`, `assert_ne!`, `debug_assert*!`, `vec!`, `matches!`, `unreachable!`, `todo!`, `unimplemented!`, `dbg!`. `dbg!(x * 2)` prints `x * 2 = 10` to stderr in both modes: the argument as written, without Rust's `[file:line:col]` prefix, and the value's Java `toString`. A bare `dbg!()` prints nothing.
  - `assert_eq!(a, b)` → `if (!Objects.equals(a, b)) throw new RuntimeException("assertion `left == right` failed\n  left: " + … );`
  - `matches!(e, P)` → `e instanceof P` or a switch expression returning a boolean.
- **User `macro_rules!`** are expanded by the frontend, and every emitted node is tagged with the **call-site line**. Calls in item position are replaced by the items they expand to. `include_str!` is the file's text as a string literal. `stringify!` of a fragment prints the call-site source, not rust-analyzer's re-spaced tokens.

---

## 16. Diagnostics

Every unsupported construct gets a specific error, shown at its source line with `ariadne` (`src/report.rs`). The transpiler collects all errors in a run instead of stopping at the first, and exits with code 1:

```
error: unsupported: `impl Drop` (Java has no destructors)
   ╭─[ main.rs:4:1 ]
   │
 4 │ impl Drop for Guard {
   │ ──────────┬──────────
   │           ╰──────────── can't be translated to Java
   │
   │ Help: call a method of your own where the value goes out of scope
───╯
```

- A Rust file with syntax errors reports only those: everything else may follow from them.
- Warnings don't fail the run. The same warning in one file is one report that marks each place. They cover:
  - Java that prints something else: string offsets (`len`, `find`, slices) in a file with non-ASCII text, `chars()` in a file with characters outside the BMP, a `usize` known to be past 2^31 used as an index or length.
  - Java that runs slower: `dq[i]` on a `VecDeque` (O(i): `ArrayDeque` has no random access; `dq[0]`, `dq[len - 1]`, `front`/`back` stay O(1)), threads (one runs at a time, §12.2).
  - Simple mode: the first use that made a file keep `Result` values (§22).
- Colors are used only on a terminal, and `NO_COLOR` turns them off.
- A missing `rust-src` component or, with `--run`, a missing JDK stops the run with what to install.
- A non-std dependency is named once, at its first use: ``external crate `itertools` is not supported (only std)``.
- The Java file is still written so the rest can be read, but it can't compile by accident. Line 1 starts with `#error rust2java: N error(s), this file is incomplete;` (line numbers are unchanged), and each unsupported expression is `/* unsupported: … */ UNSUPPORTED`.

---

## 17. Testing

Tests run with `cargo nextest run`.

1. **Differential cases** (`tests/cases.rs`): `tests/cases/NAME.rs`, plus an optional `NAME.stdin`. rustc's stdout and non-zero exit code are recorded once in `NAME.expected` / `NAME.exit` (`UPDATE_EXPECTED=1`). The harness transpiles every case in one run, then runs `javac` + `java` on each and compares stdout and the exit code exactly. `CASE=a,b` picks cases by name; `*_needs_<area>_*` cases run only with `NEEDS=1`. `SIMPLE=1` runs them through `-s`, with `tests/cases/simple-skip` and `simple-diffs` listing the expected gaps.
2. **Multi-module projects** (`tests/programs.rs`): each `tests/programs/NAME/` is a cargo project, compared the same way against `cargo run` (`PROG=` filter). `SIMPLE=1` runs them through `-s`, checking that they compile and exit zero or not like Rust.
3. **Golden files** (`tests/simple.rs`): `tests/simple/NAME.rs` must transpile with `-s` to exactly `tests/simple/NAME.java` (`UPDATE_GOLDEN=1` rewrites them). Readability regressions show up as diffs in review.
4. **Core API coverage** (`tests/core_coverage.rs`, §19) and **diagnostics** tests (`tests/*_diagnostics.rs`) that check specific `unsupported` messages.
5. **Corpus** (`tests/corpus/run.sh`, outside `cargo test`): programs written without regard to what the transpiler supports, through rustc and both modes, one at a time (§19).
6. **Drift report.** `--line-report` writes `<name>.lines.json`; the case harness prints the share of statements on their exact line (§4.4).

---

## 18. Crate layout and dependencies

```
src/
  main.rs        CLI (clap), --run (javac + java)
  frontend.rs    loads the cargo project through ra_ap_load-cargo; RA type → Ty
  ty.rs          Ty model and Java type rendering
  jir.rs         Java IR
  emit.rs        line-aware printer
  javafmt.rs     simple-mode post-pass on the printed Java (tree-sitter-java, §22.6)
  report.rs      errors and warnings with their source lines (ariadne)
  mode.rs        process-wide exact/simple and throws flags
  tuples.rs      simple-mode registry of named tuple records
  lower/         mod.rs (Cx, diagnostics), items, expr, stmt, pat, calls, fmt, macros, iter, generics,
                 traits, values, views, indexed, wide, eval_order, …; simple mode: throws, mutret, builders, tuples
  lower/std_map/ mod.rs (dispatch + shared helpers) and one file per std area:
                 text, num, big, option, coll, arrays, io, fs, mem, ptr, sync
  support/       Result.java and helpers/*.java, included with include_str!
tests/           cases.rs, programs.rs, simple.rs, core_coverage.rs, *_diagnostics.rs (§17)
```

Dependencies:
- `ra_ap_hir`, `ra_ap_ide_db`, `ra_ap_syntax`, `ra_ap_load-cargo`, `ra_ap_project_model`, `ra_ap_paths`, `ra_ap_vfs` (exact-pinned)
- `clap`, `anyhow`, `serde_json` (line report), `tempfile`, `which` (finds `javac`/`java`), `tree-sitter` + `tree-sitter-java`
- dev: `duct`

`std_map` is the main lever for std coverage. It is code, not tables: `lower_std_fn_call` / `lower_std_method` first try every area's `fn_call` and `method` hook with a key from `calls::std_fn_key` (`str::split_once`, `Rc::new`, …). Supporting another std API usually means one more match arm in the right area's hook. New lowering code outside `std_map` should only be needed for structural constructs.

---

## 19. Milestones

| M | Scope | Exit criterion |
|---|---|---|
| M0 | Load a cargo project or single file through ra_ap; line-aware printer; inline entry point; harness | hello world passes, 100% line match |
| M1 | fns, `let`, primitives, arithmetic, `if`/`while`/`loop`/range `for`, `println!` `{}`, shadowing, block expressions | 20 feature cases pass |
| M2 | structs, impls, class spans, enums + `match`, `Optional`/`Result`/`?`, `List`, `String` mutation, closures, derives, panics | Phase A complete |
| M3 | traits, generics, streams (§11), collections (§11.1), full fmt, `str`/`char`, modules, `&mut` cells | Phase B; ≥ 70% of a 100-program Exercism/AoC sample pass |
| M4 | idioms, `--line-report`, diagnostics polish, drift reduction, `macro_rules!`, fs | ≥ 90% sample pass, ≥ 95% exact lines |

The sample is `tests/corpus/`: 191 AoC / Exercism / Codeforces-style / generated / application / std-library / thread programs written without regard to what the transpiler supports, run one at a time by `tests/corpus/run.sh` (outside `cargo test`). Today: 180/191 in exact mode; 179/191 in simple mode (85 of them print `{:?}` text, Java's parse error text or unsigned values differently).

The pass rate of a sample that has been worked on says little about the next program, so each new batch is measured before any fix. Both batches are 30 programs plus 3 multi-module projects:

| Batch | First run, exact mode | Reported | javac | Wrong output | Projects | After the fixes |
|---|---|---|---|---|---|---|
| 1: `txt_*`, `sm_*`, `tr_*`, `ds_*` (traits, generics, text) | **7 of 30** | 12 | 7 | 4 | 0 of 3 | 24 of 30, 3 of 3 |
| 2: `tx_*`, `st_*`, `ge_*`, `al_*` (text, simulations, generic code, algorithms) | **16 of 30** | 6 | 7 | 1 | 0 of 3 | 25 of 30, 3 of 3 |

What still fails:

| Program | Why |
|---|---|
| `txt_codec` | bytes of non-ASCII text (§21) |
| `tr_poly`, `ge_matrix` | reported: `T::ZERO`, `T::default()` with a numeric `T` |
| `tr_repository` | reported: copying a `T` in a trait method |
| `ge_graph` | reported: an `Ord` associated type that is a tuple |
| `ge_units` | reported: `PartialEq<Length<V>>` for `Length<U>`, `Length::new` as a function value |
| `ge_validate` | reported: `impl<T, A: Rule<T>, B: Rule<T>> Rule<T> for And<A, B>` |



**Everyday core API.** `tests/core_api.txt` lists the 779 stable methods and functions of the everyday core: the primitives (integer widths folded into one entry per signedness, floats into one), `str`, slices and arrays, `Option`/`Result`, the iterator traits, the comparison / conversion / `Clone` / `Default` traits, `Cell`/`RefCell`/`OnceCell`, ranges, `Duration`, `Wrapping`, and the `iter`/`mem`/`cmp`/`char`/`convert` functions. Unsafe and raw-memory items (pointers, allocators, `MaybeUninit`, `unchecked_*`, `align_to`, `as_bytes_mut`) have no Java meaning and are left out. `tests/core_coverage.rs` requires every listed item to be called by a `tests/cases` / `tests/simple` program, so each is checked against rustc (exact mode byte for byte; simple mode compiles and runs). `R2J_STD_CALLS=<file>` makes the transpiler append the std items a file calls; `python3 tests/core_api.py > tests/core_api.txt` regenerates the list from the local std docs. Limits these tests document:
- Java keeps no borrow flags: `RefCell::try_borrow(_mut)` always succeeds.
- A `&mut` to a value Java can't share keeps its place (§8); where that isn't possible (a `&mut str` view, a stream closure's parameter) a write through it is reported, not lost. Slice views are `subList`s and do write through.
- `any`, `nth`, `by_ref` and the like on a stored range that is read again later are reported: they would have to leave the rest in it. `size_hint` is modelled for fresh iterator chains, not partly consumed ones.
- Transcendental float results can differ from the platform libm in the last bit, and Java prints `f64::from_bits(1)` as `4.9E-324` rather than `5e-324`.
- Exact mode keeps Rust's ASCII-only meaning of `to_ascii_*case`, `eq_ignore_ascii_case`, `is_digit`/`to_digit` and `f64::min`/`max` with NaN through small helpers; simple mode uses Java's `Character`/`Math` methods and assumes ASCII text without NaN.

---

## 20. Risks

| Risk | Mitigation |
|---|---|
| ra_ap API churn, or lag behind new Rust syntax | exact pins, frontend façade, deliberate upgrades |
| Inference gaps in ra (rare, mostly inside macros) | hard error with location; the corpus tracks how often it happens |
| Copy-struct aliasing | crate-wide "mutated in place" analysis plus targeted differential cases |
| Boxed `==` in generics (`Integer == Integer`) | always emit `Objects.equals` / `.equals` for non-primitive static types |
| Integer ranges and overflow | handled (§6.1); `tests/cases/num_ops_*` runs about 100 operations of each integer type over boundary values in both modes |
| Streams vs Rust iterator edge semantics (`max` ties, float `sum`) | handled in the §11 table; differential cases for each |
| Inline-only output gets long on heavy lines (`{:?}` of nested types, `?` chains) | accepted; long lines are fine under the line rule. If the corpus shows a pattern repeated often, revisit adding a helper. |

## 21. Known output differences

Programs that hit these compile and run, but can print something different from Rust. The transpiler doesn't flag them.

| Area | Difference |
|---|---|
| `usize`/`isize` past 2^31 | Most are `long` (§6.1). These stay `int` and wrap: a value also used as an index or length, and values passed through std methods or std trait impls the analysis doesn't know. |
| `usize` past 2^63 | Right where the program wraps or hashes. One that is parsed from text, or an `isize` difference that large, prints as negative. |
| `usize::MAX` for "none yet" | Printed without ever being replaced (the minimum of an empty list), it shows Java's maximum. |
| `u64` past 2^63 | Compared through a generic `T: PartialOrd`, it orders as a negative number. A float cast to `u64` stops at 2^63 - 1. |
| `rem_euclid` | Wrong for a divisor of `i32::MIN` or `i64::MIN`, which has no `Math.abs`. |
| Non-ASCII text | `len()` and byte offsets count UTF-16 units, not UTF-8 bytes. Characters outside the BMP are two Java `char`s, so `chars()` splits them. A file with such text in a literal gets a warning. |
| `{:.N}` in simple mode | A 5 right after the last printed digit rounds up; Rust looks at the exact binary value (§10). Infinity prints as `Infinity`. |
| Float printing ties | Rare shortest-digit ties (`1e15 + 0.3`) and the smallest subnormal can differ in the last digit. |
| `log2` | Java has none; the result can be off in the last digit when it isn't a whole number. |
| `{:?}` of rare characters | Rust escapes what its Unicode tables call unprintable. Java 21's tables are older, so some recently added characters are escaped, and a few combining marks aren't. |
| `HashMap`/`HashSet` iteration order | Differs (Rust's is random per run anyway). |
| Threads | One runs at a time (§12.2): same output, no parallel speedup. Thread names are not supported. |
| `impl Drop`, `async fn` | Reported as errors: Java has no destructors, and async is a non-goal. |

Performance: `VecDeque` indexing other than the ends is O(i) (with a warning); everything else keeps Rust's complexity.

## 22. Simple mode (`-s`)

Partly implemented; §22.7 lists what works today. The rest of this section is the plan.

### 22.1 Goal

The exact mode reproduces Rust's behavior. That leads to wrappers, helpers and defensive code no person would write. Simple mode instead produces the Java a developer would write by hand while porting the Rust file next to it:
- The structure, names and comments follow the Rust source.
- Errors are exceptions, not `Result` plumbing.
- There's no entry-point wrapper, no overflow checks and no Debug-format helpers.
- Normal Java formatting: one statement per line, standard indentation.

What still holds:
- The output is valid Java 21 that compiles.
- For well-behaved programs, it prints the same stdout as the Rust program. Well-behaved means no overflow of plain `+ - *` (Rust's debug build panics on it), ASCII text and Display-style output.

What's dropped:
- Line correspondence (§4).
- Exact panic and exit-code behavior (§9.3).
- Debug-format fidelity (§10.1).
- Integer-width fidelity (§6.1).
- No-helper purity, where a JDK class reads better.

Anything without a natural mapping is still an error, not a guess (§16).

Example, for a `parse` that returns `Result` and a `main` that matches on it:

```java
// exact mode
static Result<Integer, AppError> parse(String s) { int n; switch (...) { case Ok(var value) -> n = value; case Err(var error) -> { return new Err<>(AppError.from(error)); } } ... }
// simple mode
static int parse(String s) {
    int n = Integer.parseInt(s.trim());
    if (n < 0) {
        throw new AppError.Negative(n);
    }
    return n;
}
```

### 22.2 Style reference

A hand-written port of a small stdin program. Exact mode stays as it is; this is only the target style for `-s` output.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut lines = io::stdin().lines();
    let t = lines.next().unwrap()?.parse::<usize>()?;
    for _ in 0..t {
        let cs = lines.next().unwrap()?.split(" ").map(|c| c.parse::<u32>().unwrap()).collect::<Vec<u32>>();
        let mut hash = HashSet::new();
        for _ in 0..cs[0] { hash.insert(lines.next().unwrap()?); }
        for _ in 0..cs[1] { hash.remove(&lines.next().unwrap()?); }
        for s in hash.iter() { println!("{}", s); }
    }
    Ok(())
}
```

```java
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.ListIterator;
import java.util.regex.Pattern;

class Main {
	static final BufferedReader STDIN = new BufferedReader(new InputStreamReader(System.in));

	public static void main(String[] args) {
		var line_items = new ArrayList<String>(STDIN.lines().toList());
		ListIterator<String> lines = line_items.listIterator();
		var t = Integer.parseUnsignedInt(lines.next());

		for (int i = 0; i < t; i++) {
			ArrayList<Integer> cs = new ArrayList<>(
					Arrays.stream(lines.next().split(Pattern.quote(" "), -1)).map(c -> Integer.parseUnsignedInt(c))
							.toList());

			var hash = new HashSet<String>();

			for (int j = 0; j < cs.get(0); j++) {
				hash.add(lines.next());
			}
			for (int k = 0; k < cs.get(1); k++) {
				hash.remove(lines.next());
			}
			for (String s : hash) {
				System.out.println(s);
			}
		}
	}
}
```

What it shows:
- **Same structure as exact mode, minus the error scaffolding.** It's the exact-mode translation with the `Result` plumbing taken out, not a rewrite. The stdin reader, the `ListIterator` over the lines and the stream for `cs` all stay.
- **No `Result` anywhere.**
  - `main` returning `Result<(), Box<dyn Error>>` is a plain `void main(String[] args)`.
  - `lines.next().unwrap()?` is just `lines.next()`: line items are plain `String`s, not `Ok`-wrapped.
  - `parse::<usize>()?` is `Integer.parseUnsignedInt(..)`, with no range check and no Rust error-message emulation.
  - The port reads the `u32` counts as `int`. The generated Java uses `long` for them (§6.1).
  - No `Result`/`Ok`/`Err` types are appended.
- **No entry-point wrapper,** no Debug-printing of errors, no exit-code handling.
- **No hoisted temporaries when nothing needs them:** `hash.add(lines.next())`, not `String next3; switch (...) ...; hash.add(next3);`.
- **Rust names kept** (`line_items`, `cs`, `hash`). A `_` loop variable becomes `i`, `j`, `k` (names the Rust file doesn't use come first).
- **`var` when the initializer shows the type** (`var t = Integer.parseUnsignedInt(..)`, `var hash = new HashSet<String>()`). Type arguments go on the constructor.
- **`Vec` stays a mutable `ArrayList`,** declared as `ArrayList<..>`.
- **Layout:**
  - Explicit, used-only imports.
  - Non-`final` `class Main`, with static fields at the top.
  - One statement per line, and blank lines between logical blocks.

### 22.3 Mapping changes from exact mode

| Area | Exact mode | Simple mode |
|---|---|---|
| Entry point | One-line wrapper: `try`/`catch` → exit 101, `ARGS` field, big-stack thread for recursion | `public static void main(String[] args)` holding the Rust `main` body. Panics are uncaught exceptions. `env::args()` reads `args`, passed down as a parameter when other functions need it. |
| `Result<T, E>` return | Generated `Result`/`Ok`/`Err` | Returns `T`. `Err(e)` becomes `throw e`, or `throw new <E>Exception(e)` when `E` isn't an exception type. |
| `?` | A `switch` that returns `Err` | Disappears; the exception propagates. |
| `match r { Ok(v) => a, Err(e) => b }`, `if let Ok(..)` | `switch` on the record | `try { a(call) } catch (XException e) { b }` |
| `unwrap`/`expect` on `Result` | `.unwrap()` helper | Disappears. `expect("msg")` keeps its message only where it's the error's text. |
| `.ok()`, `unwrap_or`, `is_err` on `Result` | Combinators | A small `try`/`catch` local, e.g. `int n; try { n = Integer.parseInt(s); } catch (NumberFormatException e) { n = 0; }` |
| User error enums | Sealed interface with records | `class AppError extends RuntimeException` with a static subclass per variant. `impl Display` becomes `getMessage()`. `From` conversions become constructors. |
| `io::Error`, `ParseIntError`, `Box<dyn Error>` | `Result` payloads | `UncheckedIOException` (wrapping at the call), `NumberFormatException`, `Exception`. `main` that returns `Result` becomes `main(...) throws Exception`. |
| `panic!`, `unreachable!`, `assert!` | `throw new RuntimeException(..)` | `throw new IllegalStateException(msg)`, `throw new AssertionError()`, `if (!c) throw new AssertionError(msg)` |
| `Option` | `Optional` everywhere | `Optional` in signatures and fields. Map lookups and locals use null: `Integer v = m.get(k); if (v != null)`. `opt.unwrap()` becomes `opt.get()`. |
| Integers | Types and unsigned methods of §6.1; plain `+ - *` cut to the type's width | The same types and unsigned methods. Plain `+ - *` aren't cut. `checked_*` use a range check or `Math.addExact`, `pow` is `(long) Math.pow`. |
| `{:?}` | `debug_str`/`debug_float` helpers, quoted strings, `Some(..)` | `toString()`. Lists, maps and records already print `[1, 2]`, `{a=1}`, `Point[x=1, y=2]`, and `#[derive(Debug)]` makes no generated `debug()`. Width and precision use `String.format`/`printf`. |
| `println!` | String concatenation | `System.out.println(a + " " + b)`, or `System.out.printf("%5.2f%n", x)` when the line has format specs. |
| Tuples | `Map.Entry`, generated `Tuple3` | A named `record` when a tuple type repeats (`record Edge(int to, long w)`). `Map.entry` stays for map iteration. |
| Structs | Classes with `clone()` and copy analysis | A `record` when never mutated, otherwise a class with fields and a constructor. `Copy` structs are only copied where the Rust code really relies on the copy. |
| Iterator chains | Streams, with witnesses and hoisted temporaries | Same streams as exact mode, without witnesses or hoisted temporaries that nothing needs. A plain `for` loop when the chain uses indexes, `zip`, `windows`, `peekable` or mutation. `collect::<Vec<_>>()` is `new ArrayList<>(stream.toList())`, a mutable `ArrayList` like the `Vec`. |
| Strings | Byte/char helpers | `length()`, `charAt`, `toCharArray()`, `StringBuilder` when built in a loop. |
| stdin | Shared `STDIN` reader on the last line; `lines()` items wrapped in `Ok` | The same `STDIN` `BufferedReader`, as the class's first field. `lines()` items are plain `String`s, so `lines.next().unwrap()?` is `lines.next()`. |
| Names | Rust names; `_` loop variables become `i`, `i2`, … | Rust names, as in exact mode. `_` loop variables become `i`, `j`, `k`. Temporaries are still named after their value (expression hints). |
| Locals | Explicit types; `var` only where the type can't be named | `var` when the initializer shows the type (a constructor with type arguments, `Integer.parseInt`, a literal); explicit types otherwise. |
| Imports and class | `java.util.*` wildcards, `final class Main`, helpers and fields at the end | Explicit, used-only imports. `class Main` with static fields first, then methods in Rust order. |
| Parsing | `parse` with range checks and Rust error messages | `Integer.parseInt`/`parseUnsignedInt`/`Long.parseLong`/`Double.parseDouble` directly. |
| Cells for `&mut` primitives | One-element arrays | Return the new value, or use a field, when the function has a single `&mut` primitive parameter. Otherwise an `int[]` cell, as in exact mode. |

### 22.4 Implementation

- **Flag.** Parse `-s`/`--simple` into `Mode { Exact, Simple }` on `Cx`. The frontend, type conversion and the IR stay shared.
- **Branch at decision points, not per file.** Each area above has one choke point:
  - `entry_point`
  - `try_result`/`try_option` (`?`)
  - `lower_result_method`
  - `fmt::debug`
  - `num::plain_cut` (overflow of plain operators)
  - the tuple and struct emitters
  - `Cx::declare` (`_` loop names)
  - the `?` and stdin-lines lowering

  Each checks `cx.simple()` and takes a simpler path. No mode checks spread through the general lowering.
- **Result as exceptions.** Needs a pre-pass that marks every function returning `Result` and records its error type. That lets a caller's `?` become a plain call and a `match` on the call become `try`/`catch`. Error enums are emitted as exception class hierarchies instead of sealed interfaces.
- **Printer.** A second `emit` layout that puts one statement per line with standard indentation and keeps comments and blank lines in order. Hoisted temporaries get their own lines instead of sharing the Rust line.
- **Tests.**
  - Every case under `tests/cases` must transpile with `-s` and pass `javac`.
  - Cases marked well-behaved must also print the same stdout. A per-case `.simple-skip` file lists the ones that rely on exact semantics.
  - Golden Java files under `tests/simple/`, starting with the §22.2 reference, for a dozen representative programs. They make the style reviewable in diffs.

### 22.5 Milestones

| | Scope |
|---|---|
| S1 | Flag and mode. Plain `main`. Panics, asserts and `{:?}` via `toString`/`printf`. No cuts after plain operators. Normal-layout printer with explicit imports and `var` locals. Every case compiles. The §22.2 program reproduces the reference apart from whitespace. |
| S2 | `Result` as exceptions: `?`, `Err`, `match`/`if let` on results, error enums as exception classes, `main throws`. |
| S3 | `Option` as null for map lookups and locals. Records for immutable structs and repeated tuples. |
| S4 | Loops instead of streams for index-heavy chains. Single-`&mut` parameters as return values. Golden files (starting with §22.2) and the output-match subset in CI. |
| S5 | Java post-pass (§22.6). |

### 22.6 Java post-pass

A second round of cleanup on the generated Java text, after printing. Part of the output is `Expr::Raw` text that JIR passes can't see into, so a real Java parser covers what JIR can't.

- **Parser.** `tree-sitter` + `tree-sitter-java`: maintained, handles Java 21 syntax (records, sealed interfaces, switch patterns), keeps comments, and gives byte ranges for in-place edits. I considered `java-lang` (typed, syn-style API) and set it aside: too young to depend on.
- **Formatter.** The `javafmt` crate (a Rust port of google-java-format, no dependencies) breaks the lines last: 4-space AOSP style, at most 100 columns. It only moves whitespace and wraps long comments. Rust strings are not split, so a long one can still pass column 100. The crate is new, so its version is pinned; if it fails on a file, the layout from tree-sitter stays.
- **Split of work.** tree-sitter has syntax, not types:
  - Rewrites that need types or side-effect knowledge stay in lowering, where the Rust types are known: inlining a temporary, dropping a cast, choosing `var`.
  - The post-pass does only purely syntactic edits.
- **Passes, in order:**
  1. **Validate.** The output must parse. A parse error is a transpiler bug, reported before javac.
  2. **Imports.** Replace the wildcards with the explicit set of used `java.*` types (simple mode).
  3. **Unused code.** Drop unused locals that have pure initializers (a name, literal or `new`), and unused per-file helpers and `Result` methods.
  4. **Redundant syntax.** Double parentheses, `(int) (int) x`, `x + ""` chains, `Optional.<T>empty()` witnesses where the declared type already gives `T`, and `cond ? true : false`.
  5. **Single-use temporaries.** Inline a temporary used once, right after its declaration, when its initializer is a name, literal or field read. Calls aren't inlined: the parser can't tell whether moving them is safe.
- **Modes.**
  - Simple mode runs every pass, then re-prints with normal layout.
  - Exact mode may run 1–4, as long as each edit stays on its line so line correspondence (§4) holds.
- **Tests.**
  - Each pass is a pure `&str -> String` function with before/after unit tests.
  - Every case still passes `javac` and the output comparison with the pass on.

### 22.7 Status

Implemented (`-s`/`--simple`; `crate::mode` holds the flag because `Ty::java()` and the printers have no `Cx`):
- **Layout** (`javafmt.rs`). The exact-mode text is re-laid out with tree-sitter: one statement or member per line, 4-space indents, `} else {`, blank lines where the Rust file has them, static fields first (with their comments). Long lines are then wrapped by google-java-format (§22.6). A comment stays with its type, enum variant, function or statement when Java has them in another order than the Rust file. Imports are explicit and used-only. tree-sitter-java 0.23 can't parse qualified record patterns (`case Token.Num(var n)`), so `Upper.Upper(` is masked while parsing. A file that still fails to parse keeps the exact layout, with a warning.
- **Entry point.** The Rust `main` is `public static void main(String[] args)` (`argv` when the program has its own `args`). No wrapper, no exit-code mapping, no big-stack thread. `env::args()` still reads an `ARGS` field set on entry.
- **`Result` as exceptions** (`lower/throws.rs`). A pre-pass decides per file, and the files of one crate decide together, since they call each other. When every `Result` is returned, `?`-ed, unwrapped, matched (`Ok(x)`/`Err(e)`/`_` arms) or tested with `if let`, the file is in throws mode:
  - Functions return `T`; `Ok(x)` is `x`; `Err(e)` in return position and `Err(e)?` are `throw`.
  - `?`, `unwrap` and `expect` disappear; `unwrap_or*`, `ok`, `is_ok`/`is_err`, `match` and `if let` become `try`/`catch`.
  - A `match` may have several `Ok(..)` arms with any inner pattern or guard (`Ok(Some(msg))`, `Ok((name, v))`, `Ok(n) if n > 10`): the try block binds the value and tests it with the usual if-chain. The one `Err(e)` arm (or a `_` after an unguarded `Ok(x)`) is the catch block. A block arm ending either block is spliced into it.
  - `r.map_err(|e| f(e))` is `try { v = r; } catch (X e) { throw <f(e)>; }`, so the converted error travels on.
  - `r.map(f)` and `r.and_then(f)` are `f(r)`: `s.parse::<i64>().map(Tok::Num)` → `new Tok.Num(Long.parseLong(s))`, `check(s).and_then(small)` → `small(check(s))`; a closure's parameter is bound to the value.
  - Several `Ok(..)` arms over a switchable value are a pattern switch inside the try (`case Tok.Num(var n) when n > 40L ->`).
  - A function returning `Box<dyn Error>` lets any error through with `?`: every error is a `RuntimeException`, which is what a `dyn Error` is caught as, and its Display is `e.getMessage()`.
  - `let bal = m.get_mut(&k).ok_or(err)?;` (a map-slot alias) is `if (!m.containsKey(k)) throw ..;`.
  - `s.parse()?` in a function returning a user error with `impl From<ParseIntError>` (or an I/O error) is `try { n = Integer.parseInt(s); } catch (NumberFormatException e) { throw new AppErrorException(AppError.from(e)); }`. Parse errors are typed `NumberFormatException` throughout simple mode.
  - Parsing calls the Java parser directly (`Integer.parseInt`). `ok_or`/`ok_or_else` are `orElseThrow`. Stdin reads wrap `IOException` in `UncheckedIOException`, and `lines()` items are plain Strings.
  - Exceptions: `RuntimeException(msg)` for string errors, `NumberFormatException` for parse errors, `UncheckedIOException` for I/O. A user error type `AppError` gets a generated `AppErrorException` carrying the value (message = its Display), so a `catch` reads it back as `ex.error`. It is declared once, in the error type's file. `?` that converts between error types with `From` keeps the file on Result values. Other error values are thrown as `RuntimeException(String.valueOf(e))`.
  - Otherwise the file keeps exact-mode `Result` values and a warning names the first use that blocked it (a stored Result, `binary_search`, `Debug` of a Result, ...).
- **Numbers.** The types and unsigned methods are those of exact mode (§6.1). Only the cut after a plain `+ - *` is dropped.
- **`{:?}`** is `toString` for primitives, strings and std collections of them. A type with `#[derive(Debug)]` and no Display (or manual Debug) generates its Debug text as `toString()`, so `{:?}` of it, or of a list of it, prints directly. Types with a Display keep `debug()`; tuples and `Ordering` keep the exact text.
- **Guarded lookups.** `v.get(i)`, `it.next()`, `it.peek()` and checked arithmetic are `cond ? Optional.of(x) : Optional.empty()`; taken apart on the spot they lose the Optional: `parts.next().unwrap_or("")` → `parts.hasNext() ? parts.next() : ""`, `.unwrap()` → `x`, `.is_some()` → `cond` (unless `x` advances an iterator), `if let Some(c) = it.next()` → `if (it.hasNext()) { String c = it.next();`, `v.get(i) == Some(c)` → `i < v.size() && v.get(i) == c`. `if let Some(x) = v.get_mut(i)` / `last_mut()` / `m.get_mut(&k)` test the slot (`i < v.size()`, `!v.isEmpty()`, `m.containsKey(k)`) and `x` reads and writes it.
- **Display impls.** A `fmt` that is one `write!` returns its text (`return String.format(..)` / `return "(" + x + ")"`). One that is a `match` whose every arm is one `write!` returns a switch expression (`return switch (this) { case A(var n) -> "a " + n; ... };`). Other bodies keep the `StringBuilder f`.
- **Structs.** A struct nothing changes in place is a `record` (no field assignment, no `&mut` to it or its fields, no `Cell` fields). `Main` may read a nested record's private fields, so `p.x` stays as written. Records skip the generated `equals`/`hashCode` unless a field is a float.
- **Tuples as named records** (one-file crates; `lower/tuples.rs`, registry in `crate::tuples`, which `Ty::java()` reads). A tuple type the program builds itself is `record Pos(int r, int c) {}` rather than `Map.Entry` / `TupleN`.
  - Record name: a `type Pos = (usize, usize)` alias. Otherwise the most common name of the bindings and fields holding it, camel-cased (`start` → `Start`), or a collection's singular (`edges: Vec<..>` → `Edge`). Vague names (`tmp`, `cur`, `pair`, ...) don't count. Fallback: `Pair`, `Triple`, `Tuple`, with a number on a clash.
  - Field names: per position, the most common binding in the patterns that unpack it (`let (r, c) = p`, `for (from, to, w) in &edges`). Fallback: `first`/`second`/`third`, else `_0`...
  - Left as is: a tuple type that std makes or takes as a `Map.Entry`. That covers a map's `(K, V)` items, `enumerate`, `zip`, `char_indices`, `partition`/`unzip`, `split_*`, and `overflowing_*`. Also generic tuples, and tuples written with a `Cell` component (stored as an array).
  - Field access, patterns, comparators, Debug (including the generic `debug_any` helper) and defaults all go through `tuples::accessor`.
- **`Option` as null** where the value comes from a nullable Java call (`m.get(k)`, `q.poll()`, ...):
  - `if let Some(x) = m.get(k)` is `Item x = m.get(k); if (x != null)`; `match` with `Some`/`None` arms is the same if/else.
  - `while let Some(x) = q.pop()` is `T x; while ((x = q.poll()) != null)`; `Some(Job { .. })` destructures inside the loop.
  - `unwrap`/`expect` on such a value is the value; `is_some`/`is_none` compare with null.
  - `Option` in signatures and fields stays `Optional`.
- **`&mut` primitive parameters.** A free function returning `()` with one `&mut i32`-style parameter, only used as `*n` and only called as a statement with `&mut local`/`&mut a.field`, returns the value: `static int bump(int n) { n += 1; return n; }`, called as `a = bump(a);` (`lower/mutret.rs`).
- **`&mut String` parameters** are `StringBuilder`s, and so are the locals handed to them (`lower/builders.rs`).
  - Allowed uses: appends (`push`, `push_str`, `+=`, `write!`), `len`/`is_empty`/`clear`, `pop`/`truncate` as statements, reads (`out.toString()`), and passing on to another such parameter.
  - Every caller must hand over `&mut local` or another builder parameter. A pre-pass drops candidates until that holds, so a `&mut s.field` argument or a closure use keeps the `String[]` cell for everything it touches.
  - Trait-impl methods keep their signatures.
- **Control flow.**
  - A returned `match` is `return switch (..) { .. };`, with `Err` arms as `throw`.
  - `vec![vec![0; m]; n]` fills a list in a `for` loop.
  - `v.resize(n, x)` is `while (v.size() < n) v.add(x);` and `while (v.size() > n) v.remove(v.size() - 1);`.
  - The layout pass gives brace-less `if`/`else` and loop bodies braces and their own lines.
  - `v.iter().for_each(|x| ..)` as a statement over a list, set or deque, with no `return` or `?` in the closure, is `for (T x : v) { .. }`. Locals it assigns stay plain locals instead of one-element-array cells.
- **Stdin.**
  - `read_line(&mut buf)` into a buffer that is otherwise only trimmed, split on whitespace or cleared is `buf = STDIN.readLine();`: the lost `\n` can't show.
  - Methods calling `readLine()`, and their callers, declare `throws IOException`. A function that may run inside a closure keeps the exact form, since a lambda can't throw a checked exception.
  - A pulled `lines()` iterator is `ListIterator<String> lines = STDIN.lines().toList().listIterator();` when nothing else reads the backing list.
  - `stdin.read(&mut buf)` is `int n = Math.max(0, STDIN.read(bytes));` and a copy into `buf`, with no `try`: the method declares `throws IOException`, under the same closure rule.
- **Literals.** `for x in [a, b]` and `&[a, b]` / `&vec![..]` arguments are `List.of(a, b)`. `String x = ""; x = e;` is `String x = e;`, and a literal store the next statement overwrites is dropped.
- **Names and locals.** `_` loop counters are `i`, `j`, `k`. `var` when the initializer is `new X<..>(..)` of the declared class, or a parse call; `List<T> v = new ArrayList<>()` is `var v = new ArrayList<T>()` when `v` is never reassigned.
- **Cleanup post-pass** (`javafmt.rs`, on the exact-layout text before re-layout):
  - Generated methods nothing calls are dropped (`debug`, `clone`, `partial_cmp`, the `debug_*` helpers, the embedded `Result` type's methods), with liveness followed through calls between them.
  - Redundant parentheses (around primaries, and in argument, initializer, return and assignment slots), casts of a local to its own declared type, `String.valueOf(x)` inside a string concatenation, and enum discriminants nothing reads (`Small(0)`, `final int value`).
  - The file's leading comment (set off by a blank line) goes above `class Main`.
  - JDK spellings: `Arrays.asList(a)` for `Arrays.stream(a).toList()`, `new ArrayList<>(..)` for a `toCollection(ArrayList::new)` of an array or a typed collection, `"c"` for `String.valueOf('c')`, `Integer::parseInt` / `Character::isDigit` for the one-argument lambdas, and `Optional.empty()` without a type witness where a declared type, assignment or method `return` gives it.
  - Temporaries:
    - `T a = ..; ..; T b = a;` with `a` used nowhere else renames `a` to `b` and drops the copy: `int n = Math.max(0, STDIN.read(bytes));`.
    - A `String`/`var` local that a macro expansion declares (lowering passes the names) and the next statement uses once is inlined into it: `var n = Integer.parseInt(read_token());`. The use must run exactly once (no lambda, loop, `?:` branch or `&&`/`||` right side), and nothing before it in the statement may call a method or read a non-constant field.
    - A user local renamed for a clash (`s3` for Rust `s`) gets its Rust name back once no printed code in its method uses that name.
- **Parsing, splitting, characters, casts.**
  - Unsigned types parse with `Integer.parseUnsignedInt`/`Long.parseUnsignedLong`, so `-1` is rejected. With `.unwrap()` or `?` no other range is checked: `"300".parse::<u8>().unwrap()` is 300, where Rust panics. A program that handles the error itself (`match`, `.ok()`, `.unwrap_or(0)`) gets the range check.
  - In both modes a literal separator with no regex metacharacters is its own regex: `s.split(",", -1)`, not `Pattern.quote(",")`.
  - `is_ascii_digit`/`_alphabetic`/`_alphanumeric`/`_whitespace`/`_uppercase`/`_lowercase` are the `Character` tests (the same on ASCII text).
  - A non-negative `x as u64` from `u32`/`usize` is `x` itself, or a plain `(long)` widening.
  - `binary_search` read only for its position has no Result: `.is_ok()` / `.is_err()` is `Collections.binarySearch(v, x) >= 0` / `< 0`, `.unwrap_or_else(|i| i)` is `pos >= 0 ? pos : -pos - 1`, and a `match` on `Ok(i)` / `Err(i)` (guards allowed) is an if-chain on `int pos = Collections.binarySearch(v, x);` with a missing `i` as `-pos - 1`. An empty `Ok(_) => {}` arm is dropped. Duplicates may give a different (equally valid) index than Rust. Other uses (`{:?}`, stored) keep the Result.
  - `a.partial_cmp(&b).unwrap()` on floats is `Double.compare(a, b)` (NaN takes Java's total order instead of panicking); an unwrapped `Optional.of(e)` is `e`.
  - `max_by`/`max_by_key` are `stream.max(cmp)`, which returns the first of equal maxima where Rust returns the last.
- **Tests.**
  - `SIMPLE=1 cargo nextest run --test cases --no-capture`: every case must compile and fail or succeed like Rust (`tests/cases/simple-skip` lists exceptions), and print like Rust unless listed in `tests/cases/simple-diffs`. That list is grouped by reason: mostly `{:?}` as `toString`, then overflow of plain operators, Java's double formatting and Java's parse error text. A listed case that starts matching is reported for removal.
  - `tests/simple/*.rs` are golden files: the §22.2 program, user errors, lookups (records, null lookups, heap loop), counters (`&mut` parameters), a contest-style `read_token!` reader, index loops, `StringBuilder` parameters and tuple records. Each also prints what rustc prints.
  - All 22 Codeforces programs (`tests/corpus/cf_*`) pass in exact mode; in simple mode 17 print the same output and 5 differ only in `{:?}` text or Java's parse error text.

Not yet:
- Stages other than `filter` between a `zip`/`enumerate` and its `map` still pair items with `Map.entry`; `zip` of non-lists still pulls two iterators.
- Named tuple records in multi-file crates (the registry is per file).
- `enumerate()` in a stream chain over a non-list, non-text source (`v.iter().rev().enumerate()`, a lambda body's `lines().enumerate()`) still counts with an `AtomicInteger`.
- Inlining single-use temporaries the Rust source names itself, or that aren't `String`/`var` (the post-pass can't see whether the declared type converts the value).
