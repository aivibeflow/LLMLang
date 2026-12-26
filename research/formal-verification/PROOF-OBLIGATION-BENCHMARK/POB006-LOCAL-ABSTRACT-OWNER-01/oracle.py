"""Declared abstract lifecycle, not a Rust execution or reported proof."""
import json
def ref(flag,cleanup):
    acquired=1
    # The user fixture defines only 1->0 as retirement. Calling the disposer
    # with a no-op assignment is not abstract resource release.
    boundary=1 if cleanup is None else cleanup
    done=int(acquired==1 and boundary==0)
    return {"input":flag,"branch":"early" if flag else "normal",
            "constructed":acquired,"retired":done,"live_at_return":boundary,
            "abstract_release_once":done==acquired and boundary==0,"result":7}
if __name__=="__main__":
    print(json.dumps({k:[ref(f,c) for f in (False,True)]
          for k,c in (("untracked",None),("retire",0),("keep_live",1))},sort_keys=True))
