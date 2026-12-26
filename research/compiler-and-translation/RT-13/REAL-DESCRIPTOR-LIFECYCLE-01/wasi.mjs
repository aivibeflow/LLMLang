/* Record calls while forwarding them to Node's real WASI implementation. */
import assert from "node:assert/strict";
import fs from "node:fs";
import { WASI } from "node:wasi";

const [artifact, filename, access, disposition, length, skip, missing] = process.argv.slice(2);
const source = new WebAssembly.Module(fs.readFileSync(artifact));
const imports = WebAssembly.Module.imports(source);
assert.deepEqual(imports.map(entry => entry.name).sort(), ["fd_close", "fd_fdstat_get", "fd_write"]);
assert.ok(imports.every(entry => entry.kind === "function" && entry.module === "wasi_snapshot_preview1"));
const fd = fs.openSync(filename, access === "read" ? "r" : "w");
const wasi = new WASI({ version: "preview1", stdout: fd, args: [], env: {}, preopens: {} });
const events = [];
let instance;
const host = wasi.wasiImport;
const forwarded = {
    fd_write(...args) {
        const error = host.fd_write(...args);
        const memory = new DataView(instance.exports.memory.buffer);
        const count = error ? -1 : memory.getUint32(args[3], true);
        events.push({ call: "write", error, count });
        return error;
    },
    fd_close(...args) {
        const error = host.fd_close(...args);
        events.push({ call: "close", error });
        return error;
    },
    fd_fdstat_get(...args) {
        const error = host.fd_fdstat_get(...args);
        events.push({ call: "probe", error });
        return error;
    },
};
if (missing === "1") {
    delete forwarded.fd_close;
    assert.throws(() => new WebAssembly.Instance(source, { wasi_snapshot_preview1: forwarded }),
                  WebAssembly.LinkError);
    console.log(JSON.stringify({ error: "LinkError", events }));
} else {
    instance = new WebAssembly.Instance(source, { wasi_snapshot_preview1: forwarded });
    wasi.initialize(instance);
    const selected = disposition === "absent" ? 42 : 1;
    const result = instance.exports.perform(selected, Number(length), Number(skip));
    assert.equal(instance.exports.probe(selected), events.at(-1).error);
    console.log(JSON.stringify({ events, result }));
}
