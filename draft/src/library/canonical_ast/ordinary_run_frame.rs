//! Typed projection of the closed, reserving Linux frame entry.

use super::{DirectCall, PackageCall, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, LitInt};

pub const KIND: &str = "ordinary_run_frame";
pub const OWNER: &str = "bootstrap_rust_compiller";
pub const SIGNATURE: &str = "() -> U8";
pub const FILE: &str = "123cf93420a8b078daad5c5c1ef8ee9e8b12ccc231260263a8dc777552d70909";
pub const READ_OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
pub const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
pub const CAPACITY: usize = 1285;
pub const IO: [&str; 4] = [
    "stdlib.io.stdin",
    "stdlib.io.read",
    "stdlib.io.stdout",
    "stdlib.io.write_all",
];
pub const STDLIB: &str = "036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28";
pub const STDLIB_INPUTS: &str = "f96fa2af4b7fdcbda29cafb36d94abf20dcf075e66a90c8c1f54807f8c03ad73";
pub const OPEN_STDLIB: &str = "8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918";
pub const OPEN_INPUTS: &str = "fd789f91b7e8f37ce589cd3778f971edbdef96ae3c48d2f1ab46bb10ab125889";

pub const DESCRIPTOR_INPUTS: &str = "4f059fa0b74ea4fc10211b95da9c1c2dd1026bfc79e1f9d1e96f7bb703224477";

pub const NUMERIC_STDLIB: &str = "5d7ae928a4221368b15f96b8042eef5c481bbb2bc42ae2d4cc6bf6b7fac8a9aa";
pub const NUMERIC_INPUTS: &str = "0dcd17f8c4f784753c1cd41fd2d8b5e97f344eaa06b48e47af4ee01b34fd0f4d";

pub const RESERVED_STDLIB: &str = "dabed8955d13840a7f6db0cbdd4929b6554ca43ad03da80134588afb1f946944";
pub const RESERVED_INPUTS: &str = "4e6d231b2840d0f03ead27ecb4a2dba02ce3d09f206d4c42caccedf221601772";

/// Earlier publications remain exact selections. A new stdlib
/// version must have its own reviewed import closure and local guard pins.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Catalog { Original, FileOpen, Numeric, Reserved, Descriptor }

impl Catalog {
    pub const ALL: [Self; 5] = [Self::Original, Self::FileOpen, Self::Numeric, Self::Reserved, Self::Descriptor];

    pub fn for_version(version: &str) -> Result<Self> {
        // Unannotated source remains the original publication for each version.
        Self::ALL.into_iter().find(|c| *c != Self::Descriptor && c.provider().0 == version)
            .ok_or_else(|| invalid("unknown ordinary frame stdlib version"))
    }

    pub fn for_inputs(version: &str, inputs: &str) -> Result<Self> {
        Self::ALL.into_iter().find(|c| c.provider() == (version, inputs))
            .ok_or_else(|| invalid("unknown ordinary frame provider inputs"))
    }

    pub fn header(self) -> String {
        let (version, inputs) = self.provider();
        format!("// stdlib {version} inputs {inputs}\n")
    }

    /// The provider receipt is a first-line directive. Check the whole
    /// preamble before syn drops trivia, including any second directive.
    /// Stop at the first token so body comments and literals stay data.
    pub fn source_receipt(source: &str) -> Result<Option<Self>> {
        let mut rest = source;
        let mut receipt = None;
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '\u{200e}' | '\u{200f}'));
            if let Some(line) = rest.strip_prefix("//") {
                if line.starts_with(" stdlib") {
                    if rest.len() != source.len() {
                        return Err(invalid("duplicate or misplaced stdlib input receipt"));
                    }
                    let catalog = Self::ALL.into_iter().find(|c| source.starts_with(&c.header()))
                        .ok_or_else(|| invalid("unknown stdlib input receipt"))?;
                    receipt = Some(catalog);
                }
                rest = line.split_once('\n').map_or("", |(_, tail)| tail);
            } else if let Some(block) = rest.strip_prefix("/*") {
                let mut depth = 1usize;
                let mut bytes = block.as_bytes();
                while depth != 0 {
                    match bytes {
                        [b'/', b'*', tail @ ..] => { depth += 1; bytes = tail; }
                        [b'*', b'/', tail @ ..] => { depth -= 1; bytes = tail; }
                        [_, tail @ ..] => bytes = tail,
                        [] => return Err(invalid("unterminated comment before frame body")),
                    }
                }
                rest = &block[block.len() - bytes.len()..];
            } else {
                return Ok(receipt);
            }
        }
    }

    pub fn descriptor_source(source: &str) -> bool {
        source.starts_with(&Self::Descriptor.header())
    }

    pub fn provider(self) -> (&'static str, &'static str) {
        match self {
            Self::Original => (STDLIB, STDLIB_INPUTS),
            Self::FileOpen => (OPEN_STDLIB, OPEN_INPUTS),
            Self::Descriptor => (OPEN_STDLIB, DESCRIPTOR_INPUTS),
            Self::Numeric => (NUMERIC_STDLIB, NUMERIC_INPUTS),
            Self::Reserved => (RESERVED_STDLIB, RESERVED_INPUTS),
        }
    }
}

