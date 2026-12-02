[CmdletBinding()]
param(
    [string]$Packages,
    [string]$Manifest = (Join-Path $PSScriptRoot 'manifest.json'),
    [string]$Output = (Join-Path $PSScriptRoot 'firmware.zip'),
    [switch]$NoGui
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
if (!$NoGui) { Add-Type -AssemblyName System.Windows.Forms }
function Notify([string]$Text,[bool]$ErrorBox=$false) {
    if ($NoGui) { Write-Host $Text; return }
    $icon = if ($ErrorBox) {[Windows.Forms.MessageBoxIcon]::Error} else {[Windows.Forms.MessageBoxIcon]::Information}
    [void][Windows.Forms.MessageBox]::Show($Text,'Instax Desktop - firmware import',[Windows.Forms.MessageBoxButtons]::OK,$icon)
}
$archives=@{}; $nestedStreams=@{}; $tmp=$null; $sha=[Security.Cryptography.SHA256]::Create()
function Read-Payload($archive,[string]$name,[long]$limit) {
    $entry=$archive.GetEntry($name)
    if (!$entry -or $entry.Length -gt $limit -or $entry.Length -lt 1) {throw "Missing or invalid archive entry: $name"}
    $s=$entry.Open()
    try {
        $m=New-Object IO.MemoryStream
        try {
            $s.CopyTo($m)
            if ($m.Length -ne $entry.Length) {throw "Invalid entry size: $name"}
            return ,$m.ToArray()
        } finally {$m.Dispose()}
    } finally {$s.Dispose()}
}
try {
    if (!(Test-Path -LiteralPath $Manifest -PathType Leaf)) {throw 'Firmware manifest missing.'}
    [byte[]]$manifestBytes=[IO.File]::ReadAllBytes($Manifest)
    $catalog=[Text.Encoding]::UTF8.GetString($manifestBytes) | ConvertFrom-Json
    if ($catalog.schema_version -ne 1 -or $catalog.flash_supported -or !$catalog.files.Count) {throw 'Invalid manifest.'}
    if (Test-Path -LiteralPath $Output) {Notify 'A firmware.zip already exists. It has not been overwritten.'; return}
    if (!$Packages) {
        if ($NoGui) {throw 'Specify -Packages with the directory of original packages.'}
        $picker=New-Object Windows.Forms.FolderBrowserDialog
        $picker.Description='Select the folder containing the original INSTAX APK / APKM / XAPK packages.'
        $picker.ShowNewFolderButton=$false
        $picker.SelectedPath=[Environment]::GetFolderPath('UserProfile')
        try {if ($picker.ShowDialog() -ne [Windows.Forms.DialogResult]::OK) {return}; $Packages=$picker.SelectedPath} finally {$picker.Dispose()}
    }
    $Packages=(Resolve-Path -LiteralPath $Packages).Path
    $required=@($catalog.files | ForEach-Object {($_.source -split '!')[0]} | Sort-Object -Unique)
    $missing=@($required | Where-Object {!(Test-Path -LiteralPath (Join-Path $Packages $_) -PathType Leaf)})
    if ($missing.Count) {throw ("Missing original packages in the selected folder:" + [Environment]::NewLine + ($missing -join [Environment]::NewLine) + [Environment]::NewLine + "See README and the official INSTAX support page.")}
    $dest=[IO.Path]::GetFullPath($Output)
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dest))
    $tmp=$dest+'.'+[Guid]::NewGuid().ToString('N')+'.tmp'
    $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $out=[IO.Compression.ZipFile]::Open($tmp,[IO.Compression.ZipArchiveMode]::Create)
    try {
        $entry=$out.CreateEntry('manifest.json',[IO.Compression.CompressionLevel]::Optimal)
        $stream=$entry.Open();try{$stream.Write($manifestBytes,0,$manifestBytes.Length)}finally{$stream.Dispose()}
        $i=0
        foreach($f in $catalog.files) {
            $parts=@($f.source -split '!')
            if ($parts.Count -lt 2 -or [IO.Path]::GetFileName($parts[0]) -ne $parts[0] -or $f.bytes -lt 1 -or $f.bytes -gt 32MB -or $f.flash_supported -or $f.path -match '(^/|\\|(^|/)\.\.(/|$)|:)' -or !$seen.Add([string]$f.path)) {throw 'Invalid catalog entry.'}
            $key=$parts[0]
            if (!$archives.ContainsKey($key)) {$archives[$key]=[IO.Compression.ZipFile]::OpenRead((Join-Path $Packages $key))}
            $archive=$archives[$key]
            for($j=1;$j -lt $parts.Count-1;$j++){
                $key+='!'+$parts[$j]
                if (!$archives.ContainsKey($key)){
                    [byte[]]$bytes=Read-Payload $archive $parts[$j] 512MB
                    $m=[IO.MemoryStream]::new($bytes,$false)
                    $nestedStreams[$key]=$m
                    $archives[$key]=[IO.Compression.ZipArchive]::new($m,[IO.Compression.ZipArchiveMode]::Read,$true)
                }
                $archive=$archives[$key]
            }
            [byte[]]$payload=Read-Payload $archive $parts[-1] ([long]$f.bytes)
            $hash=[BitConverter]::ToString($sha.ComputeHash($payload)).Replace('-','').ToLowerInvariant()
            if ($payload.Length -ne $f.bytes -or $hash -ne $f.sha256) {throw "Original firmware hash mismatch: $($f.path)"}
            $entry=$out.CreateEntry([string]$f.path,[IO.Compression.CompressionLevel]::Optimal)
            $stream=$entry.Open();try{$stream.Write($payload,0,$payload.Length)}finally{$stream.Dispose()}
            $i++
            Write-Progress -Activity 'Verifying original firmware' -Status "$i / $($catalog.files.Count)" -PercentComplete (100*$i/$catalog.files.Count)
        }
    } finally {$out.Dispose()}
    $check=[IO.Compression.ZipFile]::OpenRead($tmp)
    try {
        if ($check.Entries.Count -ne ($catalog.files.Count+1)) {throw 'Archive entry count mismatch.'}
        [byte[]]$actual=Read-Payload $check 'manifest.json' 1MB
        if ([Convert]::ToBase64String($actual) -ne [Convert]::ToBase64String($manifestBytes)) {throw 'Manifest mismatch.'}
        foreach($f in $catalog.files){
            [byte[]]$payload=Read-Payload $check $f.path ([long]$f.bytes)
            if ([BitConverter]::ToString($sha.ComputeHash($payload)).Replace('-','').ToLowerInvariant() -ne $f.sha256) {throw "Output verification failed: $($f.path)"}
        }
    } finally {$check.Dispose()}
    [IO.File]::Move($tmp,$dest);$tmp=$null
    Write-Progress -Activity 'Verifying original firmware' -Completed
    Notify "Imported $i original, unchanged firmware files. No device has been updated. Firmware flashing remains untested."
} catch {
    Notify $_.Exception.Message $true
    if ($NoGui) {throw}
    exit 1
} finally {
    foreach($a in $archives.Values){$a.Dispose()}
    foreach($m in $nestedStreams.Values){$m.Dispose()}
    $sha.Dispose()
    if ($tmp -and (Test-Path -LiteralPath $tmp)){Remove-Item -LiteralPath $tmp -Force}
}
