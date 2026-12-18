"""Only the operation and base64 payload cross stdin. Never put a password in argv."""
import ctypes as c
import errno
import os
import subprocess
import sys


def mac(op, data):
    security = c.CDLL('/System/Library/Frameworks/Security.framework/Security')
    service = b'treedeep.vault'
    account = b'global-password'
    key = (None, len(service), service, len(account), account)
    size, raw, item = c.c_uint32(), c.c_void_p(), c.c_void_p()
    status = security.SecKeychainFindGenericPassword(
        *key, c.byref(size), c.byref(raw), c.byref(item))
    if status == -25300:  # errSecItemNotFound
        if op == 'get':
            return 3
        if op == 'clear':
            return 0
        return int(security.SecKeychainAddGenericPassword(*key, len(data), data, None) != 0)
    if status:
        return 1
    try:
        if op == 'get':
            sys.stdout.buffer.write(c.string_at(raw, size.value))
            return 0
        if op == 'clear':
            return int(security.SecKeychainItemDelete(item) != 0)
        return int(security.SecKeychainItemModifyAttributesAndData(item, None, len(data), data) != 0)
    finally:
        security.SecKeychainItemFreeContent(None, raw)
        c.CDLL('/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation').CFRelease(item)


def user_keyring(op, data):
    # KEY_SPEC_USER_KEYRING is shared by processes of this uid, in kernel memory.
    ring = -4
    name = b'treedeep.vault:global-password'
    lib = c.CDLL('libkeyutils.so.1', use_errno=True)
    if lib.keyctl_get_keyring_ID(ring, 1) < 0:
        return 1
    if op == 'set':
        return int(lib.add_key(b'user', name, data, c.c_size_t(len(data)), ring) < 0)
    key = lib.keyctl_search(ring, b'user', name, 0)
    if key < 0:
        if c.get_errno() != errno.ENOKEY:
            return 1
        if op == 'get':
            sys.stdout.buffer.write(b'session:')
            return 3
        return 0
    if op == 'clear':
        return int(lib.keyctl_unlink(key, ring) != 0)
    buf = c.create_string_buffer(1580)  # base64(1024 password + newline + 160 hint bytes)
    count = lib.keyctl_read(key, buf, c.c_size_t(len(buf)))
    if not 0 < count <= len(buf):
        return 1
    sys.stdout.buffer.write(b'session:' + buf.raw[:count])
    return 0


def linux(op, data):
    if not os.path.isfile('/usr/bin/secret-tool'):
        return user_keyring(op, data)
    actions = {'get': ['lookup'], 'clear': ['clear'],
               'set': ['store', '--label=TreeDeep Document Vault']}
    cmd = ['/usr/bin/secret-tool', *actions[op], 'application', 'treedeep.vault',
           'purpose', 'global-password']
    result = subprocess.run(cmd, input=data, capture_output=True, timeout=20)
    if op == 'get':
        if result.returncode == 1 and not result.stderr:
            return 3
        if result.returncode == 0:
            sys.stdout.buffer.write(result.stdout.rstrip(b'\n'))
    return int(result.returncode != 0)


try:
    action = sys.stdin.buffer.readline().strip().decode('ascii')
    if action not in ('get', 'set', 'clear'):
        sys.exit(1)
    value = sys.stdin.buffer.readline().strip() if action == 'set' else b''
    sys.exit((mac if sys.platform == 'darwin' else linux)(action, value))
except Exception:
    sys.exit(1)
