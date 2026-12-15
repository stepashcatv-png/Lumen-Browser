# Sample a running browser and its children. Pass all Firefox root IDs if needed.
param([Parameter(Mandatory)][int[]]$RootIds, [int]$Samples=11)
$ErrorActionPreference='Stop'
for ($i=0; $i -lt $Samples; $i++) {
    $rows=Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Property IDProcess,CreatingProcessID,WorkingSetPrivate,PrivateBytes
    $ids=@($RootIds)
    do {
        $before=$ids.Count
        $ids+=@($rows | Where-Object {$_.CreatingProcessID -in $ids -and $_.IDProcess -notin $ids} | ForEach-Object IDProcess)
    } while ($ids.Count -gt $before)
    $mem=@($rows | Where-Object IDProcess -in $ids)
    if (!$mem.Count) { break }
    [pscustomobject]@{
        Time=Get-Date -Format 'HH:mm:ss.fff'
        Processes=$mem.Count
        WorkingSetPrivateMiB=[math]::Round(($mem|Measure-Object WorkingSetPrivate -Sum).Sum/1MB,1)
        PrivateBytesMiB=[math]::Round(($mem|Measure-Object PrivateBytes -Sum).Sum/1MB,1)
    }
    Start-Sleep -Milliseconds 650
}
