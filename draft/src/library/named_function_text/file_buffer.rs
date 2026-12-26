//! Match scoped ownership, short-read retry and all exits before projection.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        file_buffer as io, file_open_active as open, ordinary_run_frame as frame, PackageCall,
    },
    invalid, Result,
};
use quote::format_ident;
use serde_json::Value;
use syn::{parse_quote, Block, Pat, Stmt};

fn local(body: &Block, i: usize) -> Result<syn::Ident> {
    if let Some(Stmt::Local(l)) = body.stmts.get(i) {
        let p = match &l.pat {
            Pat::Type(p) => &*p.pat,
            p => p,
        };
        if let Pat::Ident(p) = p {
            return Ok(p.ident.clone());
        }
    }
    Err(invalid("missing File buffer local"))
}

fn expected(block: &Block, signature: &str) -> Result<Block> {
    let mut names = std::collections::BTreeSet::from(["path".to_string(), "bytes".to_string()]);
    let mut capture = |i| {
        let id = local(block, i)?;
        if !names.insert(id.to_string()) {
            return Err(invalid("aliased File buffer binding"));
        }
        Ok(id)
    };
    if signature == io::WRITE {
        let output = capture(0)?;
        return Ok(parse_quote!({
            let mut #output = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 2, };
            match stdlib::io::write_all(&mut #output, bytes) { Ok(()) => 0, Err(_) => 2, }
        }));
    }
    let options = capture(0)?;
    let input = capture(1)?;
    let used = capture(2)?;
    if used == "count" {
        return Err(invalid("shadowed read cursor"));
    }
    let rec = format_ident!("Record_{}", open::OPTIONS);
    let [access, creation, outcome, error] = [
        open::ACCESS,
        open::CREATION,
        frame::READ_OUTCOME,
        frame::IO_ERROR,
    ]
    .map(|pin| format_ident!("Constant_{}", pin));
    Ok(parse_quote!({
        let #options=#rec{access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false,};
        let mut #input=match stdlib::io::open(path,#options){Ok(file)=>file, Err(_)=>return 0,};
        let mut #used:USize=0;
        loop {
            match stdlib::io::read(&mut #input,&mut bytes[#used..]){
                Ok(#outcome::Bytes(count))=>{#used+=count as USize; if #used==slice::len(bytes){return 1;}}
                Ok(#outcome::Eof)=>return #used+2,
                Err(#error::Interrupted)=>continue,
                _=>return 0,
            }
        }
    }))
}

impl NamedFunctionText {
    pub fn from_file_buffer(
        source: &str,
        signature: &str,
        calls: Vec<PackageCall>,
    ) -> Result<(Self, Value)> {
        let catalog = if frame::Catalog::descriptor_source(source) {
            frame::Catalog::Descriptor
        } else {
            if source.trim_start().starts_with("// stdlib") {
                return Err(invalid("unknown File buffer receipt"));
            }
            frame::Catalog::FileOpen
        };
        let ast = io::project_selected(signature, &calls, catalog)?;
        let block = compound::parse(source)?;
        let text = compound::render(&block)?;
        if text != compound::render(&expected(&block, signature)?)? {
            return Err(invalid("changed scoped File transfer, cursor or exit"));
        }
        Ok((
            Self {
                version: TEXT_VERSION,
                text: if catalog == frame::Catalog::Descriptor { catalog.header() + &text } else { text },
                scalar_signature: Some(signature.to_owned()),
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: calls,
                scalar_references: vec![],
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            ast,
        ))
    }
    pub(super) fn file_buffer_body(&self, contract: &str) -> Result<Option<Value>> {
        let Some(sig) = self
            .scalar_signature
            .as_deref()
            .filter(|s| io::interfaces(s).is_some())
        else {
            return Ok(None);
        };
        if self.package_references.len() != 2 {
            return Ok(None);
        }
        let (named, ast) =
            Self::from_file_buffer(&self.text, sig, self.package_references.clone())?;
        if named != *self || contract != open::EMPTY {
            return Err(invalid("inconsistent File buffer metadata"));
        }
        Ok(Some(ast))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_buffer_retains_names_and_rejects_changed_binding_or_release() {
        let source = "{ let mut sink = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 2, }; match stdlib::io::write_all(&mut sink, bytes) { Ok(()) => 0, Err(_) => 2, } }";
        let calls = io::interfaces(io::WRITE)
            .unwrap()
            .into_iter()
            .zip([
                "2d2d20145503bf32f9de402c99a0e1d887fb3662acd1d03f5aade188ed593046",
                "74e1970aaa67a7dca7c6c971f4b819be5006daa32be49c329395f199ee13c374",
            ])
            .map(|(name, signature)| PackageCall {
                package_slot: "stdlib".into(),
                qualified_interface: name.into(),
                required_contract_hash: open::EMPTY.into(),
                required_interface_hash: crate::semantic_identity::interface_hash(
                    name,
                    open::EMPTY,
                    signature,
                )
                .unwrap(),
                function_signature_hash: signature.into(),
            })
            .collect::<Vec<_>>();
        let parse =
            |text: &str| NamedFunctionText::from_file_buffer(text, io::WRITE, calls.clone());
        let (named, mut ast) = parse(source).unwrap();
        let (renamed, same) = parse(&source.replace("sink", "output")).unwrap();
        assert!(renamed.text.contains("output") && named.text.contains("sink"));
        assert_eq!(ast, same);
        assert_eq!(parse(&named.text).unwrap().0, named);
        assert!(parse(&source.replace("sink", "bytes")).is_err());
        assert!(named.file_buffer_body(&"0".repeat(64)).is_err());
        assert_eq!(io::decode(&ast).unwrap().1.as_slice(), calls);
        let (updated, mut selected) = parse(&(frame::Catalog::Descriptor.header() + source)).unwrap();
        assert_eq!(updated.file_buffer_body(open::EMPTY).unwrap(), Some(selected.clone()));
        assert_eq!(selected["body"]["provider_inputs"], frame::DESCRIPTOR_INPUTS);
        assert_eq!(io::decode(&selected).unwrap().1.as_slice(), calls);
        selected["body"]["provider_inputs"] = Value::String(frame::OPEN_INPUTS.into());
        assert_eq!(ast, selected);
        let invalid = updated.text.replace(frame::DESCRIPTOR_INPUTS, &"0".repeat(64));
        assert!(parse(&invalid).is_err());
        selected["body"]["provider_inputs"] = Value::String("0".repeat(64));
        assert!(io::decode(&selected).is_err());
        ast["body"]["release"] = Value::Null;
        assert!(io::decode(&ast).is_err());
        let mut swapped = calls;
        swapped.reverse();
        assert!(io::project(io::WRITE, &swapped).is_err());
    }
}
