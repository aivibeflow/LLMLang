const fs = require("node:fs");
const path = require("node:path");
const root = process.argv[2];
const { getEncoding } = require(path.join(root, "node_modules/js-tiktoken"));
const names = ["cl100k_base", "o200k_base"];
const encodings = names.map(name => getEncoding(name));
const source = JSON.parse(fs.readFileSync(0, "utf8"));
const sizes = source.map(message => encodings.map(encoding => {
  const tokens = encoding.encode(message, [], []);
  if (encoding.decode(tokens) !== message) throw new Error("tokenizer round-trip mismatch");
  return tokens.length;
}));
process.stdout.write(JSON.stringify(sizes));
