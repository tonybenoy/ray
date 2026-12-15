# Template: CI replaces __VERSION__ and __SHA256__ when publishing a release.
# Chocolatey shims ray.exe from the tools folder onto PATH automatically.
$ErrorActionPreference = 'Stop'
$toolsDir = Split-Path -Parent $MyInvocation.MyCommand.Definition

Get-ChocolateyWebFile -PackageName 'ray' `
    -FileFullPath (Join-Path $toolsDir 'ray.exe') `
    -Url64bit 'https://github.com/tonybenoy/ray/releases/download/v__VERSION__/ray.exe' `
    -Checksum64 '__SHA256__' `
    -ChecksumType64 'sha256'
