#!/usr/bin/env python3
"""Forward rustc unchanged, then mirror only the successful process source to MIR."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys


compiler = os.environ["POB006_REAL_RUSTC"]
arguments = sys.argv[1:]
result = subprocess.run([compiler, *arguments]).returncode
if result == 0 and "-o" in arguments:
    index = arguments.index("-o") + 1
    output = Path(arguments[index])
    if output.name == "program":
        directory = Path(os.environ["POB006_MIR_ROOT"])
        source, = (Path(arg) for arg in arguments if arg.endswith("/package.rs"))
        digest = sha256(source.read_bytes()).hexdigest()
        image = sha256(output.read_bytes()).hexdigest()
        mir = directory / f"{image}.mir"
        command = [*arguments, "--emit=mir"]
        command[index] = str(mir)
        subprocess.run([compiler, *command], check=True, capture_output=True)
        assert sha256(source.read_bytes()).hexdigest() == digest
        assert sha256(output.read_bytes()).hexdigest() == image
        with output.open("rb") as compiled:
            header = compiled.read(20)
        assert header[:6] == b"\x7fELF\x02\x01" and int.from_bytes(header[18:20], "little") == 62
        linkage, = [arg for arg in arguments if arg.startswith("static=llmlang_import_")]
        receipt = {"compiler_source_sha256": digest, "elf_sha256": image,
                   "mir_sha256": sha256(mir.read_bytes()).hexdigest(), "elf_machine": 62, "linkage": linkage}
        (directory / f"{image}.json").write_text(json.dumps(receipt, sort_keys=True) + "\n")
sys.exit(result)
