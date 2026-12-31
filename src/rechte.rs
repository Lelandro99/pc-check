//! Holt Werte, für die Windows Administratorrechte verlangt.
//!
//! Das Programm selbst läuft ohne besondere Rechte. Nur für SATA-Laufwerke
//! startet es sich nach der Windows-Abfrage kurz ein zweites Mal. Dieser Helfer
//! liest die Werte und das Tempo der übrigen Laufwerke, schickt beides zurück
//! und beendet sich. Er schreibt keine Dateien.

use crate::werte::{Art, Gesundheit, Lesetempo};
use crate::{laufwerke, sammeln, tempo, zeit};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND, SECURITY_IDENTIFICATION};
use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

#[derive(Default, Serialize, Deserialize)]
pub struct Messung {
    pub gesundheit: Option<Gesundheit>,
    pub tempo: Option<Lesetempo>,
}

type Ergebnis = HashMap<u32, Messung>;

const HOECHSTENS: u64 = 4 << 20;

pub fn ist_admin() -> bool {
    let mut marke = std::ptr::null_mut();
    let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut benutzt = 0;
    // SAFETY: Alle Zeiger zeigen auf lebende Werte der angegebenen Größe,
    // der Griff wird nach Gebrauch geschlossen.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut marke) == 0 {
            return false;
        }
        let groesse = size_of::<TOKEN_ELEVATION>() as u32;
        let gut = GetTokenInformation(marke, TokenElevation, (&raw mut e).cast(), groesse, &mut benutzt);
        CloseHandle(marke);
        gut != 0 && e.TokenIsElevated != 0
    }
}

/// Liest alle Laufwerke, die einen ATA-Befehl brauchen, und das Lesetempo der
/// Laufwerke ohne Windows. Klappt nur als Administrator.
pub fn direkt() -> Ergebnis {
    let (platten, _) = sammeln::platten();
    let system = std::env::var("SystemDrive").ok().and_then(|b| laufwerke::nummer_von(&b));
    platten
        .into_iter()
        .filter_map(|l| {
            let gesundheit = l.offen().then(|| laufwerke::sata(l.nummer, &l.name, l.art == Art::Ssd)).flatten();
            // Ohne bekanntes Systemlaufwerk lieber gar nicht roh lesen.
            let andere = system.is_some_and(|s| s != l.nummer) && !l.virtuell && !l.usb;
            let tempo = andere.then(|| tempo::roh(l.nummer, l.bytes)).flatten();
            (gesundheit.is_some() || tempo.is_some()).then_some((l.nummer, Messung { gesundheit, tempo }))
        })
        .collect()
}

fn pfad(kennung: &str) -> Option<String> {
    let gueltig = !kennung.is_empty() && kennung.len() <= 40 && kennung.chars().all(|z| z.is_ascii_digit() || z == '-');
    gueltig.then(|| format!(r"\\.\pipe\pc-control-{kennung}"))
}

fn breit(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

fn leitung(kennung: &str) -> Option<File> {
    let name = breit(pfad(kennung)?);
    // SAFETY: Der Name endet mit null, ohne eigene Rechte gilt der Schutz von Windows.
    let griff = unsafe {
        CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_REJECT_REMOTE_CLIENTS, 1, 0, 1 << 16, 0, std::ptr::null())
    };
    // SAFETY: Der Griff ist gültig und gehört ab hier allein dieser Datei.
    (griff != INVALID_HANDLE_VALUE).then(|| unsafe { File::from_raw_handle(griff) })
}

/// Wartet im Hintergrund auf den Helfer und liest, was er schickt.
fn lauschen(leitung: File) -> mpsc::Receiver<Ergebnis> {
    let (senden, empfangen) = mpsc::channel();
    std::thread::spawn(move || {
        // SAFETY: Der Griff ist gültig. Ist der Helfer schon da, meldet Windows
        // einen Fehler, das Lesen klappt trotzdem. Deshalb zählt nur das Lesen.
        unsafe { ConnectNamedPipe(leitung.as_raw_handle(), std::ptr::null_mut()) };
        let mut daten = Vec::new();
        let _ = leitung.take(HOECHSTENS).read_to_end(&mut daten);
        let _ = senden.send(serde_json::from_slice(&daten).unwrap_or_default());
    });
    empfangen
}

