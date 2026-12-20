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
        for i in 0..4 {
            let (product, quantity) = self.lines.get(i).copied().unwrap_or((0, 0));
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
    deadline: i64,
}

fn expire(orders: &mut [Option<Order>], tick: i64, before: bool, post: bool, rule: i64, grace: i64,
          mut release_product: impl FnMut(usize, i64), timeline: &mut Vec<usize>,
          effects: &mut Vec<(usize, usize, i64)>) {
    let mut due: Vec<usize> = orders.iter().enumerate().filter_map(|(index, entry)| {
        let order = entry.as_ref()?;
        let effective = order.deadline + grace;
        let at_boundary = if post { effective == tick } else if before { effective < tick } else { effective <= tick };
        (order.phase == 1 && at_boundary).then_some(index)
    }).collect();
    if rule == 2 {
        due.sort_by_key(|&index| (orders[index].as_ref().unwrap().deadline, std::cmp::Reverse(index)));
    }
    for index in due {
        let order = orders[index].as_mut().unwrap();
        for (product, quantity) in order.demand.into_iter().enumerate() {
            if quantity > 0 {
                release_product(product, quantity);
                effects.push((index + 1, product + 1, quantity));
            }
        }
        order.phase = 4;
        timeline.push(index + 1);
    }
}

fn main() -> io::Result<()> {
    let enabled = std::env::args().nth(1).expect("candidate") == "reference";
    let mut out = BufWriter::new(io::stdout());
    for (case_index, row) in io::stdin().lock().lines().enumerate() {
        let words: Vec<i64> = row?.split(',').map(|word| word.parse().unwrap()).collect();
        let [s1, s2, axis, limit] = words[..4] else { unreachable!() };
        let rule = if enabled { axis } else { 0 };
        let duration = if rule == 1 { limit } else { 5 };
        let grace = if rule == 4 { limit } else { 0 };
        let maximum = if rule == 5 { limit } else { 1000 };
        let mut current_tick = 0;
        let mut stocks = [construct(s1, 0, 0, s1), construct(s2, 0, 0, s2)];
        let mut orders: [Option<Order>; 16] = std::array::from_fn(|_| None);
        let mut journal: [Option<(Command, i64, i64)>; 16] = std::array::from_fn(|_| None);
        let (mut cursor, mut step) = (4, 0);
        while cursor < words.len() {
            let [tick, key, action, order, member, count] = words[cursor..cursor + 6] else { unreachable!() };
            cursor += 6;
            let lines = words[cursor..cursor + count as usize * 2].chunks_exact(2)
                .map(|line| (line[0] as usize, line[1])).collect();
            cursor += count as usize * 2;
            let mut events = Vec::new();
            let mut expired_releases = Vec::new();
            let mut counts = [0; 4];
            let (tag, reply) = if tick < current_tick || tick > maximum {
                events.push(0);
                (12, 0)
            } else {
                current_tick = tick;
                let exact_after = rule == 3 && action != 3;
                expire(&mut orders, tick, exact_after, false, rule, grace,
                       |product, quantity| assert_eq!(release(&mut stocks[product], quantity), 0),
                       &mut events, &mut expired_releases);
                let outcome = if action == 3 {
                    (0, 0)
                } else {
                    let command = Command {action, order: order as usize - 1, member: member != 0, lines};
                    let entry = &mut journal[key as usize - 1];
                    if let Some((original, tag, value)) = entry {
                        if *original == command { (*tag, *value) } else { (8, 0) }
                    } else {
                        let target = &mut orders[command.order];
                        let mut value = 0;
                        let tag = if action == 0 {
                            let mut demand = [0, 0];
                            for &(product, quantity) in &command.lines {
                                demand[product - 1] += quantity;
                            }
                            if target.is_some() {
                                2
                            } else if (0..2).any(|item| demand[item] > stocks[item].available) {
                                3
                            } else {
                                for (product, quantity) in demand.into_iter().enumerate() {
                                    if quantity != 0 {
                                        assert_eq!(hold(&mut stocks[product], quantity), 0);
                                        counts[0] += 1;
                                    }
                                }
                                let gross = demand[0] * 606 + demand[1] * 250;
                                // All fixture baskets satisfy the inherited pricing contract.
                                value = gross - unsafe { llmlang_c_pricing_rebate(gross, command.member) };
                                counts[3] += 1;
                                *target = Some(Order { phase: 1, command: command.clone(), demand,
                                                       net: value, deadline: tick + duration });
                                1
                            }
                        } else if let Some(held) = target {
                            if held.phase != 1 {
                                7
                            } else {
                                for (product, amount) in held.demand.into_iter().enumerate() {
                                    if amount == 0 {
                                        continue;
                                    }
                                    if action == 1 {
                                        assert_eq!(release(&mut stocks[product], amount), 0);
                                        counts[1] += 1;
                                    } else {
                                        assert_eq!(sell(&mut stocks[product], amount), 0);
                                        counts[2] += 1;
                                    }
                                }
                                held.phase = action + 1;
                                if action == 1 { 4 } else { 5 }
                            }
                        } else { 6 };
                        *entry = Some((command, tag, value));
                        (tag, value)
                    }
                };
                events.push(0);
                if exact_after {
                    expire(&mut orders, tick, false, true, rule, grace,
                           |product, quantity| assert_eq!(release(&mut stocks[product], quantity), 0),
                           &mut events, &mut expired_releases);
                }
                outcome
            };
            write!(out, "{case_index},{step},{tick},{current_tick},{tag},{reply}")?;
            for count in counts {
                write!(out, ",{count}")?;
            }
            for stock in &stocks {
                write!(out, ",{},{},{}", stock.available, stock.held, stock.sold)?;
            }
            for order in &orders {
                if let Some(order) = order {
                    write!(out, ",{},{},{}", order.phase, order.net, order.deadline)?;
                    order.command.write(&mut out)?;
                } else {
                    write!(out, ",0,0,0,0,0,0,0,0,0,0,0,0,0,0,0")?;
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
            write!(out, ",{}", events.len())?;
            for id in events {
                write!(out, ",{id}")?;
            }
            write!(out, ",{}", expired_releases.len())?;
            for (id, product, quantity) in expired_releases {
                write!(out, ",{id},{product},{quantity}")?;
            }
            writeln!(out)?;
            step += 1;
        }
    }
    out.flush()
}
