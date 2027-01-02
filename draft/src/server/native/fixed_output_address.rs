//! In-memory stat and fstat operand projection for refusal diagnostics and native comparison.
//! Kernel conformance and callable publication require separate evidence.
use crate::{native, validation, Result};
use llmlang_spg::structure_layout::ExactLayout;
use serde_json::{json, Value};
use syn::{ext::IdentExt, Ident};

pub(crate) use llmlang_spg::linux_stat::{StatWords, STAT_ABI};
const OUTPUT_ARGUMENT: usize = 1;
const LINUX_X86_64_REGISTERS: [&str; 6] = ["rdi", "rsi", "rdx", "r10", "r8", "r9"];

#[derive(Clone, Copy)]
pub(crate) enum MetadataInput {
    Descriptor,
    Pathname,
}

pub(crate) struct MetadataOperation {
    pub(crate) number: u16,
    pub(crate) name: &'static str,
    pub(crate) input: MetadataInput,
}

impl MetadataOperation {
    pub(crate) fn resolve(number: u16) -> Option<Self> {
        use llmlang_spg::canonical_ast::scoped_syscall::{declaration, Family};
        let (name, Family::Metadata, parameters) = declaration(number).ok()? else {
            return None;
        };
        Self::from_parameters(number, name, parameters)
    }

    fn from_parameters(
        number: u16,
        name: &'static str,
        parameters: &[llmlang_spg::canonical_ast::BodyType],
    ) -> Option<Self> {
        use llmlang_spg::canonical_ast::{BodyType::*, ScalarType};
        let input = match parameters {
            [ScopedCString, ScopedStatOutput] => MetadataInput::Pathname,
            [Scalar(ScalarType::U32), ScopedStatOutput] => MetadataInput::Descriptor,
            _ => return None,
        };
        Some(Self { number, name, input })
    }
}

