//! Structural observations of validated tail matches. A branch describes normal
//! return assuming its callbacks return. No callback is evaluated or certified.
use super::*;
use canonical::{Expression as E, Pattern, ScalarBody, ScalarCallableForm, Statement as S};

#[derive(Debug, PartialEq, Eq)]
struct Trace {
    parameters: Vec<BodyType>,
    result: BodyType,
    scrutinee: u32,
    branches: Vec<Branch>,
}

#[derive(Debug, PartialEq, Eq)]
struct Branch {
    // Constructor and payload binding refer to Trace::scrutinee. Preserve order.
    pattern: Pattern,
    calls: Vec<Call>,
    returned: Origin,
}

#[derive(Debug, PartialEq, Eq)]
struct Call {
    parameter: u32,
    argument: Origin,
    result: BodyType,
}

#[derive(Debug, PartialEq, Eq)]
enum Origin {
    Parameter(u32),
    Payload(u32),
    CallResult(usize), // index into this branch's ordered events
    None(BodyType),
    Some(Box<Origin>),
}

#[derive(Debug)]
struct Unsupported;

type Observation<T> = std::result::Result<T, Unsupported>;

fn origin(expr: &E, parameters: &[BodyType], payload: Option<u32>, calls: &mut Vec<Call>)
    -> Observation<Origin>
{
    Ok(match expr {
        E::Binding { id } if Some(*id) == payload => Origin::Payload(*id),
        E::Binding { id } if (*id as usize) < parameters.len() => Origin::Parameter(*id),
        E::None { payload } => Origin::None(payload.clone()),
        E::Some { operand } => Origin::Some(Box::new(origin(operand, parameters, payload, calls)?)),
        E::CallbackCall { parameter, arguments } => {
            let [arg] = arguments.as_slice() else { return Err(Unsupported) };
            let Some(BodyType::Callable { result, .. }) = parameters.get(*parameter as usize)
                else { return Err(Unsupported) };
            // Nested invocations in the argument precede this event.
            let argument = origin(arg, parameters, payload, calls)?;
            let index = calls.len();
            calls.push(Call { parameter: *parameter, argument, result: *result.clone() });
            Origin::CallResult(index)
        }
        _ => return Err(Unsupported),
    })
}

fn observe(body: &ScalarBody) -> Observation<Trace> {
    body.validate().map_err(|_| Unsupported)?;
    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
    {
        return Err(Unsupported);
    }
    let [S::Match { scrutinee: E::Binding { id }, temporary: None, arms }] =
        body.statements.as_slice() else { return Err(Unsupported) };
    let mut branches = Vec::new();
    for arm in arms {
        let payload = match &arm.pattern {
            Pattern::Some { payload } | Pattern::Ok { payload } | Pattern::Err { payload } =>
                match payload.as_ref() {
                    Pattern::Binding { id } => Some(*id),
                    Pattern::Wildcard => None,
                    _ => return Err(Unsupported),
                },
            Pattern::None => None,
            _ => return Err(Unsupported),
        };
        let Some((S::Return { value }, prefix)) = arm.statements.split_last()
            else { return Err(Unsupported) };
        let mut calls = Vec::new();
        for statement in prefix {
            let S::Discard { value: call @ E::CallbackCall { .. } } = statement
                else { return Err(Unsupported) };
            origin(call, &body.parameters, payload, &mut calls)?;
        }
        let returned = origin(value, &body.parameters, payload, &mut calls)?;
        branches.push(Branch { pattern: arm.pattern.clone(), calls, returned });
    }
    Ok(Trace {
        parameters: body.parameters.clone(), result: body.result.clone(),
        scrutinee: *id, branches,
    })
}

const CHAIN: &str = "{ match value { Some (item) => other (item) , None => None } }";

fn project(typed: Value, source: &str) -> Result<ScalarBody> {
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    };
    let signature = llmlang_spg::parse_function_signature(
        &manifest, &llmlang_spg::function_signature_text(&typed).unwrap(),
    ).unwrap();
    project_callable_source(&Package::empty(manifest), signature, source)
}

