//! ADR-087 diagnostic inspection of staged scalar and byte-slice rules.
//! The manifest resolves the signature only. No edition, membership, bounds,
//! initialization, effect coverage or common exit witness is established here.
use super::super::{token_prefix, MAX_NESTING};
pub use super::pure_match::{Demand, Sort};
use super::*;
use llmlang_spg::{canonical_ast::ScalarType, FunctionSignature, Manifest, StagedFunctionRule};

#[derive(Debug, PartialEq, Eq)]
pub enum Phase {
    Entry,
    Exit,
}

/// Resolved pure operands. Parameter slots count all signature parameters,
/// including slices. A value result is never an entry binding.
#[derive(Debug, PartialEq, Eq)]
pub enum Scalar {
    Boolean(bool),
    Integer(String),
    Parameter(u32, Sort),
    Result(Sort),
    EntryLength(u32),
    Apply(&'static str, Sort, Vec<(Demand, Scalar)>),
}

impl Scalar {
    fn resolve(term: Term) -> Check<Self> {
        Ok(match term {
            Term::Bool(b) => Self::Boolean(b),
            Term::Int(n) => Self::Integer(n),
            Term::Variable(_, sort, Origin::Parameter(slot)) => Self::Parameter(slot, sort),
            Term::Variable(_, sort, Origin::Result) => Self::Result(sort),
            Term::Variable(_, _, Origin::Payload(_)) => return Err(Invalid),
            Term::EntryLength(_, slot) => Self::EntryLength(slot),
            Term::Apply(op, sort, args, _) => {
                let mut operands = Vec::new();
                for (i, arg) in args.into_iter().enumerate() {
                    let demand = match (i, op) {
                        (0, _) => Demand::Always,
                        (_, "and") => Demand::IfPrevious(true),
                        (_, "or") => Demand::IfPrevious(false),
                        _ => Demand::Always,
                    };
                    operands.push((demand, Self::resolve(arg)?));
                }
                Self::Apply(op, sort, operands)
            }
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Observation {
    pub phase: Phase,
    pub slot: u32,
    pub element: ScalarType,
    pub index: Scalar,
}

/// The guard is demanded first. Only a false guard demands the entire
/// equality, including the index and the expected mathematical integer.
#[derive(Debug, PartialEq, Eq)]
pub enum Postcondition {
    Pure(Scalar),
    ExitEquality {
        unless: Option<Scalar>,
        observation: Observation,
        expected: Scalar,
    },
}

/// Entry predicates for one language error. No guards means the declaration
/// is unguarded. A returned constructor is never added to this map.
#[derive(Debug, PartialEq, Eq)]
pub struct DeclaredError {
    pub declaration: usize,
    pub guards: Vec<(usize, Scalar)>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Interval {
    pub access: Access,
    pub slot: u32,
    pub lo: Scalar,
    pub hi: Scalar,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EffectBlock {
    pub position: usize,
    /// None denotes the value outcome. Some names a declared language error.
    pub error: Option<String>,
    pub guard: Scalar,
    /// In wire clause order, with half-open bounds relative to the entry slice.
    pub regions: Vec<Interval>,
}

/// Every position is zero-based in the supplied rule sequence, independent
/// of diagnostic hash order. The parent identifies the supplied context,
/// not a claim that these records are a complete published contract.
#[derive(Debug)]
pub struct StagedInspection {
    manifest: Manifest,
    signature: FunctionSignature,
    parent: String,
    sources: Vec<Vec<u8>>,
    pub requires: Vec<(usize, Scalar)>,
    pub errors: BTreeMap<String, DeclaredError>,
    pub ensures: Vec<(usize, Postcondition)>,
    pub blocks: Vec<EffectBlock>,
    pub effects: Inspection,
}

impl StagedInspection {
    /// Exact manifest, prototype, supplied parent and canonical record bytes.
    pub fn origin(&self, position: usize) -> Option<(&Manifest, &FunctionSignature, &str, &[u8])> {
        Some((
            &self.manifest,
            &self.signature,
            &self.parent,
            self.sources.get(position)?,
        ))
    }

    /// Pure value constraints only. Neither exit equalities nor effect
    /// guards may narrow the permitted outcome relation.
    pub fn pure_ensures(&self) -> impl Iterator<Item = (usize, &Scalar)> {
        self.ensures.iter().filter_map(|(position, p)| match p {
            Postcondition::Pure(expr) => Some((*position, expr)),
            Postcondition::ExitEquality { .. } => None,
        })
    }

    pub fn exit_equalities(&self) -> impl Iterator<Item = (usize, &Postcondition)> {
        self.ensures.iter().filter_map(|(position, p)| match p {
            Postcondition::ExitEquality { .. } => Some((*position, p)),
            Postcondition::Pure(_) => None,
        })
    }
}

// Remove only parentheses enclosing the entire clause. The scalar parser
// owns all arithmetic, comparison chains and short-circuit operands.
fn ungroup<'a>(mut tokens: &'a [&'a str]) -> &'a [&'a str] {
    while let ["(", inner @ .., ")"] = tokens {
        let mut depth = 0;
        for t in inner {
            match *t {
                "(" => depth += 1,
                ")" if depth == 0 => return tokens,
                ")" => depth -= 1,
                _ => {}
            }
        }
        tokens = inner;
    }
    tokens
}

fn postcondition(scope: &Scope, symbols: &Bindings, source: &str) -> Check<Postcondition> {
    let source = expression_layout(source).map_err(|_| Invalid)?;
    let mut rest = source.as_ref();
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    while let Some((token, tail)) = token_prefix(rest) {
        match token {
            "(" if depth >= MAX_NESTING => return Err(Invalid),
            "(" => depth += 1,
            ")" => depth = depth.checked_sub(1).ok_or(Invalid)?,
            _ => {}
        }
        tokens.push(token);
        rest = tail;
    }
    if depth != 0 {
        return Err(Invalid);
    }
    let scalar = |tokens: &[&str], expected| {
        let text = tokens.join(" ");
        Scalar::resolve(scope.expression(symbols, &text, expected)?)
    };
    let projects = |ts: &[&str]| ts.windows(2).any(|pair| pair == ["post_at", "("]);
    if !projects(&tokens) {
        return Ok(Postcondition::Pure(scalar(&tokens, Sort::Bool)?));
    }
    let tokens = ungroup(&tokens);
    let mut split = None;
    for (i, token) in tokens.iter().enumerate() {
        match *token {
            "(" => depth += 1,
            ")" => depth -= 1,
            "or" if depth == 0 => split = Some(i),
            _ => {}
        }
    }
    let (unless, equality) = match split {
        Some(i) => {
            if projects(&tokens[..i]) {
                return Err(Unsupported);
            }
            (
                Some(scalar(&tokens[..i], Sort::Bool)?),
                ungroup(&tokens[i + 1..]),
            )
        }
        None => (None, tokens),
    };
    // Split at the outer equality only. The observation must occupy
    // the entire left side, never an argument, comparison chain or sum.
    let mut eq = None;
    for (i, t) in equality.iter().enumerate() {
        match *t {
            "(" => depth += 1,
            ")" => depth -= 1,
            "==" if depth == 0 && eq.is_none() => eq = Some(i),
            "and" | "==" | "!=" | "<" | "<=" | ">" | ">=" if depth == 0 => return Err(Unsupported),
            _ => {}
        }
    }
    let i = eq.ok_or(Unsupported)?;
    let ["post_at", "(", name, ",", tail @ ..] = ungroup(&equality[..i]) else {
        return Err(Unsupported);
    };
    let (slot, _) = symbols.slice(name).ok_or(Invalid)?;
    // The matching close must end the left operand. A later group or
    // call may also end in ')' without belonging to the index.
    let mut nesting = 1;
    let close = tail
        .iter()
        .position(|token| {
            match *token {
                "(" => nesting += 1,
                ")" => nesting -= 1,
                _ => {}
            }
            nesting == 0
        })
        .ok_or(Invalid)?;
    if close + 1 != tail.len() {
        return Err(Unsupported);
    }
    let index = &tail[..close];
    let expected = &equality[i + 1..];
    if projects(index) || projects(expected) {
        return Err(Unsupported);
    }
    Ok(Postcondition::ExitEquality {
        unless,
        observation: Observation {
            phase: Phase::Exit,
            slot,
            element: ScalarType::U8,
            index: scalar(index, Sort::Int)?,
        },
        expected: scalar(expected, Sort::Int)?,
    })
}

fn text(v: &Value) -> Check<&str> {
    v.as_str().ok_or(Invalid)
}

fn region(v: &Value) -> Check<Clause<'_>> {
    for (key, access) in [
        ("reads", Access::Reads),
        ("writes", Access::Writes),
        ("initializes", Access::Initializes),
    ] {
        if let Some(r) = v.get(key) {
            return Ok(Clause::Region(
                access,
                text(&r["parameter"])?,
                text(&r["lo"])?,
                text(&r["hi"])?,
            ));
        }
    }
    Err(Unsupported)
}

/// Inspect one set of staged effect blocks and scalar clauses under the same
/// supplied parent. As with stage(), membership is independently established
/// by the caller. Never accept a caller-provided "has effects" flag.
pub fn inspect_staged(
    manifest: &Manifest,
    signature: &FunctionSignature,
    parent: &str,
    rules: &[StagedFunctionRule],
) -> crate::Result<StagedInspection> {
    let sources: Vec<_> = rules.iter().map(StagedFunctionRule::encode).collect();
    let rows = sources
        .iter()
        .map(|bytes| {
            StagedFunctionRule::decode(parent, bytes)
                .and_then(|checked| checked.rule())
                .map_err(crate::validation)
        })
        .collect::<crate::Result<Vec<_>>>()?;
    let check = || -> Check<_> {
        let prototype =
            llmlang_spg::function_signature_text(&signature.typed).map_err(|_| Invalid)?;
        if llmlang_spg::parse_function_signature(manifest, &prototype).map_err(|_| Invalid)?
            != *signature
        {
            return Err(Invalid);
        }
        let scope = Scope::from_signature(&signature.typed)?;
        let symbols = scope.symbols(Outcome::Value);
        let mut ensures = Vec::new();
        let mut requires = Vec::new();
        let mut errors = BTreeMap::new();
        let mut effects = Vec::new();
        let mut guards = Vec::new();
        for (position, row) in rows.iter().enumerate() {
            let pred = &row["predicate"];
            match text(&row["kind"])? {
                "outcome_effect" => {
                    let b = &pred["outcome_effect"];
                    let outcome = if b["value"] == true {
                        Outcome::Value
                    } else {
                        Outcome::Error(text(&b["error"])?)
                    };
                    let clauses = b["clauses"]
                        .as_array()
                        .ok_or(Invalid)?
                        .iter()
                        .map(region)
                        .collect::<Check<Vec<_>>>()?;
                    effects.push((position, outcome, text(&b["guard"])?, clauses));
                }
                "error_declaration" => {
                    let label = text(&row["error_label"])?;
                    let error = DeclaredError {
                        declaration: position,
                        guards: Vec::new(),
                    };
                    if !valid_identifier(label) || errors.insert(label.to_owned(), error).is_some()
                    {
                        return Err(Invalid);
                    }
                }
                "requires" | "error_guard" | "ensures" => {
                    let src = match pred.as_bool() {
                        Some(true) => "True",
                        Some(false) => "False",
                        None => text(pred)?,
                    };
                    if row["kind"] == "ensures" {
                        ensures.push((position, postcondition(&scope, &symbols, src)?));
                    } else {
                        let entry =
                            Scalar::resolve(scope.expression(&scope.entries, src, Sort::Bool)?)?;
                        if row["kind"] == "error_guard" {
                            guards.push((text(&row["error_label"])?, position, entry));
                        } else {
                            requires.push((position, entry));
                        }
                    }
                }
                _ => return Err(Unsupported),
            }
        }
        // SPG key order can place a guard before its declaration.
        for (label, position, guard) in guards {
            errors
                .get_mut(label)
                .ok_or(Invalid)?
                .guards
                .push((position, guard));
        }
        Ok((scope, effects, errors, requires, ensures))
    };
    let diagnostic = |err| match err {
        Invalid => super::super::invalid("invalid staged predicate, signature or binding"),
        Unsupported => {
            crate::ServerError::new("UnsupportedProfile", "outside staged exit equality syntax")
        }
    };
    let (scope, raw, errors, requires, ensures) = check().map_err(diagnostic)?;
    let labels: Vec<_> = errors.keys().map(String::as_str).collect();
    let blocks: Vec<_> = raw.iter().map(|(_, o, g, c)| Block(*o, g, c)).collect();
    // Delegate guard, interval, owner and outcome checks to the ordinary
    // inspector. An exit equality needs explicit effects even under True.
    let (effects, checked) = if blocks.is_empty() {
        if ensures
            .iter()
            .any(|(_, p)| matches!(p, Postcondition::ExitEquality { .. }))
        {
            return Err(super::super::invalid(
                "post_at requires explicit outcome_effect rules",
            ));
        }
        (
            Inspection::Unsupported {
                canonical_rules: Vec::new(),
            },
            Vec::new(),
        )
    } else {
        inspect_blocks(signature, &labels, &blocks)?
    };
    if checked.len() != raw.len() {
        return Err(diagnostic(Invalid));
    }
    let mut blocks = Vec::with_capacity(checked.len());
    for ((position, outcome, _, _), block) in raw.iter().zip(checked) {
        let mut regions = Vec::new();
        for (access, name, lo, hi) in block.regions {
            let (slot, _) = scope
                .entries
                .slice(&name)
                .ok_or_else(|| diagnostic(Invalid))?;
            regions.push(Interval {
                access,
                slot,
                lo: Scalar::resolve(lo).map_err(diagnostic)?,
                hi: Scalar::resolve(hi).map_err(diagnostic)?,
            });
        }
        blocks.push(EffectBlock {
            position: *position,
            error: match outcome {
                Outcome::Value => None,
                Outcome::Error(label) => Some((*label).to_owned()),
            },
            guard: Scalar::resolve(block.guard).map_err(diagnostic)?,
            regions,
        });
    }
    Ok(StagedInspection {
        manifest: manifest.clone(),
        signature: signature.clone(),
        parent: parent.to_owned(),
        sources,
        requires,
        errors,
        ensures,
        blocks,
        effects,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Scalar::*;
    use Sort::*;

    const PARENT: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    fn signature() -> FunctionSignature {
        FunctionSignature {
            typed: append_declaration().0,
        }
    }
    fn staged(row: Value) -> StagedFunctionRule {
        let rule = StagedFunctionRule::new(PARENT, &row).unwrap();
        let decoded = StagedFunctionRule::decode(PARENT, &rule.encode()).unwrap();
        assert_eq!(decoded.rule().unwrap(), row);
        decoded
    }
    fn ensures(src: &str) -> StagedFunctionRule {
        staged(json!({"kind":"ensures","predicate":src}))
    }

    #[test]
    fn calculator_add_inspects_the_provided_contract_in_key_order() {
        let (pkg, interface, implementation) = crate::tests::calculator_add();
        let sig = pkg.function_signature(&pkg.tables["interfaces"][&interface]).unwrap();
        let parent = pkg.tables["functions"][&implementation]["provided_contract_hash"].as_str().unwrap();
        crate::changes::check_exact_function_contract(&pkg, parent).unwrap();
        let rows: Vec<_> = pkg.tables["contract_rules"]
            .values()
            .filter(|r| r["contract_hash"] == parent)
            .map(|row| {
                let mut content = row.clone();
                let fields = content.as_object_mut().unwrap();
                fields.remove("rule_hash");
                fields.remove("contract_hash");
                StagedFunctionRule::new(parent, &content).unwrap()
            })
            .collect();
        let view = inspect_staged(&pkg.manifest, &sig, parent, &rows).unwrap();
        assert!(view.blocks.is_empty());
        assert_eq!(view.exit_equalities().count(), 0);
        assert_eq!(view.errors.len(), 1);
        let overflow = &view.errors["ArithmeticOverflow"];
        assert_eq!(
            rows[overflow.declaration].rule().unwrap()["kind"],
            "error_declaration"
        );
        assert!(!overflow.guards.is_empty());
        for (i, guard) in &overflow.guards {
            let rule = rows[*i].rule().unwrap();
            assert_eq!(rule["kind"], "error_guard");
            assert_eq!(rule["error_label"], "ArithmeticOverflow");
            assert!(matches!(guard, Apply(_, Bool, _)));
        }
        let values: Vec<_> = view.pure_ensures().collect();
        assert!(!values.is_empty());
        for (i, expr) in values {
            assert_eq!(rows[i].rule().unwrap()["kind"], "ensures");
            assert!(matches!(expr, Apply(_, Bool, _)));
        }
        assert_eq!(
            rows.len(),
            view.requires.len() + view.ensures.len() + 1 + overflow.guards.len()
        );
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(
                view.origin(i),
                Some((&pkg.manifest, &sig, parent, row.encode().as_slice()))
            );
        }
        assert!(view.origin(rows.len()).is_none());
    }

    #[test]
    fn guards_follow_their_declarations_even_when_interleaved() {
        let sig = signature();
        let mut rows = vec![
            staged(
                json!({"kind":"error_guard","error_label":"Full","predicate":"prefix >= len(dst)"}),
            ),
            staged(json!({"kind":"requires","predicate":"prefix == 0 or byte > 0"})),
            staged(json!({"kind":"error_declaration","error_label":"Other"})),
            staged(json!({"kind":"error_declaration","error_label":"Full"})),
            staged(json!({"kind":"error_guard","error_label":"Full","predicate":"byte != 1"})),
            ensures("result == prefix"),
        ];
        rows.extend(
            stage(
                PARENT,
                &sig,
                &["Other", "Full"],
                &[
                    Block(Error("Full"), "byte != 1", &[]),
                    Block(Success, "result == prefix", &[]),
                    Block(Error("Other"), "True", &[]),
                ],
            )
            .unwrap(),
        );
        let view = inspect_staged(&manifest(), &sig, PARENT, &rows).unwrap();
        assert_eq!(
            view.errors["Other"],
            DeclaredError {
                declaration: 2,
                guards: vec![]
            }
        );
        let full = &view.errors["Full"];
        assert_eq!(full.declaration, 3);
        assert!(matches!(
            full.guards.as_slice(),
            [(0, Apply(">=", Bool, _)), (4, Apply("!=", Bool, _))]
        ));
        let [(1, Apply("or", Bool, args))] = view.requires.as_slice() else {
            panic!()
        };
        assert_eq!(args[0].0, Demand::Always);
        assert_eq!(args[1].0, Demand::IfPrevious(false));
        assert_eq!(view.pure_ensures().map(|(i, _)| i).collect::<Vec<_>>(), [5]);
        assert_eq!(
            view.blocks
                .iter()
                .map(|b| (b.position, b.error.as_deref()))
                .collect::<Vec<_>>(),
            [(6, Some("Full")), (7, None), (8, Some("Other"))]
        );
        assert!(matches!(&view.blocks[1].guard,Apply("==",Bool,operands)
            if operands[0].1==Result(Int) && operands[1].1==Parameter(1,Int)));
        let bytes = rows[1].encode();
        drop(rows);
        assert_eq!(view.origin(1).unwrap().3, bytes);
    }

    #[test]
    fn projected_entry_rules_do_not_acquire_a_result_or_drop_unknown_terms() {
        let sig = signature();
        let declaration = || staged(json!({"kind":"error_declaration","error_label":"E"}));
        let guard =
            |text: &str| staged(json!({"kind":"error_guard","error_label":"E","predicate":text}));
        for rules in [
            vec![guard("True")],
            vec![declaration(), declaration()],
            vec![declaration(), guard("True or result == 0")],
            vec![staged(json!({"kind":"requires","predicate":"result == 0"}))],
            vec![ensures("append_initialized_byte(dst, prefix, byte)")],
        ] {
            assert!(inspect_staged(&manifest(), &sig, PARENT, &rules).is_err());
        }
        let first = staged(json!({"kind":"requires","predicate":"prefix == 0"}));
        let second = staged(json!({"kind":"requires","predicate":"(prefix == 0)"}));
        let view = inspect_staged(&manifest(), &sig, PARENT, &[first, second]).unwrap();
        assert_eq!(view.requires[0].1, view.requires[1].1);
        assert_ne!(view.origin(0).unwrap().3, view.origin(1).unwrap().3);
    }

    #[test]
    fn append_wire_keeps_pure_outcomes_separate_from_conditional_exit() {
        let sig = signature();
        let mut rows = stage(
            PARENT,
            &sig,
            &[],
            &[
                Block(
                    Success,
                    "prefix < len(dst)",
                    &[
                        Region(Writes, "dst", "prefix", "prefix + 1"),
                        Region(Initializes, "dst", "prefix", "prefix + 1"),
                    ],
                ),
                Block(Success, "prefix >= len(dst)", &[]),
            ],
        )
        .unwrap();
        let clauses = [
            "(prefix >= len(dst) or result == prefix + 1)",
            "(prefix < len(dst) or result == prefix)",
            "(prefix >= len(dst) or post_at(dst, prefix) == byte)",
        ];
        rows.extend(clauses.map(ensures));
        let inspected = inspect_staged(&manifest(), &sig, PARENT, &rows).unwrap();
        assert_eq!(
            inspected.pure_ensures().map(|(i, _)| i).collect::<Vec<_>>(),
            [2, 3]
        );
        assert_eq!(
            inspected
                .exit_equalities()
                .map(|(i, _)| i)
                .collect::<Vec<_>>(),
            [4]
        );
        assert!(inspected.errors.is_empty() && inspected.requires.is_empty());
        assert_eq!(inspected.blocks.len(), 2);
        let first = &inspected.blocks[0];
        assert_eq!(first.position, 0);
        assert_eq!(
            inspected.origin(first.position).unwrap().3,
            rows[0].encode()
        );
        assert_eq!(
            first.guard,
            Apply(
                "<",
                Bool,
                vec![
                    (Demand::Always, Parameter(1, Int)),
                    (Demand::Always, EntryLength(0))
                ]
            )
        );
        assert_eq!(first.regions.len(), 2);
        for (i, region) in first.regions.iter().enumerate() {
            assert_eq!(region.slot, 0);
            assert_eq!(region.lo, Parameter(1, Int));
            assert_eq!(
                region.hi,
                Apply(
                    "+",
                    Int,
                    vec![
                        (Demand::Always, Parameter(1, Int)),
                        (Demand::Always, Integer("1".into()))
                    ]
                )
            );
            let kind = match region.access {
                Writes => "writes",
                Initializes => "initializes",
                Reads => panic!(),
            };
            assert_eq!(
                rows[0].rule().unwrap()["predicate"]["outcome_effect"]["clauses"][i][kind]
                    ["parameter"],
                "dst"
            );
        }
        assert!(inspected.blocks[1].regions.is_empty());
        assert_eq!(inspected.blocks[1].position, 1);
        let Inspection::Unsupported { canonical_rules } = inspected.effects;
        assert_eq!(canonical_rules.len(), 2);
        assert!(matches!(
            &inspected.ensures[..],
            [
                (2, Postcondition::Pure(_)),
                (3, Postcondition::Pure(_)),
                (4, Postcondition::ExitEquality { .. })
            ]
        ));
        assert_eq!(
            inspected.ensures[2].1,
            Postcondition::ExitEquality {
                unless: Some(Apply(
                    ">=",
                    Bool,
                    vec![
                        (Demand::Always, Parameter(1, Int)),
                        (Demand::Always, EntryLength(0))
                    ]
                )),
                observation: Observation {
                    phase: Phase::Exit,
                    slot: 0,
                    element: ScalarType::U8,
                    index: Parameter(1, Int)
                },
                expected: Parameter(2, Int),
            }
        );
        assert!(inspect_staged(&manifest(), &sig, PARENT, &rows[2..4]).is_ok());
        assert!(inspect_staged(&manifest(), &sig, PARENT, &rows[2..]).is_err());
        assert!(inspect_staged(&manifest(), &sig, &"f".repeat(64), &rows).is_err());
    }

    #[test]
    fn reordered_entry_slots_result_and_guard_demand() {
        let sig = llmlang_spg::parse_function_signature(
            &manifest(),
            r#"(post_at: U8, other: "&mut [U8]", data: "&[U8]", flag: Bool) -> USize"#,
        )
        .unwrap();
        let mut rows = stage(PARENT, &sig, &[], &[Block(Success, "True", &[])]).unwrap();
        rows.push(ensures("(post_at(data, result)) == post_at"));
        rows.push(ensures(
            "(flag and result < len(other)) or (post_at(data, result) == post_at)",
        ));
        let inspected = inspect_staged(&manifest(), &sig, PARENT, &rows).unwrap();
        assert_eq!(
            inspected.ensures[0].1,
            Postcondition::ExitEquality {
                unless: None,
                observation: Observation {
                    phase: Phase::Exit,
                    slot: 2,
                    element: ScalarType::U8,
                    index: Result(Int)
                },
                expected: Parameter(0, Int)
            }
        );
        let Postcondition::ExitEquality {
            unless: Some(Apply("and", Bool, args)),
            ..
        } = &inspected.ensures[1].1
        else {
            panic!()
        };
        assert_eq!(args[0], (Demand::Always, Parameter(3, Bool)));
        assert_eq!(args[1].0, Demand::IfPrevious(true));
    }

    #[test]
    fn projection_call_must_fill_the_left_operand() {
        let sig = signature();
        let inspect = |source: &str| {
            let mut rules = stage(PARENT, &sig, &[], &[Block(Success, "True", &[])]).unwrap();
            rules.push(ensures(source));
            inspect_staged(&manifest(), &sig, PARENT, &rules)
        };
        for source in [
            "post_at(dst, prefix) + (1) == byte",
            "post_at(dst, prefix) + len(dst) == byte",
            "True or post_at(dst, prefix) + (1) == byte",
        ] {
            assert_eq!(
                inspect(source).unwrap_err().code,
                "UnsupportedProfile",
                "{source}"
            );
        }
        assert_eq!(
            inspect("post_at(dst, True) == byte").unwrap_err().code,
            "ValidationFailed"
        );
        for (source, index) in [
            (
                "post_at(dst, (prefix + 1)) == byte",
                Apply(
                    "+",
                    Int,
                    vec![
                        (Demand::Always, Parameter(1, Int)),
                        (Demand::Always, Integer("1".into())),
                    ],
                ),
            ),
            ("(post_at(dst, prefix)) == byte", Parameter(1, Int)),
        ] {
            let inspected = inspect(source).unwrap();
            let Postcondition::ExitEquality { observation, .. } = &inspected.ensures[0].1 else {
                panic!("{source}");
            };
            assert_eq!(observation.index, index, "{source}");
        }
    }

    #[test]
    fn invalid_even_when_the_exit_is_not_demanded() {
        let sig = signature();
        let check = |row| {
            let mut rules = stage(PARENT, &sig, &[], &[Block(Success, "True", &[])]).unwrap();
            rules.push(row);
            inspect_staged(&manifest(), &sig, PARENT, &rules)
                .unwrap_err()
                .code
        };
        for source in [
            "True or post_at(dst, False) == byte",
            "True or post_at(dst, prefix) == False",
            "True or post_at(byte, prefix) == byte",
            "True or post_at(missing, prefix) == byte",
            "byte or post_at(dst, prefix) == byte",
            "post_at(dst, prefix) == unknown",
        ] {
            assert_eq!(check(ensures(source)), "ValidationFailed", "{source}");
        }
        for source in [
            "post_at(dst, prefix) == byte or prefix >= len(dst)",
            "byte == post_at(dst, prefix)",
            "post_at(dst, prefix) != byte",
            "post_at(dst, post_at(dst, 0)) == byte",
        ] {
            assert_eq!(check(ensures(source)), "UnsupportedProfile", "{source}");
        }
        let exit = "True or post_at(dst, prefix) == byte";
        assert!(inspect_staged(&manifest(), &sig, PARENT, &[ensures(exit)]).is_err());
        assert_eq!(
            check(staged(json!({"kind":"requires","predicate":exit}))),
            "ValidationFailed"
        );
        let mut wrong = sig.clone();
        wrong.typed["parameters"][0]["type"] = json!("&mut [U16]");
        let rows = [
            staged(
                json!({"kind":"outcome_effect","predicate":{"outcome_effect":{"value":true,"guard":"True","clauses":[]}}}),
            ),
            ensures(exit),
        ];
        assert!(inspect_staged(&manifest(), &wrong, PARENT, &rows).is_err());
    }

    #[test]
    fn opaque_transport_cannot_smuggle_exit_terms_into_other_sites() {
        let sig = signature();
        let exit = "post_at(dst, prefix) == byte";
        let block = |guard: &str, lo: &str| {
            staged(
                json!({"kind":"outcome_effect","predicate":{"outcome_effect":{
                    "value":true,"guard":guard,"clauses":[{"writes":{"parameter":"dst","lo":lo,"hi":"prefix + 1"}}]
                }}}),
            )
        };
        for effect in [block(exit, "prefix"), block("True", "post_at(dst, 0)")] {
            assert!(inspect_staged(&manifest(), &sig, PARENT, &[effect, ensures(exit)]).is_err());
        }
        let err = staged(json!({"kind":"error_declaration","error_label":"E"}));
        let guard = staged(json!({"kind":"error_guard","error_label":"E","predicate":exit}));
        assert!(inspect_staged(&manifest(), &sig, PARENT, &[err, guard]).is_err());
    }
}
