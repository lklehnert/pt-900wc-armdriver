# Statischer Abgleich mit dem Brother-Treiber

Analysiert wurde das offizielle Windows-Paket `bsp15bw1110gaus.exe`, Downloadversion **1.11.0c**. Das Paket wurde über HTTPS direkt von Brother heruntergeladen. Die EXE und ihre MSI-Dateien wurden als Archive entpackt. Die Untersuchung wertet Installationsdaten, PE-Header, Exporte und einzelne Konstanten aus. [Brother-Paketseite](https://support.brother.com/g/b/downloadend.aspx?c=us&lang=en&prod=p900weus&os=10069&dlid=dlfp101468_000&flang=178&type3=347) · [Offizieller Download](https://download.brother.com/welcome/dlfp101468/bsp15bw1110gaus.exe)

**SHA-256 des Originalpakets**

```text
a6560ef28110c8e35b467bf227c816bc43e05457df6915191f01e3823017f069
```

| Befund | Auswirkung auf Bandwerk |
|---|---|
| `bsp15bv.inf` führt den PT‑P900W mit `BrotherPT-P900WAB59` unter `NTx86` und `NTamd64`. Die zugeordneten PE-DLLs melden I386 und AMD64. | Bandwerk verwendet seine eigene Netzwerkverbindung und läuft als ARM64-Prozess. Die Brother-DLLs dienen als Referenz. |
| `bsp15bl.ini` setzt im Abschnitt `Brother PT-P900W` den Status-Modellcode auf **`0x6F`**. `Setup.ini` verwendet `6F30`. Die modellbezogene Datei `bspp90wad.ptd` enthält am Dateioffset `0x20` die Bytes `30 6F` vor dem UTF-16LE-Modellnamen. | Der Statusparser identifiziert das Modell mit `0x6F`. Die abweichende Hexangabe `0x69` in der Rasterreferenz v1.02 wurde als Modellkennung entfernt. |
| `GetPrinterStatusForVC` in `ptmdanet.dll` eröffnet einen IPv4-Streamsocket und setzt dessen Port bei PE-Adresse `0x100018E5` auf `0x238C` in Netzwerk-Byte-Reihenfolge. | TCP-Port **9100** ist sowohl im Binärpaket als auch in der Entwickler-FAQ belegt. |
| `esnetmon.exe` aus dem Statusmonitor enthält am Dateioffset `0x72F08` den Status-OID `1.3.6.1.4.1.2435.3.3.9.1.6.1.0` als Folge von LE32-Werten. `DevConnectSNMP.dll` exportiert unter anderem `SearchNetworkPrinter`, `SearchNetworkPrinter_Unicast` und `SearchNetworkPrinter_UnicastRange`. | Die Anwendung nutzt den dokumentierten Status-OID und findet Geräte zusätzlich zur Bonjour-Suche über gezielte SNMP-GET-Abfragen im lokalen IPv4-Netz. |
| `BrUsbPrnIO.dll` schreibt in der Routine `BrEsSwitchELtoETempW` an PE-Adresse `0x10005968` die Bytes `1B 69 61 01` in den Übertragungspuffer. | Das bestätigt die Befehlsfolge zum Wechsel in den Rastermodus. Die DLL-Stelle bezieht sich auf USB. |
| `bsp15bv.inf` setzt den standardmäßigen Druck-Timeout für dieses Modell auf 150 Sekunden. | Bandwerk übernimmt 150 Sekunden für die Druckbestätigung. Die Suche und Statusabfragen behalten kürzere, eigene Zeitlimits. |

Der OEM-Abgleich bestätigt den Modellcode, die Netzwerkparameter und den Rastermodus-Befehl. Die komplette Druckfolge, Bandgeometrie und Schnittoptionen basieren weiterhin auf der Rasterreferenz und den automatisierten Tests. Die Supportseite gruppiert PT‑P900W und PT‑P900Wc. Die untersuchte INF enthält den gemeinsamen Druckereintrag **Brother PT-P900W**. Für eine Firmware- oder Druckfreigabe beider Revisionen sind Statusabfrage und Druckprobe am jeweiligen Gerät nötig. [Brother Entwickler-FAQ](https://support.brother.com/g/s/es/dev/en/command/faq/index.html?c=eu_ot&comple=on&lang=en&navi=offall&redirect=on) · [Brother Rasterreferenz](https://download.brother.com/welcome/docp100407/cv_ptp900_eng_raster_102.pdf) · [Physischer Abnahmetest](geraetetest.md)

## Befunde nachvollziehen

```bash
curl -fLO https://download.brother.com/welcome/dlfp101468/bsp15bw1110gaus.exe
sha256sum bsp15bw1110gaus.exe
7z x -ooem bsp15bw1110gaus.exe
msiextract -C driver oem/Driver/Driver/bsp15b.msi
msiextract -C monitor oem/Driver/NetMon/ES_Status_Monitor.msi

printer='driver/Program Files/Brother/DriverTemp/P15B/Printer'
rg -n 'NTamd64|NTx86|PT-P900W|Print TimeOut' "$printer/bsp15bv.inf"
rg -n 'PT-P900W|ModelCode' "$printer/bsp15bl.ini"
od -Ax -tx1 -j 32 -N 36 "$printer/bspp90wad.ptd"
llvm-readobj --coff-exports oem/DevConnectSNMP.dll
llvm-objdump -d --start-address=0x10005959 --stop-address=0x1000597e oem/BrUsbPrnIO.dll
llvm-objdump -d --start-address=0x100018c9 --stop-address=0x100018fe "$printer/ptmdanet.dll"
od -An -tu4 -j $((0x72f08)) -N 56 'monitor/Program Files/Brother/ES Status Monitor/esnetmon.exe'
```

Die Auslieferung von Bandwerk enthält den eigenen GPL-3.0-Quellcode mit Lizenzhinweisen der eingebundenen Komponenten.
