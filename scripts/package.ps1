# Builds the release exe and packages it for Windows with cargo-packager (see Packager.toml):
#   dist\Sky-Island-Setup-<version>.exe   the setup (NSIS), for the current user; the app's update check runs this one
#   dist\Sky-Island-<version>.msi         the Windows Installer package (WiX), for all users
# Needs cargo-packager (cargo install cargo-packager --version 0.11.8 --locked). It downloads the NSIS and WiX tools
# the first time, and checks them against the hashes it has built in.
#
# Run from anywhere:  powershell -ExecutionPolicy Bypass -File scripts\package.ps1
# GitHub runs it too: see .github\workflows\windows-packages.yml.
#
# Before it builds, it checks that the working tree is what a release is made from (see below), runs the tests, and
# runs the crate check (cargo deny) when that is installed. The build uses exactly the crate versions in Cargo.lock.
#   -CheckOnly    only check the working tree and the tools, then stop (builds nothing, writes nothing)
#   -AllowDirty   build even with other changes in the working tree (a test build: do not release it)
param(
    [switch]$AllowDirty,
    [switch]$CheckOnly
)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
Write-Host "Packaging Sky Island $version"

if (-not (Get-Command cargo-packager -ErrorAction SilentlyContinue)) {
    throw 'cargo-packager is not installed. Run: cargo install cargo-packager --version 0.11.8 --locked'
}

# Packager.toml holds its own copy of the version; the setup is named after it.
$packagerVersion = (Select-String -Path Packager.toml -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
if ($packagerVersion -ne $version) { throw "Cargo.toml says $version but Packager.toml says $packagerVersion" }

# A release is built from the working tree BEFORE it is committed, and the only changes it makes are the version bump
# and the regenerated licence list. Anything else that differs from the last commit would be in the setup without
# being in the commit that CI tests, so it stops here.
$bump = @('Cargo.toml', 'Cargo.lock', 'Packager.toml', 'THIRD-PARTY-LICENSES.txt', 'THIRD-PARTY-LICENSES-linux.txt')
if (Get-Command git -ErrorAction SilentlyContinue) {
    $other = @(git status --porcelain --untracked-files=all | ForEach-Object { $_.Substring(3).Trim('"') } | Where-Object { $_ -and ($bump -notcontains $_) })
    if ($other.Count -gt 0) {
        $list = ($other | ForEach-Object { "  $_" }) -join "`n"
        if ($AllowDirty) {
            Write-Warning "These files differ from the last commit (building anyway, because of -AllowDirty):`n$list"
        } else {
            throw "These files differ from the last commit, so the setup would not be what CI tested:`n$list`nCommit or undo them, or use -AllowDirty for a test build."
        }
    }
} else {
    Write-Warning 'git was not found, so the working tree was not checked.'
}

if ($CheckOnly) {
    Write-Host 'Checks passed (-CheckOnly: nothing was built).'
    return
}

cargo test --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo test failed' }

if (Get-Command cargo-deny -ErrorAction SilentlyContinue) {
    cargo deny check
    if ($LASTEXITCODE -ne 0) { throw 'cargo deny check failed' }
} else {
    Write-Warning 'cargo-deny is not installed, so the crate check was skipped (CI runs it).'
}

cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

# The licences of the crates built into the exe travel with it.
& (Join-Path $PSScriptRoot 'third-party.ps1')
if ($LASTEXITCODE -ne 0 -or -not $?) { throw 'third-party licence list failed' }

# The files that go next to the exe. They are added here, in a copy of Packager.toml made only for this build,
# because cargo-packager's `resources` setting is shared by every format and would put them into the Linux packages.
$lines = Get-Content Packager.toml -Encoding UTF8
$first = ($lines | Select-String -Pattern '^\[' | Select-Object -First 1).LineNumber - 1
$resources = 'resources = ["LICENSE", "THIRD-PARTY-LICENSES.txt", "README.md"]'
$config = Join-Path (Get-Location) 'packager-windows.toml'
try {
    # Written this way because Windows PowerShell 5.1 has no UTF-8 without a byte order mark in Set-Content.
    [IO.File]::WriteAllLines($config, [string[]](@($lines[0..($first - 1)]) + $resources + @($lines[$first..($lines.Count - 1)])))
    cargo packager --config $config --formats nsis,wix
    if ($LASTEXITCODE -ne 0) { throw 'cargo-packager failed' }
} finally {
    Remove-Item $config -ErrorAction SilentlyContinue
}

# cargo-packager names them sky-island_<version>_x64-setup.exe and sky-island_<version>_x64_en-US.msi. The app's
# update check (and that of 1.6.1 and earlier) looks for exactly Sky-Island-Setup-<version>.exe, so rename them.
$setup = Get-ChildItem dist -Filter "*_${version}_x64-setup.exe" | Select-Object -First 1
$msi = Get-ChildItem dist -Filter "*_${version}_x64_*.msi" | Select-Object -First 1
if (-not $setup -or -not $msi) { throw 'cargo-packager did not leave the setup and the .msi in dist' }
Move-Item $setup.FullName "dist\Sky-Island-Setup-$version.exe" -Force
Move-Item $msi.FullName "dist\Sky-Island-$version.msi" -Force
foreach ($name in "Sky-Island-Setup-$version.exe", "Sky-Island-$version.msi") {
    $hash = (Get-FileHash "dist\$name" -Algorithm SHA256).Hash.ToLower()
    Write-Host "Created dist\$name  (SHA-256 $hash)"
}
