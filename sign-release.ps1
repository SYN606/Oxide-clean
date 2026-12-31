<#
.SYNOPSIS
    Signs dist\oxide-clean.exe and dist\OxideClean-Setup.exe with Authenticode (Publisher: SYN606).
.PARAMETER PfxPath
    Optional path to a .pfx code-signing certificate. If omitted, uses the best matching cert in the Windows Cert Store (/a).
.PARAMETER PfxPassword
    Optional password for the .pfx certificate.
#>
param(
    [string]$PfxPath = "",
    [string]$PfxPassword = ""
)

$ErrorActionPreference = "Stop"
$TimestampUrl = "http://timestamp.digicert.com"

$signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $signtool) {
    $kitBin = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
    if ($kitBin) { $signtool = $kitBin }
}
if (-not $signtool) {
    Write-Error "signtool.exe not found. Install the Windows 10/11 SDK."
}

function Invoke-Sign([string]$TargetPath) {
    if (-not (Test-Path $TargetPath)) {
        Write-Error "File not found: $TargetPath"
    }
    $args = @("sign", "/fd", "SHA256", "/tr", $TimestampUrl, "/td", "SHA256")
    if ($PfxPath) {
        $args += @("/f", $PfxPath)
        if ($PfxPassword) { $args += @("/p", $PfxPassword) }
    } else {
        $args += "/a"
    }
    $args += $TargetPath
    & $signtool @args
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Signing failed for $TargetPath"
    }
}

Write-Host "1/3 Signing dist\oxide-clean.exe..."
Invoke-Sign "$PSScriptRoot\dist\oxide-clean.exe"

Write-Host "2/3 Rebuilding OxideClean-Setup.exe with signed app binary..."
wsl bash -lc "cd /mnt/d/projects/Disk-Cleaner && makensis installer.nsi"
if ($LASTEXITCODE -ne 0) {
    Write-Error "makensis failed."
}

Write-Host "3/3 Signing dist\OxideClean-Setup.exe..."
Invoke-Sign "$PSScriptRoot\dist\OxideClean-Setup.exe"

Write-Host "Done! Both binaries are signed and timestamped."
