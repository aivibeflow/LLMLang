//! Internal fixed-layout address plan. It has no callee or provider evidence.
use crate::{native, validation, Result};
use llmlang_spg::structure_layout::ExactLayout;
use serde_json::{json, Value};
use syn::{ext::IdentExt, Ident};

pub(super) const FSTAT_NUMBER: u16 = 5;
pub(super) const ARRAY_ELEMENTS: u64 = 18;
const OUTPUT_ARGUMENT: usize = 1;
const LINUX_X86_64_REGISTERS: [&str; 6] = ["rdi", "rsi", "rdx", "r10", "r8", "r9"];

/// The descriptor and output array occupy distinct raw words; no operand
/// carries an extent. The length belongs to the local storage geometry.
enum NativeWord<'source> {
    ZeroExtendedU32(&'source Ident),
    WholeExclusiveU64Array(&'source Ident),
    Zero,
}

pub(super) struct FixedOutputAddressPlan<'source, 'layout> {
    descriptor: &'source Ident,
    local: &'source Ident,
    layout: &'layout ExactLayout,
    type_hash: String,
    capacity_bytes: u64,
    natural_alignment_bytes: u64,
}

impl<'source, 'layout> FixedOutputAddressPlan<'source, 'layout> {
    /// Construct after the enclosing source matcher and staged type check
    /// have established the exact lexical operands and layout identity.
    pub(super) fn from_fstat_array(
        descriptor: &'source Ident,
        local: &'source Ident,
        layout: &'layout ExactLayout,
    ) -> Result<Self> {
        let (_, stride, alignment) = llmlang_spg::c_scalar_type("U64")
            .ok_or_else(|| validation("fstat diagnostic requires native U64 array geometry"))?;
        let capacity = stride
            .checked_mul(ARRAY_ELEMENTS)
            .ok_or_else(|| validation("fstat diagnostic array extent overflow"))?;
        if capacity != layout.geometry().size || alignment != layout.geometry().alignment {
            return Err(validation(
                "fstat preflight array and target layout have different geometry",
            ));
        }
        Ok(Self {
            descriptor,
            local,
            layout,
            type_hash: layout.type_hash().map_err(validation)?,
            capacity_bytes: capacity,
            natural_alignment_bytes: alignment,
        })
    }

    fn arguments(&self) -> [NativeWord<'source>; 6] {
        [
            NativeWord::ZeroExtendedU32(self.descriptor),
            NativeWord::WholeExclusiveU64Array(self.local),
            NativeWord::Zero,
            NativeWord::Zero,
            NativeWord::Zero,
            NativeWord::Zero,
        ]
    }

    pub(super) fn refusal_report(&self) -> Value {
        // All six slots are known, including zeros for the four unused
        // arguments. A future emitter should consume the same order.
        let [NativeWord::ZeroExtendedU32(descriptor), NativeWord::WholeExclusiveU64Array(local), ..] =
            self.arguments()
        else {
            unreachable!("fixed fstat operand ordering");
        };
        debug_assert_ne!(descriptor.unraw(), local.unraw());
        let target = native::LINUX_X86_64;
        json!({
            "status": "REFUSED_MISSING_ACTIVE_PROVIDER_PREMISE",
            "scope": "AUTHORED_LEXICAL_LAYOUT_DIAGNOSTIC",
            "target": {"arch": target.0, "os": target.1},
            "syscall_number": FSTAT_NUMBER,
            "layout_candidate": {
                "type_hash": self.type_hash,
                "layout_hash": self.layout.layout_hash(),
                "size_bytes": self.layout.geometry().size,
                "alignment_bytes": self.layout.geometry().alignment,
            },
            "output": {
                "raw_argument": OUTPUT_ARGUMENT,
                "register": LINUX_X86_64_REGISTERS[OUTPUT_ARGUMENT],
                "operand": "WHOLE_EXCLUSIVE_LOCAL_ARRAY",
                "element_type": "U64",
                "element_count": ARRAY_ELEMENTS,
                "capacity_bytes": self.capacity_bytes,
                "natural_alignment_bytes": self.natural_alignment_bytes,
                "offset_bytes": 0,
            },
        })
    }

    /// Render words for comparison, without attaching a callee or invoking it.
    #[cfg(test)]
    fn render_arguments(&self) -> [syn::Expr; 6] {
        use syn::{parse_quote, LitInt};

        self.arguments().map(|word| match word {
            NativeWord::ZeroExtendedU32(value) => parse_quote!(#value as usize),
            NativeWord::WholeExclusiveU64Array(value) => {
                let length = LitInt::new(&ARRAY_ELEMENTS.to_string(), value.span());
                parse_quote!(((&mut #value) as *mut [u64; #length]) as *mut u8 as usize)
            }
            NativeWord::Zero => parse_quote!(0usize),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::structure_layout::{exact_declaration_row, TargetAbiProfile};
    use syn::{parse_quote, Expr, ExprCast, Lit, Type};

    /// Inspect each actual Rust cast and the explicit effect-free word order.
    fn matches_native_words(words: &[Expr; 6]) -> bool {
        fn inner(mut value: &Expr) -> &Expr {
            while let Expr::Paren(paren) = value {
                if !paren.attrs.is_empty() {
                    break;
                }
                value = &paren.expr;
            }
            value
        }

        fn cast(value: &Expr) -> Option<(&Type, &Expr)> {
            let Expr::Cast(ExprCast {
                expr, ty, attrs, ..
            }) = inner(value)
            else {
                return None;
            };
            attrs.is_empty().then_some((ty, expr))
        }

        fn mutable_pointer(ty: &Type) -> Option<&Type> {
            let Type::Ptr(pointer) = ty else {
                return None;
            };
            pointer.mutability.is_some().then_some(&*pointer.elem)
        }

        fn named(ty: &Type, name: &str) -> bool {
            matches!(ty, Type::Path(path) if path.qself.is_none() && path.path.is_ident(name))
        }

        fn value_named(value: &Expr, name: &str) -> bool {
            matches!(inner(value), Expr::Path(path)
                if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident(name))
        }

        let [descriptor, address, padding @ ..] = words;
        let Some((word, descriptor)) = cast(descriptor) else {
            return false;
        };
        let Some((address_word, bytes)) = cast(address) else {
            return false;
        };
        let Some((byte_pointer, array)) = cast(bytes) else {
            return false;
        };
        let Some((array_pointer, loan)) = cast(array) else {
            return false;
        };
        let Some(Type::Array(array)) = mutable_pointer(array_pointer) else {
            return false;
        };
        let Expr::Reference(reference) = inner(loan) else {
            return false;
        };

        named(word, "usize") && value_named(descriptor, "fd")
            && named(address_word, "usize")
            && mutable_pointer(byte_pointer).is_some_and(|ty| named(ty, "u8"))
            && named(&array.elem, "u64")
            && matches!(&array.len, Expr::Lit(value) if value.attrs.is_empty()
                && matches!(&value.lit, Lit::Int(n) if n.suffix().is_empty() && n.base10_parse::<u64>().ok() == Some(18)))
            && reference.attrs.is_empty() && reference.mutability.is_some()
            && value_named(&reference.expr, "metadata")
            && padding.iter().all(|value| matches!(value, Expr::Lit(value) if value.attrs.is_empty()
                && matches!(&value.lit, Lit::Int(n) if n.suffix() == "usize" && n.base10_parse::<u64>().ok() == Some(0))))
    }

    // Geometry-only layout for renderer controls. The enclosing MCP
    // validator separately checks the exact stat TypeHash.
    fn layout(element: &str, count: u64) -> Result<ExactLayout> {
        let decl = serde_json::from_value(json!({
            "name":"test.Geometry","parents":[],"copy_policy":"copyable",
            "fields":[{"name":"storage","type":{"fixed_array":{"element":element,"length":count}}}]
        }))
        .map_err(validation)?;
        let row = exact_declaration_row(&decl, |_| unreachable!()).map_err(validation)?;
        ExactLayout::derive_record(
            row["struct_impl_hash"].as_str().unwrap(),
            &decl,
            TargetAbiProfile {
                abi: "linux-x86_64-sysv".into(),
                version: 1,
            },
            Default::default(),
            |_| None,
        )
        .map_err(validation)
    }

    #[test]
    fn fixed_output_renders_one_whole_base_word_and_four_pads() -> Result<()> {
        let layout = layout("U64", 18)?;
        let fd = parse_quote!(fd);
        let metadata = parse_quote!(metadata);
        let plan = FixedOutputAddressPlan::from_fstat_array(&fd, &metadata, &layout)?;
        let words = plan.render_arguments();
        assert!(matches_native_words(&words));
        for (slot, mutation) in [
            (0, parse_quote!(other as usize)),
            (
                1,
                parse_quote!(((&mut other) as *mut [u64; 18]) as *mut u8 as usize),
            ),
            (
                1,
                parse_quote!(((&metadata) as *const [u64; 18]) as *const u8 as usize),
            ),
            (
                1,
                parse_quote!(((&mut metadata) as *mut [u32; 36]) as *mut u8 as usize),
            ),
            (
                1,
                parse_quote!(((&mut metadata) as *mut [u64; 17]) as *mut u8 as usize),
            ),
            (
                1,
                parse_quote!(
                    ((&mut metadata) as *mut [u64; 18] as *mut u8).wrapping_add(8) as usize
                ),
            ),
            (2, parse_quote!(144usize)),
        ] {
            let mut changed = words.clone();
            changed[slot] = mutation;
            assert!(!matches_native_words(&changed), "slot {slot}");
        }
        let mut shifted = words;
        shifted.swap(1, 2);
        assert!(!matches_native_words(&shifted));
        Ok(())
    }

    #[test]
    fn fixed_output_refuses_incompatible_extent_or_alignment() -> Result<()> {
        let fd = parse_quote!(fd);
        let metadata = parse_quote!(metadata);
        for (element, count) in [("U64", 17), ("U32", 36)] {
            let invalid = layout(element, count)?;
            assert!(FixedOutputAddressPlan::from_fstat_array(&fd, &metadata, &invalid).is_err());
        }
        Ok(())
    }
}
