"""Shared unified-profile publication helper for the shipped-package publishers.

The shipped-package publishers (`syscalls_package.py`, `stdlib_io_packages.py`)
author historical packages through MCP with version labels: `set_version`
selects the binding version and `pin_dependency` declares the manifest
dependency pins. The unified profile (ADR-073/074/075) authors imports as
canonical IMPORTS rows and publishes content-addressed: the workspace is
created with ``unified: true``, the native-package slots are declared with
``put_import`` and their exact VersionHash pins, and ``commit_workspace``
takes no version label — the commit response carries the ``snapshot_id`` and
the ``version_hash`` stamped into the published VERSIONS row (plan item 068).

This module is the one shared publication path for a unified candidate, so
the shipped-package migrations (plan items 123-126) reuse the same
author-to-publication flow instead of redefining it per publisher. The
historical publisher functions keep their exact behavior; the conformance
suites call them unchanged.
"""

import json

EDITION = "2.5.8.1.1"


def import_slots(imports):
    """Return the ``put_import`` operations of one unified candidate.

    Each slot is a ``(library, type)`` pair or a ``(library, type, version)``
    triple. ``type`` selects the linkage policy from the closed ADR-073 list;
    for a ``native_package`` slot the version is the provider's exact
    content-addressed VersionHash (U-IMP-3), and re-putting the slot is how
    the exact pin changes. The four native-library types carry an optional
    stored version (U-IMP-4).
    """
    operations = []
    for library, kind, *rest in imports:
        operation = {"op": "put_import", "library": library, "type": kind}
        if rest:
            operation["version"] = rest[0]
        operations.append(operation)
    return operations


def publish_unified_declarations(call, name, declarations, imports=()):
    """Author, verify and commit one unified-profile package through MCP.

    Mirrors ``publish_declarations`` of ``stdlib_io_packages.py`` for the
    unified profile: the workspace is created with ``unified: true``, the
    IMPORTS slots precede the declarations, and the publication needs no
    version label. ``call`` is the parsed MCP caller the publishers use. The
    returned commit response is content-addressed: ``version`` is ``null``
    and the identifiers are ``snapshot_id`` and ``version_hash``.
    """
    workspace = call("create_package", {
        "name": name, "language_version": EDITION, "unified": True,
    })
    operations = [*import_slots(imports), *declarations]
    updated = call("apply_change_set", {
        "workspace_id": workspace["workspace_id"],
        "expected_revision": workspace["revision"],
        "idempotency_key": name, "operations": operations,
    })
    verification = call("verify_workspace", {
        "workspace_id": workspace["workspace_id"],
        "expected_revision": updated["revision"],
    })
    report = verification["report"]["report"]
    print(json.dumps({"verify_status": report.get("status"),
                      "ok": verification["report"].get("ok")}, indent=2))
    committed = call("commit_workspace", {
        "workspace_id": workspace["workspace_id"],
        "expected_revision": updated["revision"],
    })
    if committed.get("version") is not None:
        raise RuntimeError(f"{name}: the unified publication carries a version label")
    return committed
