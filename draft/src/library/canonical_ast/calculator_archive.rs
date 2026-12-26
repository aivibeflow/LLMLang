//! Closed canonical comparison of the archived calculator entry.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "calculator_archive_comparison";
pub const READ_COUNT: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
pub const IO_CAUSE: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";

/// Original implementation, required contract, and source interface when named.
pub const CALLS: [(&str, &str, Option<&str>); 25] = [
    // STDIN
    (
        "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.io.stdin"),
    ),
    // TO_VEC
    (
        "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832",
        "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f",
        Some("stdlib.to_vec"),
    ),
    // READ
    (
        "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc",
        "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907",
        Some("stdlib.io.read"),
    ),
    // POSITION
    (
        "baa3e89b70a86ac98f228b93b8e82fb6749bd227cb96d8673abf85db02b445be",
        "8c957cf72501319d03fc2f7e709890a97477ef8021e1675dfead896e8cb7dd3a",
        Some("stdlib.position"),
    ),
    // APPEND
    (
        "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1",
        "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c",
        Some("stdlib.extend_from_slice"),
    ),
    // SPLIT
    (
        "ca5e3364efc5310a787e901672e3c530960f787d75d6c38e84c7b281feba8265",
        "c9334c0aba3f160263ea4087d1c1c0b6d4a4de6c39a38b3bc6363223d248d76f",
        Some("stdlib.split"),
    ),
    // FILTER
    (
        "1df613ef8e4b093ef64f82da3186cf021b27f7bc5a93f6f278edb41b45b604de",
        "2629c3a9065764439057ade995a0d805ed38edf50e3a9c6c058134b5b360b819",
        Some("stdlib.filter"),
    ),
    // EMPTY
    (
        "eb5fd9f896223fa048c1d00a5560e7980b06ffd81bab97b73d8848331389c58f",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.is_empty"),
    ),
    // NEXT
    (
        "64af36a1ebdac06dde640e795d66d4c77a9a6dfbefd0e891a76a1eaa5c331745",
        "a50b874877e3fe5f0d7090112980498dced352cdd48f15d94584b21677a2064f",
        Some("stdlib.next"),
    ),
    // ZIP
    (
        "59cf0eff4d86cc9cd2f17e852b09ff70aa7dffbfc4b7192397ff3ab6ed92407e",
        "18fa62431b449f6237b5b73563c78a7e0d32da16c4a0238d23b5af8ed11486ac",
        Some("stdlib.zip"),
    ),
    // ITER_MUT
    (
        "13d2cafabf0d197bde35a4148da2caf57fb1d035ecde71a9eaf308c91565ef00",
        "8f6d9460e07f7c2ec4566ef6c9741a238ec484efdd2ee1d5881a1b1f464e8a3c",
        Some("stdlib.iter_mut"),
    ),
    // DIGIT
    (
        "47ab10b8cff94ecf988b54577a39325444b33868d407a5f70ab7ca49c2966e6e",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.is_ascii_digit"),
    ),
    // AND_THEN
    (
        "c3b1e3b6d4e4b61792b0c12a52de47336aab3507a46d044aa6737d2fe7b1636d",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.and_then"),
    ),
    // CHECK_MUL
    (
        "c0440759f7fe6c8a783e09fd80ffe8afdbe0ae6e351648100b8d8b8547320b02",
        "d03005eb596e6eee124d9203729523d61205a19891522f818f03b126834fd1cc",
        Some("stdlib.checked_mul"),
    ),
    // CHECK_SUB
    (
        "b2e22a1bf66f2680bd78c436f2c352f15df7f6f32bffe5a0597fa199d2374436",
        "006f67c5dbb7b1b8523587c5e836698e10683589d10bd2f59a0c90681595ea01",
        Some("stdlib.checked_sub"),
    ),
    // CHECK_ADD
    (
        "6c62e86fad64f5b29a0c3fe524d8161cb1dea4c51f5e35b8cc526052f1de2c85",
        "0b63a74af5ea05181b63f677d87a987abcd3f220149ee950187d2c207932fffe",
        Some("stdlib.checked_add"),
    ),
    // ADD
    (
        "813ce46e06bb9a15e5cc464eca65bd4456bd99b40791ff99204f78b2e3c8b7c2",
        "1bf68eca58a3500bc8086bc2789c7eab25ad102ab971e85fe28cac226a69bbbd",
        None,
    ),
    // SUB
    (
        "fc24b3eb8d8971c995ceabfd812b0bd689281fff33d79bcd510dc161b006f4fd",
        "85beade45e38109ac496e801097ef106eb46ee4c677451c621f940591e03c9b0",
        None,
    ),
    // MUL
    (
        "4cacf0de7c23d67b4f43c467a12d255cb803c01afcb120feff7cae10e0184f62",
        "72ae7df35a9442f5d743e49ed26a0f5c451eac876849af2a09fdc87ae2e12aaf",
        None,
    ),
    // DIV
    (
        "887b517a1eb6a153e11339c608b41b738c021148257b8003ee59ec4311e83a85",
        "4b007f41615113f1b9ccbeb2f62f320c5e9cd4a367b9b6b4b85c52fcc1eba8a4",
        None,
    ),
    // OK
    (
        "0f467c51513bf4048e65f9486d336700bf5cf49ad382b6788d6c016a55cbbff1",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.ok"),
    ),
    // ABS
    (
        "4719134cf3dc6a7625ab516ee7d6f9498906047cff3c9b78d33671aaab4d099a",
        "eea5b395009280156a98d0da9c72acea74ec36aa63b100b049050a65b47c53c3",
        Some("stdlib.unsigned_abs"),
    ),
    // STDOUT
    (
        "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.io.stdout"),
    ),
    // STDERR
    (
        "82b274493d26bc975456543af8c457404b456a1e6054abe95207c58a263c9e65",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.io.stderr"),
    ),
    // WRITE
    (
        "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504",
        "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        Some("stdlib.io.write_all"),
    ),
];

