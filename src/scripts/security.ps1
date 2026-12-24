$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[System.Text.Encoding]::UTF8
function S($x){ if($null -eq $x){''}else{([string]$x).Trim()} }
function N($x){ if($null -eq $x){0}else{[double]$x} }

# Windows activation (filtered by Windows AppID — ~8x faster than scanning all licenses)
$lic=@(Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationID='55c92734-d682-4d71-983e-d6ec3f16059f' AND PartialProductKey IS NOT NULL")[0]
$svc=Get-CimInstance SoftwareLicensingService
$oem=[bool]($svc.OA3xOriginalProductKey)

# Domain / Azure AD / MDM / Autopilot (corporate lock detection)
$cs=Get-CimInstance Win32_ComputerSystem
$aad=$false
$ds=(dsregcmd /status 2>$null) -join "`n"
if($ds -match 'AzureAdJoined\s*:\s*YES'){ $aad=$true }
$mdm=@()
Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Enrollments' | % { $p=Get-ItemProperty $_.PSPath; if($p.ProviderID){ $mdm += [string]$p.ProviderID } }
$ap=Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Provisioning\Diagnostics\AutoPilot'
$apTenant=S $ap.CloudAssignedTenantDomain
$apForced=($ap.CloudAssignedForcedEnrollment -eq 1)

# BitLocker status via Shell (works without admin: 1=on, 2=off, 3/4/5/6=partial/suspended/locked)
$blCode=$null
try{
  $sh=New-Object -ComObject Shell.Application
  $v=$sh.NameSpace($env:SystemDrive+'\').Self.ExtendedProperty('System.Volume.BitLockerProtection')
  if($null -ne $v){ $blCode=N $v }
}catch{}

# TPM / Secure boot
$tpm=Get-CimInstance -Namespace root/cimv2/Security/MicrosoftTpm -ClassName Win32_Tpm
$tpmPresent=$null; $tpmVer=''
if($tpm){ $tpmPresent=[bool]$tpm.IsEnabled_InitialValue; $tpmVer=S ($tpm.SpecVersion -split ',')[0] }
$sb=$null
$sbv=(Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State').UEFISecureBootEnabled
if($null -ne $sbv){ $sb=[bool]$sbv }

# Used-machine indicators
$profiles=@(Get-ChildItem 'C:\Users' -Directory | ? { $_.Name -notmatch '^(Public|Default|Default User|All Users)$' }).Count
$apps=0
foreach($k in @('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*')){
  $apps += @(Get-ItemProperty $k | ? { $_.DisplayName -and -not $_.SystemComponent }).Count
}
$defender=@(Get-CimInstance -Namespace root/Microsoft/Windows/Defender -ClassName MSFT_MpComputerStatus)[0]

@{
  activation=N $lic.LicenseStatus; activation_name=S $lic.Name; oem_key_in_bios=$oem;
  domain_joined=[bool]$cs.PartOfDomain; domain=S $cs.Domain; azure_ad_joined=$aad; mdm_providers=$mdm;
  autopilot_tenant=$apTenant; autopilot_forced=$apForced; bitlocker_code=$blCode;
  tpm_enabled=$tpmPresent; tpm_version=$tpmVer; secure_boot=$sb; user_profiles=$profiles; installed_apps=$apps;
  defender_enabled=$defender.AntivirusEnabled
} | ConvertTo-Json -Depth 4 -Compress
