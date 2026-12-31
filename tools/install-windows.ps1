param(
    [ValidateSet('Install','Uninstall')][string]$Action = 'Install',
    [string]$Destination = (Join-Path $env:LOCALAPPDATA 'Programs\PaneSet-Rust')
)
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath($Destination)
$current = Join-Path $root 'current'
$names = @('paneset-app.exe','paneset.exe','panesetd.exe','paneset-watchdog.exe')
$manifest = 'paneset-sha256.json'
function Confirm-PaneSetPackage([string]$Directory) {
    if ((Get-Item -LiteralPath $Directory -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link' }
    $files = @(Get-ChildItem -LiteralPath $Directory -Force)
    if ($files.Count -ne 5) { throw 'Unexpected files in package' }
    foreach ($file in $files) {
        if ($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Unexpected directory or link' }
    }
    $hashes = Get-Content -LiteralPath (Join-Path $Directory $manifest) -Raw | ConvertFrom-Json
    foreach ($name in $names) {
        if ((Get-FileHash -LiteralPath (Join-Path $Directory $name) -Algorithm SHA256).Hash -ne $hashes.$name) { throw "Invalid file $name" }
    }
}
function Remove-PaneSetPackage([string]$Directory) {
    Confirm-PaneSetPackage $Directory
    foreach ($name in ($names + $manifest)) {
        Remove-Item -LiteralPath (Join-Path $Directory $name)
    }
    [IO.Directory]::Delete($Directory, $false)
}
$installed = Test-Path -LiteralPath $current
if ($installed) {
    Confirm-PaneSetPackage $current
    $running = Get-Process -Name ($names | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($_) }) -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and [IO.Path]::GetDirectoryName($_.Path) -eq $current }
    if ($running) { throw 'Exit the installed PaneSet instance before changing files' }
}
if ($Action -eq 'Uninstall') {
    if (!$installed) { return }
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $value = Get-ItemPropertyValue -LiteralPath $key -Name PaneSet -ErrorAction SilentlyContinue
    if ($value -eq ('"' + (Join-Path $current 'paneset-app.exe') + '"')) {
        Remove-ItemProperty -LiteralPath $key -Name PaneSet
    }
    Remove-PaneSetPackage $current
    return
}
$source = Join-Path $PSScriptRoot 'bin'
Confirm-PaneSetPackage $source
[IO.Directory]::CreateDirectory($root) | Out-Null
$id = [guid]::NewGuid().ToString('N')
$stage = Join-Path $root "new-$id"
$previous = Join-Path $root "old-$id"
Copy-Item -LiteralPath $source -Destination $stage -Recurse
Confirm-PaneSetPackage $stage
if ($installed) { [IO.Directory]::Move($current,$previous) }
try {
    [IO.Directory]::Move($stage,$current)
} catch {
    if ($installed) { [IO.Directory]::Move($previous,$current) }
    throw
}
if ($installed) { Remove-PaneSetPackage $previous }
Write-Output (Join-Path $current 'paneset-app.exe')
