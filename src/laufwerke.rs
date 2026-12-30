//! Liest Gesundheitswerte direkt vom Laufwerk.
//!
//! NVMe-SSDs antworten auf eine Anfrage an den Windows-Treiber. SATA-Laufwerke
//! brauchen einen ATA-Befehl und dafür Administratorrechte. Es werden nur
//! lesende Befehle geschickt.

use crate::werte::{Attribut, Gesundheit};
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use windows_sys::Win32::System::IO::DeviceIoControl;

const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
const IOCTL_ATA_PASS_THROUGH: u32 = 0x0004_D02C;
const IOCTL_STORAGE_GET_DEVICE_NUMBER: u32 = 0x002D_1080;
const LESEN_UND_SCHREIBEN: u32 = 0xC000_0000;

fn oeffnen(nummer: u32, zugriff: u32) -> std::io::Result<File> {
    // Teilen erlaubt (Lesen und Schreiben), damit andere Programme nicht gestört werden.
    OpenOptions::new().access_mode(zugriff).share_mode(3).open(format!(r"\\.\PhysicalDrive{nummer}"))
}

/// Schickt eine Anfrage, bei der Ein- und Ausgabe denselben Puffer nutzen.
fn anfrage(geraet: &File, code: u32, puffer: &mut [u8]) -> Option<usize> {
    let laenge = u32::try_from(puffer.len()).ok()?;
    let mut bekommen = 0u32;
    let zeiger = puffer.as_mut_ptr().cast();
    // SAFETY: Der Puffer lebt über den Aufruf hinaus, seine Länge stimmt, und
    // der Aufruf wartet, bis Windows fertig ist (keine überlappte Ausgabe).
    let gut = unsafe { DeviceIoControl(geraet.as_raw_handle(), code, zeiger, laenge, zeiger, laenge, &mut bekommen, std::ptr::null_mut()) };
    (gut != 0).then_some(bekommen as usize)
}

fn u16_ab(d: &[u8], ab: usize) -> u16 {
    u16::from_le_bytes([d[ab], d[ab + 1]])
}

fn u32_ab(d: &[u8], ab: usize) -> u32 {
    u32::from_le_bytes(std::array::from_fn(|i| d[ab + i]))
}

fn u64_ab(d: &[u8], ab: usize) -> u64 {
    u64::from_le_bytes(std::array::from_fn(|i| d[ab + i]))
}

/// `art`: 1 für die Beschreibung der SSD, 2 für ein Protokoll.
fn nvme_lesen(geraet: &File, art: u32, wert: u32, laenge: usize) -> Option<Vec<u8>> {
    const KOPF: usize = 8;
    const BESCHREIBUNG: usize = 40;
    let mut puffer = vec![0u8; KOPF + BESCHREIBUNG + laenge];
    // Eigenschaft 49 fragt den Anschluss, 50 das Laufwerk. Je nach Treiber geht nur eine.
    for eigenschaft in [50u32, 49] {
        puffer.fill(0);
        let felder = [eigenschaft, 0, 3, art, wert, 0, BESCHREIBUNG as u32, laenge as u32];
        for (platz, feld) in puffer.as_chunks_mut::<4>().0.iter_mut().zip(felder) {
            *platz = feld.to_le_bytes();
        }
        if anfrage(geraet, IOCTL_STORAGE_QUERY_PROPERTY, &mut puffer).is_none() {
            continue;
        }
        let ab = KOPF + u32_ab(&puffer, KOPF + 16) as usize;
        let daten = puffer.get(ab..ab + laenge)?;
        if daten.iter().any(|&b| b != 0) {
            return Some(daten.to_vec());
        }
    }
    None
}

