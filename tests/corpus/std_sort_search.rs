#[derive(Debug, Clone, PartialEq)]
struct Player {
    name: String,
    score: u32,
    age: u8,
}

fn p(name: &str, score: u32, age: u8) -> Player {
    Player { name: name.to_string(), score, age }
}

fn main() {
    let mut team = vec![p("zed", 90, 30), p("amy", 75, 22), p("bo", 90, 25), p("cat", 60, 22), p("dan", 75, 41)];

    team.sort_by(|a, b| b.score.cmp(&a.score).then(a.name.cmp(&b.name)));
    for pl in &team {
        println!("{:<4}{:>3}{:>3}", pl.name, pl.score, pl.age);
    }
    team.sort_by_key(|pl| (pl.age, std::cmp::Reverse(pl.score)));
    println!("{:?}", team.iter().map(|pl| pl.name.as_str()).collect::<Vec<_>>());
    team.sort_by_cached_key(|pl| pl.name.len());
    println!("{:?}", team.iter().map(|pl| &pl.name).collect::<Vec<_>>());

    let mut nums = vec![42, 7, 19, 7, 88, 3, 19, 56];
    nums.sort_unstable_by(|a, b| b.cmp(a));
    println!("{:?}", nums);
    nums.reverse();
    println!("{:?}", nums);
    nums.dedup();
    println!("{:?}", nums);
    println!("{:?} {:?}", nums.binary_search(&19), nums.binary_search(&20));
    let cut = nums.partition_point(|&x| x < 40);
    println!("cut {cut}: {:?} | {:?}", &nums[..cut], &nums[cut..]);
    let (lo, hi) = nums.split_at(2);
    println!("{:?} {:?}", lo, hi);
    let found = team.binary_search_by_key(&"amy".len(), |pl| pl.name.len());
    println!("{}", found.is_ok());

    nums.rotate_left(2);
    println!("{:?}", nums);
    nums.rotate_right(1);
    println!("{:?}", nums);
    nums.swap(0, 5);
    println!("{:?}", nums);
    nums.retain(|&x| x % 2 == 1);
    println!("{:?}", nums);
    nums.insert(1, 100);
    nums.extend_from_slice(&[5, 6]);
    println!("{:?}", nums);
    let drained: Vec<i32> = nums.drain(1..3).collect();
    println!("{:?} {:?}", drained, nums);
    nums.truncate(2);
    println!("{:?}", nums);
    let removed = nums.swap_remove(0);
    println!("{removed} {:?}", nums);

    let mut grid = vec![vec![3, 1], vec![1, 2], vec![3, 0], vec![1, 1]];
    grid.sort();
    println!("{:?}", grid);
    println!("{:?}", grid.iter().max());
    println!("{}", grid.contains(&vec![3, 0]));
    println!("{}", grid.is_sorted());
    let mut fl = vec![2.5, -1.0, 9.75, 0.0];
    fl.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{:?}", fl);
    fl.sort_by(|a: &f64, b: &f64| b.total_cmp(a));
    println!("{:?}", fl);
    let mut words = vec!["Banana", "apple", "cherry", "Apple"];
    words.sort_by_key(|w| w.to_lowercase());
    println!("{:?}", words);
    words.sort();
    println!("{:?}", words);
    println!("{:?}", words.first().zip(words.last()));
    println!("{:?}", words.iter().position(|w| w.starts_with('c')));
    let mut arr = [5, 4, 3, 2, 1];
    arr[1..4].sort();
    println!("{:?}", arr);
    arr.fill(7);
    println!("{:?}", arr);
    println!("{}", [1, 2, 3].starts_with(&[1, 2]));
    println!("{:?}", [1, 2, 3, 4].concat_check());
}

trait ConcatCheck {
    fn concat_check(&self) -> String;
}

impl ConcatCheck for [i32; 4] {
    fn concat_check(&self) -> String {
        self.iter().map(|x| x.to_string()).collect::<Vec<_>>().concat()
    }
}
