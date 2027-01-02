//! A borrowed, scalar control-flow region before the first owned local.
//! Every exit here either constructs the returned buffer or propagates a
//! checked failure with no live owners. Owned offset tables may be updated across iterations.
mod rust_control;
use super::*;
use ast::{CheckedArithmetic, DirectCallSignature, Pattern, Place};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind { I32, Size, Word, Signed, U32, Byte, Bool, View, Views(u64), Offsets(u64), Bytes(u64), Flags(u64), Exclusive }

impl Kind {
    fn of(ty: &BodyType) -> Result<Self> {
        match ty {
            BodyType::Scalar(ScalarType::I32) => Ok(Self::I32),
            BodyType::Scalar(ScalarType::Usize) => Ok(Self::Size),
            BodyType::Scalar(ScalarType::I64) => Ok(Self::Signed),
            BodyType::Scalar(ScalarType::U32) => Ok(Self::U32),
            BodyType::Scalar(ScalarType::U64) => Ok(Self::Word),
            BodyType::Scalar(ScalarType::Bool) => Ok(Self::Bool),
            BodyType::Scalar(ScalarType::U8) => Ok(Self::Byte),
            BodyType::Sequence { element, role: BorrowRole::Exclusive }
                if **element == BodyType::Scalar(ScalarType::U8) => Ok(Self::Exclusive),
            t if *t == view_type() => Ok(Self::View),
            _ => Err(invalid("unsupported borrowed control type")),
        }
    }

    fn c(self) -> Result<&'static str> {
        match self {
            // Store I64 as its two's-complement bits. Shifts and the overflow
            // check below use only defined unsigned operations in C11.
            Self::I32 => Ok("int32_t"),
            Self::U32 => Ok("uint32_t"),
            Self::Size | Self::Word | Self::Signed => Ok("uint64_t"),
            Self::Bool => Ok("_Bool"),
            Self::Byte => Ok("uint8_t"),
            Self::View => Ok("view"),
            Self::Bytes(_) | Self::Flags(_) | Self::Exclusive => Err(invalid("mutable bytes cannot escape")),
            Self::Offsets(_) => Err(invalid("offset array cannot escape")),
            Self::Views(_) => Err(invalid("view array cannot escape")),
        }
    }
}

struct Unit<'a, 'p> {
    caller: &'a Publication<'p>,
    providers: Option<&'a Providers<'p>>,
    definitions: String,
    helpers: BTreeMap<String, Value>,
    rust: String,
    active: BTreeSet<String>,
    compiled: BTreeMap<String, DirectCallSignature>,
    // Populated only after checking the source provider correspondence.
    selected_calls: BTreeMap<String, String>,
}

impl Unit<'_, '_> {
    // Direct edges retain an implementation, not an interface to rebind.
    fn helper(&mut self, pin: &ast::DirectCall, signature: &DirectCallSignature) -> Result<String> {
        pin.validate()?;
        let key = self.selected_calls.get(&pin.impl_hash).unwrap_or(&pin.impl_hash).clone();
        let key = &key;
        let row = self.caller.package.tables["functions"].get(key)
            .ok_or_else(|| invalid("missing control helper"))?;
        if !self.caller.manifest.implementations.contains(key)
            || row["provided_contract_hash"] != pin.required_contract_hash
            || match self.caller.member {
                None => !crate::target_matches(crate::target_scope(row)?, HOST),
                Some(member) => crate::target_scope(row)? != member.pair()
                    || pin.required_contract_hash != ast::empty_length_contract(),
            }
        {
            return Err(invalid("unselected control implementation or contract"));
        }
        let symbol = format!("helper_{key}");
        if let Some(cached) = self.compiled.get(key) {
            return if cached == signature { Ok(symbol) } else { Err(invalid("changed call signature")) };
        }
        if self.active.len() >= 64 || !self.active.insert(key.clone()) {
            return Err(invalid("unsupported recursive or deep control call"));
        }
        let function = SemanticFunction::from_row(key, row)?;
        if let Some(member) = self.caller.member {
            let text = function.named_text.as_ref().ok_or_else(|| invalid("missing source parser"))?;
            if text.is_stored_token_guard() || text.is_token_decimal() {
                self.caller.check_local(key, text.is_stored_token_guard())?;
                let typed = self.caller.package.function_signature(row)?;
                let (expected, _) = text.token_consumer(&typed)?;
                if serde_json::to_value(expected)? != function.canonical_body {
                    return Err(invalid("writer body differs from named source"));
                }
            } else if let Some(body) = text.frame_leaf() {
                self.caller.check_local(key, true)?;
                if serde_json::to_value(body)? != function.canonical_body["body"] {
                    return Err(invalid("source leaf differs from named body"));
                }
            } else if let Some((layout, calls)) = text.frame_layout_body()? {
                self.caller.check_local(key, true)?;
                if self.selected_calls.get(&pin.impl_hash) != Some(key)
                    || ast::source_layout_pins(member.pair().1)? != calls.each_ref().map(|c| c.impl_hash.as_str())
                    || serde_json::to_value(layout)? != function.canonical_body {
                    return Err(invalid("unproved layout call"));
                }
            } else if !text.is_borrowed_parser() {
                return Err(invalid("expected typed source parser helper"));
            }
            self.helpers.insert(key.clone(), json!({
                "scope": member.pair(), "body": function.body_hash,
                "signature": function.function_signature_hash, "contract": pin.required_contract_hash,
            }));
        }
        let envelope: AstEnvelope = serde_json::from_value(function.canonical_body)?;
        envelope.validate()?;
        self.function(&envelope.body, Some(signature), &symbol)?;
        self.active.remove(key);
        self.compiled.insert(key.clone(), signature.clone());
        Ok(symbol)
    }

    // A direct owned return must have an exact same-member binding. Never
    // substitute a compatible-looking implementation or infer a pin from a name.
    fn owner_helper(&mut self, pin: &ast::DirectCall, signature: &DirectCallSignature) -> Result<String> {
        pin.validate()?;
        let member = self.caller.member.ok_or_else(|| invalid("expected source vector provider"))?;
        let key = &pin.impl_hash;
        let mut candidates = self.caller.manifest.bindings.iter().filter(|binding|
            binding.impl_hash == *key && (binding.arch.as_str(), binding.os.as_str()) == member.pair());
        let binding = candidates.next().ok_or_else(|| invalid("missing selected source vector provider"))?;
        if candidates.next().is_some() {
            return Err(invalid("ambiguous selected source vector provider"));
        }
        let function = self.caller.select(&binding.interface_hash)?;
        if function.impl_hash != *key || function.provided_contract_hash != pin.required_contract_hash
            || (function.arch.as_str(), function.os.as_str()) != member.pair()
        {
            return Err(invalid("wrong source vector implementation, scope or contract"));
        }
        let symbol = format!("helper_{key}");
        if let Some(cached) = self.compiled.get(key) {
            return if cached == signature { Ok(symbol) } else { Err(invalid("changed vector signature")) };
        }
        if self.active.len() >= 64 || !self.active.insert(key.clone()) {
            return Err(invalid("recursive or deep vector call"));
        }
        let envelope: AstEnvelope = serde_json::from_value(function.canonical_body)?;
        envelope.validate()?;
        let body = &envelope.body;
        if body.callable_kind != ast::ScalarCallableKind::Synchronous
            || body.callable_form != ast::ScalarCallableForm::Ordinary
            || body.result != owner_type() || body.parameters.iter().any(|p| *p != view_type())
            || *signature != DirectCallSignature::borrowed(body.parameters.clone(), body.result.clone())?
        {
            return Err(invalid("unsupported vector return signature or argument roles"));
        }
        check_source_loop(self.caller, function.named_text.as_ref(), &pin.required_contract_hash)?;
        self.helpers.insert(key.clone(), json!({
            "interface": binding.interface_hash, "scope": member.pair(), "body": function.body_hash,
            "signature": function.function_signature_hash, "contract": pin.required_contract_hash,
        }));
        let (params, code) = self.vector(&body.parameters, &body.statements, Some(&symbol))?;
        writeln!(self.definitions, "static int {symbol}(llmlang_buffer *out{params}) {{\n{code}\n}}").unwrap();
        self.active.remove(key);
        self.compiled.insert(key.clone(), signature.clone());
        Ok(symbol)
    }

