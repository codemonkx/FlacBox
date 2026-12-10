$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $RootDir

$PrebuiltExe = Join-Path $RootDir "flacbox.exe"
$SourceExe = Join-Path $RootDir "flacbox-native\target\release\flacbox-native.exe"

if (Test-Path $PrebuiltExe) {
    $BinSrc = $PrebuiltExe
    Write-Host "Using prebuilt flacbox.exe..." -ForegroundColor Green
} else {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Write-Host ""
        Write-Host "Pre-flight check failed: Rust toolchain (cargo) was not found." -ForegroundColor Red
        Write-Host ""
        Write-Host "Install Rust and the MSVC C++ Build Tools first:" -ForegroundColor Yellow
        Write-Host "  winget install Rustlang.Rustup"
        Write-Host "  winget install Microsoft.VisualStudio.2022.BuildTools --override `"--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended`""
        Write-Host ""
        exit 1
    }

    Write-Host "Building FlacBox release binary..." -ForegroundColor Cyan
    & cargo build --release --manifest-path (Join-Path $RootDir "flacbox-native\Cargo.toml")
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }

    if (Test-Path $SourceExe) {
        $BinSrc = $SourceExe
    } elseif (Test-Path (Join-Path $RootDir "flacbox-native\target\release\flacbox.exe")) {
        $BinSrc = Join-Path $RootDir "flacbox-native\target\release\flacbox.exe"
    } else {
        throw "Built binary not found under flacbox-native\target\release\."
    }
}

Get-Process -Name "flacbox", "flacbox-native" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 200

$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\FlacBox"
$InstallExe = Join-Path $InstallDir "flacbox.exe"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item -Path $BinSrc -Destination $InstallExe -Force

# Add install directory to User PATH if not already present
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
$PathParts = @()
if ($UserPath) {
    $PathParts = $UserPath -split ";" | Where-Object { $_ -and $_.Trim() -ne "" }
}
if (-not ($PathParts | Where-Object { $_.TrimEnd("\") -ieq $InstallDir.TrimEnd("\") })) {
    $NewPath = ($PathParts + $InstallDir) -join ";"
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    Write-Host "Added $InstallDir to user PATH." -ForegroundColor Green
}

# Create Start Menu shortcut
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$ShortcutPath = Join-Path $StartMenuDir "FlacBox.lnk"
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = $InstallExe
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "Pure-Rust Bit-Perfect Audio Player"
$Shortcut.IconLocation = "$InstallExe,0"
$Shortcut.Save()

Write-Host "Installed FlacBox to $InstallExe" -ForegroundColor Green
Write-Host "Created Start Menu shortcut at $ShortcutPath" -ForegroundColor Green

