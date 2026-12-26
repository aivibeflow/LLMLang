//! Exercise deployed SPG readers and independently encode a fixed-width index fixture.

use llmlang_spg::{content_hash, load, load_graph, load_record, rebuild_index, save, GraphLoadOptions,
                  LoadOptions, SaveOptions};
use serde_json::json;
use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    match args[1].as_str() {
        "replay" => replay(Path::new(&args[2]), Path::new(&args[3]))?,
        "index" => index(args[2].parse()?, Path::new(&args[3]))?,
        _ => return Err("expected replay or index".into()),
    }
    Ok(())
}

fn replay(source: &Path, output: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(source.join("manifest.json"))?)?;
    let versions = [manifest["language_version"].as_str().expect("version string")];
    let package = load(source, &versions, LoadOptions::default())?;
    let first_graph = load_graph(source, &versions, GraphLoadOptions::default())?;
    save(output, &package, SaveOptions { write_text_dump: true })?;
    let after = load(output, &versions, LoadOptions::default())?;
    assert!(after.tables == package.tables && after.manifest == package.manifest);
    let second = load_graph(output, &versions, GraphLoadOptions { previous: Some(&first_graph),
                                                                 ..Default::default() })?;
    let graph_digest_inputs = |graph: &llmlang_spg::Graph| {
        graph.objects().map(|node| {
            let object = node.object();
            (object.table.to_string(), object.storage_key.clone(), object.content_hash.clone(),
             node.outgoing().count())
        }).collect::<std::collections::BTreeSet<_>>()
    };
    assert!(graph_digest_inputs(&first_graph) == graph_digest_inputs(&second));
    let mut cached_without_dump = Vec::new();
    let mut warm_graph_without_dump = Vec::new();
    let mut required_dump = Vec::new();
    for (table, rows) in &package.tables {
        let path = output.join(format!("{table}.index.json"));
        let exact_index = fs::read(&path)?;
        fs::remove_file(&path)?;
        assert!(load(output, &versions, LoadOptions::default()).is_err());
        let rebuilt = rebuild_index(output, &versions, table)?;
        assert!(fs::read(&path)? == exact_index);
        assert!(rebuilt.len() == rows.len());
        for (key, row) in rows {
            let hash = content_hash(key, row)?;
            assert!(load_record(output, &versions, table, &hash, None)? == Some((key.clone(), row.clone())));
        }
        if let Some((key, row)) = rows.iter().next() {
            let hash = content_hash(key, row)?;
            let cache = std::collections::BTreeMap::from([(hash.clone(), (key.clone(), row.clone()))]);
            let path = output.join(format!("{table}.dump"));
            let hidden = output.join(format!("{table}.dump.hidden"));
            fs::rename(&path, &hidden)?;
            assert!(load_record(output, &versions, table, &hash, None).is_err());
            let cached = load_record(output, &versions, table, &hash, Some(&cache));
            if table == "constants" {
                assert!(cached.is_err());
            } else {
                assert!(cached? == Some((key.clone(), row.clone())));
                cached_without_dump.push(table);
            }
            let warm = load_graph(output, &versions, GraphLoadOptions { previous: Some(&first_graph),
                                                                       ..Default::default() });
            let must_read = table == "constants" || (manifest["profile"] == "llmlang.spg.tables.v16"
                && matches!(table.as_str(), "structures" | "structure_types" | "structure_layouts" | "structure_bindings"));
            if must_read {
                assert!(warm.is_err());
                required_dump.push(table);
            } else {
                assert!(graph_digest_inputs(&first_graph) == graph_digest_inputs(&warm?));
                warm_graph_without_dump.push(table);
            }
            fs::rename(hidden, path)?;
        }
    }
    let unsupported = ["0.0"];
    assert!(load(output, &unsupported, LoadOptions::default()).is_err());
    assert!(load_graph(output, &unsupported, GraphLoadOptions::default()).is_err());
    assert!(rebuild_index(output, &unsupported, "versions").is_err());
    assert!(load_record(output, &unsupported, "versions", &"0".repeat(64), None).is_err());
    println!("{}", json!({"objects": first_graph.objects().count(), "tables": package.tables,
                             "cached_without_dump": cached_without_dump, "warm_graph_without_dump": warm_graph_without_dump,
                             "warm_graph_required_dump": required_dump}));
    Ok(())
}

fn index(count: u64, path: &Path) -> std::io::Result<()> {
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(b"LLIX")?;
    file.write_all(&1_u32.to_le_bytes())?;
    file.write_all(&count.to_le_bytes())?;
    for ordinal in 0..count {
        file.write_all(&[0; 24])?;
        file.write_all(&ordinal.to_be_bytes())?;
        file.write_all(&(8 + (count - ordinal) * 41).to_le_bytes())?;
    }
    file.flush()
}
