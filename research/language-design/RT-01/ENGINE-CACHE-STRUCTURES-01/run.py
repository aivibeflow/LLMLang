#!/usr/bin/env python3
"""Replay exact upstream cache methods against an independent token-prefix oracle."""

from abc import ABC, abstractmethod
from array import array
import argparse
import ast
from collections import defaultdict
from dataclasses import astuple, dataclass
import dataclasses
import gzip
from hashlib import sha256
import heapq
import itertools
import json
import logging
from pathlib import Path
import platform
import sys
import time
from types import MappingProxyType, SimpleNamespace
from typing import NamedTuple, NewType, Union

SGLANG = "40fa10022ceab0c782dd59ce956b70551fbb5c1c"
VLLM = "01efc7ef781391e744ed08c3292817a773d654e6"
SRT = "python/sglang/srt/mem_cache/"
V1 = "vllm/v1/core/"
PAGES = (1, 2, 4)


class IndexRow(tuple):
    """Represent an immutable row of KV indices for the CPU-only cache fixture."""

    def __getitem__(self, index):
        value = super().__getitem__(index)
        return IndexRow(value) if isinstance(index, slice) else value

    def clone(self):
        return IndexRow(self)


class DisabledEvents:
    """Reject an attempt to run the excluded event-output path."""

    def __init__(self, *, enabled, **_):
        assert not enabled

    def record_all_cleared(self):
        pass

    def record_store(self, _):
        pass

    def record_remove(self, _):
        pass


class DisabledMetrics:
    def update_eviction_metrics(self, *_):
        pass


class FullAttentionSpec:
    """Expose the configured single-group block length to the exact manager."""

    def __init__(self, block_size):
        self.block_size = block_size


class PrefixInterner:
    """Provide stable per-replay IDs for the upstream injectable hasher."""

    def __init__(self):
        self.keys = {}

    def __call__(self, key):
        return self.keys.setdefault(key, (len(self.keys) + 1).to_bytes(8, "big"))


class SourceSlices:
    """Compile selected upstream definitions and record the complete file hashes."""

    def __init__(self, checkout):
        self.checkout = checkout
        self.files = {}

    def load(self, relative, scope, names):
        source = (self.checkout / relative).read_bytes()
        tree = ast.parse(source, filename=relative)
        nodes = []
        for name in names:
            parent, dot, member = name.partition(".")
            node, = [n for n in tree.body if getattr(n, "name", None) == parent
                     or (isinstance(n, ast.Assign) and len(n.targets) == 1
                         and getattr(n.targets[0], "id", None) == parent)]
            if dot:
                method, = [n for n in node.body if getattr(n, "name", None) == member]
                node.body = [method]
            nodes.append(node)
        self.files[relative] = {"sha256": sha256(source).hexdigest(), "definitions": list(names)}
        future = ast.parse("from __future__ import annotations").body
        module = ast.Module(body=[*future, *nodes], type_ignores=[])
        exec(compile(module, relative, "exec"), scope)


def sglang_cache(sources):
    media = SimpleNamespace(boundaries=())
    media.slice = lambda *_: media
    scope = dict(array=array, msgspec=SimpleNamespace(UNSET=object()),
                 EMPTY_MEDIA_PREFIX=media, defaultdict=defaultdict, heapq=heapq,
                 BasePrefixCache=DisabledMetrics, CacheInitParams=SimpleNamespace,
                 KVCacheEventRecorder=DisabledEvents, torch=SimpleNamespace(
                     device=str, int64=int, empty=lambda *_a, **_kw: IndexRow()),
                 is_cp_sharded_padded=lambda: False, dataclasses=dataclasses,
                 NamedTuple=NamedTuple, MappingProxyType=MappingProxyType, ABC=ABC, abstractmethod=abstractmethod,
                 sys=sys, time=time)
    sources.load(SRT + "base_prefix_cache.py", scope, (
        "MatchPrefixParams", "InsertParams", "InsertResult", "MatchResult",
        "EvictParams", "EvictResult", "IncLockRefResult", "DecLockRefResult"))
    sources.load(SRT + "evict_policy.py", scope, ("EvictionStrategy", "LRUStrategy"))
    sources.load(SRT + "utils.py", scope, ("split_node_hash_value",))
    scope["get_eviction_strategy"] = lambda policy, config: (
        scope["LRUStrategy"]() if (policy, config) == ("lru", None) else None)
    sources.load(SRT + "radix_cache.py", scope, ("RadixKey", "TreeNode", "RadixCache"))
    return SimpleNamespace(**scope)


