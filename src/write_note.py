import os,sys,stat,base64,hashlib,tempfile
from pathlib import Path

def need(ok):
    if not ok: raise ValueError("Invalid path, size or contents")

def line(): return sys.stdin.buffer.readline().strip()
def path(): return Path(base64.b64decode(line(),validate=True).decode())
def digest(b): return base64.b64encode(hashlib.sha256(b).digest())

mode=line()
root,src=path(),path()
need(root==Path.cwd() and root in src.parents and '..' not in src.parts)
for p in (src,*src.parents): need(not p.is_symlink())
def write(p,data):
    with p.open('xb') as f:
        f.write(data)
        f.flush()
        os.fsync(f.fileno())
    need(p.read_bytes()==data)

if mode in (b'create-note', b'update-note'):
    need(src.name.endswith('.md.oivault'))
    before,after=line(),line()
    raw=base64.b64decode(sys.stdin.buffer.read(),validate=True)
    need(raw.startswith((b'OIVAULT2',b'OIVAULT3')) and digest(raw)==after)
    os.umask(0o077)
    with tempfile.TemporaryDirectory(dir=src.parent) as temp:
        target=Path(temp)/'encrypted'
        write(target,raw)
        if mode==b'create-note':
            need(not os.path.lexists(src.with_suffix('')))
            os.link(target,src)
        else:
            info=src.lstat()
            need(stat.S_ISREG(info.st_mode) and info.st_nlink==1 and info.st_size<=2<<20 and digest(src.read_bytes())==before)
            os.replace(target,src)
else: raise ValueError("Unknown operation")
