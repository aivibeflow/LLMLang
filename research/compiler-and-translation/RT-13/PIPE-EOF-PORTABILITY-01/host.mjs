/* Observe the same pipe through actual Node WASI imports and independent host fstat. */
import assert from "node:assert/strict";
import fs from "node:fs";
import { WASI } from "node:wasi";

const [path, control] = process.argv.slice(2);
const module = new WebAssembly.Module(fs.readFileSync(path));
const names = ["fd_close", "fd_fdstat_get", "fd_read"];
const imports = WebAssembly.Module.imports(module);
assert.deepEqual(imports.map(item => item.name).sort(), names);
assert.ok(imports.every(item => item.module === "wasi_snapshot_preview1" && item.kind === "function"));
const host_fifo_before = fs.fstatSync(0).isFIFO();
assert.ok(host_fifo_before);
const wasi = new WASI({version: "preview1", args: [], env: {}, preopens: {}, stdin: 0});
const calls = [];
const forwarded = Object.fromEntries(names.map(name => [name, (...args) => {
    const status = wasi.wasiImport[name](...args);
    calls.push([name, args[0], status]);
    return status;
}]));
if (control === "omit") {
    delete forwarded.fd_read;
    assert.throws(() => new WebAssembly.Instance(module, {wasi_snapshot_preview1: forwarded}), WebAssembly.LinkError);
    console.log(JSON.stringify({error: "LinkError", calls, host_fifo_before, host_after: fs.fstatSync(0).isFIFO() ? 0 : -1}));
} else {
    const instance = new WebAssembly.Instance(module, {wasi_snapshot_preview1: forwarded});
    wasi.initialize(instance);
    const status = instance.exports.perform();
    let host_after;
    try {
        host_after = fs.fstatSync(0).isFIFO() ? 0 : -1;
    } catch (error) {
        host_after = error.code;
    }
    const view = new DataView(instance.exports.memory.buffer);
    const base = instance.exports.event_base();
    const events = Array.from({length: instance.exports.event_count()}, (_, row) =>
        Array.from({length: 4}, (_, col) => view.getInt32(base + (row * 4 + col) * 4, true)));
    console.log(JSON.stringify({status, events, calls, host_fifo_before, host_after}));
}