/// The input and output array occupy distinct raw words. The output extent
/// belongs to local storage geometry.
enum NativeWord<'source> {
    ZeroExtendedU32(&'source Ident),
    SharedCString(&'source Ident),
    WholeExclusiveU64Array(ArrayPlace<'source>),
    Zero,
}

#[derive(Clone, Copy)]
enum ArrayPlace<'source> {
    Local(&'source Ident),
    #[cfg(test)]
    Borrowed(&'source Ident),
}

fn arguments<'source>(
    kind: MetadataInput,
    input: &'source Ident,
    place: ArrayPlace<'source>,
) -> [NativeWord<'source>; 6] {
    [
        match kind {
            MetadataInput::Descriptor => NativeWord::ZeroExtendedU32(input),
            MetadataInput::Pathname => NativeWord::SharedCString(input),
        },
        NativeWord::WholeExclusiveU64Array(place),
        NativeWord::Zero,
        NativeWord::Zero,
        NativeWord::Zero,
        NativeWord::Zero,
    ]
}

/// Convert checked operands to native words in raw order.
#[cfg(test)]
fn render(words: [NativeWord<'_>; 6]) -> [syn::Expr; 6] {
    use syn::{parse_quote, LitInt};

    words.map(|word| match word {
        NativeWord::ZeroExtendedU32(value) => parse_quote!(#value as usize),
        NativeWord::SharedCString(value) => parse_quote!(#value.as_ptr() as usize),
        NativeWord::WholeExclusiveU64Array(place) => {
            let (borrow, span) = match place {
                ArrayPlace::Local(local) => (parse_quote!(&mut #local), local.span()),
                ArrayPlace::Borrowed(array) => (parse_quote!(&mut *#array), array.span()),
            };
            let borrow: syn::Expr = borrow;
            let length = LitInt::new(&StatWords::current().unwrap().elements.to_string(), span);
            parse_quote!(((#borrow) as *mut [u64; #length]) as *mut u8 as usize)
        }
        NativeWord::Zero => parse_quote!(0usize),
    })
}

/// Render the six raw arguments from the witness's typed input and &mut [u64; 18].
/// The existing native wrapper receives the first two and supplies its own
/// syscall number and four padding words.
#[cfg(test)]
pub(crate) fn comparison_words(
    kind: MetadataInput,
    input: &Ident,
    array: &Ident,
) -> [syn::Expr; 6] {
    render(arguments(kind, input, ArrayPlace::Borrowed(array)))
}

pub(crate) struct FixedOutputAddressPlan<'source, 'layout> {
    operation: &'source MetadataOperation,
    input: &'source Ident,
    local: &'source Ident,
    layout: &'layout ExactLayout,
    type_hash: String,
    elements: u64,
    capacity_bytes: u64,
    natural_alignment_bytes: u64,
}

impl<'source, 'layout> FixedOutputAddressPlan<'source, 'layout> {
    /// Construct after the enclosing source matcher and staged type check
    /// have established the exact lexical operands and layout identity.
    pub(crate) fn from_metadata_array(
        operation: &'source MetadataOperation,
        input: &'source Ident,
        local: &'source Ident,
        layout: &'layout ExactLayout,
    ) -> Result<Self> {
        let (_, stride, alignment) = llmlang_spg::c_scalar_type("U64").ok_or_else(|| {
            validation("fixed metadata diagnostic requires native U64 array geometry")
        })?;
        let elements = StatWords::current().map_err(validation)?.elements;
        let capacity = stride
            .checked_mul(elements)
            .ok_or_else(|| validation("fixed metadata diagnostic array extent overflow"))?;
        if capacity != layout.geometry().size || alignment != layout.geometry().alignment {
            return Err(validation(
                "fixed metadata array and target layout have different geometry",
            ));
        }
        Ok(Self {
            operation,
            input,
            local,
            layout,
            type_hash: layout.type_hash().map_err(validation)?,
            elements,
            capacity_bytes: capacity,
            natural_alignment_bytes: alignment,
        })
    }

    pub(crate) fn refusal_report(&self) -> Value {
        let [input, NativeWord::WholeExclusiveU64Array(ArrayPlace::Local(local)), ..] =
            arguments(self.operation.input, self.input, ArrayPlace::Local(self.local))
        else {
            unreachable!("fixed metadata operand ordering");
        };
        let (binding, pathname) = match input {
            NativeWord::ZeroExtendedU32(binding) => (binding, false),
            NativeWord::SharedCString(binding) => (binding, true),
            _ => unreachable!("fixed metadata input ordering"),
        };
        debug_assert_ne!(binding.unraw(), local.unraw());
        let target = native::LINUX_X86_64;
        let mut report = json!({
            "status": "REFUSED_MISSING_ACTIVE_PROVIDER_PREMISE",
            "scope": "AUTHORED_LEXICAL_LAYOUT_DIAGNOSTIC",
            "target": {"arch": target.0, "os": target.1},
            "syscall_number": self.operation.number,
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
                "element_count": self.elements,
                "capacity_bytes": self.capacity_bytes,
                "natural_alignment_bytes": self.natural_alignment_bytes,
                "offset_bytes": 0,
            },
        });
        if pathname {
            report["input"] = json!({
                "raw_argument": 0,
                "register": LINUX_X86_64_REGISTERS[0],
                "operand": "SHARED_C_STRING_PARAMETER",
                "lookup": "PATHNAME",
                "separation": "DISTINCT_FRESH_OUTPUT_LOCAL",
            });
        }
        report
    }

    /// Render the checked lexical owned-local plan for comparison.
    #[cfg(test)]
    fn render_arguments(&self) -> [syn::Expr; 6] {
        render(arguments(
            self.operation.input,
            self.input,
            ArrayPlace::Local(self.local),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::structure_layout::{exact_declaration_row, TargetAbiProfile};
    use syn::{parse_quote, Expr, ExprCast, Lit, Type};

    /// Inspect each actual Rust cast and the explicit effect-free word order.
    fn matches_native_words(words: &[Expr; 6], reborrow: bool) -> bool {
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

        let place = inner(&reference.expr);
        let local = if reborrow {
            let Expr::Unary(dereference) = place else {
                return false;
            };
            if !dereference.attrs.is_empty() || !matches!(dereference.op, syn::UnOp::Deref(_)) {
                return false;
            }
            &*dereference.expr
        } else {
            place
        };

        named(word, "usize") && value_named(descriptor, "fd")
            && named(address_word, "usize")
            && mutable_pointer(byte_pointer).is_some_and(|ty| named(ty, "u8"))
            && named(&array.elem, "u64")
            && matches!(&array.len, Expr::Lit(value) if value.attrs.is_empty()
                && matches!(&value.lit, Lit::Int(n) if n.suffix().is_empty() && n.base10_parse::<u64>().ok() == Some(18)))
            && reference.attrs.is_empty() && reference.mutability.is_some()
            && value_named(local, "metadata")
            && padding.iter().all(|value| matches!(value, Expr::Lit(value) if value.attrs.is_empty()
                && matches!(&value.lit, Lit::Int(n) if n.suffix() == "usize" && n.base10_parse::<u64>().ok() == Some(0))))
    }

    // Geometry-only layout for renderer controls. The enclosing MCP
    // validator separately checks the full ABI declaration and exact layout.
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
    fn metadata_requires_a_supported_input_and_one_output() {
        use llmlang_spg::canonical_ast::{BodyType::*, ScalarType};
        assert!(MetadataOperation::resolve(1).is_none());
        assert!(MetadataOperation::resolve(u16::MAX).is_none());
        for invalid in [
            vec![ScopedCString],
            vec![ScopedStatOutput, ScopedCString],
            vec![Scalar(ScalarType::I32), ScopedStatOutput],
            vec![ScopedCString, ScopedStatOutput, Scalar(ScalarType::U32)],
        ] {
            assert!(MetadataOperation::from_parameters(721, "probe", &invalid).is_none());
        }
    }

    #[test]
    fn fixed_output_renders_one_whole_base_word_and_four_pads() -> Result<()> {
        let layout = layout("U64", 18)?;
        use llmlang_spg::canonical_ast::{BodyType::*, ScalarType};
        let operation = MetadataOperation::from_parameters(
            721, "probe", &[Scalar(ScalarType::U32), ScopedStatOutput],
        ).unwrap();
        let fd = parse_quote!(fd);
        let metadata = parse_quote!(metadata);
        let plan = FixedOutputAddressPlan::from_metadata_array(
            &operation,
            &fd,
            &metadata,
            &layout,
        )?;
        assert_eq!(plan.refusal_report()["syscall_number"], 721);
        let words = plan.render_arguments();
        assert!(matches_native_words(&words, false));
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
            assert!(!matches_native_words(&changed, false), "slot {slot}");
        }
        let mut shifted = words;
        shifted.swap(1, 2);
        assert!(!matches_native_words(&shifted, false));
        Ok(())
    }

    #[test]
    fn fixed_output_reborrows_the_comparison_array_base() {
        let words = comparison_words(
            MetadataInput::Descriptor,
            &parse_quote!(fd),
            &parse_quote!(metadata),
        );
        assert!(matches_native_words(&words, true));
        assert!(!matches_native_words(&words, false));
        let mut changed = words;
        changed[1] = parse_quote!(((&mut *other) as *mut [u64; 18]) as *mut u8 as usize);
        assert!(!matches_native_words(&changed, true));
    }

    #[test]
    fn pathname_word_is_the_shared_c_string_base() {
        let path = parse_quote!(path);
        let metadata = parse_quote!(metadata);
        let mut words = comparison_words(MetadataInput::Pathname, &path, &metadata);
        let Expr::Cast(cast) = &words[0] else {
            panic!("expected pathname address cast");
        };
        let Expr::MethodCall(address) = cast.expr.as_ref() else {
            panic!("expected shared C-string address");
        };
        assert!(
            matches!(&*address.receiver, Expr::Path(receiver) if receiver.path.is_ident("path"))
        );
        assert_eq!(address.method, "as_ptr");
        assert!(address.args.is_empty());
        assert!(matches!(&*cast.ty, Type::Path(ty) if ty.path.is_ident("usize")));
        // Verify the output and padding independently with the existing
        // descriptor-specific oracle after substituting the first word.
        words[0] = parse_quote!(fd as usize);
        assert!(matches_native_words(&words, true));
    }

    #[test]
    fn fixed_output_refuses_incompatible_extent_or_alignment() -> Result<()> {
        use llmlang_spg::canonical_ast::{BodyType::*, ScalarType};
        let operation = MetadataOperation::from_parameters(
            721, "probe", &[Scalar(ScalarType::U32), ScopedStatOutput],
        ).unwrap();
        let fd = parse_quote!(fd);
        let metadata = parse_quote!(metadata);
        for (element, count) in [("U64", 17), ("U32", 36)] {
            let invalid = layout(element, count)?;
            assert!(FixedOutputAddressPlan::from_metadata_array(
                &operation,
                &fd,
                &metadata,
                &invalid
            )
            .is_err());
        }
        Ok(())
    }
}