    // Exported roots have already matched the complete public signature at
    // selection. Direct callees additionally carry the call site's signature.
    fn function(&mut self, b: &ast::ScalarBody, signature: Option<&DirectCallSignature>, symbol: &str) -> Result<()> {
        let signed_result = b.result == BodyType::Scalar(ScalarType::I32);
        // Scalar-only roots do not have borrowed argument roles. Keep
        // checking the exact borrowed signature for every prior call site.
        let actual = if signed_result && b.parameters.iter().all(|p| *p == BodyType::Scalar(ScalarType::I32)) {
            DirectCallSignature::Scalar(ast::ScalarCallSignature {
                parameters: vec![ScalarType::I32; b.parameters.len()],
                result: ScalarType::I32,
            })
        } else {
            DirectCallSignature::borrowed(b.parameters.clone(), b.result.clone())?
        };
        let writer = b.result == BodyType::Scalar(ScalarType::Bool)
            && matches!(b.parameters.as_slice(), [input, output] if *input == view_type()
                && Kind::of(output)? == Kind::Exclusive);
        let cursor_writer = b.result == BodyType::Scalar(ScalarType::Usize)
            && matches!(b.parameters.as_slice(), [input, start, output] if *input == view_type()
                && Kind::of(start)? == Kind::Size && Kind::of(output)? == Kind::Exclusive);
        if b.callable_kind != ast::ScalarCallableKind::Synchronous
            || b.callable_form != ast::ScalarCallableForm::Ordinary
            || (!writer && !signed_result && b.result != BodyType::Scalar(ScalarType::Usize))
            || signature.is_some_and(|s| s != &actual)
            || !matches!(b.statements.last(), Some(S::Return { .. }))
        {
            return Err(invalid("unsupported control helper signature or exit"));
        }
        let mut frame = Frame { bool_result: writer, signed_result, ..Default::default() };
        let mut params = String::new();
        for (i, ty) in b.parameters.iter().enumerate() {
            let kind = Kind::of(ty)?;
            if (writer || cursor_writer) && kind == Kind::Exclusive {
                frame.types.insert(i as u32, kind);
                write!(params, ", uint8_t *v{i}, uint64_t n{i}").unwrap();
                continue;
            }
            if !matches!(kind, Kind::View | Kind::Size) && !(signed_result && kind == Kind::I32) {
                return Err(invalid("unsupported helper input"));
            }
            frame.types.insert(i as u32, kind);
            write!(params, ", {} v{i}", kind.c()?).unwrap();
        }
        frame.block(self, &b.statements)?;
        if self.caller.member == Some(SourceTarget::Rust) {
            let name = if signature.is_some() { format!("fn {symbol}") } else { "pub fn run".into() };
            rust_control::function(&mut self.rust, &name, &b.parameters,
                                   &frame, &b.statements, None)?;
        }
        let linkage = if signature.is_some() { "static " } else { "" };
        let output = if writer { "_Bool" } else if signed_result { "int32_t" } else { "uint64_t" };
        writeln!(self.definitions, "{linkage}int {symbol}({output} *out{params}) {{\n{}{}\n}}",
            frame.declarations, frame.code).unwrap();
        Ok(())
    }
}

#[derive(Default)]
struct Frame {
    types: BTreeMap<u32, Kind>,
    temps: BTreeSet<u32>,
    declarations: String,
    code: String,
    next: usize,
    vector_result: bool,
    // A single output may span control flow. It is deliberately absent
    // from types, so no borrowed expression can alias a growing buffer.
    output: Option<u32>,
    bool_result: bool,
    signed_result: bool,
}

// Only the successful checked payload initializes the join. The other arm exits.
fn checked_join(arms: &[ast::MatchArm]) -> Result<(u32, &[S])> {
    let bad = || invalid("unsupported checked scalar join");
    let [ok, err] = arms else { return Err(bad()); };
    let (Pattern::Ok {payload}, Pattern::Err {payload: discard}) = (&ok.pattern, &err.pattern)
        else { return Err(bad()); };
    let [S::TempLet {id, ty, initializer: E::Binding { id: value }}] = ok.statements.as_slice()
        else { return Err(bad()); };
    if **payload != (Pattern::Binding {id: *value}) || **discard != Pattern::Wildcard
        || Kind::of(ty)? != Kind::I32 || !matches!(err.statements.as_slice(), [S::Return { .. }]) {
        return Err(bad());
    }
    Ok((*id, &err.statements))
}

impl Frame {
    fn temp(&mut self, ty: Kind) -> Result<String> {
        let id = self.next;
        self.next += 1;
        writeln!(self.code, "{} t{id};", ty.c()?).unwrap();
        Ok(format!("t{id}"))
    }

    fn expect(&mut self, unit: &mut Unit, e: &E, ty: Kind) -> Result<String> {
        let (actual, text) = self.expr(unit, e)?;
        if actual != ty { return Err(invalid("unexpected control operand")); }
        Ok(text)
    }

    // The only mutable storage in this control region is a fully initialized
    // local table. No address of a slot may escape into an expression or call.
    fn offsets(&self, base: &E) -> Option<(u32, u64)> {
        let E::Binding { id } = base else { return None };
        let Kind::Offsets(n) = *self.types.get(id)? else { return None };
        Some((*id, n))
    }

    fn table(&self, base: &E) -> Option<(u32, Kind, u64)> {
        let E::Binding { id } = base else { return None };
        match *self.types.get(id)? {
            Kind::Bytes(n) => Some((*id, Kind::Byte, n)),
            Kind::Flags(n) => Some((*id, Kind::Bool, n)),
            Kind::Views(n) => Some((*id, Kind::View, n)),
            _ => None,
        }
    }

