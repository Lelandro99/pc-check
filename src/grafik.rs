//! Bildschirme und Messwerte von NVIDIA-Grafikkarten.

use crate::werte::{Bildschirm, Grafik, Nvidia};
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

    /// Für Funktionen mit einer Auswahl vor dem Ergebnis, etwa welcher Takt.
    fn auswahl(&self, name: &CStr, karte: Karte, welche: i32) -> Option<u32> {
        // SAFETY: Alle so gerufenen Funktionen haben die Form (Karte, int, *u32) -> int.
        unsafe {
            let f: unsafe extern "C" fn(Karte, i32, *mut u32) -> i32 = self.funktion(name)?;
            let mut wert = 0;
            (f(karte, welche, &mut wert) == 0).then_some(wert)
        }
    }

    fn lang(&self, name: &CStr, karte: Karte) -> Option<u64> {
        // SAFETY: Die Funktion hat die Form (Karte, *u64) -> int.
        unsafe {
            let f: unsafe extern "C" fn(Karte, *mut u64) -> i32 = self.funktion(name)?;
            let mut wert = 0;
            (f(karte, &mut wert) == 0).then_some(wert)
        }
    }

    fn auslastung(&self, karte: Karte) -> Option<u32> {
        // SAFETY: NVIDIA füllt zwei Zahlen: Rechenwerk und Speicher.
        unsafe {
            let f: unsafe extern "C" fn(Karte, *mut [u32; 2]) -> i32 = self.funktion(c"nvmlDeviceGetUtilizationRates")?;
            let mut wert = [0; 2];
            (f(karte, &mut wert) == 0).then_some(wert[0])
        }
    }

    /// Nicht korrigierbare Speicherfehler seit dem Start. Karten ohne Fehlerkorrektur melden nichts.
    fn speicherfehler(&self, karte: Karte) -> Option<u64> {
        // SAFETY: Form laut nvml.h: (Karte, Fehlerart, Zählerart, *u64) -> int.
        unsafe {
            let f: unsafe extern "C" fn(Karte, i32, i32, *mut u64) -> i32 = self.funktion(c"nvmlDeviceGetTotalEccErrors")?;
            let mut wert = 0;
            (f(karte, 1, 0, &mut wert) == 0).then_some(wert)
        }
    }

    fn werte(&self, k: Karte) -> Nvidia {
        Nvidia {
            takt: self.auswahl(c"nvmlDeviceGetClockInfo", k, 0),
            takt_hoechstens: self.auswahl(c"nvmlDeviceGetMaxClockInfo", k, 0),
            speichertakt: self.auswahl(c"nvmlDeviceGetClockInfo", k, 2),
            leistung: self.zahl(c"nvmlDeviceGetPowerUsage", k),
            leistung_grenze: self.zahl(c"nvmlDeviceGetEnforcedPowerLimit", k),
            drosselung: self.lang(c"nvmlDeviceGetCurrentClocksThrottleReasons", k),
            // 1 ist die Schwelle, ab der die Karte bremst.
            temperatur_grenze: self.auswahl(c"nvmlDeviceGetTemperatureThreshold", k, 1),
            generation: self.zahl(c"nvmlDeviceGetCurrPcieLinkGeneration", k).zip(self.zahl(c"nvmlDeviceGetMaxPcieLinkGeneration", k)),
            auslastung: self.auslastung(k),
            speicherfehler: self.speicherfehler(k),
        }
    }
}

/// Liest während des Grafiktests eine bestimmte Karte aus.
pub struct Messer<'a> {
    nvml: &'a Nvml,
    karte: Karte,
    name: String,
}

impl Messer<'_> {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Sammelt die höchsten Werte und die Gründe für gebremsten Takt. Liefert die Temperatur.
    pub fn messen(&mut self, sammlung: &mut Nvidia) -> Option<u32> {
        sammeln(sammlung, self.nvml.werte(self.karte));
        self.nvml.auswahl(c"nvmlDeviceGetTemperature", self.karte, 0)
    }
}

/// Behält von zwei Messungen die höheren Werte.
pub fn sammeln(s: &mut Nvidia, n: Nvidia) {
    s.takt = s.takt.max(n.takt);
    s.takt_hoechstens = s.takt_hoechstens.max(n.takt_hoechstens);
    s.speichertakt = s.speichertakt.max(n.speichertakt);
    s.leistung = s.leistung.max(n.leistung);
    s.leistung_grenze = s.leistung_grenze.max(n.leistung_grenze);
    s.drosselung = n.drosselung.map(|d| d | s.drosselung.unwrap_or(0)).or(s.drosselung);
    s.temperatur_grenze = s.temperatur_grenze.max(n.temperatur_grenze);
    s.generation = s.generation.max(n.generation);
    s.auslastung = s.auslastung.max(n.auslastung);
    s.speicherfehler = s.speicherfehler.max(n.speicherfehler);
}

