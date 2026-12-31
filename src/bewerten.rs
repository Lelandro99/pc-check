//! Macht aus Messwerten verständliche Befunde.

use crate::ratgeber::{self as rat, Rat};
use crate::text::{mal, mehrzahl, menge, platz, tausender};
use crate::unterstuetzung;
use crate::werte::*;
use crate::zeit::{self, TAG};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Stufe {
    Gut,
    Tipp,
    Warnung,
    Kritisch,
}

/// Die Teile des Berichts, in der Reihenfolge der Kacheln.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bereich {
    Prozessor,
    Grafik,
    Speicher,
    Laufwerke,
    Platz,
    Abstuerze,
    Windows,
    Sicherheit,
    Autostart,
    Treiber,
    Netzwerk,
    Akku,
}

#[derive(Clone)]
pub struct Befund {
    pub stufe: Stufe,
    pub bereich: Bereich,
    pub titel: String,
    /// Was ist los?
    pub text: String,
    /// Erklärung und Lösung. Fehlt nur bei Befunden, die in Ordnung sind.
    pub rat: Option<&'static Rat>,
    pub laufwerk: Option<u32>,
}

impl std::fmt::Debug for Befund {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} {:?}: {}", self.stufe, self.bereich, self.titel)
    }
}

use Stufe::*;

fn befund(stufe: Stufe, bereich: Bereich, titel: impl Into<String>, text: impl Into<String>, rat: &'static Rat) -> Befund {
    Befund { stufe, bereich, titel: titel.into(), text: text.into(), rat: Some(rat), laufwerk: None }
}

fn gut(bereich: Bereich, titel: impl Into<String>, text: impl Into<String>) -> Befund {
    Befund { stufe: Gut, bereich, titel: titel.into(), text: text.into(), rat: None, laufwerk: None }
}

/// Alle Befunde, die dringendsten zuerst.
pub fn alles(w: &Werte) -> Vec<Befund> {
    let mut b = Vec::new();
    for l in &w.laufwerke {
        b.extend(laufwerk(l, w.ohne_rechte).into_iter().map(|f| Befund { laufwerk: Some(l.nummer), ..f }));
    }
    prozessor(w, &mut b);
    speicher(w, &mut b);
    grafik(w, &mut b);
    sicherheit(w, &mut b);
    windows(w, &mut b);
    abstuerze(w, &mut b);
    speicherplatz(w, &mut b);
    rest(w, &mut b);
    akku(w, &mut b);
    b.sort_by_key(|f| std::cmp::Reverse(f.stufe));
    b
}

/// Erklärt, warum ein Laufwerk keine Gesundheitswerte hat.
pub fn warum_unbekannt(l: &Laufwerk, ohne_rechte: bool) -> &'static str {
    if l.usb {
        "USB-Gehäuse und Speicherkarten geben Gesundheitswerte meist nicht weiter."
    } else if l.virtuell {
        "Das ist ein virtuelles Laufwerk, es hat keine eigenen Gesundheitswerte."
    } else if ohne_rechte {
        "Dafür verlangt Windows Administratorrechte. Starte PC-Control noch einmal und bestätige die Abfrage."
    } else {
        "Das Laufwerk gibt keine Werte heraus. Das kommt zum Beispiel bei RAID vor."
    }
}