pub const IO_IMPLEMENTATIONS: [&str; 4] = [
    "a1566fb6a00dd9ac6a6777aa7497bad439dc8a662ab8da3cd2a7019d7bf2584d",
    "90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e",
    "a881d7c90ac56acbd979847e274c85f0117c24af343a99e550ebe758b17ac4fd",
    "2c724c22bc2c1b0e48ad24d7bbf36fb94833b1d5138b0e61159c918540cf0e97",
];
// The exact two ordinary rows checked together in the reserved-frame receipt.
pub const DISPATCH: [(&str, &str, &str); 2] = [
    (
        "bootstrap_rust_compiller.validator",
        "f8e9fa7f454ffbca7f808e6c7bd0b8bf4cb100c6dfc70826ff12cea890a529db",
        "5534422dc4fc447b61e081b87a6bd5ca230683d5b72977663e695602c36a616a",
    ),
    (
        "bootstrap_rust_compiller.render_reserved",
        "add58765a187d7d21f8ca607085d1cf0bd8f3a9303798a4eac1a9f86c41772d0",
        "1b4ef29e82a580d1f096778decf430a9c8011187ef8543dcf5e7883bbd6e320a",
    ),
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame {
    pub catalog: Catalog,
    pub io: [PackageCall; 4],
}

impl Frame {
    pub fn direct_calls() -> [DirectCall; 2] {
        DISPATCH.map(|(_, _, pin)| DirectCall {
            impl_hash: pin.into(),
            required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
        })
    }

    pub fn canonical_body(&self) -> Result<Value> {
        for (call, name) in self.io.iter().zip(IO) {
            call.validate()?;
            if call.package_slot != "stdlib" || call.qualified_interface != name {
                return Err(invalid("invalid ordered ordinary frame I/O reference"));
            }
        }
        let (version, inputs) = self.catalog.provider();
        let [stdin, read, stdout, write] = &self.io;
        let [validator, renderer] = Self::direct_calls();
        let single = super::byte_renderer_source::reserved::MAX_ADDITIONAL;
        let package_call = |requirement: &PackageCall, implementation: &str| json!({"kind": "package_call", "reference": requirement, "implementation": implementation});
        Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": KIND, "parameters": [], "result": "U8",
            "file": {"struct_impl_hash": FILE},
            "stdlib": {"version_hash": version, "provider_inputs_hash": inputs},
            "receive": {
                "acquire": package_call(stdin, IO_IMPLEMENTATIONS[0]), "receiver": "exclusive",
                "read": package_call(read, IO_IMPLEMENTATIONS[1]),
                "buffer": {"element": "U8", "capacity": CAPACITY}, "cursor": "USize",
                "read_outcome": READ_OUTCOME, "error": IO_ERROR,
                "returns": {"acquire_error": 2, "full": 1, "read_error": 2},
                "eof": "shared_initialized_prefix", "interrupted": "retry",
            },
            "dispatch": {
                "validator": {"kind": "direct_call", "reference": validator},
                "renderer": {"kind": "direct_call", "reference": renderer},
                "pair_prefix": [76, 83, 67], "header": 5, "min_frame": 9,
                "wide_tag": [2, 87], "arity_index": 3, "fallback_arity": 255,
                "reserve_single": single, "reserve_pair": single * 2,
                "reservation_error": 2, "renderer_error": "forward",
                "result": "consume_allocation_into_bytes",
            },
            "send": {"acquire": package_call(stdout, IO_IMPLEMENTATIONS[2]),
                "write": package_call(write, IO_IMPLEMENTATIONS[3]), "receiver": "exclusive",
                "returns": {"empty": 1, "acquire_error": 2, "write_error": 2, "ok": 0}},
            "file_sinks": ["output", "input"]
        }}))
    }

    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let frame = Self {
            catalog: Catalog::for_inputs(
                body["stdlib"]["version_hash"].as_str().unwrap_or_default(),
                body["stdlib"]["provider_inputs_hash"].as_str().unwrap_or_default(),
            )?,
            io: [
                serde_json::from_value(body["receive"]["acquire"]["reference"].clone())?,
                serde_json::from_value(body["receive"]["read"]["reference"].clone())?,
                serde_json::from_value(body["send"]["acquire"]["reference"].clone())?,
                serde_json::from_value(body["send"]["write"]["reference"].clone())?,
            ],
        };
        if frame.canonical_body()? != *ast {
            return Err(invalid("noncanonical typed ordinary frame"));
        }
        Ok(frame)
    }
}

