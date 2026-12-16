//! U018 reference for the two byte-for-byte compiler source rewriters.
use super::{
    bootstrap_path::{byte_vectors, check_private, EXTEND, TO_VEC},
    bootstrap_tokens::OWNER,
    framing_projection::{emitted, Bootstrap},
    native, validation, Package, Result,
};
use llmlang_spg::named_function_text::{NamedFunctionText, SourceRewrite};
use proc_macro2::{Group, TokenStream, TokenTree};
use quote::{quote, ToTokens};
use syn::{Expr, LitByteStr, Stmt};

const PROJECTOR: &str = "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5";
const LAUNCHER: &str = "d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26";
const RENDERER: &str = "abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338";
const SIGNATURE: &str = "(input: ByteSlice) -> ByteVec";
// These are the BodyHashes observed when the named rows are published and
// restored through MCP with the current stdlib package.
const REWRITES: [(&str, &str); 2] = [
    (
        LAUNCHER,
        "051c83ff0b7cf6849cc1616e9556f93b6075394cf417c3e3e87a22ad62a25c06",
    ),
    (
        RENDERER,
        "6daffe5a02127b4e6ce2c69b9e39f05911d975e64cf2938357f583957a91dc55",
    ),
];

// The historic emitter parenthesizes byte string arguments before taking a
// whole slice. Check the full emitted function below, including these views.
fn literal(expr: &Expr) -> Result<&LitByteStr> {
    match expr {
        Expr::Lit(syn::ExprLit {
            lit: syn::Lit::ByteStr(bytes),
            ..
        }) => Ok(bytes),
        Expr::Reference(reference) => literal(&reference.expr),
        Expr::Index(index) => literal(&index.expr),
        Expr::Paren(paren) => literal(&paren.expr),
        _ => Err(validation("missing historical source rewrite byte literal")),
    }
}

fn table(statement: &Stmt) -> Result<Vec<&LitByteStr>> {
    let Stmt::Local(local) = statement else {
        return Err(validation("missing historical source rewrite table"));
    };
    let Some(syn::LocalInit { expr, .. }) = &local.init else {
        return Err(validation("missing historical source rewrite table value"));
    };
    let Expr::Array(array) = expr.as_ref() else {
        return Err(validation(
            "historical source rewrite table is not an array",
        ));
    };
    array.elems.iter().map(literal).collect()
}

