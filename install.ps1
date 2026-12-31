$ErrorActionPreference = "Stop"
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
$Exe = Join-Path $Here "molt.exe"
if (-not (Test-Path $Exe)) {
    $Exe = Join-Path $Here "dist\Molt\molt.exe"
}
if (-not (Test-Path $Exe)) {
    throw "molt.exe not found. Run build.ps1 first or run install.ps1 from the release folder."
}

# Stop any running Molt, bundled tools, or legacy Smooth instances cleanly
foreach ($name in @("molt", "smooth", "molt-explorer", "molt-taskmgr", "molt-settings", "molt-du", "molt-photoview", "molt-purge")) {
    Get-Process -Name $name -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
Start-Sleep -Milliseconds 600

# Create default universal config on first install (preserves existing config if present)
$DataDir = Join-Path $env:LOCALAPPDATA "Molt"
$CfgPath = Join-Path $DataDir "config.toml"
if (-not (Test-Path $CfgPath)) {
    New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
    $DefaultCfg = @"
[general]
language = "auto"
size = 100.0
replace_taskbar = true
win_key = true
alt_tab = true
media_keys = true
clips_key = true
search_key = true
updates = false

[look]
theme = "auto"
glass = "live"
border = "normal"

[bar]
edge = "bottom"
distance = 2.0
island_gap = 4.0
backing = "filled"
previews = "always"
start_button = "molt"

[status]
keyboard_pill = false

[pill]
at_rest = "nothing"
brightness = false
music = true
keys = false

[home]
media = true
timer = false
notifications = true

[search]
files = true
start_at = "middle"
pinned = true
all_apps = true
apps_as = "grid"

[alerts]
in_pill = false
card = "bottom-right"
only_ours = true

[tools]
task_manager = ""
file_manager = ""
settings = ""
"@
    [System.IO.File]::WriteAllText($CfgPath, $DefaultCfg, (New-Object System.Text.UTF8Encoding($false)))
}

Write-Host "Installing Molt to $env:LOCALAPPDATA\Programs\Molt..." -ForegroundColor Cyan
& $Exe --install
Write-Host "Molt installed and started!" -ForegroundColor Green
