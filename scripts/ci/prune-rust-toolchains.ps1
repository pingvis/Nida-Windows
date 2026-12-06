# Keep the rust-cache key tied to the pinned compiler only.
# Swatinem/rust-cache hashes every installed toolchain into its key. Hosted
# Windows images ship an extra stable Rust that changes with image updates,
# which silently turns every run into a cache miss. Remove all but the active,
# pinned toolchain before rust-cache computes its key.
[CmdletBinding()]
param([string]$Expected = '1.99.1')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$active = ((& rustup show active-toolchain) -split '\s+')[0]
if ($LASTEXITCODE -ne 0 -or $active -notlike "$Expected-*-pc-windows-msvc") {
    throw "Expected pinned Rust $Expected, got: $active"
}
$installed = @(& rustup toolchain list --quiet)
if ($LASTEXITCODE -ne 0 -or $active -notin $installed) {
    throw 'Could not confirm the active toolchain is installed.'
}
foreach ($toolchain in $installed) {
    if ($toolchain -ne $active) {
        Write-Host "Removing unused hosted-runner toolchain from cache identity: $toolchain"
        & rustup toolchain uninstall $toolchain
        if ($LASTEXITCODE -ne 0) { throw "Could not remove unused toolchain: $toolchain" }
    }
}
Write-Host "Rust dependency cache compiler: $active"
