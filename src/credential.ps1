$ErrorActionPreference = 'Stop'
try {
    Add-Type -AssemblyName System.Security
    $dir = [IO.Path]::Combine([Environment]::GetFolderPath('LocalApplicationData'), 'TreeDeep', 'DocumentVault')
    $file = [IO.Path]::Combine($dir, 'password.dpapi')
    $scope = [Security.Cryptography.DataProtectionScope]::CurrentUser
    $op = [Console]::ReadLine()
    if ($op -eq 'get') {
        if (![IO.File]::Exists($file)) { exit 3 }
        $plain = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($file), $null, $scope)
        [Console]::Write([Convert]::ToBase64String($plain))
    } elseif ($op -eq 'set') {
        $plain = [Convert]::FromBase64String([Console]::ReadLine())
        $blob = [Security.Cryptography.ProtectedData]::Protect($plain, $null, $scope)
        [void][IO.Directory]::CreateDirectory($dir)
        $tmp = [IO.Path]::Combine($dir, [IO.Path]::GetRandomFileName())
        try {
            [IO.File]::WriteAllBytes($tmp, $blob)
            if ([IO.File]::Exists($file)) { [IO.File]::Replace($tmp, $file, [NullString]::Value) }
            else { [IO.File]::Move($tmp, $file) }
        } finally { [IO.File]::Delete($tmp) }
    } elseif ($op -eq 'clear') {
        [IO.File]::Delete($file)
    } else { exit 1 }
} catch { exit 1 }
finally { if ($plain) { [Array]::Clear($plain, 0, $plain.Length) } }
exit 0
