//! Replay published F80 sign bindings and apply exact floating-point migrations for v11.

use super::*;

const WRAPPER_BODY: &str = "{ builtin__copysign_f80(magnitude, sign) }";
const COPYSIGN_BODY: &str = "{ builtin::copysign_f80(magnitude, sign) }";
const ABS_BODY: &str = "{ builtin::copysign_f80(value, 0.0f80) }";
const SOURCE: &str = include_str!("f80_copysign.llm");

pub(super) fn raw_wrapper(implementation: &str, body: &str) -> bool {
    body == WRAPPER_BODY
        && matches!(
            implementation,
            // v9 F80 and unsigned editions, then v10/v11 SIMD.
            "9ea2068994a4896ef313467d2fc56c11a0553dcec97ebcf1371bc13515d5af94"
                | "003b8a30fbf36664962fc43fa6b3917f67cd1d10f6b62cbcbd59676682b64536"
                | "6eaf11ebedbf8f1556fe1a19b3bcc4e581097e0fd8186f3f0bf3321eaf56f2a9"
        )
        || f80_integral::raw_wrapper(implementation, body)
}

pub(super) fn rewrite(owner: &str, implementation: &str, body: &str) -> Option<String> {
    if owner != "libm" {
        return None;
    }
    let source = SOURCE.trim();
    match (implementation, body) {
        (
            "0aec4d904ec55308b6ae938147cacd76ed2e87b05389a36688c403cc5fc5e512"
            | "229bc03514ac72044630b88cc480da691291e5edc2136931a1a48968b88df009"
            | "114dc8c4281c10168bfec287d4bac856a3f4fba0db3c3a97706ef0769149128b",
            COPYSIGN_BODY,
        ) => Some(source.to_owned()),
        ("2062d0a006e8ffd4c63808f3e04ab8de28e1a388fbc5c448ac7ec2c4d64fc234", ABS_BODY) => {
            Some(format!("{{ let magnitude = value; let sign = 0.0f80; {source} }}"))
        }
        _ => f80_integral::rewrite(implementation, body),
    }
}

// V11 already has current signature IDs and target columns. Only change
// the authenticated functions and their bindings, leaving other rows alone.
pub(super) fn convert_v11(program: &mut Program) -> Result<()> {
    let rewritten: BTreeMap<_, _> = program.tables["functions"]
        .iter()
        .filter_map(|(id, row)| {
            let body = row["canonical_body"].as_str()?;
            rewrite(&program.name, id, body)
                .or_else(|| super::f16::rewrite(&program.name, id, body))
                .or_else(|| super::IEEE_SQRT.rewrite(&program.name, id, body))
                .map(|body| (id.clone(), body))
        })
        .collect();
    let retired: BTreeSet<_> = if program.name == BUILTIN {
        program.tables["functions"]
            .iter()
            .filter_map(|(id, row)| {
                let body = row["canonical_body"].as_str()?;
                (raw_wrapper(id, body)
                    || super::IEEE_SQRT.raw_wrapper(id, body)
                    || super::f80_widenings::raw_wrapper(id, body)
                    || super::f80_narrowing::raw_wrapper(id, body)
                    || super::f80_integer_narrowings::raw_wrapper(id, body)
                    || super::f16::raw_wrapper(id, body)
                    || super::f16::raw_rounding_bitcast(id, body))
                    .then(|| id.clone())
            })
            .collect()
    } else {
        BTreeSet::new()
    };
    if rewritten.is_empty() && retired.is_empty() {
        return Ok(());
    }

    let mut package = program.package();
    let mut replacements = BTreeMap::new();
    for (old, body) in rewritten {
        let mut row = package.tables["functions"][&old].clone();
        let signature = package.function_signature(&row).map_err(validation)?;
        let contract = row["provided_contract_hash"].as_str().expect("checked function contract");
        let target = llmlang_spg::target_scope(&row).map_err(validation)?;
        let body = json!(body);
        let id = changes::function_identity(&signature.typed, &body, contract, target)?;
        row["canonical_body"] = body;
        row["impl_hash"] = json!(id);
        let functions = package.tables.get_mut("functions").unwrap();
        functions.remove(&old);
        if functions.insert(id.clone(), row).is_some() {
            return Err(conflict("archived floating-point functions map to conflicting rows"));
        }
        replacements.insert(old, id);
    }
    program.tables = package.tables;
    unsigned::remove_archived_wrappers(program, &retired);
    for row in program.tables.get_mut("bindings").unwrap().values_mut() {
        if let Some(new) = row["impl_hash"].as_str().and_then(|id| replacements.get(id)) {
            row["impl_hash"] = json!(new);
        }
    }
    if let Some(new) = program.selection.entry_point.as_ref().and_then(|id| replacements.get(id)) {
        program.selection.entry_point = Some(new.clone());
    }
    let mut invalidated = BTreeSet::new();
    program.tables.get_mut("verification_obligations").unwrap().retain(|id, row| {
        let changed = ["caller_impl_hash", "callee_impl_hash"].iter().any(|field| {
            row[*field].as_str().is_some_and(|implementation| {
                replacements.contains_key(implementation) || retired.contains(implementation)
            })
        });
        if changed {
            invalidated.insert(id.clone());
        }
        !changed
    });
    program.tables.get_mut("verification_runs").unwrap().retain(|_, row| {
        !row["obligation_hash"].as_str().is_some_and(|id| invalidated.contains(id))
    });
    let mut package = program.package();
    changes::rebuild_selection(&program.name, &mut package, &program.selection)?;
    program.tables = package.tables;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_only_the_exact_archived_f80_sign_sources() {
        let copy = "114dc8c4281c10168bfec287d4bac856a3f4fba0db3c3a97706ef0769149128b";
        let abs = "2062d0a006e8ffd4c63808f3e04ab8de28e1a388fbc5c448ac7ec2c4d64fc234";
        let builtin = "6eaf11ebedbf8f1556fe1a19b3bcc4e581097e0fd8186f3f0bf3321eaf56f2a9";

        assert_eq!(rewrite("libm", copy, COPYSIGN_BODY).as_deref(), Some(SOURCE.trim()));
        assert!(rewrite("libm", abs, ABS_BODY).unwrap().contains("let sign = 0.0f80;"));
        assert!(raw_wrapper(builtin, WRAPPER_BODY));
        assert!(rewrite("other", copy, COPYSIGN_BODY).is_none());
        assert!(rewrite("libm", "other", COPYSIGN_BODY).is_none());
        assert!(rewrite("libm", copy, "{ builtin::copysign_f80(sign, magnitude) }").is_none());
        assert!(!raw_wrapper(builtin, COPYSIGN_BODY));
    }
}
