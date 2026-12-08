pub fn scalar(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = p1;
    let v02: i32 = 0xfffffffe_u32 as i32;
    let v03: i32 = v00.checked_mul(v02)?;
    let v04: i32 = v03.checked_sub(v01)?;
    let v05: i32 = v03.checked_add(v04)?;
    Some(v05)
}
