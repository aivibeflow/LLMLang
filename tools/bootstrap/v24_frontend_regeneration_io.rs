// Additional public stdin route for the captured producer. The policy
// module checks package selection and extracts the authenticated source.
fn main() -> std::process::ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_none_or(|argument| argument != "project-v24-front-end-policy") {
        return original_main();
    }
    let mut frame = Vec::new();
    if std::io::stdin().take(16_385).read_to_end(&mut frame).is_err() {
        return 2.into();
    }
    let mut digest = [0; 32];
    if !llmlang_native::authenticated_sha256(&frame, &mut digest) {
        return 2.into();
    }
    let mut input = TRUSTED_ROUTE_GATE.to_vec();
    let Ok(count) = u32::try_from(args.len()) else { return 2.into() };
    input.extend_from_slice(&count.to_le_bytes());
    for argument in &args {
        let bytes = argument.as_encoded_bytes();
        let Ok(size) = u32::try_from(bytes.len()) else { return 2.into() };
        input.extend_from_slice(&size.to_le_bytes());
        input.extend_from_slice(bytes);
    }
    input.extend_from_slice(&digest);
    input.extend_from_slice(&frame);

    let accepted = front_end_policy_gate::admit(&input);
    if accepted.is_empty() {
        return 1.into();
    }
    // The admitted envelope starts with the signature length, then the
    // signature bytes and the source. Stdin framing remains in LLMLang.
    let Some((header, rest)) = accepted.split_at_checked(4) else { return 1.into() };
    let width = u32::from_le_bytes(header.try_into().expect("checked four bytes")) as usize;
    let Some((signature, body)) = rest.split_at_checked(width) else { return 1.into() };
    let rust = lower_authenticated_source(body, signature);
    if rust.is_empty() {
        return 1.into();
    }
    match std::io::stdout().lock().write_all(&rust) {
        Ok(()) => 0.into(),
        Err(_) => 2.into(),
    }
}
