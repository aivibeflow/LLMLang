export function run(protocol) {
  const {roles, requires, subjects} = protocol.topology;
  const roots = Object.keys(subjects);
  const n = protocol.states.length;
  const reverse = Object.fromEntries([...roles, ...roots].map(k => [k, []]));
  for (const [parent, children] of Object.entries({...requires, ...subjects}))
    for (const child of children) reverse[child].push(parent);
  const reach = (root, backlinks) => {
    const visited = new Set(), todo = [root];
    while (todo.length) {
      const key = todo.pop();
      if (!visited.has(key)) { visited.add(key); todo.push(...backlinks[key]); }
    }
    return visited;
  };
  const closure = (key, row, cache) => {
    if (cache.has(key)) return cache.get(key);
    const role = roles.indexOf(key), status = role < 0 ? 0 : row[role];
    let flags = status ? 1 << (status - 1) : 0;
    for (const child of (requires[key] || subjects[key]))
      flags |= closure(child, row, cache);
    cache.set(key, flags);
    return flags;
  };
  const encode = (cache, touched) => {
    let result = 0;
    roots.forEach((key, i) => {
      const flags = cache.get(key);
      if (!flags) result |= 1 << i;
      for (let flag = 0; flag < 4; flag++)
        if (flags & 1 << flag) result |= 1 << ((flag + 1) * 3 + i);
      if (touched.has(key)) result |= 1 << (15 + i);
    });
    return result;
  };
  const baseline = row => {
    const out = new Map();
    roots.forEach(root => closure(root, row, out));
    return out;
  };
  const step = (original, saved, role, state, backlinks = reverse) => {
    const next = original.slice(), cache = new Map(saved);
    const affected = next[role] === state ? new Set() : reach(roles[role], backlinks);
    next[role] = state;
    for (const key of affected) cache.delete(key);
    roots.forEach(root => closure(root, next, cache));
    return encode(cache, affected);
  };
  const alpha = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
  const output = [];
  for (let id = 0; id < n ** roles.length; id++) {
    const row = roles.map((_, i) => Math.floor(id / n ** i) % n);
    const cached = baseline(row);
    let line = "";
    roles.forEach((_, i) => {
      for (let status = 0; status < n; status++) {
        const code = step(row, cached, i, status);
        line += alpha[code & 63] + alpha[(code >> 6) & 63] + alpha[code >> 12];
      }
    });
    output.push(line);
  }
  const defective = Object.fromEntries(Object.entries(reverse).map(([k, parents]) => [k, parents.slice()]));
  defective.shared = defective.shared.filter(k => k !== "first");
  const initial = [0,0,0,0,0], clean = baseline(initial);
  const altered = initial.slice();
  altered[1] = 2;
  const aliased = altered.map((status, index) => index === 1 ? altered[0] : status);
  const controls = [
    {id:"missing-shared-reverse-edge", candidatePublication:step(initial, clean, 2, 4, defective) & 7},
    {id:"collapse-exact-scopes", candidatePublication:encode(baseline(aliased), new Set()) & 7},
  ];
  return {rows:output, controls};
}
