"""Exercise classifier branches with synthetic proof messages, not hosted evidence."""

from pathlib import Path
import runpy
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
AUDIT = runpy.run_path(str(HERE / "verify.py"))
BASE = AUDIT["BASE"]
prior = HERE.parent / "HOSTED-RECEIPT-01/hosted-artifact.zip"
with ZipFile(prior) as archive:
    proof = archive.read("proof/execspec.log").decode()
    host = archive.read("proof/host.log").decode()
    expected = BASE["manifest"](archive.read("prepared/proof-inputs.sha256"))

pre_document = proof.split("Preparing Word_Lib/document ...", 1)[0]
roots = "".join(f"{path}: OK\n" for path in AUDIT["expected_roots"]())
pre_document = pre_document.replace("effective_quick_and_dirty=false\n",
                                    "effective_quick_and_dirty=false\neffective_document_variants=<>\n" + roots)
_, heap_root = AUDIT["field"](pre_document.splitlines(), "isabelle_user_heaps")
synthetic = pre_document + (
    "Finished Word_Lib (synthetic parser control)\n"
    "Building ExecSpec ...\n"
    "ExecSpec: theory ExecSpec.API_H 100% (synthetic parser control)\n"
    "ExecSpec: theory ExecSpec.ArchIntermediate_H 100% (synthetic parser control)\n"
    "ExecSpec: theory ExecSpec.Kernel_Config 100% (synthetic parser control)\n"
    "Finished ExecSpec (synthetic parser control)\n"
    f"1\t{heap_root}\n"
    f"{'f' * 64}  {heap_root}/polyml-synthetic/ExecSpec\n"
    "selected_execspec_exit=0\n"
)
mock_files = {"proof/execspec.log": synthetic.encode(),
              "proof/host.log": host.replace(proof, synthetic).replace("selected_container_exit=1",
                                                                                   "selected_container_exit=0").encode()}
report = AUDIT["proof"](mock_files, expected, True)
assert report["heap_finish_order"] == ["Word_Lib", "ExecSpec"]
assert set(report["heap_finish_order"]) < set(report["listed_import_closure"])
assert report["theorem_object_dependency_audits"] == 0
for phrase in ("effective_document_variants=<>", "Finished ExecSpec (synthetic parser control)"):
    modified = synthetic.replace(phrase, f"omitted synthetic control: {phrase}")
    both = {"proof/execspec.log": modified.encode(),
            "proof/host.log": mock_files["proof/host.log"].replace(synthetic.encode(), modified.encode())}
    try:
        AUDIT["proof"](both, expected, True)
    except ValueError:
        continue
    raise AssertionError(f"accepted synthetic omission: {phrase}")
print("Synthetic classifier controls passed. No hosted proof result was inferred.")
