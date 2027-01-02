//! Typed SMT-LIB terms for the bit-exact floating-point proof fragment.

use super::{f80_literal, Result, ServerError};
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Sort {
    Bool,
    Word(u32),
    Float(u32, u32),
}

impl std::fmt::Display for Sort {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bool => out.write_str("Bool"),
            Self::Word(width) => write!(out, "(_ BitVec {width})"),
            Self::Float(exponent, significand) => {
                write!(out, "(_ FloatingPoint {exponent} {significand})")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kind(pub &'static str);

const INTEGER_OPTIONS: [(Kind, Kind); 8] = [
    (Kind("Option<I8>"), Kind("I8")),
    (Kind("Option<I16>"), Kind("I16")),
    (Kind("Option<I32>"), Kind("I32")),
    (Kind("Option<I64>"), Kind("I64")),
    (Kind("Option<U8>"), Kind("U8")),
    (Kind("Option<U16>"), Kind("U16")),
    (Kind("Option<U32>"), Kind("U32")),
    (Kind("Option<U64>"), Kind("U64")),
];

impl Kind {
    pub fn integer_option_payload(self) -> Option<Kind> {
        INTEGER_OPTIONS.iter().find_map(|&(option, payload)| (option == self).then_some(payload))
    }

    fn integer_option(self) -> Result<Kind> {
        INTEGER_OPTIONS.iter().find_map(|&(option, payload)| (payload == self).then_some(option))
            .ok_or_else(|| invalid("floating proofs support options of fixed-width integers"))
    }

    pub fn parse(kind: &str) -> Result<Self> {
        if let Some((option, _)) = INTEGER_OPTIONS.iter().find(|(option, _)| option.0 == kind) {
            return Ok(*option);
        }
        let kind = match kind {
            "Bool" => "Bool",
            "I8" => "I8",
            "I16" => "I16",
            "I32" => "I32",
            "I64" => "I64",
            "U8" => "U8",
            "U16" => "U16",
            "U32" => "U32",
            "U64" => "U64",
            "U128" => "U128",
            "F16" => "F16",
            "F32" => "F32",
            "F64" => "F64",
            "F80" => "F80",
            "E4M3FN" | "F8E4M3FN" => "F8E4M3FN",
            "E5M2" | "F8E5M2" => "F8E5M2",
            _ => {
                return Err(invalid(format!(
                    "unsupported floating fragment type {kind:?}"
                )))
            }
        };
        Ok(Self(kind))
    }

    pub fn width(self) -> Result<u32> {
        if let Some(payload) = self.integer_option_payload() {
            Ok(payload.width()? + 1)
        } else if let Some((exponent, significand)) = self.ieee() {
            Ok(exponent + significand)
        } else if self.0 == "F8E4M3FN" {
            Ok(8)
        } else if self.word() {
            Ok(self.0[1..].parse().expect("word width"))
        } else {
            Err(invalid("expected a bit-vector operand"))
        }
    }

    pub fn word(self) -> bool {
        self.0.starts_with(['I', 'U'])
    }

    pub fn signed(self) -> bool {
        self.0.starts_with('I')
    }

    pub fn float(self) -> bool {
        self.0.starts_with('F')
    }

    pub fn ieee(self) -> Option<(u32, u32)> {
        Some(match self.0 {
            "F16" => (5, 11),
            "F32" => (8, 24),
            "F64" => (11, 53),
            "F80" => (15, 64),
            "F8E5M2" => (5, 3),
            _ => return None,
        })
    }

    pub fn canonical_nan(self) -> Option<u128> {
        Some(match self.0 {
            "F16" => 0x7e00,
            "F80" => (0x7fff << 63) | (1 << 62),
            "F8E4M3FN" => 0x7f,
            "F8E5M2" => 0x7e,
            _ => return None,
        })
    }
}

pub(super) fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new("ValidationFailed", message)
}

#[derive(Clone, Copy)]
pub(super) struct Term {
    pub kind: Kind,
    pub bits: Symbol,
    pub observable: bool,
}

impl Term {
    pub fn new(kind: Kind, bits: Symbol) -> Self {
        Self {
            kind,
            bits,
            observable: true,
        }
    }
}

#[derive(Clone)]
pub(super) struct Literal {
    pub spelling: String,
    pub integer: bool,
    pub source: bool,
}

impl Literal {
    pub fn decimal(raw: &str, source: bool) -> Result<Self> {
        let spelling = raw.replace('_', "");
        let exponent = spelling
            .split_once(['e', 'E'])
            .map_or(Ok(0_i32), |(_, exponent)| exponent.parse());
        if spelling.len() > 128 || !exponent.is_ok_and(|value| (-5000..=5000).contains(&value)) {
            return Err(invalid(
                "floating-point literal exceeds the supported range",
            ));
        }
        Ok(Self {
            spelling,
            integer: false,
            source,
        })
    }
}

#[derive(Clone)]
pub(super) enum Expr {
    Term(Term),
    Literal(Literal),
}

impl Expr {
    pub fn term(self) -> Result<Term> {
        match self {
            Self::Term(term) => Ok(term),
            Self::Literal(_) => Err(invalid("numeric literal requires a matching typed operand")),
        }
    }

    pub fn condition(self) -> Result<Symbol> {
        let term = self.term()?;
        if term.kind != Kind("Bool") {
            return Err(invalid("expected a Bool predicate"));
        }
        Ok(term.bits)
    }
}

impl From<Term> for Expr {
    fn from(term: Term) -> Self {
        Self::Term(term)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Symbol {
    id: usize,
    sort: Sort,
}

impl std::fmt::Debug for Sort {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, out)
    }
}

impl std::fmt::Display for Symbol {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "v{}", self.id)
    }
}

#[derive(Clone)]
enum Logic {
    And(Vec<Symbol>),
    Or(Vec<Symbol>),
    Not(Symbol),
    Implication(Symbol, Symbol),
}

#[derive(Clone, Copy)]
enum WordProjection {
    Extract { source: Symbol, low: u32 },
    Concat { high: Symbol, low: Symbol },
}

#[derive(Clone, Default)]
pub(super) struct Formula {
    // Set only after proving the sort-wide implication with this solver.
    pub(super) normal_root_proved: bool,
    // One unknown runtime capability for the entire evaluation, so both
    // routes must prove their obligations regardless of the solver host.
    f16c: Option<Symbol>,
    declarations: Vec<(Symbol, Option<String>)>,
    terms: BTreeMap<(Sort, String), Symbol>,
    dependencies: Vec<Vec<usize>>,
    constants: BTreeMap<Symbol, u128>,
    masks: BTreeMap<Symbol, (Symbol, u128)>,
    projections: BTreeMap<Symbol, WordProjection>,
    equalities: BTreeMap<Symbol, (Symbol, Symbol)>,
    logic: BTreeMap<Symbol, Logic>,
}

type Environment = BTreeMap<String, Term>;

impl Formula {
    fn normal_root(input: &str, root: &str) -> String {
        format!("(=> (and (fp.isPositive {input}) (not (fp.isZero {input})) (not (fp.isInfinite {input}))) (fp.isNormal {root}))")
    }

    /// A free input checks every packed extended-precision value at once.
    pub(super) fn normal_root_query(&self) -> Option<String> {
        self.declarations.iter().any(|(symbol, expr)| {
            symbol.sort == Sort::Float(15, 64)
                && expr.as_deref().is_some_and(|s| s.starts_with("(fp.sqrt RNE "))
        }).then(|| format!(
            "(declare-const x (_ FloatingPoint 15 64))\n(assert (not {}))\n",
            Self::normal_root("x", "(fp.sqrt RNE x)"),
        ))
    }

    fn fresh(&mut self, sort: Sort) -> Symbol {
        let symbol = Symbol {
            id: self.declarations.len(),
            sort,
        };
        self.declarations.push((symbol, None));
        self.dependencies.push(Vec::new());
        symbol
    }

    fn define(&mut self, sort: Sort, expression: String) -> Symbol {
        if let Some(symbol) = self.terms.get(&(sort, expression.clone())) {
            return *symbol;
        }
        let symbol = Symbol {
            id: self.declarations.len(),
            sort,
        };
        // Internal SMT definitions use v<N> for previously defined operands.
        self.dependencies.push(
            expression
                .split(|c: char| c.is_ascii_whitespace() || c == '(' || c == ')')
                .filter_map(|token| token.strip_prefix('v')?.parse().ok())
                .collect(),
        );
        self.declarations.push((symbol, Some(expression.clone())));
        self.terms.insert((sort, expression), symbol);
        symbol
    }

    pub fn proof_declarations(&self) -> Vec<(String, Option<&str>)> {
        self.declarations.iter().map(|(symbol, expression)| {
            (symbol.sort.to_string(), expression.as_deref())
        }).collect()
    }

