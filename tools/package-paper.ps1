[CmdletBinding()]
param(
    [string]$TargetDirectory = 'target\paneset-paper-preview',
    [switch]$Check
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This preview requires a Windows build host.' }
Push-Location (Join-Path $PSScriptRoot '..')
try {
    python tools/design_system.py
    if ($LASTEXITCODE) { throw 'The component or token contract is out of date.' }
    cargo build --release --workspace --locked --offline --features paneset-win-ui/paper-preview --target-dir $TargetDirectory
    if ($LASTEXITCODE) { throw 'Preview build failed.' }
    cargo build --release --offline --locked -p paneset-win-ui --example paper_preview --features paper-preview --target-dir $TargetDirectory
    if ($LASTEXITCODE) { throw 'Demo build failed.' }
    $release = Join-Path $TargetDirectory 'release'
    $out = Join-Path $TargetDirectory ('package-' + [guid]::NewGuid().ToString('N'))
    $app = Join-Path $out 'PaneSet-Paper-Windows'
    $bin = Join-Path $app 'bin'
    New-Item -ItemType Directory -Path $bin | Out-Null
    foreach ($name in 'paneset-app.exe','panesetd.exe','paneset-watchdog.exe') {
        Copy-Item -LiteralPath (Join-Path $release $name) -Destination $bin
    }
    Copy-Item -LiteralPath "$release\examples\paper_preview.exe" -Destination "$app\PaneSet-Paper-Demo.exe"
    $launcher = @(
        '@echo off','setlocal',
        'set "PANESET_SINGLE_INSTANCE_MUTEX="',
        'set "PANESET_SETTINGS_PATH="',
        'set "PANESET_IPC_SOCKET="',
        'set "PANESET_STATE_DIR="',
        'set "PANESET_ENABLE_STAGE="',
        'if /i "%~1"=="--stage" set "PANESET_ENABLE_STAGE=1"',
        'start "" "%~dp0bin\paneset-app.exe"'
    )
    $launcher | Set-Content -LiteralPath "$app\Start-PaneSet.cmd" -Encoding ascii
    @('@echo off','call "%~dp0Start-PaneSet.cmd" --stage') |
        Set-Content -LiteralPath "$app\Start-PaneSet-Stage.cmd" -Encoding ascii
    $assets = 'designs\paneset-system\project\assets'
    Copy-Item -LiteralPath "$assets\Icons\lucide-LICENSE.txt","$assets\Samples\vscode-icons-LICENSE.txt" -Destination $app
    $hashes = [ordered]@{}
    foreach ($item in Get-ChildItem $app -File -Recurse) {
        $name = $item.FullName.Substring((Get-Item $app).FullName.Length + 1)
        $hashes[$name] = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
    }
    $hashes | ConvertTo-Json | Set-Content -LiteralPath "$app\SHA256.json" -Encoding ascii
    $zip = Join-Path $out 'PaneSet-Paper-Windows.zip'
    Compress-Archive -LiteralPath $app -DestinationPath $zip
    (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
    if ($Check) {
        Expand-Archive -LiteralPath $zip -DestinationPath "$out\check"
        $unpacked = Join-Path $out 'check\PaneSet-Paper-Windows'
        foreach ($name in $hashes.Keys) {
            $actual = (Get-FileHash -LiteralPath (Join-Path $unpacked $name) -Algorithm SHA256).Hash
            if ($actual -ne $hashes[$name]) { throw "Hash mismatch for $name" }
        }
    }
    Write-Output (Get-Item $zip).FullName
} finally {
    Pop-Location
}
