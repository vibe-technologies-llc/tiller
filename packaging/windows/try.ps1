param(
    [string]$Assets = "assets",
    [string]$ScreenDir = "screen"
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$cargoToml = Get-Content -Path (Join-Path $repoRoot "Cargo.toml") -Raw
if ($cargoToml -notmatch '(?m)^version = "([^"]+)"') {
    throw "could not read version from Cargo.toml"
}
$version = $Matches[1]

$installer = Get-ChildItem -Path $Assets -Filter "tiller-*-x86_64-setup.exe" | Select-Object -First 1
if (-not $installer) {
    throw "no Windows installer found in $Assets"
}

New-Item -ItemType Directory -Force -Path $ScreenDir | Out-Null

$settingsDir = Join-Path $env:APPDATA "tiller"
$settingsFile = Join-Path $settingsDir "desktop.toml"
New-Item -ItemType Directory -Force -Path $settingsDir | Out-Null
if (-not (Test-Path $settingsFile)) {
    Set-Content -Path $settingsFile -Value "version = 1" -Encoding ASCII
}

$install = Start-Process -FilePath $installer.FullName -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait -PassThru
if ($install.ExitCode -ne 0) {
    throw "installer exited with code $($install.ExitCode)"
}

$installDir = Join-Path $env:LOCALAPPDATA "Programs\tiller"
$exe = Join-Path $installDir "tiller.exe"
$shortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\tiller.lnk"
$uninstaller = Join-Path $installDir "unins000.exe"

foreach ($expected in @($exe, $shortcut, $uninstaller)) {
    if (-not (Test-Path $expected)) {
        throw "missing after install: $expected"
    }
}

$printedVersion = (& $exe --version | Out-String).Trim()
if ($printedVersion -ne "tiller $version") {
    throw "unexpected --version output: '$printedVersion'"
}

$app = Start-Process -FilePath $exe -PassThru
try {
    $deadline = (Get-Date).AddSeconds(30)
    $windowFound = $false

    while ((Get-Date) -lt $deadline) {
        $app.Refresh()
        if ($app.HasExited) {
            throw "tiller exited before opening a window (code $($app.ExitCode))"
        }
        if ($app.MainWindowHandle -ne [IntPtr]::Zero) {
            $windowFound = $true
            break
        }
        Start-Sleep -Milliseconds 250
    }

    if (-not $windowFound) {
        throw "no window appeared within 30 seconds"
    }

    Start-Sleep -Seconds 5
    $settingsAreKept = (Get-Content -Path $settingsFile -Raw).Trim() -ne "version = 1"

    try {
        Add-Type -AssemblyName System.Windows.Forms
        Add-Type -AssemblyName System.Drawing
        $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bitmap = New-Object System.Drawing.Bitmap($bounds.Width, $bounds.Height)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $bitmap.Save((Join-Path $ScreenDir "windows-screen.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $graphics.Dispose()
        $bitmap.Dispose()
    } catch {
        Write-Warning "screenshot was not captured: $_"
    }

    if (-not $settingsAreKept) {
        throw "tiller did not write its settings"
    }

    [void]$app.CloseMainWindow()
    Start-Sleep -Seconds 2
} finally {
    if (-not $app.HasExited) {
        Stop-Process -Id $app.Id -Force
        $app.WaitForExit(5000) | Out-Null
    }
}

$uninstall = Start-Process -FilePath $uninstaller -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -Wait -PassThru
if ($uninstall.ExitCode -ne 0) {
    throw "uninstaller exited with code $($uninstall.ExitCode)"
}

$cleanupDeadline = (Get-Date).AddSeconds(10)
while ((Test-Path $installDir) -and ((Get-Date) -lt $cleanupDeadline)) {
    Start-Sleep -Milliseconds 250
}

if (Test-Path $exe) {
    throw "tiller.exe remained after uninstall"
}
if (Test-Path $shortcut) {
    throw "Start menu shortcut remained after uninstall"
}
if (-not (Test-Path $settingsFile)) {
    throw "settings file was removed by uninstall"
}
