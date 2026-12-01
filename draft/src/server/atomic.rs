//! Exact source wrappers and native lowering for the Linux x86-64 atomic profile.

use super::{changes, native, validation, Package, Result, Value};
use llmlang_spg::{AtomicLane, AtomicType};
use quote::format_ident;
use serde_json::json;
use syn::{parse_quote, punctuated::Punctuated, Expr, Token, Type};

pub(super) const PREFIX: &str = "builtin__atomic_";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Order {
    Relaxed,
    Acquire,
    Release,
    AcqRel,
    SeqCst,
}

impl Order {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "Relaxed" => Self::Relaxed,
            "Acquire" => Self::Acquire,
            "Release" => Self::Release,
            "AcqRel" => Self::AcqRel,
            "SeqCst" => Self::SeqCst,
            _ => return None,
        })
    }

    fn failure_allowed(self, failure: Self) -> bool {
        matches!(failure, Self::Relaxed)
            || failure == Self::Acquire
                && matches!(self, Self::Acquire | Self::AcqRel | Self::SeqCst)
            || self == Self::SeqCst && failure == Self::SeqCst
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    New,
    Load,
    Store,
    Exchange,
    FetchAdd,
    FetchSub,
    FetchAnd,
    FetchOr,
    FetchXor,
    FetchNand,
    FetchMin,
    FetchMax,
    CompareExchange,
    CompareExchangeWeak,
    Fence,
}

#[derive(Clone, Debug)]
pub(super) struct Primitive {
    pub name: String,
    kind: Kind,
    lane: Option<AtomicLane>,
}

impl Primitive {
    fn named(name: &str) -> Option<Self> {
        use Kind::*;
        if name == "atomic_fence" {
            return Some(Self {
                name: name.into(),
                kind: Fence,
                lane: None,
            });
        }
        let (operation, lane) = name.strip_prefix("atomic_")?.rsplit_once('_')?;
        let lane = match lane {
            "bool" => llmlang_spg::atomic_lane("Bool")?,
            lane => llmlang_spg::atomic_lane(&lane.to_ascii_uppercase())?,
        };
        let kind = match operation {
            "new" => New,
            "load" => Load,
            "store" => Store,
            "exchange" => Exchange,
            "fetch_add" if lane.language != "Bool" => FetchAdd,
            "fetch_sub" if lane.language != "Bool" => FetchSub,
            "fetch_and" => FetchAnd,
            "fetch_or" => FetchOr,
            "fetch_xor" => FetchXor,
            "fetch_nand" => FetchNand,
            "fetch_min" if lane.language != "Bool" => FetchMin,
            "fetch_max" if lane.language != "Bool" => FetchMax,
            "compare_exchange" => CompareExchange,
            "compare_exchange_weak" => CompareExchangeWeak,
            _ => return None,
        };
        if name.rsplit_once('_')?.1 != lane.rust {
            return None;
        }
        Some(Self {
            name: name.into(),
            kind,
            lane: Some(lane),
        })
    }

