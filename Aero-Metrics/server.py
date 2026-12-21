import os,re,json,time,math,statistics,threading,hmac,gzip,zlib
from pathlib import Path
from collections import deque
from fastapi import FastAPI,HTTPException,Request
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import JSONResponse,HTMLResponse,StreamingResponse
import httpx
app=FastAPI(docs_url=None,redoc_url=None,openapi_url=None)
app.add_middleware(CORSMiddleware,allow_origins=['https://tylerpro09.github.io'],allow_methods=['GET'])
catalog=json.loads(Path('metrics.json').read_text(encoding='utf8'))
lock=threading.Lock()
recent=deque()
cache={}
base='/api/v1/'
def need(ok,code=422):
 if not ok: raise HTTPException(code,'Rejected')
def valid(x):
 need(type(x)==dict)
 channel=x.get('channel')
 if 'channel' in x:need(channel in ('stable','beta','dev','canary'))
 need(set(x)-{'channel'}=={'session','version','tabs','metrics'})
 need(isinstance(x['session'],str) and re.fullmatch('[0-9a-f]{32}',x['session']))
 need(isinstance(x['version'],str) and re.fullmatch(r'\d{1,4}\.\d{1,4}\.\d{1,4}',x['version'],re.ASCII))
 need(type(x['tabs'])==int and x['tabs'] in [1,5,10,20,50,100,500,501])
 need(type(x['metrics'])==dict and 0<len(x['metrics'])<=16)
 for k,v in x['metrics'].items():
  m=catalog.get(k)
  need(m and m['enabled'] and type(v) in (int,float) and m['minimum']<=v<=m['maximum'])
 if channel:
  x=dict(x)
  x.pop('channel')
  x['version']+='+'+channel
 return x
def admin(req):
 key=os.getenv('ADMIN_TOKEN','')
 need(len(key)>=32 and hmac.compare_digest(req.headers.get('authorization','').encode(),('Bearer '+key).encode()),403)
async def rpc(op,body=None):
 if op in ('read','benchmarks') and cache.get(op,(0,))[0]>time.monotonic():return cache[op][1]
 try:
  async with httpx.AsyncClient(timeout=12,trust_env=False) as client:
   r=await client.post(os.environ['SUPABASE_URL']+'/rest/v1/rpc/aero_metrics',headers={'apikey':os.environ['SUPABASE_KEY']},json={'secret':os.environ['RPC_SECRET'],'op':op,'body':body or []})
   r.raise_for_status()
   data=r.json()
 except Exception: raise HTTPException(503,'Storage unavailable') from None
 if op in ('read','benchmarks'): cache[op]=(time.monotonic()+60,data)
 return data
async def payload(req):
 need(req.headers.get('content-type','').split(';')[0]=='application/json',415)
 need(not req.headers.get('origin'),403)
 with lock:
  now=time.monotonic()
  while recent and now-recent[0]>60:recent.popleft()
  need(len(recent)<240,429)
  recent.append(now)
 data=bytearray()
 async for part in req.stream():
  need(len(data)+len(part)<=65536,413)
  data.extend(part)
 try:
  if req.headers.get('content-encoding')=='gzip':
   z=zlib.decompressobj(31);data=z.decompress(data,65537)
   need(len(data)<=65536 and z.eof and not z.unused_data,413)
  return json.loads(data)
 except (ValueError,RecursionError,zlib.error):raise HTTPException(400,'Invalid JSON')
@app.post(base+'telemetry')
@app.post(base+'telemetry/batch')
async def ingest(request:Request):
 rows=await payload(request)
 if not request.url.path.endswith('/batch'):rows=[rows]
 need(type(rows)==list and 1<=len(rows)<=32)
 return await rpc('write',[valid(x) for x in rows])
@app.post(base+'benchmarks')
async def submit(request:Request):
 admin(request)
 rows=await payload(request)
 need(type(rows)==list and 1<=len(rows)<=100)
 for x in rows:
  need(type(x)==dict and set(x)==set('browser version tabs method metric unit values'.split()))
  need(x['browser'] in ['Aero','Google Chrome','Microsoft Edge','Mozilla Firefox','Brave','Opera'])
  need(x['method'] in ['win-short-local','win-v1-local','win-v1-video1080','win-v1-video2160','directory-v1'])
  need(x['unit'] in ['MiB','%','ms','Wh','W'] and type(x['tabs'])==int and x['tabs'] in [0,1,5,10,20,50,100])
  need(isinstance(x['version'],str) and re.fullmatch(r'[0-9.]{3,32}',x['version']) and isinstance(x['metric'],str) and re.fullmatch('[a-zA-Z.]{1,25}',x['metric']))
  a=x.pop('values')
  need(type(a)==list and 5<=len(a)<=100 and all(type(v) in (int,float) and -1e9<v<1e9 for v in a))
  x.update(mean=statistics.mean(a),median=statistics.median(a),sd=statistics.stdev(a),n=len(a))
 return await rpc('benchmark',rows)
@app.get(base+'benchmarks')
async def benchmarks():return {'source':'controlled','rows':await rpc('benchmarks')}
@app.get(base+'admin')
async def private(request:Request):
 admin(request)
 return await rpc('admin')
@app.get('/admin')
def panel():return HTMLResponse(Path('admin.html').read_text(encoding='utf8'),headers={'Cache-Control':'no-store'})
@app.get('/healthz')
@app.get(base+'metrics/status')
async def health():
 await rpc('read')
 return {'status':'ok','minimum':10,'catalog':catalog}
@app.get(base+'metrics')
@app.get(base+'metrics/{view}')
async def public(view:str='summary',version:str='',metric:str='',tabs:int=-1,after:str='',before:str=''):
 need(view in 'live summary history compare versions hardware stability performance energy percentiles alerts'.split(),404)
 rows=await rpc('read')
 if view in ('hardware','stability','energy'):metric=view+'.'
 data=[x for x in rows if (not version or version==x['version']) and x['metric'].startswith(metric) and tabs in (-1,x['tabs']) and after<=x['date']<=(before or '9999')]
 if view=='alerts':
  alerts=[];last={}
  for x in sorted(data,key=lambda r:r['date']):
   k=x['metric'],x['tabs'],x['version'].partition('+')[2];p=last.get(k);last[k]=x
   if p and p['version']!=x['version'] and p['median']>0 and x['date']>p['date'] and min(p['n'],x['n'])>=30 and x['ci95'][0]>p['ci95'][1]:
    diff=100*(x['median']/p['median']-1)
    if diff>=float(os.getenv('ALERT_PERCENT','15')):alerts.append(dict(x,baseline=p['version'],change=diff))
  data=alerts
 return {'source':'voluntary','minimum':10,'rows':data,'status':'available' if data else 'insufficient'}
