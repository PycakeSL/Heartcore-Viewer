<#
.SYNOPSIS
    Builds the Windows download of a version: a zip and its SHA-256, in
    .scratch/release/<version>. It publishes nothing and makes no Git tag: the
    commit must carry the tag of the version already (git tag v0.1.0).

.DESCRIPTION
    What it does more than `cargo build --release` and package.ps1:
    - the version is the one asked for, and the build is refused when files
      are not committed: the source of a download must be in the repository;
    - the folders of this computer (they hold the Windows user name) are left
      out of the executable, and every file of the zip is searched for them;
    - the Microsoft C++ runtime is linked in: a computer without its
      redistributable package starts the viewer all the same.

.EXAMPLE
    ./scripts/release.ps1 -Version 0.1.0
.EXAMPLE
    ./scripts/release.ps1 -Version 0.1.0 -Jobs 8
#>
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$')][string]$Version,
    # compilers at once (default: Cargo's own choice)
    [ValidateRange(0, 256)][int]$Jobs = 0
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Split-Path $PSScriptRoot -Parent)).Path
$name = "Heartcore-Viewer-$Version-windows-x64"
$out = Join-Path $root ".scratch/release/$Version"
$folder = Join-Path $out $name
$zip = Join-Path $out "$name.zip"

if (git -C $root status --porcelain) { throw 'Commit the changes first: the source of a download must be in the repository.' }
if ((git -C $root tag --points-at HEAD) -notcontains "v$Version") { throw "This commit has no tag v$Version. Make it first: git tag v$Version" }
if (Test-Path -LiteralPath $out) { throw "There is already a build in $out." }

# This computer's folders, and the short names old tools give them. rustc
# takes the last prefix that matches, so the widest comes first.
$fso = New-Object -ComObject Scripting.FileSystemObject
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$hidden = [ordered]@{ $env:USERPROFILE = 'home'; $cargo = 'cargo'; $target = 'target'; $root = 'heartcore' }
$rust = @('-Ctarget-feature=+crt-static')
$trim = @()
foreach ($path in @($hidden.Keys)) {
    $rust += "--remap-path-prefix=$path=$($hidden[$path])"
    $trim = @("/d1trimfile:`"$path\\`"") + $trim
    if (Test-Path -LiteralPath $path) {
        $short = $fso.GetFolder($path).ShortPath
        if ($short -ne $path) { $trim = @("/d1trimfile:`"$short\\`"") + $trim }
    }
}

$names = 'AURORA_VERSION_TAG', 'CARGO_ENCODED_RUSTFLAGS', 'CL'
$before = @{}
foreach ($key in $names) { $before[$key] = [Environment]::GetEnvironmentVariable($key) }
try {
    $env:AURORA_VERSION_TAG = "v$Version"
    $env:CARGO_ENCODED_RUSTFLAGS = $rust -join [char]0x1f
    # read by cl.exe itself, whichever build script calls it
    $env:CL = $trim -join ' '
    $arguments = @('build', '--release', '--locked', '-p', 'aurora-viewer', '-p', 'aurora-unlock', '--manifest-path', (Join-Path $root 'Cargo.toml'))
    if ($Jobs) { $arguments += '--jobs', $Jobs }
    cargo @arguments
    if ($LASTEXITCODE) { throw 'The build failed.' }
}
finally {
    foreach ($key in $names) { [Environment]::SetEnvironmentVariable($key, $before[$key]) }
}

New-Item -ItemType Directory -Force -Path $out | Out-Null
& (Join-Path $PSScriptRoot 'package.ps1') -Exe (Join-Path $target 'release/aurora-viewer.exe') -Out $folder

# Latin-1 keeps every byte as one character, so the text of the executable
# (plain or UTF-16) can be searched as it is.
$latin = [Text.Encoding]::GetEncoding(28591)
$user = Split-Path $env:USERPROFILE -Leaf
foreach ($file in Get-ChildItem -LiteralPath $folder -Recurse -File) {
    $text = $latin.GetString([IO.File]::ReadAllBytes($file.FullName))
    foreach ($word in "\$user\", "/$user/", "\\$user\\") {
        foreach ($form in $word, $latin.GetString([Text.Encoding]::Unicode.GetBytes($word))) {
            if ($text.IndexOf($form, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw "$($file.Name) holds a folder of this computer."
            }
        }
    }
    if ($file.Extension -eq '.exe' -and $text -match '(?i)(msvcp|vcruntime)140(_1)?\.dll\x00') {
        throw "$($file.Name) needs the Microsoft C++ runtime ($($Matches[0].Trim([char]0)))."
    }
}

Compress-Archive -LiteralPath $folder -DestinationPath $zip
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$zip.sha256", "$hash  $name.zip`n", [Text.UTF8Encoding]::new($false))
Write-Host "$zip"
Write-Host "SHA-256 $hash"
