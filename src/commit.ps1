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
if ($mode -notin 'save','extract','create-note','update-note') {throw 'Bad operation'}
$before=[Console]::ReadLine()
$after=[Console]::ReadLine()
$raw=[Convert]::FromBase64String([Console]::In.ReadToEnd())
if ((Get-Digest $raw) -cne $after) {throw 'Incomplete input'}
if ($mode -in 'create-note','update-note') {
    if (!$src.EndsWith('.md.oivault') -or [Text.Encoding]::ASCII.GetString($raw,0,8) -notin 'OIVAULT2','OIVAULT3') {throw 'Invalid encrypted note'}
    $created=[Collections.ArrayList]::new()
    $tmp=[IO.Path]::Combine([IO.Path]::GetDirectoryName($src),[IO.Path]::GetRandomFileName())
    try {
        Write-New $tmp $raw
        if ($mode -eq 'create-note') {
            if (Test-Path -LiteralPath ([IO.Path]::ChangeExtension($src,$null))) {throw 'Note exists'}
            [IO.File]::Move($tmp,$src)
        } else {
            Check-Item $src
            if (@(Get-Item -LiteralPath $src -Stream *).Count -gt 1 -or (Get-Digest (Get-Source)) -cne $before) {throw 'Note changed'}
            [IO.File]::Replace($tmp,$src,[System.Management.Automation.Language.NullString]::Value)
        }
    } finally {
        if ($created.Count -and [IO.File]::Exists($tmp)) {[IO.File]::Delete($tmp)}
    }
    exit 0
}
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
