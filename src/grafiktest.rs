//! Kurzer Rechentest für jede Grafikkarte mit einem Compute-Shader von Direct3D 11.
//!
//! Jeder Auftrag an die Karte ist klein, damit Windows den Treiber nicht
//! zurücksetzt. Gerechnet wird nur mit Ganzzahlen, deshalb muss jede Karte
//! genau dasselbe Ergebnis liefern wie der Prozessor.
//! Die Bibliotheken werden nur aus dem Systemordner geladen.

use crate::grafik::Messer;
use crate::werte::{Grafik, Grafiktest, Nvidia};
use std::ffi::{CStr, c_void};
use std::io::Write;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::{DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1, IDXGIFactory1};
use windows::core::{Interface, PCSTR};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

const GRUPPEN: u32 = 1024;
const WERTE: u32 = GRUPPEN * 64;
const SCHRITTE: u32 = 512;
const ZEIT: Duration = Duration::from_secs(5);
/// Ohne Antwort der Karte nach dieser Zeit wird abgebrochen.
const GEDULD: Duration = Duration::from_secs(3);
/// Rückfallgrenze, falls die Karte keine eigene nennt.
const ZU_HEISS: u32 = 92;

const SHADER: &str = "\
RWStructuredBuffer<uint> aus : register(u0);
cbuffer Angaben : register(b0) { uint schritte; uint3 frei; };
[numthreads(64, 1, 1)]
void haupt(uint3 id : SV_DispatchThreadID) {
    uint x = id.x * 2654435761u + 1u;
    [loop] for (uint i = 0; i < schritte; i++) {
        x = x * 1664525u + 1013904223u;
        x ^= x >> 13;
    }
    aus[id.x] = x;
}";

/// Dieselbe Rechnung wie im Shader, für den Vergleich.
fn soll(stelle: u32) -> u32 {
    let mut x = stelle.wrapping_mul(2_654_435_761).wrapping_add(1);
    for _ in 0..SCHRITTE {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        x ^= x >> 13;
    }
    x
}

type Fabrik = unsafe extern "system" fn(*const windows::core::GUID, *mut *mut c_void) -> i32;
type Geraet = unsafe extern "system" fn(
    *mut c_void,
    i32,
    *mut c_void,
    u32,
    *const D3D_FEATURE_LEVEL,
    u32,
    u32,
    *mut *mut c_void,
    *mut D3D_FEATURE_LEVEL,
    *mut *mut c_void,
) -> i32;
type Uebersetzen =
    unsafe extern "system" fn(*const c_void, usize, PCSTR, *const c_void, *mut c_void, PCSTR, PCSTR, u32, u32, *mut *mut c_void, *mut *mut c_void) -> i32;

/// Holt eine Funktion aus einer Bibliothek im Systemordner.
///
/// # Safety
/// `F` muss genau zur Funktion mit diesem Namen passen.
unsafe fn funktion<F: Copy>(bibliothek: &str, name: &CStr) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    let datei: Vec<u16> = bibliothek.encode_utf16().chain([0]).collect();
    // SAFETY: Beide Texte enden mit null. Den passenden Typ sichert der Aufrufer zu.
    unsafe {
        let griff = LoadLibraryExW(datei.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if griff.is_null() {
            return None;
        }
        let zeiger = GetProcAddress(griff, name.as_ptr().cast())?;
        Some(std::mem::transmute_copy::<_, F>(&zeiger))
    }
}

