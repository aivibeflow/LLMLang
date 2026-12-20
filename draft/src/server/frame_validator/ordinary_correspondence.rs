//! Structural comparison of the checked-join validator and its ordinary reauthoring.
//! Evidence is limited to source structure and the stated typed provider premises.

use crate::{
    callable_source::project_named_byte_body,
    frame_validator::{checked_provider_facts, resolve_providers},
    hash, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{checked_calls, BODY_HASH},
        DirectCall, BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, ExprWhile, Stmt};

const ORDINARY_BODY: &str = "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65";
const CAPACITY_START: usize = 3;
const CAPACITY_END: usize = 7;
const RECORD_PREFIX: usize = 7;

fn record_loop(block: &mut Block) -> Result<&mut ExprWhile> {
    let mut loops = block
        .stmts
        .iter_mut()
        .filter_map(|statement| match statement {
            Stmt::Expr(Expr::While(record), None) => Some(record),
            _ => None,
        });
    let first = loops
        .next()
        .ok_or_else(|| validation("missing validator record loop"))?;
    if loops.next().is_some() {
        return Err(validation("ambiguous validator record loop"));
    }
    Ok(first)
}

fn same_statements(actual: &[Stmt], expected: &[Stmt]) -> bool {
    actual.len() == expected.len()
        && actual.iter().zip(expected).all(|(statement, shape)| {
            statement.to_token_stream().to_string() == shape.to_token_stream().to_string()
        })
}

fn call_initializer(statement: &Stmt) -> Result<syn::ExprCall> {
    if let Stmt::Local(binding) = statement {
        if let Some(Expr::Call(call)) = binding.init.as_ref().map(|init| init.expr.as_ref()) {
            return Ok(call.clone());
        }
    }
    Err(validation("correspondence window must bind a direct call"))
}

fn retarget_last_operand(call: &mut syn::ExprCall, operand: Expr) -> Result<()> {
    let argument = call
        .args
        .last_mut()
        .ok_or_else(|| validation("missing correspondence operand"))?;
    *argument = operand;
    Ok(())
}

