"""Second disposable overlay. Repeat all split.py cases and time Query::check
for first_iterator_event only and split_conditions plus final SMT formatting.
Expect one Boolean check per verify. No split certificate inference."""
from pathlib import Path
import subprocess
import sys

dest = Path(sys.argv[1]).resolve()
base = dest / 'draft/src/server'
path = base/'boolean_certificates.rs'
text = path.read_text()
signature = '    fn check(&self, key: &str, payload: &[u8]) -> bool {'
assert text.count(signature)==1
path.write_text(text.replace(signature,signature+'''
        super::run_timing::measure("certificate", "Boolean payload", || {
            Ok::<_, std::convert::Infallible>(self.timed_inner(key, payload))
        }).unwrap()
    }

    fn timed_inner(&self, key: &str, payload: &[u8]) -> bool {'''))
path = base/'sequence_proof.rs'
text = path.read_text()
i = text.index('    Ok(format!(', text.index('    exhausted.push(', text.index('fn split_conditions(')))
j = text.index('\n}',i)
text = text[:i]+'    super::run_timing::measure("encoder", "split format", || {\n'+text[i:j]+'\n    })'+text[j:]
call = 'split_conditions(source, input_name, callback)'
assert text.count(call)==1
path.write_text(text.replace(call, 'super::run_timing::measure("lower", "split conditions", || '+call+')'))
subprocess.run(['cargo','build','--locked','--offline','--manifest-path','draft/build/server/Cargo.toml',
                '--bin','llmlang-server'],cwd=dest,check=True)
