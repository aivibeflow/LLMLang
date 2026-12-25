//! Independent syntax check for U150. Ignore only optional punctuation and
//! literal escapes. Preserve every identifier, reference, operand and group.
use llmlang_spg::named_function_text::NamedFunctionText;
use quote::ToTokens;
use syn::{visit_mut::{self, VisitMut}, Block, Lit};

struct Normalize;

impl VisitMut for Normalize {
    fn visit_lit_mut(&mut self, value: &mut Lit) {
        let span = value.span();
        match value {
            Lit::ByteStr(bytes) if bytes.suffix().is_empty() =>
                *bytes = syn::LitByteStr::new(&bytes.value(), span),
            Lit::Byte(byte) if byte.suffix().is_empty() =>
                *byte = syn::LitByte::new(byte.value(), span),
            Lit::Str(text) if text.suffix().is_empty() =>
                *text = syn::LitStr::new(&text.value(), span),
            _ => {}
        }
    }

    fn visit_arm_mut(&mut self, arm: &mut syn::Arm) {
        visit_mut::visit_arm_mut(self, arm);
        arm.comma = Some(Default::default());
    }

    fn visit_expr_tuple_mut(&mut self, tuple: &mut syn::ExprTuple) {
        visit_mut::visit_expr_tuple_mut(self, tuple);
        if tuple.elems.len() > 1 {
            tuple.elems.pop_punct();
        }
    }

    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        visit_mut::visit_expr_call_mut(self, call);
        call.args.pop_punct();
    }

    fn visit_expr_array_mut(&mut self, array: &mut syn::ExprArray) {
        visit_mut::visit_expr_array_mut(self, array);
        array.elems.pop_punct();
    }

    fn visit_expr_struct_mut(&mut self, record: &mut syn::ExprStruct) {
        visit_mut::visit_expr_struct_mut(self, record);
        record.fields.pop_punct();
    }
}

fn normalized(mut body: Block) -> String {
    Normalize.visit_block_mut(&mut body);
    body.into_token_stream().to_string()
}

pub(super) fn round_trip(id: &str, source: &str) -> String {
    let parse = |text| syn::parse_str::<Block>(text).unwrap_or_else(|error| panic!("{id}: {error}"));
    let render = |syntax: &Block| NamedFunctionText::render_frame_validator_candidate(syntax)
        .unwrap_or_else(|error| panic!("{id}: {error}"));
    let original = parse(source);
    let text = render(&original);
    let restored = parse(&text);
    assert_eq!(render(&restored), text, "unstable named output for {id}");
    assert_eq!(normalized(original), normalized(restored), "changed named syntax for {id}");
    text
}
