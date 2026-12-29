//! Macht aus Messwerten verständliche Befunde.

use crate::text::{mal, mehrzahl, menge, platz, tausender};
use crate::werte::*;
use crate::zeit::{self, TAG};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Stufe {
    Gut,
    Tipp,
    Warnung,
    Kritisch,
}

#[derive(Clone, Debug)]
pub struct Befund {
    pub stufe: Stufe,
    pub titel: String,
    pub text: String,
    pub laufwerk: Option<u32>,
}

use Stufe::*;

fn neu(stufe: Stufe, titel: impl Into<String>, text: impl Into<String>) -> Befund {
    Befund { stufe, titel: titel.into(), text: text.into(), laufwerk: None }
}

/// Alle Befunde, die dringendsten zuerst.
pub fn alles(w: &Werte) -> Vec<Befund> {
    let mut b = Vec::new();
    for l in &w.laufwerke {
        b.extend(laufwerk(l, w.ohne_rechte).into_iter().map(|f| Befund { laufwerk: Some(l.nummer), ..f }));
    }
    b.extend(sicherheit(w));
    b.extend(abstuerze(w));
    b.extend(speicherplatz(w));
    b.extend(technik(w));
    b.extend(akku(w));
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
        "Dafür verlangt Windows Administratorrechte. Starte PC-Check noch einmal und bestätige die Abfrage."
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
        b.push(neu(
            Kritisch,
            format!("{name} kündigt einen Ausfall an"),
            "Sichere sofort alle wichtigen Daten auf ein anderes Laufwerk und tausche dieses danach aus.",
        ));
    } else if l.windows_urteil == Some(1) {
        b.push(neu(Warnung, format!("Windows warnt vor {name}"), "Sichere wichtige Daten und beobachte das Laufwerk."));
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
        b.push(neu(stufe, format!("{name} ist zu {v} % abgenutzt"), text));
    }
    if let Some(n) = g.lesefehler.filter(|n| *n > 0) {
        let titel = format!("{name}: {}", mehrzahl(n, "Fehler beim Lesen", "Fehler beim Lesen"));
        b.push(neu(Warnung, titel, "Daten ließen sich nicht mehr fehlerfrei lesen. Sichere wichtige Daten und prüfe in ein paar Wochen, ob die Zahl steigt."));
    }
    if let Some(n) = g.wartende_sektoren.filter(|n| *n > 0) {
        let titel = format!("{name}: {} nicht lesbar", mehrzahl(n, "Stelle", "Stellen"));
        let stufe = if ssd { Tipp } else { Warnung };
        b.push(neu(
            stufe,
            titel,
            "Das Laufwerk konnte diese Stellen nicht lesen und will sie ersetzen. Sichere wichtige Daten. Steigt die Zahl, sollte es ausgetauscht werden.",
        ));
    }
    if let Some(n) = g.ersetzte_sektoren.filter(|n| *n > 0) {
        let titel = format!("{name}: {} ersetzt", mehrzahl(n, "defekte Stelle", "defekte Stellen"));
        let (stufe, text) = if ssd {
            (Tipp, "Einzelne Ausfälle fängt eine SSD mit ihrer Reserve auf. Wichtig ist nur, ob die Zahl schnell steigt.")
        } else {
            (Warnung, "Die Festplatte hat defekte Stellen durch Reserve ersetzt. Das kündigt oft einen Ausfall an, sichere wichtige Daten.")
        };
        b.push(neu(stufe, titel, text));
    }
    if let Some(n) = g.kabelfehler.filter(|n| *n >= 10) {
        let titel = format!("{name}: {} Übertragungsfehler", tausender(n));
        b.push(neu(Tipp, titel, "Meist ist das SATA-Kabel locker oder defekt. Der Zähler geht nie zurück. Steigt er weiter, tausche das Kabel."));
    }
    if let Some(grad) = g.temperatur {
        let (tipp, warnung) = match (l.anschluss.as_str(), ssd) {
            ("NVMe", _) => (70, g.temperatur_grenze.unwrap_or(80).min(85)),
            (_, true) => (60, 70),
            _ => (50, 60),
        };
        if grad >= warnung || g.warnbits & 0b10 != 0 {
            b.push(neu(
                Warnung,
                format!("{name} ist mit {grad} °C zu heiß"),
                "Sorge für mehr Luft am Laufwerk. Bei Hitze wird es langsamer und altert schneller.",
            ));
        } else if grad >= tipp {
            b.push(neu(Tipp, format!("{name} ist mit {grad} °C recht warm"), "Noch im erlaubten Bereich. Ein Kühlkörper oder mehr Luftstrom hilft."));
        }
    }
    if l.offen() {
        b.push(neu(Tipp, format!("{name}: Gesundheit nicht geprüft"), warum_unbekannt(l, ohne_rechte)));
    }
    if b.is_empty() && l.gesundheit.is_some() {
        let mut werte = Vec::new();
        werte.extend(g.verbraucht.map(|v| format!("{v} % abgenutzt")));
        werte.extend(g.geschrieben.map(|m| format!("{} geschrieben", menge(m))));
        werte.extend(g.temperatur.map(|t| format!("{t} °C")));
        b.push(neu(Gut, format!("{name} ist gesund"), werte.join(", ")));
    }
    b
}

