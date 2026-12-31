from pathlib import Path
exec(Path('/tmp/playback.py').read_text().split('assert {app')[0])
for name,marker in [('stream','Sunshine 主机'),('monitor','画面位置'),('film','切换服务器'),('live','频道订阅'),('arcade','平台与核心')]:
 c=Gateway('localhost')
 c.request('GET','/app/fn-desktop/api/panel/'+name,headers={'X-Trim-Userid':'1000','X-Trim-Isadmin':'true'})
 res=c.getresponse()
 assert res.status==200 and "sandbox allow-scripts" in res.getheader('content-security-policy'),name
 assert marker in res.read().decode(),name
 print(name,'packaged UI OK',flush=True)
def stream(**data):return api('settings/stream',**data)
assert stream(action='add',host='test.local')['hosts']==['test.local']
assert stream(action='save',resolution='1080',fps=60,bitrate=20,latency='fast',multi=True)['multi']
assert stream()['bitrate']==20
assert len(stream(action='pair',host='test.local')['pin'])==4
time.sleep(3)
assert stream(action='status')['status']=='paired'
assert not stream(action='remove',host='test.local')['hosts']
assert api('settings/film',quick=True)['quick']
assert api('settings/film')['quick']
assert api('settings/arcade',rom='/tmp/rom',bios='',saves='',cores=['']*5,mapping=list('ABXY'))
assert api('settings/arcade')['rom']=='/tmp/rom'
assert api('live',m3u='#EXTM3U\n#EXTINF:-1,Example\nhttp://127.0.0.1:18080/video')['count']==1
assert api('settings/live',xml='<tv><channel id="1"><display-name>Example</display-name></channel><programme channel="1" start="20260101150000 +0800"><title>Test</title></programme></tv>')['programs'][0][0]=='Example'
r=api('monitor',layout=4,seconds=5,cameras=[dict(name='Example',group='Test',slot=1,main='rtsp://sample:dummy@127.0.0.1:18554/1',sub='')])
assert 'dummy' not in str(r)
for i in range(24):
 v=api('settings/monitor',id=r['cameras'][0]['id'])
 if v['frame']:break
 time.sleep(.4)
else:raise AssertionError('preview failed')
import base64
assert len(base64.b64decode(v['frame']))==320*180*3
time.sleep(5)
import subprocess
assert subprocess.run(['pgrep','-x','decode']).returncode==1
print('Configuration, simulated pairing, XMLTV, RTSP preview and decoder release OK')
