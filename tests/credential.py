"""Exercise the Windows helper in an isolated temporary directory."""
import base64
from pathlib import Path
import subprocess
import tempfile
import sys

if sys.platform != "win32":
    sys.exit(0)

source = Path("src/credential.ps1").read_text("utf-8")
with tempfile.TemporaryDirectory() as directory:
    key = "[Environment]::GetFolderPath('LocalApplicationData')"
    assert source.count(key) == 1
    script = source.replace(key, "'" + directory.replace("'", "''") + "'")

    def run(mode, data=b"", status=0):
        p = subprocess.run(["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive",
                            "-Command", script], input=mode + b"\n" + data + b"\n",
                           capture_output=True, check=False)
        assert p.returncode == status, (mode, p.returncode)
        assert not p.stderr
        return p.stdout

    run(b"get", status=3)
    for password in ["  测试密码!  ", "test-replace-2026"]:
        raw = password.encode()
        encoded = base64.b64encode(raw)
        assert not run(b"set", encoded)
        blob = next(Path(directory).rglob("*.dpapi")).read_bytes()
        assert raw not in blob and encoded not in blob
        assert run(b"get") == encoded
    run(b"clear")
    run(b"get", status=3)
    print("DPAPI save, replace, read and clear passed")
