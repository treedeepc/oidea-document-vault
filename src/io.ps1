$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$utf=[Text.UTF8Encoding]::new($false,$true)
function Read-Path {
    $s=$utf.GetString([Convert]::FromBase64String([Console]::ReadLine()))
    if ($s -notmatch '^[A-Za-z]:[\\/]' -or $s.Substring(2).Contains(':')) {throw 'Invalid path'}
    [IO.Path]::GetFullPath($s)
}
function Check-Item($p) {
    if ([IO.File]::GetAttributes($p) -band 1024) {throw 'Link not allowed'}
}
function Pack-Item($p,$name) {
    Check-Item $p
    $b=$utf.GetBytes($name)
    if (++$script:count -gt 4096 -or $b.Length -gt 4096) {throw 'Entry limit'}
    $w.Write([int]$b.Length)
    if ([IO.Directory]::Exists($p)) {
        $w.Write([int]-1)
        $w.Write($b)
        foreach ($child in [IO.Directory]::EnumerateFileSystemEntries($p)) {
            Pack-Item $child ($name+'/'+[IO.Path]::GetFileName($child))
        }
    } else {
        if (@(Get-Item -LiteralPath $p -Stream *).Count -gt 1) {throw 'Alternate stream'}
        $f=[IO.File]::OpenRead($p)
        try {
            $script:total+=$f.Length
            if ($script:total -gt 32MB) {throw 'Over 32 MiB'}
            $w.Write([int]$f.Length)
            $w.Write($b)
            $f.CopyTo($buf)
        } finally {$f.Dispose()}
    }
    [void]$items.Add(@($p,[IO.Directory]::Exists($p),[IO.File]::GetLastWriteTimeUtc($p)))
    if ($buf.Length -gt 36MB) {throw 'Archive too large'}
}
function Write-New($p,$b) {
    $out=[IO.File]::Open($p,'CreateNew')
    [void]$created.Add(@($p,$false))
    try {$out.Write($b,0,$b.Length); $out.Flush($true)} finally {$out.Dispose()}
    if ((Get-Digest ([IO.File]::ReadAllBytes($p))) -cne (Get-Digest $b)) {throw 'Write failed'}
}
$mode=[Console]::ReadLine()
$root=Read-Path
$src=Read-Path
if ($root -ine [IO.Directory]::GetCurrentDirectory().TrimEnd('\') -or !$src.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Outside project'}
$check=if ($mode -eq 'create-note') {[IO.Path]::GetDirectoryName($src)} else {$src}
for ($p=$check; $p; $p=[IO.Path]::GetDirectoryName($p)) {Check-Item $p}
function Get-Digest($bytes) {
    [Convert]::ToBase64String([Security.Cryptography.SHA256]::Create().ComputeHash($bytes))
}
$items=[Collections.ArrayList]::new()
function Get-Source {
    if ($mode -in 'pack','save') {
        $script:total=0
        $script:count=0
        $buf=[IO.MemoryStream]::new()
        $w=[IO.BinaryWriter]::new($buf)
        Pack-Item $src ([IO.Path]::GetFileName($src))
        return ,$buf.ToArray()
    }
    if ([IO.FileInfo]::new($src).Length -gt 37MB) {throw 'Archive too large'}
    return ,([IO.File]::ReadAllBytes($src))
}