fn chain(source: &str) -> Result<ScalarBody> {
    project(serde_json::json!({
        "type_parameters": ["T", "U"],
        "parameters": [{"name":"value","type":"Option<T>"},
                       {"name":"other","type":"Callable<T,Option<U>>"}],
        "result":"Option<U>",
    }), source)
}

#[test]
fn option_callback_tracks_payload_and_return() {
    let body = chain(CHAIN).unwrap();
    assert_eq!(body.body_hash().unwrap(),
        "6326f4db6a01940a081e3b67a29c56cf8a2f5fecf1de6d487f782c57489483e1");
    let trace = observe(&body).unwrap();
    assert_eq!(trace, observe(&chain(&CHAIN.replace("item", "payload")).unwrap()).unwrap());
    assert_eq!(trace.scrutinee, 0);
    let [hit, miss] = trace.branches.as_slice() else { panic!() };
    assert_eq!(hit.pattern, Pattern::Some { payload: Box::new(Pattern::Binding { id: 2 }) });
    assert_eq!(hit.calls, [Call {
        parameter: 1, argument: Origin::Payload(2), result: body.result.clone(),
    }]);
    assert_eq!(hit.returned, Origin::CallResult(0));
    assert_eq!(miss.pattern, Pattern::None);
    assert!(miss.calls.is_empty());
    let BodyType::Option(inner) = body.result else { panic!() };
    assert_eq!(miss.returned, Origin::None(*inner));
}

#[test]
fn omitted_call_wrong_argument_and_reordered_arms() {
    let body = chain(CHAIN).unwrap();
    let trace = observe(&body).unwrap();
    let omitted = chain(&CHAIN.replace("other (item)", "None")).unwrap();
    let changed = observe(&omitted).unwrap();
    assert!(changed.branches[0].calls.is_empty());
    assert_ne!(trace, changed);
    assert!(chain(&CHAIN.replace("other (item)", "other (value)")).is_err());
    assert!(chain("{ match value { None => None, Some(item) => other(item) } }").is_err());
    let mut reversed = body;
    let S::Match { arms, .. } = &mut reversed.statements[0] else { panic!() };
    arms.reverse();
    let other = observe(&reversed).unwrap();
    assert_eq!(other.branches[0], trace.branches[1]);
    assert_eq!(other.branches[1], trace.branches[0]);
}

#[test]
fn stale_argument_binding_is_rejected_before_observation() {
    let mut body = chain(CHAIN).unwrap();
    let S::Match { arms, .. } = &mut body.statements[0] else { panic!() };
    let S::Return { value: E::CallbackCall { arguments, .. } } =
        &mut arms[0].statements[0] else { panic!() };
    arguments[0] = E::Binding { id: 3 };
    assert!(body.validate().is_err());
    assert!(observe(&body).is_err());
}

#[test]
fn discarded_callback_result_is_not_a_forwarded_result() {
    let mut body = chain(CHAIN).unwrap();
    let trace = observe(&body).unwrap();
    let S::Match { arms, .. } = &mut body.statements[0] else { panic!() };
    let S::Return { value } = arms[0].statements.pop().unwrap() else { panic!() };
    arms[0].statements = vec![S::Discard { value }, arms[1].statements[0].clone()];
    let changed = observe(&body).unwrap();
    assert_eq!(trace.branches[0].calls, changed.branches[0].calls);
    assert_eq!(changed.branches[0].returned, trace.branches[1].returned);
    assert_ne!(trace, changed);
}

#[test]
fn result_payload_rewrapped_without_callback() {
    let body = project(serde_json::json!({
        "type_parameters":["T","E"], "parameters":[{"name":"value","type":"Result<T,E>"}],
        "result":"Option<T>",
    }), "{ match value { Ok(item) => Some(item), Err(_) => None } }").unwrap();
    assert_eq!(body.body_hash().unwrap(),
        "6dec79c355349146c4145bcefc83e65e4bf2177fb6c38ee584175fbfcf29b227");
    let trace = observe(&body).unwrap();
    assert!(trace.branches.iter().all(|branch| branch.calls.is_empty()));
    assert_eq!(trace.branches[0].returned, Origin::Some(Box::new(Origin::Payload(1))));
    assert!(matches!(trace.branches[1].pattern, Pattern::Err { .. }));
}
