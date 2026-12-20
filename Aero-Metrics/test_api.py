import unittest,gzip,json,time
from fastapi.testclient import TestClient
import server
client=TestClient(server.app)
report=dict(session='a'*32,version='0.2.0',tabs=1,metrics={'memory.private':100})
async def fake(op,body=None):return [] if op=='read' else {'ok':True}
class Check(unittest.TestCase):
 def setUp(self):
  self.orig=server.rpc;server.rpc=fake
 def tearDown(self):server.rpc=self.orig
 def test_reject(self):
  for r in [dict(report,url='example'),dict(report,metrics={'domain':1}),dict(report,metrics={'cpu.total':101}),dict(report,session='abc'),dict(report,tabs=True)]:
   self.assertEqual(client.post('/api/v1/telemetry',json=r).status_code,422)
 def test_empty(self):self.assertEqual(client.get('/api/v1/metrics').json()['rows'],[])
 def test_admin(self):self.assertEqual(client.get('/api/v1/admin').status_code,403)
 def test_batch(self):
  h={'content-type':'application/json','content-encoding':'gzip'}
  self.assertEqual(client.post('/api/v1/telemetry/batch',content=gzip.compress(json.dumps([report]).encode()),headers=h).status_code,200)
  self.assertEqual(client.post('/api/v1/telemetry',content=gzip.compress(b' '*70000),headers=h).status_code,413)
 def test_limits(self):
  self.assertEqual(client.post('/api/v1/telemetry/batch',json=[report]*33).status_code,422)
 def test_validation_speed(self):
  for n in (100,1000,10000,100000,1000000):
   start=time.perf_counter()
   for _ in range(n):server.valid(report)
   print(n,round(time.perf_counter()-start,4),'s schema only')
if __name__=='__main__':unittest.main()