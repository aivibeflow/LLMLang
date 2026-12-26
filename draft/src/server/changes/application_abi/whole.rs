//! Linux x86-64 whole-record review only. A declaration describes a
//! conditional boundary, never evidence that a caller meets its premises.
use super::{obligations, Package, Result, SyscallTail, IMPL};
use crate::{hash, native, native_record, record_call, structural_result, validation};
use quote::quote;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
enum Scalar {
    I32,
    U32,
}

struct Parameter {
    name: &'static str,
    requirement: &'static str,
    ty: Scalar,
    allowed: &'static [i32],
}

/// One exclusive, initialized eight-byte record in rdi, followed by at
/// most five guarded integer operands in source order. No retained pointers.
pub(super) struct Contract {
    pub(super) name: &'static str,
    pub(super) resource: &'static str,
    number: u16,
    role: &'static str,
    pin: &'static str,
    record: &'static str,
    offsets: &'static [u64],
    read: Option<[u8; 2]>,
    write: [u8; 2],
    scalars: &'static [Parameter],
    fields: &'static [(&'static str, i16)],
    effects: &'static [&'static str],
    success: &'static [(i64, &'static str)],
    requires_live_reader: bool,
}

use Scalar::{I32, U32};

// ADR-052, ADR-059 and ADR-065 D. Exact pins identify the reviewed
// declarations. Neither scalar guards nor a matching layout prove authority.
const CONTRACTS: &[Contract] = &[
    Contract {
        name: "pipe2",
        number: 293,
        resource: "protected ordered pair acquisition and cleanup",
        role: "pipe_slots",
        pin: "91cd400984dcfa645adc4ab9408d59f10c3993d8c5a8af7c2bd820da2e860020",
        record: "syscalls.PipeSlots",
        offsets: &[0, 4],
        read: None,
        write: [0, 8],
        scalars: &[Parameter { name: "flags", requirement: "flags", ty: I32, allowed: &[524288] }],
        fields: &[],
        effects: &["allocate_descriptor", "create_pipe", "modify_user_buffer"],
        success: &[(0, "distinct_fresh_blocking_cloexec_reader_then_writer")],
        requires_live_reader: false,
    },
    Contract {
        name: "poll",
        number: 7,
        resource: "a live protected reader and revents-only output",
        role: "poll_fd",
        pin: "baafbdea8626a62f4948e76f786fad0d9f16c1516eee2c470ce2c10452b922dc",
        record: "syscalls.PollFd",
        offsets: &[0, 4, 6],
        read: Some([0, 8]),
        write: [6, 8],
        scalars: &[
            Parameter { name: "count", requirement: "count", ty: U32, allowed: &[1] },
            Parameter { name: "timeout", requirement: "timeouts_ms", ty: I32, allowed: &[10, 1000] },
        ],
        fields: &[("events", 1), ("revents", 0)],
        effects: &["modify_user_buffer", "suspend_calling_thread"],
        success: &[(0, "zero_revents"), (1, "nonzero_revents")],
        requires_live_reader: true,
    },
];

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Operand {
    role: String,
    parameter: u8,
    declaration: String,
    layout: String,
    registered_type: String,
    read: Option<[u8; 2]>,
    write: [u8; 2],
}

pub(super) fn lookup(number: u16) -> Option<&'static Contract> {
    CONTRACTS.iter().find(|contract| contract.number == number)
}

impl Contract {
    pub(super) fn matches(&self, signature: &str, tail: &SyscallTail) -> bool {
        if tail.number != self.number
            || tail.main != "builtin::syscall"
            || tail.fallback.is_some()
            || self.scalars.len() > 5
            || tail.args.len() != 1 + self.scalars.len()
            || tail.args[0] != "place"
        {
            return false;
        }
        let slot = json!({"borrow":"exclusive","type":{"struct_impl_hash":self.pin}});
        let mut parameters = vec![format!("place: {slot}")];
        for (arg, param) in tail.args[1..].iter().zip(self.scalars) {
            if arg.to_string() != param.name {
                return false;
            }
            let ty = match param.ty {
                I32 => "I32",
                U32 => "U32",
            };
            parameters.push(format!("{}: {ty}", param.name));
        }
        signature == format!("({}) -> I64", parameters.join(", "))
    }

