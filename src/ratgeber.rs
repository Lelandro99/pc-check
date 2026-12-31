//! Die Erklärungen zu den Befunden: Was bedeutet es, woher kommt es,
//! was kann man tun und woran sieht man, dass es geholfen hat.
//!
//! Die Schritte beginnen immer mit dem Einfachen und Ungefährlichen.

use crate::bewerten::Bereich;

pub struct Rat {
    pub bedeutet: &'static str,
    pub ursachen: &'static [&'static str],
    pub schritte: &'static [&'static str],
    pub behoben: &'static str,
}

macro_rules! rat {
    ($name:ident, $bedeutet:expr, [$($ursache:expr),+ $(,)?], [$($schritt:expr),+ $(,)?], $behoben:expr $(,)?) => {
        pub static $name: Rat = Rat { bedeutet: $bedeutet, ursachen: &[$($ursache),+], schritte: &[$($schritt),+], behoben: $behoben };
    };
}

/// Was in jedem Abschnitt geprüft wird, auch wenn alles gut ist.
pub fn geprueft(b: Bereich) -> &'static str {
    match b {
        Bereich::Prozessor => {
            "Der Prozessor rechnet rund zehn Sekunden lang unter Last, erst mit einem Kern, dann mit allen. Jedes Ergebnis wird mit einem bekannten Wert verglichen. Dazu kommen Takt, Temperatur, soweit Windows sie hergibt, Energiesparplan und gemeldete Hardwarefehler."
        }
        Bereich::Grafik => {
            "Jede Grafikkarte rechnet rund fünf Sekunden lang eine Aufgabe, deren Ergebnis feststeht. Dazu kommen Messwerte des NVIDIA-Treibers, PCIe-Anbindung, Treiberalter, Bildwiederholrate und gemeldete Treiberfehler."
        }
        Bereich::Speicher => {
            "Ein Teil des freien Arbeitsspeichers wird mit Mustern beschrieben und zurückgelesen. Dazu kommen Takt, Bestückung und Belegung. Ein gründlicher Test des ganzen Speichers ist das nicht."
        }
        Bereich::Laufwerke => {
            "Gesundheitswerte, die das Laufwerk selbst führt, Lesetempo ohne Zwischenspeicher, TRIM und gemeldete Lesefehler. Es wird nichts auf die Laufwerke geschrieben."
        }
        Bereich::Platz => "Freier Platz auf allen fest eingebauten Laufwerken mit Buchstaben.",
        Bereich::Abstuerze => {
            "Die Ereignisanzeige von Windows über die letzten 30 Tage: Bluescreens, plötzliches Ausgehen, Hardwarefehler und abgestürzte Programme."
        }
        Bereich::Windows => "Ob diese Windows-Fassung noch Updates bekommt, ob Updates fehlschlugen oder auf einen Neustart warten, BIOS-Alter und Startzeit.",
        Bereich::Sicherheit => "Virenschutz, Firewall, Benutzerkontensteuerung, Secure Boot und TPM.",
        Bereich::Autostart => "Programme, die bei der Anmeldung mitstarten.",
        Bereich::Treiber => "Geräte, die im Gerätemanager einen Fehler melden, und alle Treiber, die nicht von Microsoft stammen.",
        Bereich::Netzwerk => "Die verbundenen Netzwerkadapter und ihr ausgehandeltes Tempo. Ins Internet schickt PC-Control nichts.",
        Bereich::Akku => "Wie viel der Akku im Vergleich zu seinem Neuzustand noch fasst.",
    }
}

rat!(
    AUSFALL,
    "Das Laufwerk selbst meldet, dass es kaputtgeht. Daten können jederzeit verloren gehen.",
    ["Verschleiß der Speicherzellen oder der Mechanik", "Zu viele defekte Stellen, die Reserve ist aufgebraucht"],
    [
        "Kopiere jetzt die wichtigsten Dateien auf ein anderes Laufwerk oder einen USB-Stick. Beginne mit dem, was nicht ersetzbar ist.",
        "Starte keine Prüf- oder Reparaturprogramme auf diesem Laufwerk, sie belasten es zusätzlich.",
        "Besorge ein neues Laufwerk in gleicher Bauform und tausche es aus, oder lass es tauschen.",
    ],
    "PC-Control zeigt für das neue Laufwerk keine Warnung mehr."
);
rat!(
    DATEN_SICHERN,
    "Ein Teil des Laufwerks arbeitet nicht mehr fehlerfrei. Oft bleibt es dabei, manchmal ist es der Anfang eines Ausfalls.",
    ["Alterung oder ein Stoß bei laufender Festplatte", "Ein plötzlicher Stromausfall beim Schreiben", "Ein Fehler der Firmware"],
    [
        "Sichere alle wichtigen Daten auf ein anderes Laufwerk.",
        "Notiere dir die Zahlen aus diesem Bericht.",
        "Lass PC-Control in zwei Wochen noch einmal laufen und vergleiche.",
        "Sind die Zahlen gestiegen, ersetze das Laufwerk.",
    ],
    "Die Zahlen bleiben über Wochen gleich, oder das neue Laufwerk hat keine."
);
rat!(
    ABGENUTZT,
    "Jede SSD verträgt nur eine begrenzte Schreibmenge. Ein großer Teil davon ist verbraucht.",
    ["Normales Alter", "Viel Schreibarbeit, zum Beispiel Videoschnitt, ständige Downloads oder wenig Arbeitsspeicher"],
    ["Richte eine regelmäßige Sicherung ein, zum Beispiel mit dem Dateiversionsverlauf von Windows.", "Plane einen Ersatz ein, solange die SSD noch läuft."],
    "Nach dem Tausch steht die neue SSD bei wenigen Prozent."
);
rat!(
    KABEL,
    "Zwischen Laufwerk und Mainboard kamen Daten beschädigt an und mussten erneut geschickt werden.",
    ["Lockeres oder defektes SATA-Kabel", "Verschmutzter Stecker"],
    [
        "Fahre den PC herunter und ziehe den Netzstecker.",
        "Stecke das SATA-Kabel an beiden Enden ab und fest wieder an.",
        "Bleibt der Zähler nicht stehen, tausche das Kabel. Es kostet wenige Euro.",
    ],
    "Die Zahl steigt nicht mehr. Sie geht nie auf null zurück."
);
rat!(
    LAUFWERK_HEISS,
    "Heiße Laufwerke werden langsamer und altern schneller.",
    ["Wenig Luftzug im Gehäuse", "Eine M.2-SSD ohne Kühlkörper direkt unter der Grafikkarte", "Verstaubte Lüfter"],
    [
        "Stelle den PC so auf, dass die Lüftungsöffnungen frei sind.",
        "Entstaube Gehäuse und Lüfter bei ausgestecktem Netzkabel.",
        "Setze bei einer M.2-SSD den Kühlkörper des Mainboards auf.",
    ],
    "Die Temperatur liegt beim nächsten Bericht deutlich niedriger."
);
rat!(
    NICHT_GEPRUEFT,
    "Ohne Messwerte lässt sich nicht sagen, ob das Laufwerk gesund ist. Das ist kein Fehler des Laufwerks.",
    ["Fehlende Administratorrechte", "Ein Zwischenstück wie RAID oder USB, das die Werte nicht weitergibt"],
    ["Starte PC-Control erneut und bestätige die Abfrage von Windows.", "Geht das nicht, prüfe das Laufwerk mit dem Programm seines Herstellers."],
    "Der Bericht zeigt Werte für dieses Laufwerk."
);
rat!(
    LANGSAM,
    "Das Laufwerk las deutlich langsamer, als seine Bauart üblicherweise schafft. Eine einzelne Messung kann täuschen.",
    [
        "Gleichzeitig lief ein Virenscan, ein Update oder ein großer Kopiervorgang",
        "Das Laufwerk ist sehr voll oder heiß",
        "Eine NVMe-SSD steckt in einem langsamen Steckplatz",
    ],
    [
        "Starte den PC neu, warte ein paar Minuten und lass PC-Control noch einmal laufen.",
        "Schaffe mindestens 15 % freien Platz.",
        "Installiere Updates für Chipsatz und SSD vom Hersteller.",
        "Prüfe im Handbuch des Mainboards, in welchem Steckplatz die SSD am schnellsten ist. Sichere deine Daten, bevor du umsteckst.",
    ],
    "Das gemessene Lesetempo ist beim nächsten Bericht deutlich höher."
);
rat!(
    VOLL,
    "Ohne freien Platz scheitern Updates, Programme stürzen ab und SSDs werden langsamer.",
    ["Große Spiele, Videos oder Fotos", "Alte Downloads und Überreste von Updates"],
    [
        "Öffne Einstellungen, System, Speicher. Dort zeigt Windows, was den Platz braucht.",
        "Leere den Papierkorb und den Ordner „Downloads“, nachdem du hineingesehen hast.",
        "Deinstalliere Spiele und Programme, die du nicht mehr nutzt.",
        "Verschiebe große eigene Dateien auf ein anderes Laufwerk.",
    ],
    "Mindestens 15 % des Laufwerks sind frei."
);
rat!(
    FESTPLATTE,
    "Festplatten suchen ihre Daten mechanisch. Windows startet und reagiert dadurch um ein Vielfaches langsamer als auf einer SSD.",
    ["Der PC wurde mit einer Festplatte verkauft"],
    [
        "Sichere deine Daten.",
        "Besorge eine SSD, die zum PC passt (SATA oder NVMe, steht im Handbuch).",
        "Installiere Windows neu darauf oder lass die Festplatte übertragen.",
    ],
    "Der Bericht nennt für das Windows-Laufwerk „SSD“."
);
rat!(
    TRIM,
    "Mit TRIM erfährt die SSD, welche Blöcke frei sind. Ohne das wird sie beim Schreiben langsamer und nutzt sich stärker ab.",
    ["Eine alte Einstellung oder ein Optimierprogramm hat TRIM abgeschaltet"],
    [
        "Öffne das Startmenü, tippe „cmd“, Rechtsklick, „Als Administrator ausführen“.",
        "Gib ein: fsutil behavior set DisableDeleteNotify 0",
        "Starte den PC neu.",
    ],
    "fsutil behavior query DisableDeleteNotify zeigt für NTFS den Wert 0."
);
rat!(
    VIRUS_AUS,
    "Schadprogramme werden gerade nicht abgefangen.",
    ["Jemand hat den Echtzeitschutz abgeschaltet", "Ein abgelaufenes Antivirusprogramm blockiert den Schutz von Windows", "Schadsoftware"],
    [
        "Öffne „Windows-Sicherheit“ und dort „Viren- & Bedrohungsschutz“. Schalte den Echtzeitschutz ein.",
        "Läuft das nicht, deinstalliere abgelaufene Schutzprogramme und starte neu.",
        "Starte dann eine vollständige Prüfung.",
    ],
    "„Windows-Sicherheit“ zeigt überall einen grünen Haken."
);
rat!(
    VIRUS_ALT,
    "Neue Schädlinge erkennt das Programm ohne frische Daten nicht.",
    ["Kein Internet seit Längerem", "Ein abgelaufenes Abo"],
    [
        "Öffne das Schutzprogramm und suche nach Updates.",
        "Ist das Abo abgelaufen, verlängere es oder deinstalliere das Programm, dann übernimmt der Schutz von Windows."
    ],
    "Der Bericht meldet den Virenschutz als aktuell."
);
rat!(
    FIREWALL,
    "Andere Geräte im selben Netzwerk erreichen Dienste dieses PCs ungefiltert.",
    ["Zum Testen abgeschaltet und vergessen", "Ein Programm hat sie abgeschaltet"],
    ["Öffne „Windows-Sicherheit“, „Firewall- und Netzwerkschutz“.", "Schalte die Firewall für jedes Netzwerk ein."],
    "Alle Netzwerkarten dort stehen auf „Firewall ist aktiviert“."
);
rat!(
    UAC,
    "Jedes Programm kann ohne Rückfrage das System verändern.",
    ["Abgeschaltet, um Nachfragen loszuwerden"],
    ["Tippe im Startmenü „UAC“ und öffne „Einstellungen der Benutzerkontensteuerung“.", "Stelle den Regler auf die zweithöchste Stufe.", "Starte den PC neu.",],
    "Windows fragt bei Installationen wieder nach."
);
rat!(
    SECURE_BOOT,
    "Secure Boot lässt beim Start nur unterschriebene Software zu. Ohne kann sich Schadsoftware vor Windows einnisten.",
    ["Im BIOS abgeschaltet", "Windows wurde im alten BIOS-Modus installiert"],
    [
        "Vorsicht: Sichere vorher deine Daten und halte den BitLocker-Wiederherstellungsschlüssel bereit (account.microsoft.com/devices/recoverykey).",
        "Öffne msinfo32. Steht bei „BIOS-Modus“ nicht „UEFI“, ändere nichts, sonst startet Windows nicht mehr.",
        "Sonst: Einstellungen, System, Wiederherstellung, „Erweiterter Start“, dann UEFI-Firmwareeinstellungen.",
        "Schalte dort Secure Boot ein und speichere.",
    ],
    "msinfo32 zeigt „Sicherer Startzustand: Ein“."
);
rat!(
    TPM,
    "Das TPM ist ein Sicherheitsbaustein. Windows 11 verlangt Fassung 2.0, BitLocker und Windows Hello nutzen ihn.",
    ["Im BIOS abgeschaltet", "Ein älterer PC ohne TPM 2.0"],
    [
        "Vorsicht: Sichere vorher deine Daten und halte den BitLocker-Wiederherstellungsschlüssel bereit.",
        "Öffne die UEFI-Einstellungen (Einstellungen, System, Wiederherstellung, „Erweiterter Start“).",
        "Suche „TPM“, „Intel PTT“ oder „AMD fTPM“ und schalte es ein.",
    ],
    "tpm.msc nennt „Spezifikationsversion 2.0“."
);
rat!(
    WINDOWS_ENDE,
    "Für diese Fassung liefert Microsoft keine Sicherheitsupdates mehr. Neu entdeckte Lücken bleiben offen.",
    ["Funktionsupdates wurden nicht installiert", "Der PC erfüllt die Anforderungen für Windows 11 nicht"],
    [
        "Sichere deine Daten.",
        "Öffne Einstellungen, Windows Update, und installiere das angebotene Funktionsupdate.",
        "Bei Windows 10: Prüfe mit der „PC-Integritätsprüfung“ von Microsoft, ob Windows 11 läuft.",
        "Läuft es nicht, verlängert das ESU-Programm von Microsoft die Sicherheitsupdates für Windows 10 bis zum 12. Oktober 2027.",
    ],
    "Der Bericht nennt ein Enddatum in der Zukunft. Bei ESU bleibt der Hinweis stehen, Updates kommen trotzdem."
);
rat!(
    WINDOWS_BALD,
    "Nach dem Datum gibt es keine Sicherheitsupdates mehr. Noch ist Zeit.",
    ["Das nächste Funktionsupdate ist noch nicht installiert"],
    ["Öffne Einstellungen, Windows Update, und suche nach Updates.", "Installiere das Funktionsupdate, wenn es angeboten wird."],
    "Der Bericht nennt ein späteres Enddatum."
);
rat!(
    UPDATES_ALT,
    "Ohne Updates bleiben bekannte Sicherheitslücken offen.",
    ["Updates sind angehalten", "Ein Fehler bei Windows Update", "Der PC war lange aus"],
    ["Öffne Einstellungen, Windows Update, und suche nach Updates.", "Bricht es ab, starte neu und versuche die Problembehandlung für Windows Update."],
    "Unter Windows Update steht „Sie sind auf dem neuesten Stand“."
);
rat!(
    UPDATE_FEHLER,
    "Windows konnte Updates mehrfach nicht installieren.",
    ["Zu wenig freier Platz", "Beschädigte Update-Dateien", "Unterbrochene Internetverbindung"],
    [
        "Öffne Einstellungen, Windows Update, Updateverlauf. Dort steht, was fehlschlug.",
        "Schaffe freien Platz und starte neu.",
        "Starte als Administrator: DISM /Online /Cleanup-Image /RestoreHealth und danach sfc /scannow",
    ],
    "Im Updateverlauf stehen keine neuen Fehler."
);
rat!(
    NEUSTART,
    "Ein Update ist erst nach einem Neustart wirksam.",
    ["Der PC wird meist nur in den Ruhezustand geschickt oder heruntergefahren"],
    ["Speichere deine Arbeit.", "Wähle im Startmenü „Neu starten“."],
    "Der Hinweis erscheint nicht mehr."
);
rat!(
    LAUFZEIT,
    "Manche Fehler und Speicherlecks verschwinden erst bei einem echten Neustart.",
    ["Der Schnellstart von Windows behält beim Herunterfahren den Systemzustand"],
    ["Speichere deine Arbeit.", "Wähle im Startmenü „Neu starten“."],
    "Der Hinweis erscheint nicht mehr."
);
rat!(
    BIOS_ALT,
    "BIOS-Updates schließen Lücken und beheben Fehler mit Prozessor und Speicher. Ein altes BIOS ist aber kein Defekt.",
    ["Seit dem Kauf nie aktualisiert", "Der Hersteller liefert nichts Neues mehr"],
    [
        "Suche beim Hersteller des PCs oder Mainboards nach deinem Modell.",
        "Lies, was das neuere BIOS ändert. Ohne passenden Grund kannst du es lassen.",
        "Vorsicht: Sichere Daten und BitLocker-Schlüssel, schließe das Netzteil an und schalte den PC während des Updates nicht aus.",
    ],
    "Der Bericht nennt ein neueres BIOS-Datum."
);
rat!(
    START_LANGSAM,
    "Der Start dauert länger als üblich.",
    ["Viele Autostart-Programme", "Windows auf einer Festplatte", "Das BIOS prüft viel oder wartet auf nicht vorhandene Geräte"],
    [
        "Schalte unnötige Programme im Task-Manager unter „Autostart-Apps“ ab.",
        "Ziehe USB-Geräte ab, die du nicht brauchst.",
        "Aktiviere im BIOS „Fast Boot“, falls vorhanden. Sichere vorher deine Daten.",
    ],
    "Der nächste Bericht nennt eine kürzere Startzeit."
);
rat!(
    RECHENFEHLER,
    "Der PC hat falsch gerechnet. Das darf nie passieren und führt zu Abstürzen und beschädigten Dateien.",
    ["Übertaktung oder zu wenig Spannung", "Speicherprofil (XMP/EXPO), das nicht stabil läuft", "Defekter Arbeitsspeicher oder Prozessor", "Überhitzung"],
    [
        "Sichere sofort wichtige Daten.",
        "Beende Übertaktungsprogramme und starte neu.",
        "Vorsicht: Lade im BIOS die Standardwerte („Load Optimized Defaults“). Halte vorher den BitLocker-Schlüssel bereit.",
        "Starte die „Windows-Speicherdiagnose“ aus dem Startmenü.",
        "Bleiben die Fehler, lass Arbeitsspeicher und Prozessor prüfen.",
    ],
    "Mehrere Läufe von PC-Control nacheinander zeigen keinen Fehler mehr."
);
rat!(
    ZU_HEISS,
    "Bei zu viel Hitze bremst der Chip oder der PC geht aus. Auf Dauer leidet die Hardware.",
    [
        "Staub im Kühler",
        "Ein Lüfter läuft nicht",
        "Alte oder schlecht aufgetragene Wärmeleitpaste",
        "Lüftungsschlitze verdeckt, bei Notebooks durch Bett oder Sofa"
    ],
    [
        "Stelle den PC frei auf, das Notebook auf eine harte Fläche.",
        "Entstaube Lüfter und Kühler bei ausgestecktem Netzkabel.",
        "Prüfe, ob alle Lüfter drehen.",
        "Vorsicht: Bei anhaltender Hitze Kühler neu montieren und Wärmeleitpaste erneuern, oder machen lassen.",
    ],
    "Die Temperatur unter Last liegt beim nächsten Bericht deutlich niedriger."
);
rat!(
    DROSSELUNG,
    "Der Chip senkt unter Last seinen Takt und wird dadurch langsamer.",
    ["Zu hohe Temperatur", "Die Stromversorgung von Mainboard oder Notebook reicht nicht", "Grenzen im BIOS oder in einem Herstellerprogramm"],
    [
        "Schließe das Netzteil an und stelle Windows auf „Ausbalanciert“ oder „Beste Leistung“.",
        "Entstaube Lüfter und Kühler und sorge für freie Luftwege.",
        "Prüfe das Herstellerprogramm auf einen Leise- oder Sparmodus.",
        "Vorsicht: Erst danach BIOS-Einstellungen prüfen, mit gesicherten Daten.",
    ],
    "Der Takt bleibt beim nächsten Test vom Anfang bis zum Ende gleich."
);
rat!(
    TAKT_FIRMWARE,
    "Das BIOS hat den Takt des Prozessors begrenzt. Kurz nach dem Start ist das bei manchen PCs normal.",
    ["Temperatur- oder Stromgrenzen", "Ein Sparmodus im BIOS", "Ein zu schwaches oder nicht erkanntes Netzteil beim Notebook"],
    [
        "Nutze beim Notebook das originale Netzteil.",
        "Entstaube den PC.",
        "Aktualisiere das BIOS nach Anleitung des Herstellers. Sichere vorher Daten und BitLocker-Schlüssel.",
    ],
    "In den folgenden 30 Tagen kommen keine neuen Einträge dazu."
);
rat!(
    PLAN_GRENZE,
    "Windows lässt den Prozessor nicht seinen vollen Takt erreichen.",
    ["Eine Einstellung im Energiesparplan", "Ein Werkzeug zum Stromsparen oder Leisemachen hat sie gesetzt"],
    [
        "Öffne die Systemsteuerung, Energieoptionen, „Energiesparplaneinstellungen ändern“.",
        "Öffne „Erweiterte Energieeinstellungen“, Prozessorenergieverwaltung.",
        "Setze „Maximaler Leistungszustand des Prozessors“ am Netz auf 100 %. Hast du das absichtlich begrenzt, lass es so.",
    ],
    "Der Bericht zeigt keine Grenze mehr."
);
rat!(
    SPARPLAN,
    "Der Energiesparmodus hält den Prozessor langsam.",
    ["Selbst eingestellt oder vom Hersteller vorgegeben"],
    ["Öffne Einstellungen, System, Netzbetrieb und Akku.", "Stelle den Energiemodus auf „Ausbalanciert“."],
    "Der Hinweis erscheint nicht mehr."
);
rat!(
    MICROCODE,
    "Intel hat bei Desktop-Prozessoren der 13. und 14. Generation einen Fehler gefunden, der durch zu hohe Spannung dauerhaft schaden kann. Neuer Microcode im BIOS verhindert das.",
    ["Das BIOS ist älter als die Korrektur"],
    [
        "Sichere deine Daten und halte den BitLocker-Schlüssel bereit.",
        "Lade beim Hersteller des Mainboards oder PCs das neueste BIOS.",
        "Vorsicht: Spiele es genau nach Anleitung ein, der PC darf dabei nicht ausgehen.",
        "Wähle danach im BIOS die „Intel Default Settings“.",
        "Stürzt der PC schon jetzt ab, wende dich an Intel oder den Händler. Entstandene Schäden behebt kein Update.",
    ],
    "Der Bericht nennt Microcode 0x12B oder neuer."
);
rat!(
    WHEA_KERN,
    "Die Hardware hat einen Fehler im Prozessor gemeldet. Oft wurde er korrigiert, gehäuft ist er ein Zeichen für Instabilität.",
    ["Übertaktung oder Undervolting", "Überhitzung", "Schwaches Netzteil", "Selten ein defekter Prozessor"],
    [
        "Beende Übertaktungsprogramme.",
        "Entstaube den PC.",
        "Installiere BIOS- und Chipsatz-Updates des Herstellers. Sichere vorher Daten und BitLocker-Schlüssel.",
        "Vorsicht: Lade im BIOS die Standardwerte.",
        "Kommen weiter Einträge, wende dich an Händler oder Hersteller.",
    ],
    "In den folgenden 30 Tagen kommen keine neuen Einträge dazu."
);
rat!(
    WHEA_SPEICHER,
    "Die Hardware hat Fehler beim Zugriff auf den Arbeitsspeicher gemeldet.",
    ["Speicherprofil (XMP/EXPO) zu scharf", "Ein Riegel sitzt nicht richtig oder ist defekt"],
    [
        "Starte die „Windows-Speicherdiagnose“.",
        "Vorsicht: Schalte im BIOS XMP oder EXPO aus, mit gesicherten Daten.",
        "Setze die Riegel bei ausgestecktem Netzkabel neu ein.",
        "Teste die Riegel einzeln, um den defekten zu finden.",
    ],
    "In den folgenden 30 Tagen kommen keine neuen Einträge dazu."
);
rat!(
    WHEA_PCIE,
    "Zwischen Prozessor und einer Steckkarte oder SSD gab es Übertragungsfehler. Sie wurden meist korrigiert.",
    ["Karte nicht richtig eingesteckt", "Verlängerungskabel (Riser)", "Stromsparfunktion der Verbindung", "Veralteter Chipsatztreiber"],
    [
        "Installiere Chipsatztreiber und BIOS-Updates des Herstellers, mit gesicherten Daten.",
        "Stecke Karten und M.2-SSD bei ausgestecktem Netzkabel neu ein.",
        "Lass ein Verlängerungskabel testweise weg.",
    ],
    "In den folgenden 30 Tagen kommen kaum neue Einträge dazu."
);
rat!(
    HARDWAREFEHLER,
    "Windows hat einen Fehler der Hardware festgehalten, ohne das Bauteil klar zu nennen.",
    ["Übertaktung", "Zu wenig Spannung", "Eine wackelige Steckkarte"],
    ["Beende Übertaktungsprogramme.", "Installiere Treiber und BIOS des Herstellers, mit gesicherten Daten.", "Beobachte, ob weitere Einträge kommen."],
    "In den folgenden 30 Tagen kommen keine neuen Einträge dazu."
);
rat!(
    MUSTERFEHLER,
    "Werte im Arbeitsspeicher kamen anders zurück, als sie geschrieben wurden. Das führt zu Abstürzen und kaputten Dateien.",
    ["Defekter Riegel", "Speicherprofil (XMP/EXPO) zu scharf", "Übertaktung"],
    [
        "Sichere wichtige Daten.",
        "Starte die „Windows-Speicherdiagnose“ aus dem Startmenü.",
        "Vorsicht: Schalte im BIOS XMP oder EXPO aus und lade die Standardwerte.",
        "Teste die Riegel einzeln und tausche den defekten.",
    ],
    "Speicherdiagnose und PC-Control melden keine Fehler mehr."
);
rat!(
    XMP,
    "Der Speicher läuft langsamer, als er verkauft wurde. Das kostet vor allem in Spielen Bilder pro Sekunde.",
    ["Das Profil für den vollen Takt ist im BIOS nicht aktiv"],
    [
        "Sichere deine Daten und halte den BitLocker-Schlüssel bereit.",
        "Öffne das BIOS und suche XMP, A-XMP, DOCP oder EXPO.",
        "Vorsicht: Schalte das Profil ein. Läuft der PC danach nicht stabil, schalte es wieder aus.",
    ],
    "Der Bericht nennt den vollen Takt."
);
rat!(
    EIN_RIEGEL,
    "Mit einem Riegel nutzt der Prozessor nur einen Speicherkanal und wartet öfter auf Daten.",
    ["Der PC wurde so verkauft"],
    [
        "Sieh im Handbuch nach, welcher Riegel passt und in welchen Steckplatz.",
        "Setze bei ausgestecktem Netzkabel einen zweiten, möglichst gleichen Riegel ein."
    ],
    "Der Bericht nennt zwei Kanäle."
);
rat!(
    WENIG_RAM,
    "Ist der Speicher voll, lagert Windows auf das Laufwerk aus und wird zäh.",
    ["Wenig eingebauter Speicher"],
    ["Schließe Browser-Tabs und Programme, die du nicht brauchst.", "Rüste auf 16 GB auf, falls das Gerät es zulässt."],
    "Der PC bleibt auch mit mehreren Programmen flüssig."
);
rat!(
    RAM_BELEGT,
    "Ist der Speicher voll, lagert Windows auf das Laufwerk aus und wird zäh.",
    ["Viele offene Programme", "Ein Programm mit Speicherleck"],
    ["Sieh unten nach, welche Programme am meisten brauchen.", "Schließe oder deinstalliere, was du nicht brauchst.", "Bleibt es voll, rüste Speicher nach."],
    "Im Task-Manager liegt die Belegung deutlich unter 90 %."
);
rat!(
    GRAFIK_HEISS,
    "Bei Hitze bremst die Grafikkarte und wird laut.",
    ["Staub auf Kühler und Lüftern", "Wenig Luftzug im Gehäuse", "Alte Wärmeleitpaste"],
    [
        "Entstaube Grafikkarte und Gehäuse bei ausgestecktem Netzkabel.",
        "Sorge für einen Lüfter vorne hinein und einen hinten hinaus.",
        "Prüfe, ob die Lüfter der Karte unter Last drehen.",
    ],
    "Unter Last bleibt die Karte unter 85 °C."
);
rat!(
    GRAFIK_FEHLER,
    "Die Grafikkarte hat falsch gerechnet oder ist beim Rechnen ausgestiegen. Das zeigt sich als Absturz, Bildfehler oder schwarzer Bildschirm.",
    ["Übertaktung der Karte", "Instabiler Treiber", "Schwaches Netzteil oder lockerer Stromstecker", "Defekte Grafikkarte"],
    [
        "Beende Übertaktungsprogramme und setze die Karte auf Standardwerte.",
        "Installiere den neuesten Treiber vom Hersteller der Karte.",
        "Prüfe bei ausgestecktem Netzkabel die Stromstecker der Karte.",
        "Bleibt der Fehler, lass die Karte prüfen oder nutze die Garantie.",
    ],
    "Der Test läuft mehrmals ohne Fehler."
);
rat!(
    GRAFIKTEST_PROBLEM,
    "Der Rechentest lief nicht zu Ende. Ob die Karte stabil ist, bleibt offen.",
    ["Alter oder unvollständiger Treiber", "Eine virtuelle oder sehr alte Grafikkarte", "Die Karte war mit anderem beschäftigt"],
    ["Schließe Spiele und Videoprogramme und lass PC-Control noch einmal laufen.", "Installiere den neuesten Grafiktreiber."],
    "Der Bericht zeigt ein Rechentempo für die Karte."
);
rat!(
    GRAFIK_STROM,
    "Die Karte bekam ein Signal, wegen der Stromversorgung zu bremsen.",
    ["Netzteil zu schwach", "Stromstecker nicht ganz eingesteckt"],
    ["Prüfe bei ausgestecktem Netzkabel alle Stromstecker der Karte.", "Vergleiche die Leistung des Netzteils mit der Empfehlung des Kartenherstellers."],
    "Der Bericht nennt diesen Drosselgrund nicht mehr."
);
rat!(
    PCIE,
    "Die Karte überträgt Daten langsamer als möglich. Meist merkt man nur wenig davon.",
    ["Falscher Steckplatz", "Karte sitzt nicht fest", "Das Board teilt Leitungen mit einer SSD", "Einstellung im BIOS"],
    [
        "Sieh im Handbuch nach, welcher Steckplatz für die Grafikkarte gedacht ist.",
        "Stecke die Karte bei ausgestecktem Netzkabel neu ein.",
        "Vorsicht: Erst danach die PCIe-Einstellung im BIOS prüfen, mit gesicherten Daten.",
    ],
    "Der Bericht nennt die volle Anbindung."
);
rat!(
    TREIBER_ALT,
    "Neue Grafiktreiber beheben Fehler und Sicherheitslücken. Alt heißt nicht kaputt.",
    ["Seit Längerem nicht aktualisiert"],
    ["Lade den Treiber nur beim Hersteller der Karte oder des PCs (NVIDIA, AMD, Intel).", "Installiere ihn und starte neu."],
    "Der Bericht nennt ein neueres Treiberdatum."
);
rat!(
    HERTZ,
    "Der Bildschirm zeigt weniger Bilder pro Sekunde, als er kann.",
    ["Nach Einbau oder Treiberwechsel nicht umgestellt", "Ein Kabel oder Anschluss, der den höheren Wert nicht schafft"],
    ["Öffne Einstellungen, System, Bildschirm, Erweiterte Anzeige.", "Wähle die höchste Bildwiederholrate.", "Fehlt sie, probiere ein DisplayPort-Kabel."],
    "Der Bericht nennt die höhere Zahl."
);
rat!(
    GERAET,
    "Ein Gerät ist eingebaut oder angeschlossen, arbeitet aber nicht.",
    ["Fehlender oder defekter Treiber", "Gerät nicht richtig eingesteckt", "Defekt"],
    [
        "Starte den PC neu.",
        "Stecke das Gerät neu ein, falls es außen angeschlossen ist.",
        "Installiere den Treiber vom Hersteller des PCs, Mainboards oder Geräts.",
    ],
    "Im Gerätemanager gibt es kein gelbes Ausrufezeichen mehr."
);
rat!(
    AUTOSTART,
    "Jedes Programm im Autostart verlängert den Start und belegt Speicher.",
    ["Programme tragen sich bei der Installation selbst ein"],
    ["Öffne den Task-Manager (Strg, Umschalt, Esc), „Autostart-Apps“.", "Deaktiviere, was du nicht sofort brauchst. Virenschutz und Treiberprogramme lass an."],
    "Höchstens zehn Einträge sind aktiv."
);
rat!(
    NETZ_LANGSAM,
    "Im Netzwerk sind höchstens 100 Mbit/s möglich, auch wenn der Anschluss mehr hergibt.",
    ["Altes oder beschädigtes Kabel", "Router-Anschluss oder Verteiler nur für 100 Mbit/s"],
    ["Stecke das Kabel an beiden Enden neu ein.", "Probiere ein Kabel der Klasse Cat 5e oder höher.", "Probiere einen anderen Anschluss am Router."],
    "Der Bericht nennt 1 Gbit/s oder mehr."
);
rat!(
    BLUESCREEN,
    "Windows musste wegen eines schweren Fehlers anhalten.",
    ["Fehlerhafte Treiber", "Arbeitsspeicher", "Übertaktung", "Defektes Laufwerk"],
    [
        "Installiere alle Windows-Updates und aktuelle Treiber.",
        "Entferne zuletzt neu eingebaute Teile oder Programme.",
        "Starte die „Windows-Speicherdiagnose“.",
        "Sieh in der „Zuverlässigkeitsüberwachung“ (im Startmenü suchen) nach, was zur gleichen Zeit geschah.",
    ],
    "In den folgenden Wochen tritt kein neuer Bluescreen auf."
);
rat!(
    HART_AUS,
    "Der PC verlor ohne Vorwarnung den Strom oder hing so fest, dass er hart ausgeschaltet wurde.",
    ["Stromausfall oder gezogener Stecker", "Langes Drücken des Einschaltknopfs", "Netzteil, Hitze oder Arbeitsspeicher"],
    [
        "Warst du es selbst, ist nichts zu tun.",
        "Prüfe Steckdosenleiste und Netzkabel.",
        "Entstaube den PC.",
        "Kommt es im Spiel vor, lass das Netzteil prüfen.",
    ],
    "Es kommen keine neuen Einträge dazu."
);
rat!(
    LAUFWERKSFEHLER,
    "Windows konnte ein Laufwerk zeitweise nicht richtig ansprechen.",
    ["Ein abgezogener USB-Stick", "Lockeres Kabel", "Ein Laufwerk, das ausfällt"],
    ["Sichere wichtige Daten.", "Prüfe die Werte der Laufwerke in diesem Bericht.", "Stecke Kabel bei ausgestecktem Netzkabel neu."],
    "Es kommen keine neuen Einträge dazu."
);
rat!(
    DATEISYSTEM,
    "Die Verwaltung der Dateien auf einem Laufwerk war beschädigt.",
    ["Ausschalten beim Schreiben", "Ein Laufwerk, das ausfällt"],
    ["Sichere wichtige Daten.", "Im Explorer: Rechtsklick auf das Laufwerk, Eigenschaften, Tools, „Prüfen“."],
    "Die Prüfung findet keine Fehler und es kommen keine neuen Einträge."
);
rat!(
    PROGRAMM,
    "Ein Programm ist wiederholt abgestürzt. Meist liegt es am Programm selbst.",
    ["Veraltete Fassung", "Beschädigte Installation", "Erweiterungen oder Mods"],
    ["Aktualisiere das Programm.", "Schalte Erweiterungen ab.", "Installiere es neu."],
    "In den folgenden Wochen kommen keine neuen Abstürze dazu."
);
rat!(
    AKKU,
    "Der Akku hält weniger lang als im Neuzustand. Alterung ist normal.",
    ["Alter und Ladezyklen", "Hitze", "Dauerhaft bei 100 % am Netzteil"],
    [
        "Aktiviere im Programm des Herstellers einen Ladestopp bei etwa 80 %.",
        "Halte das Notebook kühl.",
        "Reicht die Laufzeit nicht mehr, lass den Akku tauschen.",
    ],
    "Nach einem Tausch steht der Wert nahe 100 %."
);
