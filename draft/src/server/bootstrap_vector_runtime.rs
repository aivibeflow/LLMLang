// Keep the checked callable Result ABI for sealed emitted callers. The selected
// to_vec and extend_from_slice contracts make reservation failure fatal.
// Explicitly fallible Allocation operations use separate entry points.
fn llmlang_bootstrap_vec_copy(input: &[u8]) -> Result<Vec<u8>, ()> {
    let mut output = Vec::new();
    llmlang_bootstrap_vec_append(&mut output, input)?;
    Ok(output)
}

fn llmlang_bootstrap_vec_append(output: &mut Vec<u8>, input: &[u8]) -> Result<(), ()> {
    if output.try_reserve_exact(input.len()).is_err() {
        std::process::abort();
    }
    output.extend_from_slice(input);
    Ok(())
}