    fn checked(&self, package: &Package) -> Result<Operand> {
        let (declaration, layout, ty) =
            structural_result::record_layout(package, self.pin, "syscall", true)?;
        let g = layout.geometry();
        if declaration.name != self.record
            || record_call::exact_type(package, self.pin)? != ty
            || package.tables["structure_bindings"]
                .values()
                .any(|b| b["structure_name"] == self.record)
            || (g.size, g.alignment, g.array_stride) != (8, 4, 8)
            || g.field_offsets != self.offsets
            || !g.internal_padding.is_empty()
            || g.trailing_padding != 0
        {
            return Err(validation("invalid exclusive syscall record"));
        }
        Ok(Operand {
            role: self.role.into(),
            parameter: 0,
            declaration: self.pin.into(),
            layout: layout.layout_hash().into(),
            registered_type: ty,
            read: self.read,
            write: self.write,
        })
    }

    pub(super) fn validate_storage(&self, package: &Package) -> Result<()> {
        self.checked(package).map(|_| ())
    }

    pub(super) fn review(
        &self,
        package: &Package,
        signature: &str,
        edge: &obligations::ResolvedCall,
    ) -> Result<Value> {
        let typed = llmlang_spg::parse_function_signature(&package.manifest, signature)
            .map_err(validation)?;
        if llmlang_spg::function_signature_text(&typed.typed).map_err(validation)? != signature {
            return Err(validation("noncanonical scoped syscall signature"));
        }
        let operand = self.checked(package)?;
        let (words, guards, source) = self.lower(&typed.typed, &operand)?;
        let query = json!({"signature":typed.typed,"primitive":edge,"target":["x86_64","linux"],
            "registers":["rax","rdi","rsi","rdx","r10","r8","r9"],"words":words,"requires":guards,
            "loan":"exclusive_initialized_whole_until_final_return","result":"unchanged_rax_i64",
            "memory":"ADR-052/pipe2-poll","dispatch":"ADR-059/0006","errno_output":"discard",
            "conditional_assumptions":{"status":"ASSUMED","effects":self.effects,
                "success":self.success,"errno":[-4095,-1],"otherwise":"invalid_premise"}});
        let replay: Operand = serde_json::from_value(query["words"][1].clone()).map_err(validation)?;
        if replay != self.checked(package)? {
            return Err(validation("changed scoped record operand"));
        }
        Ok(
            json!({"scoped_record_abi":{"query_hash":hash(&("llmlang-scoped-record-abi/v1",&query))?,
            "query":query,"private_source":source,"wrapper_admitted":false,"native_checked":false,
            "caller_loan_checked":false,"owners_issued":0,"process_restart_exclusion_checked":false}}),
        )
    }

