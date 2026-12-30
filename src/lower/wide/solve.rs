// Decides which slots are `long`: growth flows forward from products and sums, index uses hold a
// value back at `int`.

use std::collections::{HashMap, HashSet};

use ra_ap_syntax::SyntaxNode;

// What is known about a slot (bits of `Slots::marks`).
pub const INT: u32 = 1; // must stay `int`: nothing here follows what happens to it
pub const INDEX: u32 = 2; // used as an index, a size or a count
pub const LOOSE: u32 = 4; // a loop bound, a mask's operand: no reason to widen by itself
pub const GROWS: u32 = 8; // multiplied, summed up, or a large number
pub const LONG: u32 = 16; // a literal no `int` can hold
pub const PLACE: u32 = 32; // a local, field, parameter or return value
pub const BOXED: u32 = 64; // inside a container
pub const LENGTH: u32 = 128; // a length, count or loop index
pub const BITS: u32 = 256; // wraps at 64 bits
pub const PARSED: u32 = 512; // from the input or a wider type: any size
pub const SOURCE: u32 = 1024; // Java has it as a `long` before the cast to `usize`
pub const MAXED: u32 = 2048; // holds `usize::MAX`
pub const EDGE: u32 = 4096; // holds `isize::MAX` or `isize::MIN`
pub const READ: u32 = 8192; // printed or computed with: its digits count
pub const MARKER: u32 = 16384; // `usize::MAX` only means "none yet" here
pub const WHOLE: u32 = 32768; // divided, compared, printed: the low bits are not enough

#[derive(Clone, Copy, PartialEq)]
pub enum Link {
    // The value lands in a place, which can stay `int`.
    Into,
    // An operand: a `long` one makes the result `long`, an index result is made of small operands.
    Keep,
    // The same for `x / 2`, where `x` may be large all the same.
    Half,
    // An operand that says nothing about the result's use (`x / y`).
    Part,
    // An operand that makes the result `long` for Java, but no larger (`x % y`).
    Within,
    // A loop's end: it is as small as the index it bounds.
    Bound,
}

pub struct Op {
    pub node: SyntaxNode,
    pub result: u32,
    pub operands: Vec<u32>,
    // Grows by itself (`*`, `<<`), or only when it adds to itself in a loop.
    pub product: bool,
    pub sum: bool,
    // `long` as soon as both operands are: `x % y`, `x & y`.
    pub within: bool,
    // `len * 2`: only on the way to a `long`.
    pub timid: bool,
}

pub struct Cast {
    pub node: SyntaxNode,
    pub from: u32,
    pub to: u32,
    // Java won't box an `int` as a `Long`.
    pub boxed: bool,
}

#[derive(Default)]
pub struct Slots {
    up: Vec<u32>,
    marks: Vec<u32>,
    pub links: Vec<(u32, u32, Link)>,
    pub ops: Vec<Op>,
    pub casts: Vec<Cast>,
    // Casts to `usize` from a wider type: the value itself can be as wide as asked.
    pub elastic: HashSet<u32>,
    // Compared with `==`: a `usize::MAX` must look the same on both sides.
    pub pairs: Vec<(u32, u32)>,
    // Compared with a constant, which makes the first a marker if the constant is `usize::MAX`.
    pub named: Vec<(u32, u32)>,
    // `a & b`: its operands and its result.
    pub masks: Vec<(u32, u32, u32)>,
    // What `sum()` and `+=` add up.
    pub summed: Vec<u32>,
}

impl Slots {
    pub fn add(&mut self, marks: u32) -> u32 {
        self.up.push(self.up.len() as u32);
        self.marks.push(marks);
        self.up.len() as u32 - 1
    }

    pub fn root(&self, mut s: u32) -> u32 {
        while self.up[s as usize] != s {
            s = self.up[s as usize];
        }
        s
    }

    pub fn mark(&mut self, s: u32, marks: u32) {
        let r = self.root(s) as usize;
        self.marks[r] |= marks;
    }

    pub fn has(&self, s: u32, marks: u32) -> bool {
        self.marks[self.root(s) as usize] & marks != 0
    }

