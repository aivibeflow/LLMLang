//! Scoped sequence obligation for the ordinary validator's initial length guard.

use super::unsupported;
use crate::{hash, native, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    frame_validator::ORDINARY_BODY_HASH, BodyType, BorrowRole, Comparison, ConversionMode,
    Expression as E, ScalarBody, ScalarType, Statement as S,
};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq, Serialize)]
struct SharedSliceExtent {
    argument: u32,
    length_binding: u32,
    narrowed_binding: u32,
    slice_index_bits: u8,
    signed_result_bits: u8,
    reject_above: u32,
}

fn project(body: &ScalarBody) -> Result<SharedSliceExtent> {
    use ScalarType::{Bool, Usize, I32, U8};
    let [BodyType::Sequence {
        element,
        role: BorrowRole::Shared,
    }, BodyType::Scalar(U8)] = body.parameters.as_slice()
    else {
        return Err(unsupported());
    };
    if **element != BodyType::Scalar(U8) || body.result != BodyType::Scalar(Bool) {
        return Err(unsupported());
    }
    let [S::Let {
        id: length,
        ty: BodyType::Scalar(Usize),
        initializer: E::SliceLen { operand },
    }, S::If {
        condition:
            E::Compare {
                operator: Comparison::Greater,
                left,
                right,
            },
        then_branch,
        else_branch,
    }, S::Let {
        id: narrowed,
        ty: BodyType::Scalar(I32),
        initializer:
            E::IntegerConversion {
                source: Usize,
                target: I32,
                mode: ConversionMode::Proof,
                operand: narrowed_operand,
            },
    }, ..] = body.statements.as_slice()
    else {
        return Err(unsupported());
    };
    if !matches!(operand.as_ref(), E::Binding { id: 0 })
        || !matches!(left.as_ref(), E::Binding { id } if id == length)
        || !matches!(right.as_ref(), E::Integer { ty: Usize, value } if value == "2147483647")
        || !matches!(
            then_branch.as_slice(),
            [S::Return {
                value: E::Bool { value: false }
            }]
        )
        || !else_branch.is_empty()
        || !matches!(narrowed_operand.as_ref(), E::Binding { id } if id == length)
    {
        return Err(unsupported());
    }
    Ok(SharedSliceExtent {
        argument: 0,
        length_binding: *length,
        narrowed_binding: *narrowed,
        slice_index_bits: 64,
        signed_result_bits: 32,
        reject_above: i32::MAX as u32,
    })
}

impl SharedSliceExtent {
    /// Model the extent of a valid immutable slice in the target USize domain.
    fn extent_terms(&self) -> String {
        let argument = self.argument;
        let maximum = (1_u128 << self.slice_index_bits) - 1;
        format!(
            "(declare-const input_{argument} (Seq Int))
             (define-fun len () Int (seq.len input_{argument}))
             (define-fun max_usize () Int {maximum})
             (define-fun returns_false () Bool (> len {}))",
            self.reject_above
        )
    }

    /// Establish the condition under which Proof conversion preserves value.
    fn conditions(&self) -> String {
        let terms = self.extent_terms();
        let signed_maximum = (1_u64 << (self.signed_result_bits - 1)) - 1;
        format!(
            "{terms}
             (assert (<= len max_usize))
             (assert (not (and
               (<= 0 len max_usize)
               (=> (not returns_false) (<= 0 len {signed_maximum})))))"
        )
    }

    fn classify_length(&self, length: u64) -> Option<i32> {
        if length > u64::from(self.reject_above) {
            return None;
        }
        i32::try_from(length).ok()
    }
}

fn independent_oracle(body: &ScalarBody, extent: &SharedSliceExtent) {
    use crate::scalar_source::canonical_ast_tests::run;
    for length in 0..=3 {
        for ordinal in 0..3_usize.pow(length) {
            let mut digits = ordinal;
            let bytes = (0..length)
                .map(|_| {
                    let byte = [0, 128, 255][digits % 3];
                    digits /= 3;
                    byte
                })
                .collect::<Vec<_>>();
            let result = extent.classify_length(u64::try_from(bytes.len()).unwrap());
            let expected = bytes.iter().fold(0_i32, |count, _| count + 1);
            let (reject, bindings) = run(
                &body.statements[..3],
                BTreeMap::from([(extent.argument, json!(bytes)), (1, json!(0_u8))]),
            );
            assert!(reject.is_none());
            assert_eq!(bindings[&extent.length_binding], json!(expected));
            assert_eq!(bindings[&extent.narrowed_binding], json!(expected));
            assert_eq!(result, Some(expected));
        }
    }
    for length in [
        u64::from(i32::MAX as u32) - 1,
        u64::from(i32::MAX as u32),
        u64::from(i32::MAX as u32) + 1,
        u64::MAX,
    ] {
        assert_eq!(extent.classify_length(length), i32::try_from(length).ok());
    }
}

