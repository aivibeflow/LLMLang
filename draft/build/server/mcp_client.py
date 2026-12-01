"""Call llmlang-server over MCP or bridge a stdio client to its HTTP daemon."""

import argparse
from contextlib import contextmanager, suppress
import json
import math
import os
import selectors
import subprocess
import sys
import time
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener


SUPPORTED_VERSIONS = ("2025-11-25", "2025-06-18")
DEFAULT_TIMEOUT = 180


class RpcError(RuntimeError):
    """A JSON-RPC error, with the original code, message, and optional data."""

    def __init__(self, error):
        super().__init__(error["message"])
        self.error = error


class StdioTransport:
    def __init__(self, process, selector):
        self._process = process
        self._selector = selector
        self._pending = bytearray()

    def _wait(self, stream, event, deadline):
        self._selector.register(stream, event)
        try:
            wait = deadline - time.monotonic()
            if wait <= 0 or not self._selector.select(wait):
                raise TimeoutError("MCP stdio deadline exceeded")
        finally:
            self._selector.unregister(stream)

    def send(self, message, deadline):
        stream = self._process.stdin
        encoded = memoryview((json.dumps(message, allow_nan=False) + "\n").encode("utf-8"))
        while encoded:
            self._wait(stream, selectors.EVENT_WRITE, deadline)
            try:
                written = os.write(stream.fileno(), encoded)
            except BlockingIOError:
                continue
            encoded = encoded[written:]

    def receive(self, deadline):
        stream = self._process.stdout
        while b"\n" not in self._pending:
            self._wait(stream, selectors.EVENT_READ, deadline)
            data = os.read(stream.fileno(), 8192)
            if not data:
                raise EOFError("MCP server closed stdout")
            self._pending.extend(data)
        line, _, self._pending = self._pending.partition(b"\n")
        return json.loads(line.decode("utf-8"))

    def exchange(self, message, deadline):
        self.send(message, deadline)
        if "id" not in message:
            return None
        while True:
            response = self.receive(deadline)
            if not isinstance(response, dict) or response.get("jsonrpc") != "2.0":
                raise ValueError("Invalid MCP response")
            if "method" not in response:
                return response
            if "id" in response:
                reply = {"jsonrpc": "2.0", "id": response["id"]}
                if response["method"] == "ping":
                    reply["result"] = {}
                else:
                    reply["error"] = {"code": -32601, "message": "Method not found"}
                self.send(reply, deadline)


