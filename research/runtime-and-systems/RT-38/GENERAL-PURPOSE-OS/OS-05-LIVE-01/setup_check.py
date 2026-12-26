"""Local environment check. No graph, study operations or solver calls."""
from pathlib import Path
import hashlib
import json
import os
import platform
import socket
import struct
import subprocess
import sys
import tempfile


def identity():
    return dict(kernel=platform.release(), system=platform.system(), machine=platform.machine(),
                uid=os.geteuid(), python=sys.version, executable=sys.executable,
                sha256=hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest())


def channel():
    a, b = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    a.setsockopt(socket.SOL_SOCKET, socket.SO_PASSCRED, 1)
    a.settimeout(5)
    return a, b


def receive(sock):
    data, anc, flags, _ = sock.recvmsg(65536, socket.CMSG_SPACE(12))
    assert not flags and len(anc) == 1
    level, kind, creds = anc[0]
    assert (level, kind) == (socket.SOL_SOCKET, socket.SCM_CREDENTIALS)
    return data, struct.unpack("3i", creds)


if __name__ == "__main__":
    assert __debug__
    with tempfile.TemporaryDirectory() as d, tempfile.TemporaryFile(dir=d) as empty:
        a, b = channel()
        with a, b:
            p = subprocess.Popen([sys.executable, "-B", "-c",
                                  "import socket,sys; s=socket.socket(fileno=int(sys.argv[1])); "
                                  "s.send(b'ready'); data,fds,_,_=socket.recv_fds(s,16,1); "
                                  "assert data==b'idle' and len(fds)==1; s.close()", str(b.fileno())],
                                 pass_fds=(b.fileno(),))
            b.close()
            data, cred = receive(a)
            assert data == b"ready" and cred == (p.pid, os.geteuid(), os.getegid())
            assert socket.send_fds(a, [b"idle"], [empty.fileno()]) == 4
            assert p.wait(timeout=5) == 0
            print(json.dumps(dict(identity=identity(), credentials=cred, child=p.pid,
                                  child_exit=p.returncode, empty_file_size=os.fstat(empty.fileno()).st_size,
                                  script=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()), indent=2))
