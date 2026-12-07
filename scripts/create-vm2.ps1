# Creates the second test VM: Windows 10 Enterprise LTSC 2021 zh-CN
# (DEVELOPMENT.md 4.4). Same unattended-install flow as the first VM.
# Usage: powershell -File create-vm2.ps1 [-ImagePath <iso>]

param(
    [string]$ImagePath = "D:\VMachines\OfficeIso-Test\iso\w10-ltsc-2021-zh-cn.iso"
)
$ErrorActionPreference = "Stop"

$testRoot = "D:\VMachines\OfficeIso-Test"
$vmName = "OfficeIso-Test-W10LTSC21"
$vhdxPath = Join-Path $testRoot "$vmName.vhdx"
$answerDir = Join-Path $testRoot "answer-w10"
$answerIso = Join-Path $testRoot "answer-w10.iso"

New-Item -ItemType Directory -Force -Path $testRoot, $answerDir | Out-Null

if (Get-VM -Name $vmName -ErrorAction SilentlyContinue) {
    throw "VM $vmName already exists; this script does not overwrite."
}
if (-not (Test-Path $ImagePath)) { throw "image not found: $ImagePath" }

# --- random local-admin password (stored next to the VM, not in the repo) ---
$passwordChars = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789".ToCharArray()
$password = -join (1..16 | ForEach-Object { $passwordChars | Get-Random })
$credFile = Join-Path $testRoot "guest-credentials-w10.txt"
@"
VM:        $vmName
Guest OS:  Windows 10 Enterprise LTSC 2021 zh-CN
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
      <ComputerName>OfficeIso-W10</ComputerName>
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

# --- answer ISO through the Rust IMAPI2 wrapper ---
$repo = Split-Path -Parent $PSScriptRoot
Push-Location (Join-Path $repo "src")
cargo run -p officeiso-iso --release --offline --example make-iso -- $answerDir $answerIso ANSWER
Pop-Location
if ($LASTEXITCODE -ne 0) { throw "answer ISO build failed" }

# --- VM (Gen2, no vTPM needed for Windows 10) ---
New-VHD -Path $vhdxPath -SizeBytes 80GB -Dynamic | Out-Null
New-VM -Name $vmName -Generation 2 -MemoryStartupBytes 4GB -VHDPath $vhdxPath -Path $testRoot | Out-Null
Set-VMProcessor -VMName $vmName -Count 2
Set-VMMemory -VMName $vmName -DynamicMemoryEnabled $false
Set-VM -Name $vmName -CheckpointType Standard -AutomaticStartAction Nothing -AutomaticStopAction TurnOff
Get-VMNetworkAdapter -VMName $vmName | Connect-VMNetworkAdapter -SwitchName "Default Switch"
Add-VMDvdDrive -VMName $vmName -Path $ImagePath
Add-VMDvdDrive -VMName $vmName -Path $answerIso
$dvdDrives = Get-VMDvdDrive -VMName $vmName
Set-VMFirmware -VMName $vmName -FirstBootDevice $dvdDrives[0]

Write-Host "VM $vmName created. Starting..."
Start-VM -Name $vmName
Get-VM -Name $vmName | Format-Table Name, State, CPUUsage, MemoryAssigned -AutoSize