    // Derive the register report and Rust operands together from the checked
    // parameter order. Keep the address expression inside the synchronous call.
    fn lower(&self, typed: &Value, operand: &Operand) -> Result<(Vec<Value>, Value, String)> {
        let params = typed["parameters"].as_array().ok_or_else(|| validation("missing parameters"))?;
        if typed["result"] != "I64" || params.len() != 1 + self.scalars.len()
            || params.len() > 6 || params[0]["name"] != "place"
        {
            return Err(validation("wrong scoped syscall signature"));
        }
        let mut words = vec![json!(self.number), json!(operand)];
        let record = native_record::symbol(&operand.registered_type);
        let mut declarations = vec![quote!(place: &mut #record)];
        let mut arguments = vec![quote!(core::ptr::from_mut(place) as usize)];
        let mut guards = json!({});
        let mut checks = Vec::new();
        for (index, parameter) in params.iter().enumerate().skip(1) {
            let spec = &self.scalars[index - 1];
            if parameter["name"] != spec.name || spec.allowed.is_empty() {
                return Err(validation("invalid scalar operand"));
            }
            let name = syn::parse_str::<syn::Ident>(spec.name).map_err(|e| validation(e.to_string()))?;
            let (ty, adaptation, expression) = match (parameter["type"].as_str(), spec.ty) {
                (Some("I32"), I32) => (quote!(i32), "sign_extend_i32", quote!(#name as isize as usize)),
                (Some("U32"), U32) => (quote!(u32), "zero_extend_u32", quote!(#name as usize)),
                _ => return Err(validation("wrong scalar adaptation")),
            };
            declarations.push(quote!(#name: #ty));
            words.push(json!([adaptation, index]));
            arguments.push(expression);
            let values = spec.allowed;
            checks.push(quote!(assert!([#(#values),*].iter().any(|v| i64::from(*v) == i64::from(#name)));));
            guards[spec.requirement] = match values {
                [only] => json!(only),
                _ => json!(values),
            };
        }
        for &(field, value) in self.fields {
            let member = syn::parse_str::<syn::Ident>(field).map_err(|e| validation(e.to_string()))?;
            checks.push(quote!(assert_eq!(place.#member, #value);));
            guards[field] = json!(value);
        }
        if self.requires_live_reader {
            guards["requires_live_reader"] = json!(true);
        }
        words.resize(7, json!(0));
        arguments.resize(6, quote!(0));
        let name = syn::parse_str::<syn::Ident>(self.name).map_err(|e| validation(e.to_string()))?;
        let raw = native::source_symbol(IMPL);
        let number = usize::from(self.number);
        let function = quote! {
            unsafe fn #name(#(#declarations),*) -> i64 {
                #(#checks)*
                unsafe { #raw(#number, #(#arguments),*) }
            }
        };
        Ok((words, guards, function.to_string()))
    }
}

// Compiler correspondence only. This local declaration never enters lookup
// or the assumption catalog. Exercise the last register and signed operands.
#[test]
fn positional_tail_requires_exact_types_and_order() {
    let contract = Contract {
        name: "sample",
        number: 60000,
        scalars: &[
            Parameter { name: "a", requirement: "a", ty: I32, allowed: &[-3] },
            Parameter { name: "b", requirement: "b", ty: U32, allowed: &[2] },
            Parameter { name: "c", requirement: "c", ty: U32, allowed: &[0] },
            Parameter { name: "d", requirement: "d", ty: I32, allowed: &[5] },
            Parameter { name: "e", requirement: "e", ty: I32, allowed: &[-1] },
        ],
        ..CONTRACTS[0]
    };
    let slot = json!({"borrow":"exclusive","type":{"struct_impl_hash":contract.pin}});
    let signature = format!("(place: {slot}, a: I32, b: U32, c: U32, d: I32, e: I32) -> I64");
    let source = "{ builtin::syscall(60000, place, a, b, c, d, e) }";
    let tail = syn::parse_str::<SyscallTail>(source).unwrap();
    assert!(contract.matches(&signature, &tail));
    let reordered = source.replace("d, e", "e, d");
    assert!(!contract.matches(&signature, &syn::parse_str(&reordered).unwrap()));
    let mut typed = json!({"result":"I64","parameters":[
        {"name":"place","type":slot},{"name":"a","type":"I32"},{"name":"b","type":"U32"},
        {"name":"c","type":"U32"},{"name":"d","type":"I32"},{"name":"e","type":"I32"}
    ]});
    let operand = Operand {
        role: contract.role.into(),
        parameter: 0,
        declaration: contract.pin.into(),
        layout: "test".into(),
        registered_type: contract.pin.into(),
        read: contract.read,
        write: contract.write,
    };
    let (words, _, source) = contract.lower(&typed, &operand).unwrap();
    assert_eq!(words[6], json!(["sign_extend_i32", 5]));
    assert_eq!(words[3], json!(["zero_extend_u32", 2]));
    syn::parse_str::<syn::ItemFn>(&source).unwrap();
    typed["parameters"][5]["type"] = json!("U32");
    assert!(contract.lower(&typed, &operand).is_err());
}