class NoRedirects(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class HttpTransport:
    def __init__(self, url, token):
        parsed = urlsplit(url)
        if (parsed.scheme not in {"http", "https"} or not parsed.hostname
                or parsed.username is not None or parsed.fragment):
            raise ValueError("Expected an HTTP(S) MCP endpoint URL without credentials or fragment")
        if not token or any(not 33 <= ord(char) <= 126 for char in token):
            raise ValueError("Set LLMLANG_MCP_TOKEN to the daemon's bearer token")
        self._url = url
        self._headers = {
            "Authorization": f"Bearer {token}",
            "Accept": "application/json, text/event-stream",
        }
        self._opener = build_opener(NoRedirects())

    def _open(self, method, data, deadline):
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError("MCP HTTP deadline exceeded")
        headers = self._headers.copy()
        if data is not None:
            headers["Content-Type"] = "application/json"
        request = Request(self._url, data=data, headers=headers, method=method)
        try:
            return self._opener.open(request, timeout=remaining)
        except HTTPError as error:
            error.close()
            detail = " (session may have expired)" if error.code == 404 and "Mcp-Session-Id" in headers else ""
            raise OSError(f"MCP HTTP {error.code} {error.reason}{detail}") from None

    def exchange(self, message, deadline):
        data = json.dumps(message, allow_nan=False).encode("utf-8")
        with self._open("POST", data, deadline) as response:
            if "id" not in message and response.status == 202:
                return None
            if response.headers.get_content_type() != "application/json":
                raise ValueError("Expected a JSON response from the LLMLang daemon")
            reply = json.load(response)
            if message.get("method") == "initialize":
                session = response.headers.get("Mcp-Session-Id")
                result = reply.get("result") if isinstance(reply, dict) else None
                if isinstance(result, dict):
                    version = result.get("protocolVersion")
                    if version not in SUPPORTED_VERSIONS:
                        raise ValueError(f"Unsupported MCP protocol version: {version!r}")
                    if session:
                        self._headers["Mcp-Session-Id"] = session
                    self._headers["MCP-Protocol-Version"] = version
            return reply

    def close(self):
        if "Mcp-Session-Id" in self._headers:
            with suppress(OSError):
                self._open("DELETE", None, time.monotonic() + 2).close()


class Client:
    def __init__(self, transport, timeout):
        self._transport = transport
        self._timeout = timeout
        self._next_id = 1
        self.server = self.request(
            "initialize", protocolVersion=SUPPORTED_VERSIONS[0], capabilities={},
            clientInfo={"name": "llmlang-python", "version": "1.0.0"},
        )
        version = self.server.get("protocolVersion")
        if version not in SUPPORTED_VERSIONS:
            raise ValueError(f"Unsupported MCP protocol version: {version!r}")
        self._exchange({"method": "notifications/initialized"})

    def _exchange(self, message):
        return self._transport.exchange(
            {"jsonrpc": "2.0", **message}, time.monotonic() + self._timeout,
        )

    def request(self, method, /, **params):
        """Send an MCP request and return its complete result object."""
        request_id = self._next_id
        self._next_id += 1
        response = self._exchange({"id": request_id, "method": method, "params": params})
        if not isinstance(response, dict) or response.get("jsonrpc") != "2.0":
            raise ValueError("Invalid MCP response")
        if type(response.get("id")) is not int or response["id"] != request_id:
            raise ValueError(f"Unexpected MCP response ID: {response.get('id')!r}")
        if "error" in response:
            raise RpcError(response["error"])
        if "result" not in response:
            raise ValueError("Missing MCP response result")
        return response["result"]

    def call_tool(self, name, arguments):
        """Call a tool by its advertised name, retaining MCP content and errors."""
        return self.request("tools/call", name=name, arguments=arguments)


def validate_timeout(timeout):
    if not math.isfinite(timeout) or timeout <= 0:
        raise ValueError("Request timeout must be a positive, finite number")


@contextmanager
def connect(command, *, timeout=DEFAULT_TIMEOUT):
    """Launch a compatibility server and open an initialized stdio session."""
    validate_timeout(timeout)
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as process:
        try:
            os.set_blocking(process.stdin.fileno(), False)
            with selectors.DefaultSelector() as selector:
                yield Client(StdioTransport(process, selector), timeout)
        finally:
            process.stdin.close()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()


@contextmanager
def connect_http(url, *, token=None, timeout=DEFAULT_TIMEOUT):
    """Open an initialized session on a running LLMLang HTTP daemon."""
    validate_timeout(timeout)
    transport = HttpTransport(url, os.environ.get("LLMLANG_MCP_TOKEN") if token is None else token)
    try:
        yield Client(transport, timeout)
    finally:
        transport.close()


def bridge(url, timeout):
    validate_timeout(timeout)
    transport = HttpTransport(url, os.environ.get("LLMLANG_MCP_TOKEN"))
    try:
        for line in sys.stdin.buffer:
            try:
                message = json.loads(line.decode("utf-8"))
            except ValueError:
                reply = bridge_error(None, -32700, "Parse error")
            else:
                reply = forward(transport, message, timeout)
            if reply is not None:
                sys.stdout.buffer.write(json.dumps(reply).encode("utf-8") + b"\n")
                sys.stdout.buffer.flush()
    finally:
        transport.close()


def bridge_error(request_id, code, message):
    return {"jsonrpc": "2.0", "id": request_id, "error": {"code": code, "message": message}}


def forward(transport, message, timeout):
    if not isinstance(message, dict) or message.get("jsonrpc") != "2.0":
        return bridge_error(None, -32600, "Invalid Request")
    try:
        return transport.exchange(message, time.monotonic() + timeout)
    except (OSError, ValueError) as error:
        if "id" in message:
            return bridge_error(message["id"], -32000, str(error))
        print(f"mcp_client: {error}", file=sys.stderr)
        return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("method", nargs="?", help="MCP method, e.g. tools/list or tools/call")
    parser.add_argument("params", nargs="?", default="{}", help="JSON object or - for stdin")
    parser.add_argument("--timeout", type=float, default=DEFAULT_TIMEOUT, help="request timeout in seconds")
    parser.add_argument("--stdio", action="store_true", help="bridge stdin/stdout to --url")
    endpoint = parser.add_mutually_exclusive_group(required=True)
    endpoint.add_argument("--url", help="LLMLang daemon MCP endpoint")
    endpoint.add_argument("--server", nargs=argparse.REMAINDER,
                          help="compatibility server command (must come last)")
    args = parser.parse_args()
    if args.server == []:
        parser.error("--server requires an executable")
    if args.stdio:
        if not args.url or args.method is not None:
            parser.error("--stdio requires --url and takes no method")
    elif args.method is None:
        parser.error("an MCP method is required unless using --stdio")
    try:
        if args.stdio:
            bridge(args.url, args.timeout)
            return 0
        params = json.load(sys.stdin) if args.params == "-" else json.loads(args.params)
        if not isinstance(params, dict):
            raise ValueError("MCP params must be a JSON object")
        if args.method == "initialize" and params:
            raise ValueError("initialize is automatic and takes no CLI params")
        session = (connect_http(args.url, timeout=args.timeout) if args.url
                   else connect(args.server, timeout=args.timeout))
        with session as client:
            result = client.server if args.method == "initialize" else client.request(args.method, **params)
        print(json.dumps(result, indent=2))
        return int(args.method == "tools/call" and result.get("isError", False))
    except RpcError as error:
        print(json.dumps(error.error), file=sys.stderr)
    except (EOFError, OSError, ValueError) as error:
        print(f"mcp_client: {error}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
