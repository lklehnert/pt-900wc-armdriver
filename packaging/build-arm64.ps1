param(
    [string]$WixBin = "",
    [string]$Output = "dist"
)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$PreviousFlags = $env:RUSTFLAGS
Push-Location $Root
try {
    rustup target add aarch64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "Das ARM64-Rust-Target konnte nicht installiert werden." }
    $env:RUSTFLAGS = ("$PreviousFlags -C target-feature=+crt-static").Trim()
    cargo build --locked --release --target aarch64-pc-windows-msvc --bin bandwerk
    if ($LASTEXITCODE -ne 0) { throw "Der ARM64-Build ist fehlgeschlagen." }

    $Release = Join-Path $Root 'target/aarch64-pc-windows-msvc/release/bandwerk.exe'
    $Destination = (New-Item -ItemType Directory -Force $Output).FullName
    $Exe = Join-Path $Destination 'Bandwerk-1.0.1-ARM64.exe'
    $Msi = Join-Path $Destination 'Bandwerk-1.0.1-ARM64.msi'
    Copy-Item $Release $Exe -Force

    $Bytes = [IO.File]::ReadAllBytes($Exe)
    $PeOffset = [BitConverter]::ToInt32($Bytes, 0x3c)
    if ([BitConverter]::ToUInt32($Bytes, $PeOffset) -ne 0x4550 -or
        [BitConverter]::ToUInt16($Bytes, $PeOffset + 4) -ne 0xaa64) {
        throw 'Die EXE ist kein Windows-ARM64-Programm.'
    }
    $Candle = if ($WixBin) { Join-Path $WixBin 'candle.exe' } else { 'candle.exe' }
    $Light = if ($WixBin) { Join-Path $WixBin 'light.exe' } else { 'light.exe' }
    $Object = Join-Path $Root 'target/Bandwerk-ARM64.wixobj'
    & $Candle -nologo -arch arm64 "-dAppExe=$Exe" "-dAssetDir=$Root/assets" -out $Object packaging/Bandwerk.wxs
    if ($LASTEXITCODE -ne 0) { throw 'WiX candle konnte die Installerdefinition nicht kompilieren.' }
    & $Light -nologo -out $Msi $Object
    if ($LASTEXITCODE -ne 0) { throw 'WiX light konnte das MSI nicht schreiben.' }
    Get-FileHash -Algorithm SHA256 $Exe, $Msi
} finally {
    $env:RUSTFLAGS = $PreviousFlags
    Pop-Location
}
