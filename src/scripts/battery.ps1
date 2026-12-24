$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[System.Text.Encoding]::UTF8
function S($x){ if($null -eq $x){''}else{([string]$x).Trim()} }
function N($x){ if($null -eq $x){0}else{[double]$x} }

$sd=@(Get-CimInstance -Namespace root/wmi -ClassName BatteryStaticData)[0]
$fc=@(Get-CimInstance -Namespace root/wmi -ClassName BatteryFullChargedCapacity)[0]
$cc=@(Get-CimInstance -Namespace root/wmi -ClassName BatteryCycleCount)[0]
$wb=@(Get-CimInstance Win32_Battery)[0]

$design=N $sd.DesignedCapacity; $full=N $fc.FullChargedCapacity; $cycles=N $cc.CycleCount
$mfr=S $sd.ManufactureName; $serial=S $sd.SerialNumber; $chem=S $sd.Chemistry; $mdate=''
$hist=@()

# powercfg battery report (language independent XML) — also gives capacity history over time
try{
  $f=Join-Path $env:TEMP ('lt_batt_'+[guid]::NewGuid().ToString('N')+'.xml')
  powercfg /batteryreport /xml /output $f /duration 14 *> $null
  if(Test-Path $f){
    $x=New-Object Xml.XmlDocument; $x.Load($f)
    $b=$x.GetElementsByTagName('Battery') | select -First 1
    if($b){
      if($design -eq 0){ $design=N $b.DesignCapacity }
      if($full -eq 0){ $full=N $b.FullChargeCapacity }
      if($cycles -eq 0){ $cycles=N $b.CycleCount }
      if(-not $mfr){ $mfr=S $b.Manufacturer }
      if(-not $serial){ $serial=S $b.SerialNumber }
      if(-not $chem){ $chem=S $b.Chemistry }
      $mdate=S $b.ManufactureDate
    }
    foreach($e in @($x.GetElementsByTagName('HistoryEntry'))){
      $df=N $e.FullChargeCapacity; $dd=N $e.DesignCapacity
      if($df -gt 0 -and $dd -gt 0){
        $dt=S $e.StartDate
        if($dt.Length -ge 10){ $dt=$dt.Substring(0,10) }
        $hist += @{ date=$dt; full_mwh=$df; design_mwh=$dd }
      }
    }
    Remove-Item $f -Force
  }
}catch{}

$present = ($null -ne $wb) -or ($design -gt 0)
@{
  present=$present; design_mwh=$design; full_mwh=$full; cycles=$cycles; manufacturer=$mfr; serial=$serial; chemistry=$chem; manufacture_date=$mdate;
  win32_status=N $wb.BatteryStatus; percent=N $wb.EstimatedChargeRemaining; name=S $wb.Name; history=$hist
} | ConvertTo-Json -Depth 4 -Compress