fn expected_calls() -> [DirectCall; 25] {
    CALLS.map(|(implementation, contract, _)| DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: contract.into(),
    })
}

/// Preserve every return branch, data bound and exact original call pin.
pub fn comparison_body(calls: &[DirectCall; 25]) -> Result<Value> {
    if *calls != expected_calls() {
        return Err(invalid("changed archived calculator providers"));
    }
    let [stdin, vector, read, position, append, split, filter, is_empty, next, zip, iter_mut, is_digit, and_then, checked_mul, checked_sub, checked_add, add, sub, mul, div, ok, unsigned_abs, stdout, stderr, write] =
        calls;
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND,
        "target": {"arch":"x86_64","os":"linux"},
        "signature": "() -> ExitStatus",
        "diagnostics": {"invalid":b"invalid input\n","overflow":b"arithmetic overflow\n",
                         "zero_divisor":b"division by zero\n"},
        "read_record": {
            "acquire":stdin, "acquisition_error":"invalid",
            "empty_record":vector, "scratch":{"fill":0,"extent":4096},
            "read":read, "arguments":["exclusive_input","exclusive_scratch"],
            "outcomes":{"bytes":"shared_prefix_of_returned_length","eof":"finish_record",
                        "interrupted":"retry_read","other_error":"invalid"},
            "count_enum":READ_COUNT, "error_enum":IO_CAUSE,
            "first_delimiter":{"find":position,"byte":b'\n',
                               "found":"append_before_delimiter_then_stop","missing":"append_chunk"},
            "append":append, "input_cleanup":"on_leaving_calculate_block"
        },
        "tokens": {"split":split,"separators":[b' ',b'\t',b'\r'],
                   "filter":filter,"filter_predicate":{"negated":is_empty},
                   "pull":next,"ordered_shape":["left","operator","right","none"],
                   "other_shape":"invalid"},
        "operands": {"slots":[0,0],"element":"i64",
            "zip":zip,"mutable_slots":iter_mut,"tokens":["left","right"],
            "positive_prefix":b'+',"negative_prefix":b'-',"empty":is_empty,
            "alphabet":is_digit,"digit_origin":b'0',"radix":10,
            "fold":{"multiply":checked_mul,"continue":and_then,"negative":checked_sub,
                    "otherwise":checked_add,"update":"write_exclusive_operand_slot"},
            "rejection":"invalid"
        },
        "operation": {"operand_order":["left","right"],"add":add,"subtract":sub,
                      "multiply":mul,"divide":div,"unknown":"invalid",
                      "diagnostic":{"DivisionByZero":"zero_divisor","InvalidInput":"invalid",
                                    "otherwise":"overflow"},
                      "success_option":ok},
        "decimal": {"scratch":{"fill":0,"extent":21},"magnitude":unsigned_abs,
                    "tail":b'\n',"step":{"algorithm":"write_backward","radix":10,"digit_origin":b'0',
                    "stop":"zero_after_division"},"negative_prefix":b'-',
                    "success":{"bytes":"decimal_suffix","status":0},
                    "failure":{"bytes":"selected_diagnostic","status":1}},
        "output": {"success_stream":stdout,"failure_stream":stderr,"acquisition_error":1,
                   "write":write,"arguments":["exclusive_stream","shared_output"],
                   "write_success":"return_status","write_failure":1,
                   "cleanup":"owned_output_stream_on_return"}
    }}))
}

