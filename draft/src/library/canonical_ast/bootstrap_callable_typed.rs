//! Fixed-storage expression and statement lowering executed by the LLMLang launcher.
use super::bootstrap_callable::OutputPaths;
use quote::quote;
use syn::{parse_quote, Stmt};

// Profiles are cumulative. Only the archived generations compare
// literal provider spellings in the launcher itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum GrammarLevel {
    Typed,
    Flow,
    Vector,
    Owner,
    Hosted,
    Tickets,
}

/// The v4-v6 grammar stores a namespace as a byte literal tested just
/// before the first path separator. Read that operand without assuming
/// any spelling for a local variable, an interface or a package. The
/// caller checks the complete branch and the exact retained import slot.
pub(super) fn archived_namespace(branch: &syn::ExprIf, acquire: &str, write: &str) -> Option<String> {
    use syn::{visit_mut::{self, VisitMut}, BinOp, Expr, Lit};
    fn compared(expr: &Expr) -> Option<&syn::LitByteStr> {
        let Expr::Binary(test) = expr else { return None };
        let Expr::Lit(value) = test.right.as_ref() else { return None };
        let Lit::ByteStr(bytes) = &value.lit else { return None };
        matches!(test.op, BinOp::Eq(_)).then_some(bytes)
    }
    #[derive(Default)]
    struct Names(std::collections::BTreeSet<String>);
    impl VisitMut for Names {
        fn visit_expr_binary_mut(&mut self, expr: &mut syn::ExprBinary) {
            if matches!(expr.op, BinOp::And(_))
                && compared(&expr.right).is_some_and(|value| value.value() == b":")
            {
                if let Some(name) = compared(&expr.left).and_then(|v| String::from_utf8(v.value()).ok()) {
                    self.0.insert(name);
                }
            }
            visit_mut::visit_expr_binary_mut(self, expr);
        }
    }
    let mut candidates = Names::default();
    candidates.visit_expr_if_mut(&mut branch.clone());
    let mut slots = candidates.0.into_iter().filter(|slot| {
        [acquire, write].into_iter().all(|name|
            matches!(crate::unified_imports::slot_prefixes_interface(slot, name), Ok(true)))
    });
    let slot = slots.next()?;
    slots.next().is_none().then_some(slot)
}

pub(super) fn statement(slot: &OutputPaths) -> Stmt {
    template(slot, GrammarLevel::Typed, None)
}

pub(super) fn flow_statement(slot: &OutputPaths) -> Stmt {
    template(slot, GrammarLevel::Flow, None)
}

pub(super) fn vector_statement(slot: &OutputPaths) -> Stmt {
    template(slot, GrammarLevel::Vector, None)
}

pub(super) fn owner_statement(slot: &OutputPaths) -> Stmt {
    template(slot, GrammarLevel::Owner, None)
}

pub(super) fn hosted_statement(slot: &OutputPaths, results: &(String, String)) -> Stmt {
    template(slot, GrammarLevel::Hosted, Some(results))
}

pub(super) fn ticket_statement(slot: &OutputPaths, results: &(String, String)) -> Stmt {
    template(slot, GrammarLevel::Tickets, Some(results))
}

// These are generation-time rules. The authenticated launcher grammar must
// remain identical, including the spelling of its unsuffixed type tags.
#[derive(Clone, Copy)]
enum VectorCall {
    CopySlice,
    AppendSlice,
}

#[derive(Clone, Copy)]
enum OwnerUse {
    Shared,
    Exclusive,
    Transfer,
}

impl VectorCall {
    // Tags are assigned by vector_ticket after provider selection. The
    // ordinary call stack checks arity and each argument against that ticket.
    fn ticket(self) -> syn::Index {
        syn::Index::from(match self { Self::CopySlice => 13usize, Self::AppendSlice => 14 })
    }

    fn result(self) -> syn::Index {
        match self {
            Self::CopySlice => owner_tag(),
            Self::AppendSlice => syn::Index::from(7usize), // unit
        }
    }

    fn rust_open(self) -> TokenStream {
        match self {
            Self::CopySlice => quote!(b"crate::llmlang_bootstrap_vec_copy("),
            Self::AppendSlice => quote!(b"crate::llmlang_bootstrap_vec_append("),
        }
    }
}

fn owner_tag() -> syn::Index {
    syn::Index::from(12usize) // ByteVec
}

// The renderer only supplies the operand spelling. The shared lowering
// checks exclusive access and invalidates a moved slot independently of it.
// The source binding retains its owner type across either kind of borrow.
fn vector_slot(limit: &syn::Index, render: fn(OwnerUse) -> TokenStream) -> TokenStream {
    let owner = owner_tag();
    let append = VectorCall::AppendSlice.ticket();
    let read = render(OwnerUse::Shared);
    let write = render(OwnerUse::Exclusive);
    let transfer = render(OwnerUse::Transfer);
    quote! {
        if ty == #owner && ops > 0 && operators[ops - 1] == b"length" {
            #read
        } else if ty == #owner && ops > 0 && operators[ops - 1] == b"call"
            && authority[call_tickets[ops - 1] + 128] == #append && call_counts[ops - 1] == 0 {
            if !mutable[slot] || used > #limit - 16 { return 1; }
            #write
            ty = 15;
        } else if ty == #owner {
            #transfer
            types[slot] = 0;
        }
    }
}

fn rust_operand(action: OwnerUse) -> TokenStream {
    // Rust borrows for length and moves a bare owner by value. Its lexical
    // drops cover only still-live bindings, including on early return. The
    // parser's scope stack alone is not a destruction schedule for C.
    match action {
        OwnerUse::Shared | OwnerUse::Transfer => quote!(),
        OwnerUse::Exclusive => quote!(pieces[used - 2] = b"&mut v_";),
    }
}

