# Abnahme auf Windows 11 ARM64 und PT‑P900W

Für die Abnahme sind ein Windows-11-PC mit Snapdragon X, der PT‑P900W im selben Netzwerk und laminiertes TZe-Band in 24 mm erforderlich. Ein zweites Band in 12 mm dient der Medienprüfung. Notieren Sie Windows-Build, Drucker-Firmware, Bandtyp, Drucker-IP und SHA-256 der installierten EXE.

## Rechner und Netzwerk

1. Installieren Sie das ARM64-MSI. Starten Sie **Bandwerk** über das Startmenü. Im Task-Manager unter **Details → Spalten auswählen → Architektur** muss der Prozess als **ARM64** erscheinen.
2. Prüfen Sie Fenstergröße, helles und dunkles Design, DPI-Skalierung und Tastatureingabe mit Umlauten. Fügen Sie Text und ein PNG ein, bewegen und skalieren Sie beides, speichern und öffnen Sie die Datei erneut. Verifizieren Sie, dass Vorschau und PNG-Export denselben Inhalt zeigen.
3. Starten Sie Bandwerk bei eingeschaltetem PT‑P900W mit einem frischen Benutzerprofil. Ein einzelnes Gerät muss automatisch gefunden und ausgewählt werden. Bei mehreren Geräten muss die Auswahl über die Geräteliste möglich sein. Wiederholen Sie die Suche mit abgeschaltetem Bonjour und aktiviertem SNMP. Prüfen Sie im Druckerdialog, ob **Status abfragen** die eingelegte Bandbreite anzeigt. Testen Sie bei gespeicherter MAC-basierter Identität auch den Neustart nach einer DHCP-Adressänderung.

## Physischer Testdruck

1. Wählen Sie **Vorlagen → Testetikett · 24 mm**. Stellen Sie **1 Kopie** und **Vollschnitt je Kopie** ein. Prüfen Sie, dass der Schriftzug **PT-P900W →** lesbar ist und der Pfeil in dieselbe Richtung zeigt wie in der Vorschau. Scannen Sie Code 128 (**PT900**) und QR (**PT‑P900W**, ASCII-Bindestrich auf dem tatsächlichen Code). Messen Sie die Etikettenlänge und prüfen Sie die Ränder. Durch die Mechanik kann ein separater Vorlaufstreifen anfallen.
2. Drucken Sie je zwei Kopien mit **Vollschnitt je Kopie**, **Halbschnitt · Vollschnitt am Ende** und **Vorschub ohne Schnitt**. Notieren Sie Kopienzahl, Trennung, Vorlauf und Rückmeldung in der Warteschlange.
3. Legen Sie 12-mm-Band ein und drucken Sie dieselbe 24-mm-Datei bei verfügbarer Statusabfrage. Die Fehlermeldung muss die abweichende Bandbreite nennen. Es darf kein Rasterauftrag gesendet werden.
4. Öffnen Sie den Deckel. Fragen Sie den Status ab und dokumentieren Sie die Anzeige. Schließen Sie den Deckel, legen Sie das passende Band wieder ein und drucken Sie eine neue Kopie.
5. Unterbrechen Sie die Netzwerkverbindung während eines Testauftrags. Prüfen Sie, dass ein Verbindungsfehler oder ein unklarer Ausgang angezeigt wird. Prüfen Sie die tatsächliche Ausgabe vor einem weiteren Auftrag.
6. Deinstallieren Sie Bandwerk über **Installierte Apps**. Prüfen Sie, dass Programmdateien und Startmenüeintrag entfernt werden. Gespeicherte Dokumente und Benutzerprofile bleiben erhalten.

Die Geräteabnahme ist abgeschlossen, wenn Installation, nativer Start, Maßhaltigkeit, Scanbarkeit, Schnittoptionen und Fehlerverhalten am Gerät protokolliert sind.
