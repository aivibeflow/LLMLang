"""Materialize the pinned ADR-016 seed suite from committed Git objects."""

import io
import json
from pathlib import Path
import shutil
import tarfile


REVISIONS = {
    "stage0": "364c533136f1a452878f960ae376a8f65f02a316",
    "kernel": "d8f9469c1db0ce75eeadaacbd3d6de25c9e7df41",
    "reader": "aae7e37715a2cf23c7a82fc8dbd32a8fa4637448",
}
SNAPSHOTS = {
    "builtin": "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
    "syscalls": "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
    "stdlib": "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c",
    "bootstrap_scalar": "c95714c74986c4e26be49b15fcc712f501fdf3ca4eb3dc4f6c0d6d2dceac3fae",
    "bootstrap_spg_framing": "3125cb91d50793f9b008ee44d4ea0041827615794d0d331d29602dcb80ba3022",
}
DEPENDENCIES = ("builtin", "syscalls", "stdlib")
HOSTED = "llmlang.stage0.linux-x86_64.v1"
FREESTANDING = "llmlang.stage0.linux-x86_64.freestanding.v1"
PACKAGES = Path("draft/packages")
SEED_MANIFEST = Path("draft/build/server/Cargo.toml")
SEED_SOURCES = (Path("draft/build/library"), Path("draft/src"), Path("language-components.toml"))


def write_bundle(bundle: Path, sources: Path, name: str, profile: str,
                 *, snapshots: dict[str, str] | None = None,
                 entry_sources: Path | None = None) -> None:
    if snapshots is None:
        snapshots = SNAPSHOTS

    def copy(package: str, root: Path) -> dict[str, str]:
        source = root / PACKAGES / package
        metadata = json.loads((source / "package.json").read_text(encoding="utf-8"))
        if metadata["name"] != package or metadata["snapshot_id"] != snapshots[package]:
            raise ValueError(f"unexpected SPG package identity: {source}")
        shutil.copytree(source, bundle / package)
        return {"path": package, "snapshot_id": snapshots[package]}

    bundle.mkdir()
    index = {
        "profile": profile,
        "package": copy(name, entry_sources or sources),
        "dependencies": [copy(dep, sources) for dep in DEPENDENCIES],
    }
    (bundle / "stage0-bundle.json").write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")


def prepare(run, git: Path, repository: Path) -> tuple[Path, Path, Path, Path, Path]:
    sources = run.root / "sources"
    sources.mkdir()
    archives = {
        "stage0": (SEED_MANIFEST.parent, *SEED_SOURCES, *(PACKAGES / name for name in DEPENDENCIES)),
        "kernel": (PACKAGES / "bootstrap_scalar",),
        "reader": (PACKAGES / "bootstrap_spg_framing",),
    }
    for label, paths in archives.items():
        result = run.command(f"archive-{label}", git, "-C", repository, "archive", "--format=tar",
                             REVISIONS[label], *paths)
        with tarfile.open(fileobj=io.BytesIO(result.stdout), mode="r:") as archive:
            archive.extractall(sources, filter="data")

    kernel = run.root / "kernel-bundle"
    reader = run.root / "reader-bundle"
    write_bundle(kernel, sources, "bootstrap_scalar", HOSTED)
    write_bundle(reader, sources, "bootstrap_spg_framing", FREESTANDING)
    canonical = reader / "stdlib" / "functions.dump"
    data = canonical.read_bytes()
    if not data.startswith(b"LLSPG\x0b\r\n") or len(data) <= 8:
        raise ValueError("expected a nonempty canonical stdlib functions dump")
    truncated = run.root / "truncated-functions.dump"
    truncated.write_bytes(data[:-1])
    return sources, kernel, reader, canonical, truncated
