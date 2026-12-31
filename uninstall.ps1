$Installed = Join-Path $env:LOCALAPPDATA "Programs\Molt\molt.exe"
if (Test-Path $Installed) {
    & $Installed --uninstall
} else {
    Write-Host "Molt is not installed in $env:LOCALAPPDATA\Programs\Molt" -ForegroundColor Yellow
}
