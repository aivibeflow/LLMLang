import { readFileSync } from 'node:fs';
import { once } from 'node:events';
import { isMainThread, parentPort, Worker, workerData } from 'node:worker_threads';

const { shared_memory: layout } = JSON.parse(readFileSync(new URL('./protocol.json', import.meta.url)));
const memoryOptions = { initial: layout.wasm_pages, maximum: layout.wasm_pages };

function bind(module, memory, stackTop) {
  const exports = new WebAssembly.Instance(module, { env: { memory } }).exports;
  exports.__stack_pointer.value = stackTop;
  if (exports.__stack_pointer.value !== stackTop) {
    throw new Error('private stack placement failed');
  }
  return exports;
}

if (isMainThread) {
  const module = new WebAssembly.Module(readFileSync(process.argv[2]));
  const imports = WebAssembly.Module.imports(module);
  if (JSON.stringify(imports) !== '[{"module":"env","name":"memory","kind":"memory"}]') {
    throw new Error('unexpected Wasm imports');
  }
  if (process.argv[3] === 'unshared') {
    try {
      bind(module, new WebAssembly.Memory(memoryOptions), layout.stack_tops[0]);
      throw new Error('unshared memory accepted');
    } catch (error) {
      if (!(error instanceof WebAssembly.LinkError) || !/shared state/.test(error.message)) {
        throw error;
      }
      console.log('unshared LinkError');
    }
  } else {
    const memory = new WebAssembly.Memory({ ...memoryOptions, shared: true });
    const gate = new Int32Array(memory.buffer, layout.gate_byte, 1);
    const host = bind(module, memory, layout.stack_tops[0]);
    const slotWords = new Uint32Array(memory.buffer, layout.slot_byte, 2);
    const peers = Array.from({ length: 2 }, (_, index) => new Worker(new URL(import.meta.url), {
      workerData: { module, memory, stackTop: layout.stack_tops[index + 1] },
    }));

    async function request(peer, operation, args) {
      const result = once(peer, 'message');
      peer.postMessage({ operation, args });
      return (await result)[0];
    }

    const commands = readFileSync(0, 'utf8').trim().split('\n');
    try {
      for (const line of commands) {
        const [operation, ...words] = line.split(' ');
        const args = words.map(Number);
        if (operation === 'reset') {
          host.reset(layout.slot_byte);
          console.log('reset');
        } else if (operation === 'snap') {
          console.log('snap', Atomics.load(slotWords, 0), Atomics.load(slotWords, 1));
        } else if (operation === 'put' || operation === 'take') {
          const peer = peers[operation === 'put' ? 0 : 1];
          console.log(operation, await request(peer, operation, args));
        } else if (operation === 'race') {
          Atomics.store(gate, 0, 0);
          const [token, payload, polls] = args;
          const ready = Promise.all([request(peers[0], 'race-produce', [token, payload, 1]),
                                     request(peers[1], 'race-consume', [token, polls])]);
          if ((await ready).some((value) => value !== 'ready')) {
            throw new Error('worker start gate mismatch');
          }
          const results = peers.map((peer) => once(peer, 'message'));
          Atomics.store(gate, 0, 1);
          Atomics.notify(gate, 0, 2);
          console.log('race', ...((await Promise.all(results)).map(([value]) => value)));
        } else {
          throw new Error(`unknown operation ${operation}`);
        }
      }
    } finally {
      await Promise.all(peers.map((peer) => peer.terminate()));
    }
  }
} else {
  const wasm = bind(workerData.module, workerData.memory, workerData.stackTop);
  const gate = new Int32Array(workerData.memory.buffer, layout.gate_byte, 1);
  parentPort.on('message', ({ operation, args }) => {
    if (operation.startsWith('race-')) {
      parentPort.postMessage('ready');
      Atomics.wait(gate, 0, 0);
    }
    if (operation === 'put' || operation === 'race-produce') {
      parentPort.postMessage(wasm.put(layout.slot_byte, ...args));
    } else if (operation === 'take' || operation === 'race-consume') {
      const [token, polls = 1] = args;
      let result = 0;
      for (let i = 0; i < polls && result === 0; ++i) {
        result = wasm.take(layout.slot_byte, token);
      }
      parentPort.postMessage(result);
    } else {
      throw new Error(`unknown peer operation ${operation}`);
    }
  });
}
