$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[System.Text.Encoding]::UTF8
function S($x){ if($null -eq $x){''}else{([string]$x).Trim()} }
function N($x){ if($null -eq $x){0}else{[double]$x} }

$pn=@(Get-CimInstance Win32_PnPEntity)
$problems=@($pn | ? { $_.ConfigManagerErrorCode -ne 0 } | % { @{ name=S $_.Name; code=N $_.ConfigManagerErrorCode; class=S $_.PNPClass } })
$cams=@($pn | ? { $_.Name -and ($_.PNPClass -eq 'Camera' -or ($_.PNPClass -eq 'Image' -and $_.Name -match 'cam|webcam|video|ir |face|integrated|hd |fhd|usb')) } | % { S $_.Name } | select -Unique)
$bio=@($pn | ? { $_.PNPClass -eq 'Biometric' -and $_.Name } | % { S $_.Name } | select -Unique)
$btAll=@($pn | ? { $_.PNPClass -eq 'Bluetooth' -and $_.Name })
$btRadio=@($btAll | ? { $_.Name -match 'Radio|Adapter|Wireless|Intel|Realtek|Qualcomm|MediaTek|Broadcom|CSR|Killer|Bluetooth USB' } | % { S $_.Name } | select -Unique)
$btPresent=($btAll.Count -gt 0)
$touch=@($pn | ? { $_.Name -match 'touch screen|Touchscreen|HID-compliant touch' -and $_.PNPClass -eq 'HIDClass' } | % { S $_.Name })
$sensors=@($pn | ? { $_.PNPClass -eq 'Sensor' } | % { S $_.Name })
$audio=@(Get-CimInstance Win32_SoundDevice | % { S $_.Name })
$net=@(Get-CimInstance Win32_NetworkAdapter -Filter 'PhysicalAdapter=True' | % {
  $sp=N $_.Speed; if($sp -gt 1e13){ $sp=0 }
  @{ name=S $_.Name; mac=S $_.MACAddress; enabled=[bool]$_.NetEnabled; speed=$sp }
})
$pointing=@(Get-CimInstance Win32_PointingDevice | % { S $_.Name })
$keyboards=@(Get-CimInstance Win32_Keyboard | % { S $_.Name })
$usb=@(Get-CimInstance Win32_USBController | % { S $_.Name })
$tb=@($pn | ? { $_.Name -match 'Thunderbolt|USB4' } | % { S $_.Name } | select -Unique)
$hasLid=[bool]((Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness | measure).Count)

@{ problems=$problems; cameras=$cams; biometric=$bio; bluetooth=$btRadio; bt_present=$btPresent; bt_devices=$btAll.Count;
   touchscreen=$touch; sensors=$sensors; audio=$audio; network=$net;
   pointing=$pointing; keyboards=$keyboards; usb_controllers=$usb; thunderbolt=$tb; brightness_control=$hasLid } | ConvertTo-Json -Depth 5 -Compress
