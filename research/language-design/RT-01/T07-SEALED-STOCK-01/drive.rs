use llmlang_native::{
    @enable@ as enable, @hold@ as hold, @initialize@ as initialize, @release@ as release, @sell@ as sell,
};
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout());
    for (case_index, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        let values: Vec<i64> = line.split(',').map(|value| value.parse().unwrap()).collect();
        let (units, initial_hold, policy, limit) = (values[0], values[1], values[2], values[3]);
        let mut state = initialize(units);
        let mut write = |step: i64, tag: i64, fields: [i64; 7]| -> io::Result<()> {
            writeln!(
                output, "{case_index},{step},{tag},{},{},{},{},{},{},{}",
                fields[0], fields[1], fields[2], fields[3], fields[4], fields[5], fields[6],
            )
        };
        macro_rules! fields {
            () => {
                [state.available, state.held, state.sold, state.total, state.pending, state.policy, state.limit]
            };
        }
        if initial_hold > 0 {
            let result = hold(&mut state, initial_hold);
            write(-2, result, fields!())?;
        }
        let result = enable(&mut state, policy, limit);
        write(-1, result, fields!())?;
        for (step, command) in values[4..].chunks_exact(2).enumerate() {
            let result = match command[0] {
                0 => hold(&mut state, command[1]),
                1 => release(&mut state, command[1]),
                2 => sell(&mut state, command[1]),
                _ => unreachable!(),
            };
            write(step as i64, result, fields!())?;
        }
    }
    output.flush()
}
