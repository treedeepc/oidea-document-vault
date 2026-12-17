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
if ($mode -eq 'peek') {
    $file=[IO.File]::OpenRead($src)
    try {
        $prefix=[IO.BinaryReader]::new($file).ReadBytes(198)
        [Console]::Write([Convert]::ToBase64String($prefix))
    } finally {$file.Dispose()}
    exit 0
}
if ($mode -in 'pack','read') {
    [Console]::Write([Convert]::ToBase64String((Get-Source)))
    exit 0
}
if ($mode -notin 'save','extract') {throw 'Bad operation'}
$before=[Console]::ReadLine()
$after=[Console]::ReadLine()
$raw=[Convert]::FromBase64String([Console]::In.ReadToEnd())
if ((Get-Digest $raw) -cne $after) {throw 'Incomplete input'}
$save=$mode -eq 'save'
$dest=if ($save) {$src+'.oivault'} else {[IO.Path]::ChangeExtension($src,$null)}
if (Test-Path -LiteralPath $dest) {throw 'Destination exists'}
$created=[Collections.ArrayList]::new()
$published=$false
$tmp=[IO.Path]::Combine([IO.Path]::GetDirectoryName($src),[IO.Path]::GetRandomFileName())
try {
if ($save) {
    Write-New $tmp $raw
} else {
    $stream=[IO.MemoryStream]::new($raw)
    $r=[IO.BinaryReader]::new($stream)
    while ($stream.Position -lt $stream.Length) {
        $n=$r.ReadInt32()
        $size=$r.ReadInt32()
        $name=$utf.GetString($r.ReadBytes($n))
        if ($name -match '(^/|\\|:|(^|/)\.{1,2}(/|$))') {throw 'Invalid name'}
        $i=$name.IndexOf('/')
        $path=if ($i -lt 0) {$tmp} else {[IO.Path]::Combine($tmp,$name.Substring($i+1))}
        if ($size -eq -1) {
            $null=New-Item -ItemType Directory -Path $path
            [void]$created.Add(@($path,$true))
        } else {
            Write-New $path ($r.ReadBytes($size))
        }
    }
}
if ((Get-Digest (Get-Source)) -cne $before) {throw 'Source changed'}
if ([IO.Directory]::Exists($tmp)) {[IO.Directory]::Move($tmp,$dest)}
else {[IO.File]::Move($tmp,$dest)}
$published=$true
} finally {
    if (!$published) {
        $created.Reverse()
        foreach ($entry in $created) {
            if ($entry[1]) {[IO.Directory]::Delete($entry[0],$false)}
            else {[IO.File]::Delete($entry[0])}
        }
    }
}
if ($save) {
    foreach ($item in $items) {
        $p=$item[0]
        if (!$p.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Outside project'}
        for ($a=$p; $a; $a=[IO.Path]::GetDirectoryName($a)) {Check-Item $a}
        if ($item[1]) {[IO.Directory]::Delete($p,$false)}
        else {
            if ([IO.File]::GetLastWriteTimeUtc($p) -ne $item[2]) {throw 'File changed'}
            [IO.File]::Delete($p)
        }
    }
} else {[IO.File]::Delete($src)}
