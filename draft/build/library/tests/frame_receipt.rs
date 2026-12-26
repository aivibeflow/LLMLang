use llmlang_spg::canonical_ast::ordinary_run_frame::Catalog;

#[test]
fn only_one_exact_first_line_selects_frame_inputs() {
    let trivia = "/* outer /* // stdlib */ π */\r\n// ordinary comment\n";
    let body = r#"{ let label = b"// stdlib"; }"#;
    assert_eq!(
        Catalog::source_receipt(&format!("{trivia}{body}")).unwrap(),
        None
    );
    for catalog in Catalog::ALL {
        let header = catalog.header();
        let source = format!("{header}{trivia}{body}");
        assert_eq!(Catalog::source_receipt(&source).unwrap(), Some(catalog));
        for prefix in [
            " ",
            "\u{200f}",
            trivia,
            &header,
            &Catalog::Descriptor.header(),
        ] {
            assert!(Catalog::source_receipt(&format!("{prefix}{source}")).is_err());
        }
        let stale = header.replace(catalog.provider().1, &"0".repeat(64));
        for bad in [
            format!("{stale}{body}"),
            format!("{header}{trivia}{stale}{body}"),
        ] {
            assert!(Catalog::source_receipt(&bad).is_err());
        }
    }
    assert!(Catalog::source_receipt("/* /* */").is_err());
}