def vllm_cache(sources):
    interner = PrefixInterner()
    scope = dict(NewType=NewType, Union=Union, dataclass=dataclass, astuple=astuple,
                 NONE_HASH=bytes(8), defaultdict=defaultdict, itertools=itertools,
                 FullAttentionSpec=FullAttentionSpec, ChunkedLocalAttentionSpec=FullAttentionSpec,
                 SingleTypeKVCacheManager=object,
                 init_logger=logging.getLogger)
    sources.load(V1 + "kv_cache_utils.py", scope, (
        "BlockHash", "BlockHashWithGroupId", "ExternalBlockHash", "make_block_hash_with_group_id",
        "get_block_hash", "KVCacheBlock", "FreeKVCacheBlockQueue", "_gen_mm_extra_hash_keys",
        "_gen_lora_extra_hash_keys", "generate_block_hash_extra_keys", "hash_block_tokens",
        "get_request_block_hasher"))
    sources.load(V1 + "block_pool.py", scope, ("logger", "BlockPool",))
    sources.load(V1 + "single_type_kv_cache_manager.py", scope,
                 ("FullAttentionManager.find_longest_cache_hit",))
    sources.load(V1 + "kv_cache_manager.py", scope, ("KVCacheManager.get_computed_blocks",))
    scope["KVCacheBlocks"] = tuple
    scope["interner"] = interner
    return SimpleNamespace(**scope)


def sglang_fixture(sglang, page, allocator=None):
    return sglang.RadixCache(SimpleNamespace(
        page_size=page, token_to_kv_pool_allocator=allocator, req_to_token_pool=None,
        disable=False, is_eagle=False, enable_kv_cache_events=False,
        dynamo_kv_event_format=False, kv_event_lora_names=None, enable_metrics=False,
        eviction_policy="lru", eviction_policy_config=None))


def sglang_key(sglang, tokens, salt):
    return sglang.RadixKey(array("q", tokens), cache_salt=salt)


def sglang_insert(sglang, cache, tokens, salt=None):
    return cache.insert(sglang.InsertParams(
        key=sglang_key(sglang, tokens, salt), value=IndexRow(tokens)))


def sglang_lookup(sglang, cache, tokens, salt=None):
    return cache.match_prefix(sglang.MatchPrefixParams(key=sglang_key(sglang, tokens, salt)))


def vllm_request(vllm, page, tokens, salt=None, logprobs=None):
    req = SimpleNamespace(all_token_ids=tokens, num_tokens=len(tokens), block_hashes=[],
                          mm_positions=[], mm_hashes=[], lora_request=None, cache_salt=salt,
                          sampling_params=SimpleNamespace(prompt_logprobs=logprobs))
    req.block_hashes.extend(vllm.get_request_block_hasher(page, vllm.interner)(req))
    return req


def vllm_store(pool, req, page, group=0):
    blocks = pool.get_new_blocks(len(req.block_hashes))
    pool.cache_full_blocks(req, blocks, 0, len(blocks), page, group)
    return blocks


def vllm_lookup(vllm, pool, req, page, manager=True, groups=(0,)):
    def find(block_hashes, limit):
        blocks = vllm.FullAttentionManager.find_longest_cache_hit(
            block_hashes, limit, list(groups), pool, FullAttentionSpec(page), False)
        return blocks, len(blocks[0]) * page

    if not manager:
        return find(req.block_hashes, req.num_tokens)[1]
    caller = SimpleNamespace(enable_caching=True, log_stats=False,
                             create_empty_block_list=tuple,
                             coordinator=SimpleNamespace(find_longest_cache_hit=find))
    return vllm.KVCacheManager.get_computed_blocks(caller, req)[1]


def oracle(stored, query, page, same_salt, reserve_last=False):
    shared = 0
    if same_salt:
        for left, right in zip(stored, query):
            if left != right:
                break
            shared += 1
    usable = min(shared, max(0, len(query) - int(reserve_last)))
    return usable - usable % page


def matched_grid(sglang, vllm, observations_path):
    words = [word for size in range(6) for word in itertools.product((1, 2), repeat=size)]
    observed = []
    by_page = {}
    for page in PAGES:
        counts = dict(cases=0, sglang_nonzero=0, vllm_manager_nonzero=0,
                      manager_reserved_boundary=0, manager_empty_stimuli_excluded=0)
        for stored in words:
            radix = sglang_fixture(sglang, page)
            sglang_insert(sglang, radix, stored, "a")
            pool = vllm.BlockPool(8, True)
            blocks = vllm_store(pool, vllm_request(vllm, page, stored, "a"), page)
            pool.free_blocks(blocks)
            for query, salt in itertools.product(words, ("a", "b")):
                req = vllm_request(vllm, page, query, salt)
                s = sglang_lookup(sglang, radix, query, salt).device_prefix_len
                v = vllm_lookup(vllm, pool, req, page, manager=False)
                assert s == v == oracle(stored, query, page, salt == "a")
                counts["cases"] += 1
                counts["sglang_nonzero"] += s > 0
                m = None
                if query:
                    m = vllm_lookup(vllm, pool, req, page)
                    assert m == oracle(stored, query, page, salt == "a", reserve_last=True)
                    counts["vllm_manager_nonzero"] += m > 0
                    counts["manager_reserved_boundary"] += m != v
                else:
                    counts["manager_empty_stimuli_excluded"] += 1
                observed.append([page, stored, query, salt, s, v, m])
        by_page[page] = counts
    encoded = json.dumps(observed, separators=(",", ":")).encode()
    if observations_path is not None:
        observations_path.write_bytes(gzip.compress(encoded, mtime=0))
    return {"alphabet": [1, 2], "max_word_length": 5, "pages": by_page,
            "observations_sha256": sha256(encoded).hexdigest()}


