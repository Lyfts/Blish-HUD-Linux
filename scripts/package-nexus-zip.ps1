<#
.SYNOPSIS
    Builds and packages blish_hud_nexus.dll and Blish HUD into a single zip
    ready to extract directly into <GW2>\addons\.
#>
[CmdletBinding()]
param(
    [string]$BlishBuildDir = "Blish HUD\bin\x64\Release\net472",
    [string]$OutputZip = "dist\Blish-HUD-Nexus.zip",
    [switch]$SkipBlishBuild,
    [switch]$SkipRustBuild
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot

function Resolve-RepoOrCallerPath([string]$PathValue, [bool]$WasExplicit) {
    if ([System.IO.Path]::IsPathRooted($PathValue)) {
        return [System.IO.Path]::GetFullPath($PathValue)
    }
    $Base = if ($WasExplicit) { (Get-Location).Path } else { $RepoRoot }
    return [System.IO.Path]::GetFullPath((Join-Path $Base $PathValue))
}

$ResolvedBlishDir = Resolve-RepoOrCallerPath $BlishBuildDir $PSBoundParameters.ContainsKey("BlishBuildDir")
$ResolvedOutputZip = Resolve-RepoOrCallerPath $OutputZip $PSBoundParameters.ContainsKey("OutputZip")

Push-Location $RepoRoot
try {
    if (-not $SkipBlishBuild) {
        Write-Host "==> Restoring and building Blish HUD..."
        & msbuild "Blish HUD\Blish HUD.csproj" -t:Restore -p:Configuration=Release -p:Platform=x64
        if ($LASTEXITCODE -ne 0) { throw "msbuild restore failed with exit code $LASTEXITCODE" }

        & msbuild "Blish HUD\Blish HUD.csproj" -p:Configuration=Release -p:Platform=x64
        if ($LASTEXITCODE -ne 0) { throw "msbuild build failed with exit code $LASTEXITCODE" }
    }

    if (-not $SkipRustBuild) {
        Write-Host "==> Building blish_hud_nexus.dll..."
        & cargo +nightly build --release --target x86_64-pc-windows-msvc --manifest-path nexus-addon\Cargo.toml
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    }

    $BlishExe = Join-Path $ResolvedBlishDir "Blish HUD.exe"
    if (-not (Test-Path $BlishExe)) {
        throw "Blish HUD.exe not found at '$BlishExe'. Build Blish HUD first or pass -BlishBuildDir."
    }

    $TargetDll = Join-Path $RepoRoot "nexus-addon\target\x86_64-pc-windows-msvc\release\blish_hud_nexus.dll"
    $FallbackDll = Join-Path $RepoRoot "nexus-addon\target\release\blish_hud_nexus.dll"
    if (Test-Path $TargetDll) {
        $DllPath = $TargetDll
    } elseif (Test-Path $FallbackDll) {
        $DllPath = $FallbackDll
    } else {
        throw "Built Nexus DLL not found at '$TargetDll' or '$FallbackDll'."
    }

    $StagingDir = Join-Path ([System.IO.Path]::GetTempPath()) ("blish-nexus-staging-" + [System.Guid]::NewGuid().ToString("N"))
    try {
        $StagedBlishDir = Join-Path $StagingDir "blish_hud"
        New-Item -ItemType Directory -Force -Path $StagedBlishDir | Out-Null

        Copy-Item -Path $DllPath -Destination (Join-Path $StagingDir "blish_hud_nexus.dll") -Force
        Copy-Item -Path (Join-Path $ResolvedBlishDir "*") -Destination $StagedBlishDir -Recurse -Force
        Remove-Item -Path (Join-Path $StagedBlishDir "Blish HUD.xml") -Force -ErrorAction SilentlyContinue

        $OutputParent = Split-Path -Parent $ResolvedOutputZip
        if ($OutputParent) {
            New-Item -ItemType Directory -Force -Path $OutputParent | Out-Null
        }
        if (Test-Path $ResolvedOutputZip) {
            Remove-Item -Path $ResolvedOutputZip -Force
        }

        Write-Host "==> Creating zip archive: $ResolvedOutputZip"
        Compress-Archive -Path (Join-Path $StagingDir "*") -DestinationPath $ResolvedOutputZip -Force

        $ZipItem = Get-Item $ResolvedOutputZip
        $TopLevelEntries = Get-ChildItem -Path $StagingDir | Select-Object -ExpandProperty Name
        $BlishFileCount = (Get-ChildItem -Path $StagedBlishDir -Recurse -File).Count
        Write-Host "==> Created: $($ZipItem.FullName) ($([Math]::Round($ZipItem.Length / 1MB, 2)) MB)"
        Write-Host "==> Root entries: $($TopLevelEntries -join ', ') ($BlishFileCount files under blish_hud/)"
    }
    finally {
        if (Test-Path $StagingDir) {
            Remove-Item -Path $StagingDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
finally {
    Pop-Location
}
