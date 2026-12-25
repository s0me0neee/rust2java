use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Push(i64),
    Pop,
    Dup,
    Swap,
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Eq,
    Load(u8),
    Store(u8),
    Jmp(usize),
    Jz(usize),
    Call(usize),
    Ret,
    Print,
    Halt,
}

#[derive(Debug, PartialEq)]
enum Fault {
    StackUnderflow { pc: usize, op: Op },
    DivideByZero(usize),
    PcOutOfRange(usize),
    StepLimit,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::StackUnderflow { pc, op } => write!(f, "stack underflow at {pc} ({op:?})"),
            Fault::DivideByZero(pc) => write!(f, "divide by zero at {pc}"),
            Fault::PcOutOfRange(pc) => write!(f, "pc {pc} out of range"),
            Fault::StepLimit => f.pad("step limit"),
        }
    }
}

struct Frame {
    return_to: usize,
    locals: [i64; 4],
}

struct Vm<'p> {
    program: &'p [Op],
    stack: Vec<i64>,
    frames: Vec<Frame>,
    pc: usize,
    steps: usize,
    output: Vec<String>,
}

impl<'p> Vm<'p> {
    fn new(program: &'p [Op]) -> Self {
        Vm { program, stack: vec![], frames: vec![Frame { return_to: usize::MAX, locals: [0; 4] }], pc: 0, steps: 0, output: vec![] }
    }

    fn pop(&mut self, op: Op) -> Result<i64, Fault> {
        self.stack.pop().ok_or(Fault::StackUnderflow { pc: self.pc - 1, op })
    }

    fn binary(&mut self, op: Op, f: fn(i64, i64) -> i64) -> Result<(), Fault> {
        let b = self.pop(op)?;
        let a = self.pop(op)?;
        self.stack.push(f(a, b));
        Ok(())
    }

    fn step(&mut self) -> Result<bool, Fault> {
        let op = *self.program.get(self.pc).ok_or(Fault::PcOutOfRange(self.pc))?;
        self.pc += 1;
        self.steps += 1;
        if self.steps > 10_000 {
            return Err(Fault::StepLimit);
        }
        match op {
            Op::Push(n) => self.stack.push(n),
            Op::Pop => {
                self.pop(op)?;
            }
            Op::Dup => {
                let v = self.pop(op)?;
                self.stack.extend([v, v]);
            }
            Op::Swap => {
                let n = self.stack.len();
                if n < 2 {
                    return Err(Fault::StackUnderflow { pc: self.pc - 1, op });
                }
                self.stack.swap(n - 1, n - 2);
            }
            Op::Add => self.binary(op, |a, b| a.wrapping_add(b))?,
            Op::Sub => self.binary(op, |a, b| a - b)?,
            Op::Mul => self.binary(op, i64::wrapping_mul)?,
            Op::Lt => self.binary(op, |a, b| (a < b) as i64)?,
            Op::Eq => self.binary(op, |a, b| i64::from(a == b))?,
            Op::Div => {
                if self.stack.last() == Some(&0) {
                    return Err(Fault::DivideByZero(self.pc - 1));
                }
                self.binary(op, |a, b| a / b)?
            }
            Op::Load(slot) => {
                let v = self.frames.last().unwrap().locals[slot as usize];
                self.stack.push(v);
            }
            Op::Store(slot) => {
                let v = self.pop(op)?;
                self.frames.last_mut().unwrap().locals[slot as usize] = v;
            }
            Op::Jmp(to) => self.pc = to,
            Op::Jz(to) => {
                if self.pop(op)? == 0 {
                    self.pc = to;
                }
            }
            Op::Call(to) => {
                self.frames.push(Frame { return_to: self.pc, locals: [0; 4] });
                self.pc = to;
            }
            Op::Ret => {
                let frame = self.frames.pop().expect("frame");
                self.pc = frame.return_to;
            }
            Op::Print => {
                let v = self.pop(op)?;
                self.output.push(v.to_string());
            }
            Op::Halt => return Ok(false),
        }
        Ok(true)
    }

    fn run(mut self) -> (Vec<String>, usize, Option<Fault>) {
        loop {
            match self.step() {
                Ok(true) => continue,
                Ok(false) => break (self.output, self.steps, None),
                Err(fault) => break (self.output, self.steps, Some(fault)),
            }
        }
    }
}

fn assemble(source: &str) -> Result<Vec<Op>, String> {
    let mut labels = HashMap::new();
    let mut lines = Vec::new();
    for line in source.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(label) = line.strip_suffix(':') {
            labels.insert(label, lines.len());
        } else {
            lines.push(line);
        }
    }
    let target = |arg: Option<&str>| -> Result<usize, String> {
        let name = arg.ok_or("missing label")?;
        labels.get(name).copied().ok_or_else(|| format!("no label {name}"))
    };
    lines
        .iter()
        .map(|line| {
            let mut it = line.split(' ');
            let op = it.next().unwrap();
            let arg = it.next();
            let num = || arg.ok_or("missing number".to_string())?.parse::<i64>().map_err(|e| format!("{op}: {e}"));
            Ok(match op.to_lowercase().as_str() {
                "push" => Op::Push(num()?),
                "load" => Op::Load(num()? as u8),
                "store" => Op::Store(num()? as u8),
                "jmp" => Op::Jmp(target(arg)?),
                "jz" => Op::Jz(target(arg)?),
                "call" => Op::Call(target(arg)?),
                "pop" => Op::Pop,
                "dup" => Op::Dup,
                "swap" => Op::Swap,
                "add" => Op::Add,
                "sub" => Op::Sub,
                "mul" => Op::Mul,
                "div" => Op::Div,
                "lt" => Op::Lt,
                "eq" => Op::Eq,
                "ret" => Op::Ret,
                "print" => Op::Print,
                "halt" => Op::Halt,
                other => return Err(format!("unknown op {other}")),
            })
        })
        .collect()
}

const FACTORIALS: &str = "
    push 1
    store 0
loop:
    load 0
    push 10
    lt
    jz done
    load 0
    call fact
    print
    load 0
    push 3
    add
    store 0
    jmp loop
done:
    halt
fact:
    dup
    push 2
    lt
    jz recurse
    pop
    push 1
    ret
recurse:
    dup
    push 1
    sub
    call fact
    mul
    ret
";

fn main() {
    let program = assemble(FACTORIALS).unwrap();
    println!("{} ops, first {:?}, last {:?}", program.len(), program[0], program.last().unwrap());
    let (out, steps, fault) = Vm::new(&program).run();
    println!("{} in {steps} steps, fault {fault:?}", out.join(" "));

    for src in ["push 1\npush 0\ndiv", "add", "spin:\njmp spin", "push 2\nprint", "push 1\nswap"] {
        let ops = assemble(src).unwrap();
        let (out, _, fault) = Vm::new(&ops).run();
        println!("{:<4}{}", out.len(), fault.map(|f| f.to_string()).unwrap_or("ok".into()));
    }
    for src in ["jmp nowhere", "push x", "push", "frob 1"] {
        println!("{:?}", assemble(src));
    }
    println!("[{:>12}]", Fault::StepLimit);
}
