use std::io::{self, BufRead, BufWriter, Write};
use stock_native::{@construct@ as construct, @hold@ as hold, @release@ as release, @sell@ as sell};

extern "C" {
    fn llmlang_c_sealed_reference(gross: i64, member: bool, bonus: bool, exclusive: bool) -> i64;
    fn llmlang_c_sealed_omission(gross: i64, member: bool, bonus: bool, exclusive: bool) -> i64;
}

#[derive(Clone, Eq, PartialEq)]
struct Request {
    action: i64,
    order: usize,
    flags: [bool; 3],
    lines: Vec<(usize, i64)>,
}

impl Request {
    fn write(&self, out: &mut impl Write) -> io::Result<()> {
        write!(out, ",{},{},{},{},{},{}", self.action, self.order + 1, i64::from(self.flags[0]),
               i64::from(self.flags[1]), i64::from(self.flags[2]), self.lines.len())?;
        for line in 0..4 {
            let (product, quantity) = self.lines.get(line).copied().unwrap_or((0, 0));
            write!(out, ",{product},{quantity}")?;
        }
        Ok(())
    }
}

struct Order {
    phase: i64,
    original: Request,
    demand: [i64; 2],
    winner: i64,
    discount: i64,
    net: i64,
}

fn choose(gross: i64, flags: [bool; 3], omit: bool) -> (i64, i64) {
    // The input domain and the closed enum encoding are fixed by the authored wrapper.
    let returned = unsafe {
        if omit {
            llmlang_c_sealed_omission(gross, flags[0], flags[1], flags[2])
        } else {
            llmlang_c_sealed_reference(gross, flags[0], flags[1], flags[2])
        }
    };
    assert!((0..1536).contains(&returned));
    (returned / 512, returned % 512)
}

fn main() -> io::Result<()> {
    let omit = std::env::args().nth(1).expect("candidate") == "omission";
    let mut out = BufWriter::new(io::stdout());
    for packet in io::stdin().lock().lines() {
        let values: Vec<i64> = packet?.split(',').map(|part| part.parse().unwrap()).collect();
        if values[0] == 0 {
            let (tag, amount) = choose(values[1], [values[2] == 1, values[3] == 1, values[4] == 1], omit);
            writeln!(out, "0,{tag},{amount}")?;
            continue;
        }
        let prices = [values[1], values[2]];
        let mut stocks = [construct(values[3], 0, 0, values[3]), construct(values[4], 0, 0, values[4])];
        let mut orders: [Option<Order>; 16] = std::array::from_fn(|_| None);
        let mut journal: [Option<(Request, i64, i64)>; 16] = std::array::from_fn(|_| None);
        let (mut offset, mut step) = (5, 0);
        while offset < values.len() {
            let [key, action, order_id, member, bonus, exclusive, count] = values[offset..offset + 7] else { unreachable!() };
            offset += 7;
            let lines = values[offset..offset + count as usize * 2].chunks_exact(2)
                .map(|pair| (pair[0] as usize, pair[1])).collect();
            offset += count as usize * 2;
            let request = Request {action, order: order_id as usize - 1, flags: [member == 1, bonus == 1, exclusive == 1], lines};
            let journal_slot = &mut journal[key as usize - 1];
            let owner = &mut orders[request.order];
            let (mut holds, mut releases, mut sells, mut calls) = (0, 0, 0, 0);
            let (tag, net) = if let Some((payload, old_tag, old_net)) = journal_slot {
                if *payload == request { (*old_tag, *old_net) } else { (8, 0) }
            } else {
                let reply = if action == 0 {
                    let mut demand = [0, 0];
                    for &(product, quantity) in &request.lines {
                        demand[product - 1] += quantity;
                    }
                    if owner.is_some() {
                        (2, 0)
                    } else if (0..2).any(|item| demand[item] > stocks[item].available) {
                        (3, 0)
                    } else {
                        let gross = demand[0] * prices[0] + demand[1] * prices[1];
                        let (winner, discount) = choose(gross, request.flags, omit);
                        calls = 1;
                        for (item, qty) in demand.into_iter().enumerate() {
                            if qty > 0 {
                                assert_eq!(hold(&mut stocks[item], qty), 0);
                                holds += 1;
                            }
                        }
                        *owner = Some(Order {phase: 1, original: request.clone(), demand, winner, discount, net: gross - discount});
                        (1, gross - discount)
                    }
                } else if let Some(held) = owner {
                    if held.phase != 1 {
                        (7, 0)
                    } else {
                        for (item, qty) in held.demand.into_iter().enumerate() {
                            if qty > 0 {
                                if action == 1 {
                                    assert_eq!(release(&mut stocks[item], qty), 0);
                                    releases += 1;
                                } else {
                                    assert_eq!(sell(&mut stocks[item], qty), 0);
                                    sells += 1;
                                }
                            }
                        }
                        held.phase = action + 1;
                        (if action == 1 { 4 } else { 5 }, 0)
                    }
                } else { (6, 0) };
                *journal_slot = Some((request, reply.0, reply.1));
                reply
            };
            write!(out, "1,{step},{tag},{net},{holds},{releases},{sells},{calls}")?;
            for stock in &stocks {
                write!(out, ",{},{},{}", stock.available, stock.held, stock.sold)?;
            }
            for order in &orders {
                if let Some(order) = order {
                    write!(out, ",{},{},{},{}", order.phase, order.winner, order.discount, order.net)?;
                    order.original.write(&mut out)?;
                } else {
                    for _ in 0..18 {
                        write!(out, ",0")?;
                    }
                }
            }
            for row in &journal {
                if let Some((request, tag, amount)) = row {
                    write!(out, ",{tag},{amount}")?;
                    request.write(&mut out)?;
                } else {
                    for _ in 0..16 {
                        write!(out, ",0")?;
                    }
                }
            }
            writeln!(out)?;
            step += 1;
        }
    }
    out.flush()
}
