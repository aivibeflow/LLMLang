use std::io::{self, BufRead, BufWriter, Write};
use stock_native::{@construct@ as construct, @hold@ as hold, @release@ as release, @sell@ as sell};

extern "C" {
    fn llmlang_c_checkout_quote(unit: i64, quantity: i64, member: bool) -> i64;
}

fn quote(product: usize, quantity: i64, member: bool) -> i64 {
    let prices = [606, 250];
    // The bounded fixture values satisfy the exact published T05 checkout preconditions.
    unsafe { llmlang_c_checkout_quote(prices[product], quantity, member) }
}

fn main() -> io::Result<()> {
    let variant = std::env::args().nth(1).expect("fixture label");
    let mut output = BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let values: Vec<i64> = line?.split(',').map(|value| value.parse().expect("numeric fixture")).collect();
        let &[s0, s1, a0, h0, d0, a1, h1, d1, p0, k0, q0, m0, n0, p1, k1, q1, m1, n1,
              action, order, product, quantity, member] = values.as_slice() else {
            panic!("unexpected fixture shape");
        };
        let mut stocks = [construct(a0, h0, d0, s0), construct(a1, h1, d1, s1)];
        // Each row stores phase, product, quantity, member flag and the original net quote.
        let mut orders = [[p0, k0, q0, m0, n0], [p1, k1, q1, m1, n1]];
        let record = &mut orders[(order - 1) as usize];
        let (tag, net) = if action == 0 {
            if record[0] != 0 {
                (2, 0)
            } else if hold(&mut stocks[(product - 1) as usize], quantity) != 0 {
                if variant == "claim_failed_id" {
                    *record = [1, product, quantity, member, 0];
                }
                (3, 0)
            } else {
                let net = quote((product - 1) as usize, quantity, member != 0);
                *record = [1, product, quantity, member, net];
                (1, net)
            }
        } else if record[0] == 0 {
            (6, 0)
        } else if record[0] != 1 {
            (7, 0)
        } else {
            let stock = &mut stocks[(record[1] - 1) as usize];
            if action == 1 {
                assert_eq!(release(stock, record[2]), 0);
                record[0] = 2;
                (4, 0)
            } else {
                assert_eq!(sell(stock, record[2]), 0);
                if variant == "double_ship" {
                    sell(stock, record[2]);
                }
                record[0] = 3;
                (5, 0)
            }
        };
        write!(output, "{tag},{net}")?;
        for stock in stocks {
            write!(output, ",{},{},{}", stock.available, stock.held, stock.sold)?;
        }
        for order in orders {
            for field in order {
                write!(output, ",{field}")?;
            }
        }
        writeln!(output)?;
    }
    output.flush()
}
