"""Build in a disposable source copy. No change to the project server."""
from pathlib import Path
import shutil
import subprocess
import sys

repo = Path(__file__).resolve().parents[4]
dest = Path(sys.argv[1]).resolve()
dest.mkdir()
for tree in ('src', 'build', 'packages', 'docs', 'examples'):
    shutil.copytree(repo / 'draft' / tree, dest / 'draft' / tree,
                    ignore=shutil.ignore_patterns('target', '__pycache__'))
shutil.copy(repo / 'draft/RFC.md', dest / 'draft')
shutil.copy(repo / 'language-components.toml', dest)
base = dest / 'draft/src/server'


def inject(module, old, new):
    path = base / (module + '.rs')
    source = path.read_text()
    assert source.count(old) == 1
    path.write_text(source.replace(old, new))


def tap(expr):
    return '''{
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().append(true)
            .open(std::env::var_os("VC_TRACE").unwrap()).unwrap();
        writeln!(f, "{}", ''' + expr + ''').unwrap();
    }
    '''


body = 'emitter.block(list(&function["body"])?, names_in_body, &mut statements)'
inject('boogie_lower', body, 'super::run_timing::measure("encoder", "emit body", || ' + body + ')')
out = 'Ok(json!({"source":source, "checks":checks, "proof_inputs":proof_inputs}))'
inject('boogie_lower', out, tap(out[3:-1]) + out)
mark = 'super::cache_stats::direct_z3_check();'
inject('z3_solver', mark, tap('serde_json::json!({"script":script})') + mark)
mark = '    let shape = json!({"struct_impl_hash": root});'
end = '    let names = fields.values().map(String::as_str).collect::<Vec<_>>();'
path = base / 'state_solver.rs'
src = path.read_text()
i = src.index(mark, src.index('fn evaluate_composition('))
j = src.index(end, i)
chunk = src[i:j]
inject('state_solver', chunk, '    let enc_start = std::time::Instant::now();\n' + chunk +
       tap('json!({"composition_encode_ns": enc_start.elapsed().as_nanos() as u64, "rules":provenance})'))
subprocess.run(['cargo', 'build', '--locked', '--offline', '--manifest-path', 'draft/build/server/Cargo.toml',
                '--bin', 'llmlang-server'], cwd=dest, check=True)
