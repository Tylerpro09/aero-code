import subprocess,threading,http.server,ctypes as c,time,psutil
from ctypes import wintypes as w
u=c.windll.user32
u.GetDlgItem.argtypes=[w.HWND,c.c_int]
u.GetDlgItem.restype=w.HWND
u.SendMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
class Page(http.server.BaseHTTPRequestHandler):
 def do_GET(self):
  self.send_response(200)
  self.send_header('Content-Type','text/html; charset=utf-8')
  self.end_headers()
  self.wfile.write(b'<h1>Aero HTML</h1>'+b'<p>Texto de prueba con <a href="/next">enlace</a></p>'*100)
srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),Page)
threading.Thread(target=srv.serve_forever,daemon=True).start()
start=time.perf_counter()
p=subprocess.Popen(['AeroMotor.exe','http://127.0.0.1:%s/'%srv.server_port])
@c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
def cb(h,l):
 pid=w.DWORD()
 u.GetWindowThreadProcessId(h,c.byref(pid))
 if pid.value==p.pid and u.GetDlgItem(h,5):found.append(h)
 return True
try:
 for k in range(500):
  found=[]
  u.EnumWindows(cb,0)
  if found:
   h=found[0];buf=c.create_unicode_buffer(512)
   u.SendMessageW(u.GetDlgItem(h,5),13,512,c.addressof(buf))
   if 'Primer dibujo' in buf.value:
    proc=psutil.Process(p.pid)
    print('launch_ms',round((time.perf_counter()-start)*1000),'private_MiB',round(proc.memory_info().private/1048576,2),'children',[i.name() for i in proc.children(recursive=True)],buf.value)
    u.PostMessageW(h,16,0,0)
    p.wait(3)
    break
  if p.poll()!=None:raise Exception(p.returncode)
  time.sleep(.02)
 else:raise Exception('Window timeout')
finally:
 if p.poll()==None:p.terminate()
 srv.shutdown()
