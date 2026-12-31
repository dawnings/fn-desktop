"""Local x86 staging only. Do not publish unsigned packages."""
from pathlib import Path
import tarfile,zipfile,io,json,hashlib
root=Path('dist/x86_64/generic')
pkgs=list(root.glob('fn-desktop*x86-0.6.0-1.fpk'))+[Path('../飞牛影视')/root/'fn-desktop-film-x86-0.6.0-1.fpk',Path('../飞牛串流')/root/'fn-desktop-stream.fpk',Path('../飞牛游戏厅')/root/'fn-desktop-arcade.fpk']
assert len(pkgs)==6
dst=Path('dist/fn-desktop-x86_64-0.6.0-1-debug.zip')
tmp=dst.with_suffix('.part')
with zipfile.ZipFile(tmp,'w') as z:
 sums=[]
 for p in pkgs:
  with tarfile.open(p,'r:gz')as t:
   m=dict(tuple(part.strip() for part in l.split('=',1))for l in t.extractfile('manifest').read().decode().splitlines() if '='in l)
   assert m['platform']=='x86' and json.load(t.extractfile('config/privilege'))['defaults']['run-as']=='package'
   with tarfile.open(fileobj=io.BytesIO(t.extractfile('app.tgz').read()))as app:
    paths=app.getnames()
    assert not any('tv-sign.json' in s or s.endswith('.log') or s.endswith('.sock') or s.endswith('fixture.sh') for s in paths)
    if 'stream' in p.name:assert any(s.endswith('usr/bin/moonlight') for s in paths)
    print(m['appname'],m['version'],len(paths))
  z.write(p,p.name)
  sums.append(hashlib.sha256(p.read_bytes()).hexdigest()+'  '+p.name)
 z.write('docs/architecture-016/x86-06.md','README.md')
 z.writestr('SHA256SUMS','\n'.join(sums)+'\n')
with zipfile.ZipFile(tmp) as z:assert z.testzip() is None
tmp.replace(dst)
print(dst,dst.stat().st_size)
