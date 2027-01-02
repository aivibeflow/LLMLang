//! Structural checks for the anonymous postorder encoding. The named
//! re-projection additionally enforces lexical scope, moves and aliases.
use super::*;

pub(super) fn check(program: &Program, roles: &mut Roles) -> Result<()> {
    let mut stack: Vec<usize> = Vec::new();
    let mut flow = ReceiverFlow::default();
    let mut slots = if program.launch {
        vec![Arguments]
    } else {
        vec![Size, Bytes, Bytes, Bytes, Bytes, Bytes, Bytes, Bytes]
    };
    for (index, Step(start, result, op)) in program.steps.iter().enumerate() {
        let split = stack.partition_point(|&i| program.steps[i].0 < *start);
        let operands = &stack[split..];
        let children: Vec<_> = operands.iter().map(|&i| &program.steps[i]).collect();
        if children.first().is_some_and(|s| s.0 != *start) || children.is_empty() && *start != index
        {
            return Err(bad());
        }
        let args = children.iter().map(|s| s.1).collect::<Vec<_>>();
        let ty = *result;
        let valid = match op {
            Op::Slot(id) => args.is_empty() && slots.get(*id) == Some(result),
            Op::FileLoan(id) => args.is_empty() && ty == File && slots.get(*id) == Some(&File),
            Op::Local(id, _) if args.len() == 1 && ty == Unit && *id == slots.len() => {
                slots.push(args[0]);
                true
            }
            Op::Number(n) => {
                args.is_empty()
                    && match ty {
                        Flag => *n <= 1,
                        Byte => *n <= 255,
                        Small => u32::try_from(*n).is_ok(),
                        Status => i32::try_from(*n).is_ok(),
                        Wide | Size => true,
                        _ => false,
                    }
            }
            Op::Literal(_) => args.is_empty() && ty == Bytes,
            Op::Zeroes(_) => args.is_empty() && ty == Buffer,
            Op::Options => args.is_empty() && ty == Options,
            Op::List(n) => {
                *n > 0
                    && *n <= 128
                    && args.len() == *n
                    && args
                        .iter()
                        .all(|a| matches!((ty, a), (Strings, Bytes) | (Bytes, Byte)))
            }
            Op::Length => {
                matches!(
                    args.as_slice(),
                    [Bytes | Vector | Buffer | Strings | Arguments]
                ) && ty == Size
            }
            Op::At => matches!(
                (args.as_slice(), ty),
                ([Bytes | Vector | Buffer, Size], Byte) | ([Arguments | Strings, Size], Bytes)
            ),
            Op::Window(m, l, h) => {
                args.len() == 1 + usize::from(*l) + usize::from(*h)
                    && args[1..].iter().all(|a| *a == Size)
                    && if *m {
                        ty == Buffer && args[0] == Buffer
                    } else {
                        ty == Bytes && args[0].sequence()
                    }
            }
            Op::Store(id) => args == [Byte, Size] && slots.get(*id) == Some(&Buffer) && ty == Unit,
            Op::Assign(id, add) => {
                args.len() == 1
                    && slots.get(*id) == args.first()
                    && ty == Unit
                    && (args[0].number() || !add && matches!(args[0], Vector | Flag))
            }
            Op::Cast => args.len() == 1 && args[0].number() && ty.number(),
            Op::Unary => args == [Flag] && ty == Flag,
            Op::Binary(s) => {
                args.len() == 2
                    && args[0] == args[1]
                    && match s.as_str() {
                        "==" | "!=" => {
                            ty == Flag && (args[0].number() || matches!(args[0], Bytes | Flag))
                        }
                        "&&" | "||" => ty == Flag && args[0] == Flag,
                        "<" | ">" | "<=" | ">=" => ty == Flag && args[0].number(),
                        "+" | "-" | "*" | "/" | "%" | ">>" | "<<" | "&" | "|" => {
                            ty.number() && ty == args[0]
                        }
                        _ => false,
                    }
            }
            Op::Break | Op::Continue => args.is_empty() && ty == Never,
            Op::Return => args == [Status] && ty == Never,
            Op::Loop => matches!(args.as_slice(), [Unit | Never]) && matches!(ty, Unit | Never),
            Op::While => matches!(args.as_slice(), [Flag, Unit | Never]) && ty == Unit,
            Op::Branch => {
                matches!(args.as_slice(), [Flag, _] | [Flag, _, _])
                    && args[1..].iter().all(|t| *t == ty || *t == Never)
            }
            Op::Match => {
                children.len() > 1
                    && children[1..]
                        .iter()
                        .all(|s| matches!(s.2, Op::Arm(_)) && (s.1 == ty || s.1 == Never))
            }
            Op::Arm(tag) => !tag.is_empty() && (args == [ty] || args.is_empty() && ty == File),
            Op::Block => {
                args.last().copied().unwrap_or(Unit) == ty
                    && args.iter().rev().skip(1).all(|a| *a == Unit)
            }
            Op::Import(name) => {
                !program.launch
                    && match roles.get(name).ok_or_else(bad)? {
                        Role::Open => args == [Bytes, Options] && ty == Acquisition,
                        Role::StreamAcquisition => {
                            args.is_empty() && ty == Acquisition
                        }
                        Role::Io(IoOp::Stdin | IoOp::Stdout) => false,
                        Role::Io(IoOp::Read) => args == [File, Buffer] && ty == Read,
                        Role::Io(IoOp::WriteAll) => args == [File, Bytes] && ty == Write,
                        Role::Vector(VectorOp::Clone) => args == [Bytes] && ty == Vector,
                        Role::Vector(VectorOp::Push) => args == [Vector, Byte] && ty == Unit,
                        Role::Vector(VectorOp::Extend) => args == [Vector, Bytes] && ty == Unit,
                    }
            }
            Op::Direct(pin) => program.direct.iter().any(|r| {
                let ScalarReference::RecordDirect {
                    reference,
                    signature,
                } = r
                else {
                    return false;
                };
                reference.impl_hash == *pin
                    && Ty::of(&signature.result).ok() == Some(ty)
                    && signature.parameters.len() == args.len()
                    && signature
                        .parameters
                        .iter()
                        .zip(&args)
                        .all(|(p, a)| Ty::of(p).ok() == Some(*a))
            }),
            _ => false,
        };
        if !valid {
            return Err(invalid(format!(
                "invalid stream subtree {op:?} {args:?} -> {ty:?}"
            )));
        }
        if ty == Read {
            slots.push(Size)
        }
        flow.record(&program.steps, index, operands)?;
        stack.truncate(split);
        stack.push(index)
    }
    if stack.len() != 1 {
        return Err(bad());
    }
    flow.resolve(&program.steps, roles)
}

