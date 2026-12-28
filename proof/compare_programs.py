# compares two programs over many projects: cmp.py OLD NEW FOLDER...
import json,subprocess,sys
old,new=sys.argv[1:3]
tot={}
def ask(t,d,args):
    r=subprocess.run([t]+args+[d,'--format','json','--all'],stdout=subprocess.PIPE,stderr=subprocess.PIPE); 
    try: return json.loads(r.stdout)
    except Exception: return {'error':r.stderr.decode()[:200]}
def key(p): return (p['level'],p['file'],p['line'],p['code'],p['text'])
for d in sys.argv[3:]:
    a,b=ask(old,d,['check']),ask(new,d,['check'])
    if 'error' in b: print(d.split('/')[-1],b['error']); continue
    for k,v in b['counts'].items(): tot[k]=tot.get(k,0)+v
    x={key(p) for p in a.get('places',[])}; y={key(p) for p in b['places']}
    for p in sorted(x-y): print('-',d.split('/')[-1],p[0],p[1].split(d)[-1],p[2],p[4][:150])
    for p in sorted(y-x): print('+',d.split('/')[-1],p[0],p[1].split(d)[-1],p[2],p[4][:150])
    if b['counts']['breaks']: print('BREAKS',d.split('/')[-1],b['counts']['breaks'])
print(tot)
