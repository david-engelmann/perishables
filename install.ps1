<#
.SYNOPSIS
Install a prebuilt perishables release binary with SHA-256 verification.

.DESCRIPTION
Downloads the Windows release zip and SHA256SUMS from GitHub Releases,
verifies the archive SHA-256 digest before extraction, and installs
perishables.exe into the destination directory. The staged binary is
version-checked before it replaces any existing install, so a bad
download leaves a working install standing. This is the PowerShell
counterpart of install.sh and follows the same contract: mandatory
checksum verification, fail closed, staged replace.

.PARAMETER Version
Release tag to install, as vX.Y.Z or X.Y.Z. Defaults to the latest
release when omitted, falling back to v0.2.1 when the latest release
cannot be resolved.

.PARAMETER InstallDir
Destination directory. Defaults to $HOME/.local/bin.

.PARAMETER BaseUrl
Releases base URL. Defaults to the perishables GitHub Releases root.
A local directory holding the release layout also works, which makes
the script testable offline.

.PARAMETER Target
Target triple. Defaults to x86_64-pc-windows-msvc, the only target
published as a zip archive.

.EXAMPLE
./install.ps1 -Version v0.2.1 -InstallDir "$HOME/.local/bin"

.NOTES
Environment fallbacks: PERISHABLES_VERSION, INSTALL_DIR,
PERISHABLES_BASE_URL, and PERISHABLES_TARGET supply the defaults when
the matching parameter is omitted. When the script is downloaded and
run in memory, pass the settings through those environment variables.
#>

[CmdletBinding()]
param(
    [string]$Version,
    [string]$InstallDir,
    [string]$BaseUrl,
    [string]$Target
)

$ErrorActionPreference = 'Stop'
$DefaultVersion = 'v0.2.1'
$DefaultBaseUrl = 'https://github.com/david-engelmann/perishables/releases'
$DefaultTarget = 'x86_64-pc-windows-msvc'

function Fail([string]$Message) {
    [Console]::Error.WriteLine("install.ps1: error: $Message")
    if ($PSCommandPath) { exit 1 }
    throw "install.ps1: error: $Message"
}

function Test-ValidVersion([string]$Text) {
    return $Text -match '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\z'
}

function ConvertTo-LocalPath([string]$Url) {
    if ($Url.StartsWith('file://')) {
        return ([Uri]$Url).LocalPath
    }
    if (Test-Path -LiteralPath $Url -PathType Container) { return $Url }
    return $null
}

if (-not $Version) { $Version = $env:PERISHABLES_VERSION }
if (-not $InstallDir) { $InstallDir = $env:INSTALL_DIR }
if (-not $InstallDir) { $InstallDir = Join-Path $HOME '.local/bin' }
if (-not $BaseUrl) { $BaseUrl = $env:PERISHABLES_BASE_URL }
if (-not $BaseUrl) { $BaseUrl = $DefaultBaseUrl }
if (-not $Target) { $Target = $env:PERISHABLES_TARGET }
if (-not $Target) { $Target = $DefaultTarget }
$BaseUrl = $BaseUrl.TrimEnd('/')

if ($Target -notmatch 'pc-windows-msvc\z') {
    Fail "target $Target is not a Windows MSVC target; only Windows targets are published as zip archives (use install.sh for the tar.gz targets)"
}

function Resolve-Tag {
    if ($Version) {
        $bare = $Version -replace '^v', ''
        if (-not (Test-ValidVersion $bare)) {
            Fail "invalid version: $Version (expected vX.Y.Z or X.Y.Z)"
        }
        return "v$bare"
    }
    $local = ConvertTo-LocalPath $BaseUrl
    if ($null -eq $local -and $BaseUrl -match '^https?://') {
        try {
            $response = Invoke-WebRequest -Uri "$BaseUrl/latest" -MaximumRedirection 0 -ErrorAction Stop
        } catch {
            $response = $_.Exception.Response
        }
        if ($null -ne $response) {
            $location = $null
            if ($response.Headers -and $response.Headers.Location) {
                $location = $response.Headers.Location.ToString()
            } elseif ($response.BaseResponse -and $response.BaseResponse.ResponseUri) {
                $location = $response.BaseResponse.ResponseUri.ToString()
            }
            if ($location -match '/tag/(v[^/?]+)') {
                return $Matches[1]
            }
        }
    }
    return $DefaultVersion
}

