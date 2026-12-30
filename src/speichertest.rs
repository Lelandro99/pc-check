//! Schneller Mustertest im freien Arbeitsspeicher, dazu die Kopierrate.
//!
//! Er beschreibt nur Speicher, den Windows dem Programm gibt, und ersetzt
//! deshalb keinen gründlichen Test beim Start des PCs.

use crate::werte::Speichertest;
use std::hint::black_box;
use std::thread;
use std::time::{Duration, Instant};

const HOECHSTENS: u64 = 1 << 30;
const MINDESTENS: u64 = 64 << 20;
const ZEIT: Duration = Duration::from_secs(5);

/// Ein Viertel des freien Speichers, höchstens 1 GB.
pub fn umfang(frei: u64) -> Option<u64> {
    let ziel = (frei / 4).min(HOECHSTENS);
    (ziel >= MINDESTENS).then_some(ziel)
}

/// Das Muster hängt von der Stelle ab, damit auch vertauschte Adressen auffallen.
fn muster(stelle: u64, durchgang: u32) -> u64 {
    match durchgang % 4 {
        0 => stelle.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        1 => !stelle.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        2 => 0x5555_5555_5555_5555 << (stelle & 1),
        _ => 0xAAAA_AAAA_AAAA_AAAA >> (stelle & 1),
    }
}

fn schreiben(teil: &mut [u64], ab: u64, durchgang: u32) {
    for (i, w) in teil.iter_mut().enumerate() {
        *w = muster(ab + i as u64, durchgang);
    }
}

/// Zählt die Stellen, die nicht mehr stimmen.
fn pruefen(teil: &[u64], ab: u64, durchgang: u32) -> u64 {
    teil.iter().enumerate().filter(|(i, w)| **w != muster(ab + *i as u64, durchgang)).count() as u64
}

/// `None`, wenn zu wenig Speicher frei ist.
pub fn testen(frei: u64) -> Option<Speichertest> {
    let worte = (umfang(frei)? / 8) as usize;
    let mut feld: Vec<u64> = Vec::new();
    // Gibt Windows den Speicher nicht her, fällt nur dieser Test aus.
    feld.try_reserve_exact(worte).ok()?;
    feld.resize(worte, 0);
    let threads = thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let stueck = worte.div_ceil(threads);
    let beginn = Instant::now();
    let mut fehler = 0;
    for durchgang in 0..4 {
        thread::scope(|s| {
            for (n, teil) in feld.chunks_mut(stueck).enumerate() {
                s.spawn(move || schreiben(teil, (n * stueck) as u64, durchgang));
            }
        });
        let gelesen = black_box(&feld);
        fehler += thread::scope(|s| {
            let laeufe: Vec<_> = gelesen.chunks(stueck).enumerate().map(|(n, teil)| s.spawn(move || pruefen(teil, (n * stueck) as u64, durchgang))).collect();
            laeufe.into_iter().map(|l| l.join().unwrap_or(0)).sum::<u64>()
        });
        // Jedes Muster mindestens einmal, solange die Zeit reicht.
        if beginn.elapsed() > ZEIT * 7 / 10 {
            break;
        }
    }
    let tempo = kopierrate(&mut feld, threads);
    Some(Speichertest { geprueft: worte as u64 * 8, fehler, tempo })
}

/// Kopiert die eine Hälfte in die andere, mit mehreren Threads.
fn kopierrate(feld: &mut [u64], threads: usize) -> u64 {
    let (von, nach) = feld.split_at_mut(feld.len() / 2);
    let stueck = von.len().div_ceil(threads).max(1);
    let beginn = Instant::now();
    let mut bytes = 0u64;
    while beginn.elapsed() < Duration::from_millis(400) {
        thread::scope(|s| {
            for (q, z) in von.chunks(stueck).zip(nach.chunks_mut(stueck)) {
                s.spawn(move || z[..q.len()].copy_from_slice(black_box(q)));
            }
        });
        bytes += von.len() as u64 * 8;
    }
    (bytes as f64 / beginn.elapsed().as_secs_f64()) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umfang_passt_sich_an() {
        assert_eq!(umfang(0), None);
        assert_eq!(umfang(100 << 20), None);
        assert_eq!(umfang(2 << 30), Some(1 << 29));
        assert_eq!(umfang(64 << 30), Some(1 << 30));
    }

    #[test]
    fn falsche_stellen_werden_gefunden() {
        let mut feld = vec![0u64; 1000];
        for durchgang in 0..4 {
            schreiben(&mut feld, 500, durchgang);
            assert_eq!(pruefen(&feld, 500, durchgang), 0);
        }
        feld[7] ^= 1 << 40;
        feld[900] = 0;
        assert_eq!(pruefen(&feld, 500, 3), 2);
    }
}
