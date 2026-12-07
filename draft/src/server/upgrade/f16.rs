//! Authenticate and replay the published F16 narrowing and square-root bindings.

const WIDEN: &str = include_str!("f16_to_f64.llm");
const NARROW: &str = include_str!("f16_from_f64.llm");
const SQRT: &str = include_str!("f16_sqrt.llm");

// V10/V11 retained the F64 implementations used by archived F16 rounding.
pub(super) fn raw_rounding_bitcast(implementation: &str, body: &str) -> bool {
    matches!(
        (implementation, body),
        (
            "6047c762fb2887ef744da9f34221783f53f7e88dfc29c3c6079971370cfb0566"
                | "757d08fc6b316b3d5ca7e60fd3397e11a805a9b30708225a32d9383b91fb79f8",
            "{\n    builtin__to_bits_f64(value)\n}"
        ) | (
            "fbf2d7a2ea4a84f388b98b0c863ca0198033ac94af1c4bda58e74cb8b08bfdf1"
                | "ad8f6594877a35ee3d6b49b54a549bde6f2055c0b7fba69f33c4857d2484458c",
            "{\n    builtin__from_bits_f64(value)\n}"
        )
    )
}

pub(super) fn raw_wrapper(implementation: &str, body: &str) -> bool {
    (body == "{\n    builtin__from_f64_f16(value)\n}"
        && matches!(
            implementation,
            "22ba39e552f669798f15e0a4d901d668a6d1a0c7970bab1d8a3157fcf3418292"
                | "4aae1be30b006e037abb47b66dd9636504dd449adccec83d0dc041cc56fac4dc"
                | "a7add39f75e9b4667e1575bf12ab29f874d4b73fceecaced3a79a5bd9f17dec0"
                | "fa662ec25e164ed2f0b1b5bfcb62f867121ea7a983980789aa011b0ace53c3cd"
        ))
        || (body == "{\n    builtin__sqrt_f16(value)\n}"
            && matches!(
                implementation,
                "15e864a80fdf5c9e46967b808c45b72bc3ff8b4f0f7e4e57430578a581b0c60a"
                    | "67c947b7ca09e358baf36132cf375a8ff9df0953a0b3dd32e8ab4cf5465b8fc5"
                    | "83870bf01f11a2ea28901f412b2739d9c6688ce956bf87eda9bf98d848bd1ea0"
                    | "9d57ae9b259f26e37856351925174a270869cd3b57c83711f4d27e0a92e0ec50"
            ))
}

fn replay_rounding_bitcasts(implementation: &str, body: &str) -> Option<String> {
    let source = match implementation {
        "15687d50c13c76aba011597ca3d2cadc21e794a345aaf0e54a8b536bc98948bb"
        | "336723dd459b099eac788d6b63054ded9cdc7f13422d810afb0c1222e6995364" => {
            r#"{
    let bits = builtin::to_bits_f64(value);
    let exponent = (bits >> 52) & 0x7ffu64;
    if exponent < 1023 {
        builtin::from_bits_f64(bits & 0x8000_0000_0000_0000u64)
    } else if exponent >= 1075 {
        value
    } else {
        let fraction_mask = (1u64 << (1075 - exponent)) - 1;
        builtin::from_bits_f64(bits & !fraction_mask)
    }
}"#
        }
        "975b740f46e9574a7f93638d91175a7149b9d189ea9809de3ae639e134a650a8"
        | "d67f2d4777ae65a4c3a8d552e10c2610aeecb71bbb239d47e19d9b9673e5fa30" => {
            r#"{
    builtin::from_bits_f64(builtin::to_bits_f64(value) & 0x7fff_ffff_ffff_ffffu64)
}"#
        }
        "9757358695cdc7da64e9b0efa094081f1223af16fd792fb849fd0585b17593ab"
        | "dd1f28cdf447141995488565b2ae3b878d618c4e2849512dc6c3d80ea2c61263" => {
            r#"{
    let integral = libm::trunc(value);
    let distance = libm::abs_f64(value - integral);
    if distance > 0.5 || (distance == 0.5 && (integral as i64 & 1) != 0) {
        if (builtin::to_bits_f64(value) & 0x8000_0000_0000_0000u64) != 0 { integral - 1.0 } else { integral + 1.0 }
    } else {
        integral
    }
}"#
        }
        _ => return None,
    };
    (source == body).then(|| {
        body.replace("builtin::to_bits_f64(", "bitcast::<F64, U64>(")
            .replace("builtin::from_bits_f64(", "bitcast::<U64, F64>(")
    })
}

