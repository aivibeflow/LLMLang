//! Check and lower the bootstrap frame scan with an observed stride outcome.
use super::{
    changes, native, obligations::ResolvedCall, unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{DirectCall, portable_frame_signed_read, portable_frame_stride},
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
};
use serde_json::Value;

pub(super) fn calls(
    package: &Package,
    provided: &str,
    references: &[DirectCall; 2],
    scope: (&str, &str),
) -> Result<[ResolvedCall; 2]> {
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if provided != empty {
        return Err(validation(
            "frame layout requires the exact empty provided contract",
        ));
    }
    let source = llmlang_spg::source_member(scope.0, scope.1);
    let pins = if source {
        llmlang_spg::canonical_ast::source_layout_pins(scope.1).map_err(validation)?
    } else {
        [portable_frame_stride(), portable_frame_signed_read()]
    };
    let resolve = |reference: &DirectCall, model: &str| {
        let expected = reference.impl_hash.as_str();
        if expected != model || reference.required_contract_hash != empty {
            return Err(validation(
                "frame layout requires its exact stride and signed read pins and contracts",
            ));
        }
        let row = package.tables["functions"]
            .get(expected)
            .ok_or_else(|| validation("missing exact frame layout provider"))?;
        let function = SemanticFunction::from_row(expected, row).map_err(validation)?;
        if source {
            let mut selected = package.tables["bindings"].values().filter(|binding| {
                binding["impl_hash"] == expected
                    && llmlang_spg::target_scope(binding).is_ok_and(|target| target == scope)
            });
            let exact = selected
                .next()
                .and_then(|binding| binding["interface_hash"].as_str())
                .and_then(|hash| package.tables["interfaces"].get(hash))
                .is_some_and(|interface| {
                    interface["function_signature_hash"] == row["function_signature_hash"]
                        && interface["public_contract_hash"] == provided
                });
            if llmlang_spg::target_scope(row).map_err(validation)? != scope
                || !exact
                || selected.next().is_some()
                || super::frame_helpers::proof_job(package, expected, row)?.is_none()
            {
                return Err(validation(
                    "layout needs one exact local source leaf binding",
                ));
            }
        } else {
            native::check_direct_target(row)?;
        }
        let signature = package.function_signature(row).map_err(validation)?;
        if !unified_source::is_unified_row(package, row)
            || function.provided_contract_hash != empty
            || function.named_text.is_none()
            || signature.typed.get("safety").is_some()
            || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        {
            return Err(validation(
                "frame layout provider must retain its ordinary checked convention",
            ));
        }
        changes::check_exact_function_contract(package, &empty)?;
        Ok(ResolvedCall {
            callee_impl_hash: expected.into(),
            required_contract_hash: empty.clone(),
            binding: None,
        })
    };
    Ok([
        resolve(&references[0], pins[0])?,
        resolve(&references[1], pins[1])?,
    ])
}

pub(super) fn checked_row(package: &Package, row: &Value) -> Result<Option<[ResolvedCall; 2]>> {
    if row["named_text"].is_null() {
        return Ok(None);
    }
    let text: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    let Some((body, references)) = text.frame_layout_body().map_err(validation)? else {
        return Ok(None);
    };
    let implementation = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing frame layout identity"))?;
    SemanticFunction::from_row(implementation, row).map_err(validation)?;
    package.function_signature(row).map_err(validation)?;
    if body != unified_source::decode_row(package, row)? {
        return Err(validation("frame layout text changes its canonical body"));
    }
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing frame layout contract"))?;
    calls(
        package,
        provided,
        &references,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )
    .map(Some)
}

pub(super) fn lower(signature: &Value, calls: &[ResolvedCall; 2]) -> Result<syn::Block> {
    let parameter = |position: usize| {
        syn::parse_str::<syn::Ident>(
            signature["parameters"][position]["name"]
                .as_str()
                .ok_or_else(|| validation("missing frame layout parameter"))?,
        )
        .map_err(validation)
    };
    let (input, count) = (parameter(0)?, parameter(1)?);
    let stride = native::source_symbol(&calls[0].callee_impl_hash);
    let read = native::source_symbol(&calls[1].callee_impl_hash);
    // The stride's checked return is observed exactly once. A failed stride
    // is a normal layout rejection, unlike errors propagated by the reader.
    // The iteration guard and unit step bound index to 255 on the next call.
    // The offset guard bounds last/end before checked arithmetic. No reader
    // call borrows beyond the original immutable slice.
    Ok(syn::parse_quote!({
        let (__input, __count) = (#input, #count);
        if __count < 1_i32 || __count > 256_i32 { return Ok(0_i32); }
        let mut __index = 0_i32;
        let mut __end = 4_i32;
        while __index < __count {
            let __offset = match #stride(__index) {
                Ok(__value) => __value,
                Err(_) => return Ok(0_i32),
            };
            if __offset < 0_i32 || __offset > 1279_i32 { return Ok(0_i32); }
            let __last = __offset.checked_add(4_i32).ok_or(LlmlangError::ArithmeticOverflow)?;
            if #read(__input, __last)? < 0_i32 { return Ok(0_i32); }
            __end = __last.checked_add(1_i32).ok_or(LlmlangError::ArithmeticOverflow)?;
            __index = __index.checked_add(1_i32).ok_or(LlmlangError::ArithmeticOverflow)?;
        }
        if #read(__input, __end)? >= 0_i32 { return Ok(0_i32); }
        Ok(1_i32)
    }))
}

pub(super) const PROOF_KIND: &str = "checked_frame_layout";

