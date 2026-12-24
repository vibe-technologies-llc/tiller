param(
    [string]$Output = "assets"
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$innoVersion = "7.1.1"
$innoUrl = "https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe"
$innoSha256 = "8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$outputDir = if ([System.IO.Path]::IsPathRooted($Output)) {
    $Output
} else {
    Join-Path (Get-Location).Path $Output
}

New-Item -ItemType Directory -Force -Path $outputDir | Out-Null
$outputDir = (Resolve-Path $outputDir).Path

Push-Location $repoRoot
try {
    $cargoToml = Get-Content -Path (Join-Path $repoRoot "Cargo.toml") -Raw
    if ($cargoToml -notmatch '(?m)^version = "([^"]+)"') {
        throw "could not read version from Cargo.toml"
    }
    $version = $Matches[1]
    $baseVersion = ($version -split '-', 2)[0]
    $numericVersion = "$baseVersion.0"

    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME ".cargo" }
    $sysroot = (& rustc --print sysroot).Trim()
    $stdSources = Join-Path $sysroot "lib\rustlib\src\rust"
    $separator = [char]0x1f

    $env:CARGO_ENCODED_RUSTFLAGS = @(
        "-Ctarget-cpu=x86-64",
        "--remap-path-prefix=$cargoHome=/cargo",
        "--remap-path-prefix=$repoRoot=/tiller",
        "--remap-path-prefix=$stdSources=/rust"
    ) -join $separator

    & cargo build --locked --release --package tiller-desktop
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot "target" }
    $binary = Join-Path $targetDir "release\tiller.exe"
    if (-not (Test-Path $binary)) {
        throw "expected binary at $binary"
    }

    $work = Join-Path ([System.IO.Path]::GetTempPath()) ("tiller-win-" + [System.Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $work | Out-Null

    try {
        $iconFile = Join-Path $work "tiller.ico"
        & python (Join-Path $repoRoot "packaging\icon.py") ico (Join-Path $repoRoot "packaging\tiller.svg") $iconFile
        if ($LASTEXITCODE -ne 0) {
            throw "icon generation failed with exit code $LASTEXITCODE"
        }

        $iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1)
        if (-not $iscc) {
            $cacheRoot = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $work }
            $innoDir = Join-Path $cacheRoot "inno-setup-$innoVersion"
            $iscc = Join-Path $innoDir "ISCC.exe"

            if (-not (Test-Path $iscc)) {
                $setupExe = Join-Path $work "innosetup-$innoVersion-x64.exe"
                Invoke-WebRequest -Uri $innoUrl -OutFile $setupExe
                $actualSha256 = (Get-FileHash -Path $setupExe -Algorithm SHA256).Hash.ToLowerInvariant()
                if ($actualSha256 -ne $innoSha256) {
                    throw "Inno Setup SHA-256 mismatch: expected $innoSha256, got $actualSha256"
                }

                $install = Start-Process -FilePath $setupExe -ArgumentList "/VERYSILENT", "/CURRENTUSER", "/SUPPRESSMSGBOXES", "/NORESTART", "/DIR=$innoDir" -Wait -PassThru
                if ($install.ExitCode -ne 0) {
                    throw "Inno Setup install failed with exit code $($install.ExitCode)"
                }
            }
        }

        $iss = Join-Path $repoRoot "packaging\windows\tiller.iss"
        & $iscc "/DAppVersion=$version" "/DNumericVersion=$numericVersion" "/DBinary=$binary" "/DIconFile=$iconFile" "/DOutputDir=$outputDir" $iss
        if ($LASTEXITCODE -ne 0) {
            throw "ISCC failed with exit code $LASTEXITCODE"
        }

        $installer = Join-Path $outputDir "tiller-$version-x86_64-setup.exe"
        if (-not (Test-Path $installer)) {
            throw "expected installer at $installer"
        }
    } finally {
        Remove-Item -Recurse -Force -Path $work -ErrorAction SilentlyContinue
    }
} finally {
    Pop-Location
}
