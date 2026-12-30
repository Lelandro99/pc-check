//! Ein erfundener PC für den Beispielbericht und für Tests.

use crate::werte::*;
use crate::zeit::TAG;

pub fn werte() -> Werte {
    // 15. Dezember 2026, 18:30 Uhr Weltzeit.
    let zeit = 20_802 * TAG + 18 * 3600 + 30 * 60;
    let tb = 1_000_000_000_000u64;
    let gib = 1u64 << 30;
    let riegel =
        |platz: &str| Riegel { platz: platz.into(), bytes: 8 * gib, hersteller: "G.Skill".into(), typ: "F4-3600C16-8GVK".into(), takt: 2133, kanal: None };
    let attribut = |(id, wert, schlechtester, grenze, roh)| Attribut { id, wert, schlechtester, grenze, roh };
    let start = |name: &str, befehl: &str, fuer_alle, aktiv| Autostart { name: name.into(), befehl: befehl.into(), fuer_alle, aktiv };
    let treiber = |geraet: &str, anbieter: &str, version: &str, tage: i64| Treiber {
        geraet: geraet.into(),
        anbieter: anbieter.into(),
        version: version.into(),
        datum: Some(zeit - tage * TAG),
    };
    Werte {
        beispiel: true,
        zeit,
        system: System {
            hersteller: "Beispiel".into(),
            modell: "Eigenbau".into(),
            board: "Beispiel B550 Gaming".into(),
            bios: "F16".into(),
            bios_datum: Some(zeit - 800 * TAG),
            windows: "Windows 11 Home".into(),
            ausgabe: "25H2".into(),
            build: "26200.7462".into(),
            installiert: Some(zeit - 420 * TAG),
            gestartet: Some(zeit - 5 * 3600),
            energiesparplan: false,
            edition: "Core".into(),
            tpm: Tpm::Fassung(2),
            startdauer: None,
            bios_zeit: Some(14_200),
        },
        cpu: Cpu {
            name: "AMD Ryzen 5 5600".into(),
            kerne: 6,
            threads: 12,
            takt_mhz: 3500,
            last: Some(7),
            kennung: 0x00A2_0F12,
            microcode: None,
            hoechstzustand: Some(100),
        },
        prozessortest: Some(Prozessortest {
            einzeln: 590,
            alle: 4_120,
            threads: 12,
            fehler: 0,
            takt_einzeln: Some(4_380),
            takt_anfang: Some(4_200),
            takt_ende: Some(3_380),
            leistung_anfang: Some(120),
            leistung_ende: Some(96),
            tempo_anfang: 4_400,
            tempo_ende: 3_600,
            waerme: Waerme::NichtMessbar("Windows meldet nur einen festen Wert, der nicht zum Prozessor gehört.".into()),
            passiv_grenze: Some(100),
            abgebrochen: false,
        }),
        speichertest: Some(Speichertest { geprueft: gib, fehler: 0, tempo: 17_400_000_000 }),
        ram: Ram {
            gesamt: 16 * gib - 60_000_000,
            frei: 9 * gib,
            steckplaetze: Some(4),
            riegel: vec![Riegel { kanal: Some("A".into()), ..riegel("Kanal A, DIMM 1") }, Riegel { kanal: Some("B".into()), ..riegel("Kanal B, DIMM 1") }],
        },
        grafik: vec![Grafik {
            name: "NVIDIA GeForce RTX 3060".into(),
            treiber: "591.44".into(),
            treiber_datum: Some(zeit - 20 * TAG),
            temperatur: Some(41),
            luefter: Some(0),
            speicher: Some(12 * gib),
            speicher_belegt: Some(gib + gib / 5),
            leitungen: Some((16, 16)),
            nvidia: Nvidia {
                takt: Some(1_867),
                takt_hoechstens: Some(2_100),
                speichertakt: Some(7_500),
                leistung: Some(154_000),
                leistung_grenze: Some(170_000),
                drosselung: Some(0x4),
                temperatur_grenze: Some(83),
                generation: Some((3, 4)),
                auslastung: Some(99),
                speicherfehler: None,
            },
            test: Some(Grafiktest { tempo: 2_310.0, temperatur: Some(67), ..Default::default() }),
        }],
        bildschirme: vec![Bildschirm { breite: 2560, hoehe: 1440, hertz: 60, hertz_moeglich: 165 }],
        netz: vec![Netz { name: "Realtek PCIe GbE Family Controller".into(), kabel: true, bit_pro_sekunde: 1_000_000_000 }],
        laufwerke: vec![
            Laufwerk {
                nummer: 0,
                name: "Beispiel NVMe 1000".into(),
                art: Art::Ssd,
                anschluss: "NVMe".into(),
                usb: false,
                virtuell: false,
                bytes: tb,
                firmware: "1.0.4".into(),
                windows_urteil: Some(0),
                gesundheit: Some(Gesundheit {
                    verbraucht: Some(6),
                    reserve: Some(100),
                    reserve_grenze: Some(10),
                    temperatur: Some(43),
                    temperatur_grenze: Some(83),
                    stunden: Some(5210),
                    einschaltungen: Some(1342),
                    geschrieben: Some(38 * tb),
                    gelesen: Some(51 * tb),
                    stromausfaelle: Some(27),
                    lesefehler: Some(0),
                    ..Default::default()
                }),
                tempo: Some(Lesetempo { am_stueck: 2_840_000_000, zugriff: Some(92) }),
            },
            Laufwerk {
                nummer: 1,
                name: "Beispiel HDD 2000".into(),
                art: Art::Festplatte,
                anschluss: "SATA".into(),
                usb: false,
                virtuell: false,
                bytes: 2 * tb,
                firmware: "CC26".into(),
                windows_urteil: Some(0),
                gesundheit: Some(Gesundheit {
                    temperatur: Some(36),
                    stunden: Some(31_870),
                    einschaltungen: Some(2954),
                    ersetzte_sektoren: Some(16),
                    wartende_sektoren: Some(8),
                    lesefehler: Some(0),
                    kabelfehler: Some(0),
                    attribute: [
                        (1, 114, 99, 6, 78_120_344),
                        (5, 100, 100, 10, 16),
                        (9, 64, 64, 0, 31_870),
                        (12, 98, 98, 20, 2954),
                        (187, 100, 100, 0, 0),
                        (194, 36, 49, 0, 36),
                        (197, 100, 100, 0, 8),
                        (199, 200, 200, 0, 0),
                    ]
                    .map(attribut)
                    .to_vec(),
                    ..Default::default()
                }),
                tempo: Some(Lesetempo { am_stueck: 148_000_000, zugriff: Some(13_900) }),
            },
        ],
        partitionen: vec![
            Partition { buchstabe: "C:".into(), dateisystem: "NTFS".into(), bytes: 930 * gib, frei: 342 * gib, system: true, laufwerk: Some(0) },
            Partition { buchstabe: "D:".into(), dateisystem: "NTFS".into(), bytes: 1863 * gib, frei: 611 * gib, system: false, laufwerk: Some(1) },
        ],
        autostart: vec![
            start("Musikprogramm", r"%USERPROFILE%\AppData\Local\Musik\musik.exe --klein", false, true),
            start("SecurityHealth", r"%windir%\system32\SecurityHealthSystray.exe", true, true),
            start("Spieleladen", r#""C:\Program Files\Spieleladen\laden.exe" -silent"#, false, true),
            start("Druckerhilfe", r#""C:\Program Files\Drucker\hilfe.exe""#, true, false),
        ],
        geraete: Vec::new(),
        treiber: vec![
            treiber("AMD SMBus", "Advanced Micro Devices, Inc", "5.12.0.44", 460),
            treiber("NVIDIA GeForce RTX 3060", "NVIDIA", "32.0.15.9144", 20),
            treiber("Realtek PCIe GbE Family Controller", "Realtek", "10.77.1130.2025", 380),
        ],
        sicherheit: Sicherheit {
            virenschutz: vec![Virenschutz { name: "Windows Defender".into(), aktiv: true, aktuell: true }],
            secure_boot: Some(true),
            benutzerkontensteuerung: Some(true),
            letztes_update: Some(zeit - 6 * TAG),
            ..Default::default()
        },
        ereignisse: vec![
            Ereignis { art: EreignisArt::HartAus, anzahl: 2, zuletzt: Some(zeit - 9 * TAG) },
            Ereignis { art: EreignisArt::Grafiktreiber, anzahl: 1, zuletzt: Some(zeit - 12 * TAG) },
        ],
        abstuerze: vec![("spiel.exe".into(), 3)],
        speicher: vec![("browser.exe".into(), 2 * gib), ("spiel.exe".into(), gib + gib / 2), ("musik.exe".into(), gib / 3)],
        ..Default::default()
    }
}
