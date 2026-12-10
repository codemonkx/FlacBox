param(
    [switch]$Purge
)

$ErrorActionPreference = "Stop"

# 1. Stop any running FlacBox processes
Stop-Process -Name "flacbox" -ErrorAction SilentlyContinue
Stop-Process -Name "flacbox-native" -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 200

# 2. Remove installed binary directory
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\FlacBox"
if (Test-Path $InstallDir) {
    Remove-Item -Path $InstallDir -Recurse -Force
    Write-Host "Removed $InstallDir" -ForegroundColor Green
}

# 3. Remove Start Menu shortcut
$ShortcutPath = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\FlacBox.lnk"
if (Test-Path $ShortcutPath) {
    Remove-Item -Path $ShortcutPath -Force
    Write-Host "Removed Start Menu shortcut $ShortcutPath" -ForegroundColor Green
}

# 4. Clean user PATH entry
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath) {
    $Filtered = ($UserPath -split ";" | Where-Object {
        $_ -and $_.Trim() -ne "" -and ($_.TrimEnd("\") -ine $InstallDir.TrimEnd("\"))
    }) -join ";"
    if ($Filtered -ne $UserPath) {
        [Environment]::SetEnvironmentVariable("Path", $Filtered, "User")
        Write-Host "Removed $InstallDir from user PATH." -ForegroundColor Green
    }
}

# 5. Optional cleanup of cached library index, artwork cache, and session config
if (-not $Purge) {
    $Reply = Read-Host "Also remove cached library index, artwork cache, and session config? [y/N]"
    if ($Reply -match "^(y|yes)$") {
        $Purge = $true
    }
}

if ($Purge) {
    $CachePaths = @(
        (Join-Path $env:APPDATA "flacbox"),
        (Join-Path $env:LOCALAPPDATA "flacbox"),
        (Join-Path $env:LOCALAPPDATA "com.flacbox.player")
    )
    foreach ($p in $CachePaths) {
        if (Test-Path $p) {
            Remove-Item -Path $p -Recurse -Force
        }
    }
    Write-Host "Removed cached library index, artwork cache, and session config." -ForegroundColor Green
}

Write-Host "Uninstalled FlacBox. Your music files remain completely untouched." -ForegroundColor Cyan

