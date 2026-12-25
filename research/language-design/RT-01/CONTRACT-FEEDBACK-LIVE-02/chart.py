"""Generate the paired cost plot from scored trial receipts."""
import json
from pathlib import Path
import matplotlib as mpl
import matplotlib.pyplot as plt

mpl.rcParams.update({"svg.hashsalt":"expiry02","svg.fonttype":"none","font.size":10})
root = Path(__file__).resolve().parent
data = json.loads((root/"summary.json").read_bytes())
fig, axes = plt.subplots(1,2,figsize=(9,4),sharex=True)
for ax,(task,study) in zip(axes,data.items()):
    for i,(arm,r) in enumerate(study["arms"].items()):
        first = (r["total_ns"]-r["repair_ns"])/1e9
        repair = r["repair_ns"]/1e9
        ax.barh(i,first,color="#284761",height=.65,label="Initial work" if not i else None)
        ax.barh(i,repair,left=first,color="#edb15a",hatch="///",height=.65,
                label="Retry + recheck" if not i else None)
        ax.text(first+repair+.06,i,f"{first+repair:.2f}",va="center")
    ax.set(yticks=range(7),yticklabels=list(study["arms"]),xlim=(0,5),title=task,xlabel="Wall seconds per arm")
    ax.invert_yaxis()
    ax.axhline(4.5,color="#777777",linewidth=.6)
    ax.spines[["top","right","left"]].set_visible(False)
fig.legend(*axes[0].get_legend_handles_labels(),loc="upper center",ncol=2,frameon=False)
fig.tight_layout(rect=(0,0,1,.91))
fig.savefig(root/"cost.svg",metadata={"Date":None})
output = root/"cost.svg"
output.write_text("".join(line.rstrip()+"\n" for line in output.read_text().splitlines()))
