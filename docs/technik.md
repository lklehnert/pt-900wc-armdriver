# Technische Dokumentation

## Aufbau

| Modul | Aufgabe |
|---|---|
| `src/ui` | Native GPUI-Oberfläche, Dateidialoge, Arbeitsfläche, Objekte, Ebenen, Verlauf, Druck- und Profildialoge |
| `src/document.rs` | Versioniertes Dokumentmodell in Millimetern, Orientierung, Bandgeometrie, Validierung und Vorlagen |
| `src/raster.rs` | Schriftformung mit cosmic-text, Grafiken, Code 128, QR, 360-dpi-Schwarzweißraster und PNG |
| `src/protocol.rs` | Brother-Statusrahmen, Mediumprüfung, Druckkopfzuordnung, Raster- und Schnittbefehle |
| `src/network.rs`, `src/snmp_status.rs` | Tokio-Worker, Bonjour-Suche, RAW-TCP, SNMP-GET, Druckwarteschlange und Zeitlimits |
| `src/storage.rs` | Begrenztes JSON-Lesen und atomisches Schreiben von Dokumenten und Einstellungen |

Die Einstellungen stehen in `%LOCALAPPDATA%\Bandwerk\settings.json`. Die Datei enthält Theme, Zoom, Raster, Einrasten, die letzten Druckoptionen und lokale Druckerprofile. Ein Profil speichert Adresse und SNMP-Community im Windows-Benutzerprofil. SNMP v1/v2c überträgt seine Community im Klartext und ist für das lokale Druckernetz vorgesehen. Standardmäßig wird `public` probiert. Ein leeres Community-Feld schaltet SNMP für dieses Profil ab.

## Rasterpfad

Bandwerk unterstützt TZe in 3,5, 6, 9, 12, 18, 24 und 36 mm bei 360 × 360 dpi. Die Seitenlänge ist auf 27 bis 1000 mm begrenzt. Die Vorschau berechnet die bedruckbaren Flächen aus den nutzbaren Kopfstiften des gewählten Bandes. Sie zeigt die gleichen Pixel, die der Druckpfad übernimmt. Hochformat wird vor dem Packen um 90 Grad gedreht. Firmwareseitiger Mindestvorschub wird von der Rasterlänge abgezogen und über den Vorschubbefehl wieder hinzugefügt. Die tatsächliche Lage am Schnittpunkt wird bei der Geräteabnahme geprüft. [Brother Raster Command Reference, Abschnitte 2.3 und 4](https://download.brother.com/welcome/docp100407/cv_ptp900_eng_raster_102.pdf)

Die App überträgt pro Vorschubposition 70 unkomprimierte Datenbytes für 560 Kopfstifte. Erster Stift und Bitreihenfolge folgen der Brother-Tabelle. Mehrseitige Aufträge verwenden `0C` für Zwischenseiten und `1A` am Auftragsende. Für vollständige Einzelschnitte wird jede Kopie als eigener Auftrag bis zum Schnittpunkt vorgeschoben. Halbschnitt verwendet eine gemeinsame Seitenfolge und einen abschließenden Vorschub mit Schnitt. Bei Textil, Satin und unlaminiertem Band steht der Vorschub ohne Schnitt zur Verfügung. Schrumpfschlauch, FLe und der 720-dpi-Modus liegen außerhalb des unterstützten Druckbereichs. [Brother Rasterreferenz](https://download.brother.com/welcome/docp100407/cv_ptp900_eng_raster_102.pdf) · [ptouch, Raster- und Schnittlogik](https://github.com/nbuchwitz/ptouch/blob/67a5bd4/src/ptouch/printer.py)

## Netzwerkstatus und Auftragsbestätigung

Die automatische Suche verwendet DNS-SD für RAW, LPR und IPP. Ein angekündigter PT‑P900W wird über eine Brother-Statusantwort identifiziert. Ein Gerät ohne mDNS-Ankündigung lässt sich über seine IP konfigurieren. [Brother Netzwerkprotokolle](https://www.brother.com.hk/-/media/ap2/hongkong/microsite/pt035_ptp900w_leaflet_2021.pdf#page=8)

Für den Druck nutzt Bandwerk TCP 9100. Den Status fragt es bevorzugt mit SNMP über UDP 161 am Brother-OID `1.3.6.1.4.1.2435.3.3.9.1.6.1.0` ab. Alternativ versucht es `ESC i S` auf dem RAW-Socket und verarbeitet dort verfügbare Abschlussmeldungen. Der Statusparser akzeptiert für PT‑P900W die Modellbytes `69h` und `6Fh`. Die beiden Werte stammen aus Brother-Dokumenten mit unterschiedlichen Angaben zum selben Modell. [Brother Entwickler-FAQ](https://support.brother.com/g/s/es/dev/en/command/faq/index.html?c=eu_ot&comple=on&lang=en&navi=offall&redirect=on) · [Brother Template-Referenz, Statusfeld](https://download.brother.com/welcome/docp100252/cv_ptp900_chn_ptemp_104.pdf#page=61) · [ptouch-go, Netzwerkstatus](https://github.com/crmin/ptouch-go/blob/56074f4/README.md)

Die Anwendung prüft vor dem Senden Modell, Bandbreite, Medium und Gerätezustand. Die Warteschlange sendet Aufträge und Abfragen seriell. Auf dem RAW-Kanal zählt nur eine vom Drucker gemeldete Abschlussnachricht als Bestätigung. Bei SNMP kann der Editor einzelne Druckzyklen über den Wechsel von Drucken zu Bereit beobachten. Wenn ein Kettenauftrag über SNMP keine Bestätigung pro Kopie liefert oder eine sehr kurze Druckphase zwischen zwei Abfragen liegt, zeigt die Warteschlange den Auftrag als übertragen an. Nach Fehlern oder Zeitüberschreitungen gibt es keinen automatischen Wiederholungsdruck.

Wenn der Drucker keine Statusantwort liefert, bietet der Druckdialog eine manuelle Bandbestätigung für passendes laminiertes TZe an. Der Auftrag nutzt auch dann die echte RAW-Verbindung. Eine erkannte falsche Bandbreite oder Modellkennung blockiert den Auftrag weiterhin. Diese Ausgabe wird in der Warteschlange als übertragen gemeldet und am Gerät geprüft.

## Auslieferungsmessung

Für den ausgelieferten Build wurden Rust und das MSVC-ARM64-SDK mit LLD auf einem x86‑64-Linux-Host verwendet. Die 16 Shaderobjekte wurden mit FXC für die HLSL-Quellen des gepinnten GPUI-Renderers erstellt. Ihr Verzeichnis wurde über `GPUI_SHADERS_DIR` in den Release-Build eingebunden. Für einen lokalen Cross-Build kann `cargo xwin build --release --locked --target aarch64-pc-windows-msvc` mit denselben Shaderobjekten verwendet werden. Unter Windows kompiliert GPUI die Shader direkt aus dem SDK. [GPUI-D3D11-Build-Skript](https://docs.rs/crate/gpui_renderer_d3d11/0.3.0/source/build.rs)

Zur Geräteabnahme gehört ein Start unter Windows 11 ARM64 inklusive Prüfung des tatsächlich laufenden Prozesses. [Abnahmeprotokoll](geraetetest.md)