/// Project the exact archived syntax before normalizing the closed comparison.
pub fn project(source: &str, calls: &[DirectCall; 25]) -> Result<Value> {
    let read_count = quote::format_ident!("Constant_{READ_COUNT}");
    let cause = quote::format_ident!("Constant_{IO_CAUSE}");
    let (add_impl, add, _) = CALLS[16];
    let (sub_impl, sub, _) = CALLS[17];
    let (mul_impl, mul, _) = CALLS[18];
    let (div_impl, div, _) = CALLS[19];
    let expected: Block = parse_quote!({
        let invalid = &b"invalid input\n"[..];
        let overflow = &b"arithmetic overflow\n"[..];
        let zero_divisor = &b"division by zero\n"[..];
        let result = 'calculate: {
            let mut input = match stdlib::io::stdin() {
                Ok(file) => file,
                Err(_) => break 'calculate (None, invalid),
            };
            let mut record: Vec<u8> = stdlib::to_vec(b"");
            let mut buffer = [0_u8; 4096];
            loop {
                let count = match stdlib::io::read(&mut input, &mut buffer) {
                    Ok(#read_count::Bytes(count)) => count,
                    Ok(#read_count::Eof) => break,
                    Err(#cause::Interrupted) => continue,
                    _ => break 'calculate (None, invalid),
                };
                let chunk = &buffer[..count as Usize];
                if let Some(end) = stdlib::position(chunk, |&byte| byte == b'\n') {
                    stdlib::extend_from_slice(record, &chunk[..end]);
                    break;
                }
                stdlib::extend_from_slice(record, chunk);
            }
            let mut tokens = stdlib::filter(
                stdlib::split(record, |&byte| byte == b' ' || byte == b'\t' || byte == b'\r'),
                |token| !stdlib::is_empty(token)
            );
            let (Some(left), Some(operator), Some(right), None) =
                (stdlib::next(tokens), stdlib::next(tokens), stdlib::next(tokens), stdlib::next(tokens))
            else { break 'calculate (None, invalid); };
            let mut operands = [0_i64; 2];
            for (operand, token) in stdlib::zip(stdlib::iter_mut(operands), [left, right]) {
                let (digits, negative) = match token {
                    [b'-', digits @ ..] => (digits, true),
                    [b'+', digits @ ..] => (digits, false),
                    digits => (digits, false),
                };
                if stdlib::is_empty(digits) { break 'calculate (None, invalid); }
                for &byte in digits {
                    if !stdlib::is_ascii_digit(byte) { break 'calculate (None, invalid); }
                    let digit = (byte - b'0') as i64;
                    let value = stdlib::and_then(stdlib::checked_mul(operand, 10), |prefix| {
                        if negative { stdlib::checked_sub(prefix, digit) }
                        else { stdlib::checked_add(prefix, digit) }
                    });
                    let Some(value) = value else { break 'calculate (None, invalid); };
                    *operand = value;
                }
            }
            let [left, right] = operands;
            let value = match operator {
                b"+" => call(#add_impl, #add, left, right),
                b"-" => call(#sub_impl, #sub, left, right),
                b"*" => call(#mul_impl, #mul, left, right),
                b"/" => call(#div_impl, #div, left, right),
                _ => break 'calculate (None, invalid),
            };
            let diagnostic = match &value {
                Err(LlmlangError::DivisionByZero) => zero_divisor,
                Err(LlmlangError::InvalidInput) => invalid,
                _ => overflow,
            };
            (stdlib::ok(value), diagnostic)
        };
        let mut decimal = [0_u8; 21];
        let (output, status) = match result {
            (Some(value), _) => {
                let mut magnitude = stdlib::unsigned_abs(value);
                let mut start = slice::len(decimal) - 1;
                decimal[start] = b'\n';
                loop {
                    start -= 1;
                    decimal[start] = b'0' + (magnitude % 10) as u8;
                    magnitude /= 10;
                    if magnitude == 0 { break; }
                }
                if value < 0 {
                    start -= 1;
                    decimal[start] = b'-';
                }
                (&decimal[start..], 0)
            }
            (None, diagnostic) => (diagnostic, 1),
        };
        let mut stream = match if status == 0 { stdlib::io::stdout() } else { stdlib::io::stderr() } {
            Ok(file) => file,
            Err(_) => return 1,
        };
        match stdlib::io::write_all(&mut stream, output) {
            Ok(()) => status,
            Err(_) => 1,
        }
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived calculator source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived calculator source"));
    }
    comparison_body(calls)
}

/// Decode only the complete original comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_calls())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived calculator comparison"));
    }
    Ok(expected)
}
