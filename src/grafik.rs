//! Bildschirme und Messwerte von NVIDIA-Grafikkarten.

use crate::werte::{Bildschirm, Grafik};
use std::ffi::{CStr, c_char, c_void};
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::Graphics::Gdi::{
    DEVMODEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, EnumDisplayDevicesW, EnumDisplaySettingsW,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

fn modus(geraet: &[u16], nummer: u32) -> Option<DEVMODEW> {
    // SAFETY: DEVMODEW besteht nur aus Zahlen, null ist gültig.
    let mut m: DEVMODEW = unsafe { std::mem::zeroed() };
    m.dmSize = size_of::<DEVMODEW>() as u16;
    // SAFETY: Der Name endet mit null, die Struktur kennt ihre Größe.
    let gut = unsafe { EnumDisplaySettingsW(geraet.as_ptr(), nummer, &mut m) };
    (gut != 0).then_some(m)
}

pub fn bildschirme() -> Vec<Bildschirm> {
    let mut liste = Vec::new();
    for n in 0..32 {
        // SAFETY: DISPLAY_DEVICEW besteht nur aus Zahlen, null ist gültig.
        let mut g: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        g.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        // SAFETY: Die Struktur kennt ihre Größe, ein leerer Name fragt alle Geräte ab.
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), n, &mut g, 0) } == 0 {
            break;
        }
        if g.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue;
        }
        let Some(jetzt) = modus(&g.DeviceName, ENUM_CURRENT_SETTINGS) else { continue };
        let (breite, hoehe) = (jetzt.dmPelsWidth, jetzt.dmPelsHeight);
        let hoechste = (0..10_000)
            .map_while(|i| modus(&g.DeviceName, i))
            .filter(|m| (m.dmPelsWidth, m.dmPelsHeight) == (breite, hoehe))
            .map(|m| m.dmDisplayFrequency)
            .max();
        // 0 und 1 bedeuten „Standard des Geräts“ und sind keine echte Angabe.
        if jetzt.dmDisplayFrequency > 1 {
            liste.push(Bildschirm { breite, hoehe, hertz: jetzt.dmDisplayFrequency, hertz_moeglich: hoechste.unwrap_or(0).max(jetzt.dmDisplayFrequency) });
        }
    }
    liste
}

type Karte = *mut c_void;

struct Nvml(HMODULE);

impl Nvml {
    /// Sucht eine Funktion in der geladenen Bibliothek.
    ///
    /// # Safety
    /// `F` muss genau zur Funktion mit diesem Namen passen.
    unsafe fn funktion<F: Copy>(&self, name: &CStr) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<usize>()) };
        // SAFETY: Der Name endet mit null. Den passenden Typ sichert der Aufrufer zu.
        unsafe {
            let zeiger = GetProcAddress(self.0, name.as_ptr().cast())?;
            Some(std::mem::transmute_copy::<_, F>(&zeiger))
        }
    }

    fn zahl(&self, name: &CStr, karte: Karte) -> Option<u32> {
        // SAFETY: Alle so gerufenen Funktionen haben die Form (Karte, *u32) -> int.
        unsafe {
            let f: unsafe extern "C" fn(Karte, *mut u32) -> i32 = self.funktion(name)?;
            let mut wert = 0;
            (f(karte, &mut wert) == 0).then_some(wert)
        }
    }
}

/// Fragt die Bibliothek des NVIDIA-Treibers. Ohne NVIDIA-Karte bleibt die Liste leer.
pub fn nvidia() -> Vec<Grafik> {
    lesen().unwrap_or_default()
}

fn lesen() -> Option<Vec<Grafik>> {
    let name: Vec<u16> = "nvml.dll\0".encode_utf16().collect();
    // SAFETY: Der Name endet mit null. Gesucht wird nur im Systemordner, damit
    // keine fremde Datei neben dem Programm geladen wird.
    let griff = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if griff.is_null() {
        return None;
    }
    let n = Nvml(griff);
    let mut liste = Vec::new();
    // SAFETY: Alle Formen folgen der Beschreibung von NVIDIA (nvml.h).
    unsafe {
        let start: unsafe extern "C" fn() -> i32 = n.funktion(c"nvmlInit_v2")?;
        let anzahl: unsafe extern "C" fn(*mut u32) -> i32 = n.funktion(c"nvmlDeviceGetCount_v2")?;
        let holen: unsafe extern "C" fn(u32, *mut Karte) -> i32 = n.funktion(c"nvmlDeviceGetHandleByIndex_v2")?;
        let taufen: unsafe extern "C" fn(Karte, *mut c_char, u32) -> i32 = n.funktion(c"nvmlDeviceGetName")?;
        let waerme: unsafe extern "C" fn(Karte, i32, *mut u32) -> i32 = n.funktion(c"nvmlDeviceGetTemperature")?;
        let speicher: unsafe extern "C" fn(Karte, *mut [u64; 3]) -> i32 = n.funktion(c"nvmlDeviceGetMemoryInfo")?;
        let ende: unsafe extern "C" fn() -> i32 = n.funktion(c"nvmlShutdown")?;
        if start() != 0 {
            return None;
        }
        let mut karten = 0;
        anzahl(&mut karten);
        for i in 0..karten {
            let mut karte: Karte = std::ptr::null_mut();
            if holen(i, &mut karte) != 0 {
                continue;
            }
            let mut text = [0 as c_char; 96];
            taufen(karte, text.as_mut_ptr(), text.len() as u32 - 1);
            let mut grad = 0;
            let warm = waerme(karte, 0, &mut grad) == 0;
            let mut platz = [0u64; 3];
            let belegt = speicher(karte, &mut platz) == 0;
            liste.push(Grafik {
                name: CStr::from_ptr(text.as_ptr()).to_string_lossy().into_owned(),
                temperatur: warm.then_some(grad),
                luefter: n.zahl(c"nvmlDeviceGetFanSpeed", karte),
                speicher: belegt.then_some(platz[0]),
                speicher_belegt: belegt.then_some(platz[2]),
                leitungen: n.zahl(c"nvmlDeviceGetCurrPcieLinkWidth", karte).zip(n.zahl(c"nvmlDeviceGetMaxPcieLinkWidth", karte)),
                ..Default::default()
            });
        }
        ende();
    }
    Some(liste)
}

/// Trägt die Messwerte bei den passenden Karten ein.
pub fn ergaenzen(karten: &mut [Grafik], gemessen: Vec<Grafik>) {
    for g in gemessen {
        let passt = |k: &&mut Grafik| k.temperatur.is_none() && (k.name.contains(&g.name) || g.name.contains(&k.name));
        if let Some(k) = karten.iter_mut().find(passt) {
            (k.temperatur, k.luefter, k.speicher) = (g.temperatur, g.luefter, g.speicher);
            (k.speicher_belegt, k.leitungen) = (g.speicher_belegt, g.leitungen);
        }
    }
}