    fn checked_slot(&mut self, unit: &mut Unit, base: &E, index: &E) -> Result<String> {
        let (id, length) = self.offsets(base).ok_or_else(|| invalid("expected owned offset table"))?;
        let slot = self.expect(unit, index, Kind::Size)?;
        let at = self.temp(Kind::Size)?;
        writeln!(self.code, "{at} = {slot}; if ({at} >= UINT64_C({length})) return INVALID_RANGE;").unwrap();
        Ok(format!("v{id}[{at}]"))
    }

    // Emit fallible operands in evaluation order. In particular, a checked
    // operation on the right of && or || must stay inside the short circuit.
    fn expr(&mut self, unit: &mut Unit, e: &E) -> Result<(Kind, String)> {
        use Kind::*;
        Ok(match e {
            E::Binding { id } if matches!(self.types.get(id), Some(Bytes(_) | Flags(_) | Exclusive)) =>
                return Err(invalid("mutable storage cannot be shared or copied")),
            E::Binding { .. } if self.offsets(e).is_some() =>
                return Err(invalid("offset table requires a checked element access")),
            E::Binding { id } => (*self.types.get(id).ok_or_else(|| invalid("unknown control slot"))?,
                format!("v{id}")),
            E::I64 { value } => (Signed, format!("UINT64_C({})", *value as u64)),
            E::Bool { value } => (Bool, u8::from(*value).to_string()),
            E::ByteString { bytes, .. } => (View, c11::literal(bytes)),
            E::Integer { ty: ScalarType::I32, value } => {
                let n = value.parse::<i32>().map_err(|_| invalid("invalid I32 constant"))?;
                (I32, format!("((int32_t)({n}))"))
            }
            E::IntegerConversion { source: ScalarType::Usize, target: ScalarType::I32,
                mode: ast::ConversionMode::Proof, operand } => {
                let n = self.expect(unit, operand, Size)?;
                writeln!(self.code, "if ({n} > INT32_MAX) return INVALID_RANGE;").unwrap();
                (I32, format!("((int32_t)({n}))"))
            }
            E::IntegerConversion { source: ScalarType::I32, target: ScalarType::U8,
                mode: ast::ConversionMode::Proof, operand } => {
                let n = self.expect(unit, operand, I32)?;
                writeln!(self.code, "if ({n} < 0 || {n} > UINT8_MAX) return INVALID_RANGE;").unwrap();
                (Byte, format!("((uint8_t)({n}))"))
            }
            E::IntegerConversion { source: ScalarType::I32, target: ScalarType::Usize,
                mode: ast::ConversionMode::Proof, operand } => {
                let n = self.expect(unit, operand, I32)?;
                writeln!(self.code, "if ({n} < 0) return INVALID_RANGE;").unwrap();
                (Size, format!("((uint64_t)({n}))"))
            }
            E::IntegerConversion { source: ScalarType::U8, target: ScalarType::I32,
                mode: ast::ConversionMode::Proof, operand } => {
                (I32, format!("((int32_t)({}))", self.expect(unit, operand, Byte)?))
            }
            E::Integer { ty, value } => {
                ty.validate_integer(value)?;
                (Kind::of(&BodyType::Scalar(*ty))?, format!("UINT64_C({value})"))
            }
            E::IntegerConversion { source: ScalarType::U8, target: ScalarType::Usize,
                mode: ast::ConversionMode::Proof, operand } => {
                let byte = self.expect(unit, operand, Byte)?;
                (Size, format!("((uint64_t)({byte}))"))
            }
            E::WordCast { source: ast::WordType::U8, target: ast::WordType::U64, operand } =>
                (Word, format!("((uint64_t)({}))", self.expect(unit, operand, Byte)?)),
            E::WordCast { source: ast::WordType::U64, target: ast::WordType::U8, operand } =>
                (Byte, format!("((uint8_t)({}))", self.expect(unit, operand, Word)?)),
            E::WordCast { source: ast::WordType::U64, target: ast::WordType::I64, operand } =>
                (Signed, self.expect(unit, operand, Word)?),
            E::WordCast { source: ast::WordType::I64, target: ast::WordType::U64, operand } =>
                (Word, self.expect(unit, operand, Signed)?),
            E::WordCast { source: ast::WordType::U64, target: ast::WordType::U32, operand } =>
                (U32, format!("((uint32_t)({}))", self.expect(unit, operand, Word)?)),
            E::WordCast { source: ast::WordType::U32, target: ast::WordType::U8, operand } =>
                (Byte, format!("((uint8_t)({}))", self.expect(unit, operand, U32)?)),
            E::BitwiseOr { left, right } => {
                let a = self.expect(unit, left, Signed)?;
                let b = self.expect(unit, right, Signed)?;
                (Signed, format!("({a} | {b})"))
            }
            E::WordShift { left_shift, operand, count } if *count < 64 => {
                let (kind, word) = self.expr(unit, operand)?;
                match kind {
                    U32 if *count < 32 && !*left_shift =>
                        return Ok((U32, format!("((uint32_t)({word}) >> {count})"))),
                    Signed if *left_shift => (),
                    Word | Size => (),
                    _ => return Err(invalid("unsupported shift width or direction")),
                }
                let op = if *left_shift { "<<" } else { ">>" };
                (kind, format!("((uint64_t)({word}) {op} {count})"))
            }
            E::SliceLen { operand } if self.table(operand).is_some() => {
                let (_, _, n) = self.table(operand).unwrap();
                (Size, format!("UINT64_C({n})"))
            }
            E::SliceLen { operand } if matches!(operand.as_ref(), E::Binding { id }
                if self.types.get(id) == Some(&Exclusive)) => {
                let E::Binding { id } = **operand else { unreachable!() };
                (Size, format!("n{id}"))
            }
            E::SliceLen { operand } => (Size, format!("({}).n", self.expect(unit, operand, View)?)),
            E::LogicalNot { operand } => (Bool, format!("!({})", self.expect(unit, operand, Bool)?)),
            E::LogicalOr { left, right } | E::LogicalAnd { left, right } => {
                let result = self.temp(Bool)?;
                let left = self.expect(unit, left, Bool)?;
                let invert = if matches!(e, E::LogicalOr { .. }) { "!" } else { "" };
                writeln!(self.code, "{result} = {left}; if ({invert}{result}) {{").unwrap();
                let right = self.expect(unit, right, Bool)?;
                writeln!(self.code, "{result} = {right}; }}").unwrap();
                (Bool, result)
            }
            E::Compare { operator, left, right } => {
                if let Some((a, Byte, n)) = self.table(left) {
                    let Some((b, Byte, m)) = self.table(right) else {
                        return Err(invalid("expected initialized byte tables"));
                    };
                    if n != m || !matches!(operator, Comparison::Equal | Comparison::NotEqual) {
                        return Err(invalid("unsupported byte table comparison"));
                    }
                    let op = if *operator == Comparison::Equal { "==" } else { "!=" };
                    return Ok((Bool, format!("(memcmp(v{a}, v{b}, {n}) {op} 0)")));
                }
                let (ty, a) = self.expr(unit, left)?;
                let b = self.expect(unit, right, ty)?;
                if ty == Signed && !matches!(operator, Comparison::Equal | Comparison::NotEqual) {
                    return Err(invalid("unsupported signed ordering"));
                }
                let text = if ty == View {
                    match operator {
                        Comparison::Equal => format!("equal({a}, {b})"),
                        Comparison::NotEqual => format!("!equal({a}, {b})"),
                        _ => return Err(invalid("unsupported ordered view comparison")),
                    }
                } else {
                    ty.c()?;
                    let op = match operator {
                        Comparison::Equal => "==", Comparison::NotEqual => "!=",
                        Comparison::Less => "<", Comparison::LessOrEqual => "<=",
                        Comparison::Greater => ">", Comparison::GreaterOrEqual => ">=",
                    };
                    format!("({a} {op} {b})")
                };
                (Bool, text)
            }
            E::CheckedArithmetic { operator, left, right } => {
                let (kind, a) = self.expr(unit, left)?;
                let b = self.expect(unit, right, kind)?;
                if kind == I32 {
                    // All results of one I32 add, subtract or multiply fit
                    // in I64. Test the exact wide value before narrowing.
                    let op = match operator {
                        CheckedArithmetic::Add => "+",
                        CheckedArithmetic::Subtract => "-",
                        CheckedArithmetic::Multiply => "*",
                        _ => return Err(invalid("unsupported checked I32 operation")),
                    };
                    let result = self.temp(I32)?;
                    writeln!(self.code, "int64_t wide_{result} = (int64_t)({a}) {op} (int64_t)({b});").unwrap();
                    writeln!(self.code, "if (wide_{result} < INT32_MIN || wide_{result} > INT32_MAX) return ARITHMETIC_OVERFLOW;").unwrap();
                    writeln!(self.code, "{result} = (int32_t)wide_{result};").unwrap();
                    return Ok((I32, result));
                }
                if kind == Signed && *operator == CheckedArithmetic::Subtract {
                    // Subtraction overflows exactly when operand signs differ
                    // and the wrapped result has the opposite sign to the minuend.
                    let diff = self.temp(Signed)?;
                    writeln!(self.code, "{diff} = {a} - {b};").unwrap();
                    writeln!(self.code, "if ((({a} ^ {b}) & ({a} ^ {diff})) >> 63) return ARITHMETIC_OVERFLOW;").unwrap();
                    return Ok((Signed, diff));
                }
                if !matches!(kind, Size | Word)
                    && !(kind == Byte && matches!(operator, CheckedArithmetic::Subtract | CheckedArithmetic::Add)) {
                    return Err(invalid("unsupported checked operand type"));
                }
                let (check, op) = match operator {
                    CheckedArithmetic::Add if kind == Byte =>
                        (format!("(uint64_t)({a}) + (uint64_t)({b}) > UINT8_MAX"), "+"),
                    CheckedArithmetic::Add => (format!("{b} > UINT64_MAX - {a}"), "+"),
                    CheckedArithmetic::Subtract => (format!("{a} < {b}"), "-"),
                    CheckedArithmetic::Multiply => {
                        // Materialize even a constant zero before the guarded division.
                        let factor = self.temp(kind)?;
                        writeln!(self.code, "{factor} = {b};").unwrap();
                        (format!("{factor} != 0 && {a} > UINT64_MAX / {factor}"), "*")
                    }
                    CheckedArithmetic::Divide if kind == Size => {
                        let divisor = self.temp(Size)?;
                        let quotient = self.temp(Size)?;
                        writeln!(self.code, "{divisor} = {b}; if (!{divisor}) return INVALID_RANGE;").unwrap();
                        writeln!(self.code, "{quotient} = {a} / {divisor};").unwrap();
                        return Ok((Size, quotient));
                    }
                    _ => return Err(invalid("unsupported checked size operation")),
                };
                let result = self.temp(kind)?;
                writeln!(self.code, "if ({check}) return ARITHMETIC_OVERFLOW;\n{result} = {a} {op} {b};").unwrap();
                (kind, result)
            }
            E::Index { base, index } if self.table(base).is_some() => {
                let (id, item, n) = self.table(base).unwrap();
                let index = self.expect(unit, index, Size)?;
                let snapshot = self.temp(item)?;
                writeln!(self.code, "if ({index} >= UINT64_C({n})) return INVALID_RANGE;").unwrap();
                writeln!(self.code, "{snapshot} = v{id}[{index}];").unwrap();
                (item, snapshot)
            }
            E::Index { base, index } if self.offsets(base).is_some() => {
                let slot = self.checked_slot(unit, base, index)?;
                let value = self.temp(Size)?;
                writeln!(self.code, "{value} = {slot};").unwrap();
                (Size, value)
            }
            E::Index { base, index } => {
                let src = self.expect(unit, base, View)?;
                let index = self.expect(unit, index, Size)?;
                writeln!(self.code, "if ({index} >= ({src}).n) return INVALID_RANGE;").unwrap();
                (Byte, format!("({src}).p[{index}]"))
            }
            E::RangeSlice { base, start, end } => {
                let src = self.expect(unit, base, View)?;
                let lo = self.expect(unit, start, Size)?;
                let hi = match end {
                    Some(end) => self.expect(unit, end, Size)?,
                    None => format!("({src}).n"),
                };
                // For a bound slice, an omitted end would compare the
                // same lvalue to itself (-Wtautological-compare). Preserve
                // the existing rendering of compound literal windows.
                if end.is_some() || !matches!(**base, E::Binding { .. }) {
                    writeln!(self.code, "if ({lo} > {hi} || {hi} > ({src}).n) return INVALID_RANGE;").unwrap();
                } else {
                    writeln!(self.code, "if ({lo} > {hi}) return INVALID_RANGE;").unwrap();
                }
                (View, format!("window({src}, {lo}, {hi})"))
            }
            E::DirectCall { reference, signature, arguments } => {
                // Only an initialized local array may supply the exclusive
                // argument. No view can be made from that array in this frame,
                // so the loan is unique and ends when this call returns.
                if let DirectCallSignature::Borrowed { parameters, result, .. } = signature {
                    if matches!(parameters.last(), Some(BodyType::Sequence { role: BorrowRole::Exclusive, .. }))
                        && *result == BodyType::Scalar(ScalarType::Usize)
                    {
                        let [input, start, E::Binding { id }] = arguments.as_slice() else {
                            return Err(invalid("expected local cursor writer destination"));
                        };
                        let Some(Bytes(n)) = self.types.get(id).copied() else {
                            return Err(invalid("cursor writer requires initialized local bytes"));
                        };
                        if !matches!(parameters.as_slice(), [a, b, c]
                            if *a == view_type() && Kind::of(b)? == Size && Kind::of(c)? == Exclusive) {
                            return Err(invalid("unsupported cursor writer parameters"));
                        }
                        let helper = unit.helper(reference, signature)?;
                        let view = self.expect(unit, input, View)?;
                        let start = self.expect(unit, start, Size)?;
                        let next = self.temp(Size)?;
                        writeln!(self.code, "{{ int error = {helper}(&{next}, {view}, {start}, v{id}, UINT64_C({n})); if (error) return error; }}").unwrap();
                        return Ok((Size, next));
                    }
                    if *result == BodyType::Scalar(ScalarType::Bool) {
                        let [input, E::Binding { id }] = arguments.as_slice() else {
                            return Err(invalid("expected one local writer destination"));
                        };
                        let Some(Bytes(n)) = self.types.get(id).copied() else {
                            return Err(invalid("writer requires initialized local bytes"));
                        };
                        if !matches!(parameters.as_slice(), [a, b]
                            if *a == view_type() && Kind::of(b)? == Exclusive) {
                            return Err(invalid("unsupported writer parameters"));
                        }
                        let helper = unit.helper(reference, signature)?;
                        let view = self.expect(unit, input, View)?;
                        let ok = self.temp(Bool)?;
                        writeln!(self.code, "{{ int error = {helper}(&{ok}, {view}, v{id}, UINT64_C({n})); if (error) return error; }}").unwrap();
                        return Ok((Bool, ok));
                    }
                }
                let helper = unit.helper(reference, signature)?;
                if let DirectCallSignature::Scalar(s) = signature {
                    if !unit.selected_calls.contains_key(&reference.impl_hash)
                        || arguments.len() != s.parameters.len() || s.result != ScalarType::I32
                        || s.parameters.iter().any(|ty| *ty != ScalarType::I32) {
                        return Err(invalid("unselected scalar source call"));
                    }
                    let mut inputs = String::new();
                    for argument in arguments {
                        write!(inputs, ", {}", self.expect(unit, argument, I32)?).unwrap();
                    }
                    let result = self.temp(I32)?;
                    writeln!(self.code, "{{ int error = {helper}(&{result}{inputs}); if (error) return error; }}").unwrap();
                    return Ok((I32, result));
                }
                let DirectCallSignature::Borrowed { parameters, result: output, .. } = signature else {
                    return Err(invalid("expected borrowed helper"));
                };
                if arguments.len() != parameters.len() { return Err(invalid("wrong helper arity")); }
                let kind = Kind::of(output)?;
                if !matches!(kind, I32 | Size) { return Err(invalid("unsupported borrowed result")); }
                let result = self.temp(kind)?;
                let mut inputs = String::new();
                for (arg, ty) in arguments.iter().zip(parameters) {
                    write!(inputs, ", {}", self.expect(unit, arg, Kind::of(ty)?)?).unwrap();
                }
                writeln!(self.code, "{{ int error = {helper}(&{result}{inputs}); if (error) return error; }}").unwrap();
                (kind, result)
            }
            _ => return Err(invalid("unsupported borrowed control expression")),
        })
    }

