"""Check concrete x64 capabilities and pinned CPU engine route metadata."""

import argparse
import ast
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import ssl
import subprocess
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen

HERE = Path(__file__).resolve().parent
POLICY = json.loads((HERE / "protocol.json").read_bytes())
PUBLIC_ORIGIN = "https://public.ecr.aws"
REPOSITORY = "q9t5s3a7/vllm-cpu-release-repo"
VERSION = "v0.10.2"
ACCEPT = ", ".join((
    "application/vnd.oci.image.index.v1+json", "application/vnd.oci.image.manifest.v1+json",
    "application/vnd.docker.distribution.manifest.list.v2+json", "application/vnd.docker.distribution.manifest.v2+json",
))
FEATURES = {
    "avx512f": ("leaf7", 1, 16),
    "avx512_vnni": ("leaf7", 2, 11),
    "avx512_bf16": ("leaf7_1", 0, 5),
    "amx_bf16": ("leaf7", 3, 22),
    "amx_tile": ("leaf7", 3, 24),
    "amx_int8": ("leaf7", 3, 25),
}


def digest(data):
    return sha256(data).hexdigest()


def source(cache, tree, path):
    contents = (cache / tree / path).read_bytes()
    assert digest(contents) == POLICY["pinned_files"][tree][path], path
    return contents.decode()


def host_matrix():
    """Compare a native CPUID query with each allowed Linux CPU's feature list."""
    assert platform.machine() == "x86_64"
    cpuinfo = Path("/proc/cpuinfo").read_text()
    allowed = sorted(os.sched_getaffinity(0))
    feature_lists = {}
    for row in cpuinfo.split("\n\n"):
        fields = {key.strip(): value.strip() for key, value in
                  (line.split(":", 1) for line in row.splitlines() if ":" in line)}
        if "processor" in fields:
            feature_lists[int(fields["processor"])] = fields["flags"].split()
    assert set(allowed) <= feature_lists.keys()
    rows = []
    with TemporaryDirectory(prefix="llmlang-cpu-probe-") as scratch:
        exe = Path(scratch) / "cpuid"
        subprocess.run(["gcc", "-std=c11", "-O2", "-Wall", "-Werror", HERE / "cpuid.c", "-o", exe], check=True)
        for cpu in allowed:
            native = json.loads(subprocess.check_output(["taskset", "-c", str(cpu), exe]))
            linux = {name: name in feature_lists[cpu] for name in FEATURES}
            flags = {name: bool(native.get(leaf, [0] * 4)[word] & (1 << bit))
                     for name, (leaf, word, bit) in FEATURES.items()}
            assert flags == linux, (cpu, flags, linux)
            rows.append({"cpu": cpu, "native": native, "projected": flags, "linux_reported": linux})
    selected = {name: all(row["projected"][name] for row in rows) for name in FEATURES}
    independent = {name: all(name in feature_lists[cpu] for cpu in allowed) for name in FEATURES}
    assert selected == independent
    for name in FEATURES:
        altered = selected | {name: not selected[name]}
        assert altered != independent
    return {"machine": platform.machine(), "per_cpu": rows, "common": selected,
            "wrong_feature_claims_rejected": len(FEATURES)}


def sglang_routes(cache):
    """Keep the pinned dispatch code and declare only its observed route."""
    tree = "sglang-40fa"
    path = "python/sglang/srt/arg_groups/platform_hook.py"
    text = source(cache, tree, path)
    [hook] = [node for node in ast.parse(text).body if getattr(node, "name", None) == "handle_cpu_backends"]
    def resolve(obj, actor, **resolved):
        assert actor == "_handle_cpu_backends"
        for name, choice in resolved.items():
            setattr(obj, name, choice)
    routes = {}
    for case, is_arm, initial, dev in (
        ("x64-default", False, None, "cpu"),
        ("x64-explicit", False, "torch_native", "cpu"),
        ("arm64-fixture", True, None, "cpu"),
        ("device-control", False, None, "cuda"),
    ):
        env = {"Any": object, "resolving_view": lambda cfg: cfg, "declare_resolution": resolve,
               "is_host_cpu_arm64": lambda: is_arm}
        exec(compile(ast.Module(body=[hook], type_ignores=[]), path, "exec"), env)
        cfg = SimpleNamespace(device=dev, attention_backend=initial, sampling_backend=None)
        env["handle_cpu_backends"](cfg)
        routes[case] = vars(cfg)
    assert [cfg["attention_backend"] for cfg in routes.values()] == ["intel_amx", "torch_native", "torch_native", None]
    backend = source(cache, tree, "python/sglang/srt/layers/attention/attention_registry.py")
    assert all(f'@register_attention_backend("{tag}")' in backend for tag in ("intel_amx", "torch_native"))
    features = source(cache, tree, "python/sglang/srt/utils/device.py")
    assert "return is_amx_tile_supported and _is_intel_amx_backend_available()" in features
    return routes