fn nvme_auswerten(log: &[u8], beschreibung: Option<&[u8]>) -> Gesundheit {
    // Die Zähler sind 128 Bit breit, 64 davon reichen für jede echte Zahl.
    let einheit = 512_000;
    let grad = |kelvin: u16| (kelvin > 0).then(|| i32::from(kelvin) - 273);
    Gesundheit {
        warnbits: log[0],
        temperatur: grad(u16_ab(log, 1)),
        temperatur_grenze: beschreibung.and_then(|b| grad(u16_ab(b, 266))),
        reserve: Some(log[3]),
        reserve_grenze: Some(log[4]),
        verbraucht: Some(log[5]),
        gelesen: Some(u64_ab(log, 32).saturating_mul(einheit)),
        geschrieben: Some(u64_ab(log, 48).saturating_mul(einheit)),
        einschaltungen: Some(u64_ab(log, 112)),
        stunden: Some(u64_ab(log, 128)),
        stromausfaelle: Some(u64_ab(log, 144)),
        lesefehler: Some(u64_ab(log, 160)),
        ..Default::default()
    }
}

struct Ata<'a> {
    geraet: &'a File,
}

impl Ata<'_> {
    /// `register`: Merkmal, Anzahl, LBA niedrig, LBA mittel, LBA hoch, Gerät, Befehl.
    /// Liefert die Antwortregister und bei Bedarf 512 Byte Daten.
    fn befehl(&self, register: [u8; 7], breit: bool, mit_daten: bool) -> Option<([u8; 8], Vec<u8>)> {
        const KOPF: usize = 48;
        const BLOCK: usize = 512;
        let daten = if mit_daten { BLOCK } else { 0 };
        let mut p = vec![0u8; KOPF + daten];
        let marken: u16 = 1 | if mit_daten { 2 } else { 0 } | if breit { 8 } else { 0 };
        p[0..2].copy_from_slice(&(KOPF as u16).to_le_bytes());
        p[2..4].copy_from_slice(&marken.to_le_bytes());
        p[8..12].copy_from_slice(&(daten as u32).to_le_bytes());
        p[12..16].copy_from_slice(&10u32.to_le_bytes());
        p[24..32].copy_from_slice(&(if mit_daten { KOPF as u64 } else { 0 }).to_le_bytes());
        p[40..47].copy_from_slice(&register);
        anfrage(self.geraet, IOCTL_ATA_PASS_THROUGH, &mut p)?;
        let antwort: [u8; 8] = std::array::from_fn(|i| p[40 + i]);
        // Bit 0 im Statusregister heißt: Das Laufwerk hat den Befehl abgelehnt.
        (antwort[6] & 1 == 0).then(|| (antwort, p[KOPF..].to_vec()))
    }

    fn smart(&self, merkmal: u8) -> Option<Vec<u8>> {
        Some(self.befehl([merkmal, 1, 0, 0x4F, 0xC2, 0xA0, 0xB0], false, true)?.1)
    }

    /// Fragt das Laufwerk, ob es selbst einen baldigen Ausfall erwartet.
    fn ausfall_gemeldet(&self) -> bool {
        self.befehl([0xDA, 0, 0, 0x4F, 0xC2, 0xA0, 0xB0], false, false).is_some_and(|(r, _)| r[3] == 0xF4 && r[4] == 0x2C)
    }

    /// Seite aus der genormten Gerätestatistik.
    fn statistik(&self, seite: u8) -> Option<Vec<u8>> {
        let d = self.befehl([0, 1, 0x04, seite, 0, 0x40, 0x2F], true, true)?.1;
        (d[2] == seite).then_some(d)
    }
}

/// Ein Wert der Gerätestatistik, falls das Laufwerk ihn kennt und für gültig erklärt.
fn statistikwert(seite: Option<&Vec<u8>>, ab: usize) -> Option<u64> {
    let roh = u64_ab(seite?, ab);
    (roh >> 62 == 0b11).then_some(roh & 0x0000_FFFF_FFFF_FFFF)
}

/// Manche Laufwerke zählen die genormten Sektoren nur mit 32 Bit und beginnen nach 2,2 TB wieder bei null.
/// Das Attribut des Herstellers zählt weiter, je nach Laufwerk in Schritten von 32 MiB oder 1 GiB.
/// Übernommen wird es nur, wenn sein Rest nach allen Überläufen zur Statistik passt. Damit ist die Einheit belegt.
fn ohne_ueberlauf(statistik: u64, attribut: Option<u64>) -> u64 {
    const UMLAUF: u64 = 1 << 32;
    let Some(roh) = attribut.filter(|_| statistik < UMLAUF) else { return statistik };
    for schritt in [1u64 << 16, 1 << 21] {
        let Some(sektoren) = roh.checked_mul(schritt) else { continue };
        let abstand = (statistik + UMLAUF - sektoren % UMLAUF) % UMLAUF;
        if sektoren >= UMLAUF && abstand.min(UMLAUF - abstand) <= 2 * schritt {
            return sektoren;
        }
    }
    statistik
}