    fn block(&mut self, unit: &mut Unit, statements: &[S]) -> Result<()> {
        use Kind::*;
        let mut locals = Vec::new();
        for stmt in statements {
            match stmt {
                S::Let { id, ty: BodyType::Array { element, length },
                    initializer: E::ArrayLiteral { elements, length: declared } }
                    if matches!(**element, BodyType::Scalar(ScalarType::Usize | ScalarType::U8 | ScalarType::Bool)) =>
                {
                    let item = Kind::of(element)?;
                    if self.types.contains_key(id) || *length == 0 || declared != length
                        || *length != elements.len() as u64 || length.checked_mul(8).is_none()
                    {
                        return Err(invalid("expected fresh fully initialized offset table"));
                    }
                    writeln!(self.code, "{} v{id}[{length}];", item.c()?).unwrap();
                    for (i, input) in elements.iter().enumerate() {
                        let value = self.expect(unit, input, item)?;
                        writeln!(self.code, "v{id}[{i}] = {value};").unwrap();
                    }
                    self.types.insert(*id, match item { Byte => Bytes(*length), Bool => Flags(*length), _ => Offsets(*length) });
                    locals.push(*id);
                }
                S::Let { id, ty: BodyType::Array { element, length }, initializer: E::ArrayLiteral { elements, .. } }
                    if **element == view_type() && *length != 0 && *length == elements.len() as u64 =>
                {
                    writeln!(self.code, "view v{id}[{length}];").unwrap();
                    for (i, input) in elements.iter().enumerate() {
                        let value = self.expect(unit, input, View)?;
                        writeln!(self.code, "v{id}[{i}] = {value};").unwrap();
                    }
                    self.types.insert(*id, Views(*length));
                }
                S::Let { id, ty, initializer } | S::TempLet { id, ty, initializer } => {
                    let kind = Kind::of(ty)?;
                    let value = self.expect(unit, initializer, kind)?;
                    let c = kind.c()?;
                    if matches!(stmt, S::TempLet { .. }) {
                        if kind == View {
                            // C compound literals in a branch expire before the
                            // join. Only immutable static bytes can cross it.
                            let bytes = match initializer {
                                E::ByteString { bytes, .. } => bytes,
                                E::RangeSlice { base, start, end: None }
                                    if matches!(**start, E::Integer { ty: ScalarType::Usize, ref value } if value == "0") => {
                                    let E::ByteString { bytes, .. } = base.as_ref() else {
                                        return Err(invalid("nonstatic window at join"));
                                    };
                                    bytes
                                }
                                _ => return Err(invalid("branch-local view at join")),
                            };
                            if self.temps.insert(*id) {
                                writeln!(self.declarations, "view v{id};").unwrap();
                            }
                            let data = bytes.iter().map(|b| format!("{b},")).collect::<String>();
                            writeln!(self.code, "static const uint8_t literal{id}[] = {{{data}0}}; v{id} = (view){{literal{id}, {}}};", bytes.len()).unwrap();
                            self.types.insert(*id, View);
                            continue;
                        }
                        if self.temps.insert(*id) {
                            writeln!(self.declarations, "{c} v{id};").unwrap();
                        }
                        writeln!(self.code, "v{id} = {value};").unwrap();
                    } else {
                        writeln!(self.code, "{c} v{id} = {value};").unwrap();
                    }
                    self.types.insert(*id, kind);
                }
                S::Assign { place: Place::Element { base, index }, value } => {
                    // The stored value is a pure read. Do not introduce an
                    // evaluation order between two fallible computations.
                    if !matches!(value, E::Binding { .. } | E::Integer { .. } | E::Bool { .. })
                        && !matches!(value, E::WordCast { operand, .. } if
                            matches!(**operand, E::Binding { .. }) ||
                            matches!(**operand, E::WordShift { ref operand, .. } if matches!(**operand, E::Binding { .. }))) {
                        return Err(invalid("offset store expects a scalar value read"));
                    }
                    if let E::Binding { id } = **base {
                        if self.types.get(&id) == Some(&Exclusive) {
                            let slot = self.expect(unit, index, Size)?;
                            let value = self.expect(unit, value, Byte)?;
                            writeln!(self.code, "if ({slot} >= n{id}) return INVALID_RANGE;\nv{id}[{slot}] = {value};").unwrap();
                            continue;
                        }
                    }
                    if let Some((id, item @ (Byte | Bool), n)) = self.table(base) {
                        let at = self.expect(unit, index, Size)?;
                        let value = self.expect(unit, value, item)?;
                        writeln!(self.code, "if ({at} >= UINT64_C({n})) return INVALID_RANGE;").unwrap();
                        writeln!(self.code, "v{id}[{at}] = {value};").unwrap();
                        continue;
                    }
                    let slot = self.checked_slot(unit, base, index)?;
                    let value = self.expect(unit, value, Size)?;
                    writeln!(self.code, "{slot} = {value};").unwrap();
                }
                S::Assign { place: Place::Local { id }, value } if matches!(self.types.get(id), Some(Bytes(_))) => {
                    let Bytes(n) = self.types[id] else { unreachable!() };
                    match value {
                        E::Binding { id: src } if self.types.get(src) == Some(&Bytes(n)) => {
                            writeln!(self.code, "memmove(v{id}, v{src}, {n});").unwrap();
                        }
                        E::ArrayLiteral { length, elements } if *length == n && elements.len() as u64 == n => {
                            // Preserve the old array until every RHS read and
                            // checked computation has succeeded.
                            writeln!(self.code, "{{ uint8_t snapshot[{n}];").unwrap();
                            for (slot, expr) in elements.iter().enumerate() {
                                let byte = self.expect(unit, expr, Byte)?;
                                writeln!(self.code, "snapshot[{slot}] = {byte};").unwrap();
                            }
                            writeln!(self.code, "memcpy(v{id}, snapshot, {n}); }}").unwrap();
                        }
                        _ => return Err(invalid("expected a complete byte array of the same length")),
                    }
                }
                S::Assign { place: Place::Local { id }, value } if matches!(self.types.get(id), Some(I32 | Size | Word | Byte | Bool)) => {
                    let value = self.expect(unit, value, self.types[id])?;
                    writeln!(self.code, "v{id} = {value};").unwrap();
                }
                S::If { condition, then_branch, else_branch } => {
                    let condition = self.expect(unit, condition, Bool)?;
                    writeln!(self.code, "if ({condition}) {{").unwrap();
                    self.block(unit, then_branch)?;
                    self.code.push_str("} else {\n");
                    self.block(unit, else_branch)?;
                    self.code.push_str("}\n");
                }
                S::Block { statements } => {
                    self.code.push_str("{\n");
                    self.block(unit, statements)?;
                    self.code.push_str("}\n");
                }
                S::Break => self.code.push_str("break;\n"),
                S::Continue => self.code.push_str("continue;\n"),
                S::While { condition, body, .. } => {
                    // AstEnvelope validation checks the counted-loop measure.
                    self.code.push_str("for (;;) {\n");
                    let condition = self.expect(unit, condition, Bool)?;
                    writeln!(self.code, "if (!({condition})) break;").unwrap();
                    self.block(unit, body)?;
                    self.code.push_str("}\n");
                }
                S::For { iterator, pattern: Pattern::Binding { id }, body } => {
                    let (item, n, access) = match iterator {
                        E::RangeSlice { base, start, end: None }
                            if matches!(**start, E::Integer { ty: ScalarType::Usize, ref value } if value == "0") =>
                        {
                            let (Views(n), array) = self.expr(unit, base)? else {
                                return Err(invalid("expected an array of borrowed views"));
                            };
                            (View, n.to_string(), array)
                        }
                        E::Binding { .. } => {
                            let view = self.expect(unit, iterator, View)?;
                            (Byte, format!("{view}.n"), format!("{view}.p"))
                        }
                        _ => return Err(invalid("unsupported borrowed iterator")),
                    };
                    self.types.insert(*id, item);
                    writeln!(self.code, "for (uint64_t i{id}=0; i{id}<{n}; ++i{id}) {{").unwrap();
                    writeln!(self.code, "{} v{id} = {access}[i{id}];", item.c()?).unwrap();
                    self.block(unit, body)?;
                    self.code.push_str("}\n");
                }
                S::Match { scrutinee: input @ E::Binding { id }, arms, temporary: None }
                    if self.types.get(id) == Some(&View) => {
                    let view = self.expect(unit, input, View)?;
                    let mut join = None;
                    for (i, arm) in arms.iter().enumerate() {
                        if i != 0 { self.code.push_str("else "); }
                        match &arm.pattern {
                            Pattern::ByteString { bytes, length } if i + 1 < arms.len() && bytes.len() as u64 == *length =>
                                writeln!(self.code, "if (equal({view}, {})) {{", c11::literal(bytes)).unwrap(),
                            Pattern::Wildcard if i != 0 && i + 1 == arms.len() => self.code.push_str("{\n"),
                            _ => return Err(invalid("expected literal byte arms and final fallback")),
                        }
                        let [S::TempLet { id: dst, ty, initializer }] = arm.statements.as_slice() else {
                            return Err(invalid("expected one result per literal arm"));
                        };
                        let kind = Kind::of(ty)?;
                        if join.replace((*dst, kind)).is_some_and(|prev| prev != (*dst, kind)) {
                            return Err(invalid("inconsistent literal match results"));
                        }
                        // A reference to the scrutinee predates all arms.
                        // Other view results must use the static join path.
                        if kind == View && initializer == input {
                            if self.temps.insert(*dst) {
                                writeln!(self.declarations, "view v{dst};").unwrap();
                            }
                            writeln!(self.code, "v{dst} = {view};").unwrap();
                            self.types.insert(*dst, View);
                        } else {
                            self.block(unit, &arm.statements)?;
                        }
                        self.code.push_str("}\n");
                    }
                    if join.is_none() { return Err(invalid("empty literal match")); }
                }
                S::Match { scrutinee: E::DirectCall { reference, arguments,
                signature: DirectCallSignature::Checked { checked_scalar } }, arms, temporary: None }
                    if self.signed_result && unit.caller.member.is_some() => {
                    let (dst, reject) = checked_join(arms)?;
                    let [arg] = arguments.as_slice() else { return Err(invalid("checked call arity")); };
                    if checked_scalar.parameters != [ScalarType::I32] || checked_scalar.result != ScalarType::I32
                        || self.types.contains_key(&dst) || !self.temps.insert(dst) {
                        return Err(invalid("invalid checked I32 join"));
                    }
                    let helper = unit.helper(reference, &DirectCallSignature::Scalar(checked_scalar.clone()))?;
                    let input = self.expect(unit, arg, I32)?;
                    writeln!(self.declarations, "int32_t v{dst};").unwrap();
                    writeln!(self.code, "if ({helper}(&v{dst}, {input})) {{").unwrap();
                    self.block(unit, reject)?;
                    self.code.push_str("}\n");
                    self.types.insert(dst, I32);
                }
                S::Match { scrutinee, arms, temporary: None } => {
                    let [hit, miss] = arms.as_slice() else { return Err(invalid("expected byte predicate")); };
                    let (Pattern::ByteRanges { ranges }, Pattern::Wildcard) = (&hit.pattern, &miss.pattern)
                        else { return Err(invalid("unsupported byte pattern")); };
                    let value = self.expect(unit, scrutinee, Byte)?;
                    let test = ranges.iter().map(|r| format!(
                        "((unsigned)({value}) - {}u <= {}u)", r.start, r.end - r.start
                    )).collect::<Vec<_>>().join(" || ");
                    writeln!(self.code, "if ({test}) {{").unwrap();
                    self.block(unit, &hit.statements)?;
                    self.code.push_str("} else {\n");
                    self.block(unit, &miss.statements)?;
                    self.code.push_str("}\n");
                }
                S::Discard { value: E::PackageCall { reference, signature, arguments } } => {
                    let [E::Binding { id }, input] = arguments.as_slice() else {
                        return Err(invalid("expected loop append operands"));
                    };
                    let providers = unit.providers.ok_or_else(|| invalid("missing append providers"))?;
                    if self.output != Some(*id) || !matches!(providers.operation(reference, signature)?, Operation::Append) {
                        return Err(invalid("expected selected append on the live output"));
                    }
                    let view = self.expect(unit, input, View)?;
                    writeln!(self.code, "append(live, {view});").unwrap();
                }
                S::Return { value: E::Binding { id } } if self.output == Some(*id) => {
                    self.code.push_str("*out = llmlang_buffer_take(live); return 0;\n");
                }
                S::Return { value } if !self.vector_result => {
                    let result = self.expect(unit, value, if self.bool_result { Bool } else if self.signed_result { I32 } else { Size })?;
                    writeln!(self.code, "*out = {result}; return 0;").unwrap();
                }
                S::Return { value: E::DirectCall { reference, signature, arguments } } => {
                    if self.output.is_some() { return Err(invalid("tail call with live output")); }
                    // This frame precedes the first owner. Forward the result slot
                    // exactly once. Failure leaves it untouched, and any live
                    // callee owners are disposed of by the callee's schedule.
                    let DirectCallSignature::Borrowed { parameters, .. } = signature else {
                        return Err(invalid("expected borrowed vector call"));
                    };
                    if arguments.len() != parameters.len() {
                        return Err(invalid("wrong vector call arity"));
                    }
                    let symbol = unit.owner_helper(reference, signature)?;
                    let mut inputs = String::new();
                    for argument in arguments {
                        write!(inputs, ", {}", self.expect(unit, argument, View)?).unwrap();
                    }
                    writeln!(self.code, "return {symbol}(out{inputs});").unwrap();
                }
                S::Return { .. } => {
                    let mut slots = Slots::default();
                    for (&id, kind) in &self.types {
                        match kind {
                            View => { slots.views.insert(id); }
                            Size => { slots.sizes.insert(id); }
                            _ => (),
                        }
                    }
                    let steps = slots.schedule(std::slice::from_ref(stmt), unit.providers.ok_or_else(|| invalid("missing vector providers"))?)?;
                    self.code.push_str(&c11::checked_steps(&steps));
                }
                _ => return Err(invalid("unsupported operation before ownership")),
            }
        }
        for id in locals {
            self.types.remove(&id);
        }
        Ok(())
    }