fn reject_wrong_shapes(body: &ScalarBody) {
    let mut wrong_role = body.clone();
    let BodyType::Sequence { role, .. } = &mut wrong_role.parameters[0] else {
        unreachable!("exact shared ByteSlice validator input");
    };
    *role = BorrowRole::Exclusive;
    assert!(project(&wrong_role).is_err());

    let mut wrong_width = body.clone();
    let S::Let { ty, .. } = &mut wrong_width.statements[0] else {
        unreachable!("exact length binding");
    };
    *ty = BodyType::Scalar(ScalarType::U32);
    assert!(project(&wrong_width).is_err());

    let mut wrong_source = body.clone();
    let S::Let {
        initializer: E::SliceLen { operand },
        ..
    } = &mut wrong_source.statements[0]
    else {
        unreachable!("exact slice-length expression");
    };
    **operand = E::Binding { id: 1 };
    assert!(project(&wrong_source).is_err());

    let mut wrong_guard = body.clone();
    let S::If {
        condition: E::Compare { operator, .. },
        ..
    } = &mut wrong_guard.statements[1]
    else {
        unreachable!("exact length rejection");
    };
    *operator = Comparison::GreaterOrEqual;
    assert!(project(&wrong_guard).is_err());
}

pub(crate) struct CheckedLength {
    body_hash: String,
    extent: SharedSliceExtent,
    pub(crate) query: String,
    pub(crate) solver_checked: bool,
}

impl CheckedLength {
    pub(crate) fn check_subject(
        &self,
        body_hash: &str,
        input: u32,
        length: u32,
        narrowed: u32,
    ) -> Result<()> {
        if self.body_hash != body_hash
            || self.extent.argument != input
            || self.extent.length_binding != length
            || self.extent.narrowed_binding != narrowed
        {
            return Err(validation(
                "ordinary header uses a different checked slice extent",
            ));
        }
        Ok(())
    }

    pub(crate) fn extent_terms(&self) -> String {
        self.extent.extent_terms()
    }

    pub(crate) fn classify_length(&self, length: u64) -> Option<i32> {
        self.extent.classify_length(length)
    }
}

/// Check the exact candidate's typed subject. No ordinary scalar IR or
/// validator body proof is returned from this isolated prefix projection.
pub(crate) fn check_controls(body: &ScalarBody, package: &Package) -> Result<CheckedLength> {
    let extent = project(body)?;
    let body_hash = body.body_hash().map_err(validation)?;
    if body_hash != ORDINARY_BODY_HASH {
        return Err(validation(
            "validator length proof requires the exact candidate subject",
        ));
    }
    independent_oracle(body, &extent);
    reject_wrong_shapes(body);
    let query = hash(&(
        "llmlang-ordinary-validator-shared-slice-prefix/v1",
        native::LINUX_X86_64,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &body_hash,
        &extent,
        extent.conditions(),
    ))?;
    println!("Exact ordinary validator slice-length projection {query}");
    let solver_checked = std::env::var_os("Z3").is_some();
    if solver_checked {
        verify(&body_hash, &extent, &package.manifest)?;
    }
    Ok(CheckedLength {
        body_hash,
        extent,
        query,
        solver_checked,
    })
}

fn verify(
    body_hash: &str,
    extent: &SharedSliceExtent,
    manifest: &llmlang_spg::Manifest,
) -> Result<()> {
    use super::{solve, Solver};

    let conditions = extent.conditions();
    let mut checks = [
        json!({
            "kind": "validator_prefix_length",
            "body_hash": body_hash,
            "typed_extent": extent,
            "conditions": conditions,
        }),
        json!({
            "kind": "validator_prefix_wrong_slice_control",
            "body_hash": body_hash,
            "conditions": "(declare-const input (Seq Int))
                (declare-const other (Seq Int))
                (assert (= input (seq.unit 128)))
                (assert (= other (as seq.empty (Seq Int))))
                (assert (not (= (seq.len other) (seq.len input))))",
        }),
    ];
    let mut solver = Solver::spawn()?;
    let directory = tempfile::tempdir()?;
    solve(
        &mut checks,
        &mut solver,
        directory.path(),
        &serde_json::to_value(manifest)?,
        None,
    )?;
    assert_eq!(checks[0]["status"], "VERIFIED");
    assert_eq!(checks[0]["solver_check"], true);
    assert_eq!(checks[1]["status"], "UNKNOWN");
    assert_eq!(
        checks[1]["reason"],
        "a verification condition has a countermodel"
    );
    println!("Checked shared slice length and signed conversion range for {body_hash}");
    Ok(())
}

#[test]
#[ignore = "requires Z3"]
fn verified_shared_extent_and_guard() -> Result<()> {
    use llmlang_spg::{
        canonical_ast::ordinary_validator_source, named_function_text::NamedFunctionText,
        CALLABLE_EFFECTS_LANGUAGE_VERSION,
    };

    // An isolated ordinary source body carrying the same prefix. Its own
    // BodyHash identifies the solver subject, rather than a full validator.
    let manifest = llmlang_spg::Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let signature = llmlang_spg::parse_function_signature(
        &manifest,
        llmlang_spg::canonical_ast::frame_validator::SIGNATURE,
    )
    .map_err(validation)?;
    let syntax = syn::parse_quote!({
        let length = slice::len(input);
        if length > 2_147_483_647 {
            return false;
        }
        let size = length as I32;
        false
    });
    let named = NamedFunctionText::render_frame_validator_candidate(&syntax).map_err(validation)?;
    let syntax = syn::parse_str(&named).map_err(validation)?;
    let candidate = ordinary_validator_source::project(&signature, &syntax, |_| Ok(None))
        .map_err(validation)?;
    let body_hash = candidate.body.body_hash().map_err(validation)?;
    let extent = project(&candidate.body)?;
    independent_oracle(&candidate.body, &extent);
    reject_wrong_shapes(&candidate.body);

    verify(&body_hash, &extent, &manifest)
}
