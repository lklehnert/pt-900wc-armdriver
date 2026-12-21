# Abnahme auf Windows 11 ARM64 und PT‑P900W

Für die Abnahme sind ein Windows-11-PC mit Snapdragon X, der PT‑P900W im selben Netzwerk und laminiertes TZe-Band in 24 mm erforderlich. Ein zweites Band in 12 mm dient der Medienprüfung. Notieren Sie Windows-Build, Drucker-Firmware, Bandtyp, Drucker-IP und SHA-256 der installierten EXE.

## Rechner und Netzwerk

1. Installieren Sie das ARM64-MSI. Starten Sie **Bandwerk** über das Startmenü. Im Task-Manager unter **Details → Spalten auswählen → Architektur** muss der Prozess als **ARM64** erscheinen.
2. Prüfen Sie Fenstergröße, helles und dunkles Design, DPI-Skalierung und Tastatureingabe mit Umlauten. Ziehen Sie das Textwerkzeug und ein PNG auf das Etikett, bewegen und skalieren Sie beides und sortieren Sie die Ebenen per Ziehen um. Speichern und öffnen Sie die Datei erneut. Vorschau und PNG-Export müssen denselben Inhalt zeigen.
3. Starten Sie Bandwerk bei eingeschaltetem PT‑P900W mit einem frischen Benutzerprofil. Ein einzelnes Gerät muss automatisch gefunden und ausgewählt werden. Bei mehreren Geräten muss die Auswahl über die Geräteliste möglich sein. Wiederholen Sie die Suche mit abgeschaltetem Bonjour und aktiviertem SNMP. Prüfen Sie im Druckerdialog, ob **Status abfragen** die eingelegte Bandbreite anzeigt. Testen Sie bei gespeicherter MAC-basierter Identität auch den Neustart nach einer DHCP-Adressänderung.
4. Vergrößern Sie ein Etikett über die sichtbare Arbeitsfläche hinaus und prüfen Sie am eingebauten Präzisionstouchpad diagonales Schwenken und Zoomen mit zwei Fingern. Beim Zoomen soll der Punkt unter dem Zeiger bis zu den Scrollgrenzen sichtbar an derselben Stelle bleiben. Tippen Sie mit zwei Fingern auf ein Objekt, um das Kontextmenü zu öffnen, sofern Windows diese Geste als Rechtsklick konfiguriert. Ziehen Sie ein Objekt mit gedrücktem Touchpad und skalieren Sie es am Eckgriff. Prüfen Sie bei aktivierter entsprechender Windows-Einstellung auch Doppeltippen und Ziehen. Ein Doppeltipp ohne Ziehen öffnet die Eigenschaften.

## Physischer Testdruck

1. Wählen Sie **Datei → Vorlagen → Testetikett · 24 mm**. Stellen Sie **1 Kopie** und **Vollschnitt je Kopie** ein. Prüfen Sie, dass der Schriftzug **PT-P900W →** lesbar ist und der Pfeil in dieselbe Richtung zeigt wie in der Vorschau. Scannen Sie Code 128 (**PT900**) und QR (**PT‑P900W**, ASCII-Bindestrich auf dem tatsächlichen Code). Messen Sie die Etikettenlänge und prüfen Sie die Ränder. Durch die Mechanik kann ein separater Vorlaufstreifen anfallen.
2. Drucken Sie je zwei Kopien mit **Vollschnitt je Kopie**, **Halbschnitt · Vollschnitt am Ende** und **Vorschub ohne Schnitt**. Notieren Sie Kopienzahl, Trennung, Vorlauf und Rückmeldung in der Warteschlange.
3. Legen Sie 12-mm-Band ein. Die Statusleiste und der Druckdialog müssen nach der nächsten Abfrage 12 mm melden. Das bestehende Layout muss 24 mm behalten. Versuchen Sie vor der Umstellung, die 24-mm-Datei zu drucken. Die Auftragsmeldung muss die abweichende Breite nennen, und am Gerät darf kein Etikett ausgegeben werden. Prüfen Sie anschließend die explizite Umstellung, Rückgängig und schließlich die automatische Vorgabe von 12 mm bei **Datei → Neu**.
4. Öffnen Sie den Deckel. Fragen Sie den Status ab und dokumentieren Sie die Anzeige. Schließen Sie den Deckel, legen Sie das passende Band wieder ein und drucken Sie eine neue Kopie.
5. Unterbrechen Sie die Netzwerkverbindung während eines Testauftrags. Prüfen Sie, dass ein Verbindungsfehler oder ein unklarer Ausgang angezeigt wird. Prüfen Sie die tatsächliche Ausgabe vor einem weiteren Auftrag.
6. Deinstallieren Sie Bandwerk über **Installierte Apps**. Prüfen Sie, dass Programmdateien und Startmenüeintrag entfernt werden. Gespeicherte Dokumente und Benutzerprofile bleiben erhalten.

Die Geräteabnahme ist abgeschlossen, wenn Installation, nativer Start, Maßhaltigkeit, Scanbarkeit, Schnittoptionen und Fehlerverhalten am Gerät protokolliert sind.

## Netzwerktest unter Linux ARM64

Am 21.12.2026 fand der Bandwerk-Druckkern im WLAN mit leeren Einstellungen nach rund drei Sekunden genau einen PT‑P900W mit Modellcode `0x6F`. Bandwerk wählte ihn automatisch aus und übernahm seine MAC-basierte Kennung ins Profil. Der Status meldete laminiertes 36-mm-Band, Schwarz auf Weiß. Die Vorprüfung mit diesem Status wies 24 mm als falsche Breite zurück.

- Bandwerk übertrug [Test 01](test-36mm.bandwerk) mit 36 mm Soll-Länge und Vollschnitt als eine Kopie über TCP 9100. Nach rund 4,7 Sekunden war die per SNMP beobachtete Folge **Bereit → Drucken → Bereit** abgeschlossen. Der Drucker meldete keinen Fehler.
- SNMP v1 und v2c lieferten Statusrahmen. Die direkte RAW-Abfrage `ESC i S` blieb vor und nach dem Druck jeweils vier Sekunden ohne Antwort. Über LPR auf TCP 515 ließ sich die Warteschlange `BINARY_P1` abfragen. Sie war vor und nach dem Test leer.
- Das Foto zeigt ein vollständig abgetrenntes Etikett. Anordnung und Pfeilrichtung stimmen mit der Vorschau überein. Aus der PNG-Vorschau und dem Foto des Ausdrucks las der unabhängige Decoder rxing jeweils `PT-P900W` aus dem QR-Code und `PT900` aus dem Code 128.
- Bei 36 mm Bandbreite ergeben die Proportionen im Foto etwa 36 mm Etikettenlänge und 22 mm separaten [mechanischen Vorlauf](https://support.brother.com/g/b/sp/faqend.aspx?c=ch&faqid=faqp00001472_004&lang=de&prod=p900weuk). Eine genaue Längenmessung sowie die Prüfung mehrerer Kopien und weiterer Schnittoptionen stehen aus.
