//! Check the status gate that dominates the archived fstat mode read.

use crate::canonical_ast::{file_open, DirectCall};
use crate::structure_layout::ExactLayout;
use crate::{invalid, Result};
use quote::ToTokens;
use syn::{parse_quote, BinOp, Block, Expr, ExprIf, Lit, Stmt};

const STAT_TYPE: &str = "c8b0e534d0afe8766c7d85b3cdc089ed2bee2b91bfd6657302cb14e12655107d";

#[derive(Debug, Eq, PartialEq)]
struct ZeroOnlyModeAccess {
    word: u64,
    mode_offset: u64,
    mode_width_bytes: u64,
}

fn guard(block: &mut Block) -> Result<&mut ExprIf> {
    let [.., Stmt::Expr(Expr::If(guard), _), Stmt::Expr(Expr::If(_), _), _] =
        block.stmts.as_mut_slice()
    else {
        return Err(invalid("missing fstat error branch followed by mode read"));
    };
    Ok(guard)
}

/// Match the whole archived caller with one permitted guard difference.
/// Compute the continuation domain of the actual guard before restoring
/// the archive spelling in a clone used only for source comparison.
fn check_zero_only(
    body: &Block,
    calls: &[DirectCall; 4],
    layout: &ExactLayout,
) -> Result<ZeroOnlyModeAccess> {
    let mut archive = body.clone();
    let matched = guard(&mut archive)?;
    let Expr::Binary(test) = matched.cond.as_ref() else {
        return Err(invalid("unsupported fstat status guard"));
    };
    let left: Expr = parse_quote!(status);
    let right: Expr = parse_quote!(0i64);
    if !test.attrs.is_empty()
        || test.left.to_token_stream().to_string() != left.to_token_stream().to_string()
        || test.right.to_token_stream().to_string() != right.to_token_stream().to_string()
    {
        return Err(invalid("unsupported fstat status guard"));
    }
    let reaching = match test.op {
        BinOp::Lt(_) => 0..=i64::MAX,
        BinOp::Ne(_) => 0..=0,
        _ => return Err(invalid("unsupported fstat status guard")),
    };
    matched.cond = Box::new(parse_quote!(status < 0i64));
    file_open::project(&archive.to_token_stream().to_string(), calls)?;
    if reaching != (0..=0) {
        return Err(invalid("fstat mode read can follow a positive raw status"));
    }

    // The exact complete archive comparison already establishes expression
    // kind, mask, error return and ordering. Independently recover the word
    // index to relate its native byte offset to the selected UAPI field.
    let [.., Stmt::Expr(Expr::If(read), _), _] = body.stmts.as_slice() else {
        return Err(invalid("missing fstat mode read"));
    };
    let Expr::Binary(classifier) = read.cond.as_ref() else {
        return Err(invalid("missing fstat mode classifier"));
    };
    let Expr::Binary(masked) = classifier.left.as_ref() else {
        return Err(invalid("missing fstat mode bitmask"));
    };
    let Expr::Index(indexed) = masked.left.as_ref() else {
        return Err(invalid("missing fstat mode word"));
    };
    let Expr::Lit(index) = indexed.index.as_ref() else {
        return Err(invalid("missing fstat mode word literal"));
    };
    let Lit::Int(index) = &index.lit else {
        return Err(invalid("unsupported fstat mode word literal"));
    };
    let word = index
        .base10_parse::<u64>()
        .map_err(|_| invalid("invalid fstat mode word"))?;
    let geometry = layout.geometry();
    if layout.type_hash()? != STAT_TYPE || geometry.size != 144 || geometry.alignment != 8 {
        return Err(invalid(
            "fstat mode read requires the exact unbound stat layout",
        ));
    }
    let mode_offset = geometry.field_offsets[3];
    let mode_width_bytes = 4;
    if word.checked_mul(8) != Some(mode_offset)
        || mode_offset != 24
        || mode_offset + mode_width_bytes > geometry.size
    {
        return Err(invalid(
            "fstat mode read does not correspond to the stat field",
        ));
    }
    Ok(ZeroOnlyModeAccess {
        word,
        mode_offset,
        mode_width_bytes,
    })
}

pub(super) fn assert_archive_and_mutations(
    source: &str,
    calls: &[DirectCall; 4],
    layout: &ExactLayout,
) -> Result<()> {
    let original: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived File.open body"))?;
    let blocker = check_zero_only(&original, calls, layout).unwrap_err();
    assert!(blocker
        .to_string()
        .contains("fstat mode read can follow a positive raw status"));

    // This is a detached source mutation, not a newly admitted File.open.
    let mut guarded = original.clone();
    guard(&mut guarded)?.cond = Box::new(parse_quote!(status != 0i64));
    let proof = check_zero_only(&guarded, calls, layout)?;
    assert_eq!(
        proof,
        ZeroOnlyModeAccess {
            word: 3,
            mode_offset: 24,
            mode_width_bytes: 4
        }
    );

    let mut early_read = guarded.clone();
    let before_guard = early_read.stmts.len() - 3;
    early_read
        .stmts
        .insert(before_guard, parse_quote!(let early = metadata[3];));
    assert!(check_zero_only(&early_read, calls, layout).is_err());

    let mut wrong_status = guarded.clone();
    guard(&mut wrong_status)?.cond = Box::new(parse_quote!(other != 0i64));
    assert!(check_zero_only(&wrong_status, calls, layout).is_err());

    let mut no_return = guarded.clone();
    guard(&mut no_return)?.then_branch = parse_quote!({
        let _ = status;
    });
    assert!(check_zero_only(&no_return, calls, layout).is_err());

    let mut wrong_word = guarded.to_token_stream().to_string();
    let at = wrong_word.rfind("metadata [3]").unwrap();
    wrong_word.replace_range(at..at + "metadata [3]".len(), "metadata [4]");
    let wrong_word: Block = syn::parse_str(&wrong_word).unwrap();
    assert!(check_zero_only(&wrong_word, calls, layout).is_err());
    Ok(())
}