/// Edges point to earlier postorder steps. A single reverse traversal
/// propagates each transfer's required access to all reaching acquisitions.
/// An ordinary open may support either access. The standard stream profile
/// must have one unambiguous direction and a matching selected descriptor.
#[derive(Default)]
struct ReceiverFlow {
    locals: BTreeMap<usize, usize>,
    inputs: Vec<Vec<usize>>,
    access: Vec<Access>,
}

#[derive(Clone, Copy, Default)]
struct Access {
    read: bool,
    write: bool,
}

impl ReceiverFlow {
    fn record(&mut self, steps: &[Step], index: usize, operands: &[usize]) -> Result<()> {
        let Step(_, ty, op) = &steps[index];
        let mut inputs = Vec::new();
        match op {
            Op::Local(id, _) => {
                let init = *operands.first().ok_or_else(bad)?;
                if matches!(steps[init].1, File | Acquisition) {
                    self.locals.insert(*id, init);
                }
            }
            Op::Slot(id) | Op::FileLoan(id) if matches!(ty, File | Acquisition) => {
                inputs.push(*self.locals.get(id).ok_or_else(bad)?);
            }
            Op::Block | Op::Branch | Op::Match | Op::Arm(_) if matches!(ty, File | Acquisition) => {
                inputs.extend(operands.iter().copied().filter(|&i| matches!(steps[i].1, File | Acquisition)));
            }
            Op::Import(_) if matches!(ty, Read | Write) => {
                let owner = *operands.first().ok_or_else(bad)?;
                if !matches!(steps[owner].2, Op::FileLoan(_)) {
                    return Err(bad());
                }
                self.access[owner] = Access { read: *ty == Read, write: *ty == Write };
            }
            _ => {}
        }
        self.inputs.push(inputs);
        self.access.push(Access::default());
        Ok(())
    }

    fn resolve(mut self, steps: &[Step], roles: &mut Roles) -> Result<()> {
        for (i, Step(start, ty, op)) in steps.iter().enumerate().rev() {
            let access = self.access[i];
            for &input in &self.inputs[i] {
                self.access[input].read |= access.read;
                self.access[input].write |= access.write;
            }
            let Op::Import(name) = op else { continue };
            if *ty != Acquisition || *start != i {
                continue;
            }
            let operation = match (access.read, access.write) {
                (true, false) => IoOp::Stdin,
                (false, true) => IoOp::Stdout,
                _ => return Err(invalid("ambiguous or unused standard stream acquisition")),
            };
            let role = roles.get_mut(name).ok_or_else(bad)?;
            if *role != Role::StreamAcquisition && *role != Role::Io(operation) {
                return Err(invalid("inconsistent standard stream receiver uses"));
            }
            *role = Role::Io(operation);
        }
        Ok(())
    }
}
