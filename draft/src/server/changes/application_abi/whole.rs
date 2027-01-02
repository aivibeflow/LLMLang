//! Linux x86-64 whole-record review only. A declaration describes a
//! conditional boundary, never evidence that a caller meets its premises.
use super::{obligations, Package, Result, SyscallTail, WholeFrame};
use crate::{hash, native, native_record, record_call, structural_result, validation};
use llmlang_spg::structure::{CopyPolicy, Declaration, MemberType};
use quote::quote;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
enum Scalar {
    I32,
    U32,
}

impl Scalar {
    fn spelling(self) -> &'static str {
        match self {
            Self::I32 => "I32",
            Self::U32 => "U32",
        }
    }
}

// A storage shape alone cannot select the semantic operation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WholeUse {
    AcquireBlockingPair,
    WaitForReader,
}

pub(crate) struct Parameter {
    name: &'static str,
    requirement: &'static str,
    ty: Scalar,
    pub(crate) allowed: &'static [i32],
}

/// One exclusive, initialized eight-byte record in rdi, followed by at
/// most five guarded integer operands in source order. No retained pointers.
pub(crate) struct Contract {
    operation: WholeUse,
    pub(crate) name: &'static str,
    pub(super) resource: &'static str,
    pub(crate) number: u16,
    frame: WholeFrame,
    private_names: &'static [&'static str],
    meaning: &'static str,
    role: &'static str,
    types: &'static [&'static str],
    offsets: &'static [u64],
    read: Option<[u8; 2]>,
    write: [u8; 2],
    pub(crate) scalars: &'static [Parameter],
    pub(crate) fields: &'static [(usize, &'static str, i16)],
    pub(crate) effects: &'static [&'static str],
    success: &'static [(i64, &'static str)],
    requires_live_reader: bool,
}

use Scalar::{I32, U32};

// ADR-052, ADR-059 and ADR-065 D. Check the exact selected declaration
// against the ABI and its state invariant. Neither scalar guards nor a matching layout prove authority.
const CONTRACTS: &[Contract] = &[
    Contract {
        operation: WholeUse::AcquireBlockingPair,
        name: "pipe2",
        number: 293,
        frame: WholeFrame::DescriptorPair,
        private_names: &["fildes", "flags"],
        meaning: "status",
        resource: "protected ordered pair acquisition and cleanup",
        role: "pipe_slots",
        types: &["I32", "I32"],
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
        operation: WholeUse::WaitForReader,
        name: "poll",
        number: 7,
        frame: WholeFrame::PollEntry,
        private_names: &["ufds", "nfds", "timeout_msecs"],
        meaning: "event_count",
        resource: "a live protected reader and revents-only output",
        role: "poll_fd",
        types: &["I32", "I16", "I16"],
        offsets: &[0, 4, 6],
        read: Some([0, 8]),
        write: [6, 8],
        scalars: &[
            Parameter { name: "count", requirement: "count", ty: U32, allowed: &[1] },
            Parameter { name: "timeout", requirement: "timeouts_ms", ty: I32, allowed: &[10, 1000] },
        ],
        fields: &[(1, "events", 1), (2, "revents", 0)],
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

fn unique_operation(contracts: &[Contract], operation: WholeUse) -> Option<&Contract> {
    let mut matches = contracts.iter().filter(|c| c.operation == operation);
    let selected = matches.next()?;
    matches.next().is_none().then_some(selected)
}

pub(crate) fn comparison_operation(operation: WholeUse) -> Result<&'static Contract> {
    unique_operation(CONTRACTS, operation)
        .and_then(|c| lookup(c.number))
        .ok_or_else(|| validation("missing or ambiguous whole-frame contract"))
}

pub(super) fn projections() -> impl Iterator<Item = super::Contract> {
    CONTRACTS.iter().map(Contract::projection)
}

pub(super) fn lookup(number: u16) -> Option<&'static Contract> {
    let frame = super::whole_frame(number)?;
    let contract = CONTRACTS.iter().find(|c| c.number == number)?;
    (contract.frame == frame && super::named_contract(contract.name)?.number == number)
        .then_some(contract)
}

impl Contract {
    // A pointer projection describes register placement only. State,
    // allocation provenance and exclusive access still require review.
    fn projection(&self) -> super::Contract {
        let pointer = match self.frame {
            WholeFrame::DescriptorPair => "MutPtr<I32>",
            WholeFrame::PollEntry => "MutPtr<pollfd>",
        };
        let parameters = std::iter::once(pointer)
            .chain(self.scalars.iter().map(|param| param.ty.spelling()))
            .collect::<Vec<_>>();
        super::Contract {
            frame: Some((self.frame, self.private_names)),
            number: self.number,
            role: self.name,
            parameters: parameters.into(),
            meaning: self.meaning,
            effects: self.effects,
        }
    }

    fn pin(typed: &Value) -> Option<&str> {
        let first = &typed["parameters"][0]["type"];
        let pin = first["type"]["struct_impl_hash"].as_str()?;
        (llmlang_spg::check_hash(pin).is_ok()
            && *first == json!({"borrow":"exclusive","type":{"struct_impl_hash":pin}}))
            .then_some(pin)
    }

