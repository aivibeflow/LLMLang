//! Resolve expressions at the point of evaluation. A local holds a snapshot
//! reference or a temporary, never a place to reload after a later write.
use super::*;
use llmlang_spg::named_function_text::record_mutation::Read;
use llmlang_spg::structure_layout::TargetAbiProfile;

pub(super) fn variants<'a>(package: &'a Package, pin: &str) -> Result<&'a [Value]> {
    let row = package.tables["constants"].get(pin).ok_or_else(|| validation("missing record enum"))?;
    llmlang_spg::structure_layout::record_enum_geometry(pin, row).map_err(validation)?;
    let d = &row["canonical_declaration"];
    if d["copy_policy"] != "copyable" && !has_payload(d["variants"].as_array().expect("validated enum")) {
        return Err(validation("whole unit enum projection requires a copyable enum"));
    }
    Ok(d["variants"].as_array().expect("validated enum"))
}

pub(super) fn has_payload(variants: &[Value]) -> bool {
    variants.iter().any(|v| v["payload"] != json!([]))
}

pub(super) fn ordinal(package: &Package, pin: &str, name: &str) -> Result<usize> {
    variants(package, pin)?.iter().position(|v| v["name"] == name)
        .ok_or_else(|| validation("unknown variant of the selected enum"))
}

pub(super) struct Inputs<'a> {
    pub package: &'a Package,
    pub parameters: usize,
    pub fields: &'a BTreeMap<Vec<String>, String>,
    pub abi: &'a TargetAbiProfile,
    pub reads: &'a mut Vec<Value>,
    pub calculations: &'a mut Vec<Value>,
    pub branch: &'static str,
}

