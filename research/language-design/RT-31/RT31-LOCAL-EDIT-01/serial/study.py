"""Reuse the identical trial and audit entry points with a separate phase root."""
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import run
import audit


def serial_model():
    base = (HERE.parent / "model.py").read_text().split('if __name__')[0]
    # Retain six lexical tokens of context instead of ten raw tokens.
    base = base.replace("history[-10:]", "history[-6:]").replace(
        "history.append(key)", "if key.isalpha() or key == '#': history.append(key)")
    return (base + (HERE / "decode.py").read_text()).encode()


if __name__ == "__main__":
    run.HERE = audit.HERE = HERE
    run.model_bytes = serial_model
    if sys.argv[-1] in ("verify", "freeze"):
        audit.main()
    else:
        run.collect()