fn laufwerk(l: &Laufwerk, ohne_rechte: bool) -> Vec<Befund> {
    let mut b = Vec::new();
    let name = &l.name;
    let ssd = l.art == Art::Ssd;
    let g = l.gesundheit.clone().unwrap_or_default();
    let reserve_leer = g.reserve.zip(g.reserve_grenze).is_some_and(|(r, grenze)| r < grenze);
    // Bit 1 meldet nur die Temperatur, alle anderen einen Schaden.
    if g.ausfall_gemeldet || reserve_leer || g.warnbits & !0b10 != 0 || l.windows_urteil == Some(2) {
        let text = "Sichere sofort alle wichtigen Daten auf ein anderes Laufwerk und tausche dieses danach aus.";
        b.push(befund(Kritisch, Bereich::Laufwerke, format!("{name} kündigt einen Ausfall an"), text, &rat::AUSFALL));
    } else if l.windows_urteil == Some(1) {
        let text = "Windows stuft den Zustand des Laufwerks als auffällig ein.";
        b.push(befund(Warnung, Bereich::Laufwerke, format!("Windows warnt vor {name}"), text, &rat::DATEN_SICHERN));
    }
    if let Some(v) = g.verbraucht.filter(|v| *v >= 80) {
        let (stufe, text) = if v >= 100 {
            (
                Warnung,
                "Die vom Hersteller zugesagte Schreibmenge ist erreicht. Viele SSDs laufen noch lange weiter, plane trotzdem einen Ersatz ein und sichere regelmäßig.",
            )
        } else {
            (Tipp, "Die SSD läuft normal, aber ein Ersatz rückt näher. Sichere regelmäßig.")
        };
        b.push(befund(stufe, Bereich::Laufwerke, format!("{name} ist zu {v} % abgenutzt"), text, &rat::ABGENUTZT));
    }
    if let Some(n) = g.lesefehler.filter(|n| *n > 0) {
        let titel = format!("{name}: {}", mehrzahl(n, "Fehler beim Lesen", "Fehler beim Lesen"));
        b.push(befund(Warnung, Bereich::Laufwerke, titel, "Daten ließen sich nicht mehr fehlerfrei lesen.", &rat::DATEN_SICHERN));
    }
    if let Some(n) = g.wartende_sektoren.filter(|n| *n > 0) {
        let titel = format!("{name}: {} nicht lesbar", mehrzahl(n, "Stelle", "Stellen"));
        let stufe = if ssd { Tipp } else { Warnung };
        b.push(befund(stufe, Bereich::Laufwerke, titel, "Das Laufwerk konnte diese Stellen nicht lesen und will sie ersetzen.", &rat::DATEN_SICHERN));
    }
    if let Some(n) = g.ersetzte_sektoren.filter(|n| *n > 0) {
        let titel = format!("{name}: {} ersetzt", mehrzahl(n, "defekte Stelle", "defekte Stellen"));
        let (stufe, text) = if ssd {
            (Tipp, "Einzelne Ausfälle fängt eine SSD mit ihrer Reserve auf. Wichtig ist nur, ob die Zahl schnell steigt.")
        } else {
            (Warnung, "Die Festplatte hat defekte Stellen durch Reserve ersetzt. Das kündigt oft einen Ausfall an.")
        };
        b.push(befund(stufe, Bereich::Laufwerke, titel, text, &rat::DATEN_SICHERN));
    }
    if let Some(n) = g.kabelfehler.filter(|n| *n >= 10) {
        let titel = format!("{name}: {} Übertragungsfehler", tausender(n));
        b.push(befund(Tipp, Bereich::Laufwerke, titel, "Meist ist das SATA-Kabel locker oder defekt. Der Zähler geht nie zurück.", &rat::KABEL));
    }
    if let Some(grad) = g.temperatur {
        let (tipp, warnung) = match (l.anschluss.as_str(), ssd) {
            ("NVMe", _) => (70, g.temperatur_grenze.unwrap_or(80).min(85)),
            (_, true) => (60, 70),
            _ => (50, 60),
        };
        if grad >= warnung || g.warnbits & 0b10 != 0 {
            let text = "Das ist mehr, als dem Laufwerk guttut.";
            b.push(befund(Warnung, Bereich::Laufwerke, format!("{name} ist mit {grad} °C zu heiß"), text, &rat::LAUFWERK_HEISS));
        } else if grad >= tipp {
            let titel = format!("{name} ist mit {grad} °C recht warm");
            b.push(befund(Tipp, Bereich::Laufwerke, titel, "Noch im erlaubten Bereich.", &rat::LAUFWERK_HEISS));
        }
    }
    if let Some(t) = l.tempo {
        // Vorsichtige Untergrenzen: auch günstige Laufwerke dieser Bauart schaffen mehr.
        let grenze = match (l.anschluss.as_str(), l.art) {
            ("NVMe", _) => Some(800),
            ("SATA", Art::Ssd) => Some(250),
            (_, Art::Festplatte) if !l.usb => Some(50),
            _ => None,
        };
        let mb = t.am_stueck / 1_000_000;
        let traege = l.art == Art::Ssd && !l.usb && !l.virtuell && t.zugriff.is_some_and(|z| z > 2000);
        if !l.virtuell && (grenze.is_some_and(|g| mb < g) || traege) {
            let zugriff = t.zugriff.map(|z| format!(", im Mittel {} µs je zufälligem Zugriff", tausender(z))).unwrap_or_default();
            let text = format!("Gemessen: {} MB/s beim Lesen am Stück{zugriff}.", tausender(mb));
            b.push(befund(Tipp, Bereich::Laufwerke, format!("{name} liest ungewöhnlich langsam"), text, &rat::LANGSAM));
        }
    }
    if l.offen() {
        let titel = format!("{name}: Gesundheit nicht geprüft");
        b.push(befund(Tipp, Bereich::Laufwerke, titel, warum_unbekannt(l, ohne_rechte), &rat::NICHT_GEPRUEFT));
    }
    if b.is_empty() && l.gesundheit.is_some() {
        let mut werte = Vec::new();
        werte.extend(g.verbraucht.map(|v| format!("{v} % abgenutzt")));
        werte.extend(g.geschrieben.map(|m| format!("{} geschrieben", menge(m))));
        werte.extend(g.temperatur.map(|t| format!("{t} °C")));
        b.push(gut(Bereich::Laufwerke, format!("{name} ist gesund"), werte.join(", ")));
    }
    b
}

fn prozessor(w: &Werte, b: &mut Vec<Befund>) {
    use Bereich::Prozessor as P;
    if let Some(t) = &w.prozessortest {
        if t.fehler > 0 {
            let titel = format!("Rechenfehler beim Belastungstest: {}", tausender(t.fehler));
            let text = "Der Prozessor lieferte falsche Ergebnisse. Er oder der Arbeitsspeicher arbeitet nicht stabil.";
            b.push(befund(Kritisch, P, titel, text, &rat::RECHENFEHLER));
        }
        if t.abgebrochen {
            let text = "PC-Control hat die Belastungstests abgebrochen, damit nichts Schaden nimmt.";
            b.push(befund(Kritisch, P, "Der Prozessor wurde kritisch heiß", text, &rat::ZU_HEISS));
        } else if let Waerme::Gemessen { hoechst, .. } = t.waerme
            && hoechst >= 95
        {
            let titel = format!("Der Prozessor wird {hoechst} °C heiß");
            b.push(befund(Warnung, P, titel, "Das ist an der Grenze, ab der Prozessoren bremsen.", &rat::ZU_HEISS));
        }
        let faellt = t.leistung_anfang.zip(t.leistung_ende).is_some_and(|(a, e)| e * 100 < a * 85);
        if t.passiv_grenze.is_some_and(|g| g < 100) {
            let text = format!("Windows hat den Prozessor während des Tests wegen der Temperatur auf {} % begrenzt.", t.passiv_grenze.unwrap_or(0));
            b.push(befund(Warnung, P, "Der Prozessor wird wegen Hitze gebremst", text, &rat::DROSSELUNG));
        } else if faellt {
            let (a, e) = (t.leistung_anfang.unwrap_or(0), t.leistung_ende.unwrap_or(0));
            let text = format!("Unter Last fiel die Leistung von {a} % auf {e} % des Grundtakts.");
            b.push(befund(Warnung, P, "Der Prozessor drosselt unter Last", text, &rat::DROSSELUNG));
        } else if let Some(l) = t.leistung_ende.filter(|l| *l < 90) {
            let text = format!("Mit allen Kernen erreichte er nur {l} % seines Grundtakts.");
            b.push(befund(Warnung, P, "Der Prozessor bleibt unter seinem Grundtakt", text, &rat::DROSSELUNG));
        } else if t.leistung_ende.is_none() && t.tempo_ende * 100 < t.tempo_anfang * 75 {
            let text = "Gegen Ende des Tests rechnete er deutlich langsamer als am Anfang. Auch ein anderes Programm kann das verursacht haben.";
            b.push(befund(Tipp, P, "Das Rechentempo ließ unter Last nach", text, &rat::DROSSELUNG));
        }
        if t.fehler == 0 && !t.abgebrochen {
            b.push(gut(P, "Belastungstest ohne Rechenfehler", format!("{} Millionen Rechenschritte pro Sekunde mit {} Threads", tausender(t.alle), t.threads)));
        }
    }
    if let Some(h) = w.cpu.hoechstzustand.filter(|h| *h < 100) {
        let text = "Dadurch erreicht der Prozessor seinen vollen Takt nicht.";
        b.push(befund(Warnung, P, format!("Der Energiesparplan begrenzt den Prozessor auf {h} %"), text, &rat::PLAN_GRENZE));
    }
    if w.system.energiesparplan {
        let text = "Der Prozessor bleibt dadurch langsamer.";
        b.push(befund(Tipp, P, "Windows läuft im Energiesparmodus", text, &rat::SPARPLAN));
    }
    if let Some(m) = w.cpu.microcode.filter(|_| betroffen_von_vmin(w)) {
        if m < 0x12B {
            let text = format!("Installiert ist Microcode 0x{m:X}. Intel nennt 0x12B als Stand mit der Korrektur.");
            b.push(befund(Warnung, P, "Dem BIOS fehlt eine wichtige Korrektur von Intel", text, &rat::MICROCODE));
        } else {
            b.push(gut(P, "Microcode enthält Intels Korrektur", format!("0x{m:X}. Neuere BIOS-Stände bringen 0x12F mit.")));
        }
    }
}

