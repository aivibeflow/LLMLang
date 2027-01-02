"""Native llama tokenizer and released LMTP model registration bridge."""
import ctypes as c
import os
from pathlib import Path
import subprocess
from time import perf_counter_ns

import numpy as np

from lmql.models.lmtp.backends.lmtp_model import LMTPModel, LMTPModelResult


NAME = "pinned-stories15m"


class Native:
    def __init__(self, directory, tools):
        lib = directory / "native.so"
        bridge = Path(__file__).with_name("bridge.c")
        subprocess.check_call(["gcc", "-std=c11", "-D_GNU_SOURCE", "-O3", "-shared", "-fPIC",
                               "-I", str(tools), str(bridge), "-lm", "-o", str(lib)])
        self.api = c.CDLL(str(lib))
        self.api.research_encode.argtypes = [c.c_char_p, c.POINTER(c.c_int)]
        self.api.research_piece.restype = c.c_char_p
        self.api.research_logits.restype = c.POINTER(c.c_float)
        self.api.research_init(os.fsencode(tools / "stories15M.bin"), os.fsencode(tools / "tokenizer.bin"))
        self.size = self.api.research_vocab_size()
        self.context = self.api.research_seq_len()
        assert (self.size, self.context) == (32000, 256)

    def encode(self, text):
        raw = text.encode()
        buffer = (c.c_int * (len(raw) + 3))()
        count = self.api.research_encode(raw, buffer)
        return list(buffer[:count])

    def piece(self, token):
        if token == 3:
            return b"\x00"
        return self.api.research_piece(-1, int(token))

    def logits(self, token, pos):
        assert 0 <= pos < self.context and 0 <= token < self.size
        pointer = self.api.research_logits(token, pos)
        return np.ctypeslib.as_array(pointer, shape=(self.size,))


class NativeTokenizer:
    def __init__(self, model):
        self.model = model
        self.name = NAME
        self.vocab_size = model.size
        self.bos_token_id = 1
        self.eos_token_id = 2
        self.bytes_can_concat = False
        self.direct = [model.piece(i) for i in range(model.size)]
        self.vocab = {p.decode("utf-8", errors="backslashreplace"): i for i, p in enumerate(self.direct)}
        self.reverse = {p: i for i, p in enumerate(self.direct)}

    def backend(self):
        return "pinned llama2.c"

    def encode(self, text):
        if not text:
            return []
        full = self.model.encode(text)
        assert full and full[0] == self.bos_token_id
        ids = full[1:]
        # Native SentencePiece prepends one dummy space to nonempty
        # standalone text. LMQL joins text fragments as continuations.
        # Strip exactly that added byte, preserving any input whitespace.
        first = self.direct[ids[0]]
        assert first.startswith(b" ")
        ids = [self.reverse[bytes([value])] for value in first[1:]] + ids[1:]
        assert b"".join(self.direct[i] for i in ids) == text.encode()
        return ids

    def __call__(self, text, add_special_tokens=False):
        return {"input_ids": ([1] if add_special_tokens else []) + self.encode(text)}

    def decode_tokens_bytes(self, ids):
        return [str(int(i)).encode("ascii") for i in ids]

    def decode(self, ids, clean_up_tokenization_spaces=False):
        return b"".join(self.direct[int(i)] for i in ids).decode("utf-8", errors="replace")

    def tokenize(self, text, asbytes=False):
        ids = self.encode(text)
        return self.decode_tokens_bytes(ids) if asbytes else [
            self.direct[i].decode("utf-8", errors="backslashreplace") for i in ids]

    def convert_token_bytes_to_ids(self, tokens):
        return [int(tok.decode("ascii")) for tok in tokens]

    def convert_tokens_to_string(self, tokens):
        return "".join(tokens)

    def convert_bytes_to_string(self, tokens):
        return self.decode(self.convert_token_bytes_to_ids(tokens))


def logs(logits):
    shifted = logits - logits.max()
    return shifted - np.log(np.exp(shifted).sum())


class LocalLMTP(LMTPModel):
    native = None
    calls = []
    attempt = 0

    def __init__(self, **kwargs):
        self.cached = []
        self.forward_steps = 0
        self.active_attempt = None

    @property
    def eos_token_id(self):
        return 2

    def model_info(self):
        return NAME

    def next_logits(self, ids):
        if self.active_attempt != self.attempt:
            self.cached = []
            self.active_attempt = self.attempt
        sequence = list(ids) if len(ids) and ids[0] == 1 else [1, *ids]
        common = 0
        for a, b in zip(sequence, self.cached):
            if a != b:
                break
            common += 1
        # If a rewrite reuses the entire prefix, forward its last
        # token explicitly to restore the associated output logits.
        start = min(common, len(sequence) - 1)
        for position in range(start, len(sequence)):
            logits = self.native.logits(sequence[position], position)
            self.forward_steps += 1
        self.cached = sequence
        return logits.copy()

    def score(self, input_ids, attention_mask, **kwargs):
        start = perf_counter_ns()
        forwards = self.forward_steps
        scores = np.zeros_like(input_ids, dtype=np.float32)
        for row, mask, answer in zip(input_ids, attention_mask, scores, strict=True):
            positions = np.flatnonzero(mask)
            for offset, pos in enumerate(positions[1:], 1):
                prev = [int(row[i]) for i in positions[:offset]]
                answer[pos] = logs(self.next_logits(prev))[row[pos]]
        self.calls.append({"kind": "score", "forward_steps": self.forward_steps - forwards,
                           "elapsed_ns": perf_counter_ns() - start})
        return scores

    def generate(self, input_ids, attention_mask, temperature, max_new_tokens, bias_tensor, streamer, **kwargs):
        assert len(input_ids) == 1 and max_new_tokens > 0
        assert temperature == 0
        forwards = self.forward_steps
        stamp = perf_counter_ns()
        output = input_ids
        scores = []
        generated = []
        prefix = list(map(int, input_ids[0][attention_mask[0].astype(bool)]))
        initial = prefix.copy()
        known_bias = bias_tensor[0] if bias_tensor is not None else {}
        for n in range(max_new_tokens):
            logits = self.next_logits(prefix)
            unrestricted = int(np.argmax(logits))
            for token, bias in known_bias.items():
                assert 0 <= int(token) < len(logits)
                logits[int(token)] += float(bias)
            chosen = int(np.argmax(logits))
            assert np.isfinite(logits[chosen])
            selected_bias = known_bias.get(chosen, 0.0)
            if known_bias:
                if max(known_bias.values()) > 0:
                    assert selected_bias > 0
                else:
                    assert selected_bias >= 0
            generated.append({"token": chosen, "plain_argmax": unrestricted, "biased_ids": len(known_bias),
                              "selected_bias": selected_bias})
            scores.append(logs(logits)[None, :])
            prefix.append(chosen)
            output = np.concatenate([output, np.array([[chosen]])], axis=-1)
            if chosen == self.eos_token_id or n + 1 == max_new_tokens:
                break
            streamer(output, scores)
        self.calls.append({"kind": "generate", "forward_steps": self.forward_steps - forwards,
                           "prefix_ids": initial, "generated": generated, "elapsed_ns": perf_counter_ns() - stamp})
        return LMTPModelResult(sequences=output, scores=scores)
