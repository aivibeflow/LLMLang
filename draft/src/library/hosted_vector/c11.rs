//! Render only the checked schedule. All view expressions are pure and
//! bounds failures abort. Ordinary returns transfer before destruction.
use super::{BTreeSet, Comparison, E, Init, Step};
use std::fmt::Write;

macro_rules! borrowed_views {
    () => { r#"#include <stdlib.h>
#include <string.h>
typedef struct { const uint8_t *p; uint64_t n; } view;
static inline view window(view s, uint64_t lo, uint64_t hi) {
    if (lo > hi || hi > s.n) abort();
    return (view){lo ? s.p + lo : s.p, hi - lo};
}
static inline int equal(view a, view b) {
    return a.n == b.n && (!a.n || !memcmp(a.p, b.p, a.n));
}
"# };
}

pub(super) const BORROWED_PRELUDE: &str = concat!(
    "#include <stdint.h>\n#if SIZE_MAX != UINT64_MAX\n#error requires 64-bit size_t\n#endif\n",
    borrowed_views!()
);

pub(super) const PRELUDE: &str = concat!("\n#include \"owned_host.h\"\n", borrowed_views!(), r#"static inline void append(llmlang_buffer *out, view src) {
    llmlang_buffer_append(out, src.p, src.n);
}
"#);

struct Renderer {
    code: String,
    checked: bool,
    buffers: BTreeSet<u32>,
}

pub(super) fn literal(bytes: &[u8]) -> String {
    let data = bytes.iter().map(|b| format!("{b},")).collect::<String>();
    format!("((view){{(const uint8_t[]){{{data}0}}, {}}})", bytes.len())
}

pub(super) fn checked_steps(steps: &[Step<'_>]) -> String {
    let mut renderer = Renderer { checked: true, code: String::new(), buffers: BTreeSet::new() };
    renderer.emit(steps);
    renderer.code
}

impl Renderer {
    fn expr(&self, expr: &E) -> String {
        match expr {
            E::ByteString { bytes, .. } => literal(bytes),
            E::ArrayLiteral { length, elements } => {
                let bytes = elements.iter().map(|e| self.expr(e)).collect::<Vec<_>>().join(", ");
                format!("((view){{(const uint8_t[]){{{bytes}}}, {length}}})")
            }
            E::Index { base, index } => format!("{}[{}]", self.expr(base), self.expr(index)),
            E::Binding { id } if self.buffers.contains(id) =>
                format!("((view){{v{id}.data, v{id}.length}})"),
            E::Binding { id } => format!("v{id}"),
            E::Integer { value, .. } => format!("UINT64_C({value})"),
            E::SliceLen { operand } => format!("({}).n", self.expr(operand)),
            E::RangeSlice { base, start, end } => {
                let base = self.expr(base);
                let hi = end.as_ref().map(|e| self.expr(e)).unwrap_or_else(|| format!("({base}).n"));
                format!("window({base}, {}, {hi})", self.expr(start))
            }
            E::LogicalOr { left, right } => format!("({} || {})", self.expr(left), self.expr(right)),
            E::Compare { operator, left, right } => {
                let (a, b) = (self.expr(left), self.expr(right));
                match operator {
                    Comparison::NotEqual => format!("!equal({a}, {b})"),
                    Comparison::LessOrEqual => format!("({a} <= {b})"),
                    Comparison::Equal => format!("({a} == {b})"),
                    _ => unreachable!("unplanned comparison"),
                }
            }
            _ => unreachable!("unplanned expression"),
        }
    }

    fn init(&mut self, name: &str, init: &Init<'_>) {
        match init {
            Init::Take(id) =>
                writeln!(self.code, "llmlang_buffer {name} = llmlang_buffer_take(&v{id});").unwrap(),
            Init::Copy(input) => {
                let src = self.expr(input);
                writeln!(self.code, "llmlang_buffer {name} = LLMLANG_BUFFER_EMPTY;").unwrap();
                writeln!(self.code, "append(&{name}, {src});").unwrap();
            }
        }
    }

    fn emit(&mut self, steps: &[Step<'_>]) {
        for step in steps {
            match step {
                Step::View(id, value) | Step::Size(id, value) => {
                    let ty = if matches!(step, Step::View(..)) { "view" } else { "uint64_t" };
                    let expr = self.expr(value);
                    writeln!(self.code, "{ty} v{id} = {expr};").unwrap();
                }
                Step::Owner(id, value) => {
                    self.init(&format!("v{id}"), value);
                    self.buffers.insert(*id);
                }
                Step::Append(id, input) => {
                    let src = self.expr(input);
                    writeln!(self.code, "append(&v{id}, {src});").unwrap();
                }
                Step::Guard(condition, arm) => {
                    let condition = self.expr(condition);
                    writeln!(self.code, "if ({condition}) {{").unwrap();
                    let saved = self.buffers.clone();
                    self.emit(arm);
                    self.buffers = saved;
                    self.code.push_str("}\n");
                }
                Step::Exit(result, cleanup) => {
                    self.init("result", result);
                    for id in cleanup {
                        writeln!(self.code, "llmlang_buffer_release(&v{id});").unwrap();
                    }
                    self.code.push_str(if self.checked { "*out = result; return 0;\n" } else { "return result;\n" });
                }
            }
        }
    }
}

pub(super) fn render(count: u32, steps: &[Step<'_>]) -> String {
    let params = (0..count).map(|i| format!("view v{i}")).collect::<Vec<_>>().join(", ");
    let params = if count == 0 { "void" } else { &params };
    let mut renderer = Renderer {
        checked: false,
        code: format!("{PRELUDE}llmlang_buffer run({params}) {{\n"),
        buffers: BTreeSet::new(),
    };
    renderer.emit(steps);
    renderer.code.push_str("}\n");
    renderer.code
}
