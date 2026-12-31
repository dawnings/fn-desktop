from pathlib import Path
from slint import until,shot
import subprocess
exec(Path('/tmp/playback.py').read_text().split('assert {app')[0])
def key(s):
 send(s)
 time.sleep(.4)
until(lambda:Path('tmp/desktop/shell.sock.keys').exists(),'shell')
print(api('apps'),flush=True)
assert api('apps')[-1]['id']=='monitor'
def url(i):return 'rtsp://sample:dummy@127.0.0.1:18554/'+str(i)
rows=[dict(name=name,group='一楼',slot=i+1,main=url(3),sub=url(i)) for i,name in enumerate(['大厅','东门','车库'])]
rows+=[dict(name='后门',group='一楼',slot=4,main='rtsp://127.0.0.1:18555/0',sub=''),dict(name='走廊',group='二楼',slot=1,main=url(2),sub='')]
for n in [1,6,8,9,16,4]:
 r=api('monitor',layout=n,seconds=5,cameras=rows if n==4 else rows[:1])
 assert r['layout']==n and 'dummy' not in str(r)
assert 'rtsp' not in str(api('monitor'))
key('Right');key('Right');key('Select');time.sleep(.6);key('Up')
time.sleep(4);shot('grid')
print(Path('connections').read_text(),flush=True)
key('Right');key('Select');time.sleep(3);shot('zoom')
assert '3' in Path('connections').read_text()
key('Back');time.sleep(3);shot('return')
Path('down').touch();time.sleep(7);shot('lost');Path('down').unlink()
count=Path('connections').read_text().count('1')
time.sleep(9);shot('recover');assert Path('connections').read_text().count('1')>count
key('Up');time.sleep(8);shot('rotate')
key('Back');time.sleep(1)
assert not subprocess.run(['pgrep','-u','daemon','-x','decode']).returncode==0
print('monitor OK')
