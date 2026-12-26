"use strict";

const fs = require("node:fs");
const path = require("node:path");
const [toolRoot, input] = process.argv.slice(2);
const pkg = path.resolve(toolRoot, "node_modules", "js-tiktoken");
const {getEncoding} = require(path.join(pkg, "dist", "index.cjs"));
const tok = getEncoding("o200k_base");
const rows = JSON.parse(fs.readFileSync(input));
const vocab = [...tok.textMap.entries()]
  .sort(([a], [b]) => a - b)
  .map(([id, bytes]) => [id, Buffer.from(bytes).toString("base64")]);
const tokens = rows.map(text => {
  const ids = tok.encode(text, [], []);
  if (tok.decode(ids) !== text) throw new Error("tokenizer round trip failed");
  return ids;
});
console.log(JSON.stringify({eos: tok.specialTokens["<|endoftext|>"], vocab, tokens}));
