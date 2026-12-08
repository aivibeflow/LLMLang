pub fn scalar(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = 0x00000001_u32 as i32;
    let v02: i32 = v00.checked_add(v01)?;
    let v03: i32 = p1;
    let v04: i32 = 0xfffffffe_u32 as i32;
    let v05: i32 = v03.checked_sub(v04)?;
    let v06: i32 = v02.checked_mul(v05)?;
    Some(v06)
}