    fn prefix(unit: &mut Unit, parameters: &[BodyType], statements: &[S]) -> Result<(Self, String)> {
        let mut frame = Self { vector_result: true, ..Default::default() };
        let mut params = String::new();
        for (i, ty) in parameters.iter().enumerate() {
            let kind = Kind::of(ty)?;
            frame.types.insert(i as u32, kind);
            write!(params, ", {} v{i}", kind.c()?).unwrap();
        }
        frame.block(unit, statements)?;
        Ok((frame, params))
    }
}

pub(super) fn parser(caller: &Publication, interface: &str, member: SourceTarget) -> Result<Witness> {
    let root = caller.select(interface)?;
    if (root.arch.as_str(), root.os.as_str()) != member.pair()
        || root.provided_contract_hash != ast::empty_length_contract()
        || !root.named_text.as_ref().is_some_and(|text| text.is_borrowed_parser() || text.is_token_decimal()
            || text.frame_layout_body().is_ok_and(|matched| matched.is_some_and(|(layout, calls)|
                ast::source_layout_pins(&root.os).is_ok_and(|pins| pins == calls.each_ref().map(|c| c.impl_hash.as_str()))
                    && serde_json::to_value(layout).is_ok_and(|v| v == root.canonical_body)))
            || text.frame_leaf().is_some_and(|body| serde_json::to_value(body).is_ok_and(|v| v == root.canonical_body["body"])))
    {
        return Err(invalid("expected selected member-scoped borrowed parser"));
    }
    let envelope: AstEnvelope = serde_json::from_value(root.canonical_body)?;
    envelope.validate()?;
    render(caller, member, &envelope.body, BTreeMap::new())
}

