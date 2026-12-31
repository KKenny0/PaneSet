[CmdletBinding()]
param(
    [string]$TargetDirectory = 'target\paneset-panels-preview',
    [switch]$Check
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'The Windows preview requires Windows.' }
$originalDir = $env:PANESET_BUNDLE_DIR
$originalVersion = $env:PANESET_BUNDLE_VERSION

function Get-BundleDigest([string[]] $Files) {
    $ids = ($Files | ForEach-Object { (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash }) -join ''
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::ASCII.GetBytes($ids))).Replace('-', '').Substring(0, 24)
    } finally {
        $sha.Dispose()
    }
}

Push-Location (Join-Path $PSScriptRoot '..')
try {
    python -B designs/paneset-panels/Studio/build.py --check
    if ($LASTEXITCODE) { throw 'The design sources are out of date.' }
    $build = cargo build --release --workspace --locked --offline --features paneset-win-ui/panels-preview --message-format json-render-diagnostics --target-dir $TargetDirectory
    if ($LASTEXITCODE) { throw 'Preview build failed.' }
    $resources = @($build | ForEach-Object {
        $event = $_ | ConvertFrom-Json
        if ($event.reason -eq 'build-script-executed' -and $event.package_id -match 'paneset-win-ui') {
            Join-Path $event.out_dir 'app.res'
        }
    })
    if ($resources.Count -ne 1 -or !(Test-Path -LiteralPath $resources[0])) { throw 'Missing icon resource.' }
    $release = (Resolve-Path -LiteralPath (Join-Path $TargetDirectory 'release')).Path
    $out = Join-Path (Split-Path $release) ('panels-' + [guid]::NewGuid().ToString('N'))
    $app = Join-Path $out 'PaneSet-Windows'
    $bin = Join-Path $app 'bin'
    New-Item -ItemType Directory -Path $bin | Out-Null
    $files = @('paneset-app.exe', 'panesetd.exe', 'paneset-watchdog.exe')
    foreach ($file in ($files + @('paneset.exe'))) {
        Copy-Item -LiteralPath (Join-Path $release $file) -Destination $bin
    }
    $env:PANESET_BUNDLE_DIR = $bin
    $env:PANESET_BUNDLE_VERSION = Get-BundleDigest @($files | ForEach-Object { Join-Path $bin $_ })
    $single = Join-Path $out 'PaneSet-Preview.exe'
    rustc --edition 2024 --crate-name paneset_preview -O -D warnings -C "link-arg=$($resources[0])" tools/panels_launcher.rs -o $single
    if ($LASTEXITCODE) { throw 'Launcher build failed.' }
    $start = @('@echo off', 'setlocal', 'start "" "%~dp0bin\paneset-app.exe" --show')
    $start | Set-Content -LiteralPath "$app\Start-PaneSet.cmd" -Encoding ascii
    $assets = 'designs\paneset-system\project\assets'
    Copy-Item -LiteralPath "$assets\Icons\lucide-LICENSE.txt","$assets\Samples\vscode-icons-LICENSE.txt" -Destination $app
    Copy-Item -LiteralPath 'designs\paneset-panels\Logo\OFL.txt','designs\paneset-panels\Logo\OFL-Noto.txt' -Destination $app
    $zip = Join-Path $out 'PaneSet-Windows.zip'
    Compress-Archive -LiteralPath $app -DestinationPath $zip -CompressionLevel Optimal
    foreach ($file in @($zip, $single)) {
        $sum = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
        "$sum  $(Split-Path -Leaf $file)" | Set-Content -LiteralPath "$file.sha256" -Encoding ascii
    }
    if ($Check) {
        Expand-Archive -LiteralPath $zip -DestinationPath "$out\check"
        $copy = Join-Path $out 'check\PaneSet-Windows'
        foreach ($original in Get-ChildItem -LiteralPath $app -File -Recurse) {
            $other = Join-Path $copy ($original.FullName.Substring($app.Length + 1))
            if ((Get-FileHash -LiteralPath $original.FullName).Hash -ne (Get-FileHash -LiteralPath $other).Hash) {
                throw "Unpacked file mismatch: $other"
            }
        }
        Copy-Item -LiteralPath $single -Destination $copy
    }
    Write-Output $zip
} finally {
    $env:PANESET_BUNDLE_DIR = $originalDir
    $env:PANESET_BUNDLE_VERSION = $originalVersion
    Pop-Location
}
