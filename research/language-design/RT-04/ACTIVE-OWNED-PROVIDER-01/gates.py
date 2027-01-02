"""Control access to the same unified package request on two default builds."""
import collect as m
import sys
import subprocess

data=m.data=dict(lanes={})
for name,binary in zip(('baseline','default'),sys.argv[4:],strict=True):
    m.events=data['lanes'][name]=[]
    with m.tempfile.TemporaryDirectory() as directory:
        with m.session(m.Path(binary),m.Path(directory)/'state','sqlite') as c:
            m.create(c,'vault')
    data[name]=m.digest(binary)
m.save()
