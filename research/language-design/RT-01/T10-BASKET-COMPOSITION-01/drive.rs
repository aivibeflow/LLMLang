use std::io::{self, BufRead, BufWriter, Write};
use stock_native::{@construct@ as construct, @hold@ as hold, @release@ as release, @sell@ as sell};

extern "C" {
    fn llmlang_c_pricing_rebate(gross: i64, member: bool) -> i64;
}

fn rebate(gross: i64, member: bool) -> i64 {
    // The fixture's basket gross and every line gross fit the published pricing domain.
    unsafe { llmlang_c_pricing_rebate(gross, member) }
}

fn main() -> io::Result<()> {
    let variant = std::env::args().nth(1).expect("fixture variant");
    let mut output = BufWriter::new(io::stdout());
    let prices = [606, 250];
    for row in io::stdin().lock().lines() {
        let values: Vec<i64> = row?.split(',').map(|text| text.parse().expect("numeric fixture")).collect();
        let (totals, member, words) = ([values[0], values[1]], values[2] == 1, &values[3..]);
        let mut stock = totals.map(|total| construct(total, 0, 0, total));
        let mut quantities = [0, 0];
        let mut gross = 0;
        let mut individually_possible = true;
        for item in words.chunks_exact(2) {
            let product = (item[0] - 1) as usize;
            quantities[product] += item[1];
            gross += prices[product] * item[1];
            individually_possible &= stock[product].available >= item[1];
        }
        let all_possible = (0..2).all(|item| stock[item].available >= quantities[item]);
        let mut tag = match variant.as_str() {
            "partial_debit" => 1,
            "check_each_line" if individually_possible => 1,
            "check_each_line" => 3,
            _ if all_possible => 1,
            _ => 3,
        };
        if tag == 1 {
            for item in 0..2 {
                if quantities[item] > 0 && hold(&mut stock[item], quantities[item]) != 0 && variant != "check_each_line" {
                    tag = 3;
                    break;
                }
            }
        }
        let net = if tag != 1 {
            0
        } else if variant == "per_line_rebates" {
            words.chunks_exact(2).map(|line| {
                let value = prices[(line[0] - 1) as usize] * line[1];
                value - rebate(value, member)
            }).sum()
        } else {
            gross - rebate(gross, member)
        };
        write!(output, "{tag},{net}")?;
        for state in &stock {
            write!(output, ",{},{},{}", state.available, state.held, state.sold)?;
        }
        for ship in [false, true] {
            let can_close = tag == 1 && (0..2).all(|item| stock[item].held >= quantities[item]);
            write!(output, ",{}", i64::from(can_close))?;
            for item in 0..2 {
                let before = &stock[item];
                let mut outcome = construct(before.available, before.held, before.sold, before.total);
                if can_close && quantities[item] > 0 {
                    let status = if ship { sell(&mut outcome, quantities[item]) } else { release(&mut outcome, quantities[item]) };
                    assert_eq!(status, 0);
                }
                write!(output, ",{},{},{}", outcome.available, outcome.held, outcome.sold)?;
            }
        }
        writeln!(output)?;
    }
    output.flush()
}
