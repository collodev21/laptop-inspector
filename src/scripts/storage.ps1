$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[System.Text.Encoding]::UTF8
function S($x){ if($null -eq $x){''}else{([string]$x).Trim()} }
function N($x){
  if($null -eq $x){ return 0 }
  $v=0.0
  if([double]::TryParse(([string]$x),[Globalization.NumberStyles]::Float,[Globalization.CultureInfo]::InvariantCulture,[ref]$v)){ return $v }
  return 0
}

$disks=@()
foreach($d in @(Get-PhysicalDisk)){
  $rc=$d | Get-StorageReliabilityCounter
  $disks += @{
    id=S $d.DeviceId; name=S $d.FriendlyName; media=S $d.MediaType; bus=S $d.BusType; size=N $d.Size;
    health=S $d.HealthStatus; status=(($d.OperationalStatus | % { [string]$_ }) -join ','); serial=S $d.SerialNumber; firmware=S $d.FirmwareVersion;
    spindle=N $d.SpindleSpeed;
    temp=$rc.Temperature; temp_max=$rc.TemperatureMax; wear=$rc.Wear; power_on_hours=$rc.PowerOnHours;
    read_errors=$rc.ReadErrorsTotal; write_errors=$rc.WriteErrorsTotal;
    read_errors_unc=$rc.ReadErrorsUncorrected; write_errors_unc=$rc.WriteErrorsUncorrected;
    start_stop=$rc.StartStopCycleCount; load_unload=$rc.LoadUnloadCycleCount
  }
}
$vols=@(Get-Volume | ? { $_.DriveLetter } | % { @{ letter=[string]$_.DriveLetter; label=S $_.FileSystemLabel; fs=S $_.FileSystem; size=N $_.Size; free=N $_.SizeRemaining; type=S $_.DriveType } })
$pf=$null
$fp=@(Get-CimInstance -Namespace root/wmi -ClassName MSStorageDriver_FailurePredictStatus)
if($fp.Count -gt 0){ $pf=[bool](@($fp | ? { $_.PredictFailure }).Count -gt 0) }
$smartctl=''
foreach($c in @('smartctl.exe')){
  $g=Get-Command $c -ErrorAction SilentlyContinue
  if($g){ $smartctl=$g.Source }
}
if(-not $smartctl){
  foreach($p in @("$env:ProgramW6432\smartmontools\bin\smartctl.exe","$env:ProgramFiles\smartmontools\bin\smartctl.exe","${env:ProgramFiles(x86)}\smartmontools\bin\smartctl.exe")){ if($p -and (Test-Path $p)){ $smartctl=$p } }
}
@{ disks=$disks; volumes=$vols; predict_failure=$pf; smartctl=$smartctl; system_drive=S $env:SystemDrive } | ConvertTo-Json -Depth 5 -Compress
