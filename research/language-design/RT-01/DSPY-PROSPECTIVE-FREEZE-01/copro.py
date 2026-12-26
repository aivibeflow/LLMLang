"""Check the frozen development ranking against released DSPy COPRO 3.5.1."""
import argparse, json
from contextlib import redirect_stdout
from importlib.metadata import version
from io import StringIO
from pathlib import Path

import dspy
from dspy.teleprompt import COPRO
from dspy.utils import DummyLM

from audit import native, read
from judge import grade

BASE=Path(__file__).resolve().parent
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('freeze',type=Path)
    args=ap.parse_args()
    assert version('dspy')=='3.5.1'
    frozen, dev=read(args.freeze),read(BASE/'development.json')
    selection=read(BASE/'protocol.json')['selection']
    groups={(x['lane'],x['case']):x for x in frozen['attempts']}
    assert len(groups)==len(frozen['attempts'])==2*len(dev)
    signature=dspy.Signature('task -> edit, sampled_positions',instructions=selection['original'])
    prefix=signature.fields['edit'].json_schema_extra['prefix']
    proposer=DummyLM([{'proposed_instruction':selection['alternative'],'proposed_prefix_for_output_field':prefix}])
    responses=[]
    for arm in ('alternative','original'):
        for item in dev:
            reply,count,_=native(groups[arm,item['id']])
            assert reply is not None and type(count) is int
            responses.append({'edit':reply.decode('utf-8',errors='replace'),'sampled_positions':str(count)})
    replay=DummyLM(responses)
    train=[dspy.Example(task=f'{i["source"]}. {i["request"]}',case=i['id']).with_inputs('task') for i in dev]
    ids={i['id']:i for i in dev}
    unit=1+len(dev)*64
    def score(example,prediction):
        n=int(prediction.sampled_positions)
        assert 0<=n<=64
        return ((grade(prediction.edit,ids[example.case])=='accepted')*unit+64-n)/(unit+64)
    with dspy.context(lm=replay,adapter=dspy.ChatAdapter()),redirect_stdout(StringIO()):
        program=COPRO(prompt_model=proposer,metric=score,breadth=2,depth=1).compile(
            dspy.Predict(signature),trainset=train,eval_kwargs={'num_threads':1})
    assert len(proposer.history)==1 and len(replay.history)==len(groups)
    scores={row['instruction']:row['score'] for row in program.candidate_programs}
    assert set(scores)=={selection['original'],selection['alternative']}
    for name,(a,negative_n,_) in frozen['scores'].items():
        expected=100*(a*unit+64*len(dev)+negative_n)/((unit+64)*len(dev))
        assert abs(scores[selection[name]]-expected)<.011
    tied=scores[selection['original']]==scores[selection['alternative']]
    assert tied or program.signature.instructions==selection[frozen['winner']]
    payload={'package':version('dspy'),'scores':scores,'scores_tied':tied,
             'package_winner':program.signature.instructions,'registered_winner':frozen['winner'],
             'dummy_candidate_proposals':len(proposer.history),'dummy_development_replays':len(replay.history),
             'added_native_inference_calls':0}
    print(json.dumps(payload,indent=2,sort_keys=True))
if __name__=='__main__': main()
