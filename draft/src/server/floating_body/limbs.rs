//! A proof cut for the normalized restoring square-root loop. Match the
//! entire unrolled IR. Use the ordinary expression evaluator on a symbolic
//! trial and require an unconditional solver proof of its equivalence and
//! definedness. Wide values live only in the SMT model.
use super::*;
use crate::float_verification::{block, Reader, Tail};
use std::sync::OnceLock;

fn trial(i: usize, hi: &str, lo: &str) -> String {
    let j = i - 1;
    format!(
        r#"
        let xh{i} = (h{j} << 1u32) | (l{j} >> 31u32);
        let xl{i} = (l{j} << 1u32) & mask;
        let sum{i} = ((rl{j} << 1u32) & mask) | {lo};
        let th{i} = ((rh{j} << 1u32) | (rl{j} >> 31u32)) | {hi};
        let tl{i} = sum{i} & mask;
        let dl{i} = (xl{i} | carry) - tl{i};
        let dh{i} = ((xh{i} | 0x4000000000u64) - th{i}) - ((dl{i} >> 32u32) ^ 1u64);
        let take{i} = dh{i} & 0x2000000000u64 == 0u64;
        let rh{i} = if take{i} {{ rh{j} | {hi} }} else {{ rh{j} }};
        let rl{i} = if take{i} {{ rl{j} | {lo} }} else {{ rl{j} }};
        let h{i} = (if take{i} {{ dh{i} }} else {{ xh{i} }}) & 0x1fffffffffu64;
        let l{i} = (if take{i} {{ dl{i} }} else {{ xl{i} }}) & mask;
    "#
    )
}

fn ir(text: &str) -> Json {
    block(
        &syn::parse_str(text).expect("internal restoring syntax"),
        Tail::Function,
        Reader::ProofFragment,
    )
    .expect("internal restoring IR")
}

// Arithmetic observation positions are diagnostic metadata only.
fn without_positions(mut ir: Json) -> Json {
    fn visit(value: &mut Json) {
        if let Some(children) = value.as_array_mut() {
            for child in children {
                visit(child);
            }
        } else if let Some(fields) = value.as_object_mut() {
            fields.remove("line");
            fields.remove("column");
        }
    }
    visit(&mut ir);
    ir
}

fn template(shift: u32) -> Json {
    let mut code = format!(
        "{{ let m = f80::significand(value);
        let mask = 0xffffffffu64; let carry = 0x100000000u64;
        let rh0 = 0x800000000u64; let rl0 = 0u64;
        let h0 = (m >> {}u32) - rh0; let l0 = (m << {shift}u32) & mask;",
        32 - shift
    );
    for i in 1..=67 {
        let bit = 1u128 << (67 - i);
        code += &trial(
            i,
            &format!("{}u64", bit >> 32),
            &format!("{}u64", bit & 0xffffffff),
        );
    }
    code += "let truncated = (rh67 << 28u32) | (rl67 >> 4u32);
        let guard = rl67 & 8u64 != 0u64;
        let sticky = (rl67 & 7u64) | h67 | l67;
        let up = guard && (sticky != 0u64 || truncated & 1u64 != 0u64);
        let rounded = if up { truncated + 1u64 } else { truncated };
        f80::from_words(0x3fffu16, rounded | 0x8000000000000000u64) }";
    without_positions(ir(&code))
}