pub(super) fn render(
    caller: &Publication, member: SourceTarget, body: &ast::ScalarBody,
    selected_calls: BTreeMap<String, String>,
) -> Result<Witness> {
    let mut unit = Unit {
        selected_calls, caller, providers: None, definitions: String::new(), rust: String::new(),
        helpers: BTreeMap::new(), active: BTreeSet::new(), compiled: BTreeMap::new(),
    };
    if unit.selected_calls.is_empty() {
        unit.function(body, None, "checked_run")?;
    } else {
        if !matches!(body.parameters.as_slice(), [input, BodyType::Scalar(ScalarType::U8)] if *input == view_type())
            || body.result != BodyType::Scalar(ScalarType::Bool) {
            return Err(invalid("expected a byte predicate with scalar argument"));
        }
        let mut frame = Frame { bool_result: true, ..Default::default() };
        frame.types.insert(0, Kind::View);
        frame.types.insert(1, Kind::Byte);
        frame.block(&mut unit, &body.statements)?;
        if unit.compiled.keys().collect::<BTreeSet<_>>() != unit.selected_calls.values().collect::<BTreeSet<_>>() {
            return Err(invalid("incomplete selected predicate closure"));
        }
        match member {
            SourceTarget::Rust => {
                for (literal, selected) in &unit.selected_calls {
                    writeln!(unit.rust, "use self::helper_{selected} as helper_{literal};").unwrap();
                }
                rust_control::function(&mut unit.rust, "pub fn run", &body.parameters, &frame, &body.statements, None)?;
            }
            SourceTarget::C => writeln!(unit.definitions,
                "int checked_run(_Bool *out, view v0, uint8_t v1) {{\n{}{}\n}}",frame.declarations,frame.code).unwrap(),
            _ => return Err(invalid("unsupported predicate member")),
        }
    }
    let source = match member {
        SourceTarget::Rust => format!(
            "#[cfg(not(target_pointer_width = \"64\"))]\ncompile_error!(\"requires 64-bit usize\");\n{}",
            unit.rust),
        SourceTarget::C => format!("{}enum {{ ARITHMETIC_OVERFLOW = 1, INVALID_RANGE = 2 }};\n{}",
            c11::BORROWED_PRELUDE, unit.definitions),
        _ => return Err(invalid("unsupported parser member")),
    };
    Ok(Witness { source, selection: json!({
        "member":member.pair(), "caller":caller.provenance()?, "direct_helpers":unit.helpers,
        "execution":"Unsupported",
    }) })
}

