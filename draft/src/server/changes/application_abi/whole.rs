//! Closed scoped operands for the two 0006 tails. Private until the caller
//! establishes provenance, protected ownership and process-wide exclusion.
use super::{obligations, Package, Result, SyscallTail, IMPL};
use crate::{hash, native, native_record, record_call, structural_result, validation};
use quote::quote;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Address {
    PipeSlots,
    PollFd,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Operand {
    role: Address,
    parameter: u8,
    declaration: String,
    layout: String,
    registered_type: String,
    read: Option<[u8; 2]>,
    write: [u8; 2],
}

impl Address {
    fn pin(self) -> &'static str {
        match self {
            Self::PipeSlots => "91cd400984dcfa645adc4ab9408d59f10c3993d8c5a8af7c2bd820da2e860020",
            Self::PollFd => "baafbdea8626a62f4948e76f786fad0d9f16c1516eee2c470ce2c10452b922dc",
        }
    }

    pub(super) fn parse(id: &str, signature: &str, source: &str) -> Option<Self> {
        let tail = syn::parse_str::<SyscallTail>(source).ok()?;
        let (role, rest, args): (_, _, &[&str]) = match (id, tail.number) {
            ("pipe2", 293) => (Self::PipeSlots, "flags: I32", &["place", "flags"]),
            ("poll", 7) => (
                Self::PollFd,
                "count: U32, timeout: I32",
                &["place", "count", "timeout"],
            ),
            _ => return None,
        };
        let slot = json!({"borrow":"exclusive","type":{"struct_impl_hash":role.pin()}});
        (signature == format!("(place: {slot}, {rest}) -> I64")
            && tail.main == "builtin::syscall"
            && tail.fallback.is_none()
            && tail
                .args
                .iter()
                .map(ToString::to_string)
                .eq(args.iter().copied()))
        .then_some(role)
    }

    fn checked(self, package: &Package) -> Result<Operand> {
        let pin = self.pin();
        let (declaration, layout, ty) =
            structural_result::record_layout(package, pin, "syscall", true)?;
        let (name, offsets, read, write): (_, &[u64], _, _) = match self {
            Self::PipeSlots => ("syscalls.PipeSlots", &[0, 4], None, [0, 8]),
            Self::PollFd => ("syscalls.PollFd", &[0, 4, 6], Some([0, 8]), [6, 8]),
        };
        let g = layout.geometry();
        if declaration.name != name
            || record_call::exact_type(package, pin)? != ty
            || package.tables["structure_bindings"]
                .values()
                .any(|b| b["structure_name"] == name)
            || (g.size, g.alignment, g.array_stride) != (8, 4, 8)
            || g.field_offsets != offsets
            || !g.internal_padding.is_empty()
            || g.trailing_padding != 0
        {
            return Err(validation("invalid exclusive syscall record"));
        }
        Ok(Operand {
            role: self,
            parameter: 0,
            declaration: pin.into(),
            layout: layout.layout_hash().into(),
            registered_type: ty,
            read,
            write,
        })
    }

    pub(super) fn validate_storage(self, package: &Package) -> Result<()> {
        self.checked(package).map(|_| ())
    }

    pub(super) fn review(
        self,
        package: &Package,
        signature: &str,
        edge: &obligations::ResolvedCall,
    ) -> Result<Value> {
        let typed = llmlang_spg::parse_function_signature(&package.manifest, signature)
            .map_err(validation)?;
        let operand = self.checked(package)?;
        let (words, guards) = match self {
            Self::PipeSlots => (
                json!([293, operand, ["sign_extend_i32", 1], 0, 0, 0, 0]),
                json!({"flags":524288}),
            ),
            Self::PollFd => (
                json!([
                    7,
                    operand,
                    ["zero_extend_u32", 1],
                    ["sign_extend_i32", 2],
                    0,
                    0,
                    0
                ]),
                json!({"count":1,"timeouts_ms":[10,1000],"events":1,"revents":0,"requires_live_reader":true}),
            ),
        };
        let query = json!({"signature":typed.typed,"primitive":edge,"target":["x86_64","linux"],
            "registers":["rax","rdi","rsi","rdx","r10","r8","r9"],"words":words,"requires":guards,
            "loan":"exclusive_initialized_whole_until_final_return","result":"unchanged_rax_i64",
            "memory":"ADR-052/pipe2-poll","dispatch":"ADR-059/0006","errno_output":"discard"});
        let replay = serde_json::from_value(query["words"][1].clone()).map_err(validation)?;
        let source = self.lower(package, replay)?;
        Ok(
            json!({"scoped_record_abi":{"query_hash":hash(&("llmlang-scoped-record-abi/v1",&query))?,
            "query":query,"private_source":source,"wrapper_admitted":false,"native_checked":false,
            "caller_loan_checked":false,"owners_issued":0,"process_restart_exclusion_checked":false}}),
        )
    }

    fn lower(self, package: &Package, operand: Operand) -> Result<String> {
        if operand != self.checked(package)? {
            return Err(validation("changed scoped record operand"));
        }
        let record = native_record::symbol(&operand.registered_type);
        let raw = native::source_symbol(IMPL);
        // No source-level conversion or retained word. Keep the exclusive
        // reference alive across the selected synchronous primitive invocation.
        let function = match self {
            Self::PipeSlots => quote! {
                unsafe fn pipe2(place: &mut #record, flags: i32) -> i64 {
                    assert_eq!(flags, 524288);
                    unsafe { #raw(293, core::ptr::from_mut(place) as usize,
                        flags as isize as usize, 0, 0, 0, 0) }
                }
            },
            Self::PollFd => quote! {
                unsafe fn poll(place: &mut #record, count: u32, timeout: i32) -> i64 {
                    assert!(count == 1 && matches!(timeout, 10 | 1000));
                    assert!(place.events == 1 && place.revents == 0);
                    unsafe { #raw(7, core::ptr::from_mut(place) as usize,
                        count as usize, timeout as isize as usize, 0, 0, 0) }
                }
            },
        };
        Ok(function.to_string())
    }
}
