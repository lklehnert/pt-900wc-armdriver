# Bandwerk

Bandwerk ist ein deutschsprachiger Etiketteneditor für Windows 11 ARM64 und den Brother PT‑P900W im lokalen Netzwerk. Die Anwendung rendert mit GPUI und Direct3D 11. Druckdaten gehen aus Rust direkt an TCP-Port 9100, unabhängig vom Windows-Drucksystem. Dokumente, Bilder und Einstellungen werden lokal verarbeitet.

## Screenshots

Die GPUI-Ansichten wurden unter Linux mit der Inventarvorlage aufgenommen. Der Druckdialog zeigt ein Beispielprofil mit abweichender Bandbreite.

![Etiketteneditor mit Symbolleiste, Inventarvorlage und Ebenenliste](docs/screenshots/editor.png)

<details>
<summary>Texteigenschaften im Dunkelmodus und Druckdialog</summary>

![Textdialog im Dunkelmodus mit Symbolen für Fett, Kursiv und Ausrichtung](docs/screenshots/objekteigenschaften.png)

![Druckdialog mit Dokumentbreite, eingelegtem Band, Kopienanzahl und Schnittoptionen](docs/screenshots/druckdialog.png)

</details>

## Installation und erste Schritte

Der aktuelle Installer steht unter **Assets** des [neuesten GitHub-Releases](https://github.com/lklehnert/pt-900wc-armdriver/releases/latest). Entwicklungsbuilds stehen im jeweiligen [Windows-ARM64-Lauf](https://github.com/lklehnert/pt-900wc-armdriver/actions/workflows/windows-arm64.yml) unter **Artifacts**.

1. Installieren Sie `Bandwerk-<Version>-ARM64.msi` und öffnen Sie **Bandwerk** im Startmenü. Die MSI-Installation gilt für den Rechner. Das Build-Skript erzeugt auch eine portable EXE. Die Dateien sind unsigniert.
2. Verbinden Sie PC und PT‑P900W mit demselben lokalen Netzwerk. Bandwerk wählt einen einzelnen Fund automatisch aus. Bei mehreren Geräten öffnet ein Klick auf den Druckerstatus unten links die Geräteliste. Dort lässt sich der Status auch gezielt abfragen.
3. Öffnen Sie **Datei → Vorlagen → Testetikett · 24 mm** und legen Sie ein laminiertes 24-mm-TZe-Band ein. Wählen Sie unter **Drucken** eine Kopie und **Vollschnitt je Kopie**. Die **Warteschlange** zeigt den Status des Auftrags. [Vollständiger Abnahmetest](docs/geraetetest.md)

Bandwerk liest die eingelegte TZe-Bandbreite automatisch aus. Ein neues, noch unbearbeitetes Etikett übernimmt die erkannte Breite. Bei abweichenden bestehenden Layouts bietet der Editor **Auf … mm umstellen** an. Die Umstellung behält Positionen und Größen der Objekte bei und ist rückgängig zu machen. Prüfen Sie danach die Druckfläche. Bei fehlendem Bandstatus wählen Sie die Breite unter **Einrichten**.

## Editor

- Ziehen Sie die Symbole für Text, Code 128 oder QR aus **Einfügen** auf das Etikett. Ein Klick fügt das Objekt mittig ein. Beim Zeigen erscheint der Werkzeugname. Weitere Werkzeuge stehen unter **Formen & Symbole**. Bilddateien lassen sich aus dem Explorer auf die Arbeitsfläche ziehen. PNG, JPEG, BMP und WebP werden eingebettet.
- Objekte lassen sich ziehen und am Griff der Auswahl skalieren. Doppelklick öffnet Eigenschaften und Maße. Bei Textobjekten öffnet der Pfeil neben der Schriftfamilie die Schriftauswahl. Die Symbole daneben steuern Fettdruck, Kursivschrift und Ausrichtung. **Enter** fügt im Textfeld einen Zeilenumbruch ein. **Strg+Enter** übernimmt die Änderung.
- Ziehen Sie eine Ebene in der Liste auf eine andere Ebene, um ihre Position zu ändern. Ein Rechtsklick, das Tippen mit zwei Fingern bei aktivierter Windows-Einstellung oder **…** öffnet die Objektaktionen. Unter **Ansicht** finden Sie Raster und Hilfslinien. **Fangen** rastet auf Millimeter und nahe Hilfslinien ein. Alt hebt das Einrasten beim Ziehen vorübergehend auf.
- Über das Reglersymbol neben **Etikett** stellen Sie TZe-Bandbreite, Hoch- oder Querformat, Ränder und manuelle oder automatische Länge ein. Die automatische Länge folgt dem letzten sichtbaren Objekt. Die Vorschau kennzeichnet die Druckfläche und warnt bei abgeschnittenen Objekten. Codes müssen samt Ruhezone innerhalb der Druckfläche liegen.
- Auf einem Windows-Präzisionstouchpad schwenken Sie die Arbeitsfläche mit zwei Fingern in beide Richtungen. Zusammenziehen oder Spreizen zoomt am Zeiger. Weitere Zoomwege sind **Strg+Scrollen** und das Menü **Ansicht**. Ein Tipp auf die Zoomanzeige stellt 100 % ein.
- `.bandwerk` speichert ein editierbares Etikett. `.bandvorlage` speichert einen wiederverwendbaren Entwurf. Der PNG-Export enthält das Schwarzweißraster in Editor-Ausrichtung mit 360 dpi.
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

Ein erfolgreicher CI-Lauf auf `main` veröffentlicht das geprüfte MSI einmal pro Paketversion als GitHub-Release. Für eine neue Veröffentlichung aktualisieren Sie die Paketversion in `Cargo.toml` und `Cargo.lock` vor dem Push.

Für Tests des plattformunabhängigen Dokument- und Druckkerns genügt `cargo test --locked` unter Linux. [Technische Dokumentation](docs/technik.md) · [Statischer Abgleich mit dem Brother-Treiber](docs/brother-treiberanalyse.md)

## Abnahmestand

Die mitgelieferte EXE wurde als optimiertes ARM64-Windows-Programm gebaut und das MSI-Paket enthält diese EXE. Die automatisierten Tests prüfen das Druckraster, die Protokollbytes und die Socket-Kommunikation. Bei einem [Gerätetest unter Linux ARM64](docs/geraetetest.md#netzwerktest-unter-linux-arm64) hat Bandwerk einen Druckauftrag auf 36-mm-Band über RAW übertragen und den Druckzyklus per SNMP beobachtet. Die Installation und Ausführung auf einem Snapdragon-X-PC unter Windows sowie die vollständige Geräteabnahme stehen noch aus.

## Lizenz

Bandwerk steht unter der [GNU General Public License, Version 3](LICENSE) (GPL-3.0-only). Die Hinweise zu Schriften und anderen eingebundenen Komponenten liegen in [assets](assets/).
