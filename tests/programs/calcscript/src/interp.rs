use crate::ast::{Expr, Function, Op, Stmt};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

#[derive(Clone)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    Text(Rc<str>),
    List(Rc<RefCell<Vec<Value>>>),
    Closure { function: Rc<Function>, env: Env },
    Native(&'static str, fn(&mut Interp, &[Value]) -> Result<Value, RuntimeError>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeError {
    Undefined(String),
    Type { expected: &'static str, found: String },
    Index(f64, usize),
    Arity { name: String, want: usize, got: usize },
    DivideByZero,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeError::Undefined(n) => write!(f, "undefined variable {n}"),
            RuntimeError::Type { expected, found } => write!(f, "expected {expected}, found {found}"),
            RuntimeError::Index(i, len) => write!(f, "index {i} out of range for length {len}"),
            RuntimeError::Arity { name, want, got } => write!(f, "{name} takes {want} argument(s), got {got}"),
            RuntimeError::DivideByZero => f.write_str("division by zero"),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => write!(f, "nil"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Number(n) => write!(f, "{n}"),
            Value::Text(s) => write!(f, "{s}"),
            Value::List(items) => {
                write!(f, "[")?;
                for (i, v) in items.borrow().iter().enumerate() {
                    write!(f, "{}{v}", if i == 0 { "" } else { ", " })?;
                }
                write!(f, "]")
            }
            Value::Closure { function, .. } => write!(f, "<fn {}>", function.name),
            Value::Native(name, _) => write!(f, "<native {name}>"),
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b) || *a.borrow() == *b.borrow(),
            _ => false,
        }
    }
}

impl Value {
    fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "bool",
            Value::Number(_) => "number",
            Value::Text(_) => "text",
            Value::List(_) => "list",
            Value::Closure { .. } | Value::Native(..) => "function",
        }
    }

    fn number(&self) -> Result<f64, RuntimeError> {
        if let Value::Number(n) = self { Ok(*n) } else { Err(type_error("number", self)) }
    }
}

fn type_error(expected: &'static str, found: &Value) -> RuntimeError {
    RuntimeError::Type { expected, found: found.type_name().to_string() }
}

pub type Env = Rc<Scope>;

pub struct Scope {
    vars: RefCell<HashMap<String, Value>>,
    parent: Option<Env>,
}

impl Scope {
    fn child(parent: &Env) -> Env {
        Rc::new(Scope { vars: RefCell::new(HashMap::new()), parent: Some(Rc::clone(parent)) })
    }

    fn get(&self, name: &str) -> Option<Value> {
        self.vars.borrow().get(name).cloned().or_else(|| self.parent.as_ref()?.get(name))
    }

    fn set(&self, name: &str, value: Value) -> Result<(), RuntimeError> {
        if let Some(slot) = self.vars.borrow_mut().get_mut(name) {
            *slot = value;
            return Ok(());
        }
        match &self.parent {
            Some(p) => p.set(name, value),
            None => Err(RuntimeError::Undefined(name.to_string())),
        }
    }

    fn define(&self, name: impl Into<String>, value: Value) {
        self.vars.borrow_mut().insert(name.into(), value);
    }
}

enum Flow {
    Next(Value),
    Return(Value),
}

pub struct Interp {
    globals: Env,
    output: Vec<String>,
}

impl Interp {
    pub fn with_builtins() -> Self {
        let globals = Rc::new(Scope { vars: Default::default(), parent: None });
        globals.define("print", Value::Native("print", |it, args| {
            let line: Vec<String> = args.iter().map(ToString::to_string).collect();
            it.output.push(line.join(" "));
            Ok(Value::Nil)
        }));
        globals.define("len", Value::Native("len", |_, args| match args {
            [Value::List(items)] => Ok(Value::Number(items.borrow().len() as f64)),
            [Value::Text(s)] => Ok(Value::Number(s.chars().count() as f64)),
            [other] => Err(type_error("list or text", other)),
            _ => Err(RuntimeError::Arity { name: "len".into(), want: 1, got: args.len() }),
        }));
        Interp { globals, output: vec![] }
    }

    pub fn take_output(&mut self) -> Vec<String> {
        std::mem::take(&mut self.output)
    }

    pub fn run(&mut self, program: &[Stmt]) -> Result<Value, RuntimeError> {
        let env = self.globals.clone();
        match self.block(program, &env)? {
            Flow::Next(v) | Flow::Return(v) => Ok(v),
        }
    }

    fn block(&mut self, stmts: &[Stmt], env: &Env) -> Result<Flow, RuntimeError> {
        let mut last = Value::Nil;
        for s in stmts {
            match self.stmt(s, env)? {
                Flow::Next(v) => last = v,
                done @ Flow::Return(_) => return Ok(done),
            }
        }
        Ok(Flow::Next(last))
    }