pub(super) fn lower(
    caller: &Publication, providers: &Providers, parameters: &[BodyType], statements: &[S],
) -> Result<(String, BTreeMap<String, Value>)> {
    let mut unit = Unit {
        helpers: BTreeMap::new(), rust: String::new(),
        selected_calls: BTreeMap::new(), caller, providers: Some(providers), definitions: String::new(), active: BTreeSet::new(), compiled: BTreeMap::new(),
    };
    let (params, code) = unit.vector(parameters, statements, None)?;
    if caller.member == Some(SourceTarget::Rust) {
        let mut source = include_str!("../../server/bootstrap_vector_runtime.rs").to_owned();
        source.push_str(&unit.rust);
        return Ok((source, unit.helpers));
    }
    Ok((format!("{}\nenum {{ ARITHMETIC_OVERFLOW = 1, INVALID_RANGE = 2 }};\n{}\n\
        int checked_run(llmlang_buffer *out{params}) {{\n{code}\n}}\n",
        c11::PRELUDE, unit.definitions), unit.helpers))
}

impl Unit<'_, '_> {
    fn vector(&mut self, parameters: &[BodyType], statements: &[S], symbol: Option<&str>) -> Result<(String, String)> {
        let providers = self.providers.ok_or_else(|| invalid("missing vector providers"))?;
        let first = statements.iter().position(|s| matches!(s, S::Let { ty, .. } if *ty == owner_type()))
            .or_else(|| matches!(statements.last(), Some(S::Return { value: E::DirectCall { .. } }))
                .then_some(statements.len()))
            .ok_or_else(|| invalid("missing vector construction or direct return"))?;
        let (mut frame, params) = Frame::prefix(self, parameters, &statements[..first])?;
        if statements[first..].iter().any(|s| matches!(s, S::While { .. } | S::For { .. })) {
            let [S::Let { id, initializer, .. }, rest @ ..] = &statements[first..] else {
                return Err(invalid("expected a single loop output"));
            };
            let Init::Copy(input) = Slots::default().init(initializer, providers)? else {
                return Err(invalid("expected a fresh loop output"));
            };
            if !matches!(rest.last(), Some(S::Return { value: E::Binding { id: result } }) if result == id) {
                return Err(invalid("expected final transfer of the loop output"));
            }
            let seed = frame.expect(self, input, Kind::View)?;
            writeln!(frame.code, "append(live, {seed});").unwrap();
            frame.output = Some(*id);
            frame.block(self, rest)?;
            let name = symbol.map(|s| format!("fn {s}")).unwrap_or_else(|| "pub fn run".into());
            if self.caller.member == Some(SourceTarget::Rust) {
                rust_control::function(&mut self.rust, &name, parameters, &frame, statements, Some(&[]))?;
            }
            // The wrapper owns the slot across every ordinary return of the
            // worker, including checked arithmetic, range and helper errors.
            // A successful move resets it. Fatal reservation never returns.
            let worker = format!("{}_loop", symbol.unwrap_or("checked_run"));
            let args = (0..parameters.len()).map(|i| format!(", v{i}")).collect::<String>();
            writeln!(self.definitions, "static int {worker}(llmlang_buffer *out, llmlang_buffer *live{params}) {{\n{}{}\n}}",
                     frame.declarations, frame.code).unwrap();
            return Ok((params, format!("llmlang_buffer live = LLMLANG_BUFFER_EMPTY;\nint status = {worker}(out, &live{args});\nif (live.data) llmlang_buffer_release(&live);\nreturn status;\n")));
        }
        let views = parameters.iter().enumerate().filter_map(|(i, ty)|
            (*ty == view_type()).then_some(i as u32)).collect();
        let bytes = statements[..first].iter().filter_map(|s| match s {
            S::Let { id, ty: BodyType::Array { length, element }, .. }
                if **element == BodyType::Scalar(ScalarType::U8) => Some((*id, *length)),
            _ => None,
        }).collect();
        let slots = Slots { views, bytes, ..Default::default() };
        let steps = if first == statements.len() {
            Vec::new()
        } else {
            slots.schedule(&statements[first..], providers)?
        };
        if self.caller.member == Some(SourceTarget::Rust) {
            let name = symbol.map(|s| format!("fn {s}")).unwrap_or_else(|| "pub fn run".into());
            rust_control::function(&mut self.rust, &name, parameters,
                                   &frame, &statements[..first], Some(&steps))?;
        }
        Ok((params, format!("{}{}{}", frame.declarations, frame.code, c11::checked_steps(&steps))))
    }
}

