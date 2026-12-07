# UI Automation driver for the installer wizard (runs elevated in the guest).
# Advances the wizard with Invoke/Toggle patterns, starts the install and
# waits for the result page, then writes a summary to uia-result.txt.
$ErrorActionPreference = "Stop"
$out = "C:\Users\tester\uia-result.txt"
function Log($text) { Add-Content -LiteralPath $out -Value $text -Encoding UTF8 }

try {
    Remove-Item $out -ErrorAction SilentlyContinue
    Add-Type -AssemblyName UIAutomationClient
    Add-Type -AssemblyName UIAutomationTypes
    Log "uia driver started $(Get-Date -Format o)"

    # Wait for the wizard window (launched by the other task).
    $deadline = (Get-Date).AddMinutes(2)
    $process = $null
    while ((Get-Date) -lt $deadline) {
        $process = Get-Process OfficeInstaller64 -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
        if ($process) { break }
        Start-Sleep 1
    }
    if (-not $process) { throw "wizard window not found" }

    $root = [System.Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
    Log ("window title: " + $root.Current.Name)

    function Find-ByName([string]$name) {
        $cond = New-Object System.Windows.Automation.AndCondition(
            (New-Object System.Windows.Automation.PropertyCondition(
                [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
                [System.Windows.Automation.ControlType]::Button)),
            (New-Object System.Windows.Automation.PropertyCondition(
                [System.Windows.Automation.AutomationElement]::NameProperty, $name)))
        return $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
    }
    function Find-CheckBoxLike([string]$fragment) {
        $all = $root.FindAll(
            [System.Windows.Automation.TreeScope]::Descendants,
            (New-Object System.Windows.Automation.PropertyCondition(
                [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
                [System.Windows.Automation.ControlType]::CheckBox)))
        foreach ($element in $all) {
            if ($element.Current.Name -like "*$fragment*") { return $element }
        }
        return $null
    }
    function Invoke-Element($element) {
        $pattern = $element.GetCurrentPattern(
            [System.Windows.Automation.InvokePattern]::Pattern)
        $pattern.Invoke()
    }
    function Toggle-Element($element) {
        $pattern = $element.GetCurrentPattern(
            [System.Windows.Automation.TogglePattern]::Pattern)
        $pattern.Toggle()
    }

    # Walk to the confirm page: "一键安装" only exists there.
    $steps = 0
    $installButton = $null
    $deadline = (Get-Date).AddMinutes(3)
    while ((Get-Date) -lt $deadline) {
        $installButton = Find-ByName "一键安装"
        if ($installButton) { break }
        $next = Find-ByName "下一步"
        if (-not $next) { Start-Sleep 1; continue }
        Invoke-Element $next
        $steps++
        Log "next pressed (#$steps)"
        Start-Sleep 1
    }
    if (-not $installButton) { throw "install button not reached" }

    $consent = Find-CheckBoxLike "同意"
    if (-not $consent) { throw "consent checkbox not found" }
    Toggle-Element $consent
    Log "consent toggled"
    Start-Sleep 1
    Invoke-Element $installButton
    Log "install invoked $(Get-Date -Format o)"

    # Wait for the result page: the Close button only exists there.
    $deadline = (Get-Date).AddMinutes(45)
    $close = $null
    while ((Get-Date) -lt $deadline) {
        Start-Sleep 5
        $close = Find-ByName "关闭"
        if ($close) { break }
    }
    if (-not $close) { throw "result page not reached within 45 minutes" }
    Log "result page reached $(Get-Date -Format o)"

    # The installer log records the setup exit code.
    $runDir = Get-ChildItem "$env:TEMP\OfficeIsoInstaller" -Directory -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($runDir) {
        $log = Join-Path $runDir.FullName "installer.log"
        if (Test-Path $log) {
            Get-Content $log | Where-Object { $_ -match "setup exited|install started" } |
                ForEach-Object { Log ("log: " + $_) }
        }
    }
    $ctr = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration" -ErrorAction SilentlyContinue
    Log ("ProductReleaseIds=" + $ctr.ProductReleaseIds)
    Log ("Platform=" + $ctr.Platform)
    Log ("VersionToReport=" + $ctr.VersionToReport)
    Log "DONE"
} catch {
    Log ("ERROR: " + $_.Exception.Message)
    Log "DONE"
}
