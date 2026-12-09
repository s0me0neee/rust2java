use std::io::{self, Read};

fn mix(values: &[i64], key: i64, rounds: usize) -> i64 {
    let nums: Vec<i64> = values.iter().map(|v| v * key).collect();
    let n = nums.len();
    // positions[i] is the current slot of original element i
    let mut order: Vec<usize> = (0..n).collect();
    for _ in 0..rounds {
        for i in 0..n {
            let at = order.iter().position(|&o| o == i).unwrap();
            order.remove(at);
            let target = (at as i64 + nums[i]).rem_euclid(n as i64 - 1) as usize;
            order.insert(target, i);
        }
    }
    let zero = nums.iter().position(|&v| v == 0).unwrap();
    let start = order.iter().position(|&o| o == zero).unwrap();
    [1000, 2000, 3000].iter().map(|off| nums[order[(start + off) % n]]).sum()
}

fn main() {
    let mut s = String::new();
    io::stdin().read_to_string(&mut s).unwrap();
    let values: Vec<i64> = s.lines().map(|l| l.trim().parse().unwrap()).collect();
    println!("part 1: {}", mix(&values, 1, 1));
    println!("part 2: {}", mix(&values, 811_589_153, 10));
}
