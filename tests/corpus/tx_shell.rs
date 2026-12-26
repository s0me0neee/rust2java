use std::collections::HashMap;
use std::io::{self, BufRead};

#[derive(Debug, PartialEq, Clone)]
enum Token {
    Word(String),
    Pipe,
    Assign(String, String),
}

type Env = HashMap<String, String>;

fn expand(name: &str, env: &Env) -> String {
    env.get(name).cloned().unwrap_or_default()
}

fn tokenize(line: &str, env: &Env) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut tokens = Vec::new();
    while i < chars.len() {
        match chars[i] {
            c if c.is_whitespace() => i += 1,
            '|' => {
                tokens.push(Token::Pipe);
                i += 1;
            }
            '#' => break,
            _ => {
                let mut word = String::new();
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '|' {
                    match chars[i] {
                        q @ ('\'' | '"') => {
                            let start = i + 1;
                            let end = chars[start..]
                                .iter()
                                .position(|&c| c == q)
                                .map(|p| p + start)
                                .ok_or_else(|| format!("missing closing {q}"))?;
                            word.extend(&chars[start..end]);
                            i = end + 1;
                        }
                        '$' => {
                            let mut name = String::new();
                            i += 1;
                            while let Some(c) = chars.get(i).filter(|c| c.is_alphanumeric() || **c == '_') {
                                name.push(*c);
                                i += 1;
                            }
                            word += &expand(&name, env);
                        }
                        c => {
                            word.push(c);
                            i += 1;
                        }
                    }
                }
                match word.split_once('=') {
                    Some((k, v)) if tokens.is_empty() && !k.is_empty() => {
                        tokens.push(Token::Assign(k.to_string(), v.to_string()))
                    }
                    _ => tokens.push(Token::Word(word)),
                }
            }
        }
    }
    Ok(tokens)
}

fn run_builtin(args: &[String], input: Vec<String>) -> Result<Vec<String>, String> {
    let (cmd, rest) = args.split_first().ok_or("empty command")?;
    Ok(match cmd.as_str() {
        "echo" => vec![rest.join(" ")],
        "seq" => {
            let n: i32 = rest.first().ok_or("seq: missing count")?.parse().map_err(|e| format!("seq: {e}"))?;
            (1..=n).map(|x| x.to_string()).collect()
        }
        "split" => input.iter().flat_map(|l| l.split(' ').map(String::from)).collect(),
        "upper" => input.into_iter().map(|l| l.to_uppercase()).collect(),
        "rev" => input.iter().map(|l| l.chars().rev().collect()).collect(),
        "sort" => {
            let mut v = input;
            v.sort_unstable();
            if rest.iter().any(|a| a == "-r") {
                v.reverse();
            }
            v
        }
        "uniq" => {
            let mut v = input;
            v.dedup();
            v
        }
        "grep" => {
            let pat = rest.first().ok_or_else(|| "grep: missing pattern".to_string())?;
            input.into_iter().filter(|l| l.contains(pat.as_str())).collect()
        }
        "head" => {
            let n = rest.first().and_then(|s| s.parse().ok()).unwrap_or(2);
            input.into_iter().take(n).collect()
        }
        "wc" => {
            let words: usize = input.iter().map(|l| l.split_whitespace().count()).sum();
            vec![format!("{} {}", input.len(), words)]
        }
        other => return Err(format!("{other}: command not found")),
    })
}

fn execute(tokens: &[Token], env: &mut Env) -> Result<Vec<String>, String> {
    if let [Token::Assign(k, v), rest @ ..] = tokens {
        env.insert(k.clone(), v.clone());
        return if rest.is_empty() { Ok(vec![]) } else { execute(rest, env) };
    }
    let mut data = Vec::new();
    for stage in tokens.split(|t| *t == Token::Pipe) {
        let args: Vec<String> = stage
            .iter()
            .filter_map(|t| if let Token::Word(w) = t { Some(w.clone()) } else { None })
            .collect();
        data = run_builtin(&args, data)?;
    }
    Ok(data)
}

fn main() {
    let mut env = Env::new();
    env.insert("USER".into(), "ann".into());
    let mut failures = 0;
    for (n, line) in io::stdin().lock().lines().enumerate() {
        let line = line.expect("readable input");
        let result = tokenize(&line, &env).and_then(|t| execute(&t, &mut env));
        match result {
            Ok(lines) if lines.is_empty() => {}
            Ok(lines) => lines.iter().for_each(|l| println!("{l}")),
            Err(e) => {
                failures += 1;
                println!("line {}: {e}", n + 1);
            }
        }
    }
    let mut names: Vec<_> = env.iter().collect();
    names.sort();
    println!("{names:?}");
    if failures > 0 {
        std::process::exit(failures);
    }
}
