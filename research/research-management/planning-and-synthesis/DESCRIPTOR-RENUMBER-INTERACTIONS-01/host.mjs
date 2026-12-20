/* Forward exact Preview 1 imports and inspect the original inherited host slots. */
import assert from "node:assert/strict";
import fs from "node:fs";
import { WASI } from "node:wasi";

const [artifact, first, second, mode, from, to, vacant, missing] = process.argv.slice(2);
const left = Number(first);
const right = Number(second);
const module = new WebAssembly.Module(fs.readFileSync(artifact));
const imports = WebAssembly.Module.imports(module);
const names = ["fd_close", "fd_fdstat_get", "fd_read", "fd_renumber"];
assert.deepEqual(imports.map(item => item.name).sort(), names);
assert.ok(imports.every(item => item.module === "wasi_snapshot_preview1" && item.kind === "function"));
const originals = [fs.fstatSync(left), fs.fstatSync(right)];
assert.ok(originals.every(stat => stat.isFile()));
assert.notEqual(originals[0].ino, originals[1].ino);

function hostState(fd) {
    try {
        const state = fs.fstatSync(fd);
        const index = originals.findIndex(prior => state.dev === prior.dev && state.ino === prior.ino);
        return ["source", "destination"][index] ?? "other";
    } catch (error) {
        return error.code;
    }
}

const current = () => [hostState(left), hostState(right)];
const wasi = new WASI({version: "preview1", args: [], env: {}, preopens: {}, stdin: left, stdout: right});
const calls = [];
const forwarded = Object.fromEntries(names.map(name => [name, (...args) => {
    const before = current();
    const status = wasi.wasiImport[name](...args);
    calls.push({name, fd: args[0], target: name === "fd_renumber" ? args[1] : null,
                before, after: current(), status});
    return status;
}]));
if (missing === "1") {
    delete forwarded.fd_renumber;
    assert.throws(() => new WebAssembly.Instance(module, {wasi_snapshot_preview1: forwarded}), WebAssembly.LinkError);
    console.log(JSON.stringify({error: "LinkError", calls, finalHost: current()}));
} else {
    const instance = new WebAssembly.Instance(module, {wasi_snapshot_preview1: forwarded});
    wasi.initialize(instance);
    instance.exports.perform(Number(mode), Number(from), Number(to), Number(vacant));
    const memory = new DataView(instance.exports.memory.buffer);
    const base = instance.exports.event_base();
    const events = Array.from({length: instance.exports.event_count()}, (_, row) =>
        Array.from({length: 6}, (_, col) => memory.getInt32(base + (row * 6 + col) * 4, true)));
    console.log(JSON.stringify({events, calls, finalHost: current()}));
}
