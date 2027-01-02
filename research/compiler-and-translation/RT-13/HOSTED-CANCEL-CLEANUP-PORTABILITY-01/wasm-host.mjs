import fs from "node:fs";

const module = await WebAssembly.compile(fs.readFileSync(process.argv[2]));
const required = WebAssembly.Module.imports(module).map(x => [x.module, x.name, x.kind]).sort();
const exports = WebAssembly.Module.exports(module).map(x => [x.name, x.kind]).sort();
console.log(JSON.stringify({ required, exports }));
const rows = fs.readFileSync(0, "utf8").trim().split("\n").map(line => line.split(" ").map(Number));
let current;
function requestAt(position) {
  if (current.phase === position) {
    current.cancelled = true;
    current.events.push([1, position, 0, 0]);
  }
}
function dispose(role, retry) {
  const buffer = current.objects.get(role);
  if (buffer === undefined) throw new Error("release requires a live object");
  const admitted = retry || !Boolean(current.releaseMask & (1 << (role - 1)));
  current.events.push([retry ? 6 : 5, role, Number(admitted), buffer[1]]);
  if (admitted) current.objects.delete(role);
  if (!retry && role === 2) requestAt(4);
  return Number(admitted);
}
const imports = {
  cancelled() {
    current.events.push([2, 0, Number(current.cancelled), 0]);
    return Number(current.cancelled);
  },
  acquire(role) {
    if (![1, 2].includes(role) || current.objects.has(role)) throw new Error("invalid acquisition");
    const buffer = Uint8Array.of(40 + role, 0);
    current.objects.set(role, buffer);
    current.events.push([3, role, 1, buffer[0]]);
    if (role === 1) requestAt(2);
    return role;
  },
  write(role, payload) {
    const buffer = current.objects.get(role);
    if (role !== 2 || buffer === undefined || payload !== 7) throw new Error("invalid write");
    buffer[1] = payload;
    const reported = Number(!current.writeFailed);
    current.events.push([4, role, reported, buffer[1]]);
    requestAt(3);
    return reported;
  },
  release(role) { return dispose(role, false); }
};
const instance = await WebAssembly.instantiate(module, { fixture: imports });
for (const input of rows) {
  const [phase, releaseMask, writeFailed, mutant] = input;
  current = { phase, releaseMask, writeFailed, cancelled: false, objects: new Map(), events: [] };
  requestAt(1);
  const status = instance.exports.run_case(mutant);
  const retained = [];
  for (const role of [1, 2]) {
    const buffer = current.objects.get(role);
    if (buffer !== undefined) {
      retained.push([role, ...buffer]);
      dispose(role, true);
    }
  }
  console.log(JSON.stringify({ input, primary: status >> 2, cleanup: status & 3, retained,
    events: current.events, remaining_after_retry: current.objects.size }));
}

const observed = [];
const withoutRelease = Object.fromEntries(Object.entries(imports).filter(([name]) => name !== "release")
  .map(([name, target]) => [name, argument => { observed.push(name); return target(argument); }]));
try {
  await WebAssembly.instantiate(module, { fixture: withoutRelease });
  throw new Error("missing release should prevent instantiation");
} catch (error) {
  if (!(error instanceof WebAssembly.LinkError) || !String(error.message).includes("release")) throw error;
  console.log(JSON.stringify({missing_import: "fixture.release", error: error.name, observed}));
}