    fn signature(&self) -> (&'static [&'static str], String) {
        use Kind::*;
        if self.kind == Fence {
            return (&["order"], "(order: AtomicOrder) -> Unit".into());
        }
        let lane = self.lane.expect("typed atomic").language;
        match self.kind {
            New => (&["value"], format!("(value: {lane}) -> Atomic<{lane}>")),
            Load => (&["cell", "order"], format!("(cell: AtomicRef<{lane}>, order: AtomicOrder) -> {lane}")),
            CompareExchange | CompareExchangeWeak => (&["cell", "expected", "desired", "success", "failure"], format!(
                "(cell: AtomicRef<{lane}>, expected: {lane}, desired: {lane}, success: AtomicOrder, failure: AtomicOrder) -> AtomicCompare<{lane}>"
            )),
            _ => {
                let result = if self.kind == Store { "Unit" } else { lane };
                (&["cell", "value", "order"], format!("(cell: AtomicRef<{lane}>, value: {lane}, order: AtomicOrder) -> {result}"))
            }
        }
    }

    fn validate(&self, package: &Package, row: &Value) -> Result<()> {
        let (parameters, expected) = self.signature();
        let body = format!("{{ builtin__{}({}) }}", self.name, parameters.join(", "));
        let signature = package.function_signature(row).map_err(validation)?.typed;
        let expected = llmlang_spg::parse_function_signature(&package.manifest, &expected)
            .map_err(validation)?;
        let contract = changes::contract_identity(
            &package.manifest,
            "function",
            &Value::Null,
            std::iter::empty(),
        )?;
        let identity = changes::function_identity(
            &expected.typed,
            &json!(body),
            &contract,
            native::LINUX_X86_64,
        )?;
        if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
            || signature != expected.typed
            || row["canonical_body"] != body
            || row["provided_contract_hash"] != contract
            || row["impl_hash"] != identity
        {
            return Err(validation(format!(
                "atomic wrapper {} requires its exact registered Linux x86-64 declaration",
                self.name
            )));
        }
        Ok(())
    }

    pub fn check_arguments(&self, arguments: &[Option<String>]) -> Result<()> {
        use Kind::*;
        if arguments.len() != self.signature().0.len() {
            return Err(validation(format!(
                "{}: wrong atomic argument count",
                self.name
            )));
        }
        let order = |index: usize| {
            arguments[index]
                .as_deref()
                .and_then(Order::named)
                .ok_or_else(|| {
                    validation(format!(
                        "{}: expected a literal atomic memory order",
                        self.name
                    ))
                })
        };
        let allowed = match self.kind {
            New => true,
            Load => matches!(order(1)?, Order::Relaxed | Order::Acquire | Order::SeqCst),
            Store => matches!(order(2)?, Order::Relaxed | Order::Release | Order::SeqCst),
            Fence => order(0)? != Order::Relaxed,
            CompareExchange | CompareExchangeWeak => order(3)?.failure_allowed(order(4)?),
            _ => {
                order(2)?;
                true
            }
        };
        if !allowed {
            return Err(validation(format!(
                "{}: invalid atomic memory order or comparison order pair",
                self.name
            )));
        }
        Ok(())
    }

    pub fn lower(&self, arguments: &Punctuated<Expr, Token![,]>) -> Result<Expr> {
        use Kind::*;
        let names = argument_names(arguments);
        self.check_arguments(&names)?;
        let mut args: Vec<Expr> = arguments.iter().cloned().collect();
        let indices: &[usize] = match self.kind {
            New => &[],
            Load => &[1],
            Fence => &[0],
            CompareExchange | CompareExchangeWeak => &[3, 4],
            _ => &[2],
        };
        for &index in indices {
            let order = format_ident!("{}", names[index].as_deref().expect("checked atomic order"));
            args[index] = parse_quote!(core::sync::atomic::Ordering::#order);
        }
        if self.kind == Fence {
            return Ok(parse_quote!(core::sync::atomic::fence(#(#args),*)));
        }
        let ty = format_ident!("{}", self.lane.expect("typed atomic").backend);
        let method = match self.kind {
            New => "new",
            Exchange => "swap",
            _ => {
                self.name
                    .strip_prefix("atomic_")
                    .unwrap()
                    .rsplit_once('_')
                    .unwrap()
                    .0
            }
        };
        let method = format_ident!("{method}");
        let mut call = parse_quote!(core::sync::atomic::#ty::#method(#(#args),*));
        if matches!(self.kind, CompareExchange | CompareExchangeWeak) {
            call = parse_quote!(llmlang_atomic_comparison(#call));
        }
        Ok(call)
    }

    pub fn evidence(&self) -> Value {
        use Kind::*;
        let (semantics, orders, width) = match self.kind {
            New => ("initialize", vec![], self.lane.map(|lane| lane.bits)),
            Load => (
                "load",
                vec!["relaxed", "acquire", "seq_cst"],
                self.lane.map(|lane| lane.bits),
            ),
            Store => (
                "store",
                vec!["relaxed", "release", "seq_cst"],
                self.lane.map(|lane| lane.bits),
            ),
            Fence => (
                "fence",
                vec!["acquire", "release", "acq_rel", "seq_cst"],
                None,
            ),
            CompareExchange => (
                "compare_exchange",
                rmw_orders(),
                self.lane.map(|lane| lane.bits),
            ),
            CompareExchangeWeak => (
                "compare_exchange_permits_spurious_failure",
                rmw_orders(),
                self.lane.map(|lane| lane.bits),
            ),
            _ => (
                self.name
                    .strip_prefix("atomic_")
                    .unwrap()
                    .rsplit_once('_')
                    .unwrap()
                    .0,
                rmw_orders(),
                self.lane.map(|lane| lane.bits),
            ),
        };
        json!({
            "profile": "llmlang.adr-052.bounded.v1",
            "operation": semantics,
            "operand_type": self.lane.map(|lane| lane.language),
            "width_bits": width,
            "orders": orders,
            "result": match self.kind {
                New => "owned_cell",
                Store | Fence => "unit",
                CompareExchange | CompareExchangeWeak => "observed_value_and_success",
                _ => "observed_value",
            },
            "modification": match self.kind {
                New => "initialize",
                Load | Fence => "none",
                CompareExchange | CompareExchangeWeak => "on_success",
                _ => "always",
            },
            "failure_orders": matches!(self.kind, CompareExchange | CompareExchangeWeak).then(|| json!({
                "returns": ["observed", "success"], "failed_comparison_writes": false,
                "relaxed": rmw_orders(), "acquire": ["acquire", "acq_rel", "seq_cst"], "seq_cst": ["seq_cst"]
            })),
            "arithmetic_wraps": matches!(self.kind, FetchAdd | FetchSub),
            "storage": "naturally aligned native cell constructed by LLMLang",
        })
    }
}

fn rmw_orders() -> Vec<&'static str> {
    vec!["relaxed", "acquire", "release", "acq_rel", "seq_cst"]
}

pub(super) fn argument_names(arguments: &Punctuated<Expr, Token![,]>) -> Vec<Option<String>> {
    arguments
        .iter()
        .map(|argument| {
            let Expr::Path(path) = argument else {
                return None;
            };
            if path.qself.is_none() && path.attrs.is_empty() {
                path.path.get_ident().map(ToString::to_string)
            } else {
                None
            }
        })
        .collect()
}

pub(super) fn primitive(
    package: &Package,
    row: &Value,
    target: native::Target<'_>,
) -> Result<Option<Primitive>> {
    let source = row["canonical_body"].as_str().unwrap_or_default();
    if !source.contains(PREFIX) {
        return Ok(None);
    }
    let names = native::primitive_references(source)?;
    let Some(name) = names.iter().find(|name| name.starts_with(PREFIX)) else {
        return Ok(None);
    };
    let operation = Primitive::named(name.strip_prefix("builtin__").expect("atomic prefix"))
        .ok_or_else(|| validation(format!("unsupported native atomic primitive {name}")))?;
    operation.validate(package, row)?;
    if target != native::LINUX_X86_64 {
        return Err(validation("native atomics require Linux x86-64"));
    }
    Ok(Some(operation))
}

pub(super) fn rust_type(version: &str, spelling: &str, parameter: bool) -> Result<Option<Type>> {
    let Some((kind, lane)) = llmlang_spg::atomic_type(version, spelling) else {
        return Ok(None);
    };
    let backend = format_ident!("{}", lane.backend);
    let scalar = format_ident!("{}", lane.rust);
    Ok(Some(match (kind, parameter) {
        (AtomicType::Cell, _) => parse_quote!(core::sync::atomic::#backend),
        (AtomicType::Borrow, true) => parse_quote!(&core::sync::atomic::#backend),
        (AtomicType::Borrow, false) => {
            return Err(validation(
                "an AtomicRef is only supported as a parameter type",
            ))
        }
        (AtomicType::Comparison, _) => parse_quote!(LlmlangAtomicComparison<#scalar>),
    }))
}
