"""Record public acquisition and local execution capabilities for the remaining live trials."""

from ctypes import CDLL, get_errno
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import shutil
import subprocess

SOURCES = {
    "hf_qwen_metadata": "https://huggingface.co/api/models/Qwen/Qwen2.5-0.5B-Instruct",
    "hf_smollm_metadata": "https://huggingface.co/api/models/HuggingFaceTB/SmolLM2-360M-Instruct",
    "ollama_qwen_metadata": "https://registry.ollama.ai/v2/library/qwen2.5-coder/manifests/0.5b",
    "control_npm_artifact": "https://registry.npmjs.org/js-tiktoken/-/js-tiktoken-1.0.21.tgz",
}


def request(url):
    """Use an unauthenticated HEAD request and distinguish link access from proxy refusal."""
    result = subprocess.run(["curl", "-sSIL", "--max-time", "12", "--output", "/dev/null",
                             "--write-out", "%{http_code}", url], capture_output=True, text=True, timeout=15)
    tunnel = re.search(r"CONNECT tunnel failed, response (\d+)", result.stderr)
    return {"url": url, "curl_exit": result.returncode,
            "http_code": int(result.stdout) if result.stdout.strip().isdigit() and int(result.stdout) else None,
            "proxy_tunnel_status": int(tunnel[1]) if tunnel else None}


def isolation():
    """Probe the supported child-isolation entry points without opening any private fixtures."""
    output = {}
    if platform.system() == "Linux" and platform.machine() == "x86_64":
        library = CDLL(None, use_errno=True)
        version = library.syscall(444, None, 0, 1)
        output["landlock_version_query"] = {"abi": version if version > 0 else None,
                                            "errno": get_errno() if version < 0 else None}
    bwrap = shutil.which("bwrap")
    if bwrap:
        attempt = subprocess.run([bwrap, "--unshare-all", "--die-with-parent", "--ro-bind", "/usr", "/usr",
                                  "--ro-bind", "/lib", "/lib", "--ro-bind-try", "/lib64", "/lib64",
                                  "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp",
                                  "--chdir", "/tmp", "--", "/usr/bin/true"],
                                 capture_output=True, text=True, timeout=15)
        output["nested_bwrap"] = {"version": subprocess.check_output([bwrap, "--version"], text=True).strip(),
                                  "exit": attempt.returncode, "diagnostic": attempt.stderr.strip()}
    return output


def devices():
    """Check only standard accelerator device entries visible to this process."""
    items = {}
    for kind, pattern in (("cuda", "nvidia[0-9]*"), ("rocm", "kfd"), ("render", "dri/renderD*")):
        items[kind] = sorted(str(p) for p in Path("/dev").glob(pattern) if p.exists())
    return items


def main():
    """Write current host-scoped observations without credentials or participant data."""
    print(json.dumps({"observed_utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
                      "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
                      "curl": subprocess.check_output(["curl", "--version"], text=True).splitlines()[0],
                      "host": {"platform": platform.system(), "machine": platform.machine(),
                               "kernel": platform.release(), "python": platform.python_version()},
                      "accelerator_devices": devices(), "isolation": isolation(),
                      "public_head": {name: request(url) for name, url in SOURCES.items()}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
