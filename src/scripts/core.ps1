$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[System.Text.Encoding]::UTF8
function S($x){ if($null -eq $x){''}else{([string]$x).Trim()} }
function N($x){ if($null -eq $x){0}else{[double]$x} }
function D($x){ if($x){ try{ ([datetime]$x).ToString('yyyy-MM-dd') }catch{''} }else{''} }

$cs=Get-CimInstance Win32_ComputerSystem
$csp=Get-CimInstance Win32_ComputerSystemProduct
$bios=Get-CimInstance Win32_BIOS
$bb=Get-CimInstance Win32_BaseBoard
$os=Get-CimInstance Win32_OperatingSystem
$cpu=@(Get-CimInstance Win32_Processor)[0]
$encl=@(Get-CimInstance Win32_SystemEnclosure)[0]
$arr=@(Get-CimInstance Win32_PhysicalMemoryArray)[0]
$cv=Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'

$system=@{
  manufacturer=S $cs.Manufacturer; model=S $cs.Model; family=S $cs.SystemFamily; sku=S $cs.SystemSKUNumber;
  serial=S $bios.SerialNumber; uuid=S $csp.UUID; bios_vendor=S $bios.Manufacturer; bios_version=S $bios.SMBIOSBIOSVersion;
  bios_date=D $bios.ReleaseDate; board=(S $bb.Manufacturer)+' '+(S $bb.Product); chassis=(($encl.ChassisTypes) -join ',');
  pc_type=N $cs.PCSystemType; boot_mode=S $env:firmware_type
}
$osi=@{
  name=S $os.Caption; version=S $os.Version; display_version=S $cv.DisplayVersion; build=S $os.BuildNumber; arch=S $os.OSArchitecture;
  installed=D $os.InstallDate; last_boot=D $os.LastBootUpTime; locale=S $os.Locale; user=S $env:USERNAME
}
$cpui=@{
  name=S $cpu.Name; manufacturer=S $cpu.Manufacturer; cores=N $cpu.NumberOfCores; threads=N $cpu.NumberOfLogicalProcessors;
  max_mhz=N $cpu.MaxClockSpeed; l2_kb=N $cpu.L2CacheSize; l3_kb=N $cpu.L3CacheSize; socket=S $cpu.SocketDesignation;
  virtualization=[bool]$cpu.VirtualizationFirmwareEnabled; arch=S $cpu.Architecture; family=S $cpu.Description
}
$mods=@(Get-CimInstance Win32_PhysicalMemory | % { @{
  capacity=N $_.Capacity; speed=N $_.Speed; configured=N $_.ConfiguredClockSpeed; manufacturer=S $_.Manufacturer;
  part=S $_.PartNumber; smbios_type=N $_.SMBIOSMemoryType; form=N $_.FormFactor; locator=S $_.DeviceLocator; voltage=N $_.ConfiguredVoltage } })
$ram=@{ slots=N $arr.MemoryDevices; max_kb=N $arr.MaxCapacity; modules=$mods }

# GPU VRAM from registry (Win32_VideoController.AdapterRAM caps at 4 GB)
$vram=@{}
Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' | % {
  $p=Get-ItemProperty $_.PSPath
  if($p.DriverDesc){
    $m=$p.'HardwareInformation.qwMemorySize'
    if($null -eq $m){ $m=$p.'HardwareInformation.MemorySize' }
    if($m -is [byte[]]){ $b=New-Object byte[] 8; [Array]::Copy($m,$b,[Math]::Min(8,$m.Length)); $m=[BitConverter]::ToUInt64($b,0) }
    $vram[[string]$p.DriverDesc]=$m
  }
}
$gpus=@(Get-CimInstance Win32_VideoController | % {
  $v=$vram[[string]$_.Name]; if($null -eq $v){ $v=$_.AdapterRAM }
  @{ name=S $_.Name; vram=N $v; driver=S $_.DriverVersion; driver_date=D $_.DriverDate; pnp=S $_.PNPDeviceID;
     width=N $_.CurrentHorizontalResolution; height=N $_.CurrentVerticalResolution; refresh=N $_.CurrentRefreshRate; status=S $_.Status } })

$ids=@(Get-CimInstance -Namespace root/wmi WmiMonitorID)
$prm=@(Get-CimInstance -Namespace root/wmi WmiMonitorBasicDisplayParams)
$displays=@()
for($i=0;$i -lt $ids.Count;$i++){
  $m=$ids[$i]
  $n=(($m.UserFriendlyName | ? {$_ -ne 0} | % {[char]$_}) -join '')
  $mf=(($m.ManufacturerName | ? {$_ -ne 0} | % {[char]$_}) -join '')
  $sn=(($m.SerialNumberID | ? {$_ -ne 0} | % {[char]$_}) -join '')
  $w=0;$h=0;$p=$prm | ? { $_.InstanceName -eq $m.InstanceName } | select -First 1
  if($p){ $w=[double]$p.MaxHorizontalImageSize; $h=[double]$p.MaxVerticalImageSize }
  $diag=[Math]::Round([Math]::Sqrt($w*$w+$h*$h)/2.54,1)
  $displays += @{ name=$n; manufacturer=$mf; serial=$sn; year=N $m.YearOfManufacture; week=N $m.WeekOfManufacture; diag_in=$diag }
}

@{ system=$system; os=$osi; cpu=$cpui; ram=$ram; gpus=$gpus; displays=$displays } | ConvertTo-Json -Depth 6 -Compress