fn reconstruct(mut ordinary: Block, sites: &[DirectCall; 5]) -> Result<Block> {
    let [minimum, maximum, _, stride, read] = sites;
    let (min_pin, min_contract) = (&minimum.impl_hash, &minimum.required_contract_hash);
    let (max_pin, max_contract) = (&maximum.impl_hash, &maximum.required_contract_hash);
    let (stride_pin, stride_contract) = (&stride.impl_hash, &stride.required_contract_hash);
    let (read_pin, read_contract) = (&read.impl_hash, &read.required_contract_hash);
    let expected_capacity: Block = parse_quote!({
        let minimum = call(#min_pin, #min_contract, 9_i32, size);
        let maximum = call(#max_pin, #max_contract, size, 1284_i32);
        if minimum != 1_i32 { return false; }
        if maximum != 1_i32 { return false; }
    });
    let capacity_error = || validation("ordinary correspondence changed ordered capacity window");
    let capacity = ordinary
        .stmts
        .get(CAPACITY_START..CAPACITY_END)
        .ok_or_else(capacity_error)?;
    if !same_statements(capacity, &expected_capacity.stmts) {
        return Err(capacity_error());
    }
    let lower = call_initializer(&capacity[0])?;
    let upper = call_initializer(&capacity[1])?;
    let capacity_join: Stmt = parse_quote!(
        match (#lower, #upper) {
            (Ok(1), Ok(1)) => (),
            _ => return false,
        }
    );
    ordinary
        .stmts
        .splice(CAPACITY_START..CAPACITY_END, [capacity_join]);

    let record = record_loop(&mut ordinary)?;
    let expected_record: Block = parse_quote!({
        let ordinal = index;
        if ordinal > 2_147_483_647 { return false; }
        let signed_ordinal = ordinal as I32;
        let signed = call(#stride_pin, #stride_contract, signed_ordinal);
        if signed < 0_i32 { return false; }
        let offset = signed as USize;
        let selected = call(#read_pin, #read_contract, input, signed);
    });
    let record_error =
        || validation("ordinary correspondence changed guarded stride or reader window");
    let prefix = record
        .body
        .stmts
        .get(..RECORD_PREFIX)
        .ok_or_else(record_error)?;
    if !same_statements(prefix, &expected_record.stmts) {
        return Err(record_error());
    }
    let mut signed_stride = call_initializer(&prefix[3])?;
    retarget_last_operand(&mut signed_stride, parse_quote!(index as I32))?;
    let mut signed_reader = call_initializer(&prefix[6])?;
    retarget_last_operand(&mut signed_reader, parse_quote!(offset as I32))?;
    let checked_record: Block = parse_quote!({
        let offset = match #signed_stride {
            Ok(value) if value >= 0 => value as USize,
            _ => return false,
        };
        let selected = #signed_reader;
    });
    record
        .body
        .stmts
        .splice(..RECORD_PREFIX, checked_record.stmts);
    Ok(ordinary)
}

fn canonical(body: &Block) -> Result<String> {
    NamedFunctionText::render_frame_validator_candidate(body).map_err(validation)
}

fn same_recovered_source(baseline: &str, candidate: Block, sites: &[DirectCall; 5]) -> Result<()> {
    if canonical(&reconstruct(candidate, sites)?)? != baseline {
        return Err(validation(
            "ordinary correspondence changed source outside its two windows",
        ));
    }
    Ok(())
}

fn check_mutations(baseline: &str, ordinary: &Block, sites: &[DirectCall; 5]) -> Result<()> {
    let mut reordered = ordinary.clone();
    reordered.stmts.swap(CAPACITY_START, CAPACITY_START + 1);
    let reject = |candidate, message| {
        let error = same_recovered_source(baseline, candidate, sites)
            .expect_err("structural validator correspondence rejects changed source");
        assert_eq!(error.message, message);
    };
    reject(
        reordered,
        "ordinary correspondence changed ordered capacity window",
    );

    let mut wrong_reader = ordinary.clone();
    let prefix = &mut record_loop(&mut wrong_reader)?.body.stmts;
    let mut reader = call_initializer(&prefix[RECORD_PREFIX - 1])?;
    retarget_last_operand(&mut reader, parse_quote!(signed_ordinal))?;
    prefix[RECORD_PREFIX - 1] = parse_quote!(let selected = #reader;);
    reject(
        wrong_reader,
        "ordinary correspondence changed guarded stride or reader window",
    );

    let mut wrong_pin = ordinary.clone();
    let prefix = &mut record_loop(&mut wrong_pin)?.body.stmts;
    let mut reader = call_initializer(&prefix[RECORD_PREFIX - 1])?;
    let layout_pin = &sites[2].impl_hash;
    reader.args[0] = parse_quote!(#layout_pin);
    prefix[RECORD_PREFIX - 1] = parse_quote!(let selected = #reader;);
    reject(
        wrong_pin,
        "ordinary correspondence changed guarded stride or reader window",
    );

    let mut changed_store = ordinary.clone();
    let store: Stmt = parse_quote!(kinds[index] = kind;);
    let store = record_loop(&mut changed_store)?
        .body
        .stmts
        .iter_mut()
        .find(|statement| {
            same_statements(
                std::slice::from_ref(*statement),
                std::slice::from_ref(&store),
            )
        })
        .expect("untouched final per-record store");
    *store = parse_quote!(kinds[index] = 0_u8;);
    reject(
        changed_store,
        "ordinary correspondence changed source outside its two windows",
    );
    Ok(())
}

fn range_assumptions(facts: &Value) -> Result<Value> {
    let fail = || validation("validator correspondence requires exact no-error provider ranges");
    let count = facts["layout"]["count_max"].as_u64().ok_or_else(fail)?;
    let ordinal_max = count.checked_sub(1).ok_or_else(fail)?;
    let offset_min = facts["stride"]["result_min"].as_i64().ok_or_else(fail)?;
    let offset_max = facts["stride"]["result_max"].as_i64().ok_or_else(fail)?;
    if facts["capacity"]["arithmetic_can_fail"] != false
        || facts["capacity"]["accepted_result"] != 1
        || facts["stride"]["arithmetic_can_fail"] != false
        || facts["stride"]["index_min"] != 0
        || facts["stride"]["index_max"] != ordinal_max
        || facts["layout"]["success_implies_exact_length"] != true
        || facts["layout_premises_supported"] != true
        || facts["read"]["input_writes"] != 0
        || i32::try_from(ordinal_max).is_err()
        || offset_min < 0
        || offset_min > offset_max
        || i32::try_from(offset_max).is_err()
    {
        return Err(fail());
    }
    // The same unchanged record guard gives index < count after layout
    // success. The successful signed stride then round trips through USize;
    // its negative sentinel still returns before either offset use.
    Ok(json!({
        "scope": "structural correspondence under returning exact typed providers",
        "record_ordinal_maximum": ordinal_max,
        "nonnegative_signed_stride_range": [offset_min, offset_max],
        "no_checked_arithmetic_error": ["capacity", "stride"],
        "original_provider_facts": facts,
    }))
}

/// Compare both authenticated source projections and check inverse mutations.
pub(super) fn check_controls(
    source: &str,
    ordinary: &Block,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<String> {
    let baseline = syn::parse_str(source).map_err(validation)?;
    let original = project_named_byte_body(package, signature.clone(), &baseline)?;
    let sites = checked_calls(&original).map_err(validation)?;
    let original_text = canonical(&baseline)?;
    same_recovered_source(&original_text, ordinary.clone(), &sites)?;
    check_mutations(&original_text, ordinary, &sites)?;
    let reauthored = project_named_byte_body(package, signature.clone(), ordinary)?;
    let original_hash = original.body_hash().map_err(validation)?;
    let ordinary_hash = reauthored.body_hash().map_err(validation)?;
    if original_hash != BODY_HASH || ordinary_hash != ORDINARY_BODY {
        return Err(validation(
            "validator correspondence uses different typed body identities",
        ));
    }
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &sites)?;
    let assumptions = range_assumptions(&checked_provider_facts(package, &providers)?)?;
    let evidence = hash(&(
        "llmlang-ordinary-validator-structural-correspondence/v1",
        original_hash,
        ordinary_hash,
        original_text,
        canonical(ordinary)?,
        &sites,
        assumptions,
    ))?;
    println!("Exact ordinary validator structural correspondence {evidence} under returning typed providers");
    Ok(evidence)
}
