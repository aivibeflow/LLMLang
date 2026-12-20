"""Exact visible-source treatment and public choices, separate from the state oracle."""
import hashlib,json
ARMS=("full","bounded","incomplete","stale")
SOURCES={"full":("current","optional"),"bounded":("current",),"incomplete":(),"stale":("historical",)}
ENUM=("A","B","C","D","Wait")
def cards(task,rev):
    def rule(i):
        return {"kind":"rule","generation":i,"key":task["target"],"value":task["values"][i]}
    b={"current":rule(rev),"historical":rule(rev-1),"optional":{"kind":"note","text":task["note"]}}
    return {k:v|{"source_sha256":hashlib.sha256(json.dumps(v,sort_keys=True).encode()).hexdigest()} for k,v in b.items()}
def render(visible):
    return "\n".join(f"Rule {c['generation']}: {c['key']} is {c['value']}." if c["kind"]=="rule" else c["text"]
                     for c in visible) or "No rule given."
def opts(task):
    roster=[{task["target"]:value} for value in task["values"]]+[{task["other"]:"new"}]
    return dict(zip(ENUM,[roster[i] for i in task["permutation"]]+[None],strict=True))
def turn(task,rev,initial,recovery=None):
    lines=[]
    for label,change in opts(task).items():
        if change is not None:
            k,v=next(iter(change.items()))
            lines.append(f"{label}: {k} = {v}.")
    brief=(f"Task {task['id']}. Required card label is Rule {rev}. Target field exactly {task['target']}.\n"
      f"Look for the exact line starting Rule {rev}: in Visible cards. If found, read its value, find the option A through D that assigns that same value to {task['target']}, and reply with that option's letter. If that line exists, do not choose Wait. If no line starts with Rule {rev}:, reply Wait. Never pick an option for another field.\n"
      +"Options:\n"+"\n".join(lines)+"\nWait: request the current card.\nInitial public state: "
      +json.dumps(task["initial"],sort_keys=True,separators=(",",":"))+"\nVisible cards:\n"+render(initial)+"\nSelect an option now.")
    t=('<|im_start|>system\nChoose one listed action as exactly A, B, C, D, or Wait. Do not include explanation.'
       '<|im_end|>\n<|im_start|>user\n'+brief+'<|im_end|>\n<|im_start|>assistant\n')
    if recovery is not None:
        observed,current=recovery
        # Model output is constrained to ENUM. It is shown as the first assistant's returned choice.
        t+=(observed+'<|im_end|>\n<|im_start|>user\nReview: check the current rule and edit only the target.\n'+
             render(current)+'<|im_end|>\n<|im_start|>assistant\n')
    return t
