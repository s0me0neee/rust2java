fn sum<const N: usize>(a: [i32; N]) -> i32 {
    a.iter().sum()
}

fn first_pair_with_sum(grid: &[Vec<i32>], target: i32) -> Option<(usize, usize)> {
    let mut found = None;
    'rows: for (r, row) in grid.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            if v < 0 {
                continue 'rows;
            }
            if c + 1 < row.len() && v + row[c + 1] == target {
                found = Some((r, c));
                break 'rows;
            }
        }
    }
    found
}

fn collatz_len(mut n: u64) -> u32 {
    let mut steps = 0;
    while n != 1 {
        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    steps
}

fn main() {
    println!("{} {} {}", sum([1, 2, 3]), sum([10; 5]), sum::<0>([]));

    let grid = vec![vec![1, 2, 3], vec![4, -1, 9], vec![5, 5, 2], vec![6, 4, 0]];
    println!("{:?} {:?}", first_pair_with_sum(&grid, 10), first_pair_with_sum(&grid, 100));

    let mut stack = vec![1];
    let mut seen = Vec::new();
    while let Some(top) = stack.pop() {
        seen.push(top);
        if top < 20 {
            stack.push(top * 2);
            if top % 3 == 1 {
                stack.push(top * 3);
            }
        }
    }
    println!("{:?}", seen);

    let mut i = 0;
    let first_square_over = loop {
        i += 1;
        if i * i > 200 {
            break i;
        }
    };
    println!("first square over 200: {}^2 = {}", first_square_over, first_square_over * first_square_over);

    let (best, len) = (1..30u64).map(|n| (n, collatz_len(n))).max_by_key(|&(_, l)| l).unwrap();
    println!("longest collatz under 30: {} ({} steps)", best, len);

    let mut count = 0;
    'outer: for a in 1..20 {
        for b in a..20 {
            for c in b..20 {
                if a * a + b * b == c * c {
                    count += 1;
                    println!("triple {} {} {}", a, b, c);
                    if count == 3 {
                        break 'outer;
                    }
                    continue 'outer;
                }
            }
        }
    }
    let mut countdown = 5;
    let label = loop {
        countdown -= 2;
        if countdown < 0 {
            break "done";
        }
    };
    println!("{} at {}", label, countdown);
}
