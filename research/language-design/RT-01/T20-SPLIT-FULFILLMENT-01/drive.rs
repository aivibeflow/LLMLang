use std::io::{self, BufRead, BufWriter, Write};
use stock_native::{@construct@ as construct, @hold@ as hold, @release@ as release, @sell@ as sell};

#[derive(Clone, Copy)]
struct Order {
    exists: i64,
    original: [i64; 3],
    held: [i64; 3],
    shipped: [i64; 3],
    released: [i64; 3],
}

impl Order {
    fn read(cells: &[i64]) -> Self {
        Self {
            exists: cells[0],
            original: cells[1..4].try_into().unwrap(),
            held: cells[4..7].try_into().unwrap(),
            shipped: cells[7..10].try_into().unwrap(),
            released: cells[10..13].try_into().unwrap(),
        }
    }

    fn write(&self, out: &mut impl Write) -> io::Result<()> {
        write!(out, ",{}", self.exists)?;
        for value in self.original.iter().chain(&self.held).chain(&self.shipped).chain(&self.released) {
            write!(out, ",{value}")?;
        }
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let variant = std::env::args().nth(1).expect("fixture variant");
    let mut output = BufWriter::new(io::stdout());
    for input in io::stdin().lock().lines() {
        let cells: Vec<i64> = input?.split(',').map(|value| value.parse().expect("integer fixture")).collect();
        let (state, command) = cells.split_at(cells.len() - 4);
        let mut stocks: [_; 3] = std::array::from_fn(|index| {
            let start = 3 + 3 * index;
            construct(state[start], state[start + 1], state[start + 2], state[index])
        });
        let mut orders: Vec<Order> = state[12..].chunks_exact(13).map(Order::read).collect();
        let selected = (command[1] - 1) as usize;
        let warehouse = (command[2] - 1) as usize;
        let quantity = command[3];
        let current = orders[selected];
        let remaining: i64 = current.held.iter().sum();
        let result = match command[0] {
            0 if current.exists != 0 => (2, [0; 3]),
            0 if stocks.iter().map(|stock| stock.available).sum::<i64>() < quantity => (3, [0; 3]),
            0 => {
                let mut need = quantity;
                let allocation = std::array::from_fn(|index| {
                    let taken = need.min(stocks[index].available);
                    assert_eq!(hold(&mut stocks[index], taken), 0);
                    need -= taken;
                    taken
                });
                orders[selected] = Order { exists: 1, original: allocation, held: allocation,
                                           shipped: [0; 3], released: [0; 3] };
                (1, allocation)
            }
            _ if current.exists == 0 => (4, [0; 3]),
            _ if remaining == 0 => (5, [0; 3]),
            1 if quantity > current.held[warehouse] => {
                if variant == "borrow_other_order" {
                    if let Some(owner) = orders.iter_mut().find(|order| order.held[warehouse] >= quantity) {
                        assert_eq!(sell(&mut stocks[warehouse], quantity), 0);
                        owner.held[warehouse] -= quantity;
                        owner.shipped[warehouse] += quantity;
                    }
                }
                (6, [0; 3])
            }
            1 => {
                assert_eq!(sell(&mut stocks[warehouse], quantity), 0);
                orders[selected].held[warehouse] -= quantity;
                orders[selected].shipped[warehouse] += quantity;
                (7, [remaining - quantity, 0, 0])
            }
            2 => {
                for index in 0..3 {
                    assert_eq!(release(&mut stocks[index], current.held[index]), 0);
                    orders[selected].released[index] += current.held[index];
                    orders[selected].held[index] = 0;
                }
                if variant == "return_already_shipped" {
                    for index in 0..3 {
                        let returned = current.shipped[index];
                        let stock = &mut stocks[index];
                        *stock = construct(stock.available + returned, stock.held, stock.sold - returned, stock.total);
                        orders[selected].shipped[index] = 0;
                        orders[selected].released[index] += returned;
                    }
                }
                (8, current.held)
            }
            _ => unreachable!("unknown command"),
        };
        write!(output, "{},{},{},{}", result.0, result.1[0], result.1[1], result.1[2])?;
        for stock in stocks {
            write!(output, ",{},{},{}", stock.available, stock.held, stock.sold)?;
        }
        for order in orders {
            order.write(&mut output)?;
        }
        writeln!(output)?;
    }
    output.flush()
}
