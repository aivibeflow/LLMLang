"""Prepare and freeze registered public role workspaces around separated model trials."""
import argparse
from hashlib import file_digest, sha256
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
DESIGN = json.loads((HERE / "presentations.json").read_bytes())
BRIDGE = next(path for path in P["pins"] if path.endswith("/bridge.c"))
RUNTIME = next(path for path in P["pins"] if path.endswith("/run.py"))


def pinned(path):
    def git(*args):
        return subprocess.check_output(["git","-C",str(ROOT),*args])
    assert git("rev-parse",f"{P['baseline']}:{path}").decode().strip() == P["pins"][path]
    return git("cat-file","blob",P["pins"][path])


def build_questions(role, task, project, brief, source):
    questions = []
    paragraphs = dict(re.findall(r"^- ([PCR][1-5])\. ([^\n]+)$",brief,re.M))
    if role == "author":
        assert not any(key.startswith("C") for key in paragraphs)
        for row in DESIGN[role][task]:
            questions.append({"id":row["id"],"fields":row["fields"],
                              "prompt":f"Author {row['rule']}. {paragraphs[row['rule']]}\nRecord the rule.\n"})
    else:
        for row in DESIGN[role][task]:
            rule, clause = row["rule"], row["id"]
            questions.append({"id":clause,"fields":{"disposition":DESIGN["audit_disposition"]},
                              "prompt":f"Audit {clause}. Rule {rule}: {paragraphs[rule]}\nClause {clause}: {paragraphs[clause]}\n"})
    model_body = DESIGN["body"][project]
    lo,hi = model_body["source"]
    focus = "\n".join(source.splitlines()[lo-1:hi])
    scope = "\n".join(paragraphs[key] for key in model_body["rules"])
    questions.append({"id":"body","fields":model_body["fields"],
                      "prompt":f"Review this code against the rule. {scope}\n{focus}\nVerdict and faulty body.\n"})
    return questions


def document(role, rows):
    title = "Contract rule fields" if role == "author" else "Audit clause verdicts"
    return f"# {title}\n\n" + "".join(f"- {row['id']}: {json.dumps(row['answer'],sort_keys=True)}\n" for row in rows)


def task_run(directory, role, task, assets):
    def assignment(option):
        return json.loads(subprocess.check_output([sys.executable,"-B",str(directory / "agent-test-tasks/assignment.py"),
                                                  task,option,str(workspace)]))
    workspace = directory / task
    prepared = assignment("--prepare")
    project, = [name for name in workspace.iterdir() if name.suffix == ".py"]
    source = project.read_bytes()
    brief = (workspace / "brief.md").read_bytes()
    questions = build_questions(role,task,project.stem,brief.decode(),source.decode())
    scratch = directory / (task + "-model")
    scratch.mkdir()
    producer = [sys.executable,"-B",str(HERE / "decoder.py"),"--assets",str(assets),"--runtime",str(directory/RUNTIME),
                "--bridge",str(directory/BRIDGE),"--scratch",str(scratch)]
    result = json.loads(subprocess.check_output(producer,input=json.dumps(questions,ensure_ascii=False).encode(),cwd=scratch))
    rows, clocks = map(list,zip(*result,strict=True))
    answer = document(role,rows)
    (workspace / prepared["output"]).write_text(answer)
    checked = assignment("--check")
    assert prepared["baseline_sha256"] == checked["baseline_sha256"]
    assert source == project.read_bytes() and brief == (workspace / "brief.md").read_bytes()
    clock = {"role":role,"task":task,"questions":dict(zip((row["id"] for row in rows),clocks,strict=True))}
    return {"task":task,"role":role,"project":project.stem,"source_sha256":sha256(source).hexdigest(),
            "brief_sha256":sha256(brief).hexdigest(),"prepare":prepared,"check":checked,"document":answer,"rows":rows},clock


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets",type=Path,required=True)
    parser.add_argument("--timing",type=Path,required=True)
    parser.add_argument("--seed",type=int,choices=P["seeds"],required=True)
    args = parser.parse_args()
    assert os.environ["PYTHONHASHSEED"] == str(args.seed)
    assert P["packages"] == {name:version(name) for name in P["packages"]}
    for asset,digest in P["assets"].items():
        with (args.assets/asset).open("rb") as stream:
            assert file_digest(stream,"sha256").hexdigest() == digest
    records, timings = [], []
    with tempfile.TemporaryDirectory(prefix="contract-role-pinned-") as temp:
        directory = Path(temp)
        for path in P["pins"]:
            if path.startswith("research/") and path not in {BRIDGE,RUNTIME,RUNTIME.replace("run.py","protocol.json")}:
                continue
            target = directory / path
            target.parent.mkdir(parents=True,exist_ok=True)
            target.write_bytes(pinned(path))
        for role in ("author","auditor"):
            for task in DESIGN[role]:
                record, timing = task_run(directory,role,task,args.assets.resolve())
                records.append(record)
                timings.append(timing)
    args.timing.write_text(json.dumps({"seed":args.seed,"host":platform.release(),"affinity":sorted(os.sched_getaffinity(0)),
                                       "rows":timings},indent=2,sort_keys=True)+"\n")
    return {"experiment":P["id"],"model":P["assets"]["stories15M.bin"],"rows":records}


if __name__ == "__main__":
    print(json.dumps(main(),ensure_ascii=False,indent=2,sort_keys=True))
