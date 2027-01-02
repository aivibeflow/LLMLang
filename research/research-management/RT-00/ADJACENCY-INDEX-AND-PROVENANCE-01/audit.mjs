export function check(original, batches) {
  const key = r => JSON.stringify([r.receipt, r.field, r.label, r.sha256]);
  const chosen = o => o.results.filter(r => r.disposition === "content-candidates").map(key);
  const expected = chosen(original);
  if (expected.length !== 189 || new Set(expected).size !== expected.length) throw new Error("wrong original cohort");
  const fields=batches.flatMap(b=>b.fields);
  const keys=fields.map(key);
  if (keys.length !== expected.length || new Set(keys).size !== keys.length ||
      keys.some(k=>!new Set(expected).has(k))) throw new Error("omission, repeated or substituted field");
  if (fields.some(f=>!f.verified_producer_path)) throw new Error("missing path attribution");
  return {candidate_count:expected.length,batch_counts:batches.map(b=>b.fields.length),
          unique_field_keys: new Set(keys).size,matched_original_keys:keys.length};
}

import {execFileSync} from "node:child_process";
const rev="153976c60f209f761da543f3a8b7e3e3760287f9";
const read=path=>JSON.parse(execFileSync("git",["show",rev+":"+path],{encoding:"utf8"}));
const [original,...batches]=["research/research-management/RT-00/RECEIPT-ALL-FILE-TYPES-01/evidence.json","research/research-management/RT-00/RECEIPT-PRODUCER-PATHS-01/evidence.json","research/research-management/RT-00/RECEIPT-PRODUCER-PATHS-02/evidence.json","research/research-management/RT-00/RECEIPT-PRODUCER-PATHS-03/evidence.json"].map(read);
console.log(JSON.stringify(check(original,batches),null,2));