fn attribute_lesen(werte: &[u8], grenzen: Option<&[u8]>) -> Vec<Attribut> {
    (0..30)
        .map(|n| 2 + n * 12)
        .filter(|&ab| werte[ab] != 0)
        .map(|ab| {
            let id = werte[ab];
            let grenze = grenzen.and_then(|g| (0..30).map(|n| 2 + n * 12).find(|&a| g[a] == id).map(|a| g[a + 1])).unwrap_or(0);
            let mut roh = [0u8; 8];
            roh[..6].copy_from_slice(&werte[ab + 5..ab + 11]);
            Attribut { id, wert: werte[ab + 3], schlechtester: werte[ab + 4], grenze, roh: u64::from_le_bytes(roh) }
        })
        .collect()
}

/// Verbrauchte Lebensdauer aus herstellereigenen Angaben, falls die genormte fehlt.
fn verbraucht_laut_hersteller(attribute: &[Attribut], modell: &str) -> Option<u8> {
    let m = modell.to_lowercase();
    let reihenfolge: &[u8] = match () {
        () if m.contains("samsung") => &[177],
        () if m.starts_with("ct") || m.contains("crucial") || m.contains("micron") => &[202],
        () if m.contains("intel") => &[233],
        () => &[231, 169],
    };
    let a = reihenfolge.iter().find_map(|id| attribute.iter().find(|a| a.id == *id))?;
    (a.wert <= 100).then(|| 100 - a.wert)
}

fn ata_auswerten(attribute: Vec<Attribut>, seiten: &Seiten, modell: &str, ssd: bool, ausfall: bool) -> Gesundheit {
    let roh = |id: u8| attribute.iter().find(|a| a.id == id).map(|a| a.roh);
    let kurz = |id: u8| roh(id).map(|r| r & 0xFFFF_FFFF);
    let grad = |id: u8| kurz(id).map(|r| (r & 0xFF) as i32).filter(|g| (1..=110).contains(g));
    let [allgemein, fehler, waerme, ssd_seite] = seiten;
    // Laut Norm zählt die Statistik in logischen Sektoren, die bei SATA 512 Byte groß sind.
    let sektoren = |ab, id| statistikwert(allgemein.as_ref(), ab).map(|s| ohne_ueberlauf(s, roh(id)).saturating_mul(512));
    let samsung = modell.to_lowercase().contains("samsung");
    Gesundheit {
        verbraucht: ssd
            .then(|| statistikwert(ssd_seite.as_ref(), 8).map(|v| (v & 0xFF) as u8).or_else(|| verbraucht_laut_hersteller(&attribute, modell)))
            .flatten(),
        temperatur: statistikwert(waerme.as_ref(), 8)
            .map(|v| i32::from(v as u8 as i8))
            .filter(|g| (1..=110).contains(g))
            .or_else(|| grad(194))
            .or_else(|| grad(190)),
        stunden: statistikwert(allgemein.as_ref(), 16).or_else(|| kurz(9)).filter(|h| *h < 300_000),
        einschaltungen: statistikwert(allgemein.as_ref(), 8).or_else(|| kurz(12)),
        geschrieben: sektoren(24, 241).or_else(|| roh(241).filter(|_| samsung).map(|s| s.saturating_mul(512))),
        gelesen: sektoren(40, 242),
        stromausfaelle: if ssd { kurz(174).or_else(|| kurz(192)) } else { None },
        lesefehler: statistikwert(fehler.as_ref(), 8).or_else(|| kurz(187)),
        ersetzte_sektoren: kurz(5),
        wartende_sektoren: kurz(197),
        kabelfehler: kurz(199),
        ausfall_gemeldet: ausfall,
        attribute,
        ..Default::default()
    }
}

