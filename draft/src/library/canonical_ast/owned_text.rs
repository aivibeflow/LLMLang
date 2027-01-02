//! Typed projections of ordinary UTF-8 ownership compositions.
use super::{
    decimal_text, ArgumentRole, BodyType, DirectCall, Expression, PackageCall, RecordCallSignature,
    ScalarType, AST_ENCODING_VERSION,
};
use crate::{invalid, FunctionSignature, Result};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Form {
    Copy,
    Append,
    PushChar,
}

impl Form {
    /// Read the provider from the position dictated by the signature.
    /// The checked projection verifies the complete surrounding transfer.
    pub fn provider_path(self, block: &syn::Block) -> Option<&syn::Path> {
        match self {
            Self::Copy => super::c_string::guarded_provider(block.stmts.get(2)?),
            Self::Append => super::c_string::guarded_provider(block.stmts.get(3)?),
            Self::PushChar => {
                let syn::Stmt::Expr(call, _) = block.stmts.get(2)? else { return None };
                super::c_string::provider_path(call)
            }
        }
    }

    pub fn of_signature(signature: &FunctionSignature) -> Option<Self> {
        Self::of_prototype(&crate::function_signature_text(&signature.typed).ok()?)
    }

    pub(crate) fn of_prototype(prototype: &str) -> Option<Self> {
        let parameters = prototype.strip_prefix('(')?;
        if parameters
            .strip_suffix(": Utf8) -> Text")
            .is_some_and(|name| syn::parse_str::<syn::Ident>(name).is_ok())
        {
            return Some(Self::Copy);
        }
        let (_, suffix) = parameters.split_once(": \"&mut Text\", ")?;
        for (ending, form) in [
            (": Utf8) -> Unit", Self::Append),
            (": Char) -> Unit", Self::PushChar),
        ] {
            if suffix
                .strip_suffix(ending)
                .is_some_and(|name| syn::parse_str::<syn::Ident>(name).is_ok())
            {
                return Some(form);
            }
        }
        None
    }

    pub fn of_body(ast: &Value) -> Option<Self> {
        match ast["body"]["kind"].as_str()? {
            "copy_utf8_owner" => Some(Self::Copy),
            "append_utf8_owner" => Some(Self::Append),
            "append_utf8_char" => Some(Self::PushChar),
            _ => None,
        }
    }

    pub(crate) fn provider_signature(self) -> RecordCallSignature {
        if self == Self::PushChar {
            return RecordCallSignature {
                parameters: vec![BodyType::MutText, BodyType::Utf8],
                result: BodyType::Unit,
            };
        }
        let [_, append] = decimal_text::provider_signatures();
        append
    }

    pub(crate) fn body(self, provider: DirectCall, trap: Option<PackageCall>) -> Result<Value> {
        provider.validate()?;
        let binding = |id| Expression::Binding { id };
        if self == Self::PushChar {
            if trap.is_some() {
                return Err(invalid("scalar append uses its exact text provider"));
            }
            let call = Expression::InterfaceCall {
                reference: provider,
                signature: self.provider_signature(),
                argument_roles: vec![ArgumentRole::Exclusive, ArgumentRole::Shared],
                arguments: vec![binding(0), binding(3)],
            };
            let buffer = Expression::ArrayLiteral {
                length: 4,
                elements: vec![
                    Expression::Integer {
                        ty: ScalarType::U8,
                        value: "0".into()
                    };
                    4
                ],
            };
            return Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
            "kind":"append_utf8_char","parameters":["&mut Text","Char"],"result":"Unit","statements":[
                {"kind":"let","id":2,"ty":"[U8; 4]","initializer":buffer},
                {"kind":"let","id":3,"ty":"Utf8","initializer":{"kind":"text_encode_scalar","value":binding(1),"buffer":binding(2),"role":"exclusive"}},
                {"kind":"discard","value":call}
            ]}}));
        }
        let trap = trap.ok_or_else(|| invalid("text owner conversion requires its exact trap"))?;
        super::vector_clone_body(trap.clone())?;
        let write = self == Self::Append;
        let (input, bytes, owner, success) = if write { (1, 2, 3, 4) } else { (0, 1, 2, 3) };
        let view = json!({"kind":"text_bytes","operand":binding(input),"role":"shared"});
        let length = Expression::SliceLen {
            operand: Box::new(binding(bytes)),
        };
        let initializer = if write {
            json!({"kind":"text_take_bytes","operand":binding(0),"role":"exclusive"})
        } else {
            serde_json::to_value(Expression::Values {
                capacity: Box::new(length.clone()),
            })?
        };
        let append = Expression::InterfaceCall {
            reference: provider,
            signature: self.provider_signature(),
            argument_roles: vec![ArgumentRole::Exclusive, ArgumentRole::Shared],
            arguments: vec![binding(owner), binding(bytes)],
        };
        let refused = json!({"kind":"package_call","reference":trap});
        let accepted = if write {
            json!({"kind":"assign","place":{"kind":"dereference","operand":binding(0)},"value":binding(success)})
        } else {
            json!({"kind":"return","value":binding(success)})
        };
        let mut statements = vec![
            json!({"kind":"let","id":bytes,"ty":"Sequence<U8>","initializer":view}),
            json!({"kind":"let","id":owner,"ty":"Allocation<U8>","initializer":initializer}),
        ];
        if write {
            statements.push(json!({"kind":"allocation_reserve","owner":binding(owner),"additional":length,"role":"exclusive"}));
        }
        statements.extend([
            json!({"kind":"if","condition":{"kind":"logical_not","operand":append},"then_branch":[refused],"else_branch":[]}),
            json!({"kind":"match","scrutinee":{"kind":"allocation_into_utf8","owner":owner,"role":"move",
                "result":"Result<Text, Allocation<U8>>"},"arms":[
                    {"pattern":{"kind":"ok","payload":{"kind":"binding","id":success}},"statements":[accepted]},
                    {"pattern":{"kind":"err","payload":{"kind":"wildcard"}},"statements":[refused]}
                ]}),
        ]);
        let (kind, parameters, result) = if write {
            ("append_utf8_owner", vec!["&mut Text", "Utf8"], "Unit")
        } else {
            ("copy_utf8_owner", vec!["Utf8"], "Text")
        };
        Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
            "kind":kind,"parameters":parameters,"result":result,"statements":statements
        }}))
    }

    pub(crate) fn rebuild(self, ast: &Value) -> Result<Value> {
        if self == Self::PushChar {
            return self.body(
                serde_json::from_value(ast["body"]["statements"][2]["value"]["reference"].clone())?,
                None,
            );
        }
        let index = if self == Self::Copy { 2 } else { 3 };
        let guard = &ast["body"]["statements"][index];
        self.body(
            serde_json::from_value(guard["condition"]["operand"]["reference"].clone())?,
            Some(serde_json::from_value(
                guard["then_branch"][0]["reference"].clone(),
            )?),
        )
    }

    pub fn abort_site(self, path: &str) -> bool {
        match self {
            Self::Copy => matches!(
                path,
                "/canonical_body/body/statements/2/then_branch/0"
                    | "/canonical_body/body/statements/3/arms/1/statements/0"
            ),
            Self::Append => matches!(
                path,
                "/canonical_body/body/statements/3/then_branch/0"
                    | "/canonical_body/body/statements/4/arms/1/statements/0"
            ),
            Self::PushChar => false,
        }
    }
}
