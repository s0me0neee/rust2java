use std::marker::PhantomData;

trait Codec {
    const TAG: &'static str;
    const WIDTH: usize;
    fn note() -> String {
        format!("<{}>", Self::TAG)
    }
}

struct Hex;
struct Bin;

impl Codec for Hex {
    const TAG: &'static str = "hex";
    const WIDTH: usize = 2;
}

impl Codec for Bin {
    const TAG: &'static str = "bin";
    const WIDTH: usize = 8;
}

fn tag<C: Codec>() -> &'static str {
    C::TAG
}

fn render<C: Codec>(n: u32) -> String {
    let digits = match C::WIDTH {
        2 => format!("{:02x}", n),
        _ => format!("{:08b}", n),
    };
    format!("{}:{}", tag::<C>(), digits)
}

fn both<A: Codec, B: Codec>(n: u32) -> String {
    format!("{} | {}", render::<A>(n), render::<B>(n))
}

struct Encoder<C> {
    count: usize,
    codec: PhantomData<C>,
}

impl<C: Codec> Encoder<C> {
    fn new() -> Self {
        Encoder { count: 0, codec: PhantomData }
    }
    fn push(&mut self, n: u32) -> String {
        self.count += 1;
        format!("#{} {}", self.count, render::<C>(n))
    }
    fn width(&self) -> usize {
        C::WIDTH * self.count
    }
    fn retag<D: Codec>(self) -> Encoder<D> {
        Encoder { count: self.count, codec: PhantomData }
    }
}

fn total_width<C: Codec>(encs: &[Encoder<C>]) -> usize {
    encs.iter().map(|e| e.width()).sum::<usize>() + C::WIDTH
}

fn main() {
    println!("{} {}", tag::<Hex>(), tag::<Bin>());
    println!("{}", render::<Hex>(171));
    println!("{}", both::<Bin, Hex>(5));
    let mut e: Encoder<Hex> = Encoder::new();
    println!("{}", e.push(255));
    println!("{}", e.push(16));
    println!("width {}", e.width());
    let mut b = e.retag::<Bin>();
    println!("{} width {}", b.push(3), b.width());
    let encs = vec![Encoder::<Bin>::new(), b];
    println!("total {}", total_width(&encs));
    println!("{} {} {}", Hex::TAG, <Bin as Codec>::WIDTH, Hex::note());
}
