// Test-only abstract execution. Every variable independently ranges over
// lowercase hex. Never decide a branch by selecting one representative.
#![allow(dead_code, unused_assignments, unused_variables, unused_parens)]
use std::cmp::Ordering;
type USize = usize;
type U8 = Byte;
type Allocation<T> = Vec<T>;

const HEX: &[u8] = b"0123456789abcdef";
#[derive(Clone, Copy, Debug)]
enum Byte {
    Lit(u8),
    Var(usize),
}
impl Byte {
    fn plain(self) -> u8 {
        match self {
            Self::Lit(v) => v,
            _ => panic!("nonconstant byte: {self:?}"),
        }
    }
    fn all(self, mut f: impl FnMut(u8) -> bool) -> bool {
        match self {
            Self::Lit(v) => f(v),
            Self::Var(_) => HEX.iter().copied().all(f),
        }
    }
    fn compare(self, y: Self, eq: bool) -> Ordering {
        if let (Self::Var(i), Self::Var(j)) = (self, y) {
            assert_eq!(i, j, "potentially aliasing symbols");
            return Ordering::Equal;
        }
        let mut result = None;
        self.all(|a| {
            y.all(|b| {
                let c = if eq && a != b {
                    Ordering::Less
                } else {
                    a.cmp(&b)
                };
                if let Some(prev) = result {
                    assert_eq!(prev, c, "nonconstant comparison");
                }
                result = Some(c);
                true
            })
        });
        result.unwrap()
    }
}
impl PartialEq for Byte {
    fn eq(&self, y: &Self) -> bool {
        self.compare(*y, true) == Ordering::Equal
    }
}
impl PartialOrd for Byte {
    fn partial_cmp(&self, y: &Self) -> Option<Ordering> {
        Some(self.compare(*y, false))
    }
}
impl PartialEq<u8> for Byte {
    fn eq(&self, y: &u8) -> bool {
        *self == Byte::Lit(*y)
    }
}
impl PartialOrd<u8> for Byte {
    fn partial_cmp(&self, y: &u8) -> Option<Ordering> {
        self.partial_cmp(&Byte::Lit(*y))
    }
}
impl std::ops::Sub<u8> for Byte {
    type Output = u8;
    fn sub(self, y: u8) -> u8 {
        self.plain() - y
    }
}
const fn literal<const N: usize>(v: [u8; N]) -> [Byte; N] {
    let mut a = [Byte::Lit(0); N];
    let mut i = 0;
    while i < N {
        a[i] = Byte::Lit(v[i]);
        i += 1;
    }
    a
}
fn concrete(v: &[Byte]) -> Vec<u8> {
    v.iter().map(|b| b.plain()).collect()
}
mod slice {
    pub fn len<T>(s: &[T]) -> usize {
        s.len()
    }
}
mod allocation {
    use super::*;
    pub fn try_values(n: usize) -> Option<Vec<Byte>> {
        Some(Vec::with_capacity(n))
    }
    pub fn push(v: &mut Vec<Byte>, b: Byte) -> Result<(), ()> {
        assert!(v.len() < v.capacity());
        v.push(b);
        Ok(())
    }
    pub fn into_values(v: Vec<Byte>) -> Vec<Byte> {
        v
    }
}
thread_local! {static SINK:std::cell::RefCell<Option<Vec<Byte>>>=const{std::cell::RefCell::new(None)};}
mod stdlib {
    pub mod io {
        use super::super::*;
        pub fn stdout() -> Result<(), ()> {
            Ok(())
        }
        pub fn write_all(_: &mut (), data: &[Byte]) -> Result<(), ()> {
            assert!(SINK.replace(Some(data.to_vec())).is_none());
            Ok(())
        }
    }
}
include!("lifted.rs");
include!("cases.rs");

fn pin(index: usize) -> Vec<Byte> {
    (0..64).map(|i| Byte::Var(64 * index + i)).collect()
}
fn expand(s: &str, own: usize, target: usize) -> Vec<Byte> {
    let mut out = Vec::new();
    for b in s.bytes() {
        match b {
            b'@' => out.extend(pin(own)),
            b'#' => out.extend(pin(target)),
            b'$' => out.extend(pin(4 + target)),
            _ => out.push(Byte::Lit(b)),
        }
    }
    out
}
struct Form {
    sig: &'static str,
    body: &'static str,
    out: &'static str,
    tag: u8,
}
fn check(forms: &[(Form, Form)]) {
    execute(forms, branch);
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for (edit, reason) in [
        (mutation0 as Branch, "nonconstant comparison"),
        (mutation1 as Branch, "potentially aliasing symbols"),
        (mutation2 as Branch, "potentially aliasing symbols"),
    ] {
        let err =
            std::panic::catch_unwind(|| execute(forms, edit)).expect_err("missed source mutation");
        let msg = err.downcast_ref::<String>().unwrap();
        assert!(msg.contains(reason), "{msg}");
    }
    std::panic::set_hook(hook);
}
type Branch = fn(&[Vec<Byte>]) -> i32;
fn execute(forms: &[(Form, Form)], branch: Branch) {
    let mut runs = 0;
    for n in 2..=4 {
        for caller in 0..n {
            for target in 0..n {
                if caller == target {
                    continue;
                }
                for (i, (leaf, call)) in forms.iter().enumerate() {
                    let mut args = vec![expand("--internal-bootstrap-callable-v1", 0, 0)];
                    let mut expected = Vec::new();
                    for index in 0..n {
                        let f = if index == caller {
                            call
                        } else if index == target {
                            leaf
                        } else {
                            &forms[(i + index + 7) % forms.len()].0
                        };
                        let mut authority = vec![Byte::Lit(1)];
                        if index == caller {
                            authority.extend(pin(target));
                            authority.extend(pin(4 + target));
                            authority.extend([f.tag, 2, f.tag, f.tag].map(Byte::Lit));
                            authority.extend([Byte::Lit(0); 110]);
                        }
                        args.extend([
                            pin(index),
                            expand(f.sig, index, target),
                            expand(f.body, index, target),
                            authority,
                        ]);
                        expected.extend(expand(f.out, index, target));
                    }
                    assert_eq!(branch(&args), 0);
                    let actual = SINK.take().unwrap();
                    // Structural identity (never compare a variable with
                    // a sample byte or assign a default to an unknown).
                    assert_eq!(actual, expected);
                    runs += 1;
                }
            }
        }
    }
    assert_eq!(runs, 540);
}
