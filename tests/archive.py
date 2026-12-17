from pathlib import Path
import base64, subprocess, tempfile
script = (Path(__file__).resolve().parents[1]/'src/archive.ps1').read_text()
assert len(script.encode()) <= 4096

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    def run(mode, path, ok=True):
        data = '\n'.join([mode, *[base64.b64encode(str(p).encode()).decode() for p in (root,path)]])
        r = subprocess.run(['powershell.exe','-NoLogo','-NoProfile','-NonInteractive','-Command',script],
            cwd=root, input=data.encode(), capture_output=True)
        assert (r.returncode == 0) == ok, (mode, path, r.stderr.decode('gbk','replace'))
    folder = root/'我的 [资料] & 文档'
    (folder/'空目录').mkdir(parents=True)
    note = folder/'测试.md'
    note.write_bytes(bytes(range(256)))
    for src in [note,folder]:
        run('protect',src)
        arc=Path(str(src)+'.oivault')
        original=arc.read_bytes()
        assert note.read_bytes() not in original
        run('protect',src,False)
        assert original==arc.read_bytes()
        run('restore',arc)
        dest=Path(str(arc)+'.restored')/src.name
        if src==folder:
            assert (dest/'空目录').is_dir()
            dest=dest/note.name
        assert dest.read_bytes()==note.read_bytes()==bytes(range(256))
        run('restore',arc,False)
        bad=root/'bad.oivault'
        bad.write_bytes(original[:-1]+bytes([original[-1]^1]))
        run('restore',bad,False)
        assert not Path(str(bad)+'.restored').exists()
    run('protect',root,False)
    run('protect',root.parent,False)
    print('Archive tests passed')
