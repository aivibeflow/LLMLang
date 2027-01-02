"""Exercise stock Git smart HTTP across real fixture credentials and gateway restart."""

import argparse
import asyncio
from base64 import b64encode
from contextlib import contextmanager
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
from pathlib import Path
import secrets
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread
from urllib.error import HTTPError
from urllib.parse import parse_qs, urlsplit
from urllib.request import Request, urlopen

BASE = "ad8b3581"
RT = Path("research/toolchain-and-collaboration/RT-19")
TRACKED = RT / "TRACKED-IMPORT-RESTART-01"
BRANCH = "refs/heads/main"
RECEIPT = "refs/llmlang/receipts/fixture"
GIT_ENV = {"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull, "GIT_TERMINAL_PROMPT": "0",
           "LC_ALL": "C", "no_proxy": "127.0.0.1"}


def auth(name, password):
    return "Basic " + b64encode(f"{name}:{password}".encode()).decode()


@contextmanager
def gateway(root, accounts, *, lose_publisher_reply=False):
    """Use HTTP only as a loopback authorization and CGI transport for stock Git."""
    credentials = {name: auth(name, secret) for name, secret in accounts.items()}
    journal = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format, *args):
            pass

        def request(self):
            route = urlsplit(self.path)
            endpoint = route.path.removeprefix("/remote.git/")
            role = next((name for name, value in credentials.items()
                         if secrets.compare_digest(self.headers.get("Authorization", ""), value)), None)
            if role is None:
                self.send_response(401)
                self.send_header("WWW-Authenticate", 'Basic realm="RT-19 fixture"')
                self.end_headers()
                return
            if not route.path.startswith("/remote.git/") or endpoint not in (
                "info/refs", "git-receive-pack", "git-upload-pack"
            ):
                self.send_error(404)
                return
            push = endpoint == "git-receive-pack" or parse_qs(route.query).get("service") == ["git-receive-pack"]
            if push and role == "observer":
                self.send_error(403)
                return
            size = int(self.headers.get("Content-Length", 0))
            assert 0 <= size <= 1048576
            cgi = dict(GIT_ENV, PATH=os.environ["PATH"], GIT_PROJECT_ROOT=str(root), GIT_HTTP_EXPORT_ALL="1",
                       PATH_INFO=route.path, QUERY_STRING=route.query, REMOTE_USER=role, REQUEST_METHOD=self.command,
                       CONTENT_TYPE=self.headers.get("Content-Type", ""), CONTENT_LENGTH=str(size),
                       HTTP_GIT_PROTOCOL=self.headers.get("Git-Protocol", ""))
            backend = subprocess.run(["git", "http-backend"], env=cgi, input=self.rfile.read(size),
                                     capture_output=True, check=True, timeout=30)
            headers, body = backend.stdout.split(b"\r\n\r\n", 1)
            if lose_publisher_reply and role == "publisher" and endpoint == "git-receive-pack":
                journal.append({"role": role, "event": "stock receive-pack returned before TCP close",
                                "backend_exit": backend.returncode, "sent_response_bytes": 0})
                self.close_connection = True
                return
            fields = [line.decode().split(":", 1) for line in headers.split(b"\r\n")]
            code = next((int(value.split()[0]) for key, value in fields if key.lower() == "status"), 200)
            self.send_response(code)
            for key, value in fields:
                if key.lower() not in ("status", "content-length"):
                    self.send_header(key, value.strip())
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        do_GET = request
        do_POST = request

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as service:
        thread = Thread(target=service.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{service.server_port}/remote.git", journal
        finally:
            service.shutdown()
            thread.join()


def run_git(repo, arguments, identity=None, *, check=True):
    """Use separate ordinary Git HTTP credentials without archiving header values."""
    env = os.environ | GIT_ENV
    if identity is not None:
        env.update({"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "http.extraHeader",
                    "GIT_CONFIG_VALUE_0": "Authorization: " + auth(*identity)})
    return subprocess.run(["git", "-C", str(repo), "-c", "http.postBuffer=1048576", *arguments],
                          env=env, capture_output=True, check=check, timeout=45)


def discovery(url, role, password, service):
    """Test a normal Git discovery request under the selected fixture credential."""
    req = Request(f"{url}/info/refs?service=git-{service}-pack",
                  headers={"Authorization": auth(role, password)})
    try:
        with urlopen(req, timeout=15) as reply:
            return reply.status
    except HTTPError as error:
        return error.code


def remote_refs(repo, url, who):
    """Retrieve the real authenticated audience view of the published refs."""
    output = run_git(repo, ["ls-remote", url, BRANCH, RECEIPT], who).stdout.decode()
    return {ref: oid for oid, ref in (line.split() for line in output.splitlines())}


async def one(tracked, server, scratch, work, account, strategy, phases, bodies, releases):
    """Lose the publisher's response, advance independently and import only observed refs."""
    remote = scratch / "remote.git"
    tracked.GIT(scratch, "init", "--bare", "-q", str(remote))
    old, target, moved = (phases[name] for name in ("old", "fresh", "moved"))
    run_git(work, ["push", str(remote), f"{old}:{BRANCH}"])
    writer, mover, reader = [(name, account[name]) for name in ("publisher", "competitor", "observer")]
    with gateway(scratch, account, lose_publisher_reply=True) as (url, journal):
        assert discovery(url, *reader, "upload") == 200 and discovery(url, *reader, "receive") == 403
        assert discovery(url, *writer, "receive") == 200 and discovery(url, *mover, "receive") == 200
        disallowed = run_git(work, ["push", f"--force-with-lease={BRANCH}:{old}", url, f"{target}:{BRANCH}"], reader, check=False)
        assert disallowed.returncode != 0 and b"403" in disallowed.stderr
        assert remote_refs(work, url, reader) == {BRANCH: old}
        options = [f"--force-with-lease={BRANCH}:{old}"]
        refspecs = [f"{target}:{BRANCH}"]
        if strategy == "branch_and_receipt":
            options.extend(("--atomic", f"--force-with-lease={RECEIPT}:"))
            refspecs.append(f"{target}:{RECEIPT}")
        reply = run_git(work, ["push", *options, url, *refspecs], writer, check=False)
        assert reply.returncode != 0 and len(journal) == 1
        published = remote_refs(work, url, reader)
        intended = {BRANCH: target}
        if strategy == "branch_and_receipt":
            intended[RECEIPT] = target
        assert published == intended
        assert tracked.GIT(remote, "rev-parse", BRANCH) == target
        run_git(work, ["push", f"--force-with-lease={BRANCH}:{target}", url, f"{moved}:{BRANCH}"], mover)
        cut = journal[0]
    with gateway(scratch, {name: account[name] for name in ("competitor", "observer")}) as (url, _):
        author_denied = discovery(url, *writer, "upload")
        reader_denied = discovery(url, *reader, "receive")
        assert (author_denied, reader_denied) == (401, 403)
        final = remote_refs(work, url, reader)
        assert final == intended | {BRANCH: moved}
        observed = final.get(BRANCH if strategy == "branch" else RECEIPT)
        decision = observed if observed == target else None
        verified = {}
        token = secrets.token_urlsafe(32)
        with tracked.prior.daemon(server, scratch / "clean", "sqlite", token) as (_, address):
            async with tracked.endpoint("http", address, token) as client:
                refs = [("current", BRANCH, "old", moved)]
                if decision:
                    refs.append(("selected", RECEIPT, "fresh", decision))
                for label, ref, phase, expected in refs:
                    local = scratch / label
                    local.mkdir()
                    tracked.GIT(local, "init", "-q")
                    run_git(local, ["fetch", url, ref], reader)
                    assert tracked.GIT(local, "rev-parse", "FETCH_HEAD") == expected
                    tracked.GIT(local, "checkout", "--detach", "-q", "FETCH_HEAD")
                    verified[label] = await tracked.snapshots(client, local, releases[phase], phase, bodies)
                if not decision:
                    absent = await client.call("inspect_spg", {"snapshot_id": releases["fresh"]["consumer"]["snapshot"]}, succeeds=False)
                    assert absent["code"] == "MissingReference"
        assert remote_refs(work, url, reader) == final
    return {"reply_exit": reply.returncode, "cut": cut, "first_remote_refs": published, "final_remote_refs": final,
            "retired_publisher": author_denied, "observer_write_denied": reader_denied,
            "reader_stock_push_refused": True,
            "exact_recovered_target": decision, "fresh_catalog_imports": verified}


async def run(tracked, server, root):
    result = {}
    for seed in (37, 91):
        base = root / str(seed)
        base.mkdir()
        token = secrets.token_urlsafe(32)
        bodies, releases = tracked.BODIES[str(seed)], {}
        with tracked.prior.daemon(server, base / "publisher", "sqlite", token) as (_, address):
            async with tracked.endpoint("http", address, token) as client:
                for phase, version in tracked.VERSIONS.items():
                    releases[phase] = {
                        "dependency": await tracked.publish(client, "dependency", phase, bodies[f"dependency_{phase}"]),
                        "consumer": await tracked.publish(client, "consumer", phase, bodies[f"consumer_{phase}"], version),
                    }
        work = base / "tracked"
        commits = tracked.create_git(work, releases)
        old_tree = tracked.GIT(work, "rev-parse", f"{commits['old']}^{{tree}}")
        commits["moved"] = tracked.GIT(work, "commit-tree", old_tree, "-p", commits["fresh"], "-m", "Competing old tree")
        creds = {name: secrets.token_urlsafe(20) for name in ("publisher", "observer", "competitor")}
        observed = {}
        for strategy in ("branch", "branch_and_receipt"):
            scratch = base / strategy
            scratch.mkdir()
            observed[strategy] = await one(tracked, server, scratch, work, creds, strategy, commits, bodies, releases)
        assert observed["branch"]["exact_recovered_target"] is None
        assert observed["branch_and_receipt"]["exact_recovered_target"] == commits["fresh"]
        assert observed["branch"]["fresh_catalog_imports"]["current"] == observed["branch_and_receipt"]["fresh_catalog_imports"]["current"]
        result[seed] = {"commits": commits, "old_tree": old_tree, "strategies": observed}
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    pins = {}
    specs = RT / "TRACKED-IMPORT-RESTART-01"
    for path in (specs / "run.py", specs / "bodies.json", specs / "protocol.json",
                 RT / "PERSISTENT-MCP-WORKSPACE-RECOVERY-01/run.py",
                 RT / "TRACKED-JOINT-SYNC-01/replay-37.json.gz", Path("draft/src/server/http.rs")):
        raw = subprocess.check_output(["git", "-C", args.checkout, "show", f"{BASE}:{path}"])
        assert raw == (args.checkout / path).read_bytes()
        pins[str(path)] = sha256(raw).hexdigest()
    spec = spec_from_file_location("tracked_fixture", args.checkout / specs / "run.py")
    tracked = module_from_spec(spec)
    spec.loader.exec_module(tracked)
    server = args.server.resolve()
    assert tracked.prior.digest(server) == tracked.PROTOCOL["server_sha256"]
    with TemporaryDirectory(prefix="rt19-smart-http-") as root:
        evidence = asyncio.run(run(tracked, server, Path(root)))
    print(json.dumps({"baseline": BASE, "git": tracked.GIT(args.checkout, "--version"),
                      "pins_sha256": pins, "server": tracked.prior.digest(server), "fixtures": evidence},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