fn sicherheit(w: &Werte) -> Vec<Befund> {
    let mut b = Vec::new();
    let s = &w.sicherheit;
    match s.virenschutz.iter().find(|v| v.aktiv) {
        Some(v) if v.aktuell => b.push(neu(Gut, "Virenschutz ist an und aktuell", v.name.clone())),
        Some(v) => b.push(neu(Warnung, "Virenschutz ist veraltet", format!("{} braucht neue Erkennungsdaten. Starte dort die Suche nach Updates.", v.name))),
        None if !s.virenschutz.is_empty() => {
            b.push(neu(Kritisch, "Kein Virenschutz ist an", "Öffne „Windows-Sicherheit“ und schalte den Echtzeitschutz ein."));
        }
        None => {}
    }
    if let Some(name) = &s.firewall_fremd {
        b.push(neu(Gut, "Firewall ist an", name.clone()));
    } else if s.firewall_aus.is_empty() {
        b.push(neu(Gut, "Firewall ist an", ""));
    } else {
        let text = format!("Betroffen: {}. Schalte sie in „Windows-Sicherheit“ unter „Firewall- und Netzwerkschutz“ wieder ein.", s.firewall_aus.join(" und "));
        b.push(neu(Warnung, "Windows-Firewall ist aus", text));
    }
    if s.benutzerkontensteuerung == Some(false) {
        b.push(neu(
            Warnung,
            "Benutzerkontensteuerung ist aus",
            "Programme bekommen ohne Nachfrage volle Rechte. Schalte die Abfrage in den Windows-Einstellungen wieder ein.",
        ));
    }
    match s.secure_boot {
        Some(true) => b.push(neu(Gut, "Secure Boot ist an", "")),
        Some(false) => b.push(neu(
            Tipp,
            "Secure Boot ist aus",
            "Es schützt den Start von Windows vor Schadprogrammen, und manche Spiele verlangen es. Einschalten lässt es sich im BIOS.",
        )),
        None => {}
    }
    let build = w.system.build.split('.').next().and_then(|n| n.parse::<u32>().ok());
    if build.is_some_and(|n| n < 22_000) {
        b.push(neu(
            Warnung,
            "Windows ist veraltet",
            "Microsoft hat den normalen Support für Windows 10 im Oktober 2025 beendet. Prüfe, ob der PC für Windows 11 geeignet ist.",
        ));
    }
    if let Some(z) = s.letztes_update {
        let tage = (w.zeit - z) / TAG;
        if tage > 60 {
            b.push(neu(Warnung, format!("Letztes Windows-Update vor {tage} Tagen"), "Suche in den Windows-Einstellungen nach Updates."));
        } else {
            b.push(neu(Gut, "Windows bekommt Updates", format!("zuletzt am {}", zeit::datum(z))));
        }
    }
    if s.neustart_noetig {
        b.push(neu(Tipp, "Ein Update wartet auf einen Neustart", "Erst danach ist es wirksam."));
    }
    b
}

fn abstuerze(w: &Werte) -> Vec<Befund> {
    use EreignisArt::*;
    let mut b = Vec::new();
    for e in &w.ereignisse {
        let n = e.anzahl;
        let zuletzt = e.zuletzt.map(|z| format!(" Zuletzt am {} um {}.", zeit::datum(z), zeit::uhrzeit(z))).unwrap_or_default();
        let ab = |grenze: u32| if n >= grenze { Warnung } else { Tipp };
        let (stufe, titel, text) = match e.art {
            Bluescreen => (Warnung, format!("Windows ist {} abgestürzt", mal(n)), "Häufige Ursachen sind Treiber, Arbeitsspeicher oder Übertaktung."),
            HartAus => (
                ab(3),
                format!("Der PC ging {} aus, ohne herunterzufahren", mal(n)),
                "Das passiert bei Stromausfall, Absturz oder wenn der Einschaltknopf lange gedrückt wird. Warst du es nicht selbst, kommen Netzteil, Hitze oder Arbeitsspeicher infrage.",
            ),
            Laufwerksfehler => (
                Warnung,
                format!("Windows meldet {}", mehrzahl(n.into(), "Laufwerksfehler", "Laufwerksfehler")),
                "Das kann ein sterbendes Laufwerk, ein Kabel oder ein abgezogener USB-Stick sein.",
            ),
            Dateisystem => (Warnung, "Das Dateisystem war beschädigt".into(), "Prüfe das Laufwerk: im Explorer Rechtsklick, Eigenschaften, Tools, Prüfen."),
            Hardwarefehler => (
                Warnung,
                format!("Windows meldet {}", mehrzahl(n.into(), "Hardwarefehler", "Hardwarefehler")),
                "Oft liegt es an Übertaktung, zu wenig Spannung oder einer wackeligen Steckkarte.",
            ),
            Grafiktreiber => (
                ab(3),
                format!("Der Grafiktreiber ist {} hängen geblieben", mal(n)),
                "Installiere den neuesten Grafiktreiber und nimm eine Übertaktung zurück.",
            ),
        };
        b.push(neu(stufe, titel, format!("{text}{zuletzt} Gezählt sind die letzten 30 Tage.")));
    }
    if !w.ereignisse.iter().any(|e| e.art == Bluescreen) && !w.luecken.iter().any(|l| l == "Ereignisanzeige") {
        b.push(neu(Gut, "Kein Bluescreen in den letzten 30 Tagen", ""));
    }
    for (name, n) in w.abstuerze.iter().filter(|a| a.1 >= 5) {
        b.push(neu(Tipp, format!("{name} ist {} abgestürzt", mal(*n)), "Aktualisiere das Programm oder installiere es neu."));
    }
    b
}

