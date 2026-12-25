"""Generate a restoring F80 root with two unsigned U64 limbs at every trial."""


def normalized_root(odd):
    # Split each working word at bit 32. The remainder has 69 significant
    # bits. Each subtraction has an extra high bit to absorb its borrow.
    radix_shift = 5 if odd else 4
    statements = [
        "let m = f80::significand(value);",
        "let mask = 0xffffffffu64;",
        "let carry = 0x100000000u64;",
        "let rh0 = 0x800000000u64;",
        "let rl0 = 0u64;",
        f"let h0 = (m >> {32 - radix_shift}u32) - rh0;",
        f"let l0 = (m << {radix_shift}u32) & mask;",
    ]
    for i in range(1, 68):
        high, low = divmod(1 << (67-i), 1 << 32)
        j = i-1
        statements.extend([
            f"let xh{i} = (h{j} << 1u32) | (l{j} >> 31u32);",
            f"let xl{i} = (l{j} << 1u32) & mask;",
            f"let sum{i} = ((rl{j} << 1u32) & mask) | {low}u64;",
            f"let th{i} = ((rh{j} << 1u32) | (rl{j} >> 31u32)) | {high}u64;",
            f"let tl{i} = sum{i} & mask;",
            f"let dl{i} = (xl{i} | carry) - tl{i};",
            f"let dh{i} = ((xh{i} | 0x4000000000u64) - th{i}) - ((dl{i} >> 32u32) ^ 1u64);",
            f"let take{i} = dh{i} & 0x2000000000u64 == 0u64;",
            f"let rh{i} = if take{i} {{ rh{j} | {high}u64 }} else {{ rh{j} }};",
            f"let rl{i} = if take{i} {{ rl{j} | {low}u64 }} else {{ rl{j} }};",
            f"let h{i} = (if take{i} {{ dh{i} }} else {{ xh{i} }}) & 0x1fffffffffu64;",
            f"let l{i} = (if take{i} {{ dl{i} }} else {{ xl{i} }}) & mask;",
        ])
    statements.extend([
        "let truncated = (rh67 << 28u32) | (rl67 >> 4u32);",
        "let guard = rl67 & 8u64 != 0u64;",
        "let sticky = (rl67 & 7u64) | h67 | l67;",
        "let up = guard && (sticky != 0u64 || truncated & 1u64 != 0u64);",
        "let rounded = if up { truncated + 1u64 } else { truncated };",
        "f80::from_words(0x3fffu16, rounded | 0x8000000000000000u64)",
    ])
    return "{\n    " + "\n    ".join(statements) + "\n}"