    pub(super) fn matches(&self, typed: &Value, tail: &SyscallTail) -> bool {
        let Some(params) = typed["parameters"].as_array() else { return false };
        Self::pin(typed).is_some()
            && typed["result"] == "I64"
            && tail.number == self.number && tail.fallback.is_none()
            && self.scalars.len() <= 5 && params.len() == 1 + self.scalars.len()
            && tail.args.len() == params.len()
            && tail.args.iter().zip(params).all(|(arg, p)| p["name"] == arg.to_string())
            && params[1..].iter().zip(self.scalars).all(|(p, spec)| {
                p["type"] == spec.ty.spelling()
            })
    }

    // Reconstruct the original operation-exit invariant in declaration order.
    // State field names are local to the record. They carry no ABI authority.
    fn check_state(&self, package: &Package, d: &Declaration) -> Result<()> {
        let invalid = || validation("invalid exclusive syscall record state");
        if d.copy_policy != CopyPolicy::Copyable || d.fields.len() != self.types.len()
            || !d.fields.iter().zip(self.types).all(|(field, expected)| {
                matches!(&field.kind, MemberType::Scalar(kind) if kind == *expected)
            })
        {
            return Err(invalid());
        }
        let shape: Vec<_> = d.fields.iter().map(|f| json!({"path":[f.name],"type":f.kind})).collect();
        let field = |index: usize| json!({"op":"field","role":"self","state":"current","path":[d.fields[index].name]});
        let (left, right) = match self.fields.first() {
            Some(&(index, _, value)) => (field(index), json!({"op":"int","value":value})),
            None => (field(0), field(0)),
        };
        let signature = serde_json::from_value(json!({"roles":[{"name":"self","shape":{"fields":shape}}]}))?;
        let rule = serde_json::from_value(json!({"kind":"invariant","check_boundary":"operation_exit",
            "predicate":{"op":"binary","operator":"eq","left":left,"right":right}}))?;
        let mut expected = Package::empty(package.manifest.clone()).as_unified_profile().map_err(validation)?;
        let pin = expected.stage_state_contract(llmlang_spg::state_contract::Kind::Structure, &signature, &[rule], &[])
            .map_err(validation)?;
        if d.contract_hash.as_deref() != Some(pin.as_str())
            || package.tables["contracts"].get(&pin).is_none_or(|row| row["contract_kind"] != "structure"
                || row["state_signature"] != expected.tables["contracts"][&pin]["state_signature"])
            || package.tables["contract_rules"].values().filter(|row| row["contract_hash"] == pin).count() != 1
            || expected.tables["contract_rules"].iter().any(|(key, row)| package.tables["contract_rules"].get(key) != Some(row))
        {
            return Err(invalid());
        }
        Ok(())
    }

    fn checked(&self, owner: &str, package: &Package, typed: &Value) -> Result<(Operand, Declaration)> {
        let pin = Self::pin(typed).ok_or_else(|| validation("missing exclusive record parameter"))?;
        let (declaration, layout, ty) =
            structural_result::record_layout(package, pin, "syscall", true)?;
        self.check_state(package, &declaration)?;
        let g = layout.geometry();
        if !llmlang_spg::unified_imports::slot_prefixes_interface(owner, &declaration.name).map_err(validation)?
            || record_call::exact_type(package, pin)? != ty
            || package.tables["structure_bindings"]
                .values()
                .any(|b| b["structure_name"] == declaration.name)
            || (g.size, g.alignment, g.array_stride) != (8, 4, 8)
            || g.field_offsets != self.offsets
            || !g.internal_padding.is_empty()
            || g.trailing_padding != 0
        {
            return Err(validation("invalid exclusive syscall record"));
        }
        Ok((Operand {
            role: self.role.into(),
            parameter: 0,
            declaration: pin.into(),
            layout: layout.layout_hash().into(),
            registered_type: ty,
            read: self.read,
            write: self.write,
        }, declaration))
    }

    pub(super) fn validate_storage(&self, owner: &str, package: &Package, typed: &Value) -> Result<()> {
        self.checked(owner, package, typed).map(|_| ())
    }