/// Ersetzt die Werte aus dem Leerlauf durch die unter Last.
pub fn unter_last(g: &mut Grafik, last: Nvidia) {
    // Kam während der Last keine Messung zustande, bleibt alles beim Alten.
    if last.takt.is_some() {
        g.nvidia = last;
    }
}

/// Lädt die Bibliothek des NVIDIA-Treibers und übergibt die Karten an `tun`.
/// Ohne NVIDIA-Karte bekommt `tun` eine leere Liste.
pub fn mit_karten<T>(tun: impl FnOnce(&mut [Messer<'_>]) -> T) -> T {
    let name: Vec<u16> = "nvml.dll\0".encode_utf16().collect();
    // SAFETY: Der Name endet mit null. Gesucht wird nur im Systemordner, damit
    // keine fremde Datei neben dem Programm geladen wird.
    let griff = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let n = Nvml(griff);
    let mut liste = Vec::new();
    let mut ende: Option<unsafe extern "C" fn() -> i32> = None;
    if !griff.is_null() {
        // SAFETY: Alle Formen folgen der Beschreibung von NVIDIA (nvml.h).
        unsafe {
            let start: Option<unsafe extern "C" fn() -> i32> = n.funktion(c"nvmlInit_v2");
            if start.is_some_and(|start| start() == 0) {
                ende = n.funktion(c"nvmlShutdown");
                liste = geraete(&n).unwrap_or_default();
            }
        }
    }
    let ergebnis = tun(&mut liste);
    if let Some(ende) = ende {
        // SAFETY: Nur nach erfolgreichem Start, danach fragt niemand mehr.
        unsafe { ende() };
    }
    ergebnis
}

/// # Safety
/// NVML muss gestartet sein.
unsafe fn geraete(n: &Nvml) -> Option<Vec<Messer<'_>>> {
    let mut liste = Vec::new();
    // SAFETY: Alle Formen folgen der Beschreibung von NVIDIA (nvml.h).
    unsafe {
        let anzahl: unsafe extern "C" fn(*mut u32) -> i32 = n.funktion(c"nvmlDeviceGetCount_v2")?;
        let holen: unsafe extern "C" fn(u32, *mut Karte) -> i32 = n.funktion(c"nvmlDeviceGetHandleByIndex_v2")?;
        let taufen: unsafe extern "C" fn(Karte, *mut c_char, u32) -> i32 = n.funktion(c"nvmlDeviceGetName")?;
        let mut karten = 0;
        anzahl(&mut karten);
        for i in 0..karten {
            let mut karte: Karte = std::ptr::null_mut();
            if holen(i, &mut karte) != 0 {
                continue;
            }
            let mut text = [0 as c_char; 96];
            taufen(karte, text.as_mut_ptr(), text.len() as u32 - 1);
            liste.push(Messer { nvml: n, karte, name: CStr::from_ptr(text.as_ptr()).to_string_lossy().into_owned() });
        }
    }
    Some(liste)
}

/// Werte im Leerlauf. Ohne NVIDIA-Karte bleibt die Liste leer.
pub fn nvidia() -> Vec<Grafik> {
    mit_karten(|karten| {
        karten
            .iter()
            .map(|m| {
                let (n, k) = (m.nvml, m.karte);
                let mut platz = [0u64; 3];
                // SAFETY: NVIDIA füllt drei Zahlen: gesamt, frei, belegt.
                let belegt = unsafe {
                    let f: Option<unsafe extern "C" fn(Karte, *mut [u64; 3]) -> i32> = n.funktion(c"nvmlDeviceGetMemoryInfo");
                    f.is_some_and(|f| f(k, &mut platz) == 0)
                };
                Grafik {
                    name: m.name.clone(),
                    temperatur: n.auswahl(c"nvmlDeviceGetTemperature", k, 0),
                    luefter: n.zahl(c"nvmlDeviceGetFanSpeed", k),
                    speicher: belegt.then_some(platz[0]),
                    speicher_belegt: belegt.then_some(platz[2]),
                    leitungen: n.zahl(c"nvmlDeviceGetCurrPcieLinkWidth", k).zip(n.zahl(c"nvmlDeviceGetMaxPcieLinkWidth", k)),
                    nvidia: n.werte(k),
                    ..Default::default()
                }
            })
            .collect()
    })
}

/// Trägt die Messwerte bei den passenden Karten ein.
pub fn ergaenzen(karten: &mut [Grafik], gemessen: Vec<Grafik>) {
    for g in gemessen {
        let passt = |k: &&mut Grafik| k.temperatur.is_none() && (k.name.contains(&g.name) || g.name.contains(&k.name));
        if let Some(k) = karten.iter_mut().find(passt) {
            (k.temperatur, k.luefter, k.speicher) = (g.temperatur, g.luefter, g.speicher);
            (k.speicher_belegt, k.leitungen, k.nvidia) = (g.speicher_belegt, g.leitungen, g.nvidia);
        }
    }
}