def public_release(directory):
    """Read public OCI metadata while keeping the temporary bearer out of receipts."""
    directory.mkdir(parents=True, exist_ok=True)
    context = ssl.create_default_context()
    def read(path, headers=None):
        forwarded = dict(headers or {})
        authorization = forwarded.pop("Authorization", None)
        request = Request(PUBLIC_ORIGIN + path, headers=forwarded)
        if authorization is not None:
            request.add_unredirected_header("Authorization", authorization)
        with urlopen(request, context=context, timeout=20) as response:
            data = response.read(1 << 20)
            assert len(data) < (1 << 20)
            return data, response.headers
    def capture(path, name, headers, expected=None):
        data, fields = read(path, headers)
        got = "sha256:" + digest(data)
        advertised = fields.get("Docker-Content-Digest")
        assert not advertised or got == advertised
        assert not expected or expected == got
        (directory / name).write_bytes(data)
        return json.loads(data), got
    prereq = urlencode({"service": "public.ecr.aws", "scope": f"repository:{REPOSITORY}:pull"})
    try:
        token = json.loads(read("/token/?" + prereq)[0])["token"]
        headers = {"Authorization": "Bearer " + token, "Accept": ACCEPT}
        endpoint = f"/v2/{REPOSITORY}"
        manifest, tag_digest = capture(f"{endpoint}/manifests/{VERSION}", "tag.json", headers)
        if "manifests" in manifest:
            [entry] = [m for m in manifest["manifests"]
                       if (m.get("platform", {}).get("os"), m.get("platform", {}).get("architecture")) == ("linux", "amd64")]
            manifest, exact_digest = capture(f"{endpoint}/manifests/{entry['digest']}", "amd64-manifest.json", headers,
                                              entry["digest"])
            assert (directory / "amd64-manifest.json").stat().st_size == entry["size"]
        else:
            exact_digest = tag_digest
        config_digest = manifest["config"]["digest"]
        config, _ = capture(f"{endpoint}/blobs/{config_digest}", "config.json", headers, config_digest)
        assert (directory / "config.json").stat().st_size == manifest["config"]["size"]
        assert (config["os"], config["architecture"]) == ("linux", "amd64")
        labels = config.get("config", {}).get("Labels") or {}
        return {"status": "retrieved", "tag": VERSION, "tag_digest": tag_digest, "manifest": exact_digest,
                "config": config_digest, "compressed_layer_bytes": sum(layer["size"] for layer in manifest["layers"]),
                "labels": {name: labels[name] for name in ("org.opencontainers.image.revision",
                                                          "org.opencontainers.image.version") if name in labels}}
    except HTTPError as error:
        return {"status": "http-error", "tag": VERSION, "code": error.code}
    except URLError as error:
        return {"status": "transport-unavailable", "tag": VERSION, "error_type": type(error.reason).__name__}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--metadata", type=Path, required=True)
    args = parser.parse_args()
    for tree, paths in POLICY["pinned_files"].items():
        for path in paths:
            source(args.sources, tree, path)
    x86 = source(args.sources, "vllm-0.10.2", "docs/getting_started/installation/cpu/x86.inc.md")
    release = source(args.sources, "vllm-0.10.2", ".buildkite/release-pipeline.yaml")
    cli = source(args.sources, "vllm-0.10.2", "vllm/platforms/cpu.py")
    container_flags = sorted(set(re.findall(r"VLLM_CPU_AVX512[A-Z0-9]+=(?:true|false)", release)))
    assert container_flags == ["VLLM_CPU_AVX512BF16=true", "VLLM_CPU_AVX512VNNI=true"]
    assert "avx512_bf16" in x86 and "Illegal instruction" in x86
    assert 'or cache_config.enable_prefix_caching)' in cli and 'cache_config.cache_dtype != "auto"' in cli
    result = {"id": POLICY["id"], "host": host_matrix(), "sglang_dispatch_projection": sglang_routes(args.sources),
              "vllm_declared_release_features": container_flags,
              "vllm_fp8_prefix_incompatible_in_pinned_cpu_check": True, "release_artifact": public_release(args.metadata)}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