/// Seiten 1 (allgemein), 4 (Fehler), 5 (Temperatur) und 7 (SSD).
type Seiten = [Option<Vec<u8>>; 4];

pub fn nvme(nummer: u32) -> Option<Gesundheit> {
    // Ohne Zugriffsrechte öffnen reicht für diese Anfrage und klappt ohne Administrator.
    let geraet = oeffnen(nummer, 0).ok()?;
    let log = nvme_lesen(&geraet, 2, 2, 512)?;
    let beschreibung = nvme_lesen(&geraet, 1, 1, 4096);
    Some(nvme_auswerten(&log, beschreibung.as_deref()))
}

/// Braucht Administratorrechte.
pub fn sata(nummer: u32, modell: &str, ssd: bool) -> Option<Gesundheit> {
    let geraet = oeffnen(nummer, LESEN_UND_SCHREIBEN).ok()?;
    let ata = Ata { geraet: &geraet };
    let werte = ata.smart(0xD0)?;
    let grenzen = ata.smart(0xD1);
    let attribute = attribute_lesen(&werte, grenzen.as_deref());
    let seiten = [1, 4, 5, 7].map(|s| ata.statistik(s));
    Some(ata_auswerten(attribute, &seiten, modell, ssd, ata.ausfall_gemeldet()))
}

/// Auf welchem Laufwerk liegt eine Partition wie `C:`?
pub fn nummer_von(buchstabe: &str) -> Option<u32> {
    let geraet = OpenOptions::new().access_mode(0).share_mode(3).open(format!(r"\\.\{buchstabe}")).ok()?;
    let mut puffer = [0u8; 12];
    anfrage(&geraet, IOCTL_STORAGE_GET_DEVICE_NUMBER, &mut puffer)?;
    Some(u32_ab(&puffer, 4))
}