impl Inputs<'_> {
    // A bound forbidden enum is a complete fresh constructor or a move
    // from another local. Neither a field nor a scalar match binding can
    // supply such a value. The only branch in this spine exits immediately.
    pub fn transfer(&mut self, v: &Read, locals: &mut [Value], at: usize) -> Result<Value> {
        let value = self.read(v,locals,at)?;
        if let Read::Slot(id) = v {
            if value.get("enum_value").is_some() {
                let pin = value["kind"].as_str().ok_or_else(|| validation("missing enum identity"))?;
                if self.package.tables["constants"][pin]["canonical_declaration"]["copy_policy"] == "forbidden" {
                    locals[*id - self.parameters] = Value::Null;
                }
            }
        }
        Ok(value)
    }

    pub fn read(&mut self, v: &Read, locals: &[Value], at: usize) -> Result<Value> {
        let path = match v {
            Read::I64(value) => return Ok(json!({"value":value,"kind":"I64"})),
            Read::Bool(value) => return Ok(json!({"value":value,"kind":"Bool"})),
            Read::Pod(literal) => {
                let (kind,value) = literal.typed(self.abi).map_err(validation)?;
                if literal.is_word() && !self.fields.values().any(|ty| ty == kind) {
                    return Err(validation("word conversion lacks a corresponding record field"));
                }
                return Ok(json!({"value":value,"kind":kind}));
            }
            Read::Variant {constant_hash,name} | Read::Payload {constant_hash,name,..} => {
                if !self.fields.values().any(|ty| ty == constant_hash) {
                    return Err(validation("enum does not occur in selected record"));
                }
                let tag = ordinal(self.package, constant_hash, name)?;
                let variants = variants(self.package,constant_hash)?;
                let expected = variants[tag]["payload"].as_array().expect("validated payload");
                let values = match v { Read::Payload {values,..} => values.as_slice(), _ => &[] };
                if expected.len() != values.len() { return Err(validation("wrong enum payload arity")); }
                if has_payload(variants) {
                    let mut args = Vec::new();
                    for (arg,ty) in values.iter().zip(expected) {
                        let value = self.read(arg,locals,at)?;
                        if value["kind"] != *ty { return Err(validation("wrong enum payload type")); }
                        args.push(value["value"].clone());
                    }
                    return Ok(json!({"kind":constant_hash,"enum_value":{"tag":tag,"args":args}}));
                }
                return Ok(json!({"value":tag,"kind":constant_hash,"variant":name}));
            }
            Read::Select {path,arms} => {
                let pin = self.fields.get(path).ok_or_else(|| validation("unknown enum place"))?;
                let variants = variants(self.package,pin)?;
                if !has_payload(variants) {
                    return Err(validation("expected exhaustive scalar-payload match"));
                }
                let mut cases = vec![Value::Null; variants.len()];
                let mut guarded = vec![None; variants.len()];
                let mut kind = Value::Null;
                for arm in arms {
                    if pin != &arm.constant_hash { return Err(validation("match arm selects another enum")); }
                    let tag = variants.iter().position(|v| v["name"] == arm.name)
                        .ok_or_else(|| validation("unknown enum pattern"))?;
                    let expected = variants[tag]["payload"].as_array().expect("validated payload");
                    if !cases[tag].is_null() || arm.arity != expected.len() {
                        return Err(validation("duplicate arm or wrong pattern arity"));
                    }
                    let (ty,mut projection) = if let Read::Slot(slot) = &arm.result {
                        let ty = expected.get(*slot).ok_or_else(|| validation("missing payload slot"))?.clone();
                        (ty,json!({"slot":slot}))
                    } else {
                        let literal = self.read(&arm.result,&[],at)?;
                        (literal["kind"].clone(),json!({"literal":literal["value"]}))
                    };
                    if !kind.is_null() && kind != ty { return Err(validation("match arm types differ")); }
                    kind = ty;
                    if let Some(slot) = arm.guard {
                        if expected.get(slot).is_none_or(|ty| ty != "Bool") || guarded[tag].is_some() {
                            return Err(validation("expected one Boolean payload guard before its fallback"));
                        }
                        guarded[tag] = Some((slot,projection));
                    } else {
                        if let Some((slot,hit)) = guarded[tag].take() {
                            projection = json!({"guard":slot,"hit":hit,"miss":projection});
                        }
                        cases[tag] = projection;
                    }
                }
                if cases.iter().any(Value::is_null) {
                    return Err(validation("missing unguarded enum fallback"));
                }
                let temp = self.calculations.len();
                self.reads.push(json!({"source":path,"source_at":at,"kind":pin}));
                self.calculations.push(json!({"temp":temp,"kind":kind,"at":at,"branch":self.branch,
                    "op":"select","constant_hash":pin,"source":path,"cases":cases}));
                return Ok(json!({"temp":temp,"kind":kind}));
            }
            Read::Binary {op,left,right} => {
                let left = self.read(left,locals,at)?;
                let right = self.read(right,locals,at)?;
                let kind = left["kind"].as_str().ok_or_else(|| validation("missing operand type"))?;
                if right["kind"] != kind || !(llmlang_spg::scalar_integer_kind(kind).is_some()
                    || matches!(kind,"IWord"|"UWord")) {
                    return Err(validation("record arithmetic requires matching integer operands"));
                }
                let temp = self.calculations.len();
                self.calculations.push(json!({"temp":temp,"kind":kind,"at":at,"branch":self.branch,
                    "op":op,"left":left,"right":right}));
                return Ok(json!({"temp":temp,"kind":kind}));
            }
            Read::WordCast {value,target} | Read::FixedCast {value,target,..} => {
                let value = self.read(value,locals,at)?;
                let source = value["kind"].as_str().ok_or_else(|| validation("missing cast operand"))?;
                if matches!(v,Read::FixedCast {annotated:true,..}) && llmlang_spg::scalar_integer_kind(source).is_none() {
                    return Err(validation("fixed integer binding cannot implicitly convert a word"));
                }
                let word = match (source,target.as_str()) {
                    (a,b) if llmlang_spg::scalar_integer_kind(a).is_some() && llmlang_spg::scalar_integer_kind(b).is_some() => None,
                    (fixed,word @ ("IWord"|"UWord")) | (word @ ("IWord"|"UWord"),fixed)
                        if llmlang_spg::scalar_integer_kind(fixed).is_some()
                            && fixed.starts_with('I') == word.starts_with('I') => Some(word),
                    _ => return Err(validation("expected explicit same-sign word conversion")),
                };
                if word.is_some_and(|word| !self.fields.values().any(|ty| ty == word)) {
                    return Err(validation("word conversion requires corresponding record field"));
                }
                let temp = self.calculations.len();
                self.calculations.push(json!({"temp":temp,"kind":target,"at":at,"branch":self.branch,
                    "op":"convert","left":value}));
                return Ok(json!({"temp":temp,"kind":target}));
            }
            Read::Slot(id) => return id.checked_sub(self.parameters)
                .and_then(|i| locals.get(i)).filter(|v| !v.is_null()).cloned()
                .ok_or_else(|| validation("missing snapshot or use after enum move")),
            Read::Path(path) => path.clone(),
            Read::Field {slot:0,field} => vec![field.clone()],
            _ => return Err(validation("expected qualified scalar read")),
        };
        let kind = self.fields.get(&path).ok_or_else(|| validation("unknown parent field path"))?;
        if kind.len() == 64 && has_payload(variants(self.package,kind)?) {
            return Err(validation("payload fields require exhaustive projection"));
        }
        let input = json!({"source":path,"source_at":at,"kind":kind});
        self.reads.push(input.clone());
        Ok(input)
    }
}
