import pathlib,subprocess,os,json
P=pathlib.Path
d=P('../rt35-guard-target/debug').resolve()
out=P('../smt3-dev').resolve()
os.environ.update(CARGO_MANIFEST_DIR=str(P('draft/build/server').resolve()),CARGO_PKG_VERSION='0.1.0')
for kind,file in [('lib','lib'),('bin','main')]:
 spec=json.load(open(next(d.glob('.fingerprint/llmlang-server-*/'+kind+'-*.json'))))
 args=['rustc','--edition=2021','--crate-type',kind,'--crate-name','llmlang_server','-L','dependency='+str(d/'deps'),'-C','debuginfo=0','--out-dir',str(out)]
 for _,name,_,pin in spec['deps']:
  if name=='llmlang_server': path=out/'libllmlang_server.rlib'
  else:
   f,=[x for x in d.glob('.fingerprint/*/lib-'+name) if x.read_text().strip()==pin.to_bytes(8,'little').hex()]
   path=d/'deps'/('lib'+f.parent.name.replace('-'+f.parent.name.split('-')[-1],'').replace('-','_')+'-'+f.parent.name.split('-')[-1]+'.rlib')
  assert path.exists(),path
  args.extend(['--extern',name+'='+str(path)])
 subprocess.run(args+['draft/src/server/'+file+'.rs'],check=True)
