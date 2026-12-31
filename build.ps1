$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$Dist = Join-Path $Root "dist\Molt"
$ToolsDist = Join-Path $Dist "tools"

Write-Host "[1/3] Building molt.exe (release)..." -ForegroundColor Cyan
Push-Location $Root
cargo build --release
if ($LASTEXITCODE -ne 0) { Pop-Location; exit $LASTEXITCODE }
Pop-Location

Write-Host "[2/3] Building bundled Molt tools (release)..." -ForegroundColor Cyan
Push-Location (Join-Path $Root "tools-src")
cargo build --release --workspace
if ($LASTEXITCODE -ne 0) { Pop-Location; exit $LASTEXITCODE }
Pop-Location

Write-Host "[3/3] Packaging portable/installer bundle in $Dist..." -ForegroundColor Cyan
if (Test-Path $Dist) { Remove-Item $Dist -Recurse -Force }
New-Item -ItemType Directory -Force -Path $ToolsDist | Out-Null

Copy-Item (Join-Path $Root "target\release\molt.exe") (Join-Path $Dist "molt.exe") -Force

$ToolMap = @{
    "rtaskmgr-win32.exe" = "molt-taskmgr.exe"
    "rust-explorer.exe"  = "molt-explorer.exe"
    "rust-settings.exe"  = "molt-settings.exe"
    "rs-du.exe"          = "molt-du.exe"
    "photoview.exe"      = "molt-photoview.exe"
    "purge.exe"          = "molt-purge.exe"
}
$ToolsOut = Join-Path $Root "tools-src\target\release"
foreach ($kv in $ToolMap.GetEnumerator()) {
    $src = Join-Path $ToolsOut $kv.Key
    if (-not (Test-Path $src)) { throw "Missing compiled tool: $src" }
    Copy-Item $src (Join-Path $ToolsDist $kv.Value) -Force
}

Copy-Item (Join-Path $Root "install.ps1") (Join-Path $Dist "install.ps1") -Force
Copy-Item (Join-Path $Root "uninstall.ps1") (Join-Path $Dist "uninstall.ps1") -Force
Copy-Item (Join-Path $Root "README.md") (Join-Path $Dist "README.md") -Force
Copy-Item (Join-Path $Root "LICENSE") (Join-Path $Dist "LICENSE") -Force
Copy-Item (Join-Path $Root "NOTICE") (Join-Path $Dist "NOTICE") -Force

Write-Host "Build complete: $Dist" -ForegroundColor Green
