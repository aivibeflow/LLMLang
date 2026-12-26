// Comparison-only proof of the archived signed cast's domain.
use super::{
    ABS32, ABS64, FROM32, FROM64, FROM_BITS, PLAIN, ROUND32, ROUND64, TO32, TO64, TO_BITS, TRUNC32,
    TRUNC64,
};
use llmlang_spg::{CallableKind, Package};
use quote::ToTokens;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Format {
    Binary32,
    Binary64,
}

struct Spec {
    float: &'static str,
    word: &'static str,
    rust_word: &'static str,
    cast: &'static str,
    fraction: u32,
    exponent: u32,
    width: u32,
    sign: &'static str,
    magnitude: &'static str,
    // The five rows are the root, truncation, absolute value, to-bits and from-bits.
    names: [&'static str; 5],
    pins: [&'static str; 5],
}

impl Format {
    fn spec(self) -> Spec {
        match self {
            Self::Binary32 => Spec {
                float: "F32",
                word: "U32",
                rust_word: "u32",
                cast: "i32",
                fraction: 23,
                exponent: 8,
                width: 32,
                sign: "0x8000_0000u32",
                magnitude: "0x7fff_ffffu32",
                names: [
                    "round_ties_even_f32",
                    "trunc_f32",
                    "abs_f32",
                    "to_bits_f32",
                    "from_bits_f32",
                ],
                pins: [ROUND32, TRUNC32, ABS32, TO32, FROM32],
            },
            Self::Binary64 => Spec {
                float: "F64",
                word: "U64",
                rust_word: "u64",
                cast: "i64",
                fraction: 52,
                exponent: 11,
                width: 64,
                sign: "0x8000_0000_0000_0000u64",
                magnitude: "0x7fff_ffff_ffff_ffffu64",
                names: [
                    "round_ties_even_f64",
                    "trunc",
                    "abs_f64",
                    "to_bits_f64",
                    "from_bits_f64",
                ],
                pins: [ROUND64, TRUNC64, ABS64, TO64, FROM64],
            },
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Domain {
    format: &'static str,
    signed_width: u32,
    integral_magnitude_exclusive: u64,
}

type Check<T> = Result<T, &'static str>;

fn exact_block(actual: &str, expected: &str) -> bool {
    let tokens = |body: &str| {
        syn::parse_str::<syn::Block>(body).map(|block| block.to_token_stream().to_string())
    };
    matches!((tokens(actual), tokens(expected)), (Ok(actual), Ok(expected)) if actual == expected)
}

fn selected_body<'a>(
    archive: &'a Package,
    name: &str,
    implementation: &str,
    contract: &str,
    input: &str,
    output: &str,
) -> Check<&'a str> {
    let name = format!("libm.{name}");
    let mut interfaces = archive.tables["interfaces"]
        .iter()
        .filter(|(_, row)| row["name"] == name);
    let (interface, interface_row) = interfaces.next().ok_or("missing interface")?;
    if interfaces.next().is_some() || interface_row["public_contract_hash"] != contract {
        return Err("changed interface requirement");
    }
    let mut selections = archive.tables["bindings"]
        .values()
        .filter(|row| row["interface_hash"] == *interface && row["arch"] == "" && row["os"] == "");
    let selection = selections.next().ok_or("missing portable selection")?;
    if selections.next().is_some() || selection["impl_hash"] != implementation {
        return Err("changed portable selection");
    }
    let row = archive.tables["functions"]
        .get(implementation)
        .ok_or("missing body")?;
    if row["arch"] != ""
        || row["os"] != ""
        || row["provided_contract_hash"] != contract
        || !archive.tables["contracts"].contains_key(contract)
    {
        return Err("changed provider target or contract");
    }
    let signature = archive
        .function_signature(row)
        .map_err(|_| "invalid function signature")?;
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or("missing parameters")?;
    if signature.callable_kind() != CallableKind::Synchronous
        || signature.typed.get("type_parameters").is_some()
        || signature.typed.get("safety").is_some()
        || parameters.len() != 1
        || parameters[0]["name"] != "value"
        || parameters[0]["type"] != input
        || signature.typed["result"] != output
    {
        return Err("changed typed signature");
    }
    row["canonical_body"].as_str().ok_or("missing named source")
}

fn exact_rules(archive: &Package, contract: &str, predicate: Option<&str>) -> bool {
    let rules = archive.tables["contract_rules"]
        .values()
        .filter(|row| row["contract_hash"] == contract)
        .collect::<Vec<_>>();
    match (predicate, rules.as_slice()) {
        (None, []) => true,
        (Some(predicate), [row]) => row["kind"] == "ensures" && row["predicate"] == predicate,
        _ => false,
    }
}

fn exact_edges(archive: &Package, caller: &str, expected: &[(&str, &str)]) -> bool {
    let rows = archive.tables["verification_obligations"]
        .values()
        .filter(|row| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller)
        .map(|row| {
            Some((
                row["callee_impl_hash"].as_str()?,
                row["caller_required_contract_hash"].as_str()?,
            ))
        })
        .collect::<Option<Vec<_>>>();
    rows.is_some_and(|rows| {
        rows.len() == expected.len()
            && rows.into_iter().collect::<BTreeSet<_>>() == expected.iter().copied().collect()
    })
}

fn checked_tie_domain(archive: &Package, format: Format) -> Check<Domain> {
    let f = format.spec();
    let [root, trunc, abs, to, from] = f.names;
    let [root_pin, trunc_pin, abs_pin, to_pin, from_pin] = f.pins;
    let [float, word, rust_word, cast] = [f.float, f.word, f.rust_word, f.cast];
    let [sign, magnitude] = [f.sign, f.magnitude];
    let fraction = f.fraction;
    let exponent_mask = (1u32 << f.exponent) - 1;
    let bias = exponent_mask / 2;
    let integral_exponent = bias + fraction;
    let exponent_mask = format!("0x{exponent_mask:x}{rust_word}");

    let root_source = selected_body(archive, root, root_pin, PLAIN, float, float)?;
    let trunc_source = selected_body(archive, trunc, trunc_pin, PLAIN, float, float)?;
    let abs_source = selected_body(archive, abs, abs_pin, PLAIN, float, float)?;
    let to_source = selected_body(archive, to, to_pin, TO_BITS, float, word)?;
    let from_source = selected_body(archive, from, from_pin, FROM_BITS, word, float)?;

    let bit_edges = [(to_pin, TO_BITS), (from_pin, FROM_BITS)];
    if !exact_rules(archive, PLAIN, None)
        || !exact_rules(archive, TO_BITS, Some("result == bits(value)"))
        || !exact_rules(archive, FROM_BITS, Some("bits(result) == value"))
        || !exact_edges(
            archive,
            root_pin,
            &[(trunc_pin, PLAIN), (abs_pin, PLAIN), (to_pin, TO_BITS)],
        )
        || !exact_edges(archive, trunc_pin, &bit_edges)
        || !exact_edges(archive, abs_pin, &bit_edges)
        || !exact_edges(archive, to_pin, &[])
        || !exact_edges(archive, from_pin, &[])
    {
        return Err("changed exact provider obligations");
    }
    let expected_root = format!(
        r#"{{
        let integral = libm::{trunc}(value);
        let distance = libm::{abs}(value - integral);
        if distance > 0.5 || (distance == 0.5 && (integral as {cast} & 1) != 0) {{
            if (libm::{to}(value) & {sign}) != 0 {{ integral - 1.0 }} else {{ integral + 1.0 }}
        }} else {{ integral }}
    }}"#
    );
    if !exact_block(root_source, &expected_root) {
        return Err("changed immutable binding, tie guard or parity");
    }
    let expected_trunc = format!(
        r#"{{
        let bits = libm::{to}(value);
        let exponent = (bits >> {fraction}) & {exponent_mask};
        if exponent < {bias} {{
            libm::{from}(bits & {sign})
        }} else if exponent >= {integral_exponent} {{
            value
        }} else {{
            let fraction_mask = (1{rust_word} << ({integral_exponent} - exponent)) - 1;
            libm::{from}(bits & !fraction_mask)
        }}
    }}"#
    );
    if !exact_block(trunc_source, &expected_trunc)
        || !exact_block(
            abs_source,
            &format!("{{ libm::{from}(libm::{to}(value) & {magnitude}) }}"),
        )
        || !exact_block(
            to_source,
            &format!("{{ bitcast::<{float}, {word}>(value) }}"),
        )
        || !exact_block(
            from_source,
            &format!("{{ bitcast::<{word}, {float}>(value) }}"),
        )
    {
        return Err("changed truncation, absolute value or bitcast provider");
    }

    // The inner && reaches the conversion only when the same distance is 0.5.
    // The outer || must also have taken its false edge. This is IEEE value
    // semantics, conditional on the subtraction having returned a value.
    // An all-ones exponent returns input unchanged in truncation. Subtracting
    // an unchanged infinity or NaN yields NaN, and clearing its sign keeps
    // the NaN class; NaN cannot satisfy equality with 0.5.
    // At or above the integral exponent every finite word is integral and
    // unchanged. Its difference with itself is zero, also excluding the tie.
    let exponent_limit = (1u32 << f.exponent) - 1;
    if integral_exponent >= exponent_limit {
        return Err("invalid IEEE exponent partition");
    }
    // Remaining exponents below the bias yield signed zero. The middle
    // partition clears exactly the fractional bits; its exponent and sign
    // are preserved. Both cases are finite integral values with magnitude
    // below 2^fraction. This is strictly below the signed magnitude limit.
    let cleared = (bias..integral_exponent).map(|exponent| integral_exponent - exponent);
    if !cleared.into_iter().all(|n| (1..=fraction).contains(&n)) || fraction >= f.width - 1 {
        return Err("invalid signed conversion bound");
    }
    Ok(Domain {
        format: float,
        signed_width: f.width,
        integral_magnitude_exclusive: 1u64 << fraction,
    })
}

