use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone)]
enum Gate {
    Input,
    Not(String),
    And(Vec<String>),
    Or(Vec<String>),
    Xor(String, String),
}

impl Gate {
    fn inputs(&self) -> Vec<&str> {
        match self {
            Gate::Input => vec![],
            Gate::Not(a) => vec![a],
            Gate::And(xs) | Gate::Or(xs) => xs.iter().map(|s| s.as_str()).collect(),
            Gate::Xor(a, b) => vec![a.as_str(), b.as_str()],
        }
    }
}

#[derive(Debug, PartialEq)]
enum BuildError {
    Syntax(usize),
    Undefined { gate: String, wire: String },
    Loop(Vec<String>),
}

#[derive(Debug)]
struct Circuit {
    gates: BTreeMap<String, Gate>,
    order: Vec<String>,
}

fn parse_gate(expr: &str) -> Option<Gate> {
    let words: Vec<&str> = expr.split_whitespace().collect();
    Some(match words.as_slice() {
        ["input"] => Gate::Input,
        ["not", a] => Gate::Not(a.to_string()),
        ["and", rest @ ..] if rest.len() > 1 => Gate::And(rest.iter().map(|s| s.to_string()).collect()),
        ["or", rest @ ..] if rest.len() > 1 => Gate::Or(rest.iter().map(|s| s.to_string()).collect()),
        ["xor", a, b] => Gate::Xor(a.to_string(), b.to_string()),
        _ => return None,
    })
}

impl Circuit {
    fn build(src: &str) -> Result<Circuit, BuildError> {
        let mut gates = BTreeMap::new();
        for (n, line) in src.lines().map(str::trim).enumerate().filter(|(_, l)| !l.is_empty()) {
            let (name, expr) = line.split_once('=').ok_or(BuildError::Syntax(n + 1))?;
            let gate = parse_gate(expr).ok_or(BuildError::Syntax(n + 1))?;
            gates.insert(name.trim().to_string(), gate);
        }
        for (name, gate) in &gates {
            if let Some(w) = gate.inputs().into_iter().find(|w| !gates.contains_key(*w)) {
                return Err(BuildError::Undefined { gate: name.clone(), wire: w.to_string() });
            }
        }
        let mut circuit = Circuit { gates, order: vec![] };
        let mut done = HashSet::new();
        let names: Vec<String> = circuit.gates.keys().cloned().collect();
        for name in names {
            circuit.visit(&name, &mut done, &mut vec![])?;
        }
        Ok(circuit)
    }

    fn visit(&mut self, name: &str, done: &mut HashSet<String>, path: &mut Vec<String>) -> Result<(), BuildError> {
        if done.contains(name) {
            return Ok(());
        }
        if let Some(start) = path.iter().position(|p| p == name) {
            let mut cycle = path[start..].to_vec();
            cycle.push(name.to_string());
            return Err(BuildError::Loop(cycle));
        }
        path.push(name.to_string());
        let inputs: Vec<String> = self.gates[name].inputs().iter().map(|s| s.to_string()).collect();
        for input in &inputs {
            self.visit(input, done, path)?;
        }
        path.pop();
        done.insert(name.to_string());
        self.order.push(name.to_string());
        Ok(())
    }

    fn eval(&self, inputs: &HashMap<&str, bool>) -> BTreeMap<&str, bool> {
        let mut wires: BTreeMap<&str, bool> = BTreeMap::new();
        for name in &self.order {
            let value = match &self.gates[name] {
                Gate::Input => inputs.get(name.as_str()).copied().unwrap_or(false),
                Gate::Not(a) => !wires[a.as_str()],
                Gate::And(xs) => xs.iter().all(|x| wires[x.as_str()]),
                Gate::Or(xs) => xs.iter().any(|x| wires[x.as_str()]),
                Gate::Xor(a, b) => wires[a.as_str()] ^ wires[b.as_str()],
            };
            wires.insert(name, value);
        }
        wires
    }

    fn truth_table(&self, outputs: &[&str]) {
        let inputs: Vec<&String> = self.gates.iter().filter(|(_, g)| matches!(g, Gate::Input)).map(|(n, _)| n).collect();
        println!("{} | {}", inputs.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "), outputs.join(" "));
        for bits in 0u32..1 << inputs.len() {
            let given: HashMap<&str, bool> =
                inputs.iter().enumerate().map(|(i, n)| (n.as_str(), bits >> (inputs.len() - 1 - i) & 1 == 1)).collect();
            let wires = self.eval(&given);
            let left: Vec<String> = inputs.iter().map(|n| u8::from(given[n.as_str()]).to_string()).collect();
            let right: Vec<String> =
                outputs.iter().map(|o| format!("{:>w$}", wires[o] as i32, w = o.len())).collect();
            println!("{} | {}", left.join(" "), right.join(" "));
        }
    }
}

fn main() {
    let adder = "
        a = input
        b = input
        cin = input
        half = xor a b
        sum = xor half cin
        c1 = and a b
        c2 = and half cin
        carry = or c1 c2
        odd = not carry
    ";
    let c = Circuit::build(adder).unwrap();
    println!("{:?}", c.order);
    c.truth_table(&["sum", "carry", "odd"]);
    println!("{:?}", c.gates["carry"]);
    for bad in ["a = input\nb = and a", "x = not y", "p = not q\nq = not r\nr = not p", "nothing"] {
        println!("{:?}", Circuit::build(bad).unwrap_err());
    }
}
