use llmlang_native::{@construct@ as construct, @hold@ as hold, @release@ as release, @sell@ as sell};
use std::io::{BufWriter, Write};

fn main() -> std::io::Result<()> {
    let stock = std::env::args().nth(1).expect("fixture label");
    let mut output = BufWriter::new(std::io::stdout());
    for total in 0..=20 {
        for available in 0..=total {
            for held in 0..=total - available {
                let sold = total - available - held;
                if stock == "reference" {
                    let mut prefix = construct(total, 0, 0, total);
                    if held + sold > 0 {
                        assert_eq!(hold(&mut prefix, held + sold), 0);
                    }
                    if sold > 0 {
                        assert_eq!(sell(&mut prefix, sold), 0);
                    }
                    assert_eq!((prefix.available, prefix.held, prefix.sold, prefix.total),
                               (available, held, sold, total));
                }
                for operation in 0..3 {
                    for quantity in 1..=20 {
                        let mut state = construct(available, held, sold, total);
                        let tag = match operation {
                            0 => hold(&mut state, quantity),
                            1 => release(&mut state, quantity),
                            2 => sell(&mut state, quantity),
                            _ => unreachable!(),
                        };
                        writeln!(output, "{total},{available},{held},{sold},{operation},{quantity},{tag},{},{},{},{}",
                                 state.available, state.held, state.sold, state.total)?;
                    }
                }
            }
        }
    }
    output.flush()
}
