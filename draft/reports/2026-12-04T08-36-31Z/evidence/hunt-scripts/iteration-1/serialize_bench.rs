use std::fs::File;
use std::io::Write;
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let data = std::fs::read(&path).unwrap();
    println!("state bytes: {}", data.len());
    let value: serde_json::Value = serde_json::from_slice(&data).unwrap();

    for round in 0..3 {
        // 1. unbuffered to_writer into a temp file
        let mut temp = tempfile::NamedTempFile::new_in("/tmp").unwrap();
        let start = Instant::now();
        serde_json::to_writer(&mut temp, &value).unwrap();
        let unbuffered = start.elapsed();
        temp.as_file().sync_all().unwrap();
        let unbuf_total = start.elapsed();

        // 2. to_vec + single write_all
        let start = Instant::now();
        let bytes = serde_json::to_vec(&value).unwrap();
        let vec_time = start.elapsed();
        let mut temp2 = tempfile::NamedTempFile::new_in("/tmp").unwrap();
        let start2 = Instant::now();
        temp2.write_all(&bytes).unwrap();
        let write_time = start2.elapsed();
        temp2.as_file().sync_all().unwrap();
        let buf_total = start2.elapsed();

        println!(
            "round {}: unbuffered serialize={:?} (+sync={:?}) | to_vec={:?} write_all={:?} (+sync={:?})",
            round, unbuffered, unbuf_total, vec_time, write_time, buf_total
        );
        let _ = std::mem::drop(bytes);
    }
}
