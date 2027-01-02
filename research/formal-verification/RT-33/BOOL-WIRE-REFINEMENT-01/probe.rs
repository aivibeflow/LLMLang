use std::collections::BTreeMap;
include!("core.rs");

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let key = &args[2];
    assert_eq!(key.len(), 64);
    let mut payload = key.as_bytes().to_vec();
    payload.extend(args[3].split(',').map(|b| b.parse::<u8>().unwrap()));
    let Some(query) = Query::parse(&args[1]) else {
        println!("null");
        return;
    };
    let table: Vec<Vec<bool>> = (0..query.valuations)
        .map(|v| query.assertions.iter().map(|t| t.value(v)).collect())
        .collect();
    let accepted = query.check(key, &payload);
    let mut count = 0u64;
    let mut positives = Vec::new();
    if args[4] == "all" {
        let n = query.valuations;
        assert!(matches!(n, 2 | 4));
        assert_eq!(payload.len(), 64 + n);
        for i in 0..(1u64 << (8 * n)) {
            payload[64..].copy_from_slice(&i.to_le_bytes()[..n]);
            if query.check(key, &payload) {
                positives.push(payload[64..].to_vec());
            }
            count += 1;
        }
    }
    println!("[{table:?},{accepted},{count},{positives:?}]");
}