    pub fn specialize_assertions(&self, terms: impl IntoIterator<Item = Symbol>) -> String {
        let terms: Vec<_> = terms.into_iter().collect();
        let fixed = self.fixed_assertion_bits(&terms).unwrap_or_default();
        self.render_assertions(&fixed, terms, None)
    }

    /// The top two bits are sign and the high exponent bit. Each
    /// assignment leaves 62 independent bits, including every NaN payload.
    pub(super) fn f64_quarters(&self, input: Symbol, terms: &[Symbol]) -> Option<[String; 4]> {
        if input.sort != Sort::Word(64) || self.declarations[input.id].1.is_some() {
            return None;
        }
        let mut fixed = self.fixed_assertion_bits(terms)?;
        if fixed.contains_key(&input) {
            return None;
        }
        Some(std::array::from_fn(|prefix| {
            fixed.insert(input, (3 << 62, (prefix as u128) << 62));
            self.render_assertions(&fixed, terms.iter().copied(), None)
        }))
    }

    /// Divide the remaining fraction range of a packed F80 input into
    /// four exhaustive cases. Keep every original assertion in each case.
    pub(super) fn f80_quarters(&self, terms: &[Symbol]) -> Option<[String; 4]> {
        let mut fixed = self.fixed_assertion_bits(terms)?;
        const FRACTION: u128 = (1 << 63) - 1;
        let (&input, &(mask, value)) = fixed.iter().find(|(input, (mask, _))| {
            input.sort == Sort::Word(79) && (FRACTION & !mask).count_ones() >= 2
                && self.declarations[input.id].1.is_none()
        })?;
        // Subnormal guards can already constrain the leading bits.
        let free = FRACTION & !mask;
        let high = 1u128 << free.ilog2();
        let low = 1u128 << (free ^ high).ilog2();
        Some(std::array::from_fn(|quarter| {
            let bits = [0, low, high, high | low][quarter];
            fixed.insert(input, (mask | high | low, value | bits));
            self.render_assertions(&fixed, terms.iter().copied(), None)
        }))
    }

    pub fn uses_only_inputs(&self, term: Symbol, inputs: &BTreeSet<usize>) -> bool {
        self.declaration_cone([term])
            .iter()
            .all(|&id| self.declarations[id].1.is_some() || inputs.contains(&id))
    }

    pub fn input_ids(inputs: impl IntoIterator<Item = Symbol>) -> BTreeSet<usize> {
        inputs.into_iter().map(|symbol| symbol.id).collect()
    }

    pub fn specialize_input_assertions(&self, terms: [Symbol; 2]) -> String {
        let declarations = self.declaration_cone(terms);
        let fixed = self.fixed_assertion_bits(&terms).unwrap_or_default();
        self.render_assertions(&fixed, terms, Some(&declarations))
    }

    pub(super) fn reduced_query(&self, constraints: &[Symbol], goal: [Symbol; 2]) -> Option<String> {
        if constraints.is_empty() {
            return None;
        }
        let visible = self.declaration_cone(goal);
        let mut terms: Vec<_> = constraints.iter().copied()
            .filter(|&term| self.uses_only_inputs(term, &visible)).collect();
        if terms.len() == constraints.len() {
            return None;
        }
        terms.extend(goal);
        let needed = self.declaration_cone(terms.iter().copied());
        let fixed = self.fixed_assertion_bits(&terms).unwrap_or_default();
        Some(self.render_assertions(&fixed, terms, Some(&needed)))
    }

