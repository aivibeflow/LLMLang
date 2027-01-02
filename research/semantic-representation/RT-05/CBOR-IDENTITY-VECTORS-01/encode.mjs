// Independent deterministic CBOR writer for the declared tuple-array profile.
import { createHash } from "node:crypto";
import readline from "node:readline";

const HEADER = "llmlang.identity-cbor/1";
const U64_MAX = (1n << 64n) - 1n;

function definite(major, argument) {
  if (argument < 24n) return Buffer.from([major * 32 + Number(argument)]);
  const width = argument <= 255n ? 1 : argument <= 65535n ? 2 : argument <= 4294967295n ? 4 : 8;
  const prefix = { 1: 24, 2: 25, 4: 26, 8: 27 }[width];
  const buffer = Buffer.alloc(1 + width);
  buffer[0] = major * 32 + prefix;
  for (let offset = width; offset > 0; --offset) {
    buffer[offset] = Number(argument & 255n);
    argument >>= 8n;
  }
  return buffer;
}

function integer(value) {
  const magnitude = value < 0n ? -1n - value : value;
  if (magnitude <= U64_MAX) return definite(value < 0n ? 1 : 0, magnitude);
  let hex = magnitude.toString(16);
  if (hex.length % 2) hex = "0" + hex;
  const bytes = Buffer.from(hex, "hex");
  return Buffer.concat([definite(6, value < 0n ? 3n : 2n), definite(2, BigInt(bytes.length)), bytes]);
}

function cbor(value) {
  if (typeof value === "bigint") return integer(value);
  if (typeof value === "boolean") return Buffer.from([value ? 0xf5 : 0xf4]);
  if (typeof value === "string" && value.isWellFormed()) {
    const bytes = Buffer.from(value, "utf8");
    return Buffer.concat([definite(3, BigInt(bytes.length)), bytes]);
  }
  if (Array.isArray(value)) {
    return Buffer.concat([definite(4, BigInt(value.length)), ...value.map(cbor)]);
  }
  throw new TypeError("outside deterministic tuple profile");
}

function useIntegers([kind, value]) {
  if (kind === "int") return [kind, BigInt(value)];
  if (kind === "list") return [kind, value.map(useIntegers)];
  if (kind === "map") return [kind, value.map(([key, item]) => [key, useIntegers(item)])];
  return [kind, value];
}

for await (const line of readline.createInterface({ input: process.stdin, crlfDelay: Infinity })) {
  const [domain, normalized] = JSON.parse(line);
  const bytes = cbor([HEADER, domain, useIntegers(normalized)]);
  console.log(JSON.stringify({
    hex: bytes.toString("hex"),
    sha256: createHash("sha256").update(bytes).digest("hex"),
    sha512: createHash("sha512").update(bytes).digest("hex"),
  }));
}