/// Core der 13. und 14. Generation für den Desktop mit der CPUID 0xB0671, die
/// Intel selbst für die betroffenen Prozessoren nennt. Notebooks sind laut Intel
/// nicht betroffen, tragen aber zum Teil dieselbe Kennung.
/// Quellen:
/// <https://community.intel.com/t5/Processors/Advise-for-New-CPU-Purchase-avoiding-any-stability-issues/m-p/1627800>
/// <https://community.intel.com/t5/Processors/Intel-Core-13th-and-14th-Gen-Desktop-Instability-Root-Cause/td-p/1633442>
fn betroffen_von_vmin(w: &Werte) -> bool {
    let name = &w.cpu.name;
    // Endungen wie H, HX, HK, U und P stehen bei Intel für Notebook-Prozessoren.
    let mobil = name.split_whitespace().filter_map(|wort| wort.split_once('-')).any(|(_, nummer)| {
        let endung = nummer.trim_start_matches(|c: char| c.is_ascii_digit());
        endung.starts_with('H') || endung == "U" || endung == "P"
    });
    w.cpu.kennung == 0x000B_0671 && w.akku.is_none() && name.contains("Intel") && name.contains("Core") && !mobil
}

fn speicher(w: &Werte, b: &mut Vec<Befund>) {
    use Bereich::Speicher as S;
    if let Some(t) = &w.speichertest {
        if t.fehler > 0 {
            let titel = format!("Fehler im Arbeitsspeicher: {}", mehrzahl(t.fehler, "Stelle", "Stellen"));
            let text = "Beim Zurücklesen stimmten Werte nicht mit den geschriebenen überein.";
            b.push(befund(Kritisch, S, titel, text, &rat::MUSTERFEHLER));
        } else {
            b.push(gut(S, "Mustertest ohne Fehler", format!("{} geprüft", platz(t.geprueft))));
        }
    }
    let langsam = w.ram.riegel.iter().filter_map(|r| Some((r.takt, nenntakt(&r.typ)?))).find(|(ist, soll)| *ist > 0 && ist + 100 < *soll);
    if let Some((ist, soll)) = langsam {
        let titel = format!("Arbeitsspeicher läuft mit {ist} statt {soll} MT/s");
        b.push(befund(Tipp, S, titel, "Laut Typenbezeichnung wurden die Riegel für mehr Takt verkauft.", &rat::XMP));
    }
    if w.ram.riegel.len() == 1 && w.ram.steckplaetze.is_some_and(|s| s >= 2) {
        let text = "Der Prozessor greift dadurch nur über einen Kanal auf den Speicher zu.";
        b.push(befund(Tipp, S, "Nur ein Speicherriegel steckt im PC", text, &rat::EIN_RIEGEL));
    }
    if let Some(frei) = (w.ram.frei * 100).checked_div(w.ram.gesamt) {
        let belegt = 100 - frei.min(100);
        if w.ram.gesamt < 7 << 30 {
            let titel = format!("Nur {} Arbeitsspeicher", platz(w.ram.gesamt));
            b.push(befund(Tipp, S, titel, "Für Browser und Spiele sind heute 16 GB sinnvoll.", &rat::WENIG_RAM));
        } else if belegt >= 90 {
            let titel = format!("Arbeitsspeicher ist zu {belegt} % belegt");
            b.push(befund(Tipp, S, titel, "Gemessen beim Start von PC-Control.", &rat::RAM_BELEGT));
        }
    }
}

fn grafik(w: &Werte, b: &mut Vec<Befund>) {
    use Bereich::Grafik as G;
    for g in &w.grafik {
        let name = &g.name;
        let test = g.test.as_ref();
        let n = &g.nvidia;
        if let Some(t) = test {
            if t.fehler > 0 || t.zurueckgesetzt {
                let text = if t.zurueckgesetzt {
                    "Windows musste den Treiber während des Tests zurücksetzen.".to_string()
                } else {
                    format!("{} beim Nachrechnen.", mehrzahl(t.fehler, "falsches Ergebnis", "falsche Ergebnisse"))
                };
                b.push(befund(Kritisch, G, format!("{name} rechnet nicht stabil"), text, &rat::GRAFIK_FEHLER));
            } else if let Some(p) = &t.problem {
                b.push(befund(Tipp, G, format!("{name}: Rechentest nicht möglich"), p.clone(), &rat::GRAFIKTEST_PROBLEM));
            } else if !t.abgebrochen {
                b.push(gut(
                    G,
                    format!("{name}: Rechentest ohne Fehler"),
                    format!("{} Milliarden Rechenschritte pro Sekunde", tausender(t.tempo.round() as u64)),
                ));
            }
        }
        if test.is_some_and(|t| t.abgebrochen) {
            let text = "PC-Control hat den Test abgebrochen, damit nichts Schaden nimmt.";
            b.push(befund(Kritisch, G, format!("{name} wurde kritisch heiß"), text, &rat::GRAFIK_HEISS));
        } else if let Some(t) = g.temperatur.filter(|t| *t >= 85) {
            b.push(befund(Warnung, G, format!("Grafikkarte ist mit {t} °C sehr heiß"), name.clone(), &rat::GRAFIK_HEISS));
        }
        // Drosselgründe zählen nur, wenn sie unter Last gemessen wurden.
        if let Some(d) = n.drosselung.filter(|_| test.is_some_and(|t| t.problem.is_none())) {
            if d & (0x8 | 0x40) != 0 {
                let text = "Die Karte meldete unter Last eine Notbremse wegen Hitze oder Strom.";
                b.push(befund(Warnung, G, format!("{name} wird hart gedrosselt"), text, &rat::DROSSELUNG));
            } else if d & 0x20 != 0 {
                let text = "Die Karte senkte unter Last den Takt, um ihre Zieltemperatur zu halten.";
                b.push(befund(Tipp, G, format!("{name} bremst wegen der Temperatur"), text, &rat::GRAFIK_HEISS));
            }
            if d & 0x80 != 0 {
                b.push(befund(Warnung, G, format!("{name} bremst wegen der Stromversorgung"), "Signal an die Karte unter Last.", &rat::GRAFIK_STROM));
            }
        }
        if let Some(f) = n.speicherfehler.filter(|f| *f > 0) {
            let titel = format!("{name}: {} im Grafikspeicher", mehrzahl(f, "Fehler", "Fehler"));
            b.push(befund(Warnung, G, titel, "Nicht korrigierbare Fehler seit dem letzten Start.", &rat::GRAFIK_FEHLER));
        }
        if let Some((ist, moeglich)) = g.leitungen.filter(|(ist, moeglich)| ist < moeglich) {
            let titel = format!("Grafikkarte nutzt {ist} von {moeglich} PCIe-Leitungen");
            b.push(befund(Tipp, G, titel, name.clone(), &rat::PCIE));
        }
        // Im Leerlauf senken Karten die Generation zum Stromsparen, deshalb nur unter Last.
        if let Some((ist, moeglich)) = n.generation.filter(|(i, m)| i < m && test.is_some() && n.auslastung.is_some_and(|a| a >= 50)) {
            let titel = format!("Grafikkarte läuft mit PCIe {ist}.0 statt {moeglich}.0");
            b.push(befund(
                Tipp,
                G,
                titel,
                format!("Die Verbindung zur {name} läuft unter Last mit einer älteren PCIe-Generation, als möglich ist."),
                &rat::PCIE,
            ));
        }
        if let Some(d) = g.treiber_datum.filter(|d| w.zeit - d > 365 * TAG) {
            let text = format!("{name}, Treiber vom {}.", zeit::datum(d));
            b.push(befund(Tipp, G, "Grafiktreiber ist über ein Jahr alt", text, &rat::TREIBER_ALT));
        }
    }
    for m in w.bildschirme.iter().filter(|m| m.hertz + 10 < m.hertz_moeglich) {
        let titel = format!("Ein Bildschirm läuft mit {} statt {} Hz", m.hertz, m.hertz_moeglich);
        b.push(befund(Tipp, G, titel, "Eingestellt ist eine niedrigere Bildrate, als der Bildschirm kann. Bewegungen könnten flüssiger sein.", &rat::HERTZ));
    }
}

fn sicherheit(w: &Werte, b: &mut Vec<Befund>) {
    use Bereich::Sicherheit as S;
    let s = &w.sicherheit;
    match s.virenschutz.iter().find(|v| v.aktiv) {
        Some(v) if v.aktuell => b.push(gut(S, "Virenschutz ist an und aktuell", v.name.clone())),
        Some(v) => {
            b.push(befund(Warnung, S, "Virenschutz ist veraltet", format!("{} braucht neue Erkennungsdaten.", v.name), &rat::VIRUS_ALT));
        }
        None if !s.virenschutz.is_empty() => {
            b.push(befund(Kritisch, S, "Kein Virenschutz ist an", "Keines der angemeldeten Programme schützt gerade.", &rat::VIRUS_AUS));
        }
        None => {}
    }
    if let Some(name) = &s.firewall_fremd {
        b.push(gut(S, "Firewall ist an", name.clone()));
    } else if s.firewall_aus.is_empty() {
        b.push(gut(S, "Firewall ist an", ""));
    } else {
        let text = format!("Betroffen: {}.", s.firewall_aus.join(" und "));
        b.push(befund(Warnung, S, "Windows-Firewall ist aus", text, &rat::FIREWALL));
    }
    if s.benutzerkontensteuerung == Some(false) {
        b.push(befund(Warnung, S, "Benutzerkontensteuerung ist aus", "Programme bekommen ohne Nachfrage volle Rechte.", &rat::UAC));
    }
    match s.secure_boot {
        Some(true) => b.push(gut(S, "Secure Boot ist an", "")),
        Some(false) => b.push(befund(Tipp, S, "Secure Boot ist aus", "Manche Spiele verlangen es.", &rat::SECURE_BOOT)),
        None => {}
    }
    match w.system.tpm {
        Tpm::Fassung(v) if v >= 2 => b.push(gut(S, "TPM 2.0 ist vorhanden", "")),
        Tpm::Fassung(_) => b.push(befund(Tipp, S, "Nur TPM 1.2", "Windows 11 verlangt TPM 2.0.", &rat::TPM)),
        Tpm::Fehlt => b.push(befund(Tipp, S, "Kein TPM aktiv", "Windows meldet keinen Sicherheitsbaustein.", &rat::TPM)),
        Tpm::Unbekannt => {}
    }
}

/// Build-Nummer ohne den Stand dahinter.
pub fn build(w: &Werte) -> Option<u32> {
    w.system.build.split('.').next()?.parse().ok()
}

/// Letzter Tag mit Updates für diese Windows-Fassung.
pub fn windows_ende(w: &Werte) -> Option<i64> {
    let tag = unterstuetzung::ende(build(w)?, &w.system.edition)?;
    zeit::aus_iso(&format!("{tag}T12:00:00"))
}

fn windows(w: &Werte, b: &mut Vec<Befund>) {
    use Bereich::Windows as W;
    let s = &w.sicherheit;
    if let Some(ende) = windows_ende(w) {
        let tag = zeit::datum(ende);
        if w.zeit > ende + TAG / 2 {
            let mut text = format!("Die Updates für diese Fassung endeten am {tag}.");
            if build(w) == Some(19045) {
                text += " Mit dem ESU-Programm kann der PC trotzdem noch Sicherheitsupdates bekommen, das sieht PC-Control nicht.";
            }
            b.push(befund(Warnung, W, "Diese Windows-Fassung ist ausgelaufen", text, &rat::WINDOWS_ENDE));
        } else if ende - w.zeit < 180 * TAG {
            let text = format!("Updates gibt es bis zum {tag}.");
            b.push(befund(Tipp, W, "Diese Windows-Fassung läuft bald aus", text, &rat::WINDOWS_BALD));
        } else {
            b.push(gut(W, "Windows wird unterstützt", format!("Updates bis {tag}")));
        }
    }
    if let Some(z) = s.letztes_update {
        let tage = (w.zeit - z) / TAG;
        if tage > 60 {
            let titel = format!("Letztes Windows-Update vor {tage} Tagen");
            b.push(befund(Warnung, W, titel, "Üblich ist mindestens ein Update im Monat.", &rat::UPDATES_ALT));
        } else {
            b.push(gut(W, "Windows bekommt Updates", format!("zuletzt am {}", zeit::datum(z))));
        }
    }
    if s.neustart_noetig {
        b.push(befund(Tipp, W, "Ein Update wartet auf einen Neustart", "Windows hat den Neustart vorgemerkt.", &rat::NEUSTART));
    }
    if let Some(d) = w.system.bios_datum.filter(|d| w.zeit - d > 3 * 365 * TAG) {
        let text = format!("Version {} vom {}.", w.system.bios, zeit::datum(d));
        b.push(befund(Tipp, W, "Das BIOS ist über drei Jahre alt", text, &rat::BIOS_ALT));
    }
    let start = w.system.startdauer.filter(|z| *z > 90_000);
    let bios = w.system.bios_zeit.filter(|z| *z > 30_000);
    if let Some(z) = start {
        let text = format!("Der letzte Start von Windows dauerte {} Sekunden.", z / 1000);
        b.push(befund(Tipp, W, "Windows startet langsam", text, &rat::START_LANGSAM));
    } else if let Some(z) = bios {
        let text = format!("Beim letzten Start vergingen {} Sekunden, bevor Windows überhaupt begann.", z / 1000);
        b.push(befund(Tipp, W, "Das BIOS braucht lange beim Start", text, &rat::START_LANGSAM));
    }
    if let Some(start) = w.system.gestartet {
        let tage = (w.zeit - start) / TAG;
        if tage >= 14 {
            let titel = format!("Der PC läuft seit {tage} Tagen ohne Neustart");
            b.push(befund(Tipp, W, titel, "„Herunterfahren“ zählt wegen des Schnellstarts nicht.", &rat::LAUFZEIT));
        }
    }
}

fn was_geschah(a: EreignisArt) -> &'static str {
    use EreignisArt::*;
    match a {
        Bluescreen => "Windows hat mit blauem Bildschirm angehalten und neu gestartet.",
        HartAus => "Windows fand beim Start keinen ordentlichen Abschluss der letzten Sitzung.",
        Laufwerksfehler => "Zugriffe auf ein Laufwerk schlugen fehl.",
        Dateisystem => "Windows fand Widersprüche in der Verwaltung der Dateien.",
        Hardwarefehler => "Die Hardware hat Windows einen Fehler gemeldet.",
        Grafiktreiber => "Die Grafikkarte antwortete nicht mehr und Windows hat ihren Treiber neu gestartet.",
        Grafikfehler => "Der Grafiktreiber hat Fehler ins Protokoll von Windows geschrieben.",
        FehlerKern => "Ein Kern des Prozessors hat einen Fehler gemeldet.",
        FehlerCache => "Der schnelle Zwischenspeicher im Prozessor hat einen Fehler gemeldet.",
        FehlerSpeicher => "Beim Zugriff auf den Arbeitsspeicher wurde ein Fehler gemeldet.",
        FehlerPcie => "Auf der Verbindung zu einer Karte oder SSD wurden Daten fehlerhaft übertragen.",
        TaktBegrenzt => "Windows hat festgehalten, dass das BIOS den Prozessor bremst.",
        UpdateFehler => "Die Installation von Updates brach ab.",
    }
}

fn abstuerze(w: &Werte, b: &mut Vec<Befund>) {
    use EreignisArt::*;
    for e in &w.ereignisse {
        let n = e.anzahl;
        let zuletzt = e.zuletzt.map(|z| format!("Zuletzt am {} um {}. ", zeit::datum(z), zeit::uhrzeit(z))).unwrap_or_default();
        let ab = |grenze: u32| if n >= grenze { Warnung } else { Tipp };
        let viele = |eins: &str, viele: &str| mehrzahl(n.into(), eins, viele);
        let (stufe, bereich, titel, r) = match e.art {
            Bluescreen => (Warnung, Bereich::Abstuerze, format!("Windows ist {} abgestürzt", mal(n)), &rat::BLUESCREEN),
            HartAus => (ab(3), Bereich::Abstuerze, format!("Der PC ging {} aus, ohne herunterzufahren", mal(n)), &rat::HART_AUS),
            Laufwerksfehler => (Warnung, Bereich::Laufwerke, format!("Windows meldet {}", viele("Laufwerksfehler", "Laufwerksfehler")), &rat::LAUFWERKSFEHLER),
            Dateisystem => (Warnung, Bereich::Laufwerke, "Das Dateisystem war beschädigt".into(), &rat::DATEISYSTEM),
            Hardwarefehler => (Warnung, Bereich::Abstuerze, format!("Windows meldet {}", viele("Hardwarefehler", "Hardwarefehler")), &rat::HARDWAREFEHLER),
            Grafiktreiber => (ab(3), Bereich::Grafik, format!("Der Grafiktreiber ist {} hängen geblieben", mal(n)), &rat::GRAFIK_FEHLER),
            Grafikfehler => (ab(3), Bereich::Grafik, format!("Der Grafiktreiber meldet {}", viele("Fehler", "Fehler")), &rat::GRAFIK_FEHLER),
            FehlerKern => {
                (if n >= 3 { Kritisch } else { Warnung }, Bereich::Prozessor, format!("Hardwarefehler im Prozessorkern, {}", mal(n)), &rat::WHEA_KERN)
            }
            FehlerCache => (
                if n >= 3 { Kritisch } else { Warnung },
                Bereich::Prozessor,
                format!("Hardwarefehler im Zwischenspeicher des Prozessors, {}", mal(n)),
                &rat::WHEA_KERN,
            ),
            FehlerSpeicher => (Warnung, Bereich::Speicher, format!("Gemeldeter Speicherfehler, {}", mal(n)), &rat::WHEA_SPEICHER),
            FehlerPcie => (ab(50), Bereich::Abstuerze, format!("PCIe-Übertragungsfehler, {}", mal(n)), &rat::WHEA_PCIE),
            TaktBegrenzt => (ab(10), Bereich::Prozessor, format!("Das BIOS hat den Takt {} begrenzt", mal(n)), &rat::TAKT_FIRMWARE),
            UpdateFehler if n < 3 => continue,
            UpdateFehler => (Tipp, Bereich::Windows, format!("Windows-Updates schlugen {} fehl", mal(n)), &rat::UPDATE_FEHLER),
        };
        let text = format!("{} {zuletzt}Gezählt sind die letzten 30 Tage.", was_geschah(e.art));
        b.push(befund(stufe, bereich, titel, text, r));
    }
    if !w.luecken.iter().any(|l| l == "Ereignisanzeige") && !w.ereignisse.iter().any(|e| e.art == Bluescreen) {
        b.push(gut(Bereich::Abstuerze, "Kein Bluescreen in den letzten 30 Tagen", ""));
    }
    for (name, n) in w.abstuerze.iter().filter(|a| a.1 >= 5) {
        let titel = format!("{name} ist {} abgestürzt", mal(*n));
        b.push(befund(Tipp, Bereich::Abstuerze, titel, "In den letzten 30 Tagen.", &rat::PROGRAMM));
    }
}

