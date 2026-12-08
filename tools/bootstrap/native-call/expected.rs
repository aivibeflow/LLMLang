fn helper(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = p1;
    let v02: i32 = v00.checked_sub(v01)?;
    Some(v02)
}
pub fn scalar(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = p1;
    let v02: i32 = helper(v01, v00)?;
    let v03: i32 = 0x00000001_u32 as i32;
    let v04: i32 = v02.checked_add(v03)?;
    Some(v04)
}
