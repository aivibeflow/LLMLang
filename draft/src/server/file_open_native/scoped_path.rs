//! Private closed-literal experiment. No public open or cached proof substitution.
use super::*;

fn preparation(bytes: &[u8], path_id: &str, error_id: &str) -> Result<Block> {
    let bad = || validation("expected exact scoped path and single final NUL");
    std::ffi::CStr::from_bytes_with_nul(bytes).map_err(|_| bad())?;
    let size = proc_macro2::Literal::usize_unsuffixed(bytes.len());
    let literal = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    let path = native::source_symbol(path_id);
    let error = native_constant::symbol(error_id);
    // Retain the selected fallible conversion (including its allocation).
    // Its temporary, on either outcome, cannot leave the inner scope.
    Ok(parse_quote!({
        let reserved: [u8;#size] = *#literal;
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

fn check_prefix(item: &ItemFn, selected: &std::ffi::CStr, path_id: &str, error_id: &str) -> Result<()> {
    let path = native::source_symbol(path_id);
    let error = native_constant::symbol(error_id);
    let size = proc_macro2::Literal::usize_unsuffixed(selected.to_bytes().len() + 1);
    let literal = proc_macro2::Literal::byte_string(selected.to_bytes_with_nul());
    let expected: Block = parse_quote!({
        let reserved: [u8;#size] = *#literal;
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
        let path = llmlang_spg::named_function_text::scoped_read::entry_path(&entry["canonical_body"])
            .map_err(validation)?;
        let selected = std::ffi::CString::new(path).map_err(validation)?;
        if self.item.sig.ident != native::source_symbol(&self.implementation)
            || self.scoped_path.is_some()
            || tokens(&self.item) != tokens(&emit(&self.implementation, &self.providers, &self.record, &self.inputs)?)
        {
            return Err(validation("unselected scoped path"));
        }
        let bytes = selected.as_bytes_with_nul();
        let prepared = preparation(bytes, &self.inputs.path.impl_hash, &self.inputs.error)?;
        self.item.block.stmts.splice(1..2, prepared.stmts.clone());
        check_prefix(&self.item, &selected, &self.inputs.path.impl_hash, &self.inputs.error)?;
        let mut evidence = json!({"status":"PRIVATE_SOURCE_ONLY","entry":entry["impl_hash"],"open":&self.implementation,
            "constructor":self.inputs.path.impl_hash,"original_query":self.evidence["query_hash"],"prepared":tokens(&prepared),
            "bytes":bytes,"element_bits":8,"openat":self.providers[0].1.callee_impl_hash,
            "stat":self.providers[1].1.callee_impl_hash,"item":hash(&tokens(&self.item))?});
        evidence["query_hash"] = json!(hash(&("adr060/private-path/v1", &evidence))?);
        self.scoped_path = Some(selected);
        self.evidence = evidence;
        Ok(())
    }

    pub(super) fn check_scoped_loans(&self, actual: &ItemFn, selected: &std::ffi::CStr) -> Result<()> {
        check_prefix(actual, selected, &self.inputs.path.impl_hash, &self.inputs.error)?;
        let original = emit(&self.implementation, &self.providers, &self.record, &self.inputs)?;
        let mut normalized = actual.clone();
        normalized
            .block
            .stmts
            .splice(1..3, [original.block.stmts[1].clone()]);
        if tokens(&normalized) != tokens(&original) {
            return Err(validation("changed scoped path consumer or acquisition"));
        }
        check_loans(&normalized, &self.providers, &self.record, &self.inputs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_path_only_exact_prepared_bytes_and_lexical_borrow() {
        let path = "ab".repeat(32);
        let error = "cd".repeat(32);
        for invalid in [
            b"".as_slice(),
            b"input",
            b"input\0\0",
            b"in\0ut\0",
        ] {
            assert!(preparation(invalid, &path, &error).is_err());
        }
        let prepared = preparation(b"input\0", &path, &error).unwrap();
        let mut item: ItemFn = parse_quote!(
            fn example() {
                initial();
            }
        );
        item.block.stmts.extend(prepared.stmts);
        let selected = c"input";
        check_prefix(&item, selected, &path, &error).unwrap();
        for bytes in [b"inpu\0".as_slice(), b"inputx\0", b"inpux\0", b"dir/\xff.bin\0", b"\0"] {
            let different = std::ffi::CStr::from_bytes_with_nul(bytes).unwrap();
            assert!(check_prefix(&item, different, &path, &error).is_err());
            let mut revised = item.clone();
            revised.block.stmts.splice(1..3, preparation(bytes, &path, &error).unwrap().stmts);
            check_prefix(&revised, different, &path, &error).unwrap();
            assert!(check_prefix(&revised, selected, &path, &error).is_err());
        }
        let original = tokens(&item);
        for (from, to) in [
            (path.as_str(), "stale"),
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
                check_prefix(&syn::parse_str(&changed).unwrap(), selected, &path, &error).is_err(),
                "{from}"
            );
        }
    }
}
