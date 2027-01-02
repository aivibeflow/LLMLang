import fs from 'node:fs';

const [binary, fixture, grantText, countText, roText, capText, omitText, omitImport] = process.argv.slice(2);
const grantId = 7;
const handleId = 31;
const results = {events: []};
let descriptor = null;
let active = false;
let instance;

function osError(error) {
    const codes = {EACCES: 13, EBADF: 9, ENOENT: 2};
    if (!Object.hasOwn(codes, error.code)) {
        throw error;
    }
    return -codes[error.code];
}

const lease = {
    // The host retains the sole authorized pathname. A Wasm input is only a grant number.
    acquire(grant) {
        let result = -13;
        if (grant === grantId && descriptor === null) {
            try {
                descriptor = fs.openSync(fixture, Number(roText) ? 'r' : fs.constants.O_WRONLY);
                result = handleId;
                active = true;
            } catch (error) {
                result = osError(error);
            }
        }
        results.events.push(['acquire', grant, result]);
        return result;
    },
    // Read initialized guest bytes within linear memory and write through the selected grant.
    write(handle, address, length) {
        const memory = instance.exports.memory.buffer;
        const offset = address >>> 0;
        if (length < 0 || length > 3 || offset > memory.byteLength - length) {
            return -22;
        }
        const data = Buffer.from(memory, offset, length);
        const requested = Math.min(length, Number(capText));
        let result = -9;
        if (active && handle === handleId) {
            try {
                result = fs.writeSync(descriptor, data, 0, requested, null);
            } catch (error) {
                result = osError(error);
            }
        }
        results.events.push(['write', length, requested, result, data.toString('hex')]);
        return result;
    },
    // Retire the host's exact recorded FD, without exposing it as a Wasm capability.
    close(handle) {
        let result = -9;
        if (active && handle === handleId) {
            try {
                fs.closeSync(descriptor);
                active = false;
                result = 0;
            } catch (error) {
                result = osError(error);
            }
        }
        results.events.push(['close', handle, result]);
        return result;
    },
};

const module = new WebAssembly.Module(fs.readFileSync(binary));
const imports = WebAssembly.Module.imports(module)
    .map(({module, name, kind}) => [module, name, kind].join(':')).sort();
const expectedImports = ['acquire', 'close', 'write'].map(
    (call) => ['llmlang_lease', call, 'function'].join(':'));
if (JSON.stringify(imports) !== JSON.stringify(expectedImports)) {
    throw new Error('Wasm import set differs from the declared lease provider');
}
if (omitImport === 'omit-close') {
    delete lease.close;
}
try {
    instance = new WebAssembly.Instance(module, {llmlang_lease: lease});
} catch (error) {
    if (omitImport !== 'omit-close' || !(error instanceof WebAssembly.LinkError)
        || !error.message.includes('close') || results.events.length !== 0) {
        throw error;
    }
    console.log(JSON.stringify({link_error: error.name, missing: 'llmlang_lease.close', events: []}));
    process.exit(0);
}
if (omitImport === 'omit-close') {
    throw new Error('Module unexpectedly instantiated with a missing import');
}
const exported = Object.keys(instance.exports).sort();
if (JSON.stringify(exported) !== JSON.stringify(['memory', 'transfer'])) {
    throw new Error('Unexpected Wasm export set');
}
results.status = instance.exports.transfer(BigInt(countText), Number(grantText), Number(omitText));
results.probe = null;
if (descriptor !== null) {
    try {
        fs.fstatSync(descriptor);
        results.probe = 0;
    } catch (error) {
        results.probe = osError(error);
    }
    if (results.probe === 0) {
        fs.closeSync(descriptor);
    }
}
console.log(JSON.stringify(results));
