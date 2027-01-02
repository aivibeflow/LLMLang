//! Storage projection for the Linux x86-64 stat ABI shared by source, loan and native checks.
use crate::{invalid, Result};
use serde_json::{json, Value};

// Linux arch/x86/include/uapi/asm/stat.h, LP64 at
// adc218676eef25575469234709c2d87185ca223a. This describes target storage,
// independent of the nominal record selected from a publication.
pub const STAT_ABI: &str = include_str!("linux_x86_64_stat.json");

#[derive(Clone, Copy)]
pub struct StatWords {
    pub size: u64,
    pub alignment: u64,
    pub elements: u64,
    pub mode: u64,
}

impl StatWords {
    fn derive(mut schema: Value) -> Result<Self> {
        use crate::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};
        let bad = || invalid("stat requires an aligned native array with a low U32 mode field");
        let profile: TargetAbiProfile = serde_json::from_value(schema["profile"].clone())?;
        if profile.abi != "linux-x86_64-sysv"
            || profile.version != 1
            || schema["declaration"]["parents"] != json!([])
        {
            return Err(bad());
        }
        let fields = schema["declaration"]["fields"].as_array().ok_or_else(bad)?;
        let mut modes = fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f["name"] == "st_mode");
        let (index, field) = modes.next().ok_or_else(bad)?;
        if field["type"] != "U32" || modes.next().is_some() {
            return Err(bad());
        }
        // Only the geometry of this target declaration is used. The staged
        // nominal identity is independently resolved by the diagnostic.
        schema["declaration"]["name"] = json!("linux.stat");
        let decl = serde_json::from_value(schema["declaration"].take())?;
        let row = exact_declaration_row(&decl, |_| {
            Err(crate::Error::Invalid("unexpected nested stat field".into()))
        })?;
        let layout = ExactLayout::derive_record(
            row["struct_impl_hash"].as_str().ok_or_else(bad)?,
            &decl,
            profile,
            Default::default(),
            |_| None,
        )?;
        let (_, stride, alignment) = crate::c_scalar_type("U64").ok_or_else(bad)?;
        let geometry = layout.geometry();
        let offset = *geometry.field_offsets.get(index).ok_or_else(bad)?;
        if geometry.alignment != alignment
            || geometry.size % stride != 0
            || offset % stride != 0
            || offset >= geometry.size
        {
            return Err(bad());
        }
        Ok(Self {
            size: geometry.size,
            alignment: geometry.alignment,
            elements: geometry.size / stride,
            mode: offset / stride,
        })
    }

    pub fn current() -> Result<Self> {
        static CACHE: std::sync::OnceLock<std::result::Result<StatWords, String>> =
            std::sync::OnceLock::new();
        CACHE
            .get_or_init(|| {
                serde_json::from_str(STAT_ABI)
                    .map_err(crate::Error::from)
                    .and_then(Self::derive)
                    .map_err(|error| error.to_string())
            })
            .clone()
            .map_err(invalid)
    }

    pub fn length(&self) -> syn::LitInt {
        syn::LitInt::new(&self.elements.to_string(), proc_macro2::Span::call_site())
    }

    pub fn mode_index(&self) -> syn::LitInt {
        syn::LitInt::new(&self.mode.to_string(), proc_macro2::Span::call_site())
    }
}

#[test]
fn stat_words_follow_field_offsets_and_reject_split_words() -> Result<()> {
    let mut schema: Value = serde_json::from_str(STAT_ABI)?;
    let current = StatWords::derive(schema.clone())?;
    assert_eq!((current.elements, current.mode), (18, 3));
    schema["declaration"]["fields"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({"name": "prefix", "type": "U64"}));
    let shifted = StatWords::derive(schema.clone())?;
    assert_eq!((shifted.elements, shifted.mode), (19, 4));
    schema["declaration"]["fields"][0]["type"] = json!("U32");
    schema["declaration"]["fields"]
        .as_array_mut()
        .unwrap()
        .swap(0, 3);
    assert!(StatWords::derive(schema).is_err());
    Ok(())
}
