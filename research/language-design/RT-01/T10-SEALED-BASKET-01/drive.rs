use std::io::{self, BufRead, BufWriter, Write};
use stock_native::{@construct@ as construct, @hold@ as hold, @release@ as release, @sell@ as sell};

extern "C" {
    fn llmlang_c_pricing_rebate(gross: i64, member: bool) -> i64;
}

#[derive(Clone, Eq, PartialEq)]
struct Command {
    action: i64,
    order: usize,
    member: bool,
    lines: Vec<(usize, i64)>,
}

impl Command {
    fn write(&self, out: &mut impl Write) -> io::Result<()> {
        write!(out, ",{},{},{},{}", self.action, self.order + 1, i64::from(self.member), self.lines.len())?;
        for line in 0..4 {
            let (product, quantity) = self.lines.get(line).copied().unwrap_or((0, 0));
            write!(out, ",{product},{quantity}")?;
        }
        Ok(())
    }
}

struct Order {
    phase: i64,
    command: Command,
    demand: [i64; 2],
    net: i64,
}

fn main() -> io::Result<()> {
    let use_change = std::env::args().nth(1).expect("candidate") == "reference";
    let mut out = BufWriter::new(io::stdout());
    for (case_index, row) in io::stdin().lock().lines().enumerate() {
        let words: Vec<i64> = row?.split(',').map(|word| word.parse().unwrap()).collect();
        let [s1, s2, change, limit] = words[..4] else { unreachable!() };
        let mut stocks = [construct(s1, 0, 0, s1), construct(s2, 0, 0, s2)];
        let mut journal: [Option<(Command, i64, i64)>; 16] = std::array::from_fn(|_| None);
        let mut orders: [Option<Order>; 16] = std::array::from_fn(|_| None);
        let mut cursor = 4;
        let mut step = 0;
        while cursor < words.len() {
            let [key, action, order, member, legacy, count] = words[cursor..cursor + 6] else { unreachable!() };
            cursor += 6;
            let lines: Vec<(usize, i64)> = words[cursor..cursor + count as usize * 2]
                .chunks_exact(2).map(|pair| (pair[0] as usize, pair[1])).collect();
            cursor += count as usize * 2;
            assert!(legacy == 0 || count == 1);
            let payload = Command { action, order: order as usize - 1, member: member == 1, lines };
            let journal_entry = &mut journal[key as usize - 1];
            let order_entry = &mut orders[payload.order];
            let active = step > 0;
            let rule = if active && use_change { change } else { 0 };
            let mut invocation_counts = [0; 4]; // hold, release, sell, rebate
            let (tag, value) = if let Some((first, valid_tag, valid_value)) = journal_entry {
                if *first == payload { (*valid_tag, *valid_value) } else { (8, 0) }
            } else {
                let (tag, value) = if action == 0 {
                    let mut demand = [0i64; 2];
                    let mut repeated = false;
                    let mut gross = 0;
                    for &(product, quantity) in &payload.lines {
                        let index = product - 1;
                        repeated |= demand[index] != 0;
                        demand[index] += quantity;
                        gross += [606, 250][index] * quantity;
                    }
                    let quantity = demand[0] + demand[1];
                    let insufficient = [stocks[0].available < demand[0], stocks[1].available < demand[1]];
                    if order_entry.is_some() {
                        (2, 0)
                    } else if rule == 1 && count > limit {
                        (9, 0)
                    } else if rule == 2 && repeated {
                        (10, 0)
                    } else if rule == 5 && quantity > limit {
                        (11, 0)
                    } else if insufficient[0] || insufficient[1] {
                        let product = if rule == 3 {
                            payload.lines.iter().find(|(product, _)| insufficient[*product - 1]).unwrap().0 as i64
                        } else if active && change == 3 {
                            if insufficient[0] { 1 } else { 2 }
                        } else { 0 };
                        (3, product)
                    } else {
                        for (index, amount) in demand.into_iter().enumerate() {
                            if amount > 0 {
                                assert_eq!(hold(&mut stocks[index], amount), 0);
                                invocation_counts[0] += 1;
                            }
                        }
                        // The privately chosen quantities and inherited prices stay within the provider domain.
                        let rebate = unsafe { llmlang_c_pricing_rebate(gross, payload.member) };
                        invocation_counts[3] += 1;
                        let net = gross - if rule == 4 { rebate.min(limit) } else { rebate };
                        *order_entry = Some(Order {phase: 1, command: payload.clone(), demand, net});
                        (1, net)
                    }
                } else if let Some(open) = order_entry {
                    if open.phase != 1 {
                        (7, 0)
                    } else {
                        for (index, quantity) in open.demand.into_iter().enumerate() {
                            if quantity > 0 {
                                let result = if action == 1 {
                                    invocation_counts[1] += 1;
                                    release(&mut stocks[index], quantity)
                                } else {
                                    invocation_counts[2] += 1;
                                    sell(&mut stocks[index], quantity)
                                };
                                assert_eq!(result, 0);
                            }
                        }
                        open.phase = action + 1;
                        (if action == 1 { 4 } else { 5 }, 0)
                    }
                } else { (6, 0) };
                *journal_entry = Some((payload, tag, value));
                (tag, value)
            };
            write!(out, "{case_index},{step},{tag},{value}")?;
            for n in invocation_counts {
                write!(out, ",{n}")?;
            }
            for stock in &stocks {
                write!(out, ",{},{},{}", stock.available, stock.held, stock.sold)?;
            }
            for order in &orders {
                if let Some(order) = order {
                    write!(out, ",{},{}", order.phase, order.net)?;
                    order.command.write(&mut out)?;
                } else {
                    write!(out, ",0,0,0,0,0,0,0,0,0,0,0,0,0,0")?;
                }
            }
            for entry in &journal {
                if let Some((cmd, tag, value)) = entry {
                    write!(out, ",{},{}", tag, value)?;
                    cmd.write(&mut out)?;
                } else {
                    write!(out, ",0,0,0,0,0,0,0,0,0,0,0,0,0,0")?;
                }
            }
            writeln!(out)?;
            step += 1;
        }
    }
    out.flush()
}