    fn declaration_cone(&self, terms: impl IntoIterator<Item = Symbol>) -> BTreeSet<usize> {
        let mut pending = terms
            .into_iter()
            .map(|symbol| symbol.id)
            .collect::<Vec<_>>();
        let mut used = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if used.insert(id) {
                pending.extend(&self.dependencies[id]);
            }
        }
        used
    }

    pub fn boolean_assertions(&self, terms: &[Symbol]) -> String {
        let mut pending = terms.to_vec();
        let mut used = BTreeSet::new();
        while let Some(term) = pending.pop() {
            if !used.insert(term) {
                continue;
            }
            match self.logic.get(&term) {
                Some(Logic::And(children) | Logic::Or(children)) => pending.extend(children),
                Some(Logic::Not(child)) => pending.push(*child),
                Some(Logic::Implication(antecedent, conclusion)) => {
                    pending.extend([*antecedent, *conclusion]);
                }
                None => {}
            }
        }
        let mut result = String::new();
        for term in used {
            let expression = self.declarations[term.id].1.as_deref();
            if let Some(value) = expression.filter(|value| {
                self.logic.contains_key(&term) || matches!(*value, "true" | "false")
            }) {
                writeln!(result, "(define-fun {term} () Bool {value})").unwrap();
            } else {
                writeln!(result, "(declare-const {term} Bool)").unwrap();
            }
        }
        for term in terms {
            writeln!(result, "(assert {term})").unwrap();
        }
        result
    }

    pub fn guarded_conjuncts(&mut self, guarantee: Symbol) -> Option<Vec<Symbol>> {
        let (guard, conclusion) = match self.logic.get(&guarantee)? {
            Logic::Implication(guard, conclusion) => (*guard, *conclusion),
            Logic::Or(alternatives) => {
                let [left, right] = alternatives.as_slice() else {
                    return None;
                };
                match (self.logic.get(left), self.logic.get(right)) {
                    (Some(Logic::Not(guard)), _) => (*guard, *right),
                    (_, Some(Logic::Not(guard))) => (*guard, *left),
                    _ => return None,
                }
            }
            _ => return None,
        };
        let Logic::And(children) = self.logic.get(&conclusion)? else {
            return None;
        };
        let mut pending = children.iter().rev().copied().collect::<Vec<_>>();
        let mut conjuncts = Vec::new();
        while let Some(clause) = pending.pop() {
            if let Some(Logic::And(children)) = self.logic.get(&clause) {
                pending.extend(children.iter().rev().copied());
            } else {
                conjuncts.push(clause);
            }
        }
        let guard = self.not(guard);
        let guarantees = conjuncts
            .into_iter()
            .map(|clause| self.or(&[guard, clause]))
            .collect();
        Some(guarantees)
    }

    pub fn has_fixed_case(&self, guarantee: Symbol) -> bool {
        let Some(Logic::Or(alternatives)) = self.logic.get(&guarantee) else {
            return false;
        };
        alternatives.iter().any(|term| {
            let Some(Logic::Not(domain)) = self.logic.get(term) else {
                return false;
            };
            self.has_fixed_inputs(*domain)
        })
    }

    pub(super) fn has_fixed_inputs(&self, domain: Symbol) -> bool {
        self.fixed_assertion_bits(&[domain])
            .is_some_and(|fixed| fixed.values().any(|(mask, _)| *mask != 0))
    }

    fn fixed_assertion_bits(&self, terms: &[Symbol]) -> Option<BTreeMap<Symbol, (u128, u128)>> {
        let mut fixed = BTreeMap::<Symbol, (u128, u128)>::new();
        let mut pending: Vec<_> = terms.iter().map(|&term| (term, true)).collect();
        let mut visited = BTreeSet::new();
        while let Some((clause, truth)) = pending.pop() {
            if !visited.insert((clause, truth)) {
                continue;
            }
            match (self.logic.get(&clause), truth) {
                (Some(Logic::And(children)), true) | (Some(Logic::Or(children)), false) => {
                    pending.extend(children.iter().map(|&child| (child, truth)));
                }
                (Some(Logic::Not(child)), _) => pending.push((*child, !truth)),
                (Some(Logic::Implication(antecedent, conclusion)), false) => {
                    pending.push((*antecedent, true));
                    pending.push((*conclusion, false));
                }
                _ => {}
            }
            if !truth {
                continue;
            }
            let Some(&(left, right)) = self.equalities.get(&clause) else {
                continue;
            };
            for (expression, literal) in [(left, right), (right, left)] {
                let Some(&value) = self.constants.get(&literal) else {
                    continue;
                };
                let (input, mask) = self.masks.get(&expression).copied().unwrap_or_else(|| {
                    let Sort::Word(width) = expression.sort else {
                        unreachable!()
                    };
                    (expression, u128::MAX >> (128 - width))
                });
                if value & !mask != 0 || !self.fix_projected_bits(input, mask, value, &mut fixed) {
                    return None;
                }
            }
        }
        Some(fixed)
    }

    fn fix_projected_bits(
        &self,
        input: Symbol,
        mask: u128,
        value: u128,
        fixed: &mut BTreeMap<Symbol, (u128, u128)>,
    ) -> bool {
        if mask == 0 {
            return true;
        }
        match self.projections.get(&input).copied() {
            Some(WordProjection::Extract { source, low }) => {
                self.fix_projected_bits(source, mask << low, value << low, fixed)
            }
            Some(WordProjection::Concat { high, low }) => {
                let Sort::Word(width) = low.sort else {
                    unreachable!("concat consumes words");
                };
                let low_mask = u128::MAX >> (128 - width);
                self.fix_projected_bits(high, mask >> width, value >> width, fixed)
                    && self.fix_projected_bits(low, mask & low_mask, value & low_mask, fixed)
            }
            None if self.declarations[input.id].1.is_none() => {
                let bits = fixed.entry(input).or_default();
                if (value ^ bits.1) & mask & bits.0 != 0 {
                    return false;
                }
                bits.0 |= mask;
                bits.1 |= value;
                true
            }
            // The unreduced assumption is still asserted, including the
            // portions of the expression that do not project input bits.
            None => true,
        }
    }

    fn render_assertions(
        &self,
        fixed: &BTreeMap<Symbol, (u128, u128)>,
        terms: impl IntoIterator<Item = Symbol>,
        needed: Option<&BTreeSet<usize>>,
    ) -> String {
        self.render_query(fixed, terms, needed, false)
    }

    /// Overapproximate roots by arbitrary values or a consistent function.
    /// A concrete model extends by choosing the evaluated roots. Only UNSAT
    /// can discharge a goal. Never use these models as counterexamples.
    pub(super) fn abstract_sqrt_query(&self, terms: &[Symbol]) -> String {
        let needed = self.declaration_cone(terms.iter().copied());
        let fixed = self.fixed_assertion_bits(terms).unwrap_or_default();
        self.render_query(&fixed, terms.iter().copied(), Some(&needed), true)
    }

    fn render_query(
        &self,
        fixed: &BTreeMap<Symbol, (u128, u128)>,
        terms: impl IntoIterator<Item = Symbol>,
        needed: Option<&BTreeSet<usize>>,
        abstract_roots: bool,
    ) -> String {
        let mut result = String::new();
        let mut declared_root = false;
        for (symbol, declaration) in &self.declarations {
            if needed.is_some_and(|ids| !ids.contains(&symbol.id)) {
                continue;
            }
            let sort = symbol.sort;
            if let Some(expression) = declaration {
                if abstract_roots && sort == Sort::Float(15, 64) {
                    if let Some(arg) = expression.strip_prefix("(fp.sqrt RNE ").and_then(|s| s.strip_suffix(')')) {
                        if !declared_root {
                            writeln!(result, "(declare-fun abstract_root ({sort}) {sort})").unwrap();
                            declared_root = true;
                        }
                        writeln!(result, "(define-fun {symbol} () {sort} (abstract_root {arg}))").unwrap();
                        if self.normal_root_proved {
                            writeln!(result, "(assert {})", Self::normal_root(arg, &symbol.to_string())).unwrap();
                        }
                        continue;
                    }
                }
                if abstract_roots && sort == Sort::Float(11, 53) && expression.starts_with("(fp.sqrt ") {
                    writeln!(result, "(declare-const {symbol} {sort})").unwrap();
                    continue;
                }
                writeln!(result, "(define-fun {symbol} () {sort} {expression})").unwrap();
            } else if let Some(&(mask, value)) = fixed.get(symbol).filter(|(mask, _)| *mask != 0) {
                let Sort::Word(width) = sort else {
                    unreachable!()
                };
                // Materialize the constrained bits and keep one fresh, independent
                // variable for each contiguous run of unconstrained bits.
                let mut chunks = Vec::new();
                let mut end = width;
                while end != 0 {
                    let known = (mask >> (end - 1)) & 1 != 0;
                    let mut start = end - 1;
                    while start > 0 && ((mask >> (start - 1)) & 1 != 0) == known {
                        start -= 1;
                    }
                    let length = end - start;
                    if known {
                        let bits = (value >> start) & (u128::MAX >> (128 - length));
                        chunks.push(format!("(_ bv{bits} {length})"));
                    } else {
                        let free = format!("{symbol}_free_{start}");
                        writeln!(result, "(declare-const {free} (_ BitVec {length}))").unwrap();
                        chunks.push(free);
                    }
                    end = start;
                }
                let expression = chunks
                    .into_iter()
                    .rev()
                    .reduce(|low, high| format!("(concat {high} {low})"))
                    .expect("word width is positive");
                writeln!(result, "(define-fun {symbol} () {sort} {expression})").unwrap();
            } else {
                writeln!(result, "(declare-const {symbol} {sort})").unwrap();
            }
        }
        for term in terms {
            writeln!(result, "(assert {term})").unwrap();
        }
        result
    }

    pub fn input(&mut self, kind: Kind) -> Result<Term> {
        let sort = if kind == Kind("Bool") {
            Sort::Bool
        } else {
            Sort::Word(kind.width()?)
        };
        Ok(Term::new(kind, self.fresh(sort)))
    }

    pub fn boolean(&mut self, boolean: bool) -> Symbol {
        self.define(Sort::Bool, boolean.to_string())
    }

    pub(super) fn bv(&mut self, width: u32, bits: u128) -> Symbol {
        let symbol = self.define(Sort::Word(width), format!("(_ bv{bits} {width})"));
        self.constants.insert(symbol, bits);
        symbol
    }

    pub fn word(&mut self, kind: Kind, value: &str) -> Result<Term> {
        let width = kind.width()?;
        if !kind.word() {
            return Err(invalid("expected a fixed-width word"));
        }
        if kind == Kind("U128") {
            let number = value.parse::<u128>()
                .map_err(|_| invalid(format!("literal {value} is outside {}", kind.0)))?;
            return Ok(Term::new(kind, self.bv(width, number)));
        }
        let limit = 1_i128 << (width - u32::from(kind.signed()));
        let min = if kind.signed() { -limit } else { 0 };
        let number = value
            .parse::<i128>()
            .ok()
            .filter(|n| (min..limit).contains(n))
            .ok_or_else(|| invalid(format!("literal {value} is outside {}", kind.0)))?;
        Ok(Term::new(
            kind,
            self.bv(width, number.rem_euclid(1_i128 << width) as u128),
        ))
    }

    pub fn typed(&mut self, expr: Expr, kind: Kind) -> Result<Term> {
        if let Expr::Term(value) = expr {
            return if value.kind == kind {
                Ok(value)
            } else {
                Err(invalid(format!(
                    "expected {}, got {}",
                    kind.0, value.kind.0
                )))
            };
        }
        let Expr::Literal(literal) = expr else {
            unreachable!()
        };
        if kind.word() && literal.integer {
            return self.word(kind, &literal.spelling);
        }
        if !matches!(kind.0, "F32" | "F64" | "F80") {
            return Err(invalid(
                "numeric literals need a matching fixed-width word, F32, F64, or F80 operand",
            ));
        }
        let spelling = &literal.spelling;
        let exponent = spelling
            .split_once(['e', 'E'])
            .map_or(Ok(0_i32), |(_, exponent)| exponent.parse());
        let limit = if kind == Kind("F80") { 5000 } else { 400 };
        if spelling.len() > 128 || !exponent.is_ok_and(|value| (-limit..=limit).contains(&value)) {
            return Err(invalid(
                "floating-point literal exceeds the supported range",
            ));
        }
        let invalid_literal = || invalid(format!("invalid floating-point literal {spelling:?}"));
        if kind == Kind("F80") && literal.integer && !literal.source && spelling.len() > 128 {
            let number = spelling.strip_prefix('-').unwrap_or(spelling);
            if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(invalid_literal());
            }
            let real = if spelling.starts_with('-') {
                format!("(- {number}.0)")
            } else {
                format!("{number}.0")
            };
            let number = self.define(Sort::Float(15, 64), format!("((_ to_fp 15 64) RNE {real})"));
            let bits = self.apply(Sort::Word(79), "fp.to_ieee_bv", &[number]);
            return Ok(Term::new(kind, bits));
        }
        let (bits, infinite) = match kind.0 {
            "F32" => {
                let value = spelling.parse::<f32>().map_err(|_| invalid_literal())?;
                (u128::from(value.to_bits()), value.is_infinite())
            }
            "F64" => {
                let value = spelling.parse::<f64>().map_err(|_| invalid_literal())?;
                (u128::from(value.to_bits()), value.is_infinite())
            }
            "F80" => {
                let negative = spelling.starts_with('-');
                let magnitude = spelling.strip_prefix('-').unwrap_or(spelling);
                match f80_literal::encode(magnitude) {
                    Ok((exponent, significand)) => {
                        let head = u128::from(exponent) | (u128::from(negative) << 15);
                        (
                            (head << 63) | u128::from(significand & 0x7fff_ffff_ffff_ffff),
                            false,
                        )
                    }
                    Err("F80 literal overflows") => {
                        ((0x7fff_u128 | (u128::from(negative) << 15)) << 63, true)
                    }
                    Err(_) => return Err(invalid_literal()),
                }
            }
            _ => unreachable!(),
        };
        if infinite && literal.source {
            return Err(invalid(format!(
                "literal {spelling:?} is outside {}",
                kind.0
            )));
        }
        Ok(Term::new(kind, self.bv(kind.width()?, bits)))
    }

    pub fn apply(&mut self, output: Sort, operator: &str, values: &[Symbol]) -> Symbol {
        let mut expression = format!("({operator}");
        for value in values {
            write!(expression, " {value}").unwrap();
        }
        expression.push(')');
        let symbol = self.define(output, expression);
        match (operator, values) {
            ("and", _) => {
                self.logic
                    .entry(symbol)
                    .or_insert_with(|| Logic::And(values.to_vec()));
            }
            ("or", _) => {
                self.logic
                    .entry(symbol)
                    .or_insert_with(|| Logic::Or(values.to_vec()));
            }
            ("not", [child]) => {
                self.logic.insert(symbol, Logic::Not(*child));
            }
            ("=>", [antecedent, conclusion]) => {
                self.logic
                    .insert(symbol, Logic::Implication(*antecedent, *conclusion));
            }
            ("=", [left, right]) if matches!(left.sort, Sort::Word(_)) => {
                self.equalities.insert(symbol, (*left, *right));
            }
            ("concat", [high, low]) => {
                self.projections.insert(
                    symbol,
                    WordProjection::Concat { high: *high, low: *low },
                );
            }
            ("bvand", [left, right]) => {
                for (operand, literal) in [(*left, *right), (*right, *left)] {
                    if let Some(&mask) = self.constants.get(&literal) {
                        self.masks.insert(symbol, (operand, mask));
                        break;
                    }
                }
            }
            _ => {}
        }
        symbol
    }

    pub fn and(&mut self, values: &[Symbol]) -> Symbol {
        match values {
            [] => self.boolean(true),
            [only] => *only,
            _ => self.apply(Sort::Bool, "and", values),
        }
    }

    pub fn not(&mut self, value: Symbol) -> Symbol {
        self.apply(Sort::Bool, "not", &[value])
    }

    fn or(&mut self, values: &[Symbol]) -> Symbol {
        self.apply(Sort::Bool, "or", values)
    }

    pub(super) fn ite(&mut self, condition: Symbol, yes: Symbol, no: Symbol) -> Symbol {
        self.apply(yes.sort, "ite", &[condition, yes, no])
    }

    pub(super) fn equal(&mut self, a: Symbol, b: Symbol) -> Symbol {
        self.apply(Sort::Bool, "=", &[a, b])
    }

    pub(super) fn extract(&mut self, value: Symbol, high: u32, low: u32) -> Symbol {
        let symbol = self.apply(
            Sort::Word(high - low + 1),
            &format!("(_ extract {high} {low})"),
            &[value],
        );
        self.projections
            .insert(symbol, WordProjection::Extract { source: value, low });
        symbol
    }

    fn magnitude(&mut self, value: Term) -> Result<Symbol> {
        let width = value.kind.width()?;
        let mask = self.bv(width, (1 << (width - 1)) - 1);
        Ok(self.apply(value.bits.sort, "bvand", &[value.bits, mask]))
    }

    fn sign(&mut self, value: Term) -> Result<Symbol> {
        let index = value.kind.width()? - 1;
        Ok(self.extract(value.bits, index, index))
    }

    fn rounded(&mut self, sort: Sort, operator: &str, mode: &str, args: &[Symbol]) -> Symbol {
        let mut expression = format!("({operator} {mode}");
        for arg in args {
            write!(expression, " {arg}").unwrap();
        }
        expression.push(')');
        self.define(sort, expression)
    }

    fn cast(&mut self, value: Symbol, exponent: u32, significand: u32) -> Symbol {
        let sort = Sort::Float(exponent, significand);
        if value.sort == sort {
            value
        } else {
            self.rounded(
                sort,
                &format!("(_ to_fp {exponent} {significand})"),
                "RNE",
                &[value],
            )
        }
    }

    fn exact_fp_integer(&mut self, value: i128, sort: Sort) -> Symbol {
        let Sort::Float(exponent, significand) = sort else {
            unreachable!()
        };
        let number = if value < 0 {
            format!("(- {}.0)", -value)
        } else {
            format!("{value}.0")
        };
        self.define(
            sort,
            format!("((_ to_fp {exponent} {significand}) RNE {number})"),
        )
    }

    fn as_float(&mut self, value: Term) -> Result<Symbol> {
        if let Some((exponent, significand)) = value.kind.ieee() {
            return Ok(self.apply(
                Sort::Float(exponent, significand),
                &format!("(_ to_fp {exponent} {significand})"),
                &[value.bits],
            ));
        }
        if value.kind != Kind("F8E4M3FN") {
            return Err(invalid("expected a floating-point operand"));
        }
        let magnitude = self.magnitude(value)?;
        let ieee = self.apply(Sort::Float(4, 4), "(_ to_fp 4 4)", &[magnitude]);
        let mut decoded = self.cast(ieee, 11, 53);
        for encoding in 0x78..0x7f {
            let code = self.bv(8, encoding);
            let match_code = self.equal(magnitude, code);
            let precise = self.exact_fp_integer(256 + 32 * (encoding as i128 - 0x78), decoded.sort);
            decoded = self.ite(match_code, precise, decoded);
        }
        let sign = self.sign(value)?;
        let set = self.bv(1, 1);
        let negative = self.equal(sign, set);
        let negated = self.apply(decoded.sort, "fp.neg", &[decoded]);
        Ok(self.ite(negative, negated, decoded))
    }

    pub fn is_nan(&mut self, value: Term) -> Result<Symbol> {
        if value.kind == Kind("F8E4M3FN") {
            let magnitude = self.magnitude(value)?;
            let nan = self.bv(8, 0x7f);
            Ok(self.equal(magnitude, nan))
        } else {
            let value = self.as_float(value)?;
            Ok(self.apply(Sort::Bool, "fp.isNaN", &[value]))
        }
    }

    pub fn is_finite(&mut self, value: Term) -> Result<Symbol> {
        if value.kind == Kind("F8E4M3FN") {
            let nan = self.is_nan(value)?;
            Ok(self.not(nan))
        } else {
            let number = self.as_float(value)?;
            let nan = self.apply(Sort::Bool, "fp.isNaN", &[number]);
            let infinity = self.apply(Sort::Bool, "fp.isInfinite", &[number]);
            let nonfinite = self.or(&[nan, infinity]);
            Ok(self.not(nonfinite))
        }
    }

    fn e4m3_encode(&mut self, number: Symbol) -> Symbol {
        let magnitude = self.apply(number.sort, "fp.abs", &[number]);
        let mut encoding = self.bv(8, 0x78);
        for upper in 0x79..0x7f {
            let midpoint = self.exact_fp_integer(240 + 32 * (upper as i128 - 0x78), magnitude.sort);
            let larger = self.apply(Sort::Bool, "fp.gt", &[magnitude, midpoint]);
            let pass = if upper % 2 == 0 {
                let equal = self.apply(Sort::Bool, "fp.eq", &[magnitude, midpoint]);
                self.or(&[larger, equal])
            } else {
                larger
            };
            let code = self.bv(8, upper);
            encoding = self.ite(pass, code, encoding);
        }
        let ieee = self.cast(magnitude, 4, 4);
        let ieee = self.apply(Sort::Word(8), "fp.to_ieee_bv", &[ieee]);
        let bound = self.exact_fp_integer(248, number.sort);
        let standard = self.apply(Sort::Bool, "fp.lt", &[magnitude, bound]);
        let payload = self.ite(standard, ieee, encoding);
        let negative = self.apply(Sort::Bool, "fp.isNegative", &[number]);
        let negative_bits = self.bv(8, 0x80);
        let positive_bits = self.bv(8, 0);
        let sign = self.ite(negative, negative_bits, positive_bits);
        let encoded = self.apply(Sort::Word(8), "bvor", &[sign, payload]);
        let high = self.exact_fp_integer(464, number.sort);
        let overflow = self.apply(Sort::Bool, "fp.gt", &[magnitude, high]);
        let nan = self.apply(Sort::Bool, "fp.isNaN", &[number]);
        let invalid = self.or(&[nan, overflow]);
        let nan_bits = self.bv(8, 0x7f);
        self.ite(invalid, nan_bits, encoded)
    }

    fn encode(&mut self, kind: Kind, number: Symbol, nan: Option<Symbol>) -> Result<Term> {
        if kind == Kind("F8E4M3FN") {
            return Ok(Term::new(kind, self.e4m3_encode(number)));
        }
        let (exponent, significand) = kind
            .ieee()
            .ok_or_else(|| invalid("expected floating result type"))?;
        let number = self.cast(number, exponent, significand);
        let raw = self.apply(
            Sort::Word(exponent + significand),
            "fp.to_ieee_bv",
            &[number],
        );
        let is_nan = self.apply(Sort::Bool, "fp.isNaN", &[number]);
        let observable = kind.canonical_nan().is_some() || nan.is_some();
        let fallback = if kind == Kind("F32") {
            0x7fc00000
        } else {
            0x7ff8000000000000
        };
        let payload = nan.unwrap_or_else(|| {
            self.bv(
                exponent + significand,
                kind.canonical_nan().unwrap_or(fallback),
            )
        });
        Ok(Term {
            kind,
            bits: self.ite(is_nan, payload, raw),
            observable,
        })
    }

    pub fn nan_bits(&mut self, kind: Kind, constraints: &mut Vec<Symbol>) -> Result<Symbol> {
        let bits = self.fresh(Sort::Word(kind.width()?));
        constraints.push(self.is_nan(Term::new(kind, bits))?);
        Ok(bits)
    }

    pub fn operands(&mut self, left: Expr, right: Expr) -> Result<(Term, Term)> {
        match (left, right) {
            (Expr::Term(left), Expr::Term(right)) if left.kind == right.kind => Ok((left, right)),
            (left @ Expr::Literal(_), Expr::Term(right)) => {
                Ok((self.typed(left, right.kind)?, right))
            }
            (Expr::Term(left), right @ Expr::Literal(_)) => {
                Ok((left, self.typed(right, left.kind)?))
            }
            _ => Err(invalid("operands must have the same type")),
        }
    }

    pub fn binary(
        &mut self,
        operator: &str,
        left: Expr,
        right: Expr,
        constraints: Option<&mut Vec<Symbol>>,
    ) -> Result<Term> {
        let (left, right) = self.operands(left, right)?;
        let kind = left.kind;
        if matches!(operator, "+" | "-" | "*" | "/") {
            let a = self.as_float(left)?;
            let b = self.as_float(right)?;
            let operation = match operator {
                "+" => "fp.add",
                "-" => "fp.sub",
                "*" => "fp.mul",
                "/" => "fp.div",
                _ => unreachable!(),
            };
            let result = self.rounded(a.sort, operation, "RNE", &[a, b]);
            let nan = if kind.canonical_nan().is_none() {
                constraints
                    .map(|constraints| self.nan_bits(kind, constraints))
                    .transpose()?
            } else {
                None
            };
            return self.encode(kind, result, nan);
        }
        if matches!(operator, "&" | "|" | "^") && kind.word() {
            let operation = match operator {
                "&" => "bvand",
                "|" => "bvor",
                "^" => "bvxor",
                _ => unreachable!(),
            };
            return Ok(Term::new(
                kind,
                self.apply(left.bits.sort, operation, &[left.bits, right.bits]),
            ));
        }
        let (a, b, operation) = if kind.float() {
            let operation = match operator {
                "==" | "!=" => "fp.eq",
                "<" => "fp.lt",
                "<=" => "fp.leq",
                ">" => "fp.gt",
                ">=" => "fp.geq",
                _ => {
                    return Err(invalid(format!(
                        "operator {operator:?} is unavailable on {}",
                        kind.0
                    )))
                }
            };
            (
                self.as_float(left)?,
                self.as_float(right)?,
                operation.to_string(),
            )
        } else {
            let operation = match operator {
                "==" | "!=" => "=".into(),
                "and" | "or" if kind == Kind("Bool") => operator.into(),
                "<" | "<=" | ">" | ">=" if kind.word() => {
                    let prefix = if kind.signed() { "bvs" } else { "bvu" };
                    let suffix = match operator {
                        "<" => "lt",
                        "<=" => "le",
                        ">" => "gt",
                        ">=" => "ge",
                        _ => unreachable!(),
                    };
                    format!("{prefix}{suffix}")
                }
                _ => {
                    return Err(invalid(format!(
                        "operator {operator:?} is unavailable on {}",
                        kind.0
                    )))
                }
            };
            (left.bits, right.bits, operation)
        };
        let mut compared = self.apply(Sort::Bool, &operation, &[a, b]);
        if operator == "!=" {
            compared = self.not(compared);
        }
        Ok(Term::new(Kind("Bool"), compared))
    }

    pub fn checked_unsigned_arithmetic(
        &mut self,
        operator: &str,
        left: Term,
        right: Term,
    ) -> Result<(Term, Symbol)> {
        let kind = left.kind;
        if kind != right.kind || !kind.word() || kind.signed() {
            return Err(invalid(
                "checked word arithmetic requires matching unsigned operands",
            ));
        }
        let (operation, reference) = match operator {
            "+" => ("bvadd", left.bits),
            "-" => ("bvsub", right.bits),
            _ => return Err(invalid("unsupported checked word arithmetic operator")),
        };
        let bits = self.apply(left.bits.sort, operation, &[left.bits, right.bits]);
        let comparison = if operator == "+" { bits } else { left.bits };
        let safe = self.apply(Sort::Bool, "bvuge", &[comparison, reference]);
        Ok((Term::new(kind, bits), safe))
    }

    pub fn negate(&mut self, value: Expr) -> Result<Expr> {
        match value {
            Expr::Literal(mut literal) => {
                literal.spelling = if let Some(magnitude) = literal.spelling.strip_prefix('-') {
                    magnitude.into()
                } else {
                    format!("-{}", literal.spelling)
                };
                Ok(Expr::Literal(literal))
            }
            Expr::Term(term) if term.kind.float() => {
                let width = term.kind.width()?;
                let sign = self.bv(width, 1 << (width - 1));
                Ok(Term {
                    bits: self.apply(term.bits.sort, "bvxor", &[term.bits, sign]),
                    ..term
                }
                .into())
            }
            _ => Err(invalid("negation requires a floating-point operand")),
        }
    }

    pub fn complement(&mut self, term: Term) -> Result<Term> {
        let bits = if term.kind == Kind("Bool") {
            self.not(term.bits)
        } else if term.kind.word() {
            self.apply(term.bits.sort, "bvnot", &[term.bits])
        } else {
            return Err(invalid("negation requires a Bool or unsigned-word operand"));
        };
        Ok(Term::new(term.kind, bits))
    }

    pub fn merge(&mut self, condition: Symbol, yes: Expr, no: Expr) -> Result<Term> {
        let (yes, no) = self.operands(yes, no)?;
        Ok(Term::new(yes.kind, self.ite(condition, yes.bits, no.bits)))
    }

    fn bits(&self, term: Term) -> Result<Term> {
        if !term.kind.float() {
            return Err(invalid("bits expects a floating-point operand"));
        }
        if term.kind == Kind("F80") {
            return Err(invalid(
                "bits is unavailable for F80 because there is no U80 type",
            ));
        }
        if !term.observable {
            return Err(invalid("bits cannot observe NaN payloads of computed F32/F64 expressions inside a predicate"));
        }
        Ok(Term::new(
            Kind::parse(&format!("U{}", term.kind.width()?))?,
            term.bits,
        ))
    }

    fn absolute(&mut self, term: Term) -> Result<Term> {
        if !term.kind.float() {
            return Err(invalid("abs expects a floating-point operand"));
        }
        Ok(Term {
            bits: self.magnitude(term)?,
            ..term
        })
    }

    fn exact(&mut self, left: Term, right: Term) -> Result<Symbol> {
        if left.kind.word() && right.kind == Kind("F80") {
            return self.exact_word_f80(left, right);
        }
        if right.kind.word() && left.kind == Kind("F80") {
            // In the narrowing direction, the range and integrality guard makes
            // conversion to the output word exact and keeps the model in that width.
            let fits = self.fits(left, right.kind)?;
            let narrowed = self.integral_word(left, right.kind)?;
            let same = self.equal(narrowed.bits, right.bits);
            return Ok(self.and(&[fits, same]));
        }
        if left.kind == right.kind && left.kind.float() {
            // Every finite encoding in one format denotes a unique magnitude
            // and sign, including zero. NaNs and infinities are excluded.
            let finite = self.is_finite(left)?;
            let same = self.equal(left.bits, right.bits);
            return Ok(self.and(&[finite, same]));
        }
        let (exponent, significand) = if [left.kind.0, right.kind.0].contains(&"F80") {
            (15, 64)
        } else {
            (11, 53)
        };
        let a = self.as_float(left)?;
        let b = self.as_float(right)?;
        let a = self.cast(a, exponent, significand);
        let b = self.cast(b, exponent, significand);
        let left_finite = self.is_finite(left)?;
        let right_finite = self.is_finite(right)?;
        let same = self.apply(Sort::Bool, "fp.eq", &[a, b]);
        let left_sign = self.sign(left)?;
        let right_sign = self.sign(right)?;
        let same_sign = self.equal(left_sign, right_sign);
        Ok(self.and(&[left_finite, right_finite, same, same_sign]))
    }

    fn exact_word_f80(&mut self, word: Term, floating: Term) -> Result<Symbol> {
        let (exponent, significand) = Kind("F80").ieee().expect("F80 dimensions");
        if word.kind.width()? > significand {
            return Err(invalid("integer width exceeds the F80 precision"));
        }
        let integer_cast = if word.kind.signed() { "to_fp" } else { "to_fp_unsigned" };
        // At this precision the integer conversion cannot round. Numeric equality
        // recognizes both F80 zeros as the integer zero and rejects NaNs and infinities.
        let sort = Sort::Float(exponent, significand);
        let exact_value = self.rounded(
            sort,
            &format!("(_ {integer_cast} {exponent} {significand})"),
            "RNE",
            &[word.bits],
        );
        let floating_value = self.as_float(floating)?;
        Ok(self.apply(Sort::Bool, "fp.eq", &[exact_value, floating_value]))
    }

    pub fn some_integer(&mut self, operand: Term) -> Result<Term> {
        let kind = operand.kind.integer_option()?;
        let tag = self.bv(1, 1);
        let bits = self.apply(Sort::Word(kind.width()?), "concat", &[tag, operand.bits]);
        Ok(Term::new(kind, bits))
    }

    pub fn none_integer(&mut self, kind: Kind) -> Result<Term> {
        if kind.integer_option_payload().is_none() {
            return Err(invalid("None requires an Option of a fixed-width integer"));
        }
        Ok(Term::new(kind, self.bv(kind.width()?, 0)))
    }

    fn integral_word(&mut self, operand: Term, kind: Kind) -> Result<Term> {
        if operand.kind != Kind("F80") || !kind.word() {
            return Err(invalid("integral F80 conversion requires a fixed-width integer target"));
        }
        let width = kind.width()?;
        if width > 64 {
            return Err(invalid("F80 integer conversions do not support words wider than 64 bits"));
        }
        let number = self.as_float(operand)?;
        let magnitude = if kind.signed() {
            self.apply(number.sort, "fp.abs", &[number])
        } else {
            number
        };
        let sort = Sort::Word(width);
        let word = self.rounded(sort, &format!("(_ fp.to_ubv {width})"), "RTZ", &[magnitude]);
        // Callers guard the conversion by fits. The magnitude of a signed
        // minimum is representable in the unsigned word of the same width.
        let bits = if kind.signed() {
            let negative = self.apply(Sort::Bool, "fp.isNegative", &[number]);
            let negated = self.apply(sort, "bvneg", &[word]);
            self.ite(negative, negated, word)
        } else {
            word
        };
        Ok(Term::new(kind, bits))
    }

    fn checked_integral_conversion(&mut self, operand: Term, result: Term) -> Result<Symbol> {
        let kind = result.kind.integer_option_payload()
            .ok_or_else(|| invalid("checked integral conversion expects an Option of a fixed-width integer"))?;
        let width = kind.width()?;
        let tag = self.extract(result.bits, width, width);
        let present = self.bv(1, 1);
        let some = self.equal(tag, present);
        let fits = self.fits(operand, kind)?;
        let correct_tag = self.equal(some, fits);
        let actual = self.extract(result.bits, width - 1, 0);
        let integer = self.integral_word(operand, kind)?;
        let correct_word = self.equal(actual, integer.bits);
        let payload = self.apply(Sort::Bool, "=>", &[fits, correct_word]);
        Ok(self.and(&[correct_tag, payload]))
    }

    fn fits(&mut self, value: Term, kind: Kind) -> Result<Symbol> {
        if value.kind != Kind("F80") || !kind.word() {
            return Err(invalid(
                "integer conversion predicate expects an F80 operand",
            ));
        }
        let width = kind.width()?;
        if width > 64 {
            return Err(invalid("F80 integer range checks do not support words wider than 64 bits"));
        }
        self.in_signed_or_unsigned_domain(value, kind)
    }

    fn in_signed_or_unsigned_domain(&mut self, value: Term, kind: Kind) -> Result<Symbol> {
        let width = kind.width()?;
        let number = self.as_float(value)?;
        let limit = 1_i128 << (width - u32::from(kind.signed()));
        let lo = self.exact_fp_integer(if kind.signed() { -limit } else { 0 }, number.sort);
        let hi = self.exact_fp_integer(limit, number.sort);
        let above = self.apply(Sort::Bool, "fp.geq", &[number, lo]);
        let below = self.apply(Sort::Bool, "fp.lt", &[number, hi]);
        let truncated = self.rounded(number.sort, "fp.roundToIntegral", "RTZ", &[number]);
        let integral = self.apply(Sort::Bool, "fp.eq", &[number, truncated]);
        Ok(self.and(&[above, below, integral]))
    }

    pub(super) fn f16c(&mut self) -> Symbol {
        if let Some(flag) = self.f16c {
            return flag;
        }
        let flag = self.fresh(Sort::Bool);
        self.f16c = Some(flag);
        flag
    }

    // Return the domain as an obligation, never an assumption. Outside
    // the domain SMT conversion may be unspecified and must not be used.
    pub(super) fn guarded_float(
        &mut self,
        op: llmlang_spg::canonical_ast::GuardedFloat,
        input: Term,
    ) -> Result<(Term, Symbol)> {
        use llmlang_spg::canonical_ast::GuardedFloat::*;
        let expected = match op {
            ExactF32ToI32 | F16cNarrowNearestEven => Kind("F32"),
            ExactF64ToI64 => Kind("F64"),
            F16cWiden | F16cSqrtThroughF32NearestEven => Kind("F16"),
        };
        if input.kind != expected {
            return Err(invalid("guarded float operand mismatch"));
        }
        let number = self.as_float(input)?;
        let (kind, result, domain) = match op {
            ExactF32ToI32 | ExactF64ToI64 => {
                let kind = if op == ExactF32ToI32 { Kind("I32") } else { Kind("I64") };
                let safe = self.in_signed_or_unsigned_domain(input, kind)?;
                let width = kind.width()?;
                let bits = self.rounded(Sort::Word(width), &format!("(_ fp.to_sbv {width})"), "RTZ", &[number]);
                return Ok((Term::new(kind, bits), safe));
            }
            F16cWiden => {
                let nan = self.is_nan(input)?;
                let tiny = self.apply(Sort::Bool, "fp.isSubnormal", &[number]);
                let excluded = self.or(&[nan, tiny]);
                (Kind("F32"), number, self.not(excluded))
            }
            F16cNarrowNearestEven => {
                let nan = self.is_nan(input)?;
                (Kind("F16"), number, self.not(nan))
            }
            F16cSqrtThroughF32NearestEven => {
                let zero = self.exact_fp_integer(0, number.sort);
                let nonnegative = self.apply(Sort::Bool, "fp.geq", &[number, zero]);
                let wide = self.cast(number, 8, 24);
                let root = self.rounded(wide.sort, "fp.sqrt", "RNE", &[wide]);
                (Kind("F16"), root, nonnegative)
            }
        };
        let available = self.f16c();
        let mut output = self.encode(kind, result, None)?;
        // All three domains exclude NaN results, including negative roots.
        output.observable = true;
        Ok((output, self.and(&[available, domain])))
    }

    fn e4m3_sqrt(&mut self, value: Term) -> Result<Term> {
        fn units(bits: u64) -> u64 {
            let (exponent, fraction) = (bits / 8, bits % 8);
            if exponent == 0 {
                fraction
            } else {
                (8 + fraction) << (exponent - 1)
            }
        }
        fn lookup(
            builder: &mut Formula,
            magnitude: Symbol,
            start: usize,
            values: &[usize],
        ) -> Symbol {
            if let [value] = values {
                return builder.bv(8, *value as u128);
            }
            let middle = values.len() / 2;
            let threshold = builder.bv(7, (start + middle) as u128);
            let below = builder.apply(Sort::Bool, "bvult", &[magnitude, threshold]);
            let left = lookup(builder, magnitude, start, &values[..middle]);
            let right = lookup(builder, magnitude, start + middle, &values[middle..]);
            builder.ite(below, left, right)
        }
        let midpoints: Vec<_> = (1..127)
            .map(|encoding| (units(encoding - 1) + units(encoding)).pow(2))
            .collect();
        let mut rounded: Vec<_> = (0..127)
            .map(|encoding| {
                let scaled = units(encoding) * 4 * 512;
                let lower = midpoints.partition_point(|midpoint| *midpoint < scaled);
                lower + usize::from(lower % 2 == 1 && midpoints.get(lower) == Some(&scaled))
            })
            .collect();
        rounded.push(0x7f);
        let magnitude = self.extract(value.bits, 6, 0);
        let rounded = lookup(self, magnitude, 0, &rounded);
        let zero = self.bv(7, 0);
        let exactly_zero = self.equal(magnitude, zero);
        let sign = self.sign(value)?;
        let one = self.bv(1, 1);
        let negative = self.equal(sign, one);
        let nan = self.bv(8, 0x7f);
        let nonzero = self.ite(negative, nan, rounded);
        Ok(Term::new(
            value.kind,
            self.ite(exactly_zero, value.bits, nonzero),
        ))
    }

    fn sqrt(&mut self, value: Term, constraints: Option<&mut Vec<Symbol>>) -> Result<Term> {
        if value.kind == Kind("F8E4M3FN") {
            return self.e4m3_sqrt(value);
        }
        let number = self.as_float(value)?;
        let result = self.rounded(number.sort, "fp.sqrt", "RNE", &[number]);
        let nan = if value.kind.canonical_nan().is_none() {
            constraints
                .map(|constraints| self.nan_bits(value.kind, constraints))
                .transpose()?
        } else {
            None
        };
        self.encode(value.kind, result, nan)
    }

    pub(super) fn f80_words(&mut self, name: &str, values: &[Term]) -> Result<Term> {
        if values.iter().any(|value| !value.observable) {
            return Err(invalid("F80 word access requires observable bit encodings"));
        }
        match (name, values) {
            ("sign_exponent", [value]) if value.kind == Kind("F80") => {
                Ok(Term::new(Kind("U16"), self.extract(value.bits, 78, 63)))
            }
            ("significand", [value]) if value.kind == Kind("F80") => {
                let exponent = self.extract(value.bits, 77, 63);
                let zero = self.bv(15, 0);
                let subnormal_or_zero = self.equal(exponent, zero);
                let zero_bit = self.bv(1, 0);
                let one_bit = self.bv(1, 1);
                let integer = self.ite(subnormal_or_zero, zero_bit, one_bit);
                let fraction = self.extract(value.bits, 62, 0);
                Ok(Term::new(Kind("U64"), self.apply(Sort::Word(64), "concat", &[integer, fraction])))
            }
            ("from_canonical_words", [head, significand])
                if head.kind == Kind("U16") && significand.kind == Kind("U64") =>
            {
                let exponent = self.extract(head.bits, 14, 0);
                let zero = self.bv(15, 0);
                let subnormal_or_zero = self.equal(exponent, zero);
                let integer = self.extract(significand.bits, 63, 63);
                let zero_bit = self.bv(1, 0);
                let integer_is_zero = self.equal(integer, zero_bit);
                let canonical = self.equal(subnormal_or_zero, integer_is_zero);
                let fraction = self.extract(significand.bits, 62, 0);
                let bits = self.apply(Sort::Word(79), "concat", &[head.bits, fraction]);
                let kind = Kind("F80");
                let nan = self.bv(79, kind.canonical_nan().unwrap());
                Ok(Term::new(kind, self.ite(canonical, bits, nan)))
            }
            _ => Err(invalid("F80 word operation requires F80, or U16 and U64 for construction")),
        }
    }

    fn round_integral(&mut self, value: Term, operation: &str) -> Result<Term> {
        let mode = match operation {
            "trunc" => "RTZ",
            "floor" => "RTN",
            "ceil" => "RTP",
            "round_ties_even" => "RNE",
            _ => return Err(invalid("unknown floating integral rounding operation")),
        };
        let number = self.as_float(value)?;
        // Z3 4.13.3 can emit an invalid sign extension for roundToIntegral
        // on (_ FloatingPoint 5 3). Widen E5M2 exactly before rounding.
        // Finite inputs of magnitude >= 4 are already integral; every
        // rounded integer of smaller magnitude is representable in E5M2.
        let number = if value.kind == Kind("F8E5M2") {
            self.cast(number, 11, 53)
        } else {
            number
        };
        let rounded = self.rounded(number.sort, "fp.roundToIntegral", mode, &[number]);
        let result = self.encode(value.kind, rounded, None)?;
        let finite = self.is_finite(value)?;
        // ADR-043 and ADR-047 preserve every nonfinite input bit. An
        // integral rounding predicate cannot expose an unobservable input payload.
        Ok(Term { bits: self.ite(finite, result.bits, value.bits), ..value })
    }

    pub fn predicate(&mut self, name: &str, values: &[Term]) -> Result<Term> {
        let result = match (name, values) {
            ("bits", [value]) => return self.bits(*value),
            ("sign_exponent" | "significand", _) => return self.f80_words(name, values),
            ("canonical_bits", [value]) if matches!(value.kind.0, "F32" | "F64") => {
                let (integer, encoding) = if value.kind.0 == "F32" {
                    (Kind("U32"), 0x7fc0_0000)
                } else {
                    (Kind("U64"), 0x7ff8_0000_0000_0000)
                };
                let nan = self.is_nan(*value)?;
                let canonical = self.bv(integer.width()?, encoding);
                return Ok(Term::new(integer, self.ite(nan, canonical, value.bits)));
            }
            ("abs", [value]) => return self.absolute(*value),
            ("sqrt", [value]) => return self.sqrt(*value, None),
            ("trunc" | "floor" | "ceil" | "round_ties_even", [value]) if value.kind.float() => {
                return self.round_integral(*value, name);
            }
            ("is_finite", [value]) => self.is_finite(*value)?,
            ("is_nan", [value]) => self.is_nan(*value)?,
            ("rounds_to", [value, result])
                if (matches!(value.kind.0, "F32" | "F64")
                    && matches!(result.kind.0, "F16" | "F8E4M3FN" | "F8E5M2"))
                    || (value.kind == Kind("F80")
                        && matches!(result.kind.0, "F64" | "F32" | "F16" | "F8E4M3FN" | "F8E5M2")) =>
            {
                if !result.observable {
                    return Err(invalid("rounds_to requires an observable destination encoding"));
                }
                let nan = match result.kind.0 {
                    "F32" => Some(self.bv(32, 0x7fc0_0000)),
                    "F64" => Some(self.bv(64, 0x7ff8_0000_0000_0000)),
                    _ => None,
                };
                let number = self.as_float(*value)?;
                let expected = self.encode(result.kind, number, nan)?;
                self.equal(result.bits, expected.bits)
            }
            ("rounds_to", _) => {
                return Err(invalid("rounds_to requires F32 or F64 to F16 or FP8, or F80 to a narrower floating format"));
            }
            ("checked_integral_conversion", [value, result]) => self.checked_integral_conversion(*value, *result)?,
            ("exact", [left, right]) => self.exact(*left, *right)?,
            (name, [value]) if name.starts_with("fits_") => {
                self.fits(*value, Kind::parse(&name[5..].to_ascii_uppercase())?)?
            }
            _ => {
                return Err(invalid(format!(
                    "unsupported floating-point predicate {name:?}"
                )))
            }
        };
        Ok(Term::new(Kind("Bool"), result))
    }

    pub fn cast_word(&mut self, kind: Kind, value: Term) -> Result<Term> {
        if !kind.word() || !value.kind.word() {
            return Err(invalid("word casts require integer operands"));
        }
        let width = kind.width()?;
        let source_width = value.kind.width()?;
        if width != source_width && kind.signed() != value.kind.signed() {
            return Err(invalid("width-changing word casts require matching signedness"));
        }
        let bits = match width.cmp(&source_width) {
            std::cmp::Ordering::Equal => return Ok(Term { kind, ..value }),
            std::cmp::Ordering::Less => self.extract(value.bits, width - 1, 0),
            std::cmp::Ordering::Greater => {
                let extension = if kind.signed() {
                    "sign_extend"
                } else {
                    "zero_extend"
                };
                let operation = format!("(_ {extension} {})", width - source_width);
                self.apply(Sort::Word(width), &operation, &[value.bits])
            }
        };
        Ok(Term {
            kind,
            bits,
            observable: value.observable,
        })
    }

    pub fn shift_word(&mut self, value: Term, left: bool, count: u32) -> Result<Term> {
        if !value.kind.word() {
            return Err(invalid("word shift requires an integer operand"));
        }
        let width = value.kind.width()?;
        if count >= width {
            return Err(invalid(
                "literal shift count must be smaller than the word width",
            ));
        }
        let operation = match (left, value.kind.signed()) {
            (true, _) => "bvshl",
            (false, true) => "bvashr",
            (false, false) => "bvlshr",
        };
        let count = self.bv(width, count.into());
        let bits = self.apply(Sort::Word(width), operation, &[value.bits, count]);
        Ok(Term { bits, ..value })
    }

    pub fn dynamic_word_shift(&mut self, value: Term, left: bool, count: Term) -> Result<(Term, Symbol)> {
        if !value.kind.word() || !count.kind.word() || count.kind.signed() {
            return Err(invalid("a variable word shift requires an unsigned count"));
        }
        let width = value.kind.width()?;
        let count_width = count.kind.width()?;
        let limit = self.bv(count_width, width.into());
        let in_range = self.apply(Sort::Bool, "bvult", &[count.bits, limit]);
        let count = match count_width.cmp(&width) {
            std::cmp::Ordering::Less => self.apply(
                Sort::Word(width), &format!("(_ zero_extend {})", width - count_width), &[count.bits],
            ),
            std::cmp::Ordering::Greater => self.extract(count.bits, width - 1, 0),
            std::cmp::Ordering::Equal => count.bits,
        };
        let operation = match (left, value.kind.signed()) {
            (true, _) => "bvshl",
            (false, true) => "bvashr",
            (false, false) => "bvlshr",
        };
        let bits = self.apply(Sort::Word(width), operation, &[value.bits, count]);
        Ok((Term { bits, ..value }, in_range))
    }

    pub fn source_cast(
        &mut self,
        kind: Kind,
        value: Term,
        constraints: &mut Vec<Symbol>,
    ) -> Result<Term> {
        if kind == value.kind {
            Ok(value)
        } else {
            let number = self.as_float(value)?;
            let nan = self.nan_bits(kind, constraints)?;
            self.encode(kind, number, Some(nan))
        }
    }

    pub fn primitive(
        &mut self,
        operation: &str,
        parameter: Option<&str>,
        kind: Kind,
        locals: &Environment,
        constraints: &mut Vec<Symbol>,
    ) -> Result<Term> {
        let local = |name| {
            locals
                .get(name)
                .copied()
                .ok_or_else(|| invalid("unresolved floating-point primitive operand"))
        };
        if operation == "sqrt" {
            return self.sqrt(
                local(parameter.ok_or_else(|| invalid("missing square-root operand"))?)?,
                Some(constraints),
            );
        }
        let (method, _) = operation
            .rsplit_once('_')
            .ok_or_else(|| invalid("unmodeled builtin operation"))?;
        if method == "copysign" && kind == Kind("F80") {
            let magnitude = local("magnitude")?;
            let sign = self.sign(local("sign")?)?;
            let width = kind.width()?;
            let magnitude = self.extract(magnitude.bits, width - 2, 0);
            return Ok(Term::new(
                kind,
                self.apply(Sort::Word(width), "concat", &[sign, magnitude]),
            ));
        }
        let operand = local("value")?;
        match method {
            "is_finite" | "is_nan" => return self.predicate(method, &[operand]),
            "abs" if operand.kind.canonical_nan().is_some() => return self.absolute(operand),
            "abs" => {
                let number = self.as_float(operand)?;
                let result = self.apply(number.sort, "fp.abs", &[number]);
                let nan = self.nan_bits(operand.kind, constraints)?;
                return self.encode(operand.kind, result, Some(nan));
            }
            _ => {}
        }
        let nan = if matches!(method, "from_f32" | "from_f64" | "to_f32" | "to_f64") {
            if matches!(kind.0, "F16" | "F8E4M3FN" | "F8E5M2") {
                None
            } else {
                Some(self.nan_bits(kind, constraints)?)
            }
        } else {
            return Err(invalid(format!("unmodeled builtin operation {operation}")));
        };
        let number = self.as_float(operand)?;
        self.encode(kind, number, nan)
    }
}