#[test]
fn archived_round_cast_tie_domain_rejects_changed_source_and_provider() {
    let mut archive = super::archive();
    for (format, exclusive) in [(Format::Binary32, 1 << 23), (Format::Binary64, 1 << 52)] {
        let f = format.spec();
        assert_eq!(
            checked_tie_domain(&archive, format),
            Ok(Domain {
                format: f.float,
                signed_width: f.width,
                integral_magnitude_exclusive: exclusive
            })
        );
        let [root, trunc, abs, to, from] = f.pins;
        for (implementation, old, changed) in [
            (root, f.cast, f.rust_word),
            (root, f.cast, "i16"),
            (root, "distance == 0.5", "distance == 0.25"),
            (root, "distance == 0.5 && (integral as", "(integral as"),
            (
                root,
                "distance > 0.5 || (distance == 0.5 &&",
                "distance > 0.5 || (distance == 0.5 ||",
            ),
            (root, "let integral", "let mut integral"),
            (root, "integral as", "value as"),
            (root, "value - integral", "integral - value"),
            (root, "& 1) != 0", "& 1) == 0"),
            (root, "integral - 1.0", "integral + 1.0"),
            (trunc, "bits & !fraction_mask", "bits & fraction_mask"),
            (abs, f.magnitude, f.sign),
            (to, "bitcast", "different_bitcast"),
            (from, "bitcast", "different_bitcast"),
        ] {
            let row = archive
                .tables
                .get_mut("functions")
                .unwrap()
                .get_mut(implementation)
                .unwrap();
            let original = row["canonical_body"].as_str().unwrap().to_owned();
            let edited = original.replacen(old, changed, 1);
            assert_ne!(edited, original);
            row["canonical_body"] = edited.into();
            assert!(
                checked_tie_domain(&archive, format).is_err(),
                "accepted {old} → {changed}"
            );
            archive
                .tables
                .get_mut("functions")
                .unwrap()
                .get_mut(implementation)
                .unwrap()["canonical_body"] = original.into();
        }
        let edges = archive.tables.get_mut("verification_obligations").unwrap();
        let hash = edges
            .iter()
            .find(|(_, row)| {
                row["kind"] == "call_compatibility"
                    && row["caller_impl_hash"] == root
                    && row["callee_impl_hash"] == trunc
            })
            .unwrap()
            .0
            .clone();
        let edge = edges.remove(&hash).unwrap();
        assert_eq!(
            checked_tie_domain(&archive, format),
            Err("changed exact provider obligations")
        );
        archive
            .tables
            .get_mut("verification_obligations")
            .unwrap()
            .insert(hash, edge);

        let name = format!("libm.{}", f.names[1]);
        let interface = archive.tables["interfaces"]
            .iter()
            .find(|(_, row)| row["name"] == name)
            .unwrap()
            .0
            .clone();
        let bindings = archive.tables.get_mut("bindings").unwrap();
        let key = bindings
            .iter()
            .find(|(_, row)| {
                row["interface_hash"] == interface && row["arch"] == "" && row["os"] == ""
            })
            .unwrap()
            .0
            .clone();
        bindings.get_mut(&key).unwrap()["impl_hash"] = abs.into();
        assert_eq!(
            checked_tie_domain(&archive, format),
            Err("changed portable selection")
        );
        archive
            .tables
            .get_mut("bindings")
            .unwrap()
            .get_mut(&key)
            .unwrap()["impl_hash"] = trunc.into();
    }
}

