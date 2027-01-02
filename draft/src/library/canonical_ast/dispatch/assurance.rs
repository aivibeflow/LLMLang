//! Normal-exit and four-member dispatch obligations over checked postorder
//! instructions. The guards on files and index contents may fail arbitrarily.
//! A child status is universally quantified, never assumed to be successful.
use super::super::byte_program::refusal::scalar_rule;
use super::*;

mod output;
mod selection;
const SELECT: &str = "selected_record_writes()";
const OUTPUT: &str = "command_output_bytes()";
const COMMAND: &str = "command_exit_status()";
const LAUNCH: &str = "bundle_iteration_status()";

pub fn admitted(contract: &str, launch: bool) -> bool {
    contract == open::open_contract()
        || if launch {
            scalar_rule(contract) == Some(LAUNCH)
        } else {
            matches!(scalar_rule(contract), Some(COMMAND | OUTPUT | SELECT))
        }
}

#[derive(Clone, Copy)]
struct Node<'a>(&'a [Step], usize, &'a Roles);

fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid("unsupported dispatch proof shape"))
    }
}

impl<'a> Node<'a> {
    fn op(self) -> &'a Op {
        &self.0[self.1].2
    }
    fn args(self) -> Result<Vec<Self>> {
        let start = self.0[self.1].0;
        let mut end = self.1;
        let mut args = Vec::new();
        while end > start {
            let child = Self(self.0, end - 1, self.2);
            args.push(child);
            let next = self.0[end - 1].0;
            require(next >= start && next < end)?;
            end = next;
        }
        args.reverse();
        Ok(args)
    }
    fn one(self) -> Result<Self> {
        let [x] = *self.args()?.as_slice() else {
            return Err(bad());
        };
        Ok(x)
    }
    fn value(self) -> Result<Self> {
        if matches!(self.op(), Op::Block | Op::Window(false, false, false)) {
            self.one()?.value()
        } else {
            Ok(self)
        }
    }
    fn slot(self) -> Result<usize> {
        match self.value()?.op() {
            Op::Slot(i) => Ok(*i),
            _ => Err(bad()),
        }
    }
    fn local(self) -> Result<usize> {
        match self.op() {
            Op::Local(i, _) => Ok(*i),
            _ => Err(bad()),
        }
    }
    fn literal(self) -> Result<&'a [u8]> {
        match self.value()?.op() {
            Op::Literal(v) => Ok(v),
            _ => Err(bad()),
        }
    }
    fn number(self) -> Result<u64> {
        match self.value()?.op() {
            Op::Number(v) => Ok(*v),
            _ => Err(bad()),
        }
    }
    fn result(self) -> Result<Self> {
        let x = self.value()?;
        require(matches!(x.op(), Op::Return))?;
        x.one()
    }
    fn at(self, id: usize) -> Result<Self> {
        let x = self.value()?;
        let [a, b] = *x.args()?.as_slice() else {
            return Err(bad());
        };
        require(matches!(x.op(), Op::At) && a.slot()? == id)?;
        Ok(b)
    }
    fn term(self, vars: &[(usize, &str)]) -> Result<String> {
        let x = self.value()?;
        Ok(match x.op() {
            Op::Number(n) => n.to_string(),
            Op::Slot(i) => vars
                .iter()
                .find(|(j, _)| i == j)
                .ok_or_else(bad)?
                .1
                .to_string(),
            Op::Unary => format!("(not {})", x.one()?.term(vars)?),
            Op::Binary(op) => {
                let [a, b] = *x.args()?.as_slice() else {
                    return Err(bad());
                };
                let op = match op.as_str() {
                    "==" => "=",
                    "!=" => "distinct",
                    "&&" => "and",
                    "||" => "or",
                    "<" | ">" | "<=" | ">=" | "+" => op,
                    _ => return Err(bad()),
                };
                format!("({op} {} {})", a.term(vars)?, b.term(vars)?)
            }
            Op::Branch => {
                let [c, a, b] = *x.args()?.as_slice() else {
                    return Err(bad());
                };
                format!(
                    "(ite {} {} {})",
                    c.term(vars)?,
                    a.term(vars)?,
                    b.term(vars)?
                )
            }
            _ => return Err(bad()),
        })
    }
    fn eq_literal(self, id: usize, expected: &[u8]) -> Result<()> {
        let [a, b] = *self.args()?.as_slice() else {
            return Err(bad());
        };
        require(
            matches!(self.op(),Op::Binary(op) if op=="==")
                && a.slot()? == id
                && b.literal()? == expected,
        )
    }
}

