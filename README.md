# Bandwerk

Bandwerk ist ein deutschsprachiger Etiketteneditor für Windows 11 ARM64 und den Brother PT‑P900W im lokalen Netzwerk. Die Anwendung rendert mit GPUI und Direct3D 11. Druckdaten gehen aus Rust direkt an TCP-Port 9100, unabhängig vom Windows-Drucksystem. Dokumente, Bilder und Einstellungen werden lokal verarbeitet.

## Installation und erste Schritte

1. Installieren Sie `Bandwerk-1.0.1-ARM64.msi` und öffnen Sie **Bandwerk** im Startmenü. Die MSI-Installation gilt für den Rechner. Für einen portablen Start steht `Bandwerk-1.0.1-ARM64.exe` bereit. Die vorliegenden Dateien sind unsigniert.
2. Verbinden Sie PC und PT‑P900W mit demselben lokalen Netzwerk. Bandwerk sucht beim Start automatisch. Ein einzelner Drucker wird direkt ausgewählt. Bei mehreren Geräten wählen Sie unter **Drucker** den Namen aus der Liste. Mit **Status abfragen** prüfen Sie Gerät, Band und Fehler.
3. Öffnen Sie **Vorlagen → Testetikett · 24 mm** und legen Sie ein laminiertes 24-mm-TZe-Band ein. Wählen Sie unter **Drucken** eine Kopie und **Vollschnitt je Kopie**. Die **Warteschlange** zeigt den Status des Auftrags. [Vollständiger Abnahmetest](docs/geraetetest.md)

## Editor

- **Einfügen** bietet Text, Bilder, Rechtecke, Ellipsen, Linien, Symbole, Code 128 und QR. Ziehen Sie Bilddateien direkt auf die Arbeitsfläche. PNG, JPEG, BMP und WebP werden eingebettet.
- Objekte lassen sich ziehen und am violetten Griff vergrößern. Doppelklick öffnet Maße und Eigenschaften. Texte unterstützen installierte Schriftfamilien, Schriftgrad, Fett und Ausrichtung. Im Textfeld erzeugt `\n` einen Zeilenumbruch.
- Das Eigenschaftenpanel richtet Objekte an der Druckfläche aus. Die Ebenenliste steuert Reihenfolge, Sichtbarkeit und Sperre. Raster und Hilfslinien sind optional. **Fangen** rastet beim Ziehen auf Millimeter und nahe Hilfslinien ein. Alt hebt das Einrasten beim Ziehen vorübergehend auf.
- **Einrichten** stellt TZe-Bandbreite, Hoch- oder Querformat, Ränder und manuelle oder automatische Länge ein. Die automatische Länge folgt dem letzten sichtbaren Objekt. Die Vorschau kennzeichnet die Druckfläche und warnt bei abgeschnittenen Objekten. Codes müssen samt Ruhezone innerhalb der Druckfläche liegen.
- `.bandwerk` speichert ein editierbares Etikett. `.bandvorlage` speichert einen wiederverwendbaren Entwurf. Der PNG-Export enthält das Schwarzweißraster in Editor-Ausrichtung mit 360 dpi. Die Zoomanzeige setzt den Zoom auf 100 % zurück.
- Tastatur: **Strg+N/O/S** für Neu, Öffnen und Speichern, **Strg+Umschalt+S** für Speichern unter, **Strg+P** für Drucken, **Strg+Z/Y** für Rückgängig und Wiederholen. **Pfeiltasten** verschieben das gewählte Objekt um 0,1 mm, mit **Umschalt** um 1 mm. **Entf** löscht das gewählte Objekt.

## Build unter Windows

Vorausgesetzt sind Rust 1.100, das Ziel `aarch64-pc-windows-msvc`, Visual Studio Build Tools mit MSVC für ARM64 sowie ein Windows SDK mit `fxc.exe`. Starten Sie eine Developer PowerShell mit der ARM64-Toolchain. Falls GPUI den Shader-Compiler nicht findet, setzen Sie `GPUI_FXC_PATH` auf dessen absoluten Pfad. [GPUI unter Windows](https://gpui.rs/docs/platforms/windows/)

```powershell
rustup target add aarch64-pc-windows-msvc
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --locked --release --target aarch64-pc-windows-msvc --bin bandwerk
cargo test --locked
```

Der Windows-Release-Build erzeugt `target/aarch64-pc-windows-msvc/release/bandwerk.exe`. Für das MSI installieren Sie WiX 3.14.1 mit ARM64-Unterstützung und stellen `candle.exe` und `light.exe` im Suchpfad bereit. Das Paket-Skript akzeptiert dafür auch `-WixBin`.

```powershell
.\packaging\build-arm64.ps1
```

Für Tests des plattformunabhängigen Dokument- und Druckkerns genügt `cargo test --locked` unter Linux. [Technische Dokumentation](docs/technik.md) · [Statischer Abgleich mit dem Brother-Treiber](docs/brother-treiberanalyse.md)

## Abnahmestand

Die mitgelieferte EXE wurde als optimiertes ARM64-Windows-Programm gebaut und das MSI-Paket enthält diese EXE. Die automatisierten Tests prüfen das Druckraster, die Protokollbytes und die Socket-Kommunikation. Die Ausführung auf einem Snapdragon-X-PC, die Installation unter Windows und der physische Testdruck stehen noch aus. Den Ablauf beschreibt der [Gerätetest](docs/geraetetest.md).

## Lizenz

Bandwerk steht unter der [GNU General Public License, Version 3](LICENSE) (GPL-3.0-only). Die Hinweise zu Schriften und anderen eingebundenen Komponenten liegen in [assets](assets/).
