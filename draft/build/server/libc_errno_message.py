"""Author the ordinary libc diagnostic for a signed Linux ABI result."""


ERRNO_MESSAGE_SIGNATURE = "(errno: AbiResult) -> ByteVec"
ERRNO_MESSAGE_CONTRACT = "formats_errno_diagnostic(errno)"
ERRNO_MESSAGE_BODY = r'''{
    let prefix = &b"Error: Kernel(Errno("[..];
    let suffix = &b"))\n"[..];
    let sign = if errno < 0 { &b"-"[..] } else { &b""[..] };
    let magnitude = stdlib::unsigned_abs(errno as I64);
    let mut buffer = [0u8; 20];
    let start = stdlib::write_decimal_digits(&mut buffer, stdlib::decimal_digits(magnitude));
    let digits = &buffer[start..];
    let length = slice::len(prefix) + slice::len(sign) + slice::len(digits) + slice::len(suffix);
    let mut output: Allocation<U8> = allocation::values(length);
    if !stdlib::append_bytes(&mut output, prefix) { builtin::trap(); }
    if !stdlib::append_bytes(&mut output, sign) { builtin::trap(); }
    if !stdlib::append_bytes(&mut output, digits) { builtin::trap(); }
    if !stdlib::append_bytes(&mut output, suffix) { builtin::trap(); }
    allocation::into_values(output)
}'''


def errno_message_declarations(body=ERRNO_MESSAGE_BODY):
    contract = {"local": "errno_message_contract"}
    target = {"arch": "x86_64", "os": "linux"}
    return [
        {"op": "put_contract", "id": "errno_message_contract", "rules": [
            {"kind": "ensures", "predicate": ERRNO_MESSAGE_CONTRACT},
        ]},
        {"op": "put_function", "id": "errno_message", "signature": ERRNO_MESSAGE_SIGNATURE,
         "canonical_body": body, "provided_contract": contract, **target},
        {"op": "put_interface", "id": "errno_message_api", "name": "libc.errno_message",
         "public_contract": contract},
        {"op": "bind", "interface": {"local": "errno_message_api"},
         "implementation": {"local": "errno_message"}, "expected_implementation": None, **target},
    ]
