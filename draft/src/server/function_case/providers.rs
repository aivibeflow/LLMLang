//! Resolve each mixed call to the complete set of required case jobs.
//! Only an already checked theorem can be used in another theorem.
use super::*;

pub(super) struct Plan {
    pub order: Vec<usize>,
    pub inputs: Vec<Vec<usize>>,
}

pub(super) fn plan(jobs: &[Value], functions: &Map<String, Value>) -> Result<Plan> {
    let mut required = BTreeMap::<_, Vec<_>>::new();
    for (i, job) in jobs
        .iter()
        .enumerate()
        .filter(|(_, j)| j["role"] == "required")
    {
        let key = (
            text(&job["context"]["caller_impl_hash"])?,
            text(&job["implementation_hash"])?,
            text(&job["contract_hash"])?,
        );
        required.entry(key).or_default().push(i);
    }
    let mut inputs = vec![Vec::new(); jobs.len()];
    let mut consumers = vec![Vec::new(); jobs.len()];
    let mut order = Vec::new();
    for (i, job) in jobs.iter().enumerate() {
        let f = &functions[text(&job["alias"])?];
        if let Some(calls) = f["record_case"].get("calls") {
            for call in list(calls)? {
                let key = (
                    text(&job["implementation_hash"])?,
                    text(&call[0])?,
                    text(&call[1])?,
                );
                for &provider in required
                    .get(&key)
                    .ok_or_else(|| validation("missing required mixed function_case proof"))?
                {
                    inputs[i].push(provider);
                    consumers[provider].push(i);
                }
            }
        }
        if inputs[i].is_empty() {
            order.push(i);
        }
    }
    let mut remaining: Vec<_> = inputs.iter().map(Vec::len).collect();
    let mut next = 0;
    while let Some(&provider) = order.get(next) {
        next += 1;
        for &i in &consumers[provider] {
            remaining[i] -= 1;
            if remaining[i] == 0 {
                order.push(i);
            }
        }
    }
    if order.len() != jobs.len() {
        return Err(validation("cyclic mixed function_case dependencies"));
    }
    Ok(Plan { order, inputs })
}

pub(super) fn checked(inputs: &[usize], results: &[Value]) -> Result<Option<Vec<Value>>> {
    let mut dependencies = Vec::new();
    for &index in inputs {
        let row = &results[index];
        if row["status"] != "VERIFIED" {
            return Ok(None);
        }
        // The query includes this provider's own checked dependencies.
        // Do not bind to volatile evidence such as cache hits or solver time.
        dependencies.push(
            json!({"callee":row["implementation_hash"], "contract_hash":row["contract_hash"],
            "rule_hash":row["rule_hash"],"summary":text(&row["query_hash"])?}),
        );
    }
    Ok(Some(dependencies))
}
