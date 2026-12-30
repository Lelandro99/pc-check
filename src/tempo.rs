//! Misst, wie schnell ein Laufwerk liest. Es wird nichts geschrieben.
//!
//! Das Systemlaufwerk liest große Dateien, die Windows selbst mitbringt.
//! Andere Laufwerke kann nur der Helfer mit Administratorrechten roh lesen.
//! Beides umgeht den Zwischenspeicher von Windows.

use crate::werte::Lesetempo;
use std::fs::{File, OpenOptions};
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::path::Path;
use std::time::{Duration, Instant};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_NO_BUFFERING, FILE_FLAG_RANDOM_ACCESS, FILE_FLAG_SEQUENTIAL_SCAN, GetCompressedFileSizeW};

const BLOCK: usize = 1 << 20;
const KLEIN: u64 = 4096;
const AM_STUECK: Duration = Duration::from_millis(1200);
const ZUFAELLIG: Duration = Duration::from_millis(600);
const HOECHSTENS: u64 = 768 << 20;

/// Ein Puffer, dessen Anfang auf 4096 Byte liegt, wie es ungepuffertes Lesen verlangt.
struct Puffer {
    roh: Vec<u8>,
    ab: usize,
}

impl Puffer {
    fn neu() -> Puffer {
        let roh = vec![0u8; BLOCK + KLEIN as usize];
        let ab = roh.as_ptr().align_offset(KLEIN as usize);
        Puffer { roh, ab }
    }

    fn teil(&mut self, laenge: usize) -> &mut [u8] {
        &mut self.roh[self.ab..self.ab + laenge]
    }
}

fn oeffnen(pfad: &Path, marken: u32) -> Option<File> {
    // Teilen erlaubt, damit niemand gestört wird.
    OpenOptions::new().read(true).share_mode(7).custom_flags(FILE_FLAG_NO_BUFFERING | marken).open(pfad).ok()
}

/// Von Windows komprimierte Dateien würden das Auspacken messen statt das Laufwerk.
fn unkomprimiert(pfad: &Path, laenge: u64) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let name: Vec<u16> = pfad.as_os_str().encode_wide().chain([0]).collect();
    let mut oben = 0u32;
    // SAFETY: Der Name endet mit null, der Zeiger ist gültig.
    let unten = unsafe { GetCompressedFileSizeW(name.as_ptr(), &mut oben) };
    let belegt = u64::from(oben) << 32 | u64::from(unten);
    unten != u32::MAX && belegt >= laenge / 10 * 9
}

/// Große Dateien aus System32, die größten zuerst.
fn systemdateien() -> Vec<(std::path::PathBuf, u64)> {
    let Some(windows) = std::env::var_os("SystemRoot") else { return Vec::new() };
    let Ok(eintraege) = std::fs::read_dir(Path::new(&windows).join("System32")) else { return Vec::new() };
    let mut liste: Vec<_> = eintraege
        .flatten()
        .filter_map(|e| Some((e.path(), e.metadata().ok().filter(|m| m.is_file())?.len())))
        .filter(|(_, l)| *l >= 4 * BLOCK as u64)
        .collect();
    liste.sort_by_key(|e| std::cmp::Reverse(e.1));
    let mut summe = 0;
    liste.retain(|(p, l)| {
        let nehmen = summe < HOECHSTENS && unkomprimiert(p, *l);
        summe += if nehmen { *l } else { 0 };
        nehmen
    });
    liste
}

/// Einfacher Zufall, er muss nur gut verteilen.
fn weiter(x: &mut u64) -> u64 {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x
}

fn rate(bytes: u64, dauer: Duration) -> Option<u64> {
    // Unter 16 MB wäre die Zahl Zufall.
    (bytes >= 16 << 20).then_some((bytes as f64 / dauer.as_secs_f64()) as u64)
}

/// Lesetempo des Systemlaufwerks über Windows-Dateien.
pub fn system() -> Option<Lesetempo> {
    let dateien = systemdateien();
    let mut p = Puffer::neu();
    let offen: Vec<(File, u64)> = dateien.iter().filter_map(|(pfad, l)| Some((oeffnen(pfad, FILE_FLAG_SEQUENTIAL_SCAN)?, *l))).collect();
    let (beginn, mut bytes) = (Instant::now(), 0u64);
    'alle: for (datei, _) in &offen {
        let mut ab = 0u64;
        while let Ok(n @ 1..) = datei.seek_read(p.teil(BLOCK), ab) {
            (ab, bytes) = (ab + n as u64, bytes + n as u64);
            if beginn.elapsed() >= AM_STUECK {
                break 'alle;
            }
            if n < BLOCK {
                break;
            }
        }
    }
    let am_stueck = rate(bytes, beginn.elapsed())?;
    let zufall: Vec<(File, u64)> = dateien.iter().filter_map(|(pfad, l)| Some((oeffnen(pfad, FILE_FLAG_RANDOM_ACCESS)?, *l / KLEIN))).collect();
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let zugriff = zugriffe(|| {
        let (datei, bloecke) = zufall.get((weiter(&mut x) % zufall.len().max(1) as u64) as usize)?;
        let ab = weiter(&mut x) % (*bloecke).max(1) * KLEIN;
        datei.seek_read(p.teil(KLEIN as usize), ab).ok()
    });
    Some(Lesetempo { am_stueck, zugriff })
}

/// Liest eine Weile zufällige Stellen und liefert die mittlere Zeit in Mikrosekunden.
fn zugriffe(mut lesen: impl FnMut() -> Option<usize>) -> Option<u64> {
    let (beginn, mut n) = (Instant::now(), 0u64);
    while beginn.elapsed() < ZUFAELLIG && n < 20_000 {
        lesen()?;
        n += 1;
    }
    (n > 0).then(|| beginn.elapsed().as_micros() as u64 / n)
}

/// Liest ein ganzes Laufwerk roh, an mehreren Stellen. Braucht Administratorrechte.
pub fn roh(nummer: u32, groesse: u64) -> Option<Lesetempo> {
    let datei = oeffnen(Path::new(&format!(r"\\.\PhysicalDrive{nummer}")), 0)?;
    let bloecke = groesse / BLOCK as u64;
    if bloecke < 1024 {
        return None;
    }
    let mut p = Puffer::neu();
    let (beginn, mut bytes) = (Instant::now(), 0u64);
    // Vorne, in der Mitte und hinten: Festplatten sind außen schneller als innen.
    for stelle in [0, bloecke / 2, bloecke - 512] {
        let start = Instant::now();
        let mut ab = stelle * BLOCK as u64;
        for _ in 0..512 {
            let n = datei.seek_read(p.teil(BLOCK), ab).ok()?;
            (ab, bytes) = (ab + n as u64, bytes + n as u64);
            if start.elapsed() >= AM_STUECK / 3 {
                break;
            }
        }
    }
    let am_stueck = rate(bytes, beginn.elapsed())?;
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let zugriff = zugriffe(|| {
        let ab = weiter(&mut x) % (groesse / KLEIN) * KLEIN;
        datei.seek_read(p.teil(KLEIN as usize), ab).ok()
    });
    Some(Lesetempo { am_stueck, zugriff })
}