/// All external rows that the dispatch condition renderer may inspect.
/// Keep the map private so the caller cannot substitute a different provider
/// for a direct pin. Imported requirements are in the canonical program itself.
#[derive(Serialize)]
struct Providers<'a>(BTreeMap<String, &'a Value>);

#[derive(Serialize)]
pub struct ConditionInput<'a> {
    ast: &'a Value,
    rule: &'a str,
    providers: Providers<'a>,
}

impl<'a> ConditionInput<'a> {
    pub fn resolve(package: &'a crate::Package, ast: &'a Value, rule: &'a str) -> Result<Self> {
        let mut functions = BTreeMap::new();
        let direct: Vec<ScalarReference> = serde_json::from_value(ast["body"]["direct"].clone())?;
        for pin in direct {
            let ScalarReference::RecordDirect { reference, .. } = pin else {
                return Err(bad());
            };
            let id = reference.impl_hash;
            let row = package.tables["functions"].get(&id).ok_or_else(bad)?;
            functions.insert(id, row);
        }
        Ok(Self {
            ast,
            rule,
            providers: Providers(functions),
        })
    }

    pub fn render(&self) -> Result<String> {
        render(&self.providers, self.ast, self.rule)
    }
}

pub fn conditions(package: &crate::Package, ast: &Value, rule: &str) -> Result<String> {
    ConditionInput::resolve(package, ast, rule)?.render()
}

fn render(providers: &Providers<'_>, ast: &Value, rule: &str) -> Result<String> {
    let (_, _, imports) = decode_roles(ast)?;
    let p: Program = serde_json::from_value(ast["body"].clone())?;
    require(if p.launch {
        rule == LAUNCH
    } else {
        matches!(rule, COMMAND | OUTPUT | SELECT)
    })?;
    let root = Node(&p.steps, p.steps.len() - 1, &imports);
    if p.launch {
        launch(providers, root)
    } else {
        command(providers, root, rule)
    }
}

