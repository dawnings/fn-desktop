import socketserver,subprocess,re,time,struct
from pathlib import Path
def sample(source):
 data=subprocess.check_output(['ffmpeg','-loglevel','error','-f','lavfi','-i',source+'=size=480x270:rate=10','-frames:v','12','-c:v','libx264','-threads','1','-tune','zerolatency','-preset','ultrafast','-x264-params','keyint=10:slices=1','-f','h264','-'])
 return re.split(b'\x00\x00\x00?\x01',data)[1:]
streams=[sample(x) for x in ['testsrc2','smptebars','rgbtestsrc','testsrc']]
class Source(socketserver.StreamRequestHandler):
 def handle(self):
  while True:
   line=self.rfile.readline()
   if not line:return
   method,url,_=line.decode().split()
   headers={}
   while (h:=self.rfile.readline().strip()):
    k,v=h.decode().split(':',1);headers[k]=v.strip()
   extra='Session: 4711\r\n'
   body=''
   if method=='OPTIONS':extra='Public: OPTIONS, DESCRIBE, SETUP, PLAY, TEARDOWN\r\n'
   if method=='DESCRIBE':
    idx=int(url.rstrip('/').split('/')[-1])
    body='v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\ns=Test\r\nc=IN IP4 127.0.0.1\r\nt=0 0\r\nm=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=control:trackID=0\r\n'
    extra='Content-Type: application/sdp\r\n'
   if method=='SETUP':extra+='Transport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n'
   self.wfile.write(('RTSP/1.0 200 OK\r\nCSeq: '+headers['CSeq']+'\r\n'+extra+'Content-Length: '+str(len(body))+'\r\n\r\n'+body).encode())
   if method=='PLAY':break
  seq=t=0
  with open('connections','a') as f:print(idx,file=f)
  while True:
   if idx==1 and Path('down').exists():return
   for nal in streams[idx]:
    frame=nal[0]&31 in (1,5)
    self.wfile.write(struct.pack('!BBHBBHII',36,0,len(nal)+12,128,224 if frame else 96,seq%65536,t,12345)+nal)
    seq+=1
    if frame:time.sleep(.1);t+=9000
class Server(socketserver.ThreadingTCPServer):
 allow_reuse_address=True
 def handle_error(self,*args):pass
Server(('127.0.0.1',18554),Source).serve_forever()