def lifecycle(sglang, vllm):
    page = 2
    prefix = (1, 2)
    first = (*prefix, 3, 4)
    branch = (*prefix, 5, 6)
    freed = []
    allocator = SimpleNamespace(page_size=page, device="cpu",
                                free_segment=lambda row, *, start_pos: freed.append(
                                    [list(row), start_pos]))
    radix = sglang_fixture(sglang, page, allocator)
    assert sglang_insert(sglang, radix, first).prefix_len == 0
    hit = sglang_lookup(sglang, radix, prefix)
    assert hit.device_prefix_len == 2 and len(hit.last_device_node.children) == 1
    assert sglang_insert(sglang, radix, branch).prefix_len == 2
    assert len(hit.last_device_node.children) == 2 and radix.total_size() == 6
    assert radix.inc_lock_ref(hit.last_device_node).delta == -2
    assert radix.evict(sglang.EvictParams(num_tokens=5)).num_tokens_evicted == 4
    assert radix.protected_size() == 2 and radix.evictable_size() == 0
    assert sorted(freed) == [[[3, 4], 0], [[5, 6], 0]]
    assert sglang_lookup(sglang, radix, first).device_prefix_len == 2
    assert radix.dec_lock_ref(hit.last_device_node).delta == 2
    assert radix.evict(sglang.EvictParams(num_tokens=1)).num_tokens_evicted == 2
    assert freed[-1] == [[1, 2], 0]
    assert sglang_lookup(sglang, radix, first).device_prefix_len == 0
    sglang_insert(sglang, radix, first)
    radix.reset()
    assert sglang_lookup(sglang, radix, first).device_prefix_len == 0

    pool = vllm.BlockPool(3, True)
    request = vllm_request(vllm, page, first)
    assert vllm_lookup(vllm, pool, request, page, manager=False) == 0
    blocks = vllm_store(pool, request, page)
    assert not pool.reset_prefix_cache()
    pool.free_blocks(reversed(blocks))
    assert vllm_lookup(vllm, pool, request, page, manager=False) == 4
    assert vllm_lookup(vllm, pool, request, page) == 2
    assert vllm_lookup(vllm, pool, request, page, manager=False, groups=(0, 1)) == 0
    with_logprobs = vllm_request(vllm, page, (*first, 8), logprobs=1)
    assert vllm_lookup(vllm, pool, with_logprobs, page) == 0
    pool.touch(([blocks[0]],))
    allocated = pool.get_new_blocks(1)
    assert allocated == [blocks[1]]
    assert vllm_lookup(vllm, pool, request, page, manager=False) == 2
    pool.free_blocks([*allocated, blocks[0]])
    assert pool.reset_prefix_cache()
    assert vllm_lookup(vllm, pool, request, page, manager=False) == 0
    return {"sglang": {"split_prefix": 2, "shared_branch_slots": 6,
                       "evicted_while_prefix_locked": 4, "evicted_after_release": 2,
                       "freed_index_rows_sorted": sorted(freed), "post_reset_prefix": 0},
            "vllm": {"cold_prefix": 0, "warm_pool_prefix": 4, "warm_manager_prefix": 2,
                     "unavailable_group_prefix": 0, "prompt_logprobs_prefix": 0,
                     "reset_with_references": False, "post_eviction_prefix": 2,
                     "reset_after_release": True, "post_reset_prefix": 0}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sglang", type=Path, required=True)
    parser.add_argument("--vllm", type=Path, required=True)
    parser.add_argument("--observations", type=Path)
    args = parser.parse_args()

    logging.disable(logging.CRITICAL)
    left, right = SourceSlices(args.sglang), SourceSlices(args.vllm)
    sglang, vllm = sglang_cache(left), vllm_cache(right)
    grid = matched_grid(sglang, vllm, args.observations)
    states = lifecycle(sglang, vllm)
    print(json.dumps({"schema": "engine-cache-structures-01", "python": platform.python_version(),
                      "sglang_revision": SGLANG, "vllm_revision": VLLM,
                      "sglang_sources": left.files, "vllm_sources": right.files,
                      "matched_grid": grid, "lifecycle": states}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
