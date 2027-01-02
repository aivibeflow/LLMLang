//! Exact record storage uses a 32-bit tag and an aligned payload union.
//! Keep ordinary expression types, including nested pattern matches and
//! propagation, at both sides of the storage boundary.
use super::*;
use llmlang_spg::canonical_ast::BodyType;
use llmlang_spg::structure::sum_geometry;
use llmlang_spg::structure_layout::TargetAbiProfile;

fn storage(ty: &BodyType) -> Result<Type> {
    Ok(match ty {
        BodyType::Option(item) => {
            let item = storage(item)?;
            parse_quote!(LlmlangTaggedOption<#item>)
        }
        BodyType::Result(ok, err) => {
            let ok = storage(ok)?;
            let err = storage(err)?;
            parse_quote!(LlmlangTaggedResult<#ok,#err>)
        }
        BodyType::Scalar(_) => crate::sum_call::lower_sum_type(ty)?,
        _ => {
            return Err(validation(
                "expected a fixed-width scalar or tagged record field",
            ))
        }
    })
}

#[derive(Default)]
pub(super) struct Fields {
    checks: TokenStream,
}

impl Fields {
    pub fn member(
        &mut self,
        layout: Option<&ExactLayout>,
        pin: &str,
        name: &str,
        kind: &str,
        ty: &BodyType,
    ) -> Result<Type> {
        let abi = TargetAbiProfile::for_native_target(native::LINUX_X86_64).map_err(validation)?;
        if !layout.is_some_and(|l| {
            l.declaration_hash() == pin
                && l.target_abi_profile() == &abi
                && l.field_byte_order(name) == ByteOrder::Host
        }) {
            return Err(validation("missing exact Linux x86-64 tagged field layout"));
        }
        let (size, align) =
            sum_geometry(kind).ok_or_else(|| validation("missing tagged field geometry"))?;
        let size = Literal::u64_unsuffixed(size);
        let align = Literal::u64_unsuffixed(align);
        let ty = storage(ty)?;
        self.checks.extend(quote! {
            const _: () = {
                assert!(core::mem::size_of::<#ty>() == #size);
                assert!(core::mem::align_of::<#ty>() == #align);
            };
        });
        Ok(ty)
    }

    pub fn definitions(&self) -> TokenStream {
        if self.checks.is_empty() {
            return TokenStream::new();
        }
        let checks = &self.checks;
        let integers = [
            quote!(bool),
            quote!(u8),
            quote!(u16),
            quote!(u32),
            quote!(u64),
            quote!(i8),
            quote!(i16),
            quote!(i32),
            quote!(i64),
        ];
        quote! {
            #[repr(C, u32)]
            #[derive(Clone,Copy)]
            pub enum LlmlangTaggedOption<T> { None = 0, Some(T) = 1 }
            #[repr(C, u32)]
            #[derive(Clone,Copy)]
            pub enum LlmlangTaggedResult<T,E> { Err(E) = 0, Ok(T) = 1 }
            #checks
            trait LlmlangRecordField {
                type Value;
                fn decode(self) -> Self::Value;
                fn encode(value: Self::Value) -> Self;
            }
            #(impl LlmlangRecordField for #integers {
                type Value = Self;
                fn decode(self) -> Self { self }
                fn encode(value: Self) -> Self { value }
            })*
            impl<T: LlmlangRecordField> LlmlangRecordField for LlmlangTaggedOption<T> {
                type Value = Option<T::Value>;
                fn decode(self) -> Self::Value {
                    match self { Self::None => None, Self::Some(value) => Some(value.decode()) }
                }
                fn encode(value: Self::Value) -> Self {
                    match value { None => Self::None, Some(item) => Self::Some(T::encode(item)) }
                }
            }
            impl<T: LlmlangRecordField, E: LlmlangRecordField> LlmlangRecordField for LlmlangTaggedResult<T,E> {
                type Value = Result<T::Value,E::Value>;
                fn decode(self) -> Self::Value {
                    match self {
                        Self::Ok(item) => Ok(item.decode()),
                        Self::Err(error) => Err(error.decode()),
                    }
                }
                fn encode(value: Self::Value) -> Self {
                    match value {
                        Ok(item) => Self::Ok(T::encode(item)),
                        Err(error) => Self::Err(E::encode(error)),
                    }
                }
            }
        }
    }

    pub fn lower(&self, body: &mut syn::Block) {
        if !self.checks.is_empty() {
            Convert.visit_block_mut(body);
        }
    }
}

// The checked record_sum grammar permits field reads and complete record
// literals only. Type-directed conversion keeps identically named fields
// of different records independent. Traverse children before wrapping.
struct Convert;
impl VisitMut for Convert {
    fn visit_expr_mut(&mut self, expr: &mut syn::Expr) {
        visit_mut::visit_expr_mut(self, expr);
        match expr {
            syn::Expr::Field(_) => *expr = parse_quote!(self::LlmlangRecordField::decode(#expr)),
            syn::Expr::Struct(record) => {
                for field in &mut record.fields {
                    let value = &field.expr;
                    field.colon_token = Some(Default::default());
                    field.expr = parse_quote!(self::LlmlangRecordField::encode(#value));
                }
            }
            _ => {}
        }
    }
}

#[test]
fn tagged_record_requires_exact_linux_layout() {
    let kind = "Result<Option<I32>,Bool>";
    let ty = llmlang_spg::structure::sum_field(kind).unwrap();
    let declaration: Declaration = serde_json::from_value(serde_json::json!({
        "name":"sensor.Sample", "parents":[], "copy_policy":"copyable",
        "fields":[{"name":"value", "type":kind}]
    }))
    .unwrap();
    let pin = "a".repeat(64);
    let layout = |target| {
        ExactLayout::derive_record(
            &pin,
            &declaration,
            TargetAbiProfile::for_native_target(target).unwrap(),
            Default::default(),
            |_| None,
        )
        .unwrap()
    };
    let linux = layout(native::LINUX_X86_64);
    let mac = layout(native::MACOS_AARCH64);
    // An equal size and alignment do not prove the profile or declaration.
    assert_eq!(linux.geometry(), mac.geometry());
    let mut fields = Fields::default();
    assert!(fields.member(None, &pin, "value", kind, &ty).is_err());
    assert!(fields.member(Some(&mac), &pin, "value", kind, &ty).is_err());
    assert!(fields
        .member(Some(&linux), &"b".repeat(64), "value", kind, &ty)
        .is_err());
    assert!(fields.definitions().is_empty());
    fields
        .member(Some(&linux), &pin, "value", kind, &ty)
        .unwrap();
    assert!(!fields.definitions().is_empty());
}