    pub(super) fn review(
        &self,
        owner: &str,
        package: &Package,
        signature: &str,
        edge: &obligations::ResolvedCall,
    ) -> Result<Value> {
        let typed = llmlang_spg::parse_function_signature(&package.manifest, signature)
            .map_err(validation)?;
        if llmlang_spg::function_signature_text(&typed.typed).map_err(validation)? != signature {
            return Err(validation("noncanonical scoped syscall signature"));
        }
        let (operand, declaration) = self.checked(owner, package, &typed.typed)?;
        let (words, guards, source) = self.lower(&typed.typed, &operand, &declaration.fields, &edge.callee_impl_hash)?;
        let query = json!({"signature":typed.typed,"primitive":edge,"target":["x86_64","linux"],
            "registers":["rax","rdi","rsi","rdx","r10","r8","r9"],"words":words,"requires":guards,
            "loan":"exclusive_initialized_whole_until_final_return","result":"unchanged_rax_i64",
            "memory":"ADR-052/pipe2-poll","dispatch":"ADR-059/0006","errno_output":"discard",
            "conditional_assumptions":{"status":"ASSUMED","effects":self.effects,
                "success":self.success,"errno":[-4095,-1],"otherwise":"invalid_premise"}});
        let replay: Operand = serde_json::from_value(query["words"][1].clone()).map_err(validation)?;
        if replay != self.checked(owner, package, &typed.typed)?.0 {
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
    fn lower(&self, typed: &Value, operand: &Operand, fields: &[llmlang_spg::structure::Field], implementation: &str) -> Result<(Vec<Value>, Value, String)> {
        let params = typed["parameters"].as_array().ok_or_else(|| validation("missing parameters"))?;
        if typed["result"] != "I64" || params.len() != 1 + self.scalars.len()
            || params.len() > 6 || Self::pin(typed) != Some(operand.declaration.as_str())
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
            if spec.allowed.is_empty() {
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
        for &(index, field, value) in self.fields {
            let actual = fields.get(index).ok_or_else(|| validation("missing guarded member"))?;
            let member = syn::parse_str::<syn::Ident>(&actual.name).map_err(|e| validation(e.to_string()))?;
            checks.push(quote!(assert_eq!(place.#member, #value);));
            guards[field] = json!(value);
        }
        if self.requires_live_reader {
            guards["requires_live_reader"] = json!(true);
        }
        words.resize(7, json!(0));
        arguments.resize(6, quote!(0));
        let name = syn::parse_str::<syn::Ident>(self.name).map_err(|e| validation(e.to_string()))?;
        let raw = native::source_symbol(implementation);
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
        private_names: &["input", "arg1", "arg2", "arg3", "arg4", "arg5"],
        scalars: &[
            Parameter { name: "a", requirement: "a", ty: I32, allowed: &[-3] },
            Parameter { name: "b", requirement: "b", ty: U32, allowed: &[2] },
            Parameter { name: "c", requirement: "c", ty: U32, allowed: &[0] },
            Parameter { name: "d", requirement: "d", ty: I32, allowed: &[5] },
            Parameter { name: "e", requirement: "e", ty: I32, allowed: &[-1] },
        ],
        ..CONTRACTS[0]
    };
    let operation = contract.operation;
    let alternatives = [contract, Contract { ..CONTRACTS[0] }];
    assert!(unique_operation(&alternatives, operation).is_none());
    assert!(unique_operation(&alternatives[..1], WholeUse::WaitForReader).is_none());
    let contract = unique_operation(&alternatives[..1], operation).unwrap();
    assert_eq!((contract.name, contract.number), ("sample", 60000));
    let pin = "ab".repeat(32);
    let slot = json!({"borrow":"exclusive","type":{"struct_impl_hash":pin}});
    let source = "{ builtin::syscall(60000, place, a, b, c, d, e) }";
    let tail = syn::parse_str::<SyscallTail>(source).unwrap();
    let mut typed = json!({"result":"I64","parameters":[
        {"name":"place","type":slot},{"name":"a","type":"I32"},{"name":"b","type":"U32"},
        {"name":"c","type":"U32"},{"name":"d","type":"I32"},{"name":"e","type":"I32"}
    ]});
    assert!(contract.matches(&typed, &tail));
    let abi = contract.projection();
    let signature = "(place: MutPtr<I32>, a: I32, b: U32, c: U32, d: I32, e: I32) -> I64";
    let plan = super::project_contract(&abi, signature, source).unwrap();
    assert_eq!(plan["words"][0], 60000);
    assert_eq!(plan["words"][1], json!(["place", "MutPtr<I32>", "require_valid_address"]));
    assert_eq!(plan["words"][3], json!(["b", "U32", "zero_extend_u32"]));
    assert_eq!(plan["words"][6], json!(["e", "I32", "sign_extend_i32"]));
    assert_eq!(plan["proposed_effects"], json!(contract.effects));
    assert!(super::project_contract(&abi, &signature.replace("b: U32", "b: I32"), source).is_none());
    assert!(super::comparison_plan(contract.name).is_none());
    let reordered = source.replace("d, e", "e, d");
    assert!(!contract.matches(&typed, &syn::parse_str(&reordered).unwrap()));
    let operand = Operand {
        role: contract.role.into(),
        parameter: 0,
        declaration: pin.clone(),
        layout: "test".into(),
        registered_type: pin.clone(),
        read: contract.read,
        write: contract.write,
    };
    let (words, _, source) = contract.lower(&typed, &operand, &[], &"ab".repeat(32)).unwrap();
    assert_eq!(words[6], json!(["sign_extend_i32", 5]));
    assert_eq!(words[3], json!(["zero_extend_u32", 2]));
    syn::parse_str::<syn::ItemFn>(&source).unwrap();
    typed["parameters"][5]["type"] = json!("U32");
    assert!(contract.lower(&typed, &operand, &[], &"ab".repeat(32)).is_err());
}