fn command(providers: &Providers<'_>, root: Node<'_>, rule: &str) -> Result<String> {
    require(root.0[root.1].1 == Never)?;
    let export = *root.args()?.get(1).ok_or_else(bad)?;
    let flag = export.local()?;
    require(matches!(export.op(), Op::Local(_, false)))?;
    export.one()?.eq_literal(1, b"selected-fields")?;
    let mut bad_exit = vec![];
    if rule != COMMAND {
        output::check(providers, root, rule == SELECT, &mut bad_exit)?;
    }
    let mut writes = 0;
    for (i, Step(_, _, op)) in root.0.iter().enumerate() {
        let node = Node(root.0, i, root.2);
        match op {
            Op::Assign(i, _) if *i == flag => return Err(bad()),
            Op::Return => {
                let ret = node.one()?;
                match ret.op() {
                    Op::Number(n) => bad_exit.push(format!("(> {n} 2)")),
                    Op::Branch => bad_exit.push(format!(
                        "(distinct {} (ite export 1 2))",
                        ret.term(&[(flag, "export")])?
                    )),
                    Op::Direct(pin) => {
                        let row = providers.0.get(pin).ok_or_else(bad)?;
                        let body = &row["canonical_body"];
                        require(
                            super::super::file_buffer::decode(body)?.0
                                == super::super::file_buffer::WRITE,
                        )?;
                        let action = &body["body"]["action"];
                        let success = action["success"].as_u64().ok_or_else(bad)?;
                        let failure = action["failure"].as_u64().ok_or_else(bad)?;
                        bad_exit.push(format!(
                            "(or (distinct {success} 0) (distinct {failure} 2))"
                        ));
                    }
                    _ => return Err(bad()),
                }
            }
            Op::Match => {
                let args = node.args()?;
                if matches!(args.first().map(|x|x.op()),Some(Op::Import(name)) if root.2.get(name) == Some(&Role::Io(IoOp::WriteAll)))
                {
                    let [_, ok, err] = *args.as_slice() else {
                        return Err(bad());
                    };
                    require(
                        matches!(ok.op(),Op::Arm(s) if s=="Ok (())")
                            && matches!(err.op(),Op::Arm(s) if s=="Err (_)"),
                    )?;
                    let ok = ok.one()?.result()?.number()?;
                    let err = err.one()?.result()?.term(&[(flag, "export")])?;
                    bad_exit.push(format!(
                        "(or (distinct {ok} 0) (distinct {err} (ite export 1 2)))"
                    ));
                    writes += 1;
                }
            }
            _ => (),
        }
    }
    require(
        writes > 0
            && root
                .0
                .iter()
                .filter(|s| matches!(&s.2,Op::Import(n) if root.2.get(n) == Some(&Role::Io(IoOp::WriteAll))))
                .count()
                == writes,
    )?;
    Ok(format!(
        "(declare-const export Bool)\n(assert (or {}))\n",
        bad_exit.join(" ")
    ))
}

fn member_name(bytes: &[u8]) -> Result<&str> {
    let name = std::str::from_utf8(bytes).map_err(|_| bad())?;
    require(
        name.split('.')
            .all(|part| syn::parse_str::<syn::Ident>(part).is_ok_and(|ident| ident == part)),
    )?;
    Ok(name)
}