const W: Sort = Sort::Word(128);
fn split(f: &mut Formula, word: Symbol) -> [Term; 2] {
    let high = f.extract(word, 95, 32);
    let low = f.extract(word, 31, 0);
    let low = f.apply(Sort::Word(64), "(_ zero_extend 32)", &[low]);
    [Term::new(Kind("U64"), high), Term::new(Kind("U64"), low)]
}
fn step(f: &mut Formula, r: Symbol, w: Symbol, b: Symbol, op: &str) -> (Symbol, Symbol) {
    let one = f.bv(128, 1);
    let twice = f.apply(W, "bvshl", &[w, one]);
    let root = f.apply(W, "bvshl", &[r, one]);
    let trial = f.apply(W, op, &[root, b]);
    let offset = f.bv(128, 1 << 70);
    let left = f.apply(W, "bvor", &[twice, offset]);
    let diff = f.apply(W, "bvsub", &[left, trial]);
    let sign = f.bv(128, 1 << 69);
    let masked = f.apply(W, "bvand", &[diff, sign]);
    let zero = f.bv(128, 0);
    let take = f.equal(masked, zero);
    let next = f.apply(W, "bvor", &[r, b]);
    let root = f.ite(take, next, r);
    let rem = f.ite(take, diff, twice);
    let mask = f.bv(128, (1 << 69) - 1);
    (root, f.apply(W, "bvand", &[rem, mask]))
}
impl Body<'_> {
    fn trial_lemma(&mut self, f: &mut Formula) -> Result<Symbol> {
        // Arbitrary bounded limbs. Root starts at 2^67 and only ORs
        // in lower bits. The low 69 remainder bits are kept on each step.
        let mut arbitrary = |width: u32| -> Result<Symbol> {
            let a = f.input(Kind("U64"))?.bits;
            let b = f.input(Kind("U64"))?.bits;
            let all = f.apply(W, "concat", &[a, b]);
            let mask = f.bv(128, (1 << width) - 1);
            Ok(f.apply(W, "bvand", &[all, mask]))
        };
        let r = arbitrary(68)?;
        let w = arbitrary(69)?;
        let b = arbitrary(67)?;
        let [rh, rl] = split(f, r);
        let [h, l] = split(f, w);
        let [hi, lo] = split(f, b);
        let mut env = Environment::from([
            ("rh0".into(), rh),
            ("rl0".into(), rl),
            ("h0".into(), h),
            ("l0".into(), l),
            ("hi".into(), hi),
            ("lo".into(), lo),
        ]);
        env.insert("carry".into(), Term::new(Kind("U64"), f.bv(64, 1 << 32)));
        env.insert("mask".into(), Term::new(Kind("U64"), f.bv(64, 0xffffffff)));
        let (nr, nw) = step(f, r, w, b, "bvor");
        // Use addition in the wide recurrence only after proving the
        // OR/add law and establishing its premise at each individual step.
        let one = f.bv(128, 1);
        let left = f.apply(W, "bvshl", &[r, one]);
        let both = f.apply(W, "bvand", &[left, b]);
        let zero = f.bv(128, 0);
        let disjoint = f.equal(both, zero);
        let or = f.apply(W, "bvor", &[left, b]);
        let add = f.apply(W, "bvadd", &[left, b]);
        let same = f.equal(or, add);
        let law = f.apply(Sort::Bool, "=>", &[disjoint, same]);
        self.limb_lemmas.insert(law);
        let [rh, rl] = split(f, nr);
        let [h, l] = split(f, nw);
        let outer = std::mem::take(&mut self.definedness);
        let yes = f.boolean(true);
        let mut checks = vec![];
        for (name, expected) in [("rh1", rh), ("rl1", rl), ("h1", h), ("l1", l)] {
            let code = ir(&format!("{{ {} {name} }}", trial(1, "hi", "lo")));
            let actual = self.block(f, &code, &env, yes, 0)?.term()?;
            checks.push(f.equal(actual.bits, expected.bits));
        }
        for (path, guards) in std::mem::replace(&mut self.definedness, outer) {
            let safe = f.and(&guards.into_iter().collect::<Vec<_>>());
            checks.push(f.apply(Sort::Bool, "=>", &[path, safe]));
        }
        Ok(f.and(&checks))
    }

    pub(super) fn restoring_limbs(
        &mut self,
        f: &mut Formula,
        body: &Json,
        inputs: &Environment,
        path: Symbol,
        depth: usize,
    ) -> Result<Option<Expr>> {
        let Some(stmts) = body[0].as_array().filter(|s| s.len() == 7 + 67 * 12 + 5) else {
            return Ok(None);
        };
        static PATTERNS: OnceLock<[Json; 2]> = OnceLock::new();
        let normalized = without_positions(body.clone());
        let Some(band) = PATTERNS
            .get_or_init(|| [template(4), template(5)])
            .iter()
            .position(|pattern| pattern == &normalized)
        else {
            return Ok(None);
        };
        let lemma = self.trial_lemma(f)?;
        self.limb_lemmas.insert(lemma);
        let m = f.f80_words(
            "significand",
            &[*inputs
                .get("value")
                .ok_or_else(|| invalid("missing F80 input"))?],
        )?;
        let mut r = f.bv(128, 1 << 67);
        let wide = f.apply(W, "(_ zero_extend 64)", &[m.bits]);
        let shift = f.bv(128, 4 + band as u128);
        let radix = f.apply(W, "bvshl", &[wide, shift]);
        let mut w = f.apply(W, "bvsub", &[radix, r]);
        // Check the actual prefix including its checked subtraction and
        // both halves of the initial remainder before using the induction.
        let bound = f.bv(128, 1 << 69);
        let bounded = f.apply(Sort::Bool, "bvult", &[w, bound]);
        self.definedness.entry(path).or_default().insert(bounded);
        let [rh, rl] = split(f, r);
        let [h, l] = split(f, w);
        for (name, expected) in [("rh0", rh), ("rl0", rl), ("h0", h), ("l0", l)] {
            let code = json!([&stmts[..7], ir(&format!("{{ {name} }}"))[1]]);
            let actual = self.block(f, &code, inputs, path, depth + 1)?.term()?;
            self.definedness
                .entry(path)
                .or_default()
                .insert(f.equal(actual.bits, expected.bits));
        }
        for i in (0..67).rev() {
            let bit = f.bv(128, 1 << i);
            let one = f.bv(128, 1);
            let left = f.apply(W, "bvshl", &[r, one]);
            let both = f.apply(W, "bvand", &[left, bit]);
            let zero = f.bv(128, 0);
            self.definedness
                .entry(path)
                .or_default()
                .insert(f.equal(both, zero));
            (r, w) = step(f, r, w, bit, "bvadd");
        }
        let [rh, rl] = split(f, r);
        let [h, l] = split(f, w);
        let env = Environment::from([
            ("rh67".into(), rh),
            ("rl67".into(), rl),
            ("h67".into(), h),
            ("l67".into(), l),
        ]);
        let tail = json!([&stmts[stmts.len() - 5..], body[1]]);
        self.block(f, &tail, &env, path, depth + 1).map(Some)
    }
}