fn template(slot: &OutputPaths, level: GrammarLevel, results: Option<&(String, String)>) -> Stmt {
    let OutputPaths { acquire, write, .. } = slot;
    let flow = level >= GrammarLevel::Flow;
    let vector = level >= GrammarLevel::Vector;
    let owner = level >= GrammarLevel::Owner;
    let hosted = level >= GrammarLevel::Hosted;
    let tickets = level >= GrammarLevel::Tickets;
    let archived = slot.archived_namespace.as_ref().filter(|_| !tickets).map(|name| {
        syn::LitByteStr::new(name.as_bytes(), proc_macro2::Span::call_site())
    });
    let marker = match level {
        GrammarLevel::Tickets => quote!(ticket_callable_implementation),
        GrammarLevel::Hosted => quote!(hosted_callable_implementation),
        GrammarLevel::Owner => quote!(owner_callable_implementation),
        GrammarLevel::Vector => quote!(vector_callable_implementation),
        GrammarLevel::Flow => quote!(flow_callable_implementation),
        GrammarLevel::Typed => quote!(typed_callable_implementation),
    };
    let header = if flow {
        quote!(slice::len(args) >= 5 && &args[0][..] == b"--internal-bootstrap-callable-v1")
    } else {
        quote!(slice::len(args) == 4 && &args[0][..] == b"--internal-bootstrap-callable-v1"
            && !(slice::len(&args[2][..]) >= 11
                && &args[2][slice::len(&args[2][..]) - 11..] == b" -> ByteVec"))
    };
    let token_limit = syn::Index::from(if hosted { 24576usize } else if vector { 4096usize } else if flow { 1024 } else { 256 });
    let token_storage = syn::Index::from(token_limit.index as usize + if flow { 16 } else { 8 });
    let field_limit = syn::Index::from(if vector { 262144usize } else if flow { 8192 } else { 2048 });
    let fragment_limit = syn::Index::from(if hosted { 65536usize } else if vector { 16384usize } else { 4096 });
    let output_limit = syn::Index::from(if hosted { 393216usize } else if vector { 262144usize } else { 16384 });
    let ticket_size = syn::Index::from(if vector { 242usize } else { 146 });
    let ticket_field = if hosted { quote! {
        if slice::len(&args[frame + 3][..]) == 0 { return 1; }
        let member_abi = args[frame + 3][0];
        if member_abi < 1 || member_abi > 3 { return 1; }
        let authority = &args[frame + 3][1..];
    } } else if vector { quote! {
        if slice::len(&args[frame + 3][..]) == 0 || args[frame + 3][0] != 1 { return 1; }
        let authority = &args[frame + 3][1..];
    } } else { quote! { let authority = &args[frame + 3][..]; } };
    let flow_loop = if flow {
        quote! {
            let fields = slice::len(args) - 1;
            if fields % 4 != 0 || fields > 64 * 4 { return 1; }
            let frames = fields / 4;
            let mut frame: USize = 1;
            let mut assembled: Option<Allocation<U8>> = None;
        }
    } else { quote!() };
    let subject = if flow { quote!(&args[frame][..]) } else { quote!(#marker) };
    let subject_digit = if flow { quote!(args[frame][digit]) } else { quote!(#marker[digit]) };
    let setup = if flow { quote! {
        #ticket_field
        let authority_length = slice::len(authority);
        if authority_length > #ticket_size * 64 || authority_length % #ticket_size != 0 { return 1; }
    } } else { quote!() };
    let input_fields = if flow { quote!([&args[frame + 1][..], &args[frame + 2][..]]) }
        else { quote!([&args[2][..], &args[3][..]]) };
    let reserve = if flow { quote! {
        let allocation: Option<Allocation<U8>> = if frame == 1 {
            let reservation = if frames == 1 { needed } else { frames * #output_limit };
            allocation::try_values(reservation)
        } else { assembled };
    } } else { quote! {
        let allocation: Option<Allocation<U8>> = allocation::try_values(needed);
    } };
    let after_copy = if flow { quote! {
        frame += 4;
        if frame <= fields {
            assembled = Some(product);
            continue;
        }
    } } else { quote!() };
    let quoted_tokens = if flow { quote! {
        b'"' | b'b' if first == b'"' || at < length && (input[at] == b'"' || input[at] == b'\'') => {
            let delimiter = if first == b'"' { first } else { input[at] };
            if first == b'b' { at += 1; }
            let mut units: USize = 0;
            loop {
                if at >= length { return 1; }
                let byte = input[at];
                at += 1;
                if byte == delimiter { break; }
                if byte == b'\\' {
                    if at >= length { return 1; }
                    match input[at] {
                        b'\\' | b'"' | b'\'' | b'n' | b'r' | b't' | b'0' => at += 1,
                        b'x' => {
                            at += 1;
                            let mut digit: USize = 0;
                            while digit < 2 {
                                if at >= length { return 1; }
                                match input[at] {
                                    b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F' => (),
                                    _ => return 1,
                                }
                                at += 1;
                                digit += 1;
                            }
                        }
                        _ => return 1,
                    }
                } else if byte < 32 || byte > 126 { return 1; }
                units += 1;
            }
            if delimiter == b'\'' && units != 1 { return 1; }
        }
    } } else { quote!() };
    let minus = if owner { quote!(b'-' => if at < length && input[at] == b'=' { at += 1; },) } else { quote!() };
    let hosted_compound = if hosted { quote! {
        b'*' | b'/' | b'%' => if at < length && input[at] == b'=' { at += 1; },
    } } else { quote!() };
    let extra_punctuation = if flow { quote! {
        #minus
        #hosted_compound
        b'+' => if at < length && input[at] == b'=' { at += 1; },
        b'.' => {
            if at >= length || input[at] != b'.' { return 1; }
            at += 1;
            if at < length && input[at] == b'=' { at += 1; }
        }
    } } else { quote!() };
    let simple_punctuation = if hosted { quote!(b';') } else if owner { quote!(b'*' | b'/' | b';') } else if vector { quote!(b'-' | b'*' | b'/' | b';') } else if flow { quote!(b'-' | b'*' | b';') } else { quote!(b'-' | b'+' | b'*' | b';') };
    let comparators = if flow { quote! {
        if at < length && (input[at] == b'=' || first == b'=' && input[at] == b'>'
            || (first == b'<' || first == b'>' || first == b'&' || first == b'|') && input[at] == first) {
            at += 1;
        }
    } } else { quote! {
        if at < length && (input[at] == b'='
            || (first == b'<' || first == b'&' || first == b'|') && input[at] == first) {
            at += 1;
        }
    } };
    let type_names = if owner { quote!([&b"I32"[..], b"USize", b"U8", b"ByteSlice", b"Bool", b"U64", b"", b"\"&mut [U8]\"", b"", b"", b"", b"ByteVec",
        b"", b"", b"", b"", b"", b"", b"", b"", b"", b"", b"", b"", b"\"&mut Allocation<U8>\""]) }
        else if flow { quote!([&b"I32"[..], b"USize", b"U8", b"ByteSlice", b"Bool", b"U64", b"", b"\"&mut [U8]\"", b"", b"", b"", b"ByteVec"]) }
        else { quote!([&b"I32"[..], b"USize", b"U8", b"ByteSlice", b"Bool"]) };
    let rust_types = if owner { quote!([&b"i32"[..], b"u64", b"u8", b"&[u8]", b"bool", b"u64", b"", b"&mut [u8]", b"Allocation<u8>", b"Option<Allocation<u8>>",
            b"core::result::Result<Allocation<u8>,u8>", b"Vec<u8>", b"", b"", b"", b"", b"", b"", b"", b"", b"", b"", b"", b"", b"&mut Allocation<u8>"]) }
        else if flow { quote!([&b"i32"[..], b"u64", b"u8", b"&[u8]", b"bool", b"u64", b"", b"&mut [u8]", b"Allocation<u8>", b"Option<Allocation<u8>>",
            b"core::result::Result<Allocation<u8>,u8>", b"Vec<u8>"]) }
        else { quote!([&b"i32"[..], b"u64", b"u8", b"&[u8]", b"bool"]) };
    let type_count = syn::Index::from(if owner { 25usize } else if flow { 12 } else { 5 });
    let prototype_parameter = if flow { quote! {
        let mut ty: USize = 0;
        while ty < #type_count && type_names[ty] != prototype[at + 2] { ty += 1; }
        let mut width: USize = 3;
        if ty == #type_count && prototype[at + 2] == b"Allocation" && prototype[at + 3] == b"<"
            && prototype[at + 4] == b"U8" && prototype[at + 5] == b">" {
            ty = 8;
            width = 6;
        }
        if ty == #type_count || type_names[ty] == empty && ty != 8 { return 1; }
    } } else { quote! {
        let mut ty: USize = 0;
        while ty < #type_count && type_names[ty] != prototype[at + 2] { ty += 1; }
        if ty == #type_count { return 1; }
    } };
    let parameter_name = if owner { quote!(if ty == 8 { &b"mut v_"[..] } else { &b"v_"[..] }) } else { quote!(b"v_") };
    let advance_parameter = if flow { quote!(at += width;) } else { quote!(at += 3;) };
    let prototype_result = if flow { quote! {
        if prototype[at + 1] != b"-" || prototype[at + 2] != b">" { return 1; }
        let mut result: USize = 0;
        while result < 12 && type_names[result] != prototype[at + 3] { result += 1; }
        if result == 12 && at + 12 == counts[0] && &prototype[at + 3..at + 12] == [
            &b"{"[..], b"\"result\"", b":", b"[", b"\"Allocation<U8>\"", b",", b"\"U8\"", b"]", b"}",
        ] {
            result = 10;
        } else if result != 0 && result != 1 && result != 2 && result != 4
            && result != 5 && result != 11 || at + 4 != counts[0] { return 1; }
    } } else { quote! {
        if prototype[at + 1] != b"-" || prototype[at + 2] != b">" || at + 4 != counts[0] { return 1; }
        let mut result: USize = 0;
        while result < #type_count && type_names[result] != prototype[at + 3] { result += 1; }
        if result == 5 || result == 3 { return 1; }
    } };
    let wide_scalar = if vector { quote!(&& ty != 16 && ty != 22) } else { quote!() };
    let shift_type_check = if vector { quote!() } else { quote!(|| priority == 4 && ty != 2 && ty != 6) };
    let comparisons = if flow { quote! {
        if priority < 3 && ty != 5 || priority == 3 && ty == 4 && operation != b"==" && operation != b"!="
            || priority == 3 && ty == 7
            || priority >= 4 && ty != 1 && ty != 2 && ty != 3 && ty != 6 #wide_scalar
            #shift_type_check { return 1; }
    } } else { quote! {
        if priority < 3 && ty != 5 || priority == 3 && ty > 3
            || priority >= 4 && ty != 1 && ty != 2 || priority == 4 && ty != 2 { return 1; }
    } };
    let cast_type = if vector { quote! {
        if before != 1 && before != 2 && before != 3 && before != 6 && before != 16 && before != 22 { return 1; }
        let target = if cast == b"USize" { 2 } else if cast == b"I32" { 1 }
            else if cast == b"U64" { 6 } else if cast == b"U8" { 3 }
            else if cast == b"I64" { 16 } else if cast == b"U32" { 22 } else { return 1; };
        pieces[used] = if target == 1 { &b" as i32"[..] } else if target == 3 { &b" as u8"[..] }
            else if target == 16 { &b" as i64"[..] } else if target == 22 { &b" as u32"[..] } else { &b" as u64"[..] };
    } } else if flow { quote! {
        let target = if (before == 3 || before == 1) && cast == b"USize" { 2 }
            else if before == 3 && cast == b"I32" { 1 }
            else if (before == 3 || before == 2 || before == 1) && cast == b"U64" { 6 }
            else if (before == 6 || before == 2) && cast == b"U8" { 3 } else { return 1; };
        pieces[used] = if target == 1 { &b" as i32"[..] }
            else if target == 3 { &b" as u8"[..] } else { &b" as u64"[..] };
    } } else { quote! {
        let target = if (before == 3 || before == 1) && cast == b"USize" { 2 }
            else if before == 3 && cast == b"I32" { 1 } else { return 1; };
        pieces[used] = if target == 1 { &b" as i32"[..] } else { &b" as u64"[..] };
    } };
    let indexed_type = if flow { quote!(if value_types[values - 1] >= 17 { value_types[values - 1] - 16 } else { 3 }) }
        else { quote!(3) };
    let slice_place = if flow { quote!(types[slot] != 4 && types[slot] != 8 && (types[slot] < 17 || types[slot] > 21)) } else { quote!(types[slot] != 4) };
    let index_place = if flow { quote!(value_types[values - 1] != 4 && value_types[values - 1] != 8
        && (value_types[values - 1] < 17 || value_types[values - 1] > 21)) }
        else { quote!(value_types[values - 1] != 4) };
    let index_base = if flow { quote!(value_types[values - 2] != 4 && value_types[values - 2] != 8
        && (value_types[values - 2] < 17 || value_types[values - 2] > 21)) }
        else { quote!(value_types[values - 2] != 4) };
    let vector_use = if vector { vector_slot(&fragment_limit, rust_operand) } else { quote!() };
    let variable_type = if vector { quote!(let mut ty;) } else { quote!(let ty;) };
    let move_binding = if flow { quote! {
        #vector_use
        if ty == 0 { return 1; }
        if ty == 9 || ty == 10 || ty == 11 { types[slot] = 0; }
    } } else { quote!() };
    let numeric_literal = if flow { flow_literal(vector) } else { legacy_literal() };
    let shift = if flow { quote!(token == b"<<" || token == b">>") } else { quote!(token == b"<<") };
    let shift_fragments = if flow { quote! {
        else if operation == b">>" { &b").checked_shr(u32::try_from("[..] }
    } } else { quote!() };
    let shift_suffix = if flow { quote!(operation == b"<<" || operation == b">>") } else { quote!(operation == b"<<") };
    let prefix = if vector { quote! {
        if token == b"!" {
            if ops == 256 { return 1; }
            operators[ops] = token;
            ranks[ops] = 8;
            ops += 1;
            at += 1;
            continue;
        }
    } } else { quote!() };
    let before_reduce = if vector { quote!() } else { quote!(if values < 2 { return 1; }) };
    let after_reduce = if vector { quote!(if values < 2 { return 1; }) } else { quote!() };
    let unary_reduce = if vector { quote! {
        if operation == b"!" {
            if values == 0 || value_types[values - 1] != 5 { return 1; }
            let first = operands[values - 1];
            let mut i = used;
            while i > first {
                i -= 1;
                pieces[i + 1] = pieces[i];
            }
            pieces[first] = b"(!";
            pieces[used + 1] = b")";
            used += 2;
            continue;
        }
    } } else { quote!() };
    let shift_rank = syn::Index::from(if vector { 5usize } else { 4 });
    let sum_rank = syn::Index::from(if vector { 6usize } else { 5 });
    let product_rank = syn::Index::from(if vector { 7usize } else { 6 });
    let bit_rank = if vector { quote!(else if token == b"|" { 4 }) } else { quote!() };
    let arithmetic = if vector { quote!(priority >= 4 && operation != b"|") } else { quote!(priority >= 4) };
    let output_type = if vector { quote!(if priority >= 4 { ty } else { 5 }) }
        else { quote!(if arithmetic { ty } else { 5 }) };
    let multiply = if vector { quote!(token == b"*" || token == b"/") } else { quote!(token == b"*") };
    let local_capacity = syn::Index::from(if vector { 64usize } else { 32 });
    let find_operand = if vector { quote! {
        let mut last = bindings;
        while slot < bindings {
            if names[slot] == body[at] { last = slot; }
            slot += 1;
        }
        slot = last;
    } } else { quote!(while slot < bindings && names[slot] != body[at] { slot += 1; }) };
    let division_check = if vector { quote! {
        if operation == b"/" && (ty == 1 || ty == 16) { return 1; }
    } } else { quote!() };
    let division_fragment = if vector { quote! {
        else if operation == b"/" { &b").checked_div("[..] }
    } } else { quote!() };
    let arithmetic_end = if vector { quote! {
        if operation == b"/" { &b").ok_or(LlmlangError::DivisionByZero)?"[..] }
        else if arithmetic { &b").ok_or(LlmlangError::ArithmeticOverflow)?"[..] } else { empty }
    } } else { quote! {
        if arithmetic { &b").ok_or(LlmlangError::ArithmeticOverflow)?"[..] } else { empty }
    } };
    let (block_setup, statement_setup, operand_setup, special_atom, separators, statement_finish, tuple_reset) =
        if flow { flow_grammar(vector, owner, archived.as_ref()) } else { legacy_grammar() };

    let typed_pieces = if hosted { quote!() } else { quote!(let mut pieces = [empty; #fragment_limit];) };
    let typed_used = if hosted { quote!(used = 3;) } else { quote!(let mut used: USize = 3;) };
    let typed = quote! {
            // Type tags: 1 I32, 2 USize, 3 U8, 4 ByteSlice, 5 Bool.
            let type_names = #type_names;
            let rust_types = #rust_types;
            let mut names = [empty; #local_capacity];
            let mut types = [0 as USize; #local_capacity];
            let mut bindings: USize = 0;
            #typed_pieces
            pieces[0] = b"pub fn llmlang_source_";
            pieces[1] = #subject;
            pieces[2] = b"(";
            #typed_used
            let prototype = &tokens[0];
            if prototype[0] != b"(" { return 1; }
            let mut at: USize = 1;
            while prototype[at] != b")" {
                if bindings == 16 || prototype[at + 1] != b":" { return 1; }
                let name = prototype[at];
                if name == empty || name == b"_" { return 1; }
                match name[0] {
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                    _ => return 1,
                }
                let mut previous: USize = 0;
                while previous < bindings {
                    if names[previous] == name { return 1; }
                    previous += 1;
                }
                #prototype_parameter
                names[bindings] = name;
                types[bindings] = ty + 1;
                bindings += 1;
                pieces[used] = #parameter_name;
                pieces[used + 1] = name;
                pieces[used + 2] = b":";
                pieces[used + 3] = rust_types[ty];
                pieces[used + 4] = b",";
                used += 5;
                #advance_parameter
                if prototype[at] == b")" { break; }
                if prototype[at] != b"," || prototype[at + 1] == b")" { return 1; }
                at += 1;
            }
            #prototype_result
            pieces[used] = b")->core::result::Result<";
            pieces[used + 1] = rust_types[result];
            pieces[used + 2] = b",LlmlangError>{";
            used += 3;
            result += 1;

            let body = &tokens[1];
            if body[0] != b"{" { return 1; }
            at = 1;
            #block_setup
            loop {
                if at >= counts[1] || used > #fragment_limit - 40 { return 1; }
                #statement_setup

                // Operator and operand stacks hold types and the start of each
                // expression in the output fragments. Reduction wraps fragments in place.
                let mut operators = [empty; 256];
                let mut ranks = [0 as USize; 256];
                let mut operands = [0 as USize; 256];
                let mut value_types = [0 as USize; 256];
                let mut ops: USize = 0;
                let mut values: USize = 0;
                let mut expect_value = true;
                #operand_setup
                loop {
                    if at > counts[1] || used > #fragment_limit - 16 { return 1; }
                    let token = body[at];
                    if expect_value {
                        #prefix
                        #special_atom
                        if token == b"(" {
                            if ops == 256 { return 1; }
                            #tuple_reset
                            operators[ops] = token;
                            ranks[ops] = 0;
                            ops += 1;
                            at += 1;
                            continue;
                        }
                        if values == 256 || token == empty { return 1; }
                        operands[values] = used;
                        let mut slot: USize = 0;
                        let len = token == b"slice" && body[at + 1] == b":" && body[at + 2] == b":"
                            && body[at + 3] == b"len" && body[at + 4] == b"(";
                        if len {
                            at += 5;
                            if body[at + 1] != b")" { return 1; }
                        }
                        #find_operand
                        #variable_type
                        if slot < bindings {
                            if len {
                                if #slice_place { return 1; }
                                pieces[used] = b"v_";
                                pieces[used + 1] = names[slot];
                                pieces[used + 2] = b".len() as u64";
                                used += 3;
                                ty = 2;
                                at += 2;
                            } else {
                                pieces[used] = b"v_";
                                pieces[used + 1] = names[slot];
                                used += 2;
                                ty = types[slot];
                                #move_binding
                                at += 1;
                            }
                        } else {
                            if len { return 1; }
                            #numeric_literal
                        }
                        value_types[values] = ty;
                        values += 1;
                        expect_value = false;
                        continue;
                    }

                    if token == b"as" {
                        let before = value_types[values - 1];
                        let cast = body[at + 1];
                        #cast_type
                        used += 1;
                        value_types[values - 1] = target;
                        at += 2;
                        continue;
                    }
                    if token == b"[" {
                        if ops == 256 || #index_place { return 1; }
                        operators[ops] = token;
                        ranks[ops] = 0;
                        ops += 1;
                        pieces[used] = b".get(usize::try_from(";
                        used += 1;
                        at += 1;
                        expect_value = true;
                        continue;
                    }

                    let rank = if token == b"||" { 1 } else if token == b"&&" { 2 }
                        else if token == b"<" || token == b"<=" || token == b">" || token == b">="
                            || token == b"==" || token == b"!=" { 3 }
                        #bit_rank
                        else if #shift { #shift_rank }
                        else if token == b"+" || token == b"-" { #sum_rank }
                        else if #multiply { #product_rank } else { 0 };
                    if ops != 0 && ranks[ops - 1] != 0 && ranks[ops - 1] >= rank {
                        #before_reduce
                        ops -= 1;
                        let operation = operators[ops];
                        #unary_reduce
                        #after_reduce
                        let priority = ranks[ops];
                        let left = values - 2;
                        let ty = value_types[left];
                        if ty != value_types[left + 1] { return 1; }
                        #comparisons
                        #division_check
                        let first = operands[left];
                        let middle = operands[left + 1];
                        let arithmetic = #arithmetic;
                        // Move right and left fragments separately, retaining evaluation order.
                        let mut i = used;
                        while i > middle {
                            i -= 1;
                            pieces[i + 3] = pieces[i];
                        }
                        i = middle;
                        while i > first {
                            i -= 1;
                            pieces[i + 2] = pieces[i];
                        }
                        pieces[first] = b"(";
                        pieces[first + 1] = if arithmetic { &b"("[..] } else { empty };
                        pieces[middle + 2] = if operation == b"+" { &b").checked_add("[..] }
                            else if operation == b"-" { &b").checked_sub("[..] }
                            else if operation == b"*" { &b").checked_mul("[..] }
                            else if operation == b"<<" { &b").checked_shl(u32::try_from("[..] }
                            #shift_fragments
                            #division_fragment
                            else { operation };
                        pieces[used + 3] = if #shift_suffix { &b").map_err(|_| LlmlangError::ArithmeticOverflow)?"[..] } else { empty };
                        pieces[used + 4] = #arithmetic_end;
                        pieces[used + 5] = b")";
                        used += 6;
                        value_types[left] = #output_type;
                        values -= 1;
                        continue;
                    }
                    if rank != 0 {
                        if ops == 256 { return 1; }
                        operators[ops] = token;
                        ranks[ops] = rank;
                        ops += 1;
                        at += 1;
                        expect_value = true;
                        continue;
                    }
                    #separators
                    if ops == 0 { break; }
                    ops -= 1;
                    if token == b")" && operators[ops] == b"(" {
                        // Always parenthesize explicit groups before a postfix cast.
                        let first = operands[values - 1];
                        let mut i = used;
                        while i > first {
                            i -= 1;
                            pieces[i + 1] = pieces[i];
                        }
                        pieces[first] = b"(";
                        pieces[used + 1] = b")";
                        used += 2;
                    } else if token == b"]" && operators[ops] == b"[" {
                        if values < 2 || value_types[values - 1] != 2 || #index_base { return 1; }
                        pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?).copied().ok_or(LlmlangError::InvalidInput)?";
                        used += 1;
                        values -= 1;
                        value_types[values - 1] = #indexed_type;
                    } else { return 1; }
                    at += 1;
                }

                #statement_finish
            }

    };
    let member_lowering = if hosted {
        let hosted_member = super::bootstrap_hosted_callable::emit(results.expect("hosted result types"), &subject, &fragment_limit, archived.as_ref());
        quote! {
            let mut pieces = [empty; #fragment_limit];
            let mut used: USize = 0;
            if member_abi == 1 { #typed } else { #hosted_member }
        }
    } else { typed };

    let emit = quote! {
            if slice::len(#subject) != 64 { return 1; }
            let mut digit: USize = 0;
            while digit < 64 {
                match #subject_digit {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return 1,
                }
                digit += 1;
            }
            let empty = &b""[..];
            #setup
            let inputs = #input_fields;
            // The extra empty slots are lookahead sentinels. The lexer never writes them.
            let mut tokens = [[empty; #token_storage]; 2];
            let mut counts = [0 as USize; 2];
            let mut stream: USize = 0;
            while stream < 2 {
                let input = inputs[stream];
                let length = slice::len(input);
                if length > #field_limit { return 1; }
                let mut at: USize = 0;
                while at < length {
                    let start = at;
                    let first = input[at];
                    at += 1;
                    match first {
                        b' ' | b'\t' | b'\r' | b'\n' => continue,
                        #quoted_tokens
                        #extra_punctuation
                        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => {
                            while at < length {
                                match input[at] {
                                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => at += 1,
                                    _ => break,
                                }
                            }
                        }
                        b'<' | b'>' | b'=' | b'!' | b'&' | b'|' => {
                            #comparators
                        }
                        b'(' | b')' | b'{' | b'}' | b'[' | b']' | b':' | b',' |
                        #simple_punctuation => (),
                        _ => return 1,
                    }
                    if counts[stream] == #token_limit { return 1; }
                    tokens[stream][counts[stream]] = &input[start..at];
                    counts[stream] += 1;
                }
                stream += 1;
            }

            #member_lowering
            let mut needed: USize = 0;
            let mut piece: USize = 0;
            while piece < used {
                let length = slice::len(pieces[piece]);
                if length > #output_limit - needed { return 2; }
                needed += length;
                piece += 1;
            }
            #reserve
            let mut product = match allocation { Some(owner) => owner, None => return 2 };
            piece = 0;
            while piece < used {
                let chunk = pieces[piece];
                let mut byte: USize = 0;
                while byte < slice::len(chunk) {
                    match allocation::push(&mut product, chunk[byte]) {
                        Ok(()) => (),
                        Err(_) => return 2,
                    }
                    byte += 1;
                }
                piece += 1;
            }
            #after_copy
            let complete = allocation::into_values(product);
            let mut output = match #acquire() { Ok(file) => file, Err(_) => return 2 };
            return match #write(&mut output, &complete[..]) {
                Ok(()) => 0,
                Err(_) => 2,
            };

    };
    if flow {
        parse_quote! {
            if #header {
                let #marker = &args[1][..];
                #flow_loop
                loop { #emit }
            }
        }
    } else {
        parse_quote! {
            if #header {
                let #marker = &args[1][..];
                #emit
            }
        }
    }
}

use proc_macro2::TokenStream;

type Grammar = (TokenStream, TokenStream, TokenStream, TokenStream, TokenStream, TokenStream, TokenStream);

fn legacy_grammar() -> Grammar {
    (quote!(let mut guard = false;), quote! {
                let statement = body[at];
                let mut local = empty;
                let mut needed_type: USize = 0;
                if statement == b"if" {
                    if guard { return 1; }
                    at += 1;
                    needed_type = 5;
                    pieces[used] = b"if ";
                    used += 1;
                } else if statement == b"let" {
                    if guard || bindings == 32 || body[at + 2] != b"=" { return 1; }
                    local = body[at + 1];
                    if local == empty || local == b"_" { return 1; }
                    match local[0] {
                        b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                        _ => return 1,
                    }
                    let mut prior: USize = 0;
                    while prior < bindings {
                        if names[prior] == local { return 1; }
                        prior += 1;
                    }
                    pieces[used] = b"let v_";
                    pieces[used + 1] = local;
                    pieces[used + 2] = b"=";
                    used += 3;
                    at += 3;
                } else {
                    if guard && statement != b"return" { return 1; }
                    if statement == b"return" { at += 1; }
                    needed_type = result;
                    pieces[used] = b"return Ok(";
                    used += 1;
                }

    }, quote!(), quote!(), quote!(), quote! {
                if values != 1 || needed_type != 0 && value_types[0] != needed_type { return 1; }
                if statement == b"if" {
                    if body[at] != b"{" { return 1; }
                    pieces[used] = b"{";
                    used += 1;
                    guard = true;
                    at += 1;
                } else if local != empty {
                    if body[at] != b";" { return 1; }
                    names[bindings] = local;
                    types[bindings] = value_types[0];
                    bindings += 1;
                    pieces[used] = b";";
                    used += 1;
                    at += 1;
                } else {
                    if statement == b"return" {
                        if body[at] != b";" { return 1; }
                        at += 1;
                    }
                    if body[at] != b"}" { return 1; }
                    pieces[used] = b");}";
                    used += 1;
                    at += 1;
                    if !guard {
                        if at != counts[1] { return 1; }
                        break;
                    }
                    guard = false;
                }
    }, quote!())
}

fn flow_grammar(vector: bool, owner: bool, archived: Option<&syn::LitByteStr>) -> Grammar {
    let fragment_limit = syn::Index::from(if vector { 16384usize } else { 4096 });
    let match_hint = if vector { quote!(let mut match_hint: USize = 0;) } else { quote!() };
    let note_match_hint = if vector { quote!(match_hint = need; need = 0;) } else { quote!() };
    let conditional_match_type = if owner { quote!(else if choice_match { choice_type }) } else { quote!() };
    let establish_match_hint = if vector { quote! {
        match_result = if match_returns { result } #conditional_match_type else if local == empty && tuple_count == 0 { 7 } else { match_hint };
    } } else { quote! {
        match_result = if match_returns { result } else if local == empty { 7 } else { 0 };
    } };
    let call_trailing_comma = if vector { quote!((token == b")" || token == b"," && body[at + 1] == b")")) }
        else { quote!(token == b")") };
    let skip_trailing = if vector { quote!(if token == b"," { at += 1; }) } else { quote!() };
    let tuple_storage = if vector { quote! {
        let mut tuple_names = [empty; 6];
        let mut tuple_count: USize = 0;
        let mut tuple_expected: USize = 0;
    } } else { quote!() };
    let tuple_declare = if vector { quote! {
        if body[at] == b"(" {
            if mutable_local { return 1; }
            at += 1;
            tuple_count = 0;
            pieces[used] = b"let(";
            used += 1;
            loop {
                let name = body[at];
                if tuple_count == 6 || bindings + tuple_count == 64 || name == empty || name == b"_" { return 1; }
                match name[0] {
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                    _ => return 1,
                }
                let mut i: USize = 0;
                while i < tuple_count {
                    if tuple_names[i] == name { return 1; }
                    i += 1;
                }
                tuple_names[tuple_count] = name;
                tuple_count += 1;
                pieces[used] = b"v_";
                pieces[used + 1] = name;
                pieces[used + 2] = b",";
                used += 3;
                at += 1;
                if body[at] == b")" { break; }
                if body[at] != b"," { return 1; }
                at += 1;
            }
            if tuple_count < 2 { return 1; }
            at += 1;
            tuple_expected = 0;
            if body[at] == b":" {
                if body[at + 1] != b"(" { return 1; }
                tuple_expected = 1;
                at += 2;
                let mut field: USize = 0;
                loop {
                    let mut ty: USize = 0;
                    while ty < 6 && type_names[ty] != body[at] { ty += 1; }
                    if ty == 6 || field == tuple_count { return 1; }
                    tuple_expected = tuple_expected * 32 + ty + 1;
                    field += 1;
                    at += 1;
                    if body[at] == b")" { break; }
                    if body[at] != b"," { return 1; }
                    at += 1;
                }
                if field != tuple_count { return 1; }
                at += 1;
            }
            if body[at] != b"=" { return 1; }
            at += 1;
            pieces[used] = b")=";
            used += 1;
            if body[at] == b"if" {
                choice = 1;
                choice_type = tuple_expected;
                need = 5;
                at += 1;
                pieces[used] = b"if ";
                used += 1;
            } else if body[at] == b"match" {
                pattern_match = true;
                match_hint = tuple_expected;
                at += 1;
                pieces[used] = b"match ";
                used += 1;
            }
        }
    } } else { quote!() };
    let bind_tuple = |ty| quote! {
        let mut shape = #ty;
        if tuple_expected != 0 && tuple_expected != shape { return 1; }
        let mut element = tuple_count;
        while element != 0 {
            element -= 1;
            let kind = shape % 32;
            if kind == 0 || kind > 24 { return 1; }
            names[bindings + element] = tuple_names[element];
            types[bindings + element] = kind;
            mutable[bindings + element] = false;
            shape /= 32;
        }
        if shape != 1 { return 1; }
        bindings += tuple_count;
        tuple_count = 0;
    };
    let bind_tuple_value = bind_tuple(quote!(value_types[0]));
    let bind_tuple_choice = bind_tuple(quote!(choice_type));
    let bind_tuple_match = bind_tuple(quote!(match_result));
    let finish_tuple = if vector { quote! {
        else if tuple_count != 0 && !arm_block {
            if body[at] != b";" { return 1; }
            #bind_tuple_value
            pieces[used] = b";";
            used += 1;
            at += 1;
        }
    } } else { quote!() };
    let tuple_coverage = if owner { quote! {
            let tuple_width = width;
            let mut leading_bool: USize = 0;
            let mut residual_any = true;
    } } else { quote!() };
    let track_tuple_coverage = if owner { quote! {
            if residual_any && leading_bool != 0 {
                if leading_bool == 1 { tuple_true_any = true; } else { tuple_false_any = true; }
                fallback = fallback || tuple_true_any && tuple_false_any;
            }
    } } else { quote!() };
    let numeric_member_coverage = if owner { quote! {
        if ty == 5 { return 1; }
        residual_any = false;
    } } else { quote!() };
    let tuple_type = if owner { quote!(if ty != 1 && ty != 2 && ty != 3 && ty != 5 { return 1; }) }
        else { quote!(if ty != 1 && ty != 2 && ty != 3 { return 1; }) };
    let bool_value_pattern = if owner { quote! {
        b't' | b'f' if name == b"true" || name == b"false" => {
            if ty != 5 { return 1; }
            if width + 1 == tuple_width { leading_bool = if name == b"true" { 1 } else { 2 }; }
            else { residual_any = false; }
            fallback = false;
        }
    } } else { quote!() };
    let tuple_pattern = if vector { quote! {
        else if match_scrutinee > 32 && !fallback {
            if statement != b"(" { return 1; }
            let mut shape = match_scrutinee;
            let mut width: USize = 0;
            let mut types_reversed = [0 as USize; 6];
            while shape > 1 {
                if width == 6 { return 1; }
                types_reversed[width] = shape % 32;
                shape /= 32;
                width += 1;
            }
            if shape != 1 || width < 2 { return 1; }
            #tuple_coverage
            fallback = true;
            pieces[used] = b"(";
            used += 1;
            at += 1;
            while width != 0 {
                if used > #fragment_limit - 16 { return 1; }
                width -= 1;
                let name = body[at];
                let ty = types_reversed[width];
                #tuple_type
                if name == empty { return 1; }
                match name[0] {
                    #bool_value_pattern
                    b'0'..=b'9' => {
                        #numeric_member_coverage
                        let mut digit: USize = 0;
                        let length = slice::len(name);
                        if length > 3 { return 1; }
                        let mut value: USize = 0;
                        while digit < length {
                            if name[digit] < b'0' || name[digit] > b'9' { return 1; }
                            value = value * 10 + (name[digit] - b'0') as USize;
                            digit += 1;
                        }
                        if ty == 3 && value > 255 { return 1; }
                        fallback = false;
                    }
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                        if name != b"_" {
                            if bindings == 64 { return 1; }
                            let mut slot = arm_base;
                            while slot < bindings {
                                if names[slot] == name { return 1; }
                                slot += 1;
                            }
                            names[bindings] = name;
                            types[bindings] = ty;
                            mutable[bindings] = false;
                            bindings += 1;
                            pieces[used] = b"v_";
                            used += 1;
                        }
                    }
                    _ => return 1,
                }
                pieces[used] = name;
                pieces[used + 1] = b",";
                used += 2;
                at += 1;
                if width != 0 {
                    if body[at] != b"," { return 1; }
                    at += 1;
                }
            }
            if body[at] != b")" || body[at + 1] != b"=>" { return 1; }
            #track_tuple_coverage
            pieces[used] = b")=>";
            used += 1;
            at += 2;
        }
    } } else { quote!() };
    let allow_tuple_scrutinee = if vector { quote!(&& value_types[0] <= 32) } else { quote!() };
    let tuple_operands = if vector { quote! {
        let mut tuple_shapes = [1 as USize; 256];
        let mut tuple_places = [0 as USize; 256];
        let mut tuple_elements = [0 as USize; 256];
    } } else { quote!() };
    let tuple_reductions = if vector { quote! {
        if ops > 0 && operators[ops - 1] == b"(" {
            let top = ops - 1;
            if token == b"," {
                let ty = value_types[values - 1];
                if ty == 0 || ty > 24 || tuple_elements[top] == 5 { return 1; }
                if tuple_elements[top] == 0 {
                    let first = operands[values - 1];
                    tuple_places[top] = first;
                    let mut i = used;
                    while i > first {
                        i -= 1;
                        pieces[i + 1] = pieces[i];
                    }
                    pieces[first] = b"(";
                    used += 1;
                }
                tuple_shapes[top] = tuple_shapes[top] * 32 + ty;
                tuple_elements[top] += 1;
                pieces[used] = b",";
                used += 1;
                at += 1;
                if body[at] != b")" {
                    values -= 1;
                    expect_value = true;
                    continue;
                }
                if tuple_elements[top] < 2 { return 1; }
                pieces[used] = b")";
                used += 1;
                ops -= 1;
                at += 1;
                value_types[values - 1] = tuple_shapes[top];
                operands[values - 1] = tuple_places[top];
                continue;
            }
            if token == b")" && tuple_elements[top] != 0 {
                let ty = value_types[values - 1];
                if ty == 0 || ty > 24 { return 1; }
                pieces[used] = b")";
                used += 1;
                ops -= 1;
                at += 1;
                value_types[values - 1] = tuple_shapes[top] * 32 + ty;
                operands[values - 1] = tuple_places[top];
                continue;
            }
        }
    } } else { quote!() };
    let tuple_reset = if vector { quote! {
        tuple_shapes[ops] = 1;
        tuple_elements[ops] = 0;
    } } else { quote!() };
    let guard_pattern_tail = if vector { quote! {
        else if pattern == b"if" && !fallback {
            pieces[used] = b" if ";
            used += 1;
            at += 1;
            arm_guard = true;
            break;
        }
    } } else { quote!() };
    let arm_choice = if vector { quote! {
        if statement == b"if" && arm_block && depth == arm_depth {
            let mut cursor = at + 1;
            while cursor < counts[1] && body[cursor] != b"{" { cursor += 1; }
            let mut has_else = false;
            while cursor < counts[1] && body[cursor] == b"{" {
                cursor += 1;
                let mut braces: USize = 1;
                while cursor < counts[1] && braces != 0 {
                    if body[cursor] == b"{" { braces += 1; }
                    if body[cursor] == b"}" { braces -= 1; }
                    cursor += 1;
                }
                if body[cursor] != b"else" { break; }
                has_else = true;
                cursor += 1;
                if body[cursor] == b"if" {
                    while cursor < counts[1] && body[cursor] != b"{" { cursor += 1; }
                }
            }
            if has_else && body[cursor] == b"}" {
                choice_arm = true;
                choice = 1;
                choice_type = match_result;
                need = 5;
                at += 1;
                pieces[used] = b"if ";
                used += 1;
            }
        }
    } } else { quote!() };
    let normal_condition = if vector { quote!(if !choice_arm) } else { quote!() };
    let condition_end = if vector { quote!(if choice_arm { condition = false; }) } else { quote!() };
    let guard_after_expression = if vector { quote! {
        if arm_guard {
            if body[at] != b"=>" { return 1; }
            pieces[used] = b"=>";
            used += 1;
            at += 1;
            arm_guard = false;
            pending_arm = true;
            continue;
        }
    } } else { quote!() };
    let arm_state = if vector { quote! {
        let mut arm_block = false;
        let mut arm_guard = false;
        let mut pending_arm = false;
        let mut choice_arm = false;
        let mut arm_depth: USize = 0;
        let mut arm_fallback = false;
    } } else { quote!() };
    let arm_tail_decl = if vector { quote!(let mut arm_tail = false;) } else { quote!() };
    let parsing_pattern = if vector { quote!(in_match && !arm_block) } else { quote!(in_match) };
    let open_arm = if vector { quote! {
        if body[at] == b"{" {
            if depth == 32 { return 1; }
            scopes[depth] = arm_base;
            branches[depth] = false;
            loops[depth] = false;
            terminal[depth] = false;
            depth += 1;
            arm_depth = depth;
            arm_block = true;
            arm_fallback = fallback;
            pieces[used] = b"{";
            used += 1;
            at += 1;
            continue;
        }
    } } else { quote!() };
    let tail_value = if vector { quote! {
        if arm_block && depth == arm_depth && statement != b"return" {
            need = match_result;
            fallback = arm_fallback;
            arm_tail = true;
        } else
    } } else { quote!() };
    let reduce_match = if vector { quote!(in_match && !arm_block || arm_tail) } else { quote!(in_match) };
    let close_arm = if vector { quote! {
        if arm_tail {
            if body[at] != b"}" { return 1; }
            pieces[used] = b"}";
            used += 1;
            at += 1;
            depth -= 1;
            arm_block = false;
        }
    } } else { quote!() };
    let comma_after_arm = if vector { quote!(&& !arm_tail) } else { quote!() };
    let nested_matches = if vector { quote! {
        let mut match_depth: USize = 0;
        let mut saved_match_names = [empty; 8];
        let mut saved_matches = [[0 as USize; 5]; 8];
        let mut saved_match_flags = [[false; 5]; 8];
    } } else { quote!() };
    let reject_nested_match = if vector { quote! {
        if arm_block {
            if match_depth == 8 || tuple_count != 0 || arm_guard || pending_arm || choice_arm { return 1; }
            saved_match_names[match_depth] = match_parent;
            saved_matches[match_depth] = [match_scrutinee, match_result, arm_base, arm_depth, match_hint];
            saved_match_flags[match_depth] = [match_mutable, match_returns, some_arm, none_arm, arm_fallback];
            match_depth += 1;
            arm_block = false;
            in_match = false;
            match_hint = 0;
        }
    } } else { quote!() };
    let restore_outer_match = if vector { quote! {
        if match_depth != 0 {
            match_depth -= 1;
            match_parent = saved_match_names[match_depth];
            match_scrutinee = saved_matches[match_depth][0];
            match_result = saved_matches[match_depth][1];
            arm_base = saved_matches[match_depth][2];
            arm_depth = saved_matches[match_depth][3];
            match_hint = saved_matches[match_depth][4];
            match_mutable = saved_match_flags[match_depth][0];
            match_returns = saved_match_flags[match_depth][1];
            some_arm = saved_match_flags[match_depth][2];
            none_arm = saved_match_flags[match_depth][3];
            arm_fallback = saved_match_flags[match_depth][4];
            arm_block = true;
            in_match = true;
        }
    } } else { quote!() };
    let local_capacity = syn::Index::from(if vector { 64usize } else { 32 });
    let find_statement = if vector { quote! {
        let mut last = bindings;
        while slot < bindings {
            if names[slot] == statement { last = slot; }
            slot += 1;
        }
        slot = last;
    } } else { quote!(while slot < bindings && names[slot] != statement { slot += 1; }) };
    let reject_shadow = if vector { quote!() } else { quote! {
        let mut prior: USize = 0;
        while prior < bindings {
            if names[prior] == local { return 1; }
            prior += 1;
        }
    } };
    let choice_assignment = if vector { quote!(let mut assigned_choice = false;) } else { quote!() };
    let choice_assignment_start = if vector { quote! {
        if body[at] == b"if" {
            if compound_assignment { return 1; }
            choice = 1;
            assigned_choice = true;
            choice_type = need;
            need = 5;
            pieces[used] = b"if ";
            used += 1;
            at += 1;
        }
    } } else { quote!() };
    let choice_binding = if vector { quote! {
        if tuple_count != 0 {
            #bind_tuple_choice
        } else if !assigned_choice {
            names[bindings] = choice_local;
            types[bindings] = choice_type;
            mutable[bindings] = choice_mutable;
            bindings += 1;
        }
        assigned_choice = false;
    } } else { quote! {
        names[bindings] = choice_local;
        types[bindings] = choice_type;
        mutable[bindings] = choice_mutable;
        bindings += 1;
    } };
    let compound_setup = if vector { quote!(let mut compound_assignment = false;) } else { quote!() };
    let compound_mark = if vector { quote!(compound_assignment = true;) } else { quote!() };
    let ticket_size = syn::Index::from(if vector { 242usize } else { 146 });
    let ticket_max_result = syn::Index::from(if vector { 12usize } else { 11 });
    let additional_compound = if vector { quote!(&& need != 3 && need != 6 && need != 16 && need != 22) } else { quote!() };
    let for_statement = if vector { quote! {
        else if statement == b"for" {
            if depth == 32 || bindings == 64 || body[at + 1] != b"&" || body[at + 3] != b"in" { return 1; }
            let borrow = body[at + 4] == b"&";
            let source_at = at + if borrow { 5 } else { 4 };
            if body[source_at + 1] != b"{" { return 1; }
            let item = body[at + 2];
            if item == empty || item == b"_" { return 1; }
            match item[0] {
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                _ => return 1,
            }
            let mut slot: USize = 0;
            while slot < bindings && names[slot] != body[source_at] { slot += 1; }
            if slot == bindings || types[slot] != 4 && types[slot] != 8 && types[slot] != 19
                && types[slot] != 20 && types[slot] != 24 { return 1; }
            if borrow && types[slot] != 19 && types[slot] != 20 { return 1; }
            scopes[depth] = bindings;
            branches[depth] = false;
            loops[depth] = true;
            terminal[depth] = false;
            depth += 1;
            names[bindings] = item;
            types[bindings] = if types[slot] == 20 || types[slot] == 24 { 4 } else { 3 };
            mutable[bindings] = false;
            bindings += 1;
            pieces[used] = b"for &v_";
            pieces[used + 1] = item;
            pieces[used + 2] = if types[slot] == 4 || types[slot] == 24 { &b" in v_"[..] } else { &b" in &v_"[..] };
            pieces[used + 3] = names[slot];
            pieces[used + 4] = if types[slot] == 8 { &b"[..]{"[..] } else { &b"{"[..] };
            used += 5;
            at = source_at + 2;
            continue;
        }
    } } else { quote!() };
    let vector_statement = if vector { quote!(let mut vector_append = false;) } else { quote!() };
    let lookup = quote! {
        let name = body[at + 3];
        let mut ticket: USize = 0;
        while ticket < authority_length {
            let module_length = authority[ticket + 146] as USize;
            let name_length = authority[ticket + 147] as USize;
            if module_length == 0 || name_length == 0 || module_length + name_length > 94 {
                ticket += #ticket_size;
                continue;
            }
            let start = ticket + 148;
            let split = start + module_length;
            if token == &authority[start..split] && name == &authority[split..split + name_length] {
                break;
            }
            ticket += #ticket_size;
        }
    };
    let append_statement = if !vector {
        quote!()
    } else if let Some(slot) = archived {
        // v4-v6 archived this exact statement spelling in the named launcher.
        quote! {
            else if statement == #slot && body[at + 1] == b":" && body[at + 2] == b":"
                && body[at + 3] == b"extend_from_slice" {
                need = 7;
                vector_append = true;
            }
        }
    } else {
        // A statement may also be a tail call. Only the authenticated
        // append ABI can enter this unit-valued statement branch.
        let tag = VectorCall::AppendSlice.ticket();
        quote! {
            else if statement != b"slice" && statement != b"allocation"
                && body[at + 1] == b":" && body[at + 2] == b":" && body[at + 4] == b"("
                && {
                    let token = statement;
                    #lookup
                    ticket < authority_length && authority[ticket + 128] == #tag
                } {
                need = 7;
                vector_append = true;
            }
        }
    };
    let finish_append = if vector { quote! {
            if vector_append {
                if body[at] != b";" { return 1; }
                pieces[used] = b";";
                used += 1;
                at += 1;
                continue;
            }
    } } else { quote!() };
    let allocation_query = if owner { quote! {
        if token == b"allocation" && body[at + 1] == b":" && body[at + 2] == b":"
            && (body[at + 3] == b"capacity" || body[at + 3] == b"len") && body[at + 4] == b"(" {
            if ops == 256 { return 1; }
            operators[ops] = b"allocation_query";
            ranks[ops] = 0;
            range_bases[ops] = used;
            ops += 1;
            pieces[used] = if body[at + 3] == b"capacity" { &b"crate::llmlang_allocation_capacity("[..] }
                else { &b"crate::llmlang_allocation_len("[..] };
            used += 1;
            at += 5;
            continue;
        }
    } } else { quote!() };
    let copy = VectorCall::CopySlice;
    let append = VectorCall::AppendSlice;
    let (copy_tag, append_tag) = (copy.ticket(), append.ticket());
    let (copy_result, append_result) = (copy.result(), append.result());
    let (copy_open, append_open) = (copy.rust_open(), append.rust_open());
    let vector_provider = quote!(abi == #copy_tag || abi == #append_tag);
    let qualified_call = if vector { quote! {
        #allocation_query
        if token == b"slice" && body[at + 1] == b":" && body[at + 2] == b":" && body[at + 3] == b"len"
            && body[at + 4] == b"(" {
            if ops == 256 { return 1; }
            operators[ops] = b"length";
            ranks[ops] = 0;
            range_bases[ops] = used;
            ops += 1;
            pieces[used] = b"(";
            used += 1;
            at += 5;
            continue;
        }
        if token != b"slice" && token != b"allocation"
            && body[at + 1] == b":" && body[at + 2] == b":" && body[at + 4] == b"(" {
            if ops == 256 || values == 256 { return 1; }
            #lookup
            if ticket == authority_length || authority[ticket + 129] == 0 || authority[ticket + 129] > 16
                || authority[ticket + 128] == 0 || authority[ticket + 128] > 14 { return 1; }
            let abi = authority[ticket + 128];
            operators[ops] = b"call";
            ranks[ops] = 0;
            call_tickets[ops] = ticket;
            call_starts[ops] = used;
            call_bases[ops] = values;
            call_counts[ops] = 0;
            call_handled[ops] = explicit_match && at == expression_start;
            ops += 1;
            if #vector_provider {
                pieces[used] = if abi == #copy_tag { &#copy_open[..] }
                    else { &#append_open[..] };
                used += 1;
            } else {
                pieces[used] = b"llmlang_source_";
                pieces[used + 1] = &authority[ticket..ticket + 64];
                pieces[used + 2] = b"(";
                used += 3;
            }
            at += 5;
            continue;
        }
    } } else { quote!() };
    let call_finish = if vector { quote! {
        let abi = authority[ticket + 128];
        pieces[used] = if #vector_provider {
            &b").map_err(|_| LlmlangError::AllocationDenied)?"[..]
        } else if call_handled[top] { &b")"[..] } else { &b")?"[..] };
    } } else { quote! {
        pieces[used] = if call_handled[top] { &b")"[..] } else { &b")?"[..] };
    } };
    let call_result = if vector { quote! {
        value_types[base] = if abi == #copy_tag { #copy_result } else if abi == #append_tag { #append_result } else { abi as USize };
    } } else { quote! { value_types[base] = authority[ticket + 128] as USize; } };
    let choice_expectation = if vector { quote! {
        need = if choice == 1 { 5 } else { choice_type };
        if choice != 1 && statement == b"return" {
            need = result;
            choice_returns = true;
            at += 1;
            pieces[used] = b"return Ok(";
            used += 1;
        }
    } } else { quote! { need = choice_type; } };
    let choice_flag = if vector { quote!(let mut choice_returns = false;) } else { quote!() };
    let choice_next = if vector { quote! {
        if choice_returns {
            if body[at] == b";" { at += 1; }
            pieces[used] = b");";
            used += 1;
        } else {
            choice_type = value_types[0];
        }
        if body[at] != b"}" || body[at + 1] != b"else" { return 1; }
        if body[at + 2] == b"if" {
            pieces[used] = b"}else if ";
            used += 1;
            at += 3;
            choice = 1;
        } else if body[at + 2] == b"{" {
            pieces[used] = b"}else{";
            used += 1;
            at += 3;
            choice = 3;
        } else { return 1; }
    } } else { quote! {
        if body[at] != b"}" || body[at + 1] != b"else" || body[at + 2] != b"{" { return 1; }
        choice_type = value_types[0];
        pieces[used] = b"}else{";
        used += 1;
        at += 3;
        choice = 3;
    } };
    let choice_terminal = if vector { quote! {
        if choice_returns {
            if body[at] == b";" { at += 1; }
            if choice_type == 0 { return 1; }
            pieces[used] = b");";
            used += 1;
        } else if choice_type == 0 {
            choice_type = value_types[0];
        }
    } } else { quote!() };
    let borrow_owner = if owner { quote! {
        if token == b"&" && body[at + 1] != b"[" && body[at + 2] != b"[" && !(body[at + 1] == b"mut" && body[at + 3] == b"[") {
            if values == 256 { return 1; }
            let exclusive = body[at + 1] == b"mut";
            let name = body[at + if exclusive { 2 } else { 1 }];
            let mut slot: USize = 0;
            while slot < bindings && names[slot] != name { slot += 1; }
            if slot == bindings { return 1; }
            operands[values] = used;
            let ty = types[slot];
            if ty == 9 {
                pieces[used] = if exclusive { &b"&mut v_"[..] } else { &b"&v_"[..] };
                pieces[used + 1] = name;
                used += 2;
                value_types[values] = if exclusive { 25 } else { 26 };
            } else if !exclusive && (ty == 4 || ty == 19 || ty == 20) {
                pieces[used] = b"&v_";
                pieces[used + 1] = name;
                pieces[used + 2] = b"[..]";
                used += 3;
                value_types[values] = if ty == 20 { 24 } else { 4 };
            } else { return 1; }
            values += 1;
            at += if exclusive { 3 } else { 2 };
            expect_value = false;
            continue;
        }
    } } else { quote!() };
    let byte_vec_view = if owner { quote!(else if ty == 12 { &b".as_slice()"[..] }) } else { quote!() };
    let borrow_open = if vector { quote! {
        #borrow_owner
        if token == b"&" && (body[at + 2] == b"[" || body[at + 1] == b"mut" && body[at + 3] == b"[") {
            if values == 256 || ops == 256 { return 1; }
            let exclusive = body[at + 1] == b"mut";
            let name = body[at + if exclusive { 2 } else { 1 }];
            let mut slot: USize = 0;
            while slot < bindings && names[slot] != name { slot += 1; }
            if slot == bindings { return 1; }
            let ty = types[slot];
            if exclusive && ty != 8 && (ty != 19 || !mutable[slot])
                || !exclusive && ty != 4 && ty != 8 && ty != 12 && ty != 19 && ty != 20 { return 1; }
            let borrow_type = if exclusive { 8 } else if ty == 20 { 24 } else { 4 };
            let begin = at + if exclusive { 4 } else { 3 };
            let open_start = body[begin] == b"..";
            let open_end = open_start && body[begin + 1] == b"]";
            range_bases[ops] = used;
            range_types[ops] = borrow_type;
            ranks[ops] = 0;
            pieces[used] = b"v_";
            pieces[used + 1] = name;
            if open_end {
                operands[values] = used;
                value_types[values] = borrow_type;
                values += 1;
                pieces[used + 2] = if exclusive { &b".as_mut()"[..] } #byte_vec_view else { &b".as_ref()"[..] };
                used += 3;
                at = begin + 2;
                expect_value = false;
            } else {
                operators[ops] = if open_start { &b"range_end"[..] } else { &b"range_start"[..] };
                ops += 1;
                pieces[used + 2] = if exclusive { &b".get_mut("[..] } else { &b".get("[..] };
                pieces[used + 3] = if open_start { &b"..usize::try_from("[..] } else { &b"usize::try_from("[..] };
                used += 4;
                at = begin + if open_start { 1 } else { 0 };
            }
            continue;
        }
    } } else { quote!() };
    let range_tails = if vector { quote! {
        if ops > 0 && operators[ops - 1] == b"range_start" && token == b".." && body[at + 1] == b"]" {
            if value_types[values - 1] != 2 { return 1; }
            ops -= 1;
            operands[values - 1] = range_bases[ops];
            pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?..).ok_or(LlmlangError::InvalidInput)?";
            used += 1;
            value_types[values - 1] = range_types[ops];
            at += 2;
            continue;
        }
    } } else { quote!() };
    let close_allocation_query = if owner { quote! {
        if ops > 0 && operators[ops - 1] == b"allocation_query" {
            if values == 0 { return 1; }
            let ty = value_types[values - 1];
            if token != b")" || ty != 25 && ty != 26 { return 1; }
            ops -= 1;
            operands[values - 1] = range_bases[ops];
            value_types[values - 1] = 2;
            pieces[used] = b") as u64";
            used += 1;
            at += 1;
            continue;
        }
    } } else { quote!() };
    let close_length = if vector { quote! {
        #close_allocation_query
        if ops > 0 && operators[ops - 1] == b"length" {
            let ty = value_types[values - 1];
            if token != b")" || (ty != 4 && ty != 8 && ty != 12 && ty != 24 && (ty < 17 || ty > 21)) { return 1; }
            ops -= 1;
            operands[values - 1] = range_bases[ops];
            value_types[values - 1] = 2;
            pieces[used] = b").len() as u64";
            used += 1;
            at += 1;
            continue;
        }
    } } else { quote!() };
    let literal_close = if vector { quote!( || token == b"]") } else { quote!() };
    let literal_suffix = if vector { quote! {
        let full = body[at + 1] == b"[" && body[at + 2] == b".." && body[at + 3] == b"]";
        pieces[used] = if full { &b"][..]"[..] } else { &b"]"[..] };
        at += if full { 4 } else { 1 };
    } } else { quote! { pieces[used] = b"][..]"; } };
    let legacy_literal_advance = if vector { quote!() } else { quote!(at += 4;) };
    let bind_matched_tuple = if vector { quote! {
        else if tuple_count != 0 {
            if body[at] != b";" { return 1; }
            #bind_tuple_match
            pieces[used] = b";";
            used += 1;
            at += 1;
        }
    } } else { quote!() };
    let supported_pattern_type = if vector { quote!(&& value_types[0] != 4) } else { quote!() };
    let string_pattern = if vector { quote! {
        if match_scrutinee == 4 {
            if length < 3 || pattern[0] != b'b' || pattern[1] != b'"' || range { return 1; }
        } else
    } } else { quote!() };
    let mutable_range_flags = if vector { quote!(let mut range_types = [4 as USize; 256];) } else { quote!() };
    let range_result = if vector { quote!(range_types[ops]) } else { quote!(4) };
    let single_binding = quote! {
            if bindings == #local_capacity { return 1; }
            let annotated_owner = body[at + 1] == b":";
            let option = annotated_owner && body[at + 2] == b"Option";
            if option {
                if body[at + 3] != b"<"
                    || body[at + 4] != b"Allocation" || body[at + 5] != b"<"
                    || body[at + 6] != b"U8" { return 1; }
                need = 10;
            } else if annotated_owner {
                let mut ty: USize = 0;
                while ty < 6 && type_names[ty] != body[at + 2] { ty += 1; }
                if ty == 6 || body[at + 3] != b"=" { return 1; }
                need = ty + 1;
            } else if body[at + 1] != b"=" { return 1; }
            local = body[at];
            if local == empty || local == b"_" { return 1; }
            match local[0] {
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                _ => return 1,
            }
            #reject_shadow
            pieces[used] = if mutable_local { &b"let mut v_"[..] } else { &b"let v_"[..] };
            pieces[used + 1] = local;
            pieces[used + 2] = b"=";
            used += 3;
            at += 2;
            if option {
                at += 5;
                if body[at] == b">>" { at += 1; }
                else if body[at] == b">" && body[at + 1] == b">" { at += 2; }
                else { return 1; }
                if body[at] != b"=" { return 1; }
                at += 1;
            } else if annotated_owner { at += 2; }
            if body[at] == b"if" {
                choice = 1;
                choice_local = local;
                choice_mutable = mutable_local;
                choice_type = need;
                need = 5;
                at += 1;
                pieces[used] = b"if ";
                used += 1;
            } else if body[at] == b"match" {
                #reject_nested_match
                explicit_match = body[at + 1] == b"call";
                pattern_match = !explicit_match;
                #note_match_hint
                at += 1;
                pieces[used] = b"match ";
                used += 1;
            }

    };
    let single_binding = if vector { quote!(if tuple_count == 0 { #single_binding }) } else { single_binding };
    let owner_match_state = if owner { quote! {
        let mut choice_match = false;
        let mut tuple_true_any = false;
        let mut tuple_false_any = false;
    } } else { quote!() };
    let block_setup = quote! {
        let mut depth: USize = 0;
        let mut scopes = [0 as USize; 32];
        let mut branches = [false; 32];
        let mut loops = [false; 32];
        let mut mutable = [false; #local_capacity];
        #choice_assignment
        #tuple_storage
        let mut returned = false;
        let mut recovered = empty;
        let mut terminal = [false; 32];
        let mut root_tail = false;
        let mut match_parent = empty;
        let mut match_mutable = false;
        let mut in_match = false;
        let mut match_scrutinee: USize = 0;
        let mut match_result: USize = 0;
        #match_hint
        let mut match_returns = false;
        let mut some_arm = false;
        let mut none_arm = false;
        let mut arm_base: USize = 0;
        #arm_state
        #nested_matches
        let mut store: USize = 0;
        let mut choice: USize = 0;
        #owner_match_state
        let mut choice_local = empty;
        let mut choice_mutable = false;
        let mut choice_type: USize = 0;
    };
    let ordinary_return = quote! {
            if statement == b"return" { at += 1; }
            else if depth != 0 {
                if depth != 1 || loops[0] { return 1; }
                root_tail = true;
            }
            need = result;
            pieces[used] = b"return Ok(";
            used += 1;

    };
    let ordinary_return = if vector { quote!(#tail_value { #ordinary_return }) } else { ordinary_return };
    let allocation_result_pattern = if owner { quote!(|| match_scrutinee == 11) } else { quote!() };
    let option_only = if owner { quote!(option &&) } else { quote!() };
    let first_variant = if owner { quote!(let option = match_scrutinee == 10;) } else { quote!() };
    let success_variant = if owner { quote!((option && statement == b"Some" || !option && statement == b"Ok")) }
        else { quote!(statement == b"Some") };
    let success_pattern = if owner { quote!(if option { &b"Some(v_"[..] } else { &b"Ok(v_"[..] }) }
        else { quote!(b"Some(v_") };
    let error_variant = if owner { quote! {
        else if !option && statement == b"Err" && !none_arm && bindings < #local_capacity
                    && body[at + 1] == b"(" && body[at + 3] == b")" && body[at + 4] == b"=>" {
                    let name = body[at + 2];
                    if name == empty { return 1; }
                    match name[0] {
                        b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                        _ => return 1,
                    }
                    names[bindings] = name;
                    types[bindings] = 3;
                    mutable[bindings] = false;
                    bindings += 1;
                    pieces[used] = b"Err(v_";
                    pieces[used + 1] = name;
                    pieces[used + 2] = b")=>";
                    used += 3;
                    at += 5;
                    none_arm = true;
                } } } else { quote!() };
    let arm_pattern = quote! {
            fallback = statement == b"_";
            arm_base = bindings;
            if match_scrutinee == 10 #allocation_result_pattern {
                #first_variant
                if #success_variant && !some_arm && bindings < #local_capacity && body[at + 1] == b"("
                    && body[at + 3] == b")" && body[at + 4] == b"=>" {
                    let name = body[at + 2];
                    if name == empty || name == b"_" { return 1; }
                    match name[0] {
                        b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                        _ => return 1,
                    }
                    let mut slot: USize = 0;
                    while slot < bindings {
                        if names[slot] == name { return 1; }
                        slot += 1;
                    }
                    names[bindings] = name;
                    types[bindings] = 9;
                    mutable[bindings] = false;
                    bindings += 1;
                    at += 5;
                    some_arm = true;
                    pieces[used] = #success_pattern;
                    pieces[used + 1] = name;
                    pieces[used + 2] = b")=>";
                    used += 3;
                } else if #option_only statement == b"None" && !none_arm && body[at + 1] == b"=>" {
                    none_arm = true;
                    at += 2;
                    pieces[used] = b"None=>";
                    used += 1;
                } #error_variant else { return 1; }
                fallback = some_arm && none_arm;
            }
            #tuple_pattern
            else {
            let mut want_value = true;
            let mut range = false;
            loop {
                if used > #fragment_limit - 16 { return 1; }
                let pattern = body[at];
                if want_value {
                    if fallback {
                        if pattern != b"_" || body[at + 1] != b"=>" { return 1; }
                    } else if pattern == b"true" || pattern == b"false" {
                        if match_scrutinee != 5 || range { return 1; }
                    } else {
                        let length = slice::len(pattern);
                        #string_pattern
                        if length >= 4 && pattern[0] == b'b' && pattern[1] == b'\'' {
                            if match_scrutinee != 3 { return 1; }
                        } else {
                            if match_scrutinee != 3 || length == 0 || length > 3 { return 1; }
                            let mut n: USize = 0;
                            let mut digit: USize = 0;
                            while digit < length {
                                if pattern[digit] < b'0' || pattern[digit] > b'9' { return 1; }
                                n = n * 10 + (pattern[digit] - b'0') as USize;
                                digit += 1;
                            }
                            if n > 255 { return 1; }
                        }
                    }
                    want_value = false;
                } else if pattern == b"=>" {
                    pieces[used] = b"=>";
                    used += 1;
                    at += 1;
                    break;
                }
                #guard_pattern_tail
                else if pattern == b"..=" && !range {
                    range = true;
                    want_value = true;
                } else if pattern == b"|" {
                    range = false;
                    want_value = true;
                } else { return 1; }
                pieces[used] = pattern;
                used += 1;
                at += 1;
            }
            }

    };
    let arm_pattern = if vector { quote! {
        if pending_arm { pending_arm = false; } else { #arm_pattern }
    } } else { arm_pattern };
    let arm_value = quote! {
            #open_arm
            discard_arm = body[at] == b"return";
            if discard_arm {
                at += 1;
                need = result;
                pieces[used] = b"return Ok(";
                used += 1;
            } else { need = match_result; }

    };
    let arm_value = if vector { quote! {
        if arm_guard { need = 5; } else { #arm_value }
    } } else { arm_value };
    let begin_condition = quote! {
            if depth == 32 { return 1; }
            branches[depth] = statement == b"if";
            loops[depth] = statement == b"while";
            terminal[depth] = false;
            scopes[depth] = bindings;
            condition = true;
            at += 1;
            need = 5;
            pieces[used] = if statement == b"if" { &b"if "[..] } else { &b"while "[..] };
            used += 1;

    };
    let begin_condition = if vector { quote! {
        #arm_choice
        #normal_condition { #begin_condition }
        #condition_end
    } } else { begin_condition };
    let finish_choice_match = if owner { quote! {
                if choice_match {
                    if body[at] != b"}" || body[at + 1] != b";" { return 1; }
                    names[bindings] = choice_local;
                    types[bindings] = match_result;
                    mutable[bindings] = choice_mutable;
                    bindings += 1;
                    pieces[used] = b"};";
                    used += 1;
                    at += 2;
                    choice_match = false;
                    choice = 0;
                }
    } } else { quote!() };
    let finish_match = quote! {
            if body[at] == b"," {
                pieces[used] = b",";
                used += 1;
                at += 1;
            } else if !fallback #comma_after_arm { return 1; }
            if fallback {
                if body[at] != b"}" || match_result == 0 { return 1; }
                pieces[used] = if match_returns { &b"});"[..] } else { &b"}"[..] };
                used += 1;
                at += 1;
                if match_returns {
                    if body[at] != b"}" { return 1; }
                    returned = true;
                }
                if match_parent != empty {
                    if body[at] != b";" || match_result == 7 { return 1; }
                    names[bindings] = match_parent;
                    types[bindings] = match_result;
                    mutable[bindings] = match_mutable;
                    bindings += 1;
                    pieces[used] = b";";
                    used += 1;
                    at += 1;
                }
                #bind_matched_tuple
                #finish_choice_match
                in_match = false;
                #restore_outer_match
            }

    };
    let finish_unit_arm = if owner { quote! {
        if arm_block && depth == arm_depth {
            if match_result != 7 && !terminal[depth - 1] { return 1; }
            depth -= 1;
            arm_block = false;
            bindings = arm_base;
            pieces[used] = b"}";
            used += 1;
            at += 1;
            let fallback = arm_fallback;
            let arm_tail = true;
            #finish_match
            continue;
        }
    } } else { quote!() };
    let choice_outside_match = if owner { quote!(&& !choice_match) } else { quote!() };
    let read_choice = if owner { quote! {
        if choice == 3 && statement == b"match" {
            choice_match = true;
            pattern_match = true;
            match_hint = choice_type;
            at += 1;
            pieces[used] = b"match ";
            used += 1;
        } else { #choice_expectation }
    } } else { choice_expectation };
    let compound_subtract = if owner { quote!(|| body[at + 1] == b"-=") } else { quote!() };
    let compound_method = if owner { quote!(if body[at + 1] == b"+=" { &b".checked_add("[..] } else { &b".checked_sub("[..] }) }
        else { quote!(b".checked_add(") };
    let compound_operator = if owner { quote!((body[at - 1] == b"+=" || body[at - 1] == b"-=")) }
        else { quote!(body[at - 1] == b"+=") };
    let statement_setup = quote! {
        let statement = body[at];
        if statement == b"}" {
            #finish_unit_arm
            if depth == 0 {
                if !returned || at + 1 != counts[1] { return 1; }
                pieces[used] = b"}";
                used += 1;
                break;
            }
            depth -= 1;
            if depth == 0 && root_tail {
                if !terminal[depth] { return 1; }
                if !branches[depth] {
                    if body[at + 1] != b"}" { return 1; }
                    returned = true;
                } else if body[at + 1] != b"else" { return 1; }
            }
            bindings = scopes[depth];
            pieces[used] = b"}";
            used += 1;
            at += 1;
            if branches[depth] && body[at] == b"else" {
                pieces[used] = b"else ";
                used += 1;
                at += 1;
                if body[at] == b"{" {
                    at += 1;
                    branches[depth] = false;
                    loops[depth] = false;
                    terminal[depth] = false;
                    depth += 1;
                    pieces[used] = b"{";
                    used += 1;
                } else if body[at] != b"if" { return 1; }
            }
            continue;
        }
        let mut local = empty;
        let mut mutable_local = false;
        #arm_tail_decl
        #vector_statement
        let mut need: USize = 0;
        let mut assignment = false;
        #compound_setup
        let mut indexed_place = false;
        let writing = store != 0;
        let choosing = choice != 0;
        #choice_flag
        let mut place_type: USize = 0;
        let mut explicit_match = false;
        let mut pattern_match = false;
        let mut condition = false;
        let mut discard_arm = false;
        let mut fallback = false;
        let mut indexed_assignment = false;
        if body[at + 1] == b"[" {
            let mut cursor = at + 2;
            let mut brackets: USize = 1;
            while cursor < counts[1] && brackets != 0 {
                if body[cursor] == b"[" { brackets += 1; }
                if body[cursor] == b"]" { brackets -= 1; }
                cursor += 1;
            }
            indexed_assignment = brackets == 0 && body[cursor] == b"=";
        }
        let match_recovery = recovered != empty;
        if writing {
            need = store;
        } else if choosing #choice_outside_match {
            #read_choice
        } else if #parsing_pattern {
            #arm_pattern
            #arm_value
        } else if match_recovery {
            need = result;
        } else if statement == b"if" || statement == b"while" {
            #begin_condition
        } else if statement == b"let" {
            at += 1;
            mutable_local = body[at] == b"mut";
            if mutable_local { at += 1; }
            #tuple_declare
            #single_binding
        } else if statement == b"match" {
            #reject_nested_match
            pattern_match = true;
            #note_match_hint
            at += 1;
            match_returns = depth == 0 && result == 11;
            pieces[used] = if match_returns { &b"return Ok(match "[..] } else { &b"match "[..] };
            used += 1;
        }
        #append_statement
        #for_statement
        else if indexed_assignment {
            let mut slot: USize = 0;
            #find_statement
            if slot == bindings { return 1; }
            place_type = if types[slot] == 8 { 3 } else if mutable[slot] && types[slot] >= 17 && types[slot] <= 21 {
                types[slot] - 16
            } else { return 1; };
            indexed_place = true;
            need = 2;
            at += 2;
            pieces[used] = b"let __place=v_";
            pieces[used + 1] = statement;
            pieces[used + 2] = b".get_mut(usize::try_from(";
            used += 3;
        } else if body[at + 1] == b"=" || body[at + 1] == b"+=" #compound_subtract {
            let mut slot: USize = 0;
            #find_statement
            if slot == bindings || !mutable[slot] { return 1; }
            assignment = true;
            need = types[slot];
            pieces[used] = b"v_";
            pieces[used + 1] = statement;
            pieces[used + 2] = b"=";
            used += 3;
            if body[at + 1] == b"+=" #compound_subtract {
                if need != 1 && need != 2 #additional_compound { return 1; }
                #compound_mark
                // Treat compound assignment as an ordered arithmetic expression.
                // Its initialized, scalar variable has no place-evaluation effect.
                pieces[used] = b"v_";
                pieces[used + 1] = statement;
                pieces[used + 2] = #compound_method;
                used += 3;
            }
            at += 2;
            #choice_assignment_start
        } else if statement == b"break" || statement == b"continue" {
            let mut outer = depth;
            while outer > 0 && !loops[outer - 1] { outer -= 1; }
            if outer == 0 || body[at + 1] != b";" { return 1; }
            pieces[used] = statement;
            pieces[used + 1] = b";";
            used += 2;
            at += 2;
            continue;
        } else {
            #ordinary_return
        }
        let compound = assignment && #compound_operator;
        let expression_start = at;
    };
    let operand_setup = quote! {
        let mut call_tickets = [0 as USize; 256];
        let mut call_starts = [0 as USize; 256];
        let mut call_bases = [0 as USize; 256];
        let mut call_counts = [0 as USize; 256];
        let mut call_handled = [false; 256];
        let mut range_bases = [0 as USize; 256];
        #mutable_range_flags
        let mut array_types = [0 as USize; 256];
        let mut array_sizes = [0 as USize; 256];
        #tuple_operands
    };
    let special_atom = quote! {
        if token == b"[" {
            if ops == 256 { return 1; }
            operators[ops] = b"array";
            ranks[ops] = 0;
            range_bases[ops] = used;
            array_types[ops] = 0;
            array_sizes[ops] = 0;
            ops += 1;
            pieces[used] = b"[";
            used += 1;
            at += 1;
            continue;
        }
        if token == b"&" && body[at + 2] == b"[" && body[at + 3] == b".." && body[at + 4] == b"]" {
            let literal = body[at + 1];
            if slice::len(literal) >= 3 && literal[0] == b'b' && literal[1] == b'"' {
                if values == 256 { return 1; }
                operands[values] = used;
                value_types[values] = 4;
                values += 1;
                pieces[used] = b"&";
                pieces[used + 1] = literal;
                pieces[used + 2] = b"[..]";
                used += 3;
                at += 5;
                expect_value = false;
                continue;
            }
        }
        if token == b"(" && body[at + 1] == b")" && in_match && !discard_arm {
            if values == 256 { return 1; }
            operands[values] = used;
            value_types[values] = 7;
            values += 1;
            pieces[used] = b"()";
            used += 1;
            at += 2;
            expect_value = false;
            continue;
        }
        #borrow_open
        if token == b"&" && body[at + 2] == b"[" {
            if values == 256 || ops == 256 { return 1; }
            let mut slot: USize = 0;
            while slot < bindings && names[slot] != body[at + 1] { slot += 1; }
            if slot == bindings || types[slot] != 4 { return 1; }
            range_bases[ops] = used;
            operators[ops] = b"range_start";
            ranks[ops] = 0;
            ops += 1;
            pieces[used] = b"v_";
            pieces[used + 1] = names[slot];
            pieces[used + 2] = b".get(usize::try_from(";
            used += 3;
            at += 3;
            continue;
        }
        if token == b"&" && body[at + 1] == b"[" {
            if ops == 256 { return 1; }
            operators[ops] = b"borrow_literal";
            ranks[ops] = 0;
            range_bases[ops] = used;
            ops += 1;
            pieces[used] = b"&[";
            used += 1;
            at += 2;
            continue;
        }
        if token == b"allocation" && body[at + 1] == b":" && body[at + 2] == b":"
            && (body[at + 3] == b"try_values" || body[at + 3] == b"into_values")
            && body[at + 4] == b"(" {
            if ops == 256 { return 1; }
            let reserve = body[at + 3] == b"try_values";
            operators[ops] = if reserve { &b"reserve"[..] } else { &b"into_values"[..] };
            ranks[ops] = 0;
            range_bases[ops] = used;
            ops += 1;
            pieces[used] = if reserve { &b"crate::llmlang_allocate_values::<u8>(usize::try_from("[..] }
                else { &b"crate::llmlang_allocation_into_values("[..] };
            used += 1;
            at += 5;
            continue;
        }
        if result == 11 && (token == b"Ok" || token == b"Err") && body[at + 1] == b"(" {
            if ops == 256 { return 1; }
            operators[ops] = token;
            ranks[ops] = 0;
            range_bases[ops] = used;
            ops += 1;
            pieces[used] = if token == b"Ok" { &b"Ok("[..] } else { &b"Err("[..] };
            used += 1;
            at += 2;
            continue;
        }
        #qualified_call
        if token == b"call" {
            if values == 256 || ops == 256 || body[at + 1] != b"(" || body[at + 3] != b"," { return 1; }
            let implementation = body[at + 2];
            let contract = body[at + 4];
            if slice::len(implementation) != 66 || slice::len(contract) != 66
                || implementation[0] != b'"' || implementation[65] != b'"'
                || contract[0] != b'"' || contract[65] != b'"' { return 1; }
            let mut ticket: USize = 0;
            while ticket < authority_length
                && (&implementation[1..65] != &authority[ticket..ticket + 64]
                    || &contract[1..65] != &authority[ticket + 64..ticket + 128]) {
                ticket += #ticket_size;
            }
            if ticket == authority_length || authority[ticket + 129] > 16
                || authority[ticket + 128] == 0 || authority[ticket + 128] > #ticket_max_result
                || authority[ticket + 128] == 7 { return 1; }
            let handled = explicit_match && at == expression_start;
            operands[values] = used;
            pieces[used] = b"llmlang_source_";
            pieces[used + 1] = &implementation[1..65];
            pieces[used + 2] = b"(";
            used += 3;
            at += 5;
            if authority[ticket + 129] == 0 {
                if body[at] != b")" || handled && (ops != 0 || body[at + 1] != b"{") { return 1; }
                pieces[used] = if handled { &b")"[..] } else { &b")?"[..] };
                used += 1;
                value_types[values] = authority[ticket + 128] as USize;
                values += 1;
                at += 1;
                expect_value = false;
            } else {
                if body[at] != b"," { return 1; }
                at += 1;
                operators[ops] = b"call";
                ranks[ops] = 0;
                call_tickets[ops] = ticket;
                call_starts[ops] = operands[values];
                call_bases[ops] = values;
                call_counts[ops] = 0;
                call_handled[ops] = handled;
                ops += 1;
            }
            continue;
        }
        let width = slice::len(token);
        if token == b"true" || token == b"false"
            || width >= 3 && token[0] == b'b' && (token[1] == b'"' || token[1] == b'\'') {
            if values == 256 { return 1; }
            operands[values] = used;
            value_types[values] = if token == b"true" || token == b"false" { 5 }
                else if token[1] == b'"' { 4 } else { 3 };
            values += 1;
            if value_types[values - 1] == 4 {
                pieces[used] = b"&";
                pieces[used + 1] = token;
                pieces[used + 2] = b"[..]";
                used += 3;
            } else {
                pieces[used] = token;
                used += 1;
            }
            at += 1;
            expect_value = false;
            continue;
        }
    };
    let separators = quote! {
        #tuple_reductions
        if ops > 0 && operators[ops - 1] == b"array" {
            let top = ops - 1;
            let ty = value_types[values - 1];
            if ty == 0 || ty > 5 || array_types[top] != 0 && array_types[top] != ty { return 1; }
            if token == b";" {
                if array_sizes[top] != 0 { return 1; }
                let width = body[at + 1];
                let digits = slice::len(width);
                if digits == 0 || digits > 4 || body[at + 2] != b"]" { return 1; }
                let mut size: USize = 0;
                let mut i: USize = 0;
                while i < digits {
                    let digit = width[i];
                    if digit < b'0' || digit > b'9' { return 1; }
                    size = 10 * size + (digit - b'0') as USize;
                    i += 1;
                }
                if size > 1024 { return 1; }
                pieces[used] = b";";
                pieces[used + 1] = width;
                used += 2;
                at += 2;
            } else if token == b"," && body[at + 1] != b"]" {
                if array_sizes[top] == 1023 { return 1; }
                array_sizes[top] += 1;
                array_types[top] = ty;
                values -= 1;
                pieces[used] = b",";
                used += 1;
                at += 1;
                expect_value = true;
                continue;
            } else if token == b"," { at += 1; }
            else if token != b"]" { return 1; }
            pieces[used] = b"]";
            used += 1;
            operands[values - 1] = range_bases[top];
            value_types[values - 1] = 16 + ty;
            ops -= 1;
            at += 1;
            continue;
        }
        if ops > 0 && (operators[ops - 1] == b"Ok" || operators[ops - 1] == b"Err" || operators[ops - 1] == b"reserve" || operators[ops - 1] == b"into_values") {
            ops -= 1;
            let reserve = operators[ops] == b"reserve";
            let transfer = operators[ops] == b"into_values";
            let expected = if reserve { 2 } else if operators[ops] == b"Ok" || transfer { 9 } else { 3 };
            if token != b")" || value_types[values - 1] != expected { return 1; }
            operands[values - 1] = range_bases[ops];
            value_types[values - 1] = if reserve { 10 } else if transfer { 12 } else { 11 };
            pieces[used] = if reserve { &b").map_err(|_| LlmlangError::InvalidInput)?)"[..] } else { &b")"[..] };
            used += 1;
            at += 1;
            continue;
        }
        if ops > 0 && operators[ops - 1] == b"borrow_literal" {
            if value_types[values - 1] != 3 { return 1; }
            if token == b"," {
                pieces[used] = b",";
                used += 1;
                values -= 1;
                expect_value = true;
                at += 1;
            } else if token == b"]" && body[at + 1] == b"[" && body[at + 2] == b".."
                && body[at + 3] == b"]" #literal_close {
                ops -= 1;
                #literal_suffix
                used += 1;
                operands[values - 1] = range_bases[ops];
                value_types[values - 1] = 4;
                #legacy_literal_advance
            } else { return 1; }
            continue;
        }
        #close_length
        #range_tails
        if ops > 0 && operators[ops - 1] == b"range_start" {
            if token != b".." || value_types[values - 1] != 2 { return 1; }
            operators[ops - 1] = b"range_end";
            values -= 1;
            pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?..usize::try_from(";
            used += 1;
            at += 1;
            expect_value = true;
            continue;
        }
        if ops > 0 && operators[ops - 1] == b"range_end" {
            if token != b"]" || value_types[values - 1] != 2 { return 1; }
            ops -= 1;
            operands[values - 1] = range_bases[ops];
            pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?).ok_or(LlmlangError::InvalidInput)?";
            used += 1;
            value_types[values - 1] = #range_result;
            at += 1;
            continue;
        }
        if ops > 0 && operators[ops - 1] == b"call" {
            let top = ops - 1;
            let base = call_bases[top];
            let ticket = call_tickets[top];
            let argument = call_counts[top];
            let arity = authority[ticket + 129] as USize;
            let expected = authority[ticket + 130 + argument] as USize;
            if values != base + 1 || value_types[base] != expected { return 1; }
            if token == b"," && argument + 1 < arity {
                call_counts[top] += 1;
                values = base;
                // Keep the call's first output fragment in the frame. The
                // next argument reuses this operand slot.
                operands[base] = call_starts[top];
                pieces[used] = b",";
                used += 1;
                expect_value = true;
            } else if #call_trailing_comma && argument + 1 == arity {
                #skip_trailing
                #call_finish
                used += 1;
                operands[base] = call_starts[top];
                #call_result
                ops -= 1;
                if call_handled[top] && (ops != 0 || body[at + 1] != b"{") { return 1; }
            } else { return 1; }
            at += 1;
            continue;
        }
    };
    let finish_arm_choice = if vector { quote! {
        if choice_arm {
            if body[at] != b"}" || body[at + 1] != b"}" || choice_type == 0 { return 1; }
            match_result = choice_type;
            pieces[used] = b"}}";
            used += 1;
            at += 2;
            choice = 0;
            choice_arm = false;
            arm_block = false;
            depth -= 1;
            bindings = arm_base;
            fallback = arm_fallback;
            arm_tail = true;
            #finish_match
            continue;
        }
    } } else { quote!() };
    let is_choice = if owner { quote!((choosing || choice == 1) && !pattern_match && (!in_match || arm_block)) } else { quote!(choosing || choice == 1) };
    let allow_result_match = if owner { quote!(&& value_types[0] != 11) } else { quote!() };
    let reset_tuple_coverage = if owner { quote!(tuple_true_any = false; tuple_false_any = false;) } else { quote!() };
    let statement_finish = quote! {
        if values != 1 || need != 0 && value_types[0] != need { return 1; }
        #finish_append
        #guard_after_expression
        if indexed_place {
            if body[at] != b"]" || body[at + 1] != b"=" { return 1; }
            pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?).ok_or(LlmlangError::InvalidInput)?;*__place=";
            used += 1;
            at += 2;
            store = place_type;
        } else if writing {
            if body[at] != b";" { return 1; }
            pieces[used] = b";";
            used += 1;
            at += 1;
            store = 0;
        } else if #is_choice {
            if choice == 1 {
                if body[at] != b"{" { return 1; }
                pieces[used] = b"{";
                used += 1;
                at += 1;
                choice = 2;
            } else if choice == 2 {
                #choice_next
            } else {
                #choice_terminal
                #finish_arm_choice
                if body[at] != b"}" || body[at + 1] != b";" { return 1; }
                #choice_binding
                pieces[used] = b"};";
                used += 1;
                at += 2;
                choice = 0;
            }
        } else if #reduce_match {
            bindings = arm_base;
            #close_arm
            if discard_arm {
                pieces[used] = b")";
                used += 1;
            } else if match_result == 0 {
                match_result = value_types[0];
            }
            #finish_match
        } else if pattern_match {
            if body[at] != b"{" || value_types[0] != 3 && value_types[0] != 5 && value_types[0] != 10 #allow_result_match #supported_pattern_type #allow_tuple_scrutinee { return 1; }
            match_parent = local;
            match_mutable = mutable_local;
            match_scrutinee = value_types[0];
            #establish_match_hint
            some_arm = false;
            none_arm = false;
            #reset_tuple_coverage
            in_match = true;
            at += 1;
            pieces[used] = b"{";
            used += 1;
        } else if condition {
            if body[at] != b"{" { return 1; }
            depth += 1;
            pieces[used] = b"{";
            used += 1;
            at += 1;
        } else if explicit_match {
            if body[at] != b"{" || body[at + 1] != b"Ok" || body[at + 2] != b"("
                || body[at + 4] != b")" || body[at + 5] != b"=>" || body[at + 6] != body[at + 3]
                || body[at + 7] != b"," || body[at + 8] != b"Err" || body[at + 9] != b"("
                || body[at + 10] != b"_" || body[at + 11] != b")" || body[at + 12] != b"=>"
                || body[at + 13] != b"return" { return 1; }
            let parameter = body[at + 3];
            if parameter == empty || parameter == b"_" { return 1; }
            match parameter[0] {
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                _ => return 1,
            }
            pieces[used] = b"{Ok(value)=>value,Err(_)=>return Ok(";
            used += 1;
            recovered = local;
            names[bindings] = local;
            types[bindings] = value_types[0];
            mutable[bindings] = mutable_local;
            at += 14;
        } else if match_recovery {
            if body[at] != b"," || body[at + 1] != b"}" || body[at + 2] != b";" { return 1; }
            pieces[used] = b"),};";
            used += 1;
            at += 3;
            recovered = empty;
            bindings += 1;
        }
        #finish_tuple
        else if local != empty || assignment {
            if body[at] != b";" { return 1; }
            if local != empty {
                names[bindings] = local;
                types[bindings] = value_types[0];
                mutable[bindings] = mutable_local;
                bindings += 1;
            }
            pieces[used] = if compound { &b").ok_or(LlmlangError::ArithmeticOverflow)?;"[..] } else { &b";"[..] };
            used += 1;
            at += 1;
        } else {
            if statement == b"return" {
                if body[at] != b";" { return 1; }
                at += 1;
            } else if body[at] != b"}" { return 1; }
            pieces[used] = b");";
            used += 1;
            if depth == 0 {
                if body[at] != b"}" { return 1; }
                returned = true;
            } else {
                terminal[depth - 1] = true;
            }
        }
    };
    (block_setup, statement_setup, operand_setup, special_atom, separators, statement_finish, tuple_reset)
}


fn legacy_literal() -> TokenStream {
    quote! {
                            let negative = token == b"-";
                            if negative { at += 1; }
                            let literal = body[at];
                            let width = slice::len(literal);
                            let signed = width > 4 && &literal[width - 4..] == b"_i32";
                            let digits = if signed { width - 4 } else { width };
                            if digits == 0 || digits > 10 || negative && !signed { return 1; }
                            let mut i: USize = 0;
                            let mut number: USize = 0;
                            while i < digits {
                                let byte = literal[i];
                                if byte < b'0' || byte > b'9' { return 1; }
                                number = number * 10 + (byte - b'0') as USize;
                                i += 1;
                            }
                            let bound = if negative { 2147483648 } else if signed { 2147483647 } else { 4294967295 };
                            if number > bound { return 1; }
                            pieces[used] = if negative { &b"-"[..] } else { empty };
                            pieces[used + 1] = literal;
                            pieces[used + 2] = if signed { empty } else { &b"u64"[..] };
                            used += 3;
                            ty = if signed { 1 } else { 2 };
                            at += 1;
    }
}

fn flow_literal(vector: bool) -> TokenStream {
    let extra_context = if vector { quote!(|| contextual == 16 || contextual == 22) } else { quote!() };
    let signed_wide_suffix = if vector { quote!(else if ty == 16 { &b"i64"[..] } else if ty == 22 { &b"u32"[..] }) } else { quote!() };
    let suffix_flags = if vector { quote! {
        let wide_signed = width > 4 && &literal[width - 4..] == b"_i64";
        let narrow_unsigned = width > 4 && &literal[width - 4..] == b"_u32";
    } } else { quote!() };
    let wide_check = if vector { quote!(|| wide_signed || narrow_unsigned) } else { quote!() };
    let wide_sign = if vector { quote!(&& !wide_signed) } else { quote!() };
    let explicit_types = if vector { quote!(else if wide_signed { 16 } else if narrow_unsigned { 22 }) } else { quote!() };
    let array_context = if vector { quote!(else if ops > 0 && operators[ops - 1] == b"borrow_literal" { 3 }) } else { quote!() };
    quote! {
        let negative = token == b"-";
        if negative { at += 1; }
        let literal = body[at];
        let width = slice::len(literal);
        let signed = width > 4 && &literal[width - 4..] == b"_i32";
        #suffix_flags
        let wide = width > 4 && &literal[width - 4..] == b"_u64";
        let byte = width > 3 && &literal[width - 3..] == b"_u8";
        let digits = if signed || wide #wide_check { width - 4 } else if byte { width - 3 } else { width };
        if digits == 0 || digits > 19 || negative && !signed #wide_sign { return 1; }
        let mut i: USize = 0;
        let mut number: USize = 0;
        let mut places: USize = 0;
        while i < digits {
            let ch = literal[i];
            i += 1;
            if ch == b'_' && places != 0 && i < digits { continue; }
            if ch < b'0' || ch > b'9' || places == 10 { return 1; }
            number = number * 10 + (ch - b'0') as USize;
            places += 1;
        }
        let contextual = if ops > 0 && ranks[ops - 1] == 0 && operators[ops - 1] == b"call" {
            (authority[call_tickets[ops - 1] + 130 + call_counts[ops - 1]]) as USize
        } else if values != 0 && ops != 0 && ranks[ops - 1] != 0 { value_types[values - 1] }
        else if ops > 0 && operators[ops - 1] == b"Err" { 3 }
        #array_context
        else if ops == 0 && (body[at + 1] == b"}" || body[at + 1] == b";" || body[at + 1] == b",") { need }
        else { 0 };
        ty = if signed { 1 } else if byte { 3 } else if wide { 6 }
            #explicit_types
            else if contextual == 3 || contextual == 6 || contextual == 1 #extra_context { contextual } else { 2 };
        let bound = if negative { 2147483648 } else if ty == 1 { 2147483647 }
            else if ty == 3 { 255 } else { 4294967295 };
        if number > bound { return 1; }
        pieces[used] = if negative { &b"-"[..] } else { empty };
        pieces[used + 1] = literal;
        pieces[used + 2] = if signed || byte || wide #wide_check { empty } else if ty == 1 { &b"i32"[..] }
            else if ty == 3 { &b"u8"[..] } #signed_wide_suffix else { &b"u64"[..] };
        used += 3;
        at += 1;
    }
}