#[cfg(test)]
mod offset_tests;

// Exercise the actual maintained Linux row through both renderers without
// changing its scope. This test never issues source-member evidence.
#[cfg(test)]
#[test]
fn quoted_renderer_walk() {
    let packages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let load = |name: &str| crate::load(&packages.join(name),
        &[crate::CALLABLE_EFFECTS_LANGUAGE_VERSION], Default::default()).unwrap();
    let root = load("bootstrap_rust_compiller");
    let stdlib = load("stdlib");
    let builtin = load("builtin");
    let version = root.tables["versions"].keys().next().unwrap();
    let caller = Publication::new(&root, version).unwrap();
    let (api, _) = root.tables["interfaces"].iter()
        .find(|(_,r)| r["name"] == "bootstrap_rust_compiller.rewrite_renderer").unwrap();
    let selected = caller.select(api).unwrap();
    let text = selected.named_text.unwrap();
    let [copy, append] = text.package_references.as_slice() else { panic!() };
    let mut rewrite = text.source_rewrite().unwrap().unwrap();
    let mut checked = Vec::new();
    assert!(rewrite.quoted_requests(copy, append, |bytes| checked.extend_from_slice(bytes)).unwrap());
    assert!(checked.starts_with(&rewrite.prefix) && checked.len() > rewrite.prefix.len());
    let ast: AstEnvelope = serde_json::from_value(selected.canonical_body).unwrap();
    ast.validate().unwrap();
    assert_eq!(ast.body, rewrite.project(copy,append).unwrap());
    let c = super::lower(&root,version,api,&stdlib,&builtin).unwrap();
    let mut rust = include_str!("../../server/bootstrap_vector_runtime.rs").to_owned();
    rust_control::function(&mut rust,"pub fn run",&ast.body.parameters,&Frame::default(),
        &ast.body.statements,Some(&[])).unwrap();
    if let Some(path) = std::env::var_os("TEST_QUOTED_RENDERER") {
        let dir = std::path::Path::new(&path);
        std::fs::write(dir.join("walk.c"),c).unwrap();
        std::fs::write(dir.join("walk.rs"),rust).unwrap();
        std::fs::write(dir.join("expected.rs"),checked).unwrap();
        std::fs::write(dir.join("guard"),&rewrite.input).unwrap();
    }
    // Keep the real table and seed. A malformed quote after an actual
    // replacement must reject the entire result, including the live prefix.
    for tail in [b"\"".as_slice(), b"'\\", b"\"\\\"", b"'\\'"] {
        rewrite.input = [rewrite.operands[0].as_slice(), tail].concat();
        assert!(!rewrite.quoted_requests(copy,append, |_| {}).unwrap());
    }
    rewrite.operands[0].push(b'"');
    assert!(rewrite.quoted_requests(copy,append, |_| {}).is_err());
}