fn schicken(kennung: &str, ergebnis: &Ergebnis) -> std::io::Result<()> {
    let pfad = pfad(kennung).ok_or(std::io::ErrorKind::InvalidInput)?;
    // Die Gegenseite darf die Rechte dieses Helfers nicht übernehmen.
    let mut ziel = OpenOptions::new().write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(pfad)?;
    ziel.write_all(&serde_json::to_vec(ergebnis)?)
}

/// Läuft im zweiten Programmstart mit Administratorrechten.
pub fn helfer(kennung: &str) -> bool {
    schicken(kennung, &direkt()).is_ok()
}

/// Fragt den Nutzer über Windows nach Administratorrechten. `None` heißt abgelehnt.
pub fn holen() -> Option<Ergebnis> {
    let kennung = format!("{}-{}", std::process::id(), zeit::jetzt());
    let antwort = lauschen(leitung(&kennung)?);
    let programm = breit(std::env::current_exe().ok()?);
    let (befehl, angaben) = (breit("runas"), breit(format!("--helfer {kennung}")));
    // SAFETY: Die Struktur besteht aus Zahlen und Zeigern, null ist gültig.
    let mut start: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    start.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    start.fMask = SEE_MASK_NOCLOSEPROCESS;
    start.lpVerb = befehl.as_ptr();
    start.lpFile = programm.as_ptr();
    start.lpParameters = angaben.as_ptr();
    start.nShow = SW_HIDE;
    // SAFETY: Alle Texte enden mit null und leben über den Aufruf hinaus.
    if unsafe { ShellExecuteExW(&mut start) } == 0 || start.hProcess.is_null() {
        return None;
    }
    // SAFETY: Windows übergibt den Griff, er wird genau einmal geschlossen.
    let prozess = unsafe { OwnedHandle::from_raw_handle(start.hProcess) };
    let beginn = Instant::now();
    while beginn.elapsed() < Duration::from_secs(60) {
        // SAFETY: Der Griff ist gültig.
        let fertig = unsafe { WaitForSingleObject(prozess.as_raw_handle(), 0) } == WAIT_OBJECT_0;
        // Nach dem Ende des Helfers können die Daten noch unterwegs sein.
        let warten = Duration::from_millis(if fertig { 2000 } else { 200 });
        match antwort.recv_timeout(warten) {
            Ok(ergebnis) => return Some(ergebnis),
            Err(_) if fertig => break,
            Err(_) => {}
        }
    }
    Some(Ergebnis::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helfer_und_programm_verstehen_sich() {
        let kennung = format!("{}-1", std::process::id());
        let antwort = lauschen(leitung(&kennung).unwrap());
        let g = Gesundheit { verbraucht: Some(7), geschrieben: Some(u64::MAX), ..Default::default() };
        schicken(&kennung, &Ergebnis::from([(3, Messung { gesundheit: Some(g), tempo: None })])).unwrap();
        let da = antwort.recv_timeout(Duration::from_secs(5)).unwrap();
        let g = da[&3].gesundheit.as_ref().unwrap();
        assert_eq!((g.verbraucht, g.geschrieben), (Some(7), Some(u64::MAX)));
    }

    #[test]
    fn schneller_helfer_geht_nicht_verloren() {
        let kennung = format!("{}-2", std::process::id());
        let l = leitung(&kennung).unwrap();
        schicken(&kennung, &Ergebnis::from([(0, Messung::default())])).unwrap();
        assert_eq!(lauschen(l).recv_timeout(Duration::from_secs(5)).unwrap().len(), 1);
    }

    #[test]
    fn fremde_ziele_werden_abgelehnt() {
        for k in ["", "..\\x", "1\\..\\..\\C:", "abc", "1 2"] {
            assert!(pfad(k).is_none(), "{k}");
        }
    }
}
