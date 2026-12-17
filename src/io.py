import os,sys,io,stat,struct,base64,hashlib,tempfile,ctypes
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
count=total=0
buf=io.BytesIO()
items=[]
def pack(p,name):
    global count,total
    count+=1
    info=p.lstat()
    directory=stat.S_ISDIR(info.st_mode)
    need(count<=4096 and (directory or (stat.S_ISREG(info.st_mode) and info.st_nlink==1)))
    raw=name.encode()
    need(len(raw)<=4096)
    size=0xffffffff if directory else info.st_size
    if not directory:
        total+=size
        need(total<=32<<20)
    buf.write(struct.pack('<II',len(raw),size))
    buf.write(raw)
    if directory:
        for child in sorted(p.iterdir()): pack(child,name+'/'+child.name)
    else:
        with p.open('rb') as f:
            data=f.read(size+1)
            need(len(data)==size)
            buf.write(data)
    need(buf.tell()<=36<<20)
    items.append((p,directory,info.st_ino,info.st_mtime_ns))

def source():
    if mode in (b'pack',b'save'):
        pack(src,src.name)
        return buf.getvalue()
    need(src.is_file() and src.stat().st_size<=37<<20)
    return src.read_bytes()

def write(p,data):
    with p.open('xb') as f:
        f.write(data)
        f.flush()
        os.fsync(f.fileno())
    need(p.read_bytes()==data)

def publish(a,b):
    lib=ctypes.CDLL(None)
    x,y=os.fsencode(a),os.fsencode(b)
    if sys.platform=='darwin' and lib.renamex_np(x,y,4)==0: return
    if sys.platform=='linux' and hasattr(lib,'renameat2') and lib.renameat2(-100,x,-100,y,1)==0: return
    # Mounted volumes may lack exclusive rename. Use exclusive creates.
    if a.is_dir():
        b.mkdir()
        for child in a.iterdir(): publish(child,b/child.name)
    else: write(b,a.read_bytes())

if mode==b'peek':
    need(src.is_file())
    with src.open('rb') as f: sys.stdout.buffer.write(base64.b64encode(f.read(198)))
elif mode in (b'pack',b'read'):
    sys.stdout.buffer.write(base64.b64encode(source()))
else:
    need(mode in (b'save',b'extract'))
    os.umask(0o077)
    before,after=line(),line()
    raw=base64.b64decode(sys.stdin.buffer.read(),validate=True)
    need(digest(raw)==after)
    save=mode==b'save'
    dest=Path(str(src)+'.oivault') if save else src.with_suffix('')
    need(not os.path.lexists(dest))
    with tempfile.TemporaryDirectory(dir=src.parent) as temp:
        target=Path(temp)/dest.name
        if save: write(target,raw)
        else:
            stream=io.BytesIO(raw)
            while stream.tell()<len(raw):
                n,size=struct.unpack('<II',stream.read(8))
                parts=stream.read(n).decode().split('/')
                need(all(c not in ('','.','..') for c in parts))
                p=target.joinpath(*parts[1:])
                if size==0xffffffff: p.mkdir()
                else: write(p,stream.read(size))
        need(digest(source())==before)
        publish(target,dest)
        if save:
            for p,d,i,t in items:
                s=p.lstat()
                need(s.st_ino==i and (d or s.st_mtime_ns==t))
                if d: p.rmdir()
                else: p.unlink()
        else: src.unlink()
