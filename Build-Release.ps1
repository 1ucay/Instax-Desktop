$ErrorActionPreference='Stop'
$root=$PSScriptRoot
Set-Location $root
if($env:LLVM_MINGW_BIN){$env:PATH="$env:LLVM_MINGW_BIN;$env:PATH"}
$env:PATH="$env:USERPROFILE\.cargo\bin;$env:PATH"
if(-not $env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR=Join-Path $root 'target'}
$flags=@('-C','target-feature=+crt-static','-C','link-arg=-static')
$dirs=@($root,$env:CARGO_TARGET_DIR,$env:USERPROFILE,$env:CARGO_HOME,$env:RUSTUP_HOME,$env:TEMP,$env:TMP,$env:LLVM_MINGW_BIN)
foreach($p in $dirs | Where-Object {$_} | Select-Object -Unique){
    $flags+=('--remap-path-prefix='+$p+'=/build')
    if($p.Contains('\')){$flags+=('--remap-path-prefix='+$p.Replace('\','/')+'=/build')}
}
$env:CARGO_ENCODED_RUSTFLAGS=$flags -join [char]31
& powershell.exe -NoProfile -File "$root\prepare-avif-noasm.ps1"
if($LASTEXITCODE -ne 0){throw 'AVIF preparation failed'}
$testArgs=@('test','--locked','--bin','instax-desktop')
if(!(Test-Path "$root\assets\firmware\firmware.zip")){
    $testArgs+=@('--','--skip','firmware_bundle::external_bundle_integrity','--skip','firmware_bundle::external_share_reference_images','--skip','protocol::usb_tests::usb_preflight_cannot_authorize_programming','--skip','share_update::offline::tests::aborts_before_program_on_bad_block','--skip','share_update::offline::tests::complete_images','--skip','share_update::offline::tests::never_replays_program_and_checks_result','--skip','share_update::offline::tests::rejects_cross_model_before_first_frame')
}
& cargo @testArgs
if($LASTEXITCODE -ne 0){throw 'Rust tests failed'}
& cargo build --locked --release --bin instax-desktop
if($LASTEXITCODE -ne 0){throw 'Release build failed'}
$dist=Join-Path $env:CARGO_TARGET_DIR 'release'
if(!(Test-Path "$dist\film-prices.json")){Copy-Item "$root\film-prices.json" "$dist\film-prices.json"}
Write-Host "Release: $dist\instax-desktop.exe"