fn launch(providers: &Providers<'_>, root: Node<'_>) -> Result<String> {
    let top = root.args()?;
    let [argc, catalog, export, bundle, tail @ ..] = top.as_slice() else {
        return Err(bad());
    };
    require(matches!(argc.one()?.op(), Op::Length) && argc.one()?.one()?.slot()? == 0)?;
    let mode = export.local()?;
    for (local, count, name) in [
        (catalog, 2, b"catalog".as_slice()),
        (export, 7, b"bundle-fields".as_slice()),
    ] {
        let condition = local.one()?;
        let [n, b] = *condition.args()?.as_slice() else {
            return Err(bad());
        };
        let [arg, val] = *b.args()?.as_slice() else {
            return Err(bad());
        };
        require(
            matches!(condition.op(),Op::Binary(op) if op=="&&")
                && matches!(b.op(),Op::Binary(op) if op=="==")
                && n.term(&[(argc.local()?, "argc")])? == format!("(= argc {count})")
                && arg.at(0)?.number()? == 0
                && val.literal()? == name,
        )?;
    }
    let [trigger, block] = *bundle.args()?.as_slice() else {
        return Err(bad());
    };
    require(
        matches!(bundle.op(), Op::Branch)
            && trigger.term(&[(mode, "export"), (catalog.local()?, "catalog")])?
                == "(or catalog export)",
    )?;
    let parts = block.args()?;
    let [_, root_id, selection, choose, .., catalog_check, names, versions, paths, ids, init, cycle, done] =
        parts.as_slice()
    else {
        return Err(bad());
    };
    let selected = selection.local()?;
    require(selection.one()?.number()? == 0 && matches!(block.op(), Op::Block))?;
    let step = init.local()?;
    let [only_export, branches] = *choose.args()?.as_slice() else {
        return Err(bad());
    };
    let [_, set] = *branches.args()?.as_slice() else {
        return Err(bad());
    };
    require(
        only_export.slot()? == mode
            && matches!(choose.op(), Op::Branch)
            && matches!(set.op(),Op::Assign(i,false) if *i==selected),
    )?;
    let cases = set.one()?;
    let arms = cases.args()?;
    require(matches!(cases.op(), Op::Match) && arms.len() == 6 && arms[0].at(0)?.number()? == 3)?;
    // The iteration lemma ranges over four distinct positions. Bind their
    // selectors to the actual names, paths and snapshot IDs in the program.
    for node in [names, versions, paths, ids] {
        require(matches!(node.one()?.op(), Op::List(4)))?;
    }
    let labels = names.one()?.args()?;
    let dirs = paths.one()?.args()?;
    let pins = ids.one()?.args()?;
    require(labels.len() == 4 && dirs.len() == 4 && pins.len() == 4)?;
    let mut names = BTreeSet::new();
    let mut members = Vec::new();
    for (i, label) in labels.iter().enumerate() {
        let name = member_name(label.literal()?)?;
        require(
            names.insert(name)
                && matches!(arms[i+1].op(),Op::Arm(s) if s==&format!("b\"{name}\""))
                && arms[i + 1].one()?.number()? == i as u64
                && dirs[i].literal()? == format!("/{name}").as_bytes(),
        )?;
        if i < 3 {
            let pin = std::str::from_utf8(pins[i].literal()?).map_err(|_| bad())?;
            crate::check_hash(pin)?;
            members.push((name, pin));
        } else {
            let (guard, fail) = catalog_check.pair()?;
            let (_, rejected) = guard.pair()?;
            let call = rejected.one()?;
            let Op::Direct(pin) = call.op() else {
                return Err(bad());
            };
            let (_, snapshot) = call.pair()?;
            require(
                matches!(catalog_check.op(), Op::Branch)
                    && matches!(guard.op(), Op::Binary(op) if op == "||")
                    && matches!(rejected.op(), Op::Unary)
                    && fail.result()?.number()? == 1
                    && pins[i].slot()? == root_id.local()?
                    && snapshot.slot()? == root_id.local()?
                    && super::super::byte_program::refusal::bundle_members_match(
                        providers.0.get(pin).ok_or_else(bad)?,
                        name,
                        &members,
                    )?,
            )?;
        }
    }
    require(
        matches!(arms[5].op(),Op::Arm(s) if s=="_") && arms[5].one()?.result()?.number()? == 1,
    )?;
    let [test, body] = *cycle.args()?.as_slice() else {
        return Err(bad());
    };
    require(matches!(cycle.op(), Op::While) && done.result()?.number()? == 0)?;
    let body_args = body.args()?;
    let [position, directory, middle @ .., last, kind, status, error, increment] =
        body_args.as_slice()
    else {
        return Err(bad());
    };
    let vars = [
        (step, "step"),
        (selected, "selected"),
        (mode, "export"),
        (status.local()?, "status"),
    ];
    let pos = position.one()?.term(&vars)?;
    let pos_id = position.local()?;
    let limit = test.term(&vars)?;
    let start = init.one()?.number()?;
    let delta = increment.one()?.number()?;
    require(matches!(increment.op(),Op::Assign(i,true) if *i==step))?;
    // Member validation is allowed to terminate early with status 1 or 2.
    // No other path may alter progress or skip to another iteration.
    for node in middle {
        match node.op() {
            Op::Local(..) => (),
            Op::Branch => {
                let [_, fail] = *node.args()?.as_slice() else {
                    return Err(bad());
                };
                require(matches!(fail.result()?.number()?, 1 | 2))?;
            }
            _ => return Err(bad()),
        }
    }
    let dir = directory.one()?;
    let [base, suffix] = *dir.args()?.as_slice() else {
        return Err(bad());
    };
    let Op::Direct(join) = dir.op() else {
        return Err(bad());
    };
    let target = providers.0.get(join).ok_or_else(bad)?;
    require(
        scalar_rule(target["provided_contract_hash"].as_str().ok_or_else(bad)?)
            == Some("concat_bytes(arg0, arg1)")
            && base.at(0)?.number()? == 1
            && suffix.at(paths.local()?)?.slot()? == pos_id,
    )?;
    let [when, then] = *last.args()?.as_slice() else {
        return Err(bad());
    };
    let terminal = then.result()?;
    let regular = status.one()?;
    let Op::Direct(command) = regular.op() else {
        return Err(bad());
    };
    ordinary(tail, argc.local()?, command)?;
    let target = providers.0.get(command).ok_or_else(bad)?;
    require(
        matches!(
            scalar_rule(target["provided_contract_hash"].as_str().ok_or_else(bad)?),
            Some(COMMAND | OUTPUT | SELECT)
        ) && matches!(terminal.op(),Op::Direct(pin) if pin==command)
            && matches!(last.op(), Op::Branch),
    )?;
    let [arity, action, path, empty, k, c, id, sig] = *terminal.args()?.as_slice() else {
        return Err(bad());
    };
    require(
        arity.number()? == 7
            && action.literal()? == b"implementation-fields"
            && path.slot()? == directory.local()?
            && empty.literal()?.is_empty()
            && k.at(0)?.number()? == 4
            && c.at(0)?.number()? == 5
            && id.at(ids.local()?)?.slot()? == pos_id
            && sig.at(0)?.number()? == 6,
    )?;
    let [choice, a, b] = *kind.one()?.args()?.as_slice() else {
        return Err(bad());
    };
    require(
        matches!(kind.one()?.op(), Op::Branch)
            && choice.slot()? == mode
            && a.literal()? == b"bundle-snapshot"
            && b.literal()? == b"snapshot",
    )?;
    let regular_args = regular.args()?;
    let [arity, action, path, id, rest @ ..] = regular_args.as_slice() else {
        return Err(bad());
    };
    require(
        arity.number()? == 3
            && action.slot()? == kind.local()?
            && path.slot()? == directory.local()?
            && id.at(ids.local()?)?.slot()? == pos_id
            && rest.len() == 4,
    )?;
    for r in rest {
        require(r.literal()?.is_empty())?
    }
    let [check, stop] = *error.args()?.as_slice() else {
        return Err(bad());
    };
    require(matches!(error.op(), Op::Branch))?;
    let bundle_steps = root.0[block.1].0..=block.1;
    let exits = [then.value()?.1, stop.value()?.1, done.value()?.1];
    let mut calls = 0;
    for (i, Step(_, _, op)) in root.0.iter().enumerate() {
        match op {
            Op::Assign(..) => require(i == set.1 || i == increment.1)?,
            Op::While => require(i == cycle.1)?,
            Op::Break | Op::Continue | Op::Loop => return Err(bad()),
            Op::Return if bundle_steps.contains(&i) && !exits.contains(&i) => {
                require(matches!(Node(root.0, i, root.2).result()?.number()?, 1 | 2))?;
            }
            Op::Direct(pin) if bundle_steps.contains(&i) => {
                let other = providers.0.get(pin).ok_or_else(bad)?;
                if other["canonical_body"]["body"]["kind"] == KIND {
                    require(pin == command)?;
                    require(i == terminal.1 || i == regular.1)?;
                    calls += 1;
                }
            }
            _ => (),
        }
    }
    require(calls == 2)?;
    let finish = when.term(&vars)?;
    let fail = check.term(&vars)?;
    let ret = stop.result()?.term(&vars)?;
    Ok(format!("(declare-const export Bool)
(declare-const selected Int)
(declare-const step Int)
(declare-const status Int)
(assert (and (<= 0 selected 3) (<= 0 step 4)))
(define-fun member ((i Int)) Int (ite export (ite (= i 3) selected (ite (< i selected) i (+ i 1))) i))
(assert (or (distinct {start} 0) (distinct {limit} (< step 4))
 (and (< step 4) (or (distinct {delta} 1) (not (<= 0 {pos} 3))
 (distinct {pos} (member step))
 (distinct {finish} (and export (= step 3)))
 (distinct {fail} (distinct status 0)) (and {fail} (distinct {ret} status))))
 (not (distinct (member 0) (member 1) (member 2) (member 3)))))
"))
}

// Seven guarded slices, substituting empty for missing arguments.
// Only selected-fields permutes the final keys.
fn ordinary(tail: &[Node<'_>], argc: usize, command: &str) -> Result<()> {
    let [fields @ .., reserved, selected, call] = tail else {
        return Err(bad());
    };
    require(fields.len() == 7)?;
    let mut slots = vec![argc];
    for (i, field) in fields.iter().enumerate() {
        let choose = field.one()?;
        let [guard, yes, no] = *choose.args()?.as_slice() else {
            return Err(bad());
        };
        require(
            matches!(choose.op(), Op::Branch)
                && guard.term(&[(argc, "argc")])? == format!("(> argc {i})")
                && yes.at(0)?.number()? == i as u64
                && no.literal()?.is_empty(),
        )?;
        slots.push(field.local()?);
    }
    let [cond, fail] = *reserved.args()?.as_slice() else {
        return Err(bad());
    };
    let [a, b] = *cond.args()?.as_slice() else {
        return Err(bad());
    };
    require(
        matches!(reserved.op(), Op::Branch)
            && matches!(cond.op(),Op::Binary(op) if op=="||")
            && fail.result()?.number()? == 1,
    )?;
    a.eq_literal(slots[1], b"implementation-fields")?;
    b.eq_literal(slots[1], b"bundle-snapshot")?;
    let [when, pass] = *selected.args()?.as_slice() else {
        return Err(bad());
    };
    require(matches!(selected.op(), Op::Branch))?;
    when.eq_literal(slots[1], b"selected-fields")?;
    for (node, order) in [
        (*call, [0, 1, 2, 3, 4, 5, 6, 7]),
        (pass.result()?, [0, 1, 2, 3, 5, 6, 4, 7]),
    ] {
        require(matches!(node.op(),Op::Direct(pin) if pin==command))?;
        let args = node.args()?;
        require(args.len() == order.len())?;
        for (arg, index) in args.iter().zip(order) {
            require(arg.slot()? == slots[index])?;
        }
    }
    Ok(())
}

#[test]
fn bundle_iteration_binds_snapshot_ids_to_the_selected_catalog() -> Result<()> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_spg_framing");
    let package = crate::load(
        &path,
        &[crate::CALLABLE_EFFECTS_LANGUAGE_VERSION],
        Default::default(),
    )?;
    let row = package.tables["functions"]
        .values()
        .find(|row| row["provided_contract_hash"].as_str().and_then(scalar_rule) == Some(LAUNCH))
        .ok_or_else(bad)?;
    let ast = &row["canonical_body"];
    conditions(&package, ast, LAUNCH)?;
    let mut changed = ast.clone();
    let mut program: Program = serde_json::from_value(ast["body"].clone())?;
    let mut ids = program
        .steps
        .iter_mut()
        .filter_map(|step| match &mut step.2 {
            Op::Literal(bytes) if bytes.len() == 64 => Some(bytes),
            _ => None,
        });
    let _root = ids.next().ok_or_else(bad)?;
    let pin = ids.next().ok_or_else(bad)?;
    pin[0] = if pin[0] == b'0' { b'1' } else { b'0' };
    changed["body"] = serde_json::to_value(program)?;
    assert!(conditions(&package, &changed, LAUNCH).is_err());
    Ok(())
}
