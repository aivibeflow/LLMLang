//! Private closed-literal experiment. No public open or cached proof substitution.
use super::*;
use llmlang_spg::canonical_ast::file_buffer::OPEN_PIN;

fn preparation(bytes: &[u8]) -> Result<Block> {
    let bad = || validation("expected exact scoped path and single final NUL");
    let view = std::ffi::CStr::from_bytes_with_nul(bytes).map_err(|_| bad())?;
    if view.to_bytes() != b"input" {
        return Err(bad());
    }
    let literal = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    let path = native::source_symbol(open::PATH);
    let error = native_constant::symbol(open::ERROR);
    // Retain the selected fallible conversion (including its allocation).
    // Its temporary, on either outcome, cannot leave the inner scope.
    Ok(parse_quote!({
        let reserved: [u8;6] = *#literal;
        let native_path = {
            let owned = match #path(path)? {
                Ok(value) => value,
                Err(_) => return Ok(Err(#error::InvalidInput)),
            };
            if owned.as_bytes_with_nul() != &reserved {
                return Ok(Err(#error::InvalidInput));
            }
            match core::ffi::CStr::from_bytes_with_nul(&reserved) {
                Ok(view) => view,
                Err(_) => return Ok(Err(#error::InvalidInput)),
            }
        };
    }))
}

fn check_prefix(item: &ItemFn) -> Result<()> {
    let path = native::source_symbol(open::PATH);
    let error = native_constant::symbol(open::ERROR);
    let expected: Block = parse_quote!({
        let reserved: [u8;6] = *b"input\0";
        let native_path = {
            let owned = match #path(path)? {
                Ok(value) => value,
                Err(_) => return Ok(Err(#error::InvalidInput)),
            };
            if owned.as_bytes_with_nul() != &reserved {return Ok(Err(#error::InvalidInput));}
            match core::ffi::CStr::from_bytes_with_nul(&reserved) {
                Ok(view) => view,
                Err(_) => return Ok(Err(#error::InvalidInput)),
            }
        };
    });
    if item
        .block
        .stmts
        .get(1..3)
        .map(|s| s.iter().map(tokens).collect::<Vec<_>>())
        != Some(expected.stmts.iter().map(tokens).collect())
    {
        return Err(validation(
            "changed scoped path backing, loan or temporary lifetime",
        ));
    }
    Ok(())
}

impl Plan {
    pub(crate) fn prepare_scoped_path(&mut self, entry: &Value) -> Result<()> {
        let literal = &entry["canonical_body"]["body"]["scrutinee"]["arguments"];
        if literal != &json!([{"ByteSlice":b"input"}])
            || self.item.sig.ident != native::source_symbol(OPEN_PIN)
            || self.scoped_path
            || tokens(&self.item) != tokens(&emit(OPEN_PIN, &self.providers))
        {
            return Err(validation("unselected scoped path"));
        }
        let mut bytes = b"input".to_vec();
        bytes.push(0);
        let prepared = preparation(&bytes)?;
        self.item.block.stmts.splice(1..2, prepared.stmts.clone());
        check_prefix(&self.item)?;
        self.scoped_path = true;
        let mut evidence = json!({"status":"PRIVATE_SOURCE_ONLY","entry":entry["impl_hash"],"open":OPEN_PIN,
            "constructor":open::PATH,"original_query":self.evidence["query_hash"],"prepared":tokens(&prepared),
            "bytes":bytes,"element_bits":8,"openat":self.providers[0].1.callee_impl_hash,
            "stat":self.providers[1].1.callee_impl_hash,"item":hash(&tokens(&self.item))?});
        evidence["query_hash"] = json!(hash(&("adr060/private-path/v1", &evidence))?);
        self.evidence = evidence;
        Ok(())
    }

    pub(super) fn check_scoped_loans(&self, actual: &ItemFn) -> Result<()> {
        check_prefix(actual)?;
        let original = emit(OPEN_PIN, &self.providers);
        let mut normalized = actual.clone();
        normalized
            .block
            .stmts
            .splice(1..3, [original.block.stmts[1].clone()]);
        if tokens(&normalized) != tokens(&original) {
            return Err(validation("changed scoped path consumer or acquisition"));
        }
        check_loans(&normalized, &self.providers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_path_only_exact_prepared_bytes_and_lexical_borrow() {
        for invalid in [
            b"".as_slice(),
            b"input",
            b"input\0\0",
            b"in\0ut\0",
            b"inpu\0",
            b"inputx\0",
            b"inpux\0",
        ] {
            assert!(preparation(invalid).is_err());
        }
        let prepared = preparation(b"input\0").unwrap();
        let mut item: ItemFn = parse_quote!(
            fn example() {
                initial();
            }
        );
        item.block.stmts.extend(prepared.stmts);
        check_prefix(&item).unwrap();
        let original = tokens(&item);
        for (from, to) in [
            (open::PATH, "stale"),
            ("6]", "7]"),
            ("[u8", "[u16"),
            ("input", "inpu"),
            ("!= ", "== "),
            ("& reserved", "& path"),
            ("Ok (view) => view", "Ok(view)=>{retain(view);view}"),
            ("Ok (view) => view", "Ok(view)=>owned.as_c_str()"),
            (
                "Ok (view) => view",
                "Ok(view)=>{mutate(&mut reserved);view}",
            ),
            ("let owned", "let leaked"),
        ] {
            let changed = original.replacen(from, to, 1);
            assert_ne!(original, changed);
            assert!(
                check_prefix(&syn::parse_str(&changed).unwrap()).is_err(),
                "{from}"
            );
        }
    }
}