fn historical(item: &syn::ItemFn, id: &str) -> Result<SourceRewrite> {
    let [Stmt::Expr(Expr::If(guard), _), operands, lowered, Stmt::Local(output), ..] =
        item.block.stmts.as_slice()
    else {
        return Err(validation("missing historical source rewrite inputs"));
    };
    let Expr::Binary(condition) = guard.cond.as_ref() else {
        return Err(validation(
            "missing historical source rewrite input comparison",
        ));
    };
    let Some(syn::LocalInit { expr, .. }) = &output.init else {
        return Err(validation("missing historical source rewrite output"));
    };
    let Expr::Call(initializer) = expr.as_ref() else {
        return Err(validation("missing historical source rewrite clone"));
    };
    let input = literal(&condition.right)?;
    let prefix = literal(
        initializer
            .args
            .first()
            .ok_or_else(|| validation("missing output prefix"))?,
    )?;
    let operands = table(operands)?;
    let lowered = table(lowered)?;
    let preserve_quotes = id == RENDERER;
    let count = syn::Index::from(if preserve_quotes { 4 } else { 13 });
    let trailing_comma = preserve_quotes.then(|| quote!(,));
    let [symbol, clone, append] = [id, TO_VEC, EXTEND].map(native::source_symbol);
    let quote_walk = preserve_quotes.then(|| {
        quote! {
            let byte = input[cursor];
            if byte == b'"' || byte == 39 {
                cursor += 1;
                while cursor < limit && input[cursor] != byte {
                    if input[cursor] == b'\\' {
                        cursor += 1;
                        if cursor == limit { return #clone(&(b"")[..]); }
                    }
                    cursor += 1;
                }
                if cursor == limit { return #clone(&(b"")[..]); }
                cursor += 1;
                continue;
            }
        }
    });
    let expected = quote! {
        fn #symbol(input: &[u8]) -> Vec<u8> {
            if input != #input { return #clone(&(b"")[..]); }
            let operands = [#(&#operands[..]),* #trailing_comma];
            let lowered = [#(&#lowered[..]),* #trailing_comma];
            let mut output = #clone(&(#prefix)[..]);
            let limit = <[_]>::len(&(input)[..]);
            let mut cursor: Usize = 0;
            let mut unchanged: Usize = 0;
            while cursor < limit {
                #quote_walk
                let mut slot: Usize = 0;
                while slot < #count {
                    let prefix = operands[slot];
                    let width = <[_]>::len(&(prefix)[..]);
                    if width <= limit - cursor && &input[cursor..cursor + width] == prefix {
                        #append(&mut (output), &(&input[unchanged..cursor])[..]);
                        #append(&mut (output), &(lowered[slot])[..]);
                        cursor += width;
                        unchanged = cursor;
                        break;
                    }
                    slot += 1;
                }
                if slot == #count { cursor += 1; }
            }
            #append(&mut (output), &(&input[unchanged..])[..]);
            output
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!(
            "changed complete historical source rewrite emission: {id}"
        )));
    }
    Ok(SourceRewrite {
        input: input.value(),
        operands: operands.into_iter().map(LitByteStr::value).collect(),
        replacements: lowered.into_iter().map(LitByteStr::value).collect(),
        prefix: prefix.value(),
        preserve_quotes,
    })
}

// U149 changes the type token. Byte strings represent compiler inputs and
// outputs and must survive the comparison byte for byte.
fn rename_token(tokens: TokenStream, from: &str, to: &str) -> TokenStream {
    tokens
        .into_iter()
        .map(|token| match token {
            TokenTree::Group(group) => {
                let mut translated =
                    Group::new(group.delimiter(), rename_token(group.stream(), from, to));
                translated.set_span(group.span());
                translated.into()
            }
            TokenTree::Ident(ident) if ident == from => syn::Ident::new(to, ident.span()).into(),
            token => token,
        })
        .collect()
}

pub(super) fn compare(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<std::collections::BTreeMap<String, (String, String)>> {
    REWRITES
        .into_iter()
        .map(|(id, published_body)| {
            check_private(package, bootstrap, OWNER, id, SIGNATURE, 1, 2)?;
            if !super::bootstrap_path::direct(bootstrap, PROJECTOR, id) {
                return Err(validation("missing exact row-projector rewrite edge"));
            }
            let row = &package.tables["functions"][id];
            let signature = package.function_signature(row).map_err(validation)?;
            let source = row["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("missing rewrite source"))?;
            let tokens = rename_token(
                source.parse::<TokenStream>().map_err(validation)?,
                "Usize",
                "USize",
            );
            let (clone, append) = byte_vectors(bootstrap, id)?.into_requirements();
            let old = historical(emitted(file, native::source_symbol(id))?, id)?
                .project(&clone, &append)
                .map_err(validation)?
                .body_hash()
                .map_err(validation)?;
            let renamed = rename_token(tokens.clone(), "cursor", "position");
            let (candidate_text, candidate) = NamedFunctionText::from_bootstrap_emitter(
                tokens,
                &signature,
                clone.clone(),
                append.clone(),
            )
            .map_err(validation)?;
            let (renamed_text, renamed_body) =
                NamedFunctionText::from_bootstrap_emitter(renamed, &signature, clone, append)
                    .map_err(validation)?;
            assert_eq!(
                renamed_body, candidate,
                "{id}: local names are outside the semantic body"
            );
            assert!(candidate_text.text.contains("let mut cursor"));
            assert!(renamed_text.text.contains("let mut position"));
            let new = candidate.body.body_hash().map_err(validation)?;
            assert_eq!(new, published_body, "{id}: restored named BodyHash");
            Ok((id.to_owned(), (old, new)))
        })
        .collect()
}
