# Bandwerk

Bandwerk ist ein deutschsprachiger Etiketteneditor für den Brother PT‑P900W im lokalen Netzwerk. Die Anwendung nutzt GPUI mit Direct3D 11 unter Windows 11 ARM64 und mit wgpu unter Linux mit Wayland. Druckdaten gehen aus Rust direkt an TCP-Port 9100. Dokumente, Bilder und Einstellungen werden lokal verarbeitet.

## Screenshots

Die GPUI-Ansichten wurden unter Linux mit der Inventarvorlage aufgenommen. Der Druckdialog zeigt ein Beispielprofil mit abweichender Bandbreite.

![Etiketteneditor mit Symbolleiste, Inventarvorlage und Ebenenliste](docs/screenshots/editor.png)

<details>
<summary>Texteigenschaften im Dunkelmodus und Druckdialog</summary>

![Textdialog im Dunkelmodus mit Symbolen für Fett, Kursiv und Ausrichtung](docs/screenshots/objekteigenschaften.png)

![Druckdialog mit Dokumentbreite, eingelegtem Band, Kopienanzahl und Schnittoptionen](docs/screenshots/druckdialog.png)

</details>

## Start unter Linux mit Wayland

Laden Sie auf einem Linux-ARM64-Rechner das Paket `Bandwerk-<Version>-Linux-ARM64.tar.gz` aus dem [neuesten GitHub-Release](https://github.com/lklehnert/pt-900wc-armdriver/releases/latest) herunter. Entpacken Sie es und starten Sie im entpackten Ordner `./bandwerk`. Sie benötigen eine Wayland-Sitzung, FreeType, xkbcommon und einen geeigneten Grafiktreiber.

Nach einem eigenen Build starten Sie den Editor im Projektordner mit `./target/release/bandwerk`. Mit einem Dateipfad öffnet sich das Etikett direkt im Editor. Der Druck startet erst über **Drucken**.

```bash
./target/release/bandwerk docs/test-36mm.bandwerk
```

Für einen eigenen Build benötigen Sie Rust 1.100 oder neuer, einen C/C++-Compiler, pkg-config und die Entwicklungsdateien für Fontconfig, FreeType, xkbcommon und Wayland. Bauen Sie die Anwendung mit `cargo build --locked --release --bin bandwerk`. Bandwerk speichert Einstellungen unter `$XDG_CONFIG_HOME/bandwerk/settings.json` oder standardmäßig unter `~/.config/bandwerk/settings.json`.

## Installation und erste Schritte unter Windows

Der aktuelle Installer und die portable EXE stehen unter **Assets** des [neuesten GitHub-Releases](https://github.com/lklehnert/pt-900wc-armdriver/releases/latest). Entwicklungsbuilds stehen im jeweiligen [ARM64-Lauf](https://github.com/lklehnert/pt-900wc-armdriver/actions/workflows/windows-arm64.yml) unter **Artifacts**.

1. Installieren Sie `Bandwerk-<Version>-ARM64.msi` und öffnen Sie **Bandwerk** im Startmenü. Die MSI-Installation gilt für den Rechner. Die portable `Bandwerk-<Version>-ARM64.exe` können Sie direkt starten. Beide Dateien sind unsigniert.
2. Verbinden Sie PC und PT‑P900W mit demselben lokalen Netzwerk. Ist kein Drucker ausgewählt, sucht Bandwerk beim Öffnen von **Drucken** erneut. Einen eindeutigen Treffer übernimmt es automatisch. Bei mehreren Treffern wählen Sie den Drucker direkt im Dialog aus. Mit **Erneut suchen** können Sie die Suche wiederholen. Erst Ihre Bestätigung startet den Druckauftrag.
3. Öffnen Sie **Datei → Vorlagen → Testetikett · 24 mm** und legen Sie ein laminiertes 24-mm-TZe-Band ein. Wählen Sie unter **Drucken** eine Kopie und **Vollschnitt je Kopie**. Die **Warteschlange** zeigt den Status des Auftrags. [Vollständiger Abnahmetest](docs/geraetetest.md)

Bandwerk liest die eingelegte TZe-Bandbreite automatisch aus. Ein neues, noch unbearbeitetes Etikett übernimmt die erkannte Breite. Bei abweichenden bestehenden Layouts bietet der Editor **Auf … mm umstellen** an. Die Umstellung behält Positionen und Größen der Objekte bei und ist rückgängig zu machen. Prüfen Sie danach die Druckfläche. Bei fehlendem Bandstatus wählen Sie die Breite unter **Einrichten**.

## Editor

- Ziehen Sie die Symbole für Text, Code 128 oder QR aus **Einfügen** auf das Etikett. Ein Klick fügt das Objekt mittig ein. Beim Zeigen erscheint der Werkzeugname. Weitere Werkzeuge stehen unter **Formen & Symbole**. Bilddateien lassen sich aus dem Explorer auf die Arbeitsfläche ziehen. PNG, JPEG, BMP und WebP werden eingebettet.
- Ziehen Sie den **blauen Griff am Etikettenrand**, um die Länge einzustellen. Im Querformat liegt er rechts, im Hochformat unten. Die Bandbreite bleibt gleich. Ziehen stellt auf manuelle Länge um. **Strg+Z** macht den Schritt rückgängig.
- Ziehen Sie am **runden Griff**, um ein ausgewähltes Objekt um seinen Mittelpunkt zu drehen. Mit **Umschalt** rastet es alle 15° ein. **R** dreht um 90° nach rechts, **Umschalt+R** nach links. Einen genauen Winkel können Sie nach einem Doppelklick in **Winkel (°)** eingeben.
- Ziehen Sie an einer der **vier Ecken** des Textrahmens, um die Schrift proportional zu skalieren. Die gegenüberliegende Ecke bleibt fest. Der Rahmen folgt dem Inhalt und die Werkzeugleiste zeigt die Schriftgröße in Punkt. Ein Doppelklick öffnet die Eigenschaften. Dort können Sie Schriftfamilie, Größe, Fettdruck, Kursivschrift und Ausrichtung ändern. **Enter** fügt im Textfeld einen Zeilenumbruch ein. **Strg+Enter** übernimmt die Änderung.
- Klicken Sie auf die Kontur eines Rechtecks, um es auszuwählen. Ziehen Sie an einer der **vier Ecken**, um die Größe zu ändern. Die gegenüberliegende Ecke bleibt auch bei gedrehten Rechtecken an ihrem Platz. Ziehen an der Kontur verschiebt das ganze Rechteck. Ein Klick in die freie Mitte wählt das darunterliegende Objekt aus. Rechts in **Ebenen** zeigt das Symbol jeder Zeile den Objekttyp.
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

Der Windows-Release-Build erzeugt `target/aarch64-pc-windows-msvc/release/bandwerk.exe`. Für das MSI installieren Sie WiX 3.14.1 mit ARM64-Unterstützung und stellen `candle.exe`, `light.exe` und den Windows-SDK-Ressourcencompiler `rc.exe` im Suchpfad bereit. Das Paket-Skript akzeptiert für WiX auch `-WixBin`. Wenn `GPUI_FXC_PATH` gesetzt ist, sucht es `rc.exe` neben `fxc.exe`.

```powershell
.\packaging\build-arm64.ps1
```

## Automatische Releases

Nach einem Push auf `main` baut und testet GitHub Actions Bandwerk unter Windows und Linux auf ARM64. Erst wenn beide Pakete geprüft sind, veröffentlicht die CI ein gemeinsames GitHub-Release mit MSI, portabler EXE und Linux-Archiv. Pull Requests erzeugen nur Build-Artefakte.

Die CI erhöht die letzte Patchversion automatisch, zum Beispiel von `v1.0.1` auf `v1.0.2`. Eine höhere Version in `Cargo.toml` hat Vorrang. Die Versionsnummer wird nur in den Build-Verzeichnissen in `Cargo.toml` und `Cargo.lock` eingesetzt. Der Tag zeigt auf den getesteten Commit. Ein erneuter Lauf für denselben Tag überschreibt keine veröffentlichten Dateien.

Für Tests des plattformunabhängigen Dokument- und Druckkerns genügt `cargo test --locked` unter Linux. [Technische Dokumentation](docs/technik.md) · [Statischer Abgleich mit dem Brother-Treiber](docs/brother-treiberanalyse.md)

## Abnahmestand

Die mitgelieferte EXE wurde als optimiertes ARM64-Windows-Programm gebaut und das MSI-Paket enthält diese EXE. Die automatisierten Tests prüfen das Druckraster, die Protokollbytes und die Socket-Kommunikation. Bei einem [Gerätetest unter Linux ARM64](docs/geraetetest.md#netzwerktest-unter-linux-arm64) hat Bandwerk einen Druckauftrag auf 36-mm-Band über RAW übertragen und den Druckzyklus per SNMP beobachtet. Die Installation und Ausführung auf einem Snapdragon-X-PC unter Windows sowie die vollständige Geräteabnahme stehen noch aus.

## Lizenz

Bandwerk steht unter der [GNU General Public License, Version 3](LICENSE) (GPL-3.0-only). Die Hinweise zu Schriften und anderen eingebundenen Komponenten liegen in [assets](assets/).
