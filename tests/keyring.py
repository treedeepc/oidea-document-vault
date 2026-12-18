"""Run on Linux with a unique, disposable kernel key."""
import base64
import subprocess
import sys
import uuid
from pathlib import Path

source = Path("src/credential.py").read_text("utf-8")
assert source.count("treedeep.vault:global-password") == 1
source = source.replace("treedeep.vault:global-password", "test." + uuid.uuid4().hex)
source = source.replace("/usr/bin/secret-tool", "/nonexistent-secret-tool")
assert sys.platform == "linux"


def request(op, data=b"", status=0):
    p = subprocess.run([sys.executable, "-I", "-c", source],
                       input=op + b"\n" + data + b"\n", capture_output=True)
    assert p.returncode == status, (op, p.returncode)
    return p.stdout


assert request(b"get", status=3) == b"session:"
try:
    for value in ["临时密码测试", "x" * 1024 + "\n" + "🌱" * 40]:
        encoded = base64.b64encode(value.encode())
        request(b"set", encoded)
        assert request(b"get") == b"session:" + encoded
finally:
    request(b"clear")
assert request(b"get", status=3) == b"session:"
print("Linux user keyring passed")