/// Alle echten Grafikkarten mit ihrem Namen.
fn karten() -> Vec<(String, IDXGIAdapter1)> {
    let mut liste = Vec::new();
    // SAFETY: Die Form folgt der Beschreibung von Microsoft.
    let Some(anlegen) = (unsafe { funktion::<Fabrik>("dxgi.dll", c"CreateDXGIFactory1") }) else { return liste };
    let mut roh = std::ptr::null_mut();
    // SAFETY: Kennung und Ziel passen zusammen.
    if unsafe { anlegen(&IDXGIFactory1::IID, &mut roh) } < 0 || roh.is_null() {
        return liste;
    }
    // SAFETY: Windows hat gerade diese Schnittstelle übergeben.
    let fabrik = unsafe { IDXGIFactory1::from_raw(roh) };
    for n in 0..16 {
        // SAFETY: Die Fabrik ist gültig.
        let Ok(karte) = (unsafe { fabrik.EnumAdapters1(n) }) else { break };
        // SAFETY: Die Karte ist gültig.
        let Ok(d) = (unsafe { karte.GetDesc1() }) else { continue };
        // 0x1414 mit 0x8C ist der Ersatztreiber von Windows, der auf dem Prozessor rechnet.
        if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || (d.VendorId, d.DeviceId) == (0x1414, 0x8C) {
            continue;
        }
        let ende = d.Description.iter().position(|z| *z == 0).unwrap_or(d.Description.len());
        let name = String::from_utf16_lossy(&d.Description[..ende]);
        if !liste.iter().any(|(n, _)| n == &name) {
            liste.push((name, karte));
        }
    }
    liste
}

struct Aufbau {
    geraet: ID3D11Device,
    befehle: ID3D11DeviceContext,
    ergebnis: ID3D11Buffer,
    abholung: ID3D11Buffer,
    marke: ID3D11Query,
}