#[test]
fn archived_round_cast_tie_domain_matches_boundary_observations() {
    let archive = super::archive();
    macro_rules! observe {
        ($format:expr, $float:ty, $bits:ty, $signed:ty) => {{
            let bound = checked_tie_domain(&archive, $format)
                .unwrap()
                .integral_magnitude_exclusive as $float;
            let half = bound - 0.5;
            let signed_limit = (<$signed>::MAX as $float);
            let cases: &[($float, bool)] = &[
                (0.5, true),
                (1.5, true),
                (half, true),
                (<$float>::from_bits(half.to_bits() - 1 as $bits), false),
                (<$float>::from_bits(half.to_bits() + 1 as $bits), false),
                (0.0, false),
                (<$float>::from_bits(1), false),
                (bound, false),
                (signed_limit, false),
                (<$float>::MAX, false),
                (<$float>::INFINITY, false),
                (<$float>::NAN, false),
            ];
            for (x, expected) in cases {
                for x in [*x, -*x] {
                    let integral = x.trunc();
                    let distance = (x - integral).abs();
                    let reaches_cast = distance <= 0.5 && distance == 0.5;
                    assert_eq!(reaches_cast, *expected, "{x:?}");
                    if reaches_cast {
                        assert!(
                            integral.is_finite()
                                && integral.fract() == 0.0
                                && integral.abs() < bound
                        );
                        assert_eq!((integral as $signed) as $float, integral);
                    }
                }
            }
        }};
    }
    observe!(Format::Binary32, f32, u32, i32);
    observe!(Format::Binary64, f64, u64, i64);
}
