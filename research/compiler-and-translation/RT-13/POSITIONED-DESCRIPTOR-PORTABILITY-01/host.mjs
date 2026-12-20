/* Forward each actual descriptor operation using Node's WASI Preview 1 runtime. */
import assert from "node:assert/strict";
import fs from "node:fs";
import { dirname } from "node:path";
import { WASI } from "node:wasi";

const [artifact, file, access, amount, offset, mutation, omit] = process.argv.slice(2);
const source = new WebAssembly.Module(fs.readFileSync(artifact));
const imports = WebAssembly.Module.imports(source);
const expected = ["fd_close", "fd_fdstat_get", "fd_pread", "fd_pwrite", "fd_read",
                  "fd_seek", "fd_tell", "fd_write", "path_open"];
assert.deepEqual(imports.map(x => x.name).sort(), expected);
assert.ok(imports.every(x => x.kind === "function" && x.module === "wasi_snapshot_preview1"));

const wasi = new WASI({ version: "preview1", args: [], env: {}, preopens: { "/fixture": dirname(file) } });
const calls = [];
const forwarded = Object.fromEntries(expected.map(name => [name, (...args) => {
    const result = wasi.wasiImport[name](...args);
    calls.push([name, result]);
    return result;
}]));
if (omit === "1") {
    delete forwarded.fd_pread;
    assert.throws(() => new WebAssembly.Instance(source, { wasi_snapshot_preview1: forwarded }),
                  WebAssembly.LinkError);
    console.log(JSON.stringify({ error: "LinkError", calls }));
} else {
    const instance = new WebAssembly.Instance(source, { wasi_snapshot_preview1: forwarded });
    wasi.initialize(instance);
    const status = instance.exports.perform(Number(access), Number(amount), Number(offset), Number(mutation));
    const view = new DataView(instance.exports.memory.buffer);
    const base = instance.exports.event_base();
    const events = [];
    for (let i = 0; i < instance.exports.event_count(); i++) {
        events.push(Array.from({length: 5}, (_, j) => view.getInt32(base + (i * 5 + j) * 4, true)));
    }
    console.log(JSON.stringify({ status, events, calls }));
}
