"""Integration test. Run only on a Windows test desktop."""
import ctypes as c,os,tempfile,time,pathlib,threading,subprocess,http.server,psutil
from ctypes import wintypes as w
u=c.windll.user32
u.GetDlgItem.argtypes=[w.HWND,c.c_int]
u.GetDlgItem.restype=w.HWND
u.SendMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
logs=[]
class Site(http.server.BaseHTTPRequestHandler):
 def do_GET(self):
  logs.append((self.path,self.headers.get("Cookie")))
  self.send_response(200)
  if self.path.startswith("/set/"):self.send_header("Set-Cookie","test="+self.path[5:]+"; Path=/; HttpOnly")
  self.send_header("Content-Type","text/html")
  self.end_headers()
  self.wfile.write(b'<form action="/search"><input name="q"></form><div style="display:grid;grid-template-columns:1fr 1fr"><div>First</div><div>Second</div></div>')
srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),Site)
threading.Thread(target=srv.serve_forever,daemon=True).start()
base='http://127.0.0.1:'+str(srv.server_port)
running=[]
def launch(root,name,path,mode="normal",channel="Dev"):
 d=root/'Aero'/'User Data'/channel/name
 if mode=="normal":d.mkdir(parents=True,exist_ok=True)
 env=dict(os.environ,LOCALAPPDATA=str(root),AERO_DEV_DIR=name,AERO_DEV_MODE=mode,AERO_DEV_CHANNEL=channel,AERO_DEV_NAME=name)
 p=subprocess.Popen(["AeroMotor.exe",base+path],env=env)
 running.append(p)
 windows=[]
 @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
 def cb(h,l):
  pid=w.DWORD()
  u.GetWindowThreadProcessId(h,c.byref(pid))
  if pid.value==p.pid and u.GetDlgItem(h,5):windows.append(h)
  return True
 for _ in range(600):
  u.EnumWindows(cb,0)
  if windows:
   h=windows[-1]
   if ready(h):return h,p
  time.sleep(.02)
 raise Exception("Timeout")
def ready(h):
 buf=c.create_unicode_buffer(1024)
 u.SendMessageW(u.GetDlgItem(h,5),13,1024,c.addressof(buf))
 return "Primer dibujo" in buf.value
def navigate(h,path):
 buf=c.create_unicode_buffer(base+path)
 u.SendMessageW(u.GetDlgItem(h,4),12,0,c.addressof(buf))
 u.SendMessageW(h,273,3,0)
 for _ in range(300):
  if ready(h):return
  time.sleep(.02)
 raise Exception("Page timeout")
def close(h,p):
 u.SendMessageW(h,16,0,0);p.wait(6)
with tempfile.TemporaryDirectory() as folder:
 root=pathlib.Path(folder)
 try:
  a,p=launch(root,'Default','/set/A')
  b,q=launch(root,'Profile 1','/set/B')
  print('RAM bytes',*[psutil.Process(proc.pid).memory_info().private for proc in [p,q]])
  navigate(a,'/check/A');navigate(b,'/check/B')
  assert ('/check/A','test=A') in logs and ('/check/B','test=B') in logs,logs
  u.SendMessageW(a,273,15,0)
  data=root/'Aero'/'User Data'/'Dev'
  assert (data/'Default'/'favorites.bin').exists() and not (data/'Profile 1'/'favorites.bin').exists()
  assert b'/check/A' not in (data/'Default'/'history.bin').read_bytes()
  for mode in ('guest','incognito'):
   before={x:x.read_bytes() for x in data.rglob('*.bin')}
   g,r=launch(root,'Default','/'+mode,mode)
   close(g,r)
   assert ('/'+mode,None) in logs
   assert before=={x:x.read_bytes() for x in data.rglob('*.bin')}
  g,r=launch(root,'Default','/beta',channel='Beta')
  assert ('/beta',None) in logs
  close(g,r)
  p.terminate();p.wait(5)
  a,p=launch(root,'Default','/restart')
  assert (data/'Default'/'favorites.bin').exists()
  assert ('/restart',None) in logs
  close(a,p);close(b,q)
  print('OK simultaneous profiles, session cookies, guest, incognito, channel, encrypted history, restart after termination')
 finally:
  for proc in running:
   if proc.poll()==None:proc.terminate();proc.wait(6)
  srv.shutdown()
