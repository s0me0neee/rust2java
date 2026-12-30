fn main() {
    let s = "aXbXXcaaa";
    println!("{:?}", s.match_indices("X").collect::<Vec<_>>());
    println!("{:?}", s.rmatch_indices("aa").collect::<Vec<_>>());
    println!("{:?}", s.match_indices("aa").collect::<Vec<_>>());
    println!("{:?}", "abc".match_indices("").collect::<Vec<_>>());
    println!("{:?}", "abc".rmatch_indices("").collect::<Vec<_>>());
    println!(
        "{:?}",
        s.match_indices(char::is_uppercase).collect::<Vec<_>>()
    );
    println!("{:?}", s.rmatches(|c: char| c == 'a').count());
    println!("{:?}", s.split_inclusive('X').collect::<Vec<_>>());
    println!("{:?}", s.rsplit_terminator('X').collect::<Vec<_>>());
    println!("{:?}", "a.b.".rsplit_terminator('.').collect::<Vec<_>>());
    let v = [1, 0, 2, 3, 0, 0, 4];
    println!("{:?}", v.split(|x| *x == 0).collect::<Vec<_>>());
    println!("{:?}", v.splitn(2, |x| *x == 0).collect::<Vec<_>>());
    println!("{:?}", v.splitn(0, |x| *x == 0).count());
    println!("{:?}", v.rsplit(|x| *x == 0).collect::<Vec<_>>());
    println!("{:?}", v.rsplitn(2, |x| *x == 0).collect::<Vec<_>>());
    println!("{:?}", v.split_inclusive(|x| *x == 0).collect::<Vec<_>>());
    println!(
        "{:?} {:?}",
        v.rchunks(3).collect::<Vec<_>>(),
        v.rchunks_exact(3).collect::<Vec<_>>()
    );
    println!("{:?}", v.chunk_by(|a, b| a <= b).collect::<Vec<_>>());
    let e: [i32; 0] = [];
    println!(
        "{:?} {:?} {}",
        e.split(|x| *x == 0).collect::<Vec<_>>(),
        e.split_inclusive(|x| *x == 0).count(),
        e.rchunks(2).count()
    );
    let mut w = vec![1, 2, 3, 4, 5];
    w.copy_within(1..4, 0);
    let mut n = 0;
    w[3..].fill_with(|| {
        n += 10;
        n
    });
    println!("{:?}", w);
    let (a, b) = w.split_at_mut(2);
    a.swap_with_slice(&mut b[..2]);
    println!("{:?}", w);
    println!(
        "{:?} {:?}",
        [[1, 2], [3, 4]].join(&0),
        [vec![1], vec![2]].join(&[8, 9][..])
    );
    println!("{:?} {:?}", v.strip_prefix(&[1, 0]), v.strip_suffix(&[9]));
    println!(
        "{:?}",
        v.iter()
            .try_fold(0i32, |a, x| if *x == 3 { None } else { Some(a + x) })
    );
    println!(
        "{:?}",
        v.iter()
            .try_fold(0i32, |a, x| if *x == 9 { Err("nine") } else { Ok(a + x) })
    );
    println!(
        "{:?} {}",
        [1.0, 2.0].iter().partial_cmp([1.0, f64::NAN].iter()),
        v.is_sorted()
    );
    println!(
        "{} [{}] [{}]",
        " \t a b\u{c} ".trim_ascii(),
        " x ".trim_ascii_start(),
        " x ".trim_ascii_end()
    );
    println!(
        "{} {}",
        "Straße É".to_ascii_uppercase(),
        "ÀB".to_ascii_lowercase()
    );
}
