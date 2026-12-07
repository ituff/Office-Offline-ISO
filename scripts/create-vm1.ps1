# Creates the first test VM: Windows 11 Enterprise LTSC 2024 zh-CN (DEVELOPMENT.md 4.4).
# The answer ISO carries autounattend.xml; installation runs unattended and
# auto-logs on as a local admin.
#
# Usage: powershell -ExecutionPolicy Bypass -File create-vm1.ps1 -ImagePath "<iso>"
# All state lives under D:\VMachines\OfficeIso-Test\ (credentials file stays there,
# never in the repository).

param(
    [Parameter(Mandatory = $true)][string]$ImagePath
)

$ErrorActionPreference = "Stop"

$testRoot = "D:\VMachines\OfficeIso-Test"
$vmName = "OfficeIso-Test-W11"
$vhdxPath = Join-Path $testRoot "$vmName.vhdx"
$answerDir = Join-Path $testRoot "answer"
$answerIso = Join-Path $testRoot "answer.iso"

New-Item -ItemType Directory -Force -Path $testRoot, $answerDir | Out-Null

if (Get-VM -Name $vmName -ErrorAction SilentlyContinue) {
    throw "VM $vmName already exists; this script does not overwrite."
}

# --- random local-admin password, stored next to the VM, not in the repo ---
$passwordChars = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789".ToCharArray()
$password = -join (1..16 | ForEach-Object { $passwordChars | Get-Random })
$credFile = Join-Path $testRoot "guest-credentials.txt"
@"
VM:        $vmName
Guest OS:  Windows 11 Enterprise LTSC 2024 zh-CN
Account:   tester (Administrators)
Password:  $password
"@ | Out-File -FilePath $credFile -Encoding ascii
Write-Host "credentials written to $credFile"

# --- autounattend.xml (ASCII only) ---
$xml = @"
<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend">
  <settings pass="windowsPE">
    <component name="Microsoft-Windows-International-Core-WinPE" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <SetupUILanguage>
        <UILanguage>zh-CN</UILanguage>
      </SetupUILanguage>
      <InputLocale>0804:00000804</InputLocale>
      <SystemLocale>zh-CN</SystemLocale>
      <UILanguage>zh-CN</UILanguage>
      <UserLocale>zh-CN</UserLocale>
    </component>
    <component name="Microsoft-Windows-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <DiskConfiguration>
        <Disk wcm:action="add" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
          <DiskID>0</DiskID>
          <WillWipeDisk>true</WillWipeDisk>
          <CreatePartitions>
            <CreatePartition wcm:action="add"><Order>1</Order><Type>EFI</Type><Size>300</Size></CreatePartition>
            <CreatePartition wcm:action="add"><Order>2</Order><Type>MSR</Type><Size>16</Size></CreatePartition>
            <CreatePartition wcm:action="add"><Order>3</Order><Type>Primary</Type><Extend>true</Extend></CreatePartition>
          </CreatePartitions>
          <ModifyPartitions>
            <ModifyPartition wcm:action="add"><Order>1</Order><PartitionID>1</PartitionID><Format>FAT32</Format><Label>System</Label></ModifyPartition>
            <ModifyPartition wcm:action="add"><Order>2</Order><PartitionID>2</PartitionID></ModifyPartition>
            <ModifyPartition wcm:action="add"><Order>3</Order><PartitionID>3</PartitionID><Format>NTFS</Format><Label>Windows</Label><Letter>C</Letter></ModifyPartition>
          </ModifyPartitions>
        </Disk>
      </DiskConfiguration>
      <ImageInstall>
        <OSImage>
          <InstallFrom>
            <MetaData wcm:action="add" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
              <Key>/IMAGE/INDEX</Key>
              <Value>1</Value>
            </MetaData>
          </InstallFrom>
          <InstallTo><DiskID>0</DiskID><PartitionID>3</PartitionID></InstallTo>
        </OSImage>
      </ImageInstall>
      <UserData>
        <AcceptEula>true</AcceptEula>
      </UserData>
    </component>
  </settings>
  <settings pass="specialize">
    <component name="Microsoft-Windows-Shell-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <ComputerName>OfficeIso-W11</ComputerName>
      <TimeZone>China Standard Time</TimeZone>
    </component>
  </settings>
  <settings pass="oobeSystem">
    <component name="Microsoft-Windows-International-Core" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <InputLocale>0804:00000804</InputLocale>
      <SystemLocale>zh-CN</SystemLocale>
      <UILanguage>zh-CN</UILanguage>
      <UserLocale>zh-CN</UserLocale>
    </component>
    <component name="Microsoft-Windows-Shell-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
      <UserAccounts>
        <LocalAccounts>
          <LocalAccount wcm:action="add" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
            <Name>tester</Name>
            <Group>Administrators</Group>
            <DisplayName>tester</DisplayName>
            <Description>Office ISO test account</Description>
            <Password><Value>$password</Value><PlainText>true</PlainText></Password>
          </LocalAccount>
        </LocalAccounts>
      </UserAccounts>
      <AutoLogon>
        <Enabled>true</Enabled>
        <LogonCount>9999</LogonCount>
        <Username>tester</Username>
        <Password><Value>$password</Value><PlainText>true</PlainText></Password>
      </AutoLogon>
      <FirstLogonCommands>
        <SynchronousCommand wcm:action="add" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
          <Order>1</Order><CommandLine>powercfg /h off</CommandLine><Description>Disable hibernation</Description>
        </SynchronousCommand>
        <SynchronousCommand wcm:action="add" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
          <Order>2</Order><CommandLine>powercfg -change standby-timeout-ac 0</CommandLine><Description>Never sleep on AC</Description>
        </SynchronousCommand>
        <SynchronousCommand wcm:action="add" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
          <Order>3</Order><CommandLine>powercfg -change monitor-timeout-ac 0</CommandLine><Description>Never turn display off</Description>
        </SynchronousCommand>
      </FirstLogonCommands>
      <OOBE>
        <HideEULAPage>true</HideEULAPage>
        <HideOEMRegistrationScreen>true</HideOEMRegistrationScreen>
        <HideOnlineAccountScreens>true</HideOnlineAccountScreens>
        <HideWirelessSetupInOOBE>false</HideWirelessSetupInOOBE>
        <ProtectYourPC>3</ProtectYourPC>
      </OOBE>
    </component>
  </settings>
