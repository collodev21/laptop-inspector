$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[System.Text.Encoding]::UTF8
function N($x){ if($null -eq $x){$null}else{[double]$x} }
function NP($s){
  $t=([string]$s).Trim()
  if(-not $t -or $t -match 'N/A|Supported|Err'){ return $null }
  $v=0.0
  if([double]::TryParse($t,[Globalization.NumberStyles]::Float,[Globalization.CultureInfo]::InvariantCulture,[ref]$v)){ return $v }
  return $null
}

$nvsmi=(Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue).Source
if(-not $nvsmi -and (Test-Path "$env:WINDIR\System32\nvidia-smi.exe")){ $nvsmi="$env:WINDIR\System32\nvidia-smi.exe" }

while($true){
  if($env:LI_PARENT -and -not (Get-Process -Id ([int]$env:LI_PARENT) -ErrorAction SilentlyContinue)){ exit }
  $temp=$null
  $tz=@(Get-CimInstance Win32_PerfFormattedData_Counters_ThermalZoneInformation)
  if($tz.Count -gt 0){
    $mx=($tz | % { [double]$_.Temperature } | Measure-Object -Maximum).Maximum
    if($mx -gt 200){ $temp=$mx-273.15 }
  }
  if($null -eq $temp){
    $z=@(Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature)
    if($z.Count -gt 0){
      $t=($z | % { $_.CurrentTemperature/10-273.15 } | Measure-Object -Maximum).Maximum
      if($t -gt 0 -and $t -lt 130){ $temp=$t }
    }
  }
  $pi=@(Get-CimInstance Win32_PerfFormattedData_Counters_ProcessorInformation -Filter "Name='_Total'")[0]
  $bs=@(Get-CimInstance -Namespace root/wmi -ClassName BatteryStatus)[0]
  $fan=$null
  $fans=@(Get-CimInstance Win32_Fan | ? { $_.DesiredSpeed -gt 0 })
  if($fans.Count -gt 0){ $fan=$fans[0].DesiredSpeed }

  $gName=$null; $gTemp=$null; $gLoad=$null; $gVramU=$null; $gVramT=$null; $gPow=$null; $gFan=$null; $gMhz=$null
  if($nvsmi){
    $line=(& $nvsmi --query-gpu=name,temperature.gpu,utilization.gpu,memory.used,memory.total,power.draw,fan.speed,clocks.sm --format=csv,noheader,nounits 2>$null | select -First 1)
    if($line){
      $p=$line -split ','
      if($p.Count -ge 8){
        $gName=$p[0].Trim()
        $gTemp=NP $p[1]; $gLoad=NP $p[2]; $gVramU=NP $p[3]; $gVramT=NP $p[4]
        $gPow=NP $p[5]; $gFan=NP $p[6]; $gMhz=NP $p[7]
      }
    }
  }

  $o=@{
    temp=N $temp; mhz=N $pi.ProcessorFrequency; perf=N $pi.PercentProcessorPerformance;
    rem=N $bs.RemainingCapacity; dis=N $bs.DischargeRate; chg=N $bs.ChargeRate; volt=N $bs.Voltage;
    ac=[bool]$bs.PowerOnline; charging=[bool]$bs.Charging; discharging=[bool]$bs.Discharging; fan=N $fan;
    gpu_name=$gName; gpu_temp=$gTemp; gpu_load=$gLoad; gpu_vram_used=$gVramU; gpu_vram_total=$gVramT;
    gpu_power_w=$gPow; gpu_fan_pct=$gFan; gpu_mhz=$gMhz
  }
  [Console]::WriteLine(($o | ConvertTo-Json -Compress))
  Start-Sleep -Seconds 2
}