pub(super) fn rewrite(owner: &str, implementation: &str, body: &str) -> Option<String> {
    if owner != "libm" {
        return None;
    }
    if let Some(rewritten) = replay_rounding_bitcasts(implementation, body) {
        return Some(rewritten);
    }
    if body == "{\n    builtin::sqrt_f16(value)\n}"
        && matches!(
            implementation,
            "1245041f16db8a03f1aacb235cb4d6efb1b48824f8e490d3f6d38dbbe5f9ee84"
                | "2d8792bc9b02863665b3170c6ec36448b3a414490b509eff1dae533a5c4ac6ce"
                | "a0472f88218fd0e2b86c028ce81f903fc1fa0cb5e8ded7786e838b6e5907a236"
                | "f2a77c93e77658d2465416da0417fb667a3b9091505645d1af6e2e3349fb08f8"
        )
    {
        return Some(SQRT.trim().to_owned());
    }
    let (rounding, classification) = match implementation {
        "5ba7023c6ef733e4b46a5fd52a373b57af40a5cd7e6435dd33e32e98c4c935db"
        | "7fcc30f7b92915408f70f26ef8eb6d5c751dd6e9790f3b8056476640b01ad15b"
        | "d11bf13c7e794efa5e02ffd71a957a8169ad2f38237a2272cab08da74de52d81"
        | "e2f9dc4117873ae93035c2475c0d800800c3a39fd8b59bf890fd75740c0c71ac" => ("ceil", "builtin"),
        "b170997d01a0f7fa83e669896130032af26cddcaf3c558607d46d9b983c68c04" => ("ceil", "libm"),
        "1e5fc00eb3edddb7188c279168a852bb9259b5f991e9fd6c26ecf3248ced6149"
        | "7ee87403d29124aae047a023c599e421ce5996ddccecbf18598ef510ed23724e"
        | "c3f75d58d1ca0b7a6bb792e145b649022e07cedae09f59d47daccddbc76575d5"
        | "dae4729fbfd81a01f01343dbc2506e3b89a1efe5766c3bb601939520d0537196" => {
            ("floor", "builtin")
        }
        "c42b2d429ec28888cd1173126f1c14df23181bdbc9b9ece44304c361df9a64be" => ("floor", "libm"),
        "00f0fd8c612ab67afbb776c2a174d35ec2943b96b43c0dfd0807595ecc667af6"
        | "291bf071d8b08c487645996c5eed9223cb8fd020ac65952de85ef99a480bf5bb"
        | "3418491ae903994a74a64c27bea46134471c134b9fbfc7207660e90e79c50805"
        | "40c094d16b6aebc3799c30e09a62a47fc3a06e5e60250efff3bb967cf6e288db" => {
            ("round_ties_even", "builtin")
        }
        "741868dfed3b89ff73cd322a0ab65646633e9cca74793125ca1ca6bf2a0511f0" => {
            ("round_ties_even", "libm")
        }
        "6f56148bf509c6e92fb6ce80b32a757365be663f456110792e20b98a5fa633ee"
        | "99876d006a41c568bfbb7642a604ed43574fed800fb7339b12dc17d57677543e"
        | "dcae01db7e19ce66bd9021fb266b0acf8b02d0d4e18c301d9f74d6b499f7be57"
        | "df014696ea7b4326effa890b98f7bbd5971a6a7719e01daaae8ff6a896e88e14" => {
            ("trunc", "builtin")
        }
        "66997e99381f83e08f6a8c581d2944b7214a4ddf0181bac54f71b8ee2396dcb2" => ("trunc", "libm"),
        _ => return None,
    };
    let expected = format!(
        "{{\n    let widened = builtin::to_f64_f16(value);\n    if {classification}::is_finite_f64(widened) {{ builtin::from_f64_f16(libm::{rounding}_f64(widened)) }} else {{ value }}\n}}"
    );
    if body != expected {
        return None;
    }
    Some(format!(
        "{{ let widened = {}; if bitcast::<F64, U64>(widened) & 0x7fff_ffff_ffff_ffffu64 < 0x7ff0_0000_0000_0000u64 {{ let value: F64 = libm::{rounding}_f64(widened); {} }} else {{ value }} }}",
        WIDEN.trim(), NARROW.trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authenticates_rounding_call_and_its_original_classification() {
        let v9 = "40c094d16b6aebc3799c30e09a62a47fc3a06e5e60250efff3bb967cf6e288db";
        let v11 = "741868dfed3b89ff73cd322a0ab65646633e9cca74793125ca1ca6bf2a0511f0";
        let builtin = "{\n    let widened = builtin::to_f64_f16(value);\n    if builtin::is_finite_f64(widened) { builtin::from_f64_f16(libm::round_ties_even_f64(widened)) } else { value }\n}";
        let libm = builtin.replace("builtin::is_finite_f64", "libm::is_finite_f64");
        let body = rewrite("libm", v9, builtin).unwrap();
        assert_eq!(rewrite("libm", v11, &libm).as_deref(), Some(body.as_str()));
        assert!(body.contains("libm::round_ties_even_f64(widened)"));
        assert!(!body.contains("builtin::"));
        assert!(rewrite("libm", v11, builtin).is_none());
        assert!(rewrite("custom", v9, builtin).is_none());
    }
}
