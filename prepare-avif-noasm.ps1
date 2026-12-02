# Windows PowerShell 5.1 compatible. No cargo metadata or JSON parsing.
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$vendor = Join-Path $root 'vendor'
$dest = Join-Path $vendor 'avif-decode-noasm'
$stamp = Join-Path $dest '.instax-noasm-v2'
$stage = Join-Path $vendor ('avif-stage-' + [Guid]::NewGuid().ToString('N'))
$temp = Join-Path ([IO.Path]::GetTempPath()) ('instax-fetch-' + [Guid]::NewGuid().ToString('N'))
$utf8 = New-Object System.Text.UTF8Encoding($false)
$cargoHome = if ($env:CARGO_HOME) { [IO.Path]::GetFullPath($env:CARGO_HOME) } else { Join-Path $env:USERPROFILE '.cargo' }
$registrySrc = Join-Path $cargoHome 'registry\src'
# Cargo's normalized manifest uses dependency tables. Patch all rav1d tables,
# including the target-specific x86 table that enables default asm upstream.
$section = '(?ms)^(?<header>\[(?:[^\r\n\]]+\.)?dependencies\.rav1d\][ \t]*\r?\n)(?<body>.*?)(?=^\[|\z)'
$settings = 'version = "=1.1.0"' + "`n" + 'default-features = false' + "`n" + 'features = ["bitdepth_8", "bitdepth_16"]' + "`n"
function Find-Source {
    if (-not (Test-Path -LiteralPath $registrySrc -PathType Container)) { return }
    foreach ($index in (Get-ChildItem -LiteralPath $registrySrc -Directory)) {
        $candidate = Join-Path $index.FullName 'avif-decode-3.0.0'
        if ((Test-Path -LiteralPath (Join-Path $candidate 'Cargo.toml') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $candidate 'src\lib.rs') -PathType Leaf)) { return $candidate }
    }
}
function Test-Manifest([string]$text) {
    $tables = [regex]::Matches($text, $section)
    if ($tables.Count -eq 0) { return $false }
    foreach ($table in $tables) {
        $body = $table.Groups['body'].Value.Replace("`r`n", "`n")
        if (-not $body.Contains($settings)) { return $false }
    }
    return $true
}
$code = 0
try {
    Write-Host '[AVIF 0.1.9] Checking local NASM-free decoder...'
    $manifest = Join-Path $dest 'Cargo.toml'
    if ((Test-Path -LiteralPath $stamp) -and (Test-Path -LiteralPath $manifest) -and (Test-Path -LiteralPath (Join-Path $dest 'src\lib.rs'))) {
        if (Test-Manifest ([IO.File]::ReadAllText($manifest))) { Write-Host '[AVIF 0.1.9] Ready (cached local decoder).'; exit 0 }
    }
    if (Test-Path -LiteralPath $dest) { throw "Invalid local decoder at $dest; rename this generated directory and rerun." }
    $source = Find-Source
    if (-not $source) {
        Write-Host '[AVIF 0.1.9] Registry source missing; fetching avif-decode 3.0.0...'
        New-Item -ItemType Directory -Path (Join-Path $temp 'src') -Force | Out-Null
        $bootstrap = @'
[package]
name = "instax-avif-fetch"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
avif-decode = { version = "=3.0.0", default-features = false }
'@
        $fetchManifest = Join-Path $temp 'Cargo.toml'
        [IO.File]::WriteAllText($fetchManifest, $bootstrap, $utf8)
        [IO.File]::WriteAllText((Join-Path $temp 'src\lib.rs'), '', $utf8)
        $cargoExe = (Get-Command cargo.exe -CommandType Application -ErrorAction Stop).Source
        $fetchArgs = 'fetch --target x86_64-pc-windows-gnullvm --manifest-path "' + $fetchManifest + '"'
        $out = Join-Path $temp 'stdout.log'; $err = Join-Path $temp 'stderr.log'
        $p = Start-Process -FilePath $cargoExe -ArgumentList $fetchArgs -WorkingDirectory $root -RedirectStandardOutput $out -RedirectStandardError $err -NoNewWindow -Wait -PassThru
        foreach ($log in @($out,$err)) { if (Test-Path -LiteralPath $log) { $s = [IO.File]::ReadAllText($log); if ($s.Trim()) { Write-Host ($s.TrimEnd()) } } }
        if ($p.ExitCode -ne 0) { throw "cargo fetch exited with code $($p.ExitCode)" }
        $source = Find-Source
        if (-not $source) { throw "Cargo fetched but source was not found in $registrySrc. Check CARGO_HOME." }
    }
    Write-Host "[AVIF 0.1.9] Using cached source: $source"
    New-Item -ItemType Directory -Path $vendor -Force | Out-Null
    Copy-Item -LiteralPath $source -Destination $stage -Recurse -Force
    $file = Join-Path $stage 'Cargo.toml'
    $original = [IO.File]::ReadAllText($file)
    $matches = [regex]::Matches($original, $section)
    if ($matches.Count -eq 0) { throw 'No rav1d dependency table found in upstream manifest.' }
    # All actual rav1d dependency tables use a version and optional feature fields.
    # Keep any other keys. Refuse an unexpected multiline feature list rather
    # than producing an invalid manifest silently.
    $patched = [regex]::Replace($original, $section, [System.Text.RegularExpressions.MatchEvaluator]{param($m)
        $body = $m.Groups['body'].Value
        if ($body -match '(?m)^features\s*=\s*\[\s*\r?\n') { $body = [regex]::Replace($body,'(?ms)^features[ \t]*=[ \t]*\[.*?\][ \t]*\r?\n','') }
        $body = [regex]::Replace($body,'(?m)^(?:version|default-features|features)[ \t]*=[^\r\n]*(?:\r?\n|$)','')
        return $m.Groups['header'].Value + $settings + $body.TrimEnd() + "`n`n"
    })
    if (-not (Test-Manifest $patched)) { throw 'NASM-free dependency validation failed.' }
    [IO.File]::WriteAllText($file, $patched, $utf8)
    [IO.File]::WriteAllText((Join-Path $stage '.instax-noasm-v2'), 'avif-decode 3.0.0, rav1d 1.1.0, no asm', $utf8)
    Move-Item -LiteralPath $stage -Destination $dest
    Write-Host '[AVIF 0.1.9] Ready: Rust 8/10/12-bit decoder; NASM disabled.'
} catch { Write-Host ('[AVIF 0.1.9] ERROR: ' + $_.Exception.Message) -ForegroundColor Red; $code = 1 }
finally {
    foreach ($dir in @($stage,$temp)) { if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue } }
}
exit $code