</unattend>
"@
$xmlPath = Join-Path $answerDir "autounattend.xml"
[System.IO.File]::WriteAllText($xmlPath, $xml)
Write-Host "autounattend.xml written"

# --- answer ISO ---
# Built through the officeiso-iso crate (IMAPI2 wrapper); the PowerShell
# IMAPI2 route crashed the host process (see SPIKE-RESULTS.md).
$srcRoot = Split-Path -Parent $PSScriptRoot  # repo root
$srcDir2 = Join-Path $srcRoot "src"
Push-Location $srcDir2
cargo run -p officeiso-iso --release --offline --example make-iso -- $answerDir $answerIso ANSWER
Pop-Location
if ($LASTEXITCODE -ne 0) { throw "answer ISO build failed" }
if (-not (Test-Path $answerIso)) { throw "answer ISO was not created" }

# --- VM ---
New-VHD -Path $vhdxPath -SizeBytes 100GB -Dynamic | Out-Null
New-VM -Name $vmName -Generation 2 -MemoryStartupBytes 6GB -VHDPath $vhdxPath -Path $testRoot | Out-Null
Set-VMProcessor -VMName $vmName -Count 4
Set-VMMemory -VMName $vmName -DynamicMemoryEnabled $false
Set-VM -Name $vmName -CheckpointType Standard -AutomaticStartAction Nothing -AutomaticStopAction TurnOff
# vTPM for Windows 11 hardware requirements
Set-VMKeyProtector -VMName $vmName -NewLocalKeyProtector
Enable-VMTPM -VMName $vmName
# network: system Default Switch only (never touch existing switches)
Get-VMNetworkAdapter -VMName $vmName | Connect-VMNetworkAdapter -SwitchName "Default Switch"
# two DVDs: first = OS image (boot device), second = answer disc
Add-VMDvdDrive -VMName $vmName -Path $ImagePath
Add-VMDvdDrive -VMName $vmName -Path $answerIso
$dvdDrives = Get-VMDvdDrive -VMName $vmName
Set-VMFirmware -VMName $vmName -FirstBootDevice $dvdDrives[0]

Write-Host "VM $vmName created. Starting..."
Start-VM -Name $vmName
Get-VM -Name $vmName | Format-Table Name, State, CPUUsage, MemoryAssigned -AutoSize
