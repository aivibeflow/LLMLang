"use strict";

const fs = require("node:fs");
const path = require("node:path");
const [directory, caseFile] = process.argv.slice(2);
const api = require(path.resolve(directory, "node_modules/js-tiktoken/dist/index.cjs"));
const encoding = api.getEncoding("o200k_base");
const regular = Object.fromEntries([...encoding.textMap].map(([id, raw]) => [id, Buffer.from(raw).toString("base64")]));
const rows = JSON.parse(fs.readFileSync(caseFile));
const tokenPaths = rows.map(text => {
  const ids = encoding.encode(text, [], []);
  if (encoding.decode(ids) !== text) throw new Error("tokenizer round trip failed");
  return ids;
});
console.log(JSON.stringify({regular, special: encoding.specialTokens, tokenPaths}));
