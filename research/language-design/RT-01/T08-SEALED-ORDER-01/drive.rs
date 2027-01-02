use std::io::{self, BufRead, BufWriter, Write};
use stock_native::{@construct@ as construct, @hold@ as hold, @release@ as release, @sell@ as sell};

extern "C" {
    fn llmlang_c_checkout_quote(unit: i64, quantity: i64, member: bool) -> i64;
}

fn main() -> io::Result<()> {
    let apply_change = std::env::args().nth(1).expect("candidate") == "reference";
    let mut output = BufWriter::new(io::stdout());
    for (case, line) in io::stdin().lock().lines().enumerate() {
        let inputs: Vec<i64> = line?.split(',').map(|value| value.parse().unwrap()).collect();
        let [s0, s1, axis, limit, prefix_count] = inputs[..5] else {
            unreachable!()
        };
        let mut stocks = [construct(s0, 0, 0, s0), construct(s1, 0, 0, s1)];
        let prices = [606, 250];
        // Phase, product, quantity, membership, saved net, reservation tick, generation.
        let mut orders = [[0i64; 7]; 16];
        for (step, command) in inputs[5..].chunks_exact(6).enumerate() {
            let [action, id, product, quantity, member, tick] = *command else {
                unreachable!()
            };
            let policy = if apply_change && step as i64 >= prefix_count { axis } else { 0 };
            let record = &mut orders[(id - 1) as usize];
            let phase = record[0];
            let (tag, net) = if action == 0 {
                let stock = &mut stocks[(product - 1) as usize];
                let reusable = policy == 4 && phase == 2;
                if policy == 3 && stock.available < quantity {
                    (3, 0)
                } else if phase != 0 && !reusable {
                    (2, 0)
                } else if hold(stock, quantity) != 0 {
                    (3, 0)
                } else {
                    // Inherited T05 admits prices and requested quantities in these fixtures.
                    let amount = unsafe {
                        llmlang_c_checkout_quote(prices[(product - 1) as usize], quantity, member != 0)
                    };
                    *record = [1, product, quantity, member, amount, tick, record[6] + 1];
                    (1, amount)
                }
            } else if phase == 0 {
                (6, 0)
            } else if phase != 1 {
                if policy == 2 && phase == action + 1 {
                    (8 + action, record[4])
                } else {
                    (7, 0)
                }
            } else {
                let stock = &mut stocks[(record[1] - 1) as usize];
                if action == 1 {
                    if policy == 1 && tick - record[5] > limit {
                        (8, 0)
                    } else {
                        assert_eq!(release(stock, record[2]), 0);
                        record[0] = 2;
                        (4, 0)
                    }
                } else if policy == 5 && record[2] > limit {
                    (11, 0)
                } else {
                    assert_eq!(sell(stock, record[2]), 0);
                    record[0] = 3;
                    (5, 0)
                }
            };
            write!(output, "{case},{step},{tag},{net}")?;
            for stock in &stocks {
                write!(output, ",{},{},{}", stock.available, stock.held, stock.sold)?;
            }
            for record in &orders {
                for field in record {
                    write!(output, ",{field}")?;
                }
            }
            writeln!(output)?;
        }
    }
    output.flush()
}