/// Check every statement, including both lexical File declarations and all
/// early returns, before reconstructing the body from named text.
pub(crate) fn project(source: &str, frame: &Frame) -> Result<(String, Value)> {
    let outcome = format_ident!("Constant_{READ_OUTCOME}");
    let error = format_ident!("Constant_{IO_ERROR}");
    let capacity = LitInt::new(&CAPACITY.to_string(), proc_macro2::Span::call_site());
    let amount = super::byte_renderer_source::reserved::MAX_ADDITIONAL;
    let size = |n: u64| LitInt::new(&n.to_string(), proc_macro2::Span::call_site());
    let [single, paired] = [size(amount), size(amount * 2)];
    let expected: Block = parse_quote!({
        let mut input = match stdlib::io::stdin() { Ok(file) => file, Err(_) => return 2, };
        let mut buffer = [0_u8; #capacity];
        let limit: USize = #capacity;
        let mut used: USize = 0;
        loop {
            match stdlib::io::read(&mut input, &mut buffer[used..limit]) {
                Ok(#outcome::Bytes(count)) => { used += count as USize; if used == limit { return 1; } }
                Ok(#outcome::Eof) => break,
                Err(#error::Interrupted) => continue,
                _ => return 2,
            }
        }
        let bytes = &buffer[..used];
        let no_callee = 255_u8;
        let output = if used >= 3 && bytes[0] == b'L' && bytes[1] == b'S' && bytes[2] == b'C' {
            if used < 5 { return 1; }
            let split = 5 + (bytes[3] as USize) * 256 + (bytes[4] as USize);
            if split < 14 || split > used || used - split < 9 { return 1; }
            let helper_body = &bytes[5..split];
            let caller_body = &bytes[split..];
            if helper_body[2] != b'W' || caller_body[2] != b'W' { return 1; }
            let callee_arity = helper_body[3];
            if !bootstrap_rust_compiller::validator(helper_body, no_callee)
                || !bootstrap_rust_compiller::validator(caller_body, callee_arity) { return 1; }
            let reservation: Option<Allocation<U8>> = allocation::try_values(#paired);
            let destination = match reservation { Some(owner) => owner, None => return 2 };
            let destination = match bootstrap_rust_compiller::render_reserved(helper_body, true, no_callee, destination) {
                Ok(owner) => owner, Err(error) => return error,
            };
            let destination = match bootstrap_rust_compiller::render_reserved(caller_body, false, callee_arity, destination) {
                Ok(owner) => owner, Err(error) => return error,
            };
            allocation::into_values(destination)
        } else {
            if !bootstrap_rust_compiller::validator(bytes, no_callee) { return 1; }
            let reservation: Option<Allocation<U8>> = allocation::try_values(#single);
            let destination = match reservation { Some(owner) => owner, None => return 2 };
            let destination = match bootstrap_rust_compiller::render_reserved(bytes, false, no_callee, destination) {
                Ok(owner) => owner, Err(error) => return error,
            };
            allocation::into_values(destination)
        };
        if slice::len(&output[..]) == 0 { return 1; }
        let mut stdout = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 2, };
        match stdlib::io::write_all(&mut stdout, &output[..]) { Ok(()) => 0, Err(_) => 2, }
    });
    let authored: Block = syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
    let named = authored.to_token_stream().to_string();
    if named != expected.to_token_stream().to_string() {
        return Err(invalid(
            "ordinary frame source differs from the exact checked receive, dispatch and send",
        ));
    }
    Ok((named, frame.canonical_body()?))
}
