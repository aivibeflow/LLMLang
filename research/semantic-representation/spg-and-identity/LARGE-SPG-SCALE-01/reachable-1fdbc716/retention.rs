//! One process per treatment, same thread and input for all windows.
use llmlang_spg::{semantic_identity::FunctionIndex, Rows};
use std::{env, fs, hint::black_box, time::Instant};

fn rss() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    status.lines().find(|l| l.starts_with("VmRSS:")).unwrap()
        .split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let package = llmlang_spg::load(std::path::Path::new(&args[1]),
        &llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS, Default::default()).unwrap();
    let mut rows: Rows = package.tables["functions"].clone();
    assert_eq!(rows.len(), 100);
    for row in rows.values_mut() {
        assert!(row["named_text"].is_object());
        if args[2] == "semantic" {
            row.as_object_mut().unwrap().remove("named_text");
        }
    }
    let initial = rss();
    for window in 0..6 {
        let start = Instant::now();
        for _ in 0..10 {
            drop(black_box(FunctionIndex::rebuild(black_box(&rows)).unwrap()));
        }
        println!("{}", serde_json::json!({"window":window,"ns":start.elapsed().as_nanos(),
            "initial_kib": initial, "rss_kib": rss()}));
    }
}
