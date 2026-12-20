import os,json,sys,httpx
if len(sys.argv)!=4 or sys.argv[1]!='--publish':raise SystemExit('Use --publish https://host benchmarks.json')
url=sys.argv[2]
if not url.startswith('https://'):raise SystemExit('HTTPS required')
rows=json.load(open(sys.argv[3],encoding='utf-8-sig'))
out=[{k:x[k] for k in 'browser version tabs method metric unit values'.split()} for x in rows if x.get('status')=='verified' and len(x.get('values',[]))>=5]
for i in range(0,len(out),80):
 r=httpx.post(url.rstrip('/')+'/api/v1/benchmarks',json=out[i:i+80],headers={'Authorization':'Bearer '+os.environ['ADMIN_TOKEN']},timeout=90)
 r.raise_for_status()
print(len(out),'controlled series')