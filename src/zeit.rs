//! Kleine Datumsrechnung, damit keine große Bibliothek nötig ist.

use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

pub const TAG: i64 = 86_400;

/// Tage seit dem 1. Januar 1970.
fn tage(jahr: i64, monat: i64, tag: i64) -> i64 {
    let j = if monat <= 2 { jahr - 1 } else { jahr };
    let aera = j.div_euclid(400);
    let im_jahr = (153 * ((monat + 9) % 12) + 2) / 5 + tag - 1;
    let jj = j.rem_euclid(400);
    aera * 146_097 + jj * 365 + jj / 4 - jj / 100 + im_jahr - 719_468
}

fn kalender(tage: i64) -> (i64, i64, i64) {
    let z = tage + 719_468;
    let aera = z.div_euclid(146_097);
    let t = z.rem_euclid(146_097);
    let jj = (t - t / 1460 + t / 36_524 - t / 146_096) / 365;
    let im_jahr = t - (365 * jj + jj / 4 - jj / 100);
    let m = (5 * im_jahr + 2) / 153;
    let monat = if m < 10 { m + 3 } else { m - 9 };
    let jahr = aera * 400 + jj + i64::from(monat <= 2);
    (jahr, monat, im_jahr - (153 * m + 2) / 5 + 1)
}

fn zusammen(j: i64, m: i64, t: i64, h: i64, min: i64, s: i64) -> Option<i64> {
    let gueltig = (1601..=9999).contains(&j) && (1..=12).contains(&m) && (1..=31).contains(&t);
    gueltig.then(|| tage(j, m, t) * TAG + h * 3600 + min * 60 + s)
}

/// Datum aus WMI, zum Beispiel `20261229023600.000000+060`.
pub fn aus_cim(text: &str) -> Option<i64> {
    let teil = |a: usize, b: usize| text.get(a..b)?.parse::<i64>().ok();
    let versatz = text.get(21..).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let ort = zusammen(teil(0, 4)?, teil(4, 6)?, teil(6, 8)?, teil(8, 10)?, teil(10, 12)?, teil(12, 14)?)?;
    Some(ort - versatz * 60)
}

/// Datum aus der Ereignisanzeige, zum Beispiel `2026-12-29T02:36:00.1234567Z`.
pub fn aus_iso(text: &str) -> Option<i64> {
    let teil = |a: usize, b: usize| text.get(a..b)?.parse::<i64>().ok();
    zusammen(teil(0, 4)?, teil(5, 7)?, teil(8, 10)?, teil(11, 13)?, teil(14, 16)?, teil(17, 19)?)
}

/// Datum aus der Liste der Windows-Updates, zum Beispiel `12/9/2026`.
pub fn aus_us(text: &str) -> Option<i64> {
    let mut t = text.trim().split('/').map(|t| t.parse::<i64>().ok());
    let (m, tag, j) = (t.next()??, t.next()??, t.next()??);
    zusammen(j, m, tag, 12, 0, 0)
}

pub fn jetzt() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Sekunden, um die die Ortszeit vor der Weltzeit liegt.
fn versatz() -> i64 {
    static VERSATZ: OnceLock<i64> = OnceLock::new();
    *VERSATZ.get_or_init(|| {
        // SAFETY: Die Struktur besteht nur aus Zahlen, null ist gültig.
        let mut zone: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: Windows füllt die Struktur, der Zeiger ist gültig.
        let art = unsafe { GetTimeZoneInformation(&mut zone) };
        let zusatz = if art == 2 { zone.DaylightBias } else { zone.StandardBias };
        -i64::from(zone.Bias + zusatz) * 60
    })
}

pub fn datum(unix: i64) -> String {
    let (j, m, t) = kalender((unix + versatz()).div_euclid(TAG));
    format!("{t:02}.{m:02}.{j}")
}

pub fn uhrzeit(unix: i64) -> String {
    let s = (unix + versatz()).rem_euclid(TAG);
    format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// Für Dateinamen: `2026-12-29_0236`.
pub fn dateiname(unix: i64) -> String {
    let (j, m, t) = kalender((unix + versatz()).div_euclid(TAG));
    format!("{j}-{m:02}-{t:02}_{}", uhrzeit(unix).replace(':', ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kalender_und_tage_passen_zusammen() {
        assert_eq!(tage(1970, 1, 1), 0);
        assert_eq!(tage(2026, 12, 29), 20_816);
        for t in (-200_000..200_000).step_by(17) {
            let (j, m, tag) = kalender(t);
            assert_eq!(tage(j, m, tag), t);
        }
    }

    #[test]
    fn liest_alle_schreibweisen() {
        let soll = 20_816 * TAG + 3600 + 36 * 60;
        assert_eq!(aus_cim("20261229023600.000000+060"), Some(soll));
        assert_eq!(aus_iso("2026-12-29T01:36:00.1234567Z"), Some(soll));
        assert_eq!(aus_us("12/29/2026"), Some(20_816 * TAG + 12 * 3600));
        assert_eq!(aus_cim(""), None);
        assert_eq!(aus_us("29.12.2026"), None);
        assert_eq!(aus_iso("ä026-12-29T01:36:00"), None);
    }
}
