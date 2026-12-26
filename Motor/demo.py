import subprocess,threading,http.server,ctypes as c,time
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
  if self.path in ('/silence.wav','/test.avi'):
   self.send_header('Content-Type','video/x-msvideo' if self.path.endswith('avi') else 'audio/wav')
   self.end_headers()
   self.wfile.write(open(self.path[1:],'rb').read())
   return
  self.send_header('Content-Type','text/html; charset=utf-8')
  self.end_headers()
  self.wfile.write("""<link rel="stylesheet" href="/style.css">
  <style>.ok{color:#15685e;font-weight:bold}</style>
  <h1 id="title">Aero Motor · Prueba local</h1><p class="ok" id="calc">Esperando el cálculo</p>
  <script>const total=6*7;document.querySelector('#calc').textContent='Resultado de 6 × 7 = '+total;</script>
  <p>El encabezado usa una hoja de estilos externa. Debajo debe aparecer un rectángulo verde.</p>
  <img src="/pic.png" alt="Cargando PNG">
  <h2>Audio de prueba sin sonido</h2><audio src="/silence.wav"></audio>
  <h2>Vídeo de prueba de dos segundos</h2><video src="/test.avi"></video>
  <p>Usa F8 para pausar y Esc para detener.</p>""".encode())
with http.server.ThreadingHTTPServer(('127.0.0.1',0),Page) as srv:
 threading.Thread(target=srv.serve_forever,daemon=True).start()
 subprocess.run(['AeroMotor.exe','http://127.0.0.1:%s/'%srv.server_port])
 srv.shutdown()

