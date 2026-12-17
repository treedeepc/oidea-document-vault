$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
Add-Type -AssemblyName System.Security
Add-Type -AssemblyName System.IO.Compression
function Read-Path {
    $s=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::ReadLine()))
    if ($s -notmatch '^[A-Za-z]:[\\/]' -or $s.Substring(2).Contains(':')) {throw 'Invalid path'}
    [IO.Path]::GetFullPath($s)
}
function Check-Item($p) {
    if ([IO.File]::GetAttributes($p) -band 1024) {throw 'Link not allowed'}
}
function Add-ItemBytes($p,$name) {
    Check-Item $p
    if (++$script:count -gt 4096) {throw 'Too many entries'}
    if ([IO.Directory]::Exists($p)) {
        $null=$zip.CreateEntry($name+'/')
        foreach ($child in [IO.Directory]::EnumerateFileSystemEntries($p)) {
            Add-ItemBytes $child ($name+'/'+[IO.Path]::GetFileName($child))
        }
    } else {
        $f=[IO.File]::OpenRead($p)
        try {
            $script:total+=$f.Length
            if ($script:total -gt 32MB) {throw 'Over 32 MiB'}
            $w=$zip.CreateEntry($name,[IO.Compression.CompressionLevel]::NoCompression).Open()
            try {$f.CopyTo($w)} finally {$w.Dispose()}
        } finally {$f.Dispose()}
    }
}
$mode=[Console]::ReadLine()
$root=Read-Path
$src=Read-Path
if ($root -ine [IO.Directory]::GetCurrentDirectory().TrimEnd('\') -or !$src.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Outside project'}
for ($p=$src; $p; $p=[IO.Path]::GetDirectoryName($p)) {Check-Item $p}
$entropy=[Text.Encoding]::ASCII.GetBytes('treedeep.vault.v1')
if ($mode -eq 'protect') {
    $total=0
    $count=0
    $buf=[IO.MemoryStream]::new()
    $zip=[IO.Compression.ZipArchive]::new($buf,1,$true)
    Add-ItemBytes $src ([IO.Path]::GetFileName($src))
    $zip.Dispose()
    $bytes=[Security.Cryptography.ProtectedData]::Protect($buf.ToArray(),$entropy,0)
    $dest=$src+'.oivault'
    $tmp=[IO.Path]::Combine([IO.Path]::GetDirectoryName($src),[IO.Path]::GetRandomFileName())
    $out=[IO.File]::Open($tmp,'CreateNew')
    try {
        try {$out.Write($bytes,0,$bytes.Length)} finally {$out.Dispose()}
        [IO.File]::Move($tmp,$dest)
    } finally {if ([IO.File]::Exists($tmp)) {[IO.File]::Delete($tmp)}}
} elseif ($mode -eq 'restore' -and $src.EndsWith('.oivault')) {
    if ([IO.FileInfo]::new($src).Length -gt 40MB) {throw 'Archive too large'}
    $raw=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($src),$entropy,0)
    $zip=[IO.Compression.ZipArchive]::new([IO.MemoryStream]::new($raw),0)
    $dest=$src+'.restored'
    if (Test-Path -LiteralPath $dest) {throw 'Destination exists'}
    $total=0
    foreach ($e in $zip.Entries) {
        $total+=$e.Length
        if ($total -gt 32MB -or $e.FullName -match '(^/|\\|:|(^|/)\.{1,2}(/|$))') {throw 'Invalid archive'}
    }
    $null=New-Item -ItemType Directory -Path $dest
    foreach ($e in $zip.Entries) {
        $path=[IO.Path]::Combine($dest,$e.FullName)
        if ($e.FullName.EndsWith('/')) {
            $null=[IO.Directory]::CreateDirectory($path)
        } else {
            $out=[IO.File]::Open($path,'CreateNew')
            try {$e.Open().CopyTo($out)} finally {$out.Dispose()}
        }
    }
    $zip.Dispose()
} else {throw 'Invalid operation'}
