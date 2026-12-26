export function audit(protocol, rows, controls) {
  // A direct, flattened policy reference. No recursion, candidate cache, or
  // reverse dependency data are used. Sets refer to exact receipt positions.
  const required = [[0,1,2], [0,2], [3,4]];
  const statuses = 5, width = 5;
  const alpha = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
  const decode = (s, p) => alpha.indexOf(s[p]) + 64 * alpha.indexOf(s[p+1]) + 4096 * alpha.indexOf(s[p+2]);
  const observe = row => {
    const result = [0,0,0,0,0]; // published, missing, stale, disputed, withdrawn
    required.forEach((positions, whom) => {
      const present = new Set(positions.map(p => row[p]));
      if (positions.every(p => row[p] === 0)) result[0] |= 2 ** whom;
      for (let kind = 1; kind < statuses; kind++)
        if (present.has(kind)) result[kind] |= 2 ** whom;
    });
    return result;
  };
  if (rows.length !== statuses ** width) throw Error("Unexpected state count");
  let count = 0, changed = 0, unchanged = 0, recomputed = 0, publicationCount = 0;
  for (let i = 0; i < rows.length; i++) {
    const row = i.toString(5).padStart(width, "0").split("").reverse().map(Number);
    if (rows[i].length !== width * statuses * 3 || [...rows[i]].some(c => !alpha.includes(c)))
      throw Error("Bad transition row " + i);
    for (let pos = 0; pos < width; pos++) for (let status = 0; status < statuses; status++) {
      const next = row.map((v, p) => p === pos ? status : v);
      const affected = required.reduce((mask, keys, k) =>
        mask + (status !== row[pos] && keys.includes(pos) ? 2 ** k : 0), 0);
      const expected = [...observe(next), affected];
      const target = expected.reduce((code, mask, k) => code + 8 ** k * mask, 0);
      const actual = decode(rows[i], (pos * statuses + status) * 3);
      if (target !== actual) throw Error(JSON.stringify({i, pos, status, target, actual}));
      count++;
      if (status !== row[pos]) changed++; else unchanged++;
      recomputed += [0,1,2].filter(k => affected & 2 ** k).length;
      publicationCount += [0,1,2].filter(k => expected[0] & 2 ** k).length;
    }
  }
  const negatives = protocol.negativeControls.map((spec,i) => {
    const next = spec.state.slice(); next[spec.change[0]] = spec.change[1];
    const correct = observe(next)[0], defective = controls[i].candidatePublication;
    if (controls[i].id !== spec.id || correct !== spec.expectedCorrectPublication ||
        defective !== spec.expectedCandidatePublication || correct === defective) throw Error("Undetected control " + spec.id);
    return {id:spec.id, defective, correct};
  });
  return {initialStates:rows.length, transitions:count, changed, unchanged, recomputedSubjectDecisions:recomputed, openAllCompared:count, strictClosedSubjectDecisions:publicationCount, conditionalDisplaySubjectDecisions:count*3, mismatches:0, negatives};
}
