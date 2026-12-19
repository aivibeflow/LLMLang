import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(resolve(process.argv[2], 'package.json'));
const Ajv = require('ajv/dist/2020').default;
const addFormats = require('ajv-formats').default;
const { schema, mutations, cases, missingName } = JSON.parse(readFileSync(0, 'utf8'));

function engine(enforceFormats) {
    const validator = new Ajv({ strict: false, validateFormats: enforceFormats });
    if (enforceFormats) addFormats(validator);
    return validator;
}

const structure = engine(false);
const formats = engine(true);
for (const validator of [structure, formats]) {
    validator.addSchema(schema, 'urn:llmlang:mcp-snapshot');
}
const results = cases.map(({ name, definition, instance }) => {
    const ref = 'urn:llmlang:mcp-snapshot' + (definition ? '#/$defs/' + definition : '');
    return {
        name,
        structural: structure.getSchema(ref)(instance),
        formats: formats.getSchema(ref)(instance),
    };
});
const meta = { original: structure.validateSchema(schema) };
for (const [name, document] of Object.entries(mutations)) {
    meta[name] = structure.validateSchema(document);
}
const altered = engine(false);
altered.addSchema(mutations.name_no_longer_required, 'urn:llmlang:weaker-mcp-snapshot');
const weakerAcceptsMissingName = altered.getSchema('urn:llmlang:weaker-mcp-snapshot#/$defs/CallToolRequest')(missingName);
console.log(JSON.stringify({
    versions: {
        node: process.version,
        ajv: require('ajv/package.json').version,
        formats: require('ajv-formats/package.json').version,
    },
    meta,
    results,
    weakerAcceptsMissingName,
}));
