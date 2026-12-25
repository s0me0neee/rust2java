mod cell;
mod formula;
mod sheet;

use cell::CellRef;
use sheet::{Sheet, SheetError};

fn main() -> Result<(), SheetError> {
    let mut sheet = Sheet::default();
    let inputs = [
        ("A1", "10"), ("A2", "20.5"), ("A3", "=A1+A2"), ("B1", "price"), ("B2", "=SUM(A1:A3)*2"),
        ("B3", "=MAX(A1:A3)-MIN(A1:A2)"), ("C1", "=B2/(A1-10)"), ("C2", "=AVG(A1:A2)"), ("C3", "=-C2+B1"),
        ("D1", "=D2"), ("D2", "=D1+1"), ("D3", "=COUNT(A1:C1)"),
    ];
    for (name, text) in inputs {
        sheet.set(name.parse()?, text)?;
    }
    println!("{sheet}");
    sheet.set("A1".parse()?, "15")?;
    println!("A3 = {:?}", sheet.value("A3".parse()?));
    println!("C1 = {:?}", sheet.value("C1".parse()?));
    println!("D1 = {:?}", sheet.value("D1".parse()?));
    println!("Z9 = {:?}", sheet.value("Z9".parse()?));
    let deps: Vec<String> = sheet.precedents("B2".parse()?).iter().map(CellRef::to_string).collect();
    println!("B2 needs {}", deps.join(" "));
    for (name, text) in [("1A", "x"), ("A1", "=1+"), ("A1", "=FOO(1)"), ("A1", "=(1"), ("AA100", "=A1 A2"), ("A0", "1")] {
        let result = name.parse::<CellRef>().and_then(|r| sheet.set(r, text));
        println!("{name} {text}: {}", result.unwrap_err());
    }
    println!("{sheet}");
    sheet.set("Q".parse()?, "1")
}
