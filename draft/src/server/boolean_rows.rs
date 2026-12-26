// The proof harness in RT-07/BOOLEAN-ROWS-01 adds only contracts and invariants.
pub(super) const KEY_BYTES: usize = 64;

/// Check the complete v1 payload against a parsed query. The evaluator is
/// called only for existing assertions and valuations, in valuation order.
pub(super) fn check_rows<F: Fn(usize, usize) -> bool>(
    key: &[u8],
    payload: &[u8],
    valuations: usize,
    assertions: usize,
    value: F,
) -> bool {
    if key.len() != KEY_BYTES || valuations == 0 || valuations > 256
        || assertions == 0 || assertions > 256 || payload.len() != KEY_BYTES + valuations
    {
        return false;
    }
    let mut i = 0;
    while i < KEY_BYTES {
        if payload[i] != key[i] {
            return false;
        }
        i += 1;
    }
    let mut row = 0;
    while row < valuations {
        let selected = payload[KEY_BYTES + row] as usize;
        if selected >= assertions || value(row, selected) {
            return false;
        }
        row += 1;
    }
    true
}