impl Aufbau {
    fn neu(karte: &IDXGIAdapter1, code: &[u8]) -> Option<Aufbau> {
        // SAFETY: Die Form folgt der Beschreibung von Microsoft.
        let anlegen = unsafe { funktion::<Geraet>("d3d11.dll", c"D3D11CreateDevice") }?;
        let stufe = D3D_FEATURE_LEVEL_11_0;
        let (mut g, mut c) = (std::ptr::null_mut(), std::ptr::null_mut());
        let art = D3D_DRIVER_TYPE_UNKNOWN.0;
        // SAFETY: Alle Zeiger zeigen auf lebende Werte.
        let antwort = unsafe { anlegen(karte.as_raw(), art, std::ptr::null_mut(), 0, &stufe, 1, D3D11_SDK_VERSION, &mut g, std::ptr::null_mut(), &mut c) };
        if antwort < 0 || g.is_null() || c.is_null() {
            return None;
        }
        // SAFETY: Windows hat gerade diese Schnittstellen übergeben. Alle Beschreibungen
        // und Zeiger unten gehören zusammen und leben über die Aufrufe hinaus.
        unsafe {
            let geraet = ID3D11Device::from_raw(g);
            let befehle = ID3D11DeviceContext::from_raw(c);
            let bytes = WERTE * 4;
            let puffer = |groesse: u32, nutzung, bindung: u32, zugriff: u32, art: u32, schritt: u32, start: Option<&[u32; 4]>| {
                let d = D3D11_BUFFER_DESC {
                    ByteWidth: groesse,
                    Usage: nutzung,
                    BindFlags: bindung,
                    CPUAccessFlags: zugriff,
                    MiscFlags: art,
                    StructureByteStride: schritt,
                };
                let daten = start.map(|s| D3D11_SUBRESOURCE_DATA { pSysMem: s.as_ptr().cast(), SysMemPitch: 0, SysMemSlicePitch: 0 });
                let mut b = None;
                geraet.CreateBuffer(&d, daten.as_ref().map(std::ptr::from_ref), Some(&mut b)).ok()?;
                b
            };
            let strukturiert = D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32;
            let ergebnis = puffer(bytes, D3D11_USAGE_DEFAULT, D3D11_BIND_UNORDERED_ACCESS.0 as u32, 0, strukturiert, 4, None)?;
            let abholung = puffer(bytes, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0, 0, None)?;
            let fest = puffer(16, D3D11_USAGE_DEFAULT, D3D11_BIND_CONSTANT_BUFFER.0 as u32, 0, 0, 0, Some(&[SCHRITTE, 0, 0, 0]))?;
            let mut sicht = None;
            geraet.CreateUnorderedAccessView(&ergebnis, None, Some(&mut sicht)).ok()?;
            let mut programm = None;
            geraet.CreateComputeShader(code, None, Some(&mut programm)).ok()?;
            let mut marke = None;
            geraet.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut marke)).ok()?;
            befehle.CSSetShader(&programm?, None);
            befehle.CSSetConstantBuffers(0, Some(&[Some(fest)]));
            befehle.CSSetUnorderedAccessViews(0, 1, Some(&sicht), None);
            Some(Aufbau { geraet, befehle, ergebnis, abholung, marke: marke? })
        }
    }

    /// Gibt so viele Aufträge ab und wartet, bis die Karte damit fertig ist.
    fn rechnen(&self, anzahl: u32) -> bool {
        // SAFETY: Alle Objekte gehören zum selben Gerät.
        unsafe {
            for _ in 0..anzahl {
                self.befehle.Dispatch(GRUPPEN, 1, 1);
                // Jeder Auftrag geht einzeln an die Karte.
                self.befehle.Flush();
            }
            self.befehle.End(&self.marke);
            self.befehle.Flush();
        }
        let beginn = Instant::now();
        loop {
            let mut fertig = 0i32;
            // SAFETY: Das Ziel ist so groß wie angegeben. Die Schnittstelle meldet „noch nicht“
            // ebenfalls als Erfolg, deshalb zählt nur der geschriebene Wert.
            let antwort = unsafe { self.befehle.GetData(&self.marke, Some((&raw mut fertig).cast()), 4, 0) };
            if antwort.is_ok() && fertig != 0 {
                return true;
            }
            if antwort.is_err() || beginn.elapsed() > GEDULD {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Holt das Ergebnis und zählt falsche Werte.
    fn pruefen(&self, erwartet: &[u32]) -> Option<u64> {
        // SAFETY: Beide Puffer sind gleich groß. Nach Map liegt an der Adresse genau
        // diese Größe, und nach Unmap wird nicht mehr gelesen.
        unsafe {
            self.befehle.CopyResource(&self.abholung, &self.ergebnis);
            let mut ort = D3D11_MAPPED_SUBRESOURCE::default();
            self.befehle.Map(&self.abholung, 0, D3D11_MAP_READ, 0, Some(&mut ort)).ok()?;
            let ist = std::slice::from_raw_parts(ort.pData as *const u32, erwartet.len());
            let falsch = ist.iter().zip(erwartet).filter(|(a, b)| a != b).count() as u64;
            self.befehle.Unmap(&self.abholung, 0);
            Some(falsch)
        }
    }

    fn zurueckgesetzt(&self) -> bool {
        // SAFETY: Das Gerät ist gültig.
        unsafe { self.geraet.GetDeviceRemovedReason() }.is_err()
    }
}

fn uebersetzen() -> Option<Vec<u8>> {
    // SAFETY: Die Form folgt der Beschreibung von Microsoft.
    let f = unsafe { funktion::<Uebersetzen>("d3dcompiler_47.dll", c"D3DCompile") }?;
    let (mut code, mut meldung) = (std::ptr::null_mut(), std::ptr::null_mut());
    let null = std::ptr::null();
    // SAFETY: Die Texte enden mit null, die Längen stimmen.
    let antwort = unsafe {
        f(
            SHADER.as_ptr().cast(),
            SHADER.len(),
            PCSTR::null(),
            null,
            std::ptr::null_mut(),
            PCSTR(c"haupt".as_ptr().cast()),
            PCSTR(c"cs_5_0".as_ptr().cast()),
            0,
            0,
            &mut code,
            &mut meldung,
        )
    };
    // SAFETY: Was nicht null ist, gehört uns und wird beim Verlassen freigegeben.
    let _meldung = (!meldung.is_null()).then(|| unsafe { ID3DBlob::from_raw(meldung) });
    if antwort < 0 || code.is_null() {
        return None;
    }
    // SAFETY: Windows hat gerade diese Schnittstelle übergeben, Zeiger und Länge gehören zusammen.
    unsafe {
        let blob = ID3DBlob::from_raw(code);
        Some(std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()).to_vec())
    }
}

/// Rechnet rund fünf Sekunden und liest dabei die Werte der Karte mit.
fn belasten(a: &Aufbau, erwartet: &[u32], name: &str, messer: Option<&mut Messer<'_>>, dauer: Duration) -> (Grafiktest, Nvidia) {
    let mut t = Grafiktest::default();
    let mut werte = Nvidia::default();
    let mut messer = messer;
    let beginn = Instant::now();
    let (mut anzahl, mut auftraege, mut zuletzt) = (1u32, 0u64, beginn - Duration::from_secs(1));
    while beginn.elapsed() < dauer {
        let start = Instant::now();
        if !a.rechnen(anzahl) {
            t.problem = Some("Die Karte hat nicht rechtzeitig geantwortet.".into());
            break;
        }
        auftraege += u64::from(anzahl);
        let gebraucht = start.elapsed();
        // Zusammen etwa 20 Millisekunden je Runde, ein einzelner Auftrag bleibt viel kürzer.
        if gebraucht < Duration::from_millis(12) {
            anzahl = (anzahl * 2).min(256);
        } else if gebraucht > Duration::from_millis(30) {
            anzahl = (anzahl / 2).max(1);
        }
        if zuletzt.elapsed() >= Duration::from_millis(250) {
            zuletzt = Instant::now();
            match a.pruefen(erwartet) {
                Some(n) => t.fehler += n,
                None => {
                    t.problem = Some("Das Ergebnis ließ sich nicht zurücklesen.".into());
                    break;
                }
            }
            if let Some(m) = messer.as_deref_mut()
                && let Some(grad) = m.messen(&mut werte)
            {
                t.temperatur = t.temperatur.max(Some(grad));
                if grad >= werte.temperatur_grenze.map_or(ZU_HEISS, |g| g.saturating_sub(2).min(95)) {
                    t.abgebrochen = true;
                    break;
                }
            }
            print!("\r  Grafikkarte {name}: noch {:.0} s   ", dauer.saturating_sub(beginn.elapsed()).as_secs_f32().ceil());
            let _ = std::io::stdout().flush();
        }
    }
    t.tempo = (auftraege * u64::from(WERTE) * u64::from(SCHRITTE)) as f64 / beginn.elapsed().as_secs_f64() / 1e9;
    t.zurueckgesetzt = a.zurueckgesetzt();
    println!("\r  Grafikkarte {name}: fertig      ");
    (t, werte)
}

/// Testet höchstens zwei Karten und trägt die Ergebnisse bei den passenden ein.
pub fn testen(grafik: &mut [Grafik], messer: &mut [Messer<'_>]) {
    let karten = karten();
    if karten.is_empty() {
        return;
    }
    let code = uebersetzen();
    let erwartet: Vec<u32> = (0..WERTE).map(soll).collect();
    let dauer = if karten.len() > 1 { ZEIT * 4 / 5 } else { ZEIT };
    for (name, karte) in karten.into_iter().take(2) {
        let Some(g) = grafik.iter_mut().find(|g| g.test.is_none() && (g.name.contains(&name) || name.contains(&g.name))) else { continue };
        let aufbau = code.as_deref().and_then(|c| Aufbau::neu(&karte, c));
        let Some(a) = aufbau else {
            g.test =
                Some(Grafiktest { problem: Some("Die Karte oder ihr Treiber kann Direct3D 11 nicht in der nötigen Stufe.".into()), ..Default::default() });
            continue;
        };
        let m = messer.iter_mut().find(|m| name.contains(m.name()) || m.name().contains(&name));
        let (test, werte) = belasten(&a, &erwartet, &g.name, m, dauer);
        g.temperatur = g.temperatur.max(test.temperatur);
        crate::grafik::unter_last(g, werte);
        g.test = Some(test);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechnung_fuer_den_vergleich() {
        assert_ne!(soll(0), soll(1));
        assert_eq!(soll(12), soll(12));
    }
}
