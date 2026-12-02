# Tests a new synthetic document, not existing user documents.
# The virtual queue delivers only to the editor; do not confirm a film print.
$ErrorActionPreference='Stop'
$queue='INSTAX Desktop'
$original=(Get-CimInstance Win32_Printer | Where-Object Default | Select-Object -First 1).Name
$p=Get-Printer -Name $queue -ErrorAction Stop
if($p.DriverName -notlike '*IPP*'){throw 'Not the INSTAX IPP printer'}
$word=$null;$doc=$null;$oldWordPrinter=$null
try{
    $word=New-Object -ComObject Word.Application
    $oldWordPrinter=$word.ActivePrinter
    $doc=$word.Documents.Add()
    $doc.Content.Text=([string[]]@('INSTAX Desktop - Word print test','This document must appear in the photo editor.','No film is printed automatically.') -join [char]13)
    $r=$doc.Paragraphs.Item(1).Range
    $r.Font.Size=24
    $r.Font.Bold=-1
    $r.Font.Color=255
    $r=$doc.Paragraphs.Item(2).Range
    $r.Font.Color=16711680
    $word.ActivePrinter=$queue
    Write-Output ("Word ActivePrinter: "+$word.ActivePrinter)
    $doc.PrintOut($false)
    Write-Output 'Word PrintOut returned.'
} finally{
    if($doc){$doc.Close(0)}
    if($word){
        if($oldWordPrinter){try{$word.ActivePrinter=$oldWordPrinter}catch{}}
        if($word.Documents.Count -eq 0){$word.Quit()}
    }
    if($original){try{(New-Object -ComObject WScript.Network).SetDefaultPrinter($original)}catch{}}
}
Start-Sleep -Seconds 2
Get-PrintJob -PrinterName $queue | Format-Table ID,DocumentName,JobStatus
Get-Content (Join-Path $env:TEMP 'instax-desktop.log') -Tail 30 -ErrorAction SilentlyContinue
