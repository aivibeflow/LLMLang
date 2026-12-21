// Runtime veneers used by the checked bootstrap Rust target. Neither operation
// enters the vector growth path after its explicit fallible reservation.
fn llmlang_bootstrap_vec_copy(input: &[u8]) -> Result<Vec<u8>, ()> {
    let mut output = Vec::new();
    llmlang_bootstrap_vec_append(&mut output, input)?;
    Ok(output)
}

fn llmlang_bootstrap_vec_append(output: &mut Vec<u8>, input: &[u8]) -> Result<(), ()> {
    output.try_reserve_exact(input.len()).map_err(|_| ())?;
    output.extend_from_slice(input);
    Ok(())
}