fn speicherplatz(w: &Werte) -> Vec<Befund> {
    let mut b = Vec::new();
    for p in w.partitionen.iter().filter(|p| p.bytes > 0) {
        let prozent = p.frei * 100 / p.bytes;
        let titel = format!("{} ist fast voll", p.buchstabe);
        let text = format!("Frei sind noch {} von {}.", platz(p.frei), platz(p.bytes));
        if p.system && (prozent < 5 || p.frei < 10 << 30) {
            b.push(neu(Warnung, titel, format!("{text} Windows braucht Platz für Updates und Auslagerung. Räume auf oder verschiebe große Ordner.")));
        } else if p.system && prozent < 12 {
            b.push(neu(Tipp, titel, format!("{text} Ab etwa 15 % freiem Platz arbeiten Windows und SSD am besten.")));
        } else if !p.system && prozent < 5 {
            b.push(neu(Tipp, titel, text));
        }
        let platte = w.laufwerke.iter().find(|l| Some(l.nummer) == p.laufwerk);
        if p.system && platte.is_some_and(|l| l.art == Art::Festplatte) {
            b.push(neu(Tipp, "Windows liegt auf einer Festplatte", "Eine SSD ist hier die Aufrüstung, die man am deutlichsten merkt."));
        }
    }
    if w.sicherheit.trim_aus && w.laufwerke.iter().any(|l| l.art == Art::Ssd) {
        b.push(neu(
            Warnung,
            "TRIM ist abgeschaltet",
            "Ohne TRIM werden SSDs mit der Zeit langsamer. Einschalten als Administrator: fsutil behavior set DisableDeleteNotify 0",
        ));
    }
    b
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

fn technik(w: &Werte) -> Vec<Befund> {
    let mut b = Vec::new();
    let langsam = w.ram.riegel.iter().filter_map(|r| Some((r.takt, nenntakt(&r.typ)?))).find(|(ist, soll)| *ist > 0 && ist + 100 < *soll);
    if let Some((ist, soll)) = langsam {
        b.push(neu(
            Tipp,
            format!("Arbeitsspeicher läuft mit {ist} statt {soll} MT/s"),
            "Im BIOS ist das Profil für den vollen Takt nicht aktiv. Es heißt XMP, A-XMP, DOCP oder EXPO. Einschalten bringt vor allem in Spielen mehr Bilder pro Sekunde. Läuft der PC danach nicht stabil, schalte es wieder aus.",
        ));
    }
    if w.ram.riegel.len() == 1 && w.ram.steckplaetze.is_some_and(|s| s >= 2) {
        b.push(neu(Tipp, "Nur ein Speicherriegel steckt im PC", "Mit zwei gleichen Riegeln greift der Prozessor doppelt so schnell auf den Speicher zu."));
    }
    if let Some(frei) = (w.ram.frei * 100).checked_div(w.ram.gesamt) {
        let belegt = 100 - frei.min(100);
        if w.ram.gesamt < 7 << 30 {
            b.push(neu(Tipp, format!("Nur {} Arbeitsspeicher", platz(w.ram.gesamt)), "Für Browser und Spiele sind heute 16 GB sinnvoll."));
        } else if belegt >= 90 {
            b.push(neu(Tipp, format!("Arbeitsspeicher ist zu {belegt} % belegt"), "Welche Programme am meisten brauchen, steht weiter unten."));
        }
    }
    for m in w.bildschirme.iter().filter(|m| m.hertz + 10 < m.hertz_moeglich) {
        b.push(neu(
            Tipp,
            format!("Ein Bildschirm läuft mit {} statt {} Hz", m.hertz, m.hertz_moeglich),
            "Umstellen in den Windows-Einstellungen unter System, Bildschirm, Erweiterte Anzeige. Bewegungen werden flüssiger.",
        ));
    }
    for n in w.netz.iter().filter(|n| n.kabel && (1..=100_000_000).contains(&n.bit_pro_sekunde)) {
        b.push(neu(
            Tipp,
            "Netzwerkkabel schafft nur 100 Mbit/s",
            format!("{} könnte meist mehr. Oft ist das Kabel beschädigt oder ein alter Verteiler dazwischen.", n.name),
        ));
    }
    for g in &w.grafik {
        if let Some(t) = g.temperatur.filter(|t| *t >= 85) {
            b.push(neu(Warnung, format!("Grafikkarte ist mit {t} °C sehr heiß"), "Reinige die Lüfter und prüfe den Luftstrom im Gehäuse."));
        }
        if let Some((ist, moeglich)) = g.leitungen.filter(|(ist, moeglich)| ist < moeglich) {
            b.push(neu(
                Tipp,
                format!("Grafikkarte nutzt {ist} von {moeglich} PCIe-Leitungen"),
                "Steckt sie im obersten langen Steckplatz und sitzt sie fest? Manche Boards teilen die Leitungen auch mit einer SSD.",
            ));
        }
        if let Some(d) = g.treiber_datum.filter(|d| w.zeit - d > 365 * TAG) {
            b.push(neu(
                Tipp,
                "Grafiktreiber ist über ein Jahr alt",
                format!("{}, Treiber vom {}. Neue gibt es beim Hersteller der Karte.", g.name, zeit::datum(d)),
            ));
        }
    }
    // 22 heißt „absichtlich deaktiviert“, 45 „gerade nicht angeschlossen“.
    let kaputt: Vec<_> = w.geraete.iter().filter(|g| !matches!(g.code, 22 | 45)).collect();
    for g in &kaputt {
        let text = match g.code {
            28 => "Es fehlt ein Treiber. Du bekommst ihn beim Hersteller des PCs, des Mainboards oder des Geräts.".to_string(),
            10 | 43 => format!("Das Gerät startet nicht (Code {}). Steck es neu ein oder installiere den Treiber neu.", g.code),
            14 => "Das Gerät braucht einen Neustart des PCs.".to_string(),
            c => format!("Der Gerätemanager meldet Code {c}. Meist hilft es, den Treiber neu zu installieren."),
        };
        b.push(neu(Warnung, format!("„{}“ funktioniert nicht", g.name), text));
    }
    if kaputt.is_empty() && !w.luecken.iter().any(|l| l == "Gerätemanager") {
        b.push(neu(Gut, "Alle Geräte funktionieren", "keine Meldung im Gerätemanager"));
    }
    let aktiv = w.autostart.iter().filter(|a| a.aktiv).count();
    if aktiv > 10 {
        b.push(neu(
            Tipp,
            format!("{aktiv} Programme starten mit Windows"),
            "Weniger davon verkürzen den Start. Abschalten im Task-Manager unter Autostart-Apps.",
        ));
    }
    if let Some(s) = w.system.gestartet {
        let tage = (w.zeit - s) / TAG;
        if tage >= 14 {
            b.push(neu(
                Tipp,
                format!("Der PC läuft seit {tage} Tagen ohne Neustart"),
                "„Herunterfahren“ zählt wegen des Schnellstarts nicht. Wähle ab und zu „Neu starten“.",
            ));
        }
    }
    if w.system.energiesparplan {
        b.push(neu(
            Tipp,
            "Windows läuft im Energiesparmodus",
            "Der Prozessor bleibt dadurch langsamer. Umstellen in der Systemsteuerung unter Energieoptionen.",
        ));
    }
    b
}

fn akku(w: &Werte) -> Vec<Befund> {
    let Some((neu_mwh, voll)) = w.akku.as_ref().and_then(|a| a.neu_mwh.zip(a.voll_mwh)) else { return Vec::new() };
    let prozent = (voll * 100 / neu_mwh.max(1)).min(100);
    let titel = format!("Akku fasst noch {prozent} % der ursprünglichen Ladung");
    vec![match prozent {
        0..60 => neu(Warnung, titel, "Er ist deutlich gealtert. Ein neuer Akku bringt die alte Laufzeit zurück."),
        60..80 => neu(Tipp, titel, "Normale Alterung. Ein Ladestopp bei 80 % schont ihn, viele Hersteller bieten das an."),
        _ => neu(Gut, titel, ""),
    }]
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

    #[test]
    fn dringendes_steht_oben() {
        let mut w = Werte::default();
        w.sicherheit.virenschutz = vec![Virenschutz { name: "X".into(), aktiv: false, aktuell: true }];
        w.sicherheit.secure_boot = Some(false);
        let stufen: Vec<_> = alles(&w).iter().map(|b| b.stufe).collect();
        assert_eq!(stufen[..2], [Kritisch, Tipp]);
    }
}
