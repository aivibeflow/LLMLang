import json
from pathlib import Path
p=Path(__file__).parent
data=json.loads((p/'raw/first.json').read_bytes())
stock=lambda n:[f'{w}.{f}' for w in 'ABC'[:n] for f in ('available','held','sold')]
cols={'T07':['tag','available','held','sold','total'],
'T08':['tag','net']+stock(2)+[f'order{i}.{k}' for i in (1,2) for k in ('phase','item','quantity','member','net')],
'T10':['tag','net']+stock(2)+[f'{q}.{k}' for q in ('cancel','ship') for k in ['flag']+stock(2)],
'T20':['tag','reply1','reply2','reply3']+stock(3)+[f'order{i}.{k}' for i in range(1,9) for k in ['exists']+[f'{w}.{f}' for f in ('original','held','shipped','released') for w in 'ABC']]}
print('task\tprior_group\tvariant\treport_lines\twidth/mask\trows\tfirst_row\tfirst_reply_ref_to_variant\tfirst_changed_fields_ref_to_variant')
for t,d in data.items():
 for v,claims in d['claims'].items():
  for k,(n,i,h,(a,b,c)) in sorted(claims.items(),key=lambda kv:kv[1][1]):
   if b==c:continue
   r={'T07':1,'T08':2,'T10':2,'T20':4}[t]
   lines={'T07':'24-28','T08':'26-30','T10':'25-30','T20':'25-31'}[t]
   diff=[f'{cols[t][j]} {x}>{y}' for j,(x,y) in enumerate(zip(b,c,strict=True)) if x!=y]
   print(t,str(d['number'])+'.1',v,lines,k,n,i,f'{b[:r]}>{c[:r]}',', '.join(diff),sep='\t')
