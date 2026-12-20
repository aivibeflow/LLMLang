fn main() {
    for (route, step) in [
        ("direct", llmlang_native::__DIRECT__ as fn(&mut _, i64, i64) -> i64),
        ("aliased", llmlang_native::__ALIASED__),
    ] {
        for initial in 0..3 {
            for replacement in 0..3 {
                for mode in 0..3 {
                    let mut frame = llmlang_native::__MAKE__(initial);
                    let result = step(&mut frame, replacement, mode);
                    println!("{route} {initial} {replacement} {mode} {} {} {} {} {result}",
                             frame.first, frame.middle, frame.last, frame.cell);
                }
            }
        }
    }
}
