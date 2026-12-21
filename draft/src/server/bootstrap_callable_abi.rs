// Shared callable prototype decoding for publication tickets and bundle admission.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Type {
    Bool,
    I8,
    I16,
    I32,
    I64,
    ISize,
    U8,
    U16,
    U32,
    U64,
    USize,
    SharedBytes,
    MutableBytes,
    MutableAllocation,
    AllocationResult,
    OwnedBytes,
    OwnedAllocation,
}

impl Type {
    fn read(source: &str) -> Option<Self> {
        Some(match source {
            "Bool" => Self::Bool,
            "I8" => Self::I8,
            "I16" => Self::I16,
            "I32" => Self::I32,
            "I64" => Self::I64,
            "ISize" => Self::ISize,
            "U8" => Self::U8,
            "U16" => Self::U16,
            "U32" => Self::U32,
            "U64" => Self::U64,
            "USize" => Self::USize,
            "ByteSlice" => Self::SharedBytes,
            "ByteVec" => Self::OwnedBytes,
            "Allocation<U8>" => Self::OwnedAllocation,
            _ => return None,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct CallablePrototype<'a> {
    pub(super) parameters: [Option<(&'a str, Type)>; 16],
    pub(super) result: Type,
}

impl<'a> CallablePrototype<'a> {
    pub(super) fn read(source: &'a str) -> Option<Self> {
        Self::read_profile(source, false, false)
    }

    pub(super) fn read_profile(source: &'a str, flow: bool, owner: bool) -> Option<Self> {
        let (list, result) = source.strip_prefix('(')?.split_once(") -> ")?;
        let mut signature = Self {
            parameters: [None; 16],
            result: if flow && result == r#"{"result":["Allocation<U8>","U8"]}"# {
                Type::AllocationResult
            } else { Type::read(result)? },
        };
        if list.is_empty() {
            return Some(signature);
        }
        for (index, parameter) in list.split(", ").enumerate() {
            let (name, ty) = parameter.split_once(": ")?;
            let mut bytes = name.bytes();
            if !matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
                || bytes.any(|value| value != b'_' && !value.is_ascii_alphanumeric())
                || signature
                    .parameters
                    .iter()
                    .flatten()
                    .any(|(previous, _)| *previous == name)
            {
                return None;
            }
            let ty = if flow && ty == r#""&mut [U8]""# { Type::MutableBytes }
                else if owner && ty == r#""&mut Allocation<U8>""# { Type::MutableAllocation }
                else { Type::read(ty)? };
            *signature.parameters.get_mut(index)? = Some((name, ty));
        }
        Some(signature)
    }
}

// Ticket ABI: result tag, arity, and the 16 parameter slots in source order.
// Tags are shared with the checked LLMLang grammar. No body tokens or Rust
// text are carried in this projection.
pub(super) fn flow_abi(signature: &str, vector: bool, owner: bool) -> Option<[u8; 18]> {
    fn tag(kind: Type, vector: bool, owner: bool) -> Option<u8> {
        Some(match kind {
            Type::I32 => 1,
            Type::USize => 2,
            Type::U8 => 3,
            Type::SharedBytes => 4,
            Type::Bool => 5,
            Type::U64 => 6,
            Type::MutableBytes => 8,
            Type::OwnedAllocation => 9,
            Type::AllocationResult => 11,
            Type::OwnedBytes if vector => 12,
            Type::MutableAllocation if owner => 25,
            _ => return None,
        })
    }
    let signature = CallablePrototype::read_profile(signature, true, owner)?;
    let mut abi = [0; 18];
    abi[0] = tag(signature.result, vector, owner)?;
    for (index, (_, kind)) in signature.parameters.into_iter().flatten().enumerate() {
        abi[1] += 1;
        abi[index + 2] = tag(kind, vector, owner)?;
    }
    Some(abi)
}
