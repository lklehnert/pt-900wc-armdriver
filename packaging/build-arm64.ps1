param(
    [string]$WixBin = "",
    [string]$Output = "dist"
)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$PreviousFlags = $env:RUSTFLAGS
Push-Location $Root
try {
    $Metadata = cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE -ne 0) { throw 'Cargo konnte die Paketversion nicht lesen.' }
    $Version = ($Metadata | ConvertFrom-Json).packages |
        Where-Object name -eq 'bandwerk' | Select-Object -ExpandProperty version
    if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+$') {
        throw 'Das MSI benötigt eine Cargo-Version im Format Hauptversion.Nebenversion.Korrekturversion.'
    }

    rustup target add aarch64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "Das ARM64-Rust-Target konnte nicht installiert werden." }
    $env:RUSTFLAGS = ("$PreviousFlags -C target-feature=+crt-static").Trim()
    cargo build --locked --release --target aarch64-pc-windows-msvc --bin bandwerk
    if ($LASTEXITCODE -ne 0) { throw "Der ARM64-Build ist fehlgeschlagen." }

    $Release = Join-Path $Root 'target/aarch64-pc-windows-msvc/release/bandwerk.exe'
    $Destination = (New-Item -ItemType Directory -Force $Output).FullName
    $Exe = Join-Path $Destination "Bandwerk-$Version-ARM64.exe"
    $Msi = Join-Path $Destination "Bandwerk-$Version-ARM64.msi"
    Copy-Item $Release $Exe -Force

    $Bytes = [IO.File]::ReadAllBytes($Exe)
    $PeOffset = [BitConverter]::ToInt32($Bytes, 0x3c)
    if ([BitConverter]::ToUInt32($Bytes, $PeOffset) -ne 0x4550 -or
        [BitConverter]::ToUInt16($Bytes, $PeOffset + 4) -ne 0xaa64) {
        throw 'Die EXE ist kein Windows-ARM64-Programm.'
    }

    # Advertised Windows Installer shortcuts use a separate icon-only PE file.
    $IconRes = Join-Path $Root 'target/BandwerkIcon.res'
    $Icon = Join-Path $Root 'target/BandwerkIcon.exe'
    $Rc = if ($env:GPUI_FXC_PATH) { Join-Path (Split-Path $env:GPUI_FXC_PATH) 'rc.exe' } else { 'rc.exe' }
    & $Rc /nologo /I assets /fo $IconRes assets/bandwerk.rc
    if ($LASTEXITCODE -ne 0) { throw 'Das Installer-Symbol konnte nicht kompiliert werden.' }
    $RustBin = Join-Path (Split-Path (rustc --print target-libdir)) 'bin'
    $RustLld = Join-Path $RustBin 'rust-lld.exe'
    & $RustLld -flavor link /dll /noentry /machine:arm64 "/out:$Icon" $IconRes
    if ($LASTEXITCODE -ne 0) { throw 'Die Symbolressource für das Startmenü konnte nicht erstellt werden.' }

    $Candle = if ($WixBin) { Join-Path $WixBin 'candle.exe' } else { 'candle.exe' }
    $Light = if ($WixBin) { Join-Path $WixBin 'light.exe' } else { 'light.exe' }
    $Object = Join-Path $Root 'target/Bandwerk-ARM64.wixobj'
    & $Candle -nologo -arch arm64 "-dAppVersion=$Version" "-dAppExe=$Exe" "-dAppIcon=$Icon" "-dAssetDir=$Root/assets" -out $Object packaging/Bandwerk.wxs
    if ($LASTEXITCODE -ne 0) { throw 'WiX candle konnte die Installerdefinition nicht kompilieren.' }
    & $Light -nologo -out $Msi $Object
    if ($LASTEXITCODE -ne 0) { throw 'WiX light konnte das MSI nicht schreiben.' }
    Get-FileHash -Algorithm SHA256 $Exe, $Msi
} finally {
    $env:RUSTFLAGS = $PreviousFlags
    Pop-Location
}
