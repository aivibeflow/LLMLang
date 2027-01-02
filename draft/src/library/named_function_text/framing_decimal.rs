//! Name-preserving syntax for the bounded decimal emitter.
pub(super) const SOURCE: &str = r#"{
    let mut __output = __vector_clone_path(__prefix);
    let mut __magnitude: U64 = if __signed { __value >> 1 } else { __value };
    if __signed && __value & 1 != 0 {
        __vector_push_path(__output, b'-');
        __magnitude += 1;
    }
    let mut __digits = [0_u8; 20];
    let mut __used: USize = 0;
    loop {
        __digits[__used] = b'0' + ((__magnitude % 10) as U8);
        __used += 1;
        __magnitude /= 10;
        if __magnitude == 0 { break; }
    }
    while __used != 0 {
        __used -= 1;
        __vector_push_path(__output, __digits[__used]);
    }
    __output
}"#;
