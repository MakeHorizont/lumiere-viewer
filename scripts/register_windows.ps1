param(
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$BatPath = Join-Path $RepoRoot "run_viewer.bat"
$AppKey = "HKCU:\Software\Classes\Applications\LumiereViewer"
$Extensions = @(
    ".jpg", ".jpeg", ".jpe", ".jfif", ".png", ".apng",
    ".webp", ".gif", ".avif", ".heic", ".heif", ".jxl",
    ".svg", ".bmp", ".ico", ".tiff", ".tif", ".tga"
)

if ($Uninstall) {
    if (Test-Path $AppKey) { Remove-Item -Path $AppKey -Recurse -Force }
    foreach ($ext in $Extensions) {
        $owKey = "HKCU:\Software\Classes\$ext\OpenWithList\LumiereViewer"
        if (Test-Path $owKey) { Remove-Item -Path $owKey -Recurse -Force }
    }
    Write-Output "LumiereViewer unregistered from HKCU Open With."
    exit 0
}

New-Item -Path "$AppKey\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path $AppKey -Name "FriendlyAppName" -Value "Lumiere Viewer"
Set-ItemProperty -Path "$AppKey\shell\open\command" -Name "(Default)" -Value "`"$BatPath`" `"%1`""

foreach ($ext in $Extensions) {
    $owKey = "HKCU:\Software\Classes\$ext\OpenWithList\LumiereViewer"
    New-Item -Path $owKey -Force | Out-Null
}

Write-Output "LumiereViewer registered in HKCU 'Open With' for $($Extensions.Count) image formats."
