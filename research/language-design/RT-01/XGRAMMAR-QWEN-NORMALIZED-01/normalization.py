"""Bounded byte-preserving ingress framing, identical for both arms."""
OPEN=b'```json\n'
CLOSE=b'\n```'
def normalize(raw):
    if not raw.startswith(OPEN): return raw,False
    end=len(raw)-1 if raw.endswith(b'\n') else len(raw)
    if raw[:end].endswith(CLOSE):
        inner=raw[len(OPEN):end-len(CLOSE)]
        if inner and b'```' not in inner: return inner,True
    return raw,False