fn speicherplatz(w: &Werte, b: &mut Vec<Befund>) {
    for p in w.partitionen.iter().filter(|p| p.bytes > 0) {
        let prozent = p.frei * 100 / p.bytes;
        let titel = format!("{} ist fast voll", p.buchstabe);
        let text = format!("Frei sind noch {} von {}.", platz(p.frei), platz(p.bytes));
        let stufe = if p.system && (prozent < 5 || p.frei < 10 << 30) {
            Some(Warnung)
        } else if (p.system && prozent < 12) || (!p.system && prozent < 5) {
            Some(Tipp)
        } else {
            None
        };
        match stufe {
            Some(s) => b.push(befund(s, Bereich::Platz, titel, text, &rat::VOLL)),
            None => b.push(gut(Bereich::Platz, format!("{} hat genug Platz", p.buchstabe), text)),
        }
        let platte = w.laufwerke.iter().find(|l| Some(l.nummer) == p.laufwerk);
        if p.system && platte.is_some_and(|l| l.art == Art::Festplatte) {
            let text = "Eine SSD ist hier die Aufrüstung, die man am deutlichsten merkt.";
            b.push(befund(Tipp, Bereich::Laufwerke, "Windows liegt auf einer Festplatte", text, &rat::FESTPLATTE));
        }
    }
    if w.sicherheit.trim_aus && w.laufwerke.iter().any(|l| l.art == Art::Ssd) {
        let text = "Windows teilt den SSDs nicht mit, welche Blöcke frei sind.";
        b.push(befund(Warnung, Bereich::Laufwerke, "TRIM ist abgeschaltet", text, &rat::TRIM));
    }
}

/// Liest aus der Typenbezeichnung, für welchen Takt der Riegel verkauft wurde.
pub fn nenntakt(typ: &str) -> Option<u32> {
    let z: Vec<char> = typ.to_uppercase().chars().collect();
    // G.Skill schreibt bei DDR5 ein J statt des C: F5-6000J3038F16G.
    let ddr5 = typ.strip_prefix("F5-").and_then(|t| t.split_once('J')).and_then(|(takt, _)| takt.parse().ok());
    if ddr5.is_some_and(|t| (4800..=9000).contains(&t)) {
        return ddr5;
    }
    for ende in (0..z.len().saturating_sub(1)).rev() {
        // Vor der Latenz (C16, C36 …) steht immer der Takt.
        if z[ende] != 'C' || !z[ende + 1].is_ascii_digit() {
            continue;
        }
        let start = z[..ende].iter().rposition(|c| !c.is_ascii_digit()).map_or(0, |n| n + 1);
        let ziffern: String = z[start..ende].iter().collect();
        let takt = match ziffern.len() {
            4 => ziffern.parse().ok()?,
            // Kingston und Crucial kürzen ab: KF432C16 und BL8G32C16 heißen 3200.
            2 | 3 => ziffern[ziffern.len() - 2..].parse::<u32>().ok()? * 100,
            _ => continue,
        };
        if (2133..=9000).contains(&takt) {
            return Some(takt);
        }
    }
    None
}

fn rest(w: &Werte, b: &mut Vec<Befund>) {
    for n in w.netz.iter().filter(|n| n.kabel && (1..=100_000_000).contains(&n.bit_pro_sekunde)) {
        let text = format!("{} könnte meist mehr.", n.name);
        b.push(befund(Tipp, Bereich::Netzwerk, "Netzwerkkabel schafft nur 100 Mbit/s", text, &rat::NETZ_LANGSAM));
    }
    // 22 heißt „absichtlich deaktiviert“, 45 „gerade nicht angeschlossen“.
    let kaputt: Vec<_> = w.geraete.iter().filter(|g| !matches!(g.code, 22 | 45)).collect();
    for g in &kaputt {
        let text = match g.code {
            28 => "Es fehlt ein Treiber.".to_string(),
            10 | 43 => format!("Das Gerät startet nicht (Code {}).", g.code),
            14 => "Das Gerät braucht einen Neustart des PCs.".to_string(),
            c => format!("Der Gerätemanager meldet Code {c}."),
        };
        b.push(befund(Warnung, Bereich::Treiber, format!("„{}“ funktioniert nicht", g.name), text, &rat::GERAET));
    }
    if kaputt.is_empty() && !w.luecken.iter().any(|l| l == "Gerätemanager") {
        b.push(gut(Bereich::Treiber, "Alle Geräte funktionieren", "keine Meldung im Gerätemanager"));
    }
    let aktiv = w.autostart.iter().filter(|a| a.aktiv).count();
    if aktiv > 10 {
        let titel = format!("{aktiv} Programme starten mit Windows");
        b.push(befund(Tipp, Bereich::Autostart, titel, "Weniger davon verkürzen den Start.", &rat::AUTOSTART));
    } else if !w.autostart.is_empty() {
        b.push(gut(Bereich::Autostart, "Autostart ist überschaubar", format!("{aktiv} aktiv")));
    }
    if !w.netz.is_empty() && !b.iter().any(|f| f.bereich == Bereich::Netzwerk) {
        b.push(gut(Bereich::Netzwerk, "Netzwerkverbindung ist unauffällig", ""));
    }
}