$Tag = Resolve-Tag
$Stage = "perishables-$Tag-$Target"
$Archive = "$Stage.zip"

$localBase = ConvertTo-LocalPath $BaseUrl
$assetPrefix = "$BaseUrl/download/$Tag"
if ($null -ne $localBase) {
    if (Test-Path -LiteralPath (Join-Path $localBase "download/$Tag/SHA256SUMS")) {
        $assetPrefix = Join-Path $localBase "download/$Tag"
    } elseif (Test-Path -LiteralPath (Join-Path $localBase "$Tag/SHA256SUMS")) {
        $assetPrefix = Join-Path $localBase $Tag
    } elseif (Test-Path -LiteralPath (Join-Path $localBase 'SHA256SUMS')) {
        $assetPrefix = $localBase
    } else {
        $assetPrefix = Join-Path $localBase "download/$Tag"
    }
}

$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("perishables-install-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmpDir -Force | Out-Null
try {
    $archivePath = Join-Path $tmpDir $Archive
    $sumsPath = Join-Path $tmpDir 'SHA256SUMS'

    function Fetch([string]$Source, [string]$Destination) {
        if ($null -ne $localBase) {
            Copy-Item -LiteralPath $Source -Destination $Destination -ErrorAction Stop
        } else {
            Invoke-WebRequest -Uri $Source -OutFile $Destination -ErrorAction Stop
        }
    }

    try { Fetch "$assetPrefix/$Archive" $archivePath } catch { Fail "failed to download $assetPrefix/$Archive" }
    try { Fetch "$assetPrefix/SHA256SUMS" $sumsPath } catch { Fail "failed to download $assetPrefix/SHA256SUMS" }

    $expected = $null
    foreach ($line in Get-Content -LiteralPath $sumsPath) {
        $parts = $line -split '\s+', 2
        if ($parts.Count -lt 2) { continue }
        $name = $parts[1].Trim().TrimStart('*') -replace '^\./', ''
        if ($name -eq $Archive) { $expected = $parts[0].ToLowerInvariant(); break }
    }
    if (-not $expected) {
        Fail "archive $Archive not listed in SHA256SUMS"
    }
    if ($expected -notmatch '^[0-9a-f]{64}\z') {
        Fail "malformed SHA-256 entry for $Archive in SHA256SUMS: $expected"
    }
    $actual = (Get-FileHash -LiteralPath $archivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        [Console]::Error.WriteLine("install.ps1: error: SHA-256 checksum mismatch for $Archive")
        [Console]::Error.WriteLine("  expected: $expected")
        [Console]::Error.WriteLine("  actual:   $actual")
        if ($PSCommandPath) { exit 1 }
        throw "install.ps1: error: SHA-256 checksum mismatch for $Archive"
    }

    $extractDir = Join-Path $tmpDir 'extract'
    Expand-Archive -LiteralPath $archivePath -DestinationPath $extractDir -Force
    $extractedBin = Join-Path $extractDir "$Stage/perishables.exe"
    if (-not (Test-Path -LiteralPath $extractedBin -PathType Leaf)) {
        Fail "expected binary $Stage/perishables.exe missing inside verified archive $Archive"
    }

    $bareTag = $Tag -replace '^v', ''
    $versionOutput = & $extractedBin --version
    if ($versionOutput -ne "perishables $bareTag") {
        Fail "staged binary reports '$versionOutput', expected 'perishables $bareTag'; refusing to install"
    }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    $stagedDest = Join-Path $InstallDir ".perishables.tmp.$PID.exe"
    Copy-Item -LiteralPath $extractedBin -Destination $stagedDest -Force
    Move-Item -LiteralPath $stagedDest -Destination (Join-Path $InstallDir 'perishables.exe') -Force

    Write-Host "Installed perishables $Tag ($Target) to $InstallDir/perishables.exe"
    $pathEntries = $env:PATH -split ';'
    if ($pathEntries -notcontains $InstallDir) {
        Write-Host "Note: $InstallDir is not on your PATH. Add it to run perishables from any directory."
    }
} finally {
    if (Test-Path -LiteralPath $tmpDir) {
        Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
