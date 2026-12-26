"""Adversarial replay on a disposable, non-registered scratch invoice only."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import shutil
import sys

from audit import check, digest, read
from prepare import prepare


def challenge(original, root, change):
    shutil.copytree(original,root)
    pins=read(root/'pins.json')
    path=root/'extract.json'
    events,image=read(path)
    if change=='omission':
        del events[2]
    elif change=='duplicate':
        events.insert(2,events[2])
    elif change=='wrong-parent':
        events[0][2]['snapshot_id']='0'*64
    elif change=='wrong-call':
        events[-8][2]['report']['report']['calls'][0]['callee_impl_hash']='1'*64
    elif change=='wrong-verdict':
        events[-8][2]['report']['report']['status']='REJECTED'
    elif change=='wrong-input':
        events[-9][1]['operations'][1]['canonical_body']=''
    elif change=='wrong-native':
        native=root/'extract.bin'
        data=native.read_bytes()
        native.write_bytes(data[:16]+bytes([data[16]^1])+data[17:])
        image['stream']=pins[native.name]=digest(native)
    else:
        raise AssertionError(change)
    path.write_text(json.dumps([events,image]))
    pins[path.name]=digest(path)
    (root/'pins.json').write_text(json.dumps(pins))
    try:
        check(root,digest(root/'pins.json'),True)
    except (AssertionError,ValueError):
        return
    raise AssertionError('admitted '+change)


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('enable assertions')
    original=Path(sys.argv[1])
    assert read(original/'run.json')['smoke'] is True
    lock=digest(original/'pins.json')
    check(original,lock,True)
    with TemporaryDirectory() as d:
        folder=Path(d)
        for t in ('T01','T02','T03'):
            target=folder/t
            if t=='T01':
                prepare(t,target)
                assert not (target/'starter').exists()
            else:
                prepare(t,target,original,lock,True)
                assert read(target/'starter/package.json') == read(original/'starter/package.json')
            assert (target/'brief.md').read_text().startswith('# '+t)
        for case in ('omission','duplicate','wrong-parent','wrong-call','wrong-verdict','wrong-input','wrong-native'):
            challenge(original,folder/case,case)
    print('three scratch exports and seven evidence mutations checked')