fn akku(w: &Werte, b: &mut Vec<Befund>) {
    let Some(prozent) = akku_prozent(w) else { return };
    let titel = format!("Akku fasst noch {prozent} % der ursprünglichen Ladung");
    b.push(match prozent {
        0..60 => befund(Warnung, Bereich::Akku, titel, "Er ist deutlich gealtert.", &rat::AKKU),
        60..80 => befund(Tipp, Bereich::Akku, titel, "Normale Alterung, die man schon merkt.", &rat::AKKU),
        _ => gut(Bereich::Akku, titel, ""),
    });
}

pub fn akku_prozent(w: &Werte) -> Option<u64> {
    let (neu, voll) = w.akku.as_ref().and_then(|a| a.neu_mwh.zip(a.voll_mwh))?;
    Some((voll.saturating_mul(100) / neu.max(1)).min(100))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ssd(g: Gesundheit) -> Laufwerk {
        Laufwerk { name: "SSD".into(), art: Art::Ssd, anschluss: "NVMe".into(), windows_urteil: Some(0), gesundheit: Some(g), ..Default::default() }
    }

    fn stufe(l: &Laufwerk) -> Stufe {
        laufwerk(l, false).iter().map(|b| b.stufe).max().unwrap()
    }

    #[test]
    fn laufwerke_werden_richtig_eingestuft() {
        let gesund = Gesundheit {
            verbraucht: Some(3),
            reserve: Some(100),
            reserve_grenze: Some(10),
            temperatur: Some(45),
            temperatur_grenze: Some(85),
            lesefehler: Some(0),
            ..Default::default()
        };
        assert_eq!(stufe(&ssd(gesund.clone())), Gut);
        assert_eq!(stufe(&ssd(Gesundheit { verbraucht: Some(85), ..gesund.clone() })), Tipp);
        assert_eq!(stufe(&ssd(Gesundheit { verbraucht: Some(120), ..gesund.clone() })), Warnung);
        assert_eq!(stufe(&ssd(Gesundheit { reserve: Some(5), ..gesund.clone() })), Kritisch);
        assert_eq!(stufe(&ssd(Gesundheit { warnbits: 0b100, ..gesund.clone() })), Kritisch);
        assert_eq!(stufe(&ssd(Gesundheit { warnbits: 0b10, ..gesund.clone() })), Warnung);
        assert_eq!(stufe(&ssd(Gesundheit { temperatur: Some(72), ..gesund.clone() })), Tipp);
        assert_eq!(stufe(&ssd(Gesundheit { temperatur: Some(85), ..gesund.clone() })), Warnung);
        assert_eq!(stufe(&ssd(Gesundheit { ausfall_gemeldet: true, ..gesund })), Kritisch);
    }

    #[test]
    fn unbekannte_gesundheit_gilt_nie_als_gesund() {
        let l = Laufwerk { name: "USB".into(), usb: true, ..Default::default() };
        assert!(laufwerk(&l, false).is_empty());
        assert!(laufwerk(&Laufwerk { usb: false, virtuell: true, ..l.clone() }, false).is_empty());
        assert_eq!(stufe(&Laufwerk { usb: false, ..l }), Tipp);
    }

    #[test]
    fn defekte_stellen_wiegen_bei_festplatten_schwerer() {
        let g = Gesundheit { ersetzte_sektoren: Some(8), ..Default::default() };
        let l = Laufwerk { art: Art::Festplatte, anschluss: "SATA".into(), ..ssd(g.clone()) };
        assert_eq!(stufe(&l), Warnung);
        assert_eq!(stufe(&ssd(g)), Tipp);
    }

    #[test]
    fn nenntakt_aus_der_typenbezeichnung() {
        let faelle = [
            ("CMK16GX4M2D3000C16", Some(3000)),
            ("F4-3600C16-8GVKC", Some(3600)),
            ("F5-6000J3038F16G", Some(6000)),
            ("F5-J", None),
            ("KF432C16BB/8", Some(3200)),
            ("KHX3200C16D4/8GX", Some(3200)),
            ("BL8G32C16U4B.8FE", Some(3200)),
            ("CMK32GX5M2B6000C36", Some(6000)),
            ("M378A1K43CB2-CTD", None),
            ("HMA81GU6CJR8N-VK", None),
            ("", None),
        ];
        for (typ, soll) in faelle {
            assert_eq!(nenntakt(typ), soll, "{typ}");
        }
    }

    #[test]
    fn leere_werte_machen_keinen_aerger() {
        let b = alles(&Werte::default());
        assert!(b.iter().all(|b| b.stufe == Gut), "{b:?}");
    }

    fn stufen(w: &Werte, bereich: Bereich) -> Vec<Stufe> {
        alles(w).iter().filter(|b| b.bereich == bereich && b.stufe > Gut).map(|b| b.stufe).collect()
    }

    fn mit_test(t: Prozessortest) -> Vec<Stufe> {
        stufen(&Werte { prozessortest: Some(t), ..Default::default() }, Bereich::Prozessor)
    }

    #[test]
    fn prozessortest_wird_bewertet() {
        let gut = Prozessortest { leistung_anfang: Some(120), leistung_ende: Some(118), tempo_anfang: 100, tempo_ende: 99, ..Default::default() };
        assert_eq!(mit_test(gut.clone()), []);
        assert_eq!(mit_test(Prozessortest::default()), []);
        assert_eq!(mit_test(Prozessortest { fehler: 1, ..gut.clone() }), [Kritisch]);
        assert_eq!(mit_test(Prozessortest { abgebrochen: true, ..gut.clone() }), [Kritisch]);
        assert_eq!(mit_test(Prozessortest { leistung_ende: Some(95), ..gut.clone() }), [Warnung]);
        assert_eq!(mit_test(Prozessortest { leistung_anfang: Some(80), leistung_ende: Some(78), ..gut.clone() }), [Warnung]);
        assert_eq!(mit_test(Prozessortest { passiv_grenze: Some(70), ..gut.clone() }), [Warnung]);
        assert_eq!(mit_test(Prozessortest { waerme: Waerme::Gemessen { ruhe: 50, hoechst: 97 }, ..gut.clone() }), [Warnung]);
        assert_eq!(mit_test(Prozessortest { waerme: Waerme::NichtMessbar("x".into()), ..gut.clone() }), []);
        assert_eq!(mit_test(Prozessortest { leistung_anfang: None, leistung_ende: None, tempo_ende: 50, ..gut }), [Tipp]);
    }

    #[test]
    fn microcode_nur_bei_betroffenen_prozessoren() {
        let cpu = Cpu { name: "Intel(R) Core(TM) i7-14700K".into(), kennung: 0xB0671, microcode: Some(0x129), ..Default::default() };
        let mut w = Werte { cpu, ..Default::default() };
        assert_eq!(stufen(&w, Bereich::Prozessor), [Warnung]);
        w.cpu.microcode = Some(0x12B);
        assert_eq!(stufen(&w, Bereich::Prozessor), []);
        w.cpu.microcode = None;
        assert_eq!(stufen(&w, Bereich::Prozessor), []);
        w.cpu.microcode = Some(0x100);
        for (name, kennung) in [("Intel(R) Core(TM) i9-14900HX", 0xB0671), ("Intel(R) Core(TM) i7-13700H", 0xB0671), ("Intel(R) Core(TM) i7-12700K", 0x90672)] {
            (w.cpu.name, w.cpu.kennung) = (name.into(), kennung);
            assert_eq!(stufen(&w, Bereich::Prozessor), [], "{name}");
        }
        (w.cpu.name, w.cpu.kennung, w.akku) = ("Intel(R) Core(TM) i7-14700K".into(), 0xB0671, Some(Akku::default()));
        assert_eq!(stufen(&w, Bereich::Prozessor), []);
    }

    #[test]
    fn grafiktest_wird_bewertet() {
        let mut w = Werte::default();
        let mit = |w: &mut Werte, t: Grafiktest, drosselung: u64| {
            let nvidia = Nvidia { drosselung: Some(drosselung), ..Default::default() };
            w.grafik = vec![Grafik { name: "K".into(), test: Some(t), nvidia, ..Default::default() }];
            stufen(w, Bereich::Grafik)
        };
        // Die Leistungsgrenze unter Volllast ist normal.
        assert_eq!(mit(&mut w, Grafiktest::default(), 0x4), []);
        assert_eq!(mit(&mut w, Grafiktest { fehler: 3, ..Default::default() }, 0), [Kritisch]);
        assert_eq!(mit(&mut w, Grafiktest { zurueckgesetzt: true, ..Default::default() }, 0), [Kritisch]);
        assert_eq!(mit(&mut w, Grafiktest { abgebrochen: true, ..Default::default() }, 0), [Kritisch]);
        assert_eq!(mit(&mut w, Grafiktest { problem: Some("x".into()), ..Default::default() }, 0x40), [Tipp]);
        assert_eq!(mit(&mut w, Grafiktest::default(), 0x40), [Warnung]);
        assert_eq!(mit(&mut w, Grafiktest::default(), 0x20), [Tipp]);
    }

    #[test]
    fn speicher_windows_und_tempo() {
        let mut w = Werte { zeit: zeit::aus_iso("2026-12-30T12:00:00").unwrap(), ..Default::default() };
        w.speichertest = Some(Speichertest { geprueft: 1 << 30, fehler: 2, tempo: 0 });
        assert_eq!(stufen(&w, Bereich::Speicher), [Kritisch]);
        (w.system.build, w.system.edition) = ("19045.1".into(), "Core".into());
        assert_eq!(stufen(&w, Bereich::Windows), [Warnung]);
        w.system.build = "26200.1".into();
        assert_eq!(stufen(&w, Bereich::Windows), []);
        w.system.build = "quatsch".into();
        assert_eq!(stufen(&w, Bereich::Windows), []);
        let lesen = |anschluss: &str, mb: u64| {
            let tempo = Some(Lesetempo { am_stueck: mb * 1_000_000, zugriff: None });
            stufe(&Laufwerk { anschluss: anschluss.into(), tempo, ..ssd(Gesundheit::default()) })
        };
        assert_eq!((lesen("NVMe", 3000), lesen("NVMe", 400), lesen("SATA", 500), lesen("SATA", 90)), (Gut, Tipp, Gut, Tipp));
        w.system.tpm = Tpm::Fehlt;
        assert_eq!(stufen(&w, Bereich::Sicherheit), [Tipp]);
    }

    #[test]
    fn unsinnige_werte_machen_keinen_aerger() {
        let mut w = Werte { zeit: i64::MAX / 2, ..Default::default() };
        w.ram = Ram { gesamt: 1, frei: 100, ..Default::default() };
        w.akku = Some(Akku { neu_mwh: Some(0), voll_mwh: Some(u64::MAX), ladestand: Some(999) });
        w.partitionen = vec![Partition { buchstabe: "C:".into(), bytes: 0, frei: 9, ..Default::default() }];
        w.ereignisse = vec![Ereignis { art: EreignisArt::FehlerKern, anzahl: u32::MAX, zuletzt: None }];
        alles(&w);
    }

    #[test]
    fn jedes_problem_hat_einen_rat() {
        let w = crate::beispiel::werte();
        let b = alles(&w);
        assert!(b.iter().all(|b| (b.stufe == Gut) == b.rat.is_none()), "{b:?}");
    }

    #[test]
    fn dringendes_steht_oben() {
        let mut w = Werte::default();
        w.sicherheit.virenschutz = vec![Virenschutz { name: "X".into(), aktiv: false, aktuell: true }];
        w.sicherheit.secure_boot = Some(false);
        let stufen: Vec<_> = alles(&w).iter().map(|b| b.stufe).collect();
        assert_eq!(stufen[..2], [Kritisch, Tipp]);
    }
}
