"""One follow-up pair, no timing use. Run on Linux/glibc with addr2line."""
import json
from pathlib import Path
import subprocess
import tempfile
import run
from check import check_arm

TRACE = """
static STACK: [AtomicUsize; 48] = [const { AtomicUsize::new(0) }; 48];
static COUNT: AtomicUsize = AtomicUsize::new(0);
extern "C" {
    fn backtrace(buffer: *mut *mut std::ffi::c_void, size: i32) -> i32;
    static __executable_start: u8;
}

unsafe fn trace() {
    if COUNT.compare_exchange(0, usize::MAX, SeqCst, SeqCst).is_ok() {
        let mut frames = [std::ptr::null_mut(); 48];
        // glibc fills at most 48 pointers, using its own allocator.
        let n = backtrace(frames.as_mut_ptr(), 48);
        for (slot, ptr) in STACK.iter().zip(frames) {
            slot.store((ptr as usize).wrapping_sub(std::ptr::addr_of!(__executable_start) as usize), SeqCst);
        }
        COUNT.store(n as usize, SeqCst);
    }
}

pub fn frames() -> Vec<usize> {
    STACK.iter().take(COUNT.load(SeqCst)).map(|p| p.load(SeqCst)).collect()
}
"""

original = run.overlay


def overlay():
    text = run.once(original(), "struct Meter;", TRACE + "struct Meter;")
    text = run.once(text, "add(size - layout.size());", """
        if size - layout.size() == 1310720 { trace(); }
        add(size - layout.size());""")
    return run.once(text, '"selected": manifest.', '"frames": large_spg_markers::frames(), "selected": manifest.')


run.overlay = overlay
bins = run.binaries()
tools = run.tool_info()
result = {"revision": run.source_revision(), "binary": run.digest(bins["migration"]), "arms": []}
for proof in (False, True):
    with tempfile.TemporaryDirectory() as tmp:
        row = run.attempt(bins, Path(tmp), 100, proof)
        check_arm(row, 100, proof, tools)
        t = row["timings"]
        offsets = [hex(addr-1) for addr in t["frames"]]
        symbols = subprocess.check_output(["addr2line", "-f", "-C", "-e", bins["migration"], *offsets],
                                          text=True).splitlines()[::2] if offsets else []
        result["arms"].append(dict(proof=proof, version=t["converted_version_hash"],
                                   heap=t["heap_bytes"], offsets=offsets, functions=symbols))
print(json.dumps(result, indent=2))
