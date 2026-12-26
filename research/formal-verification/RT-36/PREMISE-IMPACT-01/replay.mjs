import {readFileSync, writeFileSync} from "node:fs";
import {run} from "./evaluate.mjs";
import {audit} from "./audit.mjs";

const load = p => JSON.parse(readFileSync(new URL(p, import.meta.url), "utf8"));
const protocol = load("./protocol.json");
const prior = load("../../RT-32/TWO-EDGE-PREMISE-AUTHORITY-01/evidence.json");
for (const [role, key] of Object.entries(protocol.historicalRoles))
  if (prior.selection.role_hashes[role] !== key) throw Error("Historical role mismatch: " + role);
const result = run(protocol);
const summary = audit(protocol, result.rows, result.controls);
const body = result.rows.join("\n") + "\n";
if (process.argv.length === 3) writeFileSync(process.argv[2],body);
else if (body !== readFileSync(new URL("./rows.txt", import.meta.url),"utf8")) throw Error("Archived transitions changed");
console.log(JSON.stringify(summary,null,2));
