extern "C" {
    fn clock_gettime(clock: i32, out: *mut i64) -> i32;
}

fn cpu_clock() -> u64 {
    let mut timespec = [0_i64; 2];
    // Linux x86-64 uses two signed 64-bit fields for timespec. Clock 3
    // reports CPU time charged to the executing OS thread.
    assert_eq!(unsafe { clock_gettime(3, timespec.as_mut_ptr()) }, 0);
    assert!(timespec[0] >= 0 && (0..1_000_000_000).contains(&timespec[1]));
    timespec[0] as u64 * 1_000_000_000 + timespec[1] as u64
}

fn cpu_start() -> (std::thread::ThreadId, u64) {
    (std::thread::current().id(), cpu_clock())
}

fn cpu_stop(arm: &str, event: &str, (worker, start): (std::thread::ThreadId, u64)) {
    let end = cpu_clock();
    assert_eq!(worker, std::thread::current().id());
    assert!(end >= start);
    println!("CPU,{arm},{event},{worker:?},{start},{end}");
}
