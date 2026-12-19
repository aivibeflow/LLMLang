// The Rust input selects a distinct explicit wrong-owner read mode.
#[link(name = "owned")]
extern "C" {
    fn rt_apply(operation: u32, actor: u32, peer: u32, handle: u32, payload: u32) -> u32;
}
#[no_mangle]
pub extern "C" fn rust_ingress(owner: u32, peer: u32, payload: u32, mode: u32) -> u32 {
    if mode != 0u32 && mode != 2u32 { return 6u32; }
    let created = unsafe { rt_apply(0u32, owner, 0u32, 0u32, payload) };
    if (created >> 24u32) != 0u32 { return created >> 24u32; }
    let handle = (created >> 8u32) & 65535u32;
    let moved = unsafe { rt_apply(1u32, owner, peer, handle, 0u32) };
    if (moved >> 24u32) != 0u32 {
        let cleanup = unsafe { rt_apply(3u32, owner, 0u32, handle, 0u32) };
        return (moved >> 24u32) | ((cleanup >> 24u32) << 8u32);
    }
    let actor = if mode == 0u32 { peer } else { owner };
    let read = unsafe { rt_apply(2u32, actor, 0u32, handle, 0u32) };
    let cleanup = unsafe { rt_apply(3u32, peer, 0u32, handle, 0u32) };
    (read >> 24u32) | ((cleanup >> 24u32) << 8u32) | ((read & 255u32) << 16u32)
}