    pub fn union(&mut self, a: u32, b: u32) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.up[b as usize] = a;
            self.marks[a as usize] |= self.marks[b as usize];
        }
    }

    pub fn solve(mut self) -> Solved {
        let n = self.up.len();
        let root: Vec<usize> = (0..n as u32).map(|s| self.root(s) as usize).collect();
        let mut out: Vec<Vec<(usize, Link)>> = vec![Vec::new(); n];
        let mut into: Vec<Vec<(usize, Link)>> = vec![Vec::new(); n];
        for (a, b, link) in &self.links {
            let (a, b) = (root[*a as usize], root[*b as usize]);
            out[a].push((b, *link));
            into[b].push((a, *link));
        }
        self.limits(&root, &out, &into);
        self.hold_back(&into);
        self.need_whole(&root, &into);
        self.find_sums(&root, &out);
        let grown = |s: &Slots, c: usize| {
            let m = s.marks[c];
            m & (INT | INDEX) == 0 && (m & LOOSE == 0 || m & (PLACE | BOXED) != 0)
        };
        let mut long = vec![false; n];
        // `long` for Java, but known to be small: `x % 10`.
        let mut small = vec![false; n];
        for c in 0..n {
            long[c] = self.marks[c] & LONG != 0 && self.marks[c] & INT == 0
                || self.marks[c] & GROWS != 0 && grown(&self, c)
                || self.marks[c] & SOURCE != 0
                    && self.marks[c] & (INT | INDEX) == 0
                    && self.marks[c] & (LOOSE | WHOLE) != LOOSE;
        }
        let mut asked = HashSet::new();
        for op in self.ops.iter().filter(|o| o.product || o.sum) {
            let r = root[op.result as usize];
            if grown(&self, r) {
                long[r] = true;
                asked.extend(op.operands.iter().map(|o| root[*o as usize]));
            }
        }
        self.inputs(&root, &asked, &into, &mut long);
        self.spread(&root, &out, &mut long, &mut small);
        self.optional(&asked, &out, &into, &mut long, &small);
        self.spread(&root, &out, &mut long, &mut small);
        // `total < limit`: a `long` total can be past the largest `int`.
        let holds_max = reach(&out, self.marked(MAXED));
        let short: Vec<usize> = (self.pairs.iter())
            .map(|(a, b)| (root[*a as usize], root[*b as usize]))
            .filter(|(a, b)| holds_max[*a] && long[*b] && !small[*b] && !long[*a])
            .map(|(a, _)| a)
            .filter(|a| self.marks[*a] & INT == 0)
            .collect();
        if !short.is_empty() {
            short.into_iter().for_each(|a| long[a] = true);
            self.spread(&root, &out, &mut long, &mut small);
        }
        for op in self.ops.iter_mut().filter(|o| o.timid) {
            let r = root[op.result as usize];
            if long[r] || out[r].iter().any(|(to, l)| *l == Link::Into && long[*to]) {
                (long[r], op.product) = (true, true);
            }
        }
        self.inside_long(&root, &mut long);
        self.spread(&root, &out, &mut long, &mut small);
        let mut bits: Vec<bool> = (0..n).map(|c| self.marks[c] & BITS != 0).collect();
        let mut wrapped = bits.clone();
        let flow = |seen: &mut Vec<bool>, all: bool| {
            let mut work: Vec<usize> = (0..n).filter(|c| seen[*c]).collect();
            while let Some(c) = work.pop() {
                for (to, link) in &out[c] {
                    // `x % n` of a wrapped number has not wrapped itself.
                    if !seen[*to] && (all || matches!(link, Link::Into | Link::Keep)) {
                        seen[*to] = true;
                        work.push(*to);
                    }
                }
            }
        };
        flow(&mut bits, true);
        flow(&mut wrapped, false);
        // `usize::MAX` is Java's own maximum only while every place it reaches agrees on it.
        let maxed = reach(&out, self.marked(MAXED));
        let mut meets: Vec<(usize, usize)> = Vec::new();
        for (a, b, link) in &self.links {
            if *link == Link::Into {
                meets.push((root[*a as usize], root[*b as usize]));
            }
        }
        meets.extend(
            self.pairs
                .iter()
                .map(|(a, b)| (root[*a as usize], root[*b as usize])),
        );
        meets.retain(|(a, b)| a != b && maxed[*a]);
        loop {
            let raw = |c: usize| if long[c] { bits[c] } else { wrapped[c] };
            let odd: Vec<usize> = meets
                .iter()
                .filter(|(a, b)| {
                    long[*a] != long[*b] && !(raw(*a) && raw(*b)) || raw(*a) != raw(*b)
                })
                .flat_map(|(a, b)| [*a, *b])
                .collect();
            if odd.is_empty() {
                break;
            }
            for c in odd {
                (bits[c], wrapped[c]) = (true, true);
            }
            flow(&mut bits, true);
            flow(&mut wrapped, false);
        }
        let by_hand = self
            .ops
            .iter()
            .filter(|o| (o.product || o.sum) && long[root[o.result as usize]])
            .filter(|o| !o.operands.iter().any(|k| long[root[*k as usize]]))
            .map(|o| o.node.clone())
            .collect();
        Solved {
            root,
            long,
            bits,
            wrapped,
            by_hand,
            casts: self.casts,
        }
    }

    fn marked(&self, mark: u32) -> Vec<bool> {
        self.marks.iter().map(|m| m & mark != 0).collect()
    }

    // `(h ^ x) % n` needs all of `h`, `(h ^ x) & 7` only its low bits.
    fn need_whole(&mut self, root: &[usize], into: &[Vec<(usize, Link)>]) {
        let masks: Vec<_> = (self.masks.iter())
            .map(|(a, b, o)| (root[*a as usize], root[*b as usize], root[*o as usize]))
            .collect();
        let mut work: Vec<usize> = (0..into.len())
            .filter(|c| self.marks[*c] & WHOLE != 0)
            .collect();
        while let Some(c) = work.pop() {
            let kept = into[c]
                .iter()
                .filter(|(_, l)| matches!(l, Link::Into | Link::Keep));
            let mut from: Vec<usize> = kept.map(|(a, _)| *a).collect();
            let large = |c: usize| self.marks[c] & (SOURCE | BITS | LONG | GROWS) != 0;
            for (a, b, _) in masks
                .iter()
                .filter(|m| m.2 == c && large(m.0) && large(m.1))
            {
                from.extend([*a, *b]);
            }
            for a in from {
                if self.marks[a] & WHOLE == 0 {
                    self.marks[a] |= WHOLE;
                    work.push(a);
                }
            }
        }
    }

    // `usize::MAX` that is printed or computed with has to be the real one all the way.
    fn limits(&mut self, root: &[usize], out: &[Vec<(usize, Link)>], into: &[Vec<(usize, Link)>]) {
        for (mark, full) in [(MAXED, LONG | BITS), (EDGE, LONG)] {
            let held = reach(out, self.marked(mark));
            let mut marker = self.marked(MARKER);
            for (a, c) in &self.named {
                marker[root[*a as usize]] |= held[root[*c as usize]];
            }
            let marker = reach(out, marker);
            let counts = |c: usize| held[c] && (mark == EDGE || !marker[c]);
            let mut work: Vec<usize> = (0..held.len())
                .filter(|c| self.marks[*c] & READ != 0 && counts(*c))
                .collect();
            let mut seen: HashSet<usize> = work.iter().copied().collect();
            while let Some(c) = work.pop() {
                self.marks[c] |= full;
                let from = into[c].iter().filter(|(_, l)| *l == Link::Into);
                work.extend(
                    from.map(|(a, _)| *a)
                        .filter(|a| counts(*a) && seen.insert(*a)),
                );
            }
        }
    }

    // What ends up as an index is made of indexes.
    fn hold_back(&mut self, into: &[Vec<(usize, Link)>]) {
        let mut work: Vec<usize> = (0..into.len())
            .filter(|c| self.marks[*c] & (INT | INDEX | LOOSE) != 0)
            .collect();
        while let Some(c) = work.pop() {
            for (from, link) in &into[c] {
                let index = self.marks[c] & INDEX != 0;
                let add = match link {
                    Link::Into | Link::Keep | Link::Bound if index => INDEX,
                    Link::Half if index => LOOSE,
                    // Cut to an `int` right away.
                    Link::Into
                        if self.marks[c] & INT != 0 && self.marks[*from] & (PLACE | BOXED) == 0 =>
                    {
                        LOOSE
                    }
                    // Only the expression itself: a place has other uses.
                    Link::Keep | Link::Half if self.marks[*from] & (PLACE | BOXED) == 0 => LOOSE,
                    _ => continue,
                };
                if self.marks[*from] & add == 0 {
                    self.marks[*from] |= add;
                    work.push(*from);
                }
            }
        }
    }

    // `a = a + b`, `fib(n - 1) + fib(n - 2)`: a sum that feeds itself. Also a sum of two inputs.
    fn find_sums(&mut self, root: &[usize], out: &[Vec<(usize, Link)>]) {
        let mut parsed: Vec<bool> = self.marks.iter().map(|m| m & PARSED != 0).collect();
        let mut work: Vec<usize> = (0..parsed.len()).filter(|c| parsed[*c]).collect();
        while let Some(c) = work.pop() {
            for (to, link) in &out[c] {
                if matches!(link, Link::Into | Link::Keep) && !parsed[*to] {
                    parsed[*to] = true;
                    work.push(*to);
                }
            }
        }
        let reaches = |from: usize, goal: &[usize]| {
            let mut seen = HashSet::from([from]);
            let mut work = vec![from];
            while let Some(c) = work.pop() {
                if goal.contains(&c) {
                    return true;
                }
                for (to, link) in &out[c] {
                    if matches!(link, Link::Into | Link::Keep) && seen.insert(*to) {
                        work.push(*to);
                    }
                }
            }
            false
        };
        for op in self.ops.iter_mut().filter(|o| o.sum) {
            let operands: Vec<usize> = op.operands.iter().map(|o| root[*o as usize]).collect();
            op.sum = operands.len() == 2 && operands.iter().all(|o| parsed[*o])
                || reaches(root[op.result as usize], &operands);
        }
    }

    // A number read from the input and then multiplied or summed can be any size itself.
    fn inputs(
        &self,
        root: &[usize],
        asked: &HashSet<usize>,
        into: &[Vec<(usize, Link)>],
        long: &mut [bool],
    ) {
        let summed = self.summed.iter().map(|s| root[*s as usize]);
        let mut seen: HashSet<usize> = asked.iter().copied().chain(summed).collect();
        let mut work: Vec<usize> = seen.iter().copied().collect();
        while let Some(c) = work.pop() {
            let m = self.marks[c];
            long[c] |= m & PARSED != 0 && m & (INT | INDEX | LOOSE) == 0;
            for (from, link) in &into[c] {
                if *link == Link::Into && seen.insert(*from) {
                    work.push(*from);
                }
            }
        }
    }

    fn spread(
        &self,
        root: &[usize],
        out: &[Vec<(usize, Link)>],
        long: &mut [bool],
        small: &mut [bool],
    ) {
        let mut work: Vec<usize> = (0..long.len()).filter(|c| long[*c]).collect();
        while let Some(c) = work.pop() {
            for (to, link) in &out[c] {
                let open = self.marks[*to] & (INT | INDEX) == 0;
                let (now, tiny) = match link {
                    Link::Into => (open && !small[c], false),
                    Link::Keep | Link::Half | Link::Part => (true, small[c]),
                    Link::Within => (true, true),
                    Link::Bound => (false, false),
                };
                if now && (!long[*to] || small[*to] && !tiny) {
                    long[*to] = true;
                    small[*to] = tiny;
                    work.push(*to);
                }
            }
            for op in self.ops.iter().filter(|o| o.within) {
                let r = root[op.result as usize];
                let large = |o: &u32| long[root[*o as usize]] && !small[root[*o as usize]];
                if small[r] && op.operands.iter().all(large) {
                    small[r] = false;
                    work.push(r);
                }
            }
        }
    }

    // A plain variable that is multiplied, or takes the remainder of a `long`, is a `long` too,
    // unless it would then need a cast somewhere.
    fn optional(
        &self,
        asked: &HashSet<usize>,
        out: &[Vec<(usize, Link)>],
        into: &[Vec<(usize, Link)>],
        long: &mut [bool],
        small: &[bool],
    ) {
        let free = |c: usize| {
            let m = self.marks[c];
            m & PLACE != 0
                && m & (INT | INDEX | LOOSE | BOXED | LENGTH) == 0
                && !into[c]
                    .iter()
                    .any(|(from, _)| self.marks[*from] & LENGTH != 0)
        };
        let mut picked: HashSet<usize> = HashSet::new();
        let mut work: Vec<usize> = asked.iter().copied().collect();
        for c in 0..long.len() {
            if long[c] && small[c] {
                let places = out[c].iter().filter(|(_, l)| *l == Link::Into);
                work.extend(places.map(|(to, _)| *to));
            }
        }
        while let Some(c) = work.pop() {
            if !long[c] && free(c) && picked.insert(c) {
                work.extend(out[c].iter().map(|(to, _)| *to));
            }
        }
        // Follows a picked value through expressions to every place it lands in.
        let fits = |c: usize, picked: &HashSet<usize>| {
            let mut seen = HashSet::from([c]);
            let mut work = vec![c];
            while let Some(c) = work.pop() {
                for (to, link) in &out[c] {
                    if long[*to] || picked.contains(to) || *link == Link::Bound {
                        continue;
                    }
                    let place = self.marks[*to] & (PLACE | BOXED | INT) != 0;
                    if place || *link == Link::Into {
                        return false;
                    }
                    if seen.insert(*to) {
                        work.push(*to);
                    }
                }
            }
            true
        };
        loop {
            let keep: HashSet<usize> = picked
                .iter()
                .copied()
                .filter(|c| fits(*c, &picked))
                .collect();
            if keep.len() == picked.len() {
                break;
            }
            picked = keep;
        }
        for c in picked {
            long[c] = true;
        }
    }

    // `total + a * b` multiplies as `long` too: Java would do it in `int` first.
    fn inside_long(&mut self, root: &[usize], long: &mut [bool]) {
        let by_result: HashMap<usize, usize> = self
            .ops
            .iter()
            .enumerate()
            .map(|(i, o)| (root[o.result as usize], i))
            .collect();
        let elastic: HashSet<usize> = self.elastic.iter().map(|s| root[*s as usize]).collect();
        let mut work: Vec<usize> = (0..self.ops.len())
            .filter(|i| long[root[self.ops[*i].result as usize]])
            .collect();
        while let Some(i) = work.pop() {
            let operands = self.ops[i].operands.clone();
            for k in operands.iter().map(|k| root[*k as usize]) {
                if long[k] {
                    continue;
                }
                if elastic.contains(&k) {
                    long[k] = true;
                }
                if let Some(child) = by_result.get(&k) {
                    let child_op = &mut self.ops[*child];
                    child_op.product |= child_op.timid;
                    long[k] = child_op.product || child_op.sum;
                    work.push(*child);
                }
            }
        }
    }
}

pub struct Solved {
    root: Vec<usize>,
    long: Vec<bool>,
    bits: Vec<bool>,
    wrapped: Vec<bool>,
    pub by_hand: HashSet<SyntaxNode>,
    pub casts: Vec<Cast>,
}

impl Solved {
    pub fn is_long(&self, s: u32) -> bool {
        self.long[self.root[s as usize]]
    }

    pub fn is_bits(&self, s: u32) -> bool {
        self.bits[self.root[s as usize]]
    }

    pub fn is_wrapped(&self, s: u32) -> bool {
        self.wrapped[self.root[s as usize]]
    }
}

// Everything the values of `from` get to unchanged, or as an operand.
fn reach(out: &[Vec<(usize, Link)>], mut from: Vec<bool>) -> Vec<bool> {
    let mut work: Vec<usize> = (0..from.len()).filter(|c| from[*c]).collect();
    while let Some(c) = work.pop() {
        for (to, link) in &out[c] {
            if !from[*to] && matches!(link, Link::Into | Link::Keep) {
                from[*to] = true;
                work.push(*to);
            }
        }
    }
    from
}
