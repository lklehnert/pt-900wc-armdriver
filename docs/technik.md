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

Für kursiven Text verwendet Bandwerk den Kursiv- oder Oblique-Schnitt der gewählten Schrift, sofern vorhanden. Andernfalls neigt cosmic-text die vorhandenen Glyphen. Bandwerk liefert Noto Sans in den Schnitten Regular, Bold, Italic und Bold Italic mit. [Mitgelieferte Noto-Sans-Schnitte](https://github.com/notofonts/noto-fonts/tree/ffebf8c1ee449e544955a7e813c54f9b73848eac/hinted/ttf/NotoSans)

Bandwerk unterstützt TZe in 3,5, 6, 9, 12, 18, 24 und 36 mm bei 360 × 360 dpi. Die Seitenlänge ist auf 27 bis 1000 mm begrenzt. Die Vorschau berechnet die bedruckbaren Flächen aus den nutzbaren Kopfstiften des gewählten Bandes. Sie zeigt die gleichen Pixel, die der Druckpfad übernimmt. Hochformat wird vor dem Packen um 90 Grad gedreht. Firmwareseitiger Mindestvorschub wird von der Rasterlänge abgezogen und über den Vorschubbefehl wieder hinzugefügt. Die tatsächliche Lage am Schnittpunkt wird bei der Geräteabnahme geprüft. [Brother Raster Command Reference, Abschnitte 2.3 und 4](https://download.brother.com/welcome/docp100407/cv_ptp900_eng_raster_102.pdf)

Die App überträgt pro Vorschubposition 70 unkomprimierte Datenbytes für 560 Kopfstifte. Erster Stift und Bitreihenfolge folgen der Brother-Tabelle. Mehrseitige Aufträge verwenden `0C` für Zwischenseiten und `1A` am Auftragsende. Für vollständige Einzelschnitte wird jede Kopie als eigener Auftrag bis zum Schnittpunkt vorgeschoben. Halbschnitt verwendet eine gemeinsame Seitenfolge und einen abschließenden Vorschub mit Schnitt. Bei Textil, Satin und unlaminiertem Band steht der Vorschub ohne Schnitt zur Verfügung. Schrumpfschlauch, FLe und der 720-dpi-Modus liegen außerhalb des unterstützten Druckbereichs. [Brother Rasterreferenz](https://download.brother.com/welcome/docp100407/cv_ptp900_eng_raster_102.pdf) · [ptouch, Raster- und Schnittlogik](https://github.com/nbuchwitz/ptouch/blob/67a5bd4/src/ptouch/printer.py)

## Netzwerkstatus und Auftragsbestätigung

Bandwerk entdeckt Drucker beim Start über Bonjour (RAW, LPR, IPP und IPPS) und über gezielte Brother-SNMP-GET-Abfragen. Die zweite Methode prüft nur lokale private oder Link-Local-IPv4-Netze an aktiven Schnittstellen. Pro Netz wird höchstens der eigene /24-Abschnitt geprüft. Antworten müssen den PT‑P900W-Statusrahmen tragen, bevor die Suche auf diesen Adressen den Druckport öffnet. Bei einer passenden Bonjour-Ankündigung kann Bandwerk einen erreichbaren Druckport auch bei abgeschaltetem SNMP anzeigen. Ein einzelner Fund wird automatisch ausgewählt. Bei mehreren Geräten erfolgt die Auswahl per Namen in der Druckerliste. Eine bekannte MAC-basierte Identität erlaubt die Wiedererkennung nach einer DHCP-Adressänderung. [Brother Netzwerkprotokolle](https://www.brother.com.hk/-/media/ap2/hongkong/microsite/pt035_ptp900w_leaflet_2021.pdf#page=8)

Für den Druck nutzt Bandwerk TCP 9100. Den Status fragt es bevorzugt mit SNMP über UDP 161 am Brother-OID `1.3.6.1.4.1.2435.3.3.9.1.6.1.0` ab. Alternativ versucht es `ESC i S` auf dem RAW-Socket und verarbeitet dort verfügbare Abschlussmeldungen. Modellcode `6Fh` für den PT‑P900W ist im offiziellen Windows-Treiber belegt. [Brother Entwickler-FAQ](https://support.brother.com/g/s/es/dev/en/command/faq/index.html?c=eu_ot&comple=on&lang=en&navi=offall&redirect=on) · [Statischer Treiberabgleich](brother-treiberanalyse.md)

Bandwerk prüft den ausgewählten Drucker bei der Auswahl, zum Druckdialog und im Leerlauf alle zwölf Sekunden. Die automatische Breite verwendet die Felder für Breite und Medientyp gemeinsam, da TZe-Band und Schrumpfschlauch zum Teil dieselben Breitencodes haben. Nur unterstützte Medien aus einer gültigen Statusantwort liefern eine Vorgabe fürs Layout. Ein noch unbearbeitetes Etikett übernimmt sie automatisch. Bei bestehenden Layouts ist der Wechsel eine rückgängig zu machende Bearbeitung. [Brother Raster Command Reference, Abschnitt 4.1.1](https://download.brother.com/welcome/docp100407/cv_ptp900_eng_raster_102.pdf#page=30)

Die Anwendung prüft vor dem Senden Modell, Bandbreite, Medium und Gerätezustand. Die Warteschlange sendet Aufträge und Abfragen seriell. Auf dem RAW-Kanal zählt nur eine vom Drucker gemeldete Abschlussnachricht als Bestätigung. Bei SNMP kann der Editor einzelne Druckzyklen über den Wechsel von Drucken zu Bereit beobachten. Wenn ein Kettenauftrag über SNMP keine Bestätigung pro Kopie liefert oder eine sehr kurze Druckphase zwischen zwei Abfragen liegt, zeigt die Warteschlange den Auftrag als übertragen an. Nach Fehlern oder Zeitüberschreitungen gibt es keinen automatischen Wiederholungsdruck.

Wenn der Drucker keine Statusantwort liefert, bietet der Druckdialog eine manuelle Bandbestätigung für passendes laminiertes TZe an. Der Auftrag nutzt auch dann die echte RAW-Verbindung. Eine erkannte falsche Bandbreite oder Modellkennung blockiert den Auftrag weiterhin. Diese Ausgabe wird in der Warteschlange als übertragen gemeldet und am Gerät geprüft.

## Auslieferungsmessung

Für den ausgelieferten Build wurden Rust und das MSVC-ARM64-SDK mit LLD auf einem x86‑64-Linux-Host verwendet. Die 16 Shaderobjekte wurden mit FXC für die HLSL-Quellen des gepinnten GPUI-Renderers erstellt. Ihr Verzeichnis wurde über `GPUI_SHADERS_DIR` in den Release-Build eingebunden. Für einen lokalen Cross-Build kann `cargo xwin build --release --locked --target aarch64-pc-windows-msvc` mit denselben Shaderobjekten verwendet werden. Unter Windows kompiliert GPUI die Shader direkt aus dem SDK. [GPUI-D3D11-Build-Skript](https://docs.rs/crate/gpui_renderer_d3d11/0.3.0/source/build.rs)

Zur Geräteabnahme gehört ein Start unter Windows 11 ARM64 inklusive Prüfung des tatsächlich laufenden Prozesses. [Abnahmeprotokoll](geraetetest.md)
