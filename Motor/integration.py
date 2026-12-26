import subprocess,threading,http.server,ctypes as c,time,psutil
from ctypes import wintypes as w
u=c.windll.user32
u.GetDlgItem.argtypes=[w.HWND,c.c_int]
u.GetDlgItem.restype=w.HWND
u.SendMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
import struct,zlib
def chunk(k,d):
 return struct.pack('>I',len(d))+k+d+struct.pack('>I',zlib.crc32(k+d))
png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',64,32,8,2,0,0,0))+chunk(b'IDAT',zlib.compress((b'\x00'+b'\x01\xb0\x70'*64)*32))+chunk(b'IEND',b'')
seen=[]
class Page(http.server.BaseHTTPRequestHandler):
 def do_GET(self):
  seen.append(self.path)
  self.send_response(200)
  if self.path in ('/pic.png','/style.css'):
   self.send_header('Content-Type','image/png' if self.path.endswith('png') else 'text/css')
   self.end_headers()
   self.wfile.write(png if self.path.endswith('png') else b'#title{color:#005577;font-size:26px}')
   return
  self.send_header('Content-Type','text/html; charset=utf-8')
  self.end_headers()
  self.wfile.write(b"""<link rel="stylesheet" href="/style.css"><h1 id="title">Test</h1><img src="/pic.png" alt="Imagen"><script>document.getElementById('title').textContent='Aero '+(3+4);</script>""")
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
    for attempt in range(200):
     if '/pic.png' in seen:break
     time.sleep(.03)
    assert '/pic.png' in seen and '/style.css' in seen, seen
    def title():
     u.SendMessageW(h,13,512,c.addressof(buf))
     return buf.value
    def click(button,expected):
     u.SendMessageW(h,273,button,0)
     for i in range(120):
      if expected in title():return
      time.sleep(.025)
     raise AssertionError((button,title()))
    click(6,'aero://inicio')
    click(7,'127.0.0.1')
    click(8,'1 de 1')
    assert 'aero://inicio' in title()
    print('OK CSS, PNG, tabs',seen)
    u.PostMessageW(h,16,0,0)
    p.wait(3)
    break
  if p.poll()!=None:raise Exception(p.returncode)
  time.sleep(.02)
 else:raise Exception('Window timeout')
finally:
 if p.poll()==None:p.terminate()
 srv.shutdown()

