use std::env;
extern "C" {
    fn read(fd: i32, buf: *mut u8, count: usize) -> isize;
    fn pread(fd: i32, buf: *mut u8, count: usize, offset: i64) -> isize;
}
fn byte(fd: i32, positioned: bool) -> i32 {
    let mut b = 0;
    match unsafe { if positioned { pread(fd, &mut b, 1, 0) } else { read(fd, &mut b, 1) } } {
        1 => b.into(),
        0 => -2,
        _ => -1,
    }
}
fn main() {
    let args: Vec<i32> = env::args().skip(1).map(|v| v.parse().unwrap()).collect();
    let (a, b, at) = (args[0], args[1], args[2]);
    let tell = |fd| unsafe { llmlang_native::__POSITION__(fd, 0, 1) };
    unsafe {
        let trace = [llmlang_native::__POSITION__(a, at.into(), 0), tell(b),
            byte(b, false).into(), byte(a, true).into(), tell(b),
            llmlang_native::__RELEASE__(a).into(), tell(a), byte(b, false).into(),
            llmlang_native::__RELEASE__(b).into(), tell(b)];
        println!("{trace:?}");
    }
}
