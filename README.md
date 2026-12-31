# PC-Control

Prüft einen Windows-PC in weniger als einer Minute und schreibt einen Bericht, den man auch ohne Fachwissen versteht: oben die Kurzfassung je Bereich, darunter zu jedem Befund Ursachen und Lösungsschritte.

**[Herunterladen](https://github.com/Lelandro99/pc-control/releases/latest/download/pc-control.exe)** · [Beispielbericht](https://lelandro99.github.io/pc-control/beispiel.html) · [Projektseite](https://lelandro99.github.io/pc-control/)

![Anfang eines Beispielberichts](seite/bericht-hell.png)

*English: PC-Control is a small read-only Windows tool written in Rust. It runs short CPU, GPU (Direct3D 11) and memory tests with verified results, measures clock speeds and read speed, reads SSD and hard drive health (NVMe and SATA), crash events, Windows support status and security settings, then writes a plain-language HTML report with fix instructions. Nothing is changed or uploaded. The report is in German.*

## Was geprüft wird

| Bereich | Werte |
|---|---|
| Prozessor | Belastungstest mit einem und mit allen Kernen und nachgeprüften Ergebnissen, erreichter Takt, Drosselung, Temperatur (falls Windows sie hergibt), Energiesparplan, Microcode bei Intel Core der 13. und 14. Generation |
| Grafik | Rechentest je Karte über Direct3D 11, Treiber und sein Alter, Bildschirme mit eingestellter und möglicher Bildrate; bei NVIDIA auch Temperatur, Takt, Leistung, Drosselgründe und PCIe-Anbindung |
| Arbeitsspeicher | Mustertest (höchstens etwa 1 GB), Übertragungsrate, Größe, Takt im Vergleich zum verkauften Takt, Steckplätze, größte Verbraucher |
| Laufwerke | restliche Lebensdauer, Temperatur, Betriebsstunden, geschriebene und gelesene Daten, Fehler, alle SMART-Werte, Lesetempo, TRIM |
| Speicherplatz | freier Platz je Laufwerksbuchstabe |
| Abstürze | Bluescreens, harte Abschaltungen, Hardware-, Laufwerks- und Grafiktreiberfehler, abgestürzte Programme der letzten 30 Tage |
| Windows | Ende der Unterstützung, letztes Update, ausstehender Neustart, Alter des BIOS, Startdauer |
| Sicherheit | Virenschutz, Firewall, Secure Boot, TPM, Benutzerkontensteuerung |
| Autostart, Treiber | was mit Windows startet, Geräte mit Problemen, Treiber mit Fassung und Datum |
| Netzwerk | Art und Tempo der Verbindung |
| Notebooks | Kapazität des Akkus heute und im Neuzustand |

## Benutzen

`pc-control.exe` herunterladen und doppelt anklicken. Der Bericht öffnet sich im Browser und liegt als Datei neben dem Programm.

Ein Lauf dauert meist unter 45 Sekunden. Etwa 20 Sekunden davon sind Belastungstests, bei denen die Lüfter lauter werden können. Im Akkubetrieb entfallen sie. Wird eine gemessene Temperatur kritisch, bricht der Test ab.

- **Warnung von Windows:** Das Programm ist nicht signiert, deshalb meldet sich beim ersten Start SmartScreen. Wer sichergehen will, vergleicht die Prüfsumme aus dem [Download-Bereich](https://github.com/Lelandro99/pc-control/releases/latest) mit `Get-FileHash pc-control.exe` oder baut das Programm selbst. Die EXE entsteht direkt auf GitHub aus diesem Quelltext.
- **Administratorrechte:** SATA-Laufwerke geben ihre Werte nur mit diesen Rechten heraus. PC-Control fragt nur dann danach, wenn ein solches Laufwerk eingebaut ist. Mit „Nein“ geht es ohne diese Werte weiter.

| Angabe | Wirkung |
|---|---|
| `--schnell` | ohne Belastungstests |
| `--ohne-admin` | nicht nach Administratorrechten fragen |
| `--ziel DATEI` | Bericht in diese Datei schreiben |
| `--nicht-oeffnen` | Bericht nicht im Browser öffnen |
| `--beispiel` | Beispielbericht mit erfundenen Werten schreiben |

## Datenschutz

PC-Control liest und misst nur, verändert nichts und baut keine Verbindung ins Internet auf. Es schreibt außer dem Bericht keine Dateien und durchsucht keine persönlichen Ordner wie Dokumente oder Bilder. Seriennummern, Nutzername und Rechnername werden nicht erfasst. Der Bericht enthält aber die Namen von Programmen aus Autostart, Absturzliste und Speicherverbrauch. Schau ihn kurz durch, bevor du ihn weitergibst.

## Grenzen

- Die Prozessor-Temperatur fehlt auf vielen PCs, Gehäuselüfter fehlen immer. Windows gibt sie nicht zuverlässig heraus, dafür wäre ein eigener Treiber nötig.
- Wenige Sekunden Last finden grobe Fehler, keine seltenen. Der Mustertest prüft nur einen Teil des Arbeitsspeichers.
- Takt, Temperatur und Drosselung der Grafikkarte gibt es nur bei NVIDIA.
- Das Lesetempo ohne Administratorrechte wird nur für das Systemlaufwerk gemessen. Andere Festplatten und SSDs werden roh gelesen, wenn die Rechte vorliegen.
- Die Daten zum Ende der Windows-Unterstützung stehen fest im Programm und gelten für den Stand der jeweiligen Fassung.
- USB-Laufwerke und RAID-Verbünde geben ihre Gesundheitswerte meist nicht weiter.
- Ein gesunder SMART-Wert ist keine Garantie. Wichtige Daten gehören immer auf ein zweites Gerät.

## Selbst bauen

```
cargo test
cargo build --release
```

Der Quelltext ist in Rust geschrieben. NVMe-Werte kommen über `IOCTL_STORAGE_QUERY_PROPERTY`, SATA-Werte über lesende ATA-Befehle, der Grafiktest über einen Compute-Shader, alles Weitere über NVML, WMI, Registrierung und Ereignisanzeige. Für die Administratorrechte startet sich das Programm ein zweites Mal mit einer einzigen Aufgabe: die Laufwerkswerte lesen und zurückgeben.

## Lizenz

[MIT](LICENSE)
