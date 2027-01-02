//! Shared reservation, prefix and decimal bounds for Linux byte outputs.
use super::{changes, native, validation, Package, Result};
pub(super) use llmlang_spg::canonical_ast::byte_output::Operation;
use serde_json::Value;
use syn::parse_quote;

pub(super) fn check_contract(
    package: &Package,
    op: Operation,
    contract: &str,
    target: native::Target<'_>,
) -> Result<()> {
    changes::check_exact_function_contract(package, contract)?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == contract);
    if target != native::LINUX_X86_64
        || !rules.next().is_some_and(|rule| {
            rule["kind"] == "ensures"
                && rule["predicate"] == op.predicate()
                && rule["check_boundary"].is_null()
        })
        || rules.next().is_some()
    {
        return Err(validation(
            "expected the exact Linux bounded output postcondition",
        ));
    }
    Ok(())
}
pub(super) fn check(package: &Package, row: &Value, op: Operation) -> Result<()> {
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["named_text"]["text"]
        .as_str()
        .ok_or_else(|| validation("missing bounded output text"))?;
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != op.prototype()
        || op.body() != row["canonical_body"]
        || serde_json::to_value(op.named(source).map_err(validation)?)? != row["named_text"]
    {
        return Err(validation("changed bounded output signature or body"));
    }
    check_contract(
        package,
        op,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing bounded output contract"))?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )
}
pub(super) fn intrinsics(
    package: &Package,
    catalog: &native::Catalog,
    op: Operation,
) -> Result<()> {
    let names: &[&str] = match op {
        Operation::Join => &["slice::len", "allocation::try_values", "allocation::push"],
        Operation::Errno => &["slice::len"],
    };
    if !names.iter().all(|name| {
        native::collection_operation_is_intrinsic(name, &package.manifest.language_version, catalog)
    }) {
        return Err(validation("shadowed bounded output operation"));
    }
    Ok(())
}
pub(super) fn lower(op: Operation) -> syn::Block {
    match op {
        Operation::Join => parse_quote!({
            let mut capacity = spare;
            let mut previous = false;
            for value in values {
                if previous {
                    if capacity == u64::MAX {
                        return Ok(Err(1u8));
                    }
                    capacity += 1;
                }
                let count = value.len() as u64;
                if count > u64::MAX - capacity {
                    return Ok(Err(1u8));
                }
                capacity += count;
                previous = true;
            }
            let Some(mut output) = crate::llmlang_allocate_values::<u8>(capacity as usize) else {
                return Ok(Err(2u8));
            };
            previous = false;
            for value in values {
                if previous && crate::llmlang_allocation_push(&mut output, separator).is_err() {
                    return Ok(Err(3u8));
                }
                for &byte in value {
                    if crate::llmlang_allocation_push(&mut output, byte).is_err() {
                        return Ok(Err(3u8));
                    }
                }
                previous = true;
            }
            Ok(Ok(output))
        }),
        Operation::Errno => parse_quote!({
            let prefix = b"Error: Kernel(Errno(";
            let suffix = b"))\n";
            let negative = errno < 0;
            let mut magnitude = if negative {
                (-(errno + 1)) as u64 + 1
            } else {
                errno as u64
            };
            let mut scratch = [0u8; 19];
            let mut start = 19usize;
            loop {
                start -= 1;
                scratch[start] = b'0' + (magnitude % 10) as u8;
                magnitude /= 10;
                if magnitude == 0 {
                    break;
                }
            }
            let required = prefix.len() + usize::from(negative) + (19 - start) + suffix.len();
            if dst.len() < required {
                return Ok(0u64);
            }
            let mut position = 0usize;
            for &byte in prefix {
                dst[position] = byte;
                position += 1;
            }
            if negative {
                dst[position] = b'-';
                position += 1;
            }
            for &byte in &scratch[start..] {
                dst[position] = byte;
                position += 1;
            }
            for &byte in suffix {
                dst[position] = byte;
                position += 1;
            }
            Ok(position as u64)
        }),
    }
}

// The closed templates fix both passes over the same immutable input. At
// a segment boundary used is the completed prefix, later the unvisited
// lengths (including their separators). The induction step checks an
// arbitrary initialized index and the residual capacity after this visit.
pub(super) fn conditions(op: Operation) -> String {
    match op {
        Operation::Join => JOIN_CONDITIONS.into(),
        Operation::Errno => decimal_conditions(),
    }
}

const JOIN_CONDITIONS: &str = r#"
 (declare-const used Int)
 (declare-const count Int)
 (declare-const later Int)
 (declare-const spare Int)
 (declare-const previous Bool)
 (declare-const sep Int)
 (declare-const i Int)
 (declare-fun prefix (Int) Int)
 (declare-fun segment (Int) Int)
 (define-fun maxlen () Int 18446744073709551615)
 (define-fun width () Int (ite previous 1 0))
 (define-fun measured () Int (+ spare used))
 (define-fun first () Int (+ used width))
 (define-fun end () Int (+ first count))
 (define-fun capacity () Int (+ end later spare))
 (define-fun overflow () Bool (or (and previous (= measured maxlen)) (> count (- maxlen (+ measured width)))))
 (define-fun copied () Int (ite (< i first) (ite (< i used) (prefix i) sep) (segment (- i first))))
 (assert (and (<= 0 used) (<= 0 later) (<= 0 spare) (<= 0 count maxlen) (<= measured maxlen) (<= 0 sep 255)))
 (assert (or (distinct overflow (> (+ spare end) maxlen))
     (and (<= capacity maxlen)
          (or overflow (and previous (>= used capacity))
              (and (<= 0 i) (< i used) (distinct copied (prefix i)))
              (and previous (= i used) (distinct copied sep))
              (and (<= first i) (< i end)
                  (or (>= i capacity) (distinct copied (segment (- i first)))))
              (distinct (- capacity end) (+ later spare))))))
"#;

fn decimal_conditions() -> String {
    // At digit k the remaining magnitude is floor(abs(errno)/10^k).
    // Zero still executes the first iteration. Each digit is stored in
    // reverse traversal order, so the returned suffix is most significant first.
    let mut query = String::from(
        r#"
 (declare-const x Int)
 (declare-const k Int)
 (declare-const remaining Int)
 (declare-const room Int)
 (declare-const index Int)
 (declare-fun before (Int) Int)
 (declare-fun header (Int) Int)
 (declare-fun ending (Int) Int)
 (declare-fun digits (Int) Int)
 (define-fun sign () Int (ite (< x 0) 1 0))
 (define-fun mag () Int (ite (< x 0) (+ (- (+ x 1)) 1) x))
 (assert (and (<= (- 9223372036854775808) x 9223372036854775807) (<= 0 room)))
 (assert (or (distinct mag (ite (< x 0) (- x) x))
     (and (< x 0) (> (- (+ x 1)) 9223372036854775807))
     (> mag 9223372036854775808)
     (and (<= 0 k 18) (let ((required (+ 24 sign k)))
        (or (> required 43)
            (let ((base (+ 20 sign)) (stop (- required 3)) (fits (>= room required)))
             (let ((out (ite (and fits (<= 0 index) (< index required))
                  (ite (< index 20) (header index)
                   (ite (< index base) 45
                    (ite (< index stop) (digits (+ (- 18 k) (- index base))) (ending (- index stop)))))
                  (before index))))
               (or (and (or (not fits) (< index 0) (>= index required)) (distinct out (before index)))
                   (and fits (<= 0 index) (< index required)
                       (or (>= index room)
                           (and (< index 20) (distinct out (header index)))
                           (and (= sign 1) (= index 20) (distinct out 45))
                           (and (<= base index) (< index stop)
                               (or (not (<= 0 (- 18 (- stop 1 index)) 18))
                                   (distinct out (digits (- 18 (- stop 1 index))))))
                           (and (>= index stop) (distinct out (ending (- index stop))))))))))))
 "#,
    );
    // Prove one arbitrary radix step independently of the frame, then
    // bound the actual chain of divisions for the maximum magnitude.
    query.push_str(
        r#"
      (and (<= 0 remaining 9223372036854775808)
        (or (distinct remaining (+ (* 10 (div remaining 10)) (mod remaining 10)))
            (not (<= 48 (+ 48 (mod remaining 10)) 57))
            (and (> remaining 0) (>= (div remaining 10) remaining))
            (and (> remaining 0) (= (div remaining 10) 0) (= (mod remaining 10) 0))))
    "#,
    );
    let quotient = (0..19).fold("mag".to_owned(), |q, _| format!("(div {q} 10)"));
    query.push_str(&format!("(distinct {quotient} 0)))"));
    query
}