    fn stmt(&mut self, stmt: &Stmt, env: &Env) -> Result<Flow, RuntimeError> {
        match stmt {
            Stmt::Expr(e) => return Ok(Flow::Next(self.eval(e, env)?)),
            Stmt::Let(name, e) => {
                let v = self.eval(e, env)?;
                env.define(name.as_str(), v);
            }
            Stmt::Assign { target: Expr::Name(name), value } => {
                let v = self.eval(value, env)?;
                env.set(name, v)?;
            }
            Stmt::Assign { target: Expr::Index(list, index), value } => {
                let list = self.eval(list, env)?;
                let index = self.eval(index, env)?.number()?;
                let value = self.eval(value, env)?;
                let Value::List(items) = &list else { return Err(type_error("list", &list)) };
                let mut items = items.borrow_mut();
                let len = items.len();
                *items.get_mut(index as usize).ok_or(RuntimeError::Index(index, len))? = value;
            }
            Stmt::Assign { .. } => return Err(RuntimeError::Type { expected: "assignable", found: "expression".to_string() }),
            Stmt::If { cond, then, otherwise } => {
                if self.eval(cond, env)?.truthy() {
                    return self.block(then, &Scope::child(env));
                } else if let Some(body) = otherwise {
                    return self.block(body, &Scope::child(env));
                }
            }
            Stmt::While(cond, body) => {
                while self.eval(cond, env)?.truthy() {
                    if let Flow::Return(v) = self.block(body, &Scope::child(env))? {
                        return Ok(Flow::Return(v));
                    }
                }
            }
            Stmt::Function(f) => env.define(f.name.clone(), Value::Closure { function: f.clone(), env: env.clone() }),
            Stmt::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(e, env)?,
                    None => Value::Nil,
                };
                return Ok(Flow::Return(v));
            }
        }
        Ok(Flow::Next(Value::Nil))
    }

    fn eval(&mut self, e: &Expr, env: &Env) -> Result<Value, RuntimeError> {
        Ok(match e {
            Expr::Number(n) => Value::Number(*n),
            Expr::Text(s) => Value::Text(s.clone()),
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Nil => Value::Nil,
            Expr::Name(n) => env.get(n).ok_or_else(|| RuntimeError::Undefined(n.clone()))?,
            Expr::List(items) => {
                let values = items.iter().map(|i| self.eval(i, env)).collect::<Result<Vec<_>, _>>()?;
                Value::List(Rc::new(RefCell::new(values)))
            }
            Expr::Not(e) => Value::Bool(!self.eval(e, env)?.truthy()),
            Expr::Negate(e) => Value::Number(-self.eval(e, env)?.number()?),
            Expr::Binary(Op::And, a, b) => {
                let left = self.eval(a, env)?;
                if left.truthy() { self.eval(b, env)? } else { left }
            }
            Expr::Binary(Op::Or, a, b) => {
                let left = self.eval(a, env)?;
                if left.truthy() { left } else { self.eval(b, env)? }
            }
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.eval(a, env)?, self.eval(b, env)?);
                self.binary(*op, a, b)?
            }
            Expr::Index(list, index) => {
                let list = self.eval(list, env)?;
                let i = self.eval(index, env)?.number()?;
                match &list {
                    Value::List(items) => {
                        let items = items.borrow();
                        items.get(i as usize).cloned().ok_or(RuntimeError::Index(i, items.len()))?
                    }
                    other => return Err(type_error("list", other)),
                }
            }
            Expr::Call { callee, args } => {
                let f = self.eval(callee, env)?;
                let mut values = Vec::with_capacity(args.len());
                for a in args {
                    values.push(self.eval(a, env)?);
                }
                self.call(f, values)?
            }
        })
    }

    fn binary(&self, op: Op, a: Value, b: Value) -> Result<Value, RuntimeError> {
        if op == Op::Equal {
            return Ok(Value::Bool(a == b));
        }
        if let (Op::Add, Value::Text(x), Value::Text(y)) = (op, &a, &b) {
            return Ok(Value::Text(format!("{x}{y}").into()));
        }
        let (x, y) = (a.number()?, b.number()?);
        Ok(match op {
            Op::Add => Value::Number(x + y),
            Op::Sub => Value::Number(x - y),
            Op::Mul => Value::Number(x * y),
            Op::Div | Op::Rem if y == 0.0 => return Err(RuntimeError::DivideByZero),
            Op::Div => Value::Number(x / y),
            Op::Rem => Value::Number(x % y),
            Op::Less => Value::Bool(x < y),
            Op::Equal | Op::And | Op::Or => unreachable!("handled above"),
        })
    }

    fn call(&mut self, callee: Value, args: Vec<Value>) -> Result<Value, RuntimeError> {
        match callee {
            Value::Native(_, f) => f(self, &args),
            Value::Closure { function, env } => {
                if function.params.len() != args.len() {
                    return Err(RuntimeError::Arity { name: function.name.clone(), want: function.params.len(), got: args.len() });
                }
                let scope = Scope::child(&env);
                for (p, a) in function.params.iter().zip(args) {
                    scope.define(p.clone(), a);
                }
                match self.block(&function.body, &scope)? {
                    Flow::Return(v) => Ok(v),
                    Flow::Next(_) => Ok(Value::Nil),
                }
            }
            other => Err(type_error("function", &other)),
        }
    }
}
