param([switch]$Check)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    cargo build --release --workspace --locked --offline
    if ($LASTEXITCODE) { throw 'Release build failed' }
    $out = Join-Path $root ("target\package-" + [guid]::NewGuid().ToString('N'))
    $bin = Join-Path $out 'bin'
    New-Item -ItemType Directory -Path $bin | Out-Null
    $hashes = [ordered]@{}
    foreach ($name in 'paneset-app.exe','paneset.exe','panesetd.exe','paneset-watchdog.exe') {
        Copy-Item -LiteralPath "target\release\$name" -Destination $bin
        $hashes[$name] = (Get-FileHash -LiteralPath "$bin\$name").Hash
    }
    $hashes | ConvertTo-Json | Set-Content -LiteralPath "$bin\paneset-sha256.json" -Encoding ascii
    Copy-Item -LiteralPath "$PSScriptRoot\install-windows.ps1" -Destination $out
    $zip = Join-Path $out 'PaneSet-Windows-x64.zip'
    Compress-Archive -LiteralPath $bin,"$out\install-windows.ps1" -DestinationPath $zip
    (Get-FileHash -LiteralPath $zip).Hash | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
    Write-Output $zip
    if ($Check) {
        Expand-Archive -LiteralPath $zip -DestinationPath "$out\check"
        $installer = "$out\check\install-windows.ps1"
        $dest = "$out\isolated"
        & $installer -Destination $dest
        & $installer -Destination $dest
        & "$dest\current\paneset.exe" --version
        if ($LASTEXITCODE) { throw 'CLI smoke failed' }
        Set-Content "$out\check\bin\paneset.exe" 'invalid'
        $refused = $false
        try { & $installer -Destination $dest } catch { $refused = $_.Exception.Message -eq 'Invalid file paneset.exe' }
        if (!$refused -or (Get-FileHash -LiteralPath "$dest\current\paneset.exe").Hash -ne $hashes['paneset.exe']) { throw 'Corrupt update accepted' }
        & $installer -Action Uninstall -Destination $dest
        if (Test-Path -LiteralPath "$dest\current") { throw 'Uninstall failed' }
        Write-Output 'Install, update, integrity and uninstall passed'
    }
} finally { Pop-Location }