pub(super) fn describe(value: Term, model: &BTreeMap<Symbol, Json>) -> Result<Json> {
    let bad_model = || invalid("Z3 returned an invalid floating-point model");
    let actual = model.get(&value.bits).ok_or_else(bad_model)?;
    if value.kind == Kind("Bool") {
        return Ok(json!({"type": value.kind.0, "value": actual.as_bool().ok_or_else(bad_model)?}));
    }
    let bits = actual.as_str().ok_or_else(bad_model)?;
    let encoding = if let Some(bits) = bits.strip_prefix("#x") {
        u128::from_str_radix(bits, 16)
    } else if let Some(bits) = bits.strip_prefix("#b") {
        u128::from_str_radix(bits, 2)
    } else {
        return Err(bad_model());
    }
    .map_err(|_| bad_model())?;
    let width = value.kind.width()?;
    if let Some(payload) = value.kind.integer_option_payload() {
        let payload_width = payload.width()?;
        if encoding >> payload_width == 0 {
            return Ok(json!({"type": value.kind.0, "variant": "None"}));
        }
        let bits = encoding & ((1u128 << payload_width) - 1);
        return Ok(json!({"type": value.kind.0, "variant": "Some",
            "value": {"type": payload.0, "bits": format!("0x{bits:0digits$x}", digits=(payload_width/4) as usize)}}));
    }
    let (encoding, width) = if value.kind == Kind("F80") {
        let head = encoding >> 63;
        let normal = u128::from(head & 0x7fff != 0);
        (
            (head << 64) | (normal << 63) | (encoding & 0x7fff_ffff_ffff_ffff),
            80,
        )
    } else {
        (encoding, width)
    };
    Ok(
        json!({"type": value.kind.0, "bits": format!("0x{encoding:0digits$x}", digits=(width/4) as usize)}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integral_predicates_preserve_nan_observation_scope() {
        for kind in [Kind("F32"), Kind("F64")] {
            let mut formula = Formula::default();
            let input = formula.input(kind).unwrap();
            for operation in ["trunc", "round_ties_even", "floor", "ceil"] {
                let rounded = formula.predicate(operation, &[input]).unwrap();
                assert!(formula.bits(rounded).is_ok());
                let computed = Term { observable: false, ..input };
                let rounded = formula.predicate(operation, &[computed]).unwrap();
                assert!(formula.bits(rounded).is_err());
                assert!(formula.is_nan(rounded).is_ok());
            }
        }
    }

    #[test]
    fn specializes_masked_extracts_and_concatenated_word_projections() {
        let mut formula = Formula::default();
        let raw = formula.fresh(Sort::Word(79));
        let high = formula.extract(raw, 78, 63);
        let fraction = formula.extract(raw, 62, 0);
        let other = formula.fresh(Sort::Word(1));
        let combined = formula.apply(Sort::Word(64), "concat", &[other, fraction]);
        let mask = formula.bv(64, 0xe000_0000_0000_0000);
        let masked = formula.apply(Sort::Word(64), "bvand", &[combined, mask]);
        let value = formula.bv(64, 0xa000_0000_0000_0000);
        let masked_equal = formula.equal(masked, value);
        let exponent = formula.bv(16, 0);
        let high_equal = formula.equal(high, exponent);
        let assumption = formula.and(&[high_equal, masked_equal]);

        let assertions = formula.specialize_assertions([assumption]);
        assert!(assertions.contains("(declare-const v0_free_0 (_ BitVec 61))"));
        assert!(assertions.contains("(define-fun v0 () (_ BitVec 79) (concat (_ bv1 18) v0_free_0))"));
        assert!(assertions.contains(&format!("(define-fun {other} () (_ BitVec 1) (_ bv1 1))")));
        assert!(assertions.contains(&format!("(assert {assumption})")));
    }

    #[test]
    fn f80_quarters_cover_every_fraction_and_preserve_fixed_bits() {
        let mut formula = Formula::default();
        let input = formula.fresh(Sort::Word(79));
        let high = formula.extract(input, 78, 63);
        let head = formula.bv(16, 0x4000);
        let normal = formula.equal(high, head);
        for (quarter, query) in formula.f80_quarters(&[normal]).unwrap().iter().enumerate() {
            assert!(query.contains("(declare-const v0_free_0 (_ BitVec 61))"));
            assert!(query.contains(&format!("(concat (_ bv{} 18) v0_free_0)", (0x4000 << 2) | quarter)));
            assert!(query.contains(&format!("(assert {normal})")));
        }
        let top = formula.extract(input, 62, 62);
        let one = formula.bv(1, 1);
        let known = formula.equal(top, one);
        for (quarter, query) in formula.f80_quarters(&[normal, known]).unwrap().iter().enumerate() {
            assert!(query.contains(&format!("(concat (_ bv{} 19) v0_free_0)", (0x4000 << 3) | 4 | quarter)));
            assert!(query.contains(&format!("(assert {known})")));
        }
        let fraction = formula.extract(input, 62, 1);
        let fixed = formula.bv(62, 0);
        let last = formula.equal(fraction, fixed);
        assert!(formula.f80_quarters(&[normal, last]).is_none());
    }

    #[test]
    fn preserves_conflicting_projected_constraints_for_the_solver() {
        let mut formula = Formula::default();
        let input = formula.fresh(Sort::Word(16));
        let low = formula.extract(input, 3, 0);
        let high = formula.extract(input, 7, 4);
        let octet = formula.apply(Sort::Word(8), "concat", &[high, low]);
        let zero = formula.bv(4, 0);
        let low_zero = formula.equal(low, zero);
        let one = formula.bv(8, 1);
        let octet_one = formula.equal(octet, one);
        let assumption = formula.and(&[low_zero, octet_one]);

        let assertions = formula.specialize_assertions([assumption]);
        assert!(assertions.contains("(declare-const v0 (_ BitVec 16))"));
        assert!(assertions.contains(&format!("(assert {assumption})")));
    }
    #[test]
    fn rejects_u128_in_mixed_f80_integer_predicates() {
        let mut formula = Formula::default();
        let floating = Term::new(Kind("F80"), formula.fresh(Sort::Word(79)));
        let wide = Term::new(Kind("U128"), formula.fresh(Sort::Word(128)));

        assert!(formula.exact(floating, wide).is_err());
        assert!(formula.exact(wide, floating).is_err());
        assert!(formula.fits(floating, Kind("U128")).is_err());
        assert!(formula.integral_word(floating, Kind("U128")).is_err());
    }
}
