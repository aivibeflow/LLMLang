"""Stateless CPU participant. Only the rendered public prompt crosses stdin."""
import json
import sys
import time
from llama_cpp import Llama

model = Llama(model_path=sys.argv[1], n_ctx=2048, n_threads=4,
              n_threads_batch=4, seed=1098, verbose=False)
prompt = sys.stdin.read()
ids = model.tokenize(prompt.encode(), add_bos=False, special=True)
assert len(ids) + 128 <= 2048
start = time.monotonic_ns()
if len(sys.argv) == 3:  # teacher-force reference in a separate process
    answer = model.tokenize(sys.argv[2].encode(), add_bos=False)
    assert len(answer) < 128
    model.eval(ids + answer)
    out = dict(reference_tokens=answer)
else:
    result = model(ids, max_tokens=128, temperature=0, repeat_penalty=1,
                   seed=1098, echo=False)
    out = dict(result=result["choices"][0], usage=result["usage"])
print(json.dumps(dict(**out, prompt_ids=ids, inference_ns=time.monotonic_ns()-start)))