pub(super) fn proof_job(package: &Package, row: &Value) -> Result<Option<Value>> {
    let Some(providers) = checked_row(package, row)? else {
        return Ok(None);
    };
    // The SMT query models the two calls by their return relations. Replay
    // the actual selected bodies even when the validator is absent and even
    // on a solver cache hit. These facts are local to this source proof.
    use llmlang_spg::canonical_ast::frame_validator::{
        layout_facts::checked_layout, reader_facts::checked_reader, scalar_facts::checked_stride,
    };
    let leaf = |call: &ResolvedCall| {
        let row = &package.tables["functions"][&call.callee_impl_hash];
        unified_source::decode_row(package, row).map(|body| body.body)
    };
    let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
    let source = llmlang_spg::source_member(arch, os);
    let body = unified_source::decode_row(package, row)?.body;
    let layout = if source {
        llmlang_spg::canonical_ast::frame_validator::layout_facts::checked_source_layout(&body, os)
    } else {
        checked_layout(&body)
    }
    .map_err(validation)?;
    let stride = checked_stride(&leaf(&providers[0])?).map_err(validation)?;
    let reader = checked_reader(&leaf(&providers[1])?).map_err(validation)?;
    layout
        .check_leaf_ranges(&stride, &reader)
        .map_err(validation)?;
    let conditions = r#"
        (declare-const count Int)
        (declare-const length Int)
        (declare-const index Int)
        (declare-const end Int)
        (define-fun valid-count () Bool (and (<= 1 count) (<= count 256)))
        (define-fun offset () Int (+ 4 (* index 5)))
        (define-fun last () Int (+ offset 4))
        (define-fun in-range ((at Int)) Bool (and (<= 0 at) (< at length)))
        (define-fun invariant ((i Int) (e Int)) Bool
          (and (<= 0 i count) (= e (+ 4 (* i 5))) (=> (> i 0) (<= e length))))
        (define-fun accepts () Bool (and valid-count (= length (+ 4 (* count 5)))))
        (assert (<= 0 length))
        (assert (not (and
          (=> (or (< count 1) (> count 256)) (not accepts))
          (=> valid-count (invariant 0 4))
          (=> (and valid-count (invariant index end) (< index count))
            (and (<= 0 index 255)
                 (<= 4 offset 1279)
                 (<= 8 last 1283)
                 (<= 9 (+ last 1) 1284)
                 (< index (+ index 1))
                 (=> (not (in-range last)) (not accepts))
                 (=> (in-range last) (invariant (+ index 1) (+ last 1)))))
          (=> (and valid-count (invariant index end) (= index count))
            (= (not (in-range end)) accepts)))))
    "#;
    let mut job = serde_json::json!({
        "kind": PROOF_KIND,
        "result_rule": "returns 1 iff 1 <= count <= 256 and length == 4 + 5*count, else 0",
        "query_digest": super::hash(&("llmlang-frame-source/v1", PROOF_KIND, conditions))?,
        "implementation_hash": row["impl_hash"],
        "body_hash": row["body_hash"],
        "contract_hash": row["provided_contract_hash"],
        "providers": providers,
        "source_facts": {"layout": layout, "stride": stride, "signed_read": reader},
        "conditions": conditions,
    });
    if source {
        job["source_member"] = os.into();
        job["function_signature_hash"] = row["function_signature_hash"].clone();
        job["query_digest"] = super::hash(&(
            "llmlang-frame-member/v1",
            os,
            &row["impl_hash"],
            PROOF_KIND,
            &job["source_facts"],
            conditions,
        ))?
        .into();
    }
    Ok(Some(job))
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::ToTokens;
    use std::{fs, process::Command};

    #[test]
    fn native_checked_error_arm_rejects_before_reading() {
        let calls =
            [portable_frame_stride(), portable_frame_signed_read()].map(|pin| ResolvedCall {
                callee_impl_hash: pin.into(),
                required_contract_hash: llmlang_spg::canonical_ast::empty_length_contract()
                    .into(),
                binding: None,
            });
        let signature = serde_json::json!({
            "parameters": [{"name": "input", "type": "ByteSlice"}, {"name": "count", "type": "I32"}],
            "result": "I32",
        });
        let body = lower(&signature, &calls).unwrap().to_token_stream();
        let stride = native::source_symbol(portable_frame_stride());
        let read = native::source_symbol(portable_frame_signed_read());
        // The exact provider is bounded in production. Inject its error
        // result here to execute the recovery arm of the emitted block.
        let source = format!(
            r#"
            use std::sync::atomic::{{AtomicUsize, Ordering}};
            static STRIDE_CALLS: AtomicUsize = AtomicUsize::new(0);
            enum LlmlangError {{ ArithmeticOverflow }}
            fn {stride}(index: i32) -> Result<i32, LlmlangError> {{
                assert_eq!(index, 0);
                STRIDE_CALLS.fetch_add(1, Ordering::Relaxed);
                Err(LlmlangError::ArithmeticOverflow)
            }}
            fn {read}(_: &[u8], _: i32) -> Result<i32, LlmlangError> {{
                panic!("the error branch must exit before reading")
            }}
            fn layout(input: &[u8], count: i32) -> Result<i32, LlmlangError> {body}
            fn main() {{
                assert!(matches!(layout(&[0; 9], 1), Ok(0)));
                assert_eq!(STRIDE_CALLS.load(Ordering::Relaxed), 1);
            }}
            "#
        );
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("outcome.rs");
        let executable = dir.path().join("outcome");
        fs::write(&input, source).unwrap();
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let build = Command::new(rustc)
            .args(["--edition=2021", "-C", "overflow-checks=yes"])
            .arg(input)
            .arg("-o")
            .arg(&executable)
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        assert!(Command::new(executable).status().unwrap().success());
    }
}