pub fn attributname(id: u8) -> &'static str {
    match id {
        1 => "Lesefehlerrate",
        3 => "Anlaufzeit",
        4 => "Starts und Stopps",
        5 => "Ersetzte Sektoren",
        7 => "Positionierfehler",
        9 => "Betriebsstunden",
        10 => "Fehlstarts des Motors",
        12 => "Einschaltvorgänge",
        169 | 231 => "Verbleibende Lebensdauer",
        171 | 181 => "Schreibfehler im Speicher",
        172 | 182 => "Löschfehler im Speicher",
        173 | 177 => "Löschzyklen",
        174 | 192 => "Abschaltungen ohne Herunterfahren",
        175 | 179 | 180 | 232 => "Reserveblöcke",
        183 => "Herabgestufte Verbindung",
        184 => "Fehler im internen Datenweg",
        187 => "Nicht korrigierbare Fehler",
        188 => "Zeitüberschreitungen",
        190 | 194 => "Temperatur",
        191 => "Erschütterungen",
        193 => "Parkvorgänge der Köpfe",
        195 => "Fehlerkorrektur",
        196 => "Umlagerungen",
        197 => "Wartende Sektoren",
        198 => "Nicht lesbare Sektoren",
        199 => "Übertragungsfehler (Kabel)",
        202 => "Verbleibende Lebensdauer",
        233 => "Abnutzung des Speichers",
        241 => "Geschriebene Daten",
        242 => "Gelesene Daten",
        _ => "Herstellereigener Wert",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvme_protokoll() {
        let mut log = vec![0u8; 512];
        log[0] = 1;
        log[1..3].copy_from_slice(&313u16.to_le_bytes());
        (log[3], log[4], log[5]) = (98, 10, 7);
        log[48..56].copy_from_slice(&2_000_000u64.to_le_bytes());
        log[128..136].copy_from_slice(&1234u64.to_le_bytes());
        let mut b = vec![0u8; 4096];
        b[266..268].copy_from_slice(&358u16.to_le_bytes());
        let g = nvme_auswerten(&log, Some(&b));
        assert_eq!((g.temperatur, g.temperatur_grenze), (Some(40), Some(85)));
        assert_eq!((g.reserve, g.reserve_grenze, g.verbraucht, g.warnbits), (Some(98), Some(10), Some(7), 1));
        assert_eq!((g.geschrieben, g.stunden), (Some(1_024_000_000_000), Some(1234)));
    }

    fn block(eintraege: &[(u8, u8, u8, u64)]) -> Vec<u8> {
        let mut d = vec![0u8; 512];
        for (n, (id, wert, schlecht, roh)) in eintraege.iter().enumerate() {
            let ab = 2 + n * 12;
            (d[ab], d[ab + 3], d[ab + 4]) = (*id, *wert, *schlecht);
            d[ab + 5..ab + 11].copy_from_slice(&roh.to_le_bytes()[..6]);
        }
        d
    }

    #[test]
    fn sata_ohne_statistik_nutzt_attribute() {
        let werte = block(&[(9, 99, 99, 5000), (194, 60, 50, 0x0014_0032_0000_0028), (5, 100, 100, 3), (177, 93, 93, 70), (241, 99, 99, 2_000_000_000)]);
        let mut grenzen = vec![0u8; 512];
        (grenzen[2], grenzen[3]) = (5, 10);
        let a = attribute_lesen(&werte, Some(&grenzen));
        assert_eq!((a.len(), a[2].id, a[2].grenze), (5, 5, 10));
        let g = ata_auswerten(a, &[None, None, None, None], "Samsung SSD 870", true, false);
        assert_eq!((g.stunden, g.temperatur, g.ersetzte_sektoren, g.verbraucht), (Some(5000), Some(40), Some(3), Some(7)));
        assert_eq!(g.geschrieben, Some(1_024_000_000_000));
    }

    #[test]
    fn genormte_statistik_geht_vor_und_wird_auf_gueltigkeit_geprueft() {
        let seite = |werte: &[(usize, u64, bool)]| {
            let mut d = vec![0u8; 512];
            for (ab, wert, gueltig) in werte {
                let marke = if *gueltig { 0b11u64 << 62 } else { 0b10 << 62 };
                d[*ab..ab + 8].copy_from_slice(&(wert | marke).to_le_bytes());
            }
            Some(d)
        };
        let a = attribute_lesen(&block(&[(9, 99, 99, 5000), (231, 90, 90, 0)]), None);
        let seiten = [seite(&[(16, 6000, true), (24, 1000, false)]), None, seite(&[(8, 35, true)]), seite(&[(8, 4, true)])];
        let g = ata_auswerten(a, &seiten, "Verbatim", true, true);
        assert_eq!((g.stunden, g.geschrieben, g.temperatur, g.verbraucht), (Some(6000), None, Some(35), Some(4)));
        assert!(g.ausfall_gemeldet);
    }

    #[test]
    fn uebergelaufene_statistik_wird_erkannt() {
        const UMLAUF: u64 = 1 << 32;
        // Echte Werte einer Verbatim Vi550 S3: 36,6 TB geschrieben, die Statistik meldet nur 1,4 TB.
        let echt = 1_089_942u64 << 16;
        assert_eq!(ohne_ueberlauf(echt % UMLAUF + 1234, Some(1_089_942)), echt);
        // Einheit 1 GiB.
        assert_eq!(ohne_ueberlauf((5000u64 << 21) % UMLAUF, Some(5000)), 5000 << 21);
        // Passt der Rest nicht, fehlt das Attribut oder ist nichts übergelaufen, bleibt die Statistik.
        assert_eq!(ohne_ueberlauf(1_000_000_000, Some(1_089_942)), 1_000_000_000);
        assert_eq!(ohne_ueberlauf(7, None), 7);
        assert_eq!(ohne_ueberlauf(3 << 16, Some(3)), 3 << 16);
        assert_eq!(ohne_ueberlauf(UMLAUF + 5, Some(1_089_942)), UMLAUF + 5);
    }

    #[test]
    fn festplatten_haben_keine_abnutzung() {
        let a = attribute_lesen(&block(&[(231, 90, 90, 0)]), None);
        assert_eq!(ata_auswerten(a, &[None, None, None, None], "WDC", false, false).verbraucht, None);
    }
}
