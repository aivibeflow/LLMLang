export function audit(prior, predecessor, pairs, occurrences, live, cueRevision) {
  function check(ok, message) { if (!ok) throw new Error(message) }
  const byId = new Map(occurrences.map(x => [x.id, x]));
  check(byId.size === occurrences.length, "duplicate cue identity");
  const used = new Set(prior.pairs.map(x => x.ordinal));
  const remaining = prior.remaining;
  check(used.size === 7 && remaining.length === 322 && new Set(remaining).size === 322 &&
    remaining.every(n => !used.has(n)), "cohort contamination or duplicate ordinal");
  check(JSON.stringify(predecessor.queue.remaining_ordinals.filter(n => !used.has(n))) ===
    JSON.stringify(remaining), "predecessor ancestry partition differs");
  function kind(path) {
    if (path.startsWith("draft/adr/")) return "ADR";
    if (/^(PLAN|RESEARCH|FEATURE-REGISTRY|plan-[a-z]+)\.md$/.test(path)
        || /(?:README|RESEARCH-TAXONOMY|RESEARCH-DEPENDENCY-MAP)\.md$/.test(path)) return "navigation-or-roadmap";
    if (path.startsWith("agent-test-tasks/")) return "evaluation-material";
    return "other-research-or-proposal";
  }
  const count = (rs, f) => rs.reduce((a, r) => { const key = f(r); a[key] = (a[key] || 0) + 1; return a }, {});
  function identity(path, sha) {
    const lookup = live[path];
    return {path, frozen_blob:sha, current_blob:lookup?.sha ?? null,
      state:!lookup?.sha ? "lookup-unresolved" : lookup.sha === sha ? "same" : "changed"};
  }
  const detailed = remaining.map(ordinal => {
    const pair = pairs[ordinal - 1];
    check(pair?.paths.length === 2 && pair.paths[0] !== pair.paths[1] &&
      pair.state === "pending" && JSON.stringify(pair.cues) === '["adjacency"]' &&
      Object.keys(pair.occurrences_by_signal).join(",") === "source_target", "unexpected frozen pair");
    const cues = pair.occurrences_by_signal.source_target.map(id => {
      const o = byId.get(id);
      check(o && pair.paths.includes(o.source), "cue refers to a different source");
      const targets = o.targets.filter(t => t[0] !== o.source && pair.paths.includes(t[0]));
      check(targets.length > 0 && targets.every(t => t[1] === targets[0][1] && t[2] === targets[0][2]),
        "missing or conflicting target attribution");
      return {id, source:identity(o.source, o.blob), lines:o.lines, block_sha256:o.raw_block_sha256,
        target:identity(targets[0][0], targets[0][1]), target_revision:targets[0][2],
        fragments:[...new Set(targets.map(t => t[3]))]};
    });
    const identities = cues.flatMap(x => [x.source, x.target]);
    const status = identities.some(x => x.state === "lookup-unresolved") ? "lookup-unresolved" :
      identities.some(x => x.state === "changed") ? "changed-review-current-context" :
      cues.some(x => x.target_revision !== cueRevision) ? "same-blobs-historical-target-pin" : "same-blobs";
    return {ordinal, paths:pair.paths, path_class:pair.paths.map(kind).sort().join(" + "), cues,
      mechanical_status:status, semantic_status:"needs-independent-review"};
  });
  check(detailed.every(x => x.semantic_status === "needs-independent-review"), "mechanical result promoted");
  const bySource = count(detailed.flatMap(x => [...new Set(x.cues.map(c => c.source.path))]), x => x);
  const cueIds = new Set(detailed.flatMap(x => x.cues.map(c => c.id)));
  return {summary:{pairs:detailed.length, cue_associations:detailed.reduce((n,x)=>n+x.cues.length,0),
    exact_cue_blocks:cueIds.size, cue_source_files:Object.keys(bySource).length,
    source_batches:Object.entries(bySource).sort((a,b)=>b[1]-a[1] || a[0].localeCompare(b[0])),
    endpoint_files:new Set(detailed.flatMap(x => x.paths)).size,
    by_mechanical:count(detailed,x=>x.mechanical_status), path_classes:count(detailed,x=>x.path_class),
    pending_semantic:detailed.length}, detailed};
}

import { execFileSync } from "node:child_process";
const paths={"repo":"aivibeflow/LLMLang","prev":"8e528602d153749f4dbbef903b4cd4093022d388","base":"153976c60f209f761da543f3a8b7e3e3760287f9","rt":"research/research-management/RT-00/","frozen":"075f2166ff03b72d52c67579c9cfebe703611913","branch":"research/rt00-adjacency-batch","dir":"research/research-management/RT-00/ADJACENCY-RESIDUAL-BATCH-01"};
const read=(rev,p)=>execFileSync("git",["show",rev+":"+p],{encoding:"utf8",maxBuffer:64*1024*1024});
const json=(rev,p)=>JSON.parse(read(rev,p));
const jsonl=(rev,p)=>read(rev,p).trim().split("\n").map(JSON.parse);
const prior=json(paths.prev,paths.rt+"RT12-ADJACENCY-01/evidence.json");
const predecessor=json(paths.base,paths.rt+"RT05-ADJACENCY-01/evidence.json");
const pairs=jsonl(paths.frozen,paths.rt+"SUPERSESSION-CONTRADICTION-01/pairs.jsonl");
const occurrences=jsonl(paths.frozen,paths.rt+"SUPERSESSION-CONTRADICTION-01/occurrences.jsonl");
const files=[...new Set(prior.remaining.flatMap(n=>pairs[n-1].paths))];
const live=Object.fromEntries(files.map(path=>[path,{sha:execFileSync("git",["rev-parse",paths.base+":"+path],{encoding:"utf8"}).trim()}]));
console.log(JSON.stringify(audit(prior,predecessor,pairs,occurrences,live,prior.frozen_cue_commit),null,2));
