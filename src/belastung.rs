//! Belastet den Prozessor rund zehn Sekunden lang: erst einen Kern, dann alle.
//!
//! Jeder Rechenblock hat ein festes Ergebnis. Weicht es ab, rechnet der
//! Prozessor oder der Arbeitsspeicher falsch. Nebenbei liest der Test Takt und
//! Temperaturzonen, so wie Windows sie ohne eigenen Treiber hergibt.

use crate::werte::{Prozessortest, Waerme};
use serde::Deserialize;
use std::hint::black_box;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
use wmi::{COMLibrary, WMIConnection};

/// Schritte je Rechenblock.
pub const SCHRITTE: u64 = 50_000;
/// Startwerte und die dazu bekannten Ergebnisse.
const BEKANNT: [(u64, u64); 4] = [
    (1, 0xBA6F_2BAB_30E9_6977),
    (0x0123_4567_89AB_CDEF, 0xFB72_A11B_D959_1817),
    (0xFFFF_FFFF_0000_0001, 0x1209_71F9_9CC1_9550),
    (0x5555_AAAA_3333_CCCC, 0x03BF_13B9_3606_F2BE),
];

/// Ab dieser Temperatur wird abgebrochen. Intel drosselt bei 100 °C, AMD meist bei 95 °C.
const ZU_HEISS: u32 = 99;

/// Ein Rechenblock aus Ganzzahlen, Kommazahlen und Zugriffen auf den Zwischenspeicher.
/// Nur Rechenarten, deren Ergebnis die Norm bitgenau festlegt.
pub fn block(saat: u64) -> u64 {
    let mut feld = [0u64; 2048];
    let (mut a, mut b) = (saat, 1.0f64);
    let mut c = (saat >> 40) as f64 + 2.0;
    for i in 0..SCHRITTE {
        a = a.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(i).rotate_left(23);
        let platz = (a >> 53) as usize;
        a ^= feld[platz];
        feld[platz] = feld[platz].wrapping_add(a | 1);
        b = b * 0.999_999 + (a >> 40) as f64 * 1e-7;
        c = (c + b).sqrt() + 1.0;
    }
    feld.iter().fold(a ^ b.to_bits() ^ c.to_bits().rotate_left(17), |s, w| s.rotate_left(1) ^ w)
}

/// Rechnet Blöcke, bis `halt` gesetzt ist.
fn arbeiten(nummer: usize, halt: &AtomicBool, bloecke: &AtomicU64, fehler: &AtomicU64) {
    // Etwas niedriger als normal, damit die Messung und der Rest des PCs drankommen.
    // SAFETY: Der Pseudogriff des eigenen Threads ist immer gültig.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
    let mut n = nummer;
    while !halt.load(Relaxed) {
        let (saat, soll) = BEKANNT[n % BEKANNT.len()];
        if block(black_box(saat)) != soll {
            fehler.fetch_add(1, Relaxed);
        }
        bloecke.fetch_add(1, Relaxed);
        n += 1;
    }
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
struct Zaehler {
    name: Option<String>,
    percent_processor_performance: Option<u64>,
    processor_frequency: Option<u64>,
    percent_processor_time: Option<u64>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct Zone {
    pub name: Option<String>,
    /// Kelvin.
    pub temperature: Option<u64>,
    pub percent_passive_limit: Option<u64>,
}

/// Ein Blick auf die Leistungsindikatoren.
#[derive(Default, Clone)]
struct Probe {
    /// Takt des am stärksten beschäftigten Kerns in MHz.
    spitze: Option<u32>,
    /// Mittel über alle Kerne.
    takt: Option<u32>,
    leistung: Option<u32>,
    /// Temperaturzonen: Name und Grad.
    zonen: Vec<(String, u32)>,
    passiv: Option<u32>,
    /// Millionen Rechenschritte pro Sekunde seit der letzten Probe.
    tempo: u64,
}

fn grad(kelvin: u64) -> Option<u32> {
    // Unter 1 °C und über 125 °C liefern nur kaputte Angaben.
    (274..=398).contains(&kelvin).then(|| (kelvin - 273) as u32)
}

fn messen(q: Option<&WMIConnection>) -> Probe {
    let mut p = Probe::default();
    let Some(q) = q else { return p };
    let frage = "SELECT Name, PercentProcessorPerformance, ProcessorFrequency, PercentProcessorTime FROM Win32_PerfFormattedData_Counters_ProcessorInformation";
    let kerne: Vec<(u64, u64, u64)> = q
        .raw_query::<Zaehler>(frage)
        .unwrap_or_default()
        .into_iter()
        .filter(|z| !z.name.as_deref().unwrap_or("_Total").contains("_Total"))
        .filter_map(|z| {
            let leistung = z.percent_processor_performance.filter(|l| (1..1000).contains(l))?;
            let takt = leistung * z.processor_frequency.filter(|f| *f > 0)? / 100;
            Some((z.percent_processor_time.unwrap_or(0), takt, leistung))
        })
        .collect();
    let n = kerne.len() as u64;
    let im_mittel = |summe: u64| summe.checked_div(n).map(|m| m as u32);
    p.spitze = kerne.iter().max().map(|k| k.1 as u32);
    p.takt = im_mittel(kerne.iter().map(|k| k.1).sum());
    p.leistung = im_mittel(kerne.iter().map(|k| k.2).sum());
    let frage = "SELECT Name, Temperature, PercentPassiveLimit FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation";
    for z in q.raw_query::<Zone>(frage).unwrap_or_default() {
        if let Some(g) = z.temperature.and_then(grad) {
            p.zonen.push((z.name.unwrap_or_default(), g));
        }
        // 0 melden Zonen, die keine Grenze kennen.
        if let Some(l) = z.percent_passive_limit.filter(|l| (1..=100).contains(l)) {
            p.passiv = Some(p.passiv.map_or(l as u32, |alt| alt.min(l as u32)));
        }
    }
    p
}

/// Macht aus den Zonen eine Temperatur, aber nur, wenn sie glaubwürdig ist:
/// Ein echter Sensor nahe am Prozessor wird unter Last wärmer.
pub fn waerme(ruhe: &[(String, u32)], verlauf: &[Vec<(String, u32)>]) -> Waerme {
    if ruhe.is_empty() && verlauf.iter().all(Vec::is_empty) {
        return Waerme::NichtMessbar("Windows meldet auf diesem PC keine Temperaturzone.".into());
    }
    let beste = ruhe
        .iter()
        .filter_map(|(name, start)| {
            let hoechst = verlauf.iter().flatten().filter(|z| &z.0 == name).map(|z| z.1).max()?;
            Some((hoechst.saturating_sub(*start), hoechst, *start))
        })
        .max();
    match beste {
        Some((anstieg, hoechst, start)) if anstieg >= 3 && (30..=115).contains(&hoechst) => Waerme::Gemessen { ruhe: start, hoechst },
        _ => Waerme::NichtMessbar("Die Temperaturzone des Mainboards zeigt auch unter Last fast denselben Wert. Sie misst nicht den Prozessor.".into()),
    }
}

/// Mittel der vorhandenen Werte.
fn mittel(werte: impl Iterator<Item = Option<u32>>) -> Option<u32> {
    let w: Vec<u64> = werte.flatten().map(u64::from).collect();
    (!w.is_empty()).then(|| (w.iter().sum::<u64>() / w.len() as u64) as u32)
}

/// Eine Phase mit so vielen Threads und Dauer. Liefert die Proben und die Zahl falscher Ergebnisse.
fn phase(q: Option<&WMIConnection>, threads: usize, dauer: Duration, titel: &str, ruhe: &[(String, u32)]) -> (Vec<Probe>, u64, u64, bool) {
    let (halt, bloecke, fehler) = (AtomicBool::new(false), AtomicU64::new(0), AtomicU64::new(0));
    let mut proben: Vec<Probe> = Vec::new();
    let mut abgebrochen = false;
    let mut gesamt = 0;
    thread::scope(|s| {
        for n in 0..threads {
            let (halt, bloecke, fehler) = (&halt, &bloecke, &fehler);
            s.spawn(move || arbeiten(n, halt, bloecke, fehler));
        }
        let beginn = Instant::now();
        let (mut zuletzt, mut stand) = (beginn, 0);
        // Den ersten Wert verwerfen, er reicht noch in die Zeit vor der Last zurück.
        messen(q);
        while beginn.elapsed() < dauer && !abgebrochen {
            thread::sleep(Duration::from_millis(500));
            let mut p = messen(q);
            let (jetzt, fertig) = (Instant::now(), bloecke.load(Relaxed));
            p.tempo = ((fertig - stand) * SCHRITTE) / (jetzt - zuletzt).as_micros().max(1) as u64;
            (zuletzt, stand) = (jetzt, fertig);
            // Abbrechen darf nur eine Zone, die sich als echter Sensor erweist.
            abgebrochen = p.zonen.iter().any(|(name, g)| *g >= ZU_HEISS && ruhe.iter().any(|r| &r.0 == name && g.saturating_sub(r.1) >= 3));
            let rest = dauer.saturating_sub(beginn.elapsed()).as_secs_f32().ceil();
            print!("\r  {titel}: noch {rest:.0} s   ");
            let _ = std::io::stdout().flush();
            proben.push(p);
        }
        halt.store(true, Relaxed);
        gesamt = bloecke.load(Relaxed) * SCHRITTE / beginn.elapsed().as_micros().max(1) as u64;
    });
    println!("\r  {titel}: fertig      ");
    (proben, gesamt, fehler.load(Relaxed), abgebrochen)
}

/// Der ganze Test, rund zehn Sekunden.
pub fn prozessor() -> Prozessortest {
    let q = COMLibrary::new().and_then(|com| WMIConnection::with_namespace_path("ROOT\\CIMV2", com)).ok();
    let q = q.as_ref();
    messen(q);
    thread::sleep(Duration::from_millis(300));
    let ruhe = messen(q).zonen;
    let threads = thread::available_parallelism().map_or(1, |n| n.get());

    let (eins, einzeln, fehler_eins, stopp) = phase(q, 1, Duration::from_secs(3), "Prozessor, ein Kern", &ruhe);
    let (viele, alle, fehler_alle, stopp_alle) =
        if stopp { (Vec::new(), 0, 0, true) } else { phase(q, threads, Duration::from_secs(7), "Prozessor, alle Kerne", &ruhe) };
    // Anfang und Ende: je die ersten und letzten zwei Sekunden.
    let anfang = &viele[..viele.len().min(4)];
    let ende = &viele[viele.len().saturating_sub(4)..];
    let tempo = |p: &[Probe]| p.iter().map(|p| p.tempo).sum::<u64>() / p.len().max(1) as u64;
    let verlauf: Vec<_> = eins.iter().chain(&viele).map(|p| p.zonen.clone()).collect();
    Prozessortest {
        einzeln,
        alle,
        threads: threads as u32,
        fehler: fehler_eins + fehler_alle,
        takt_einzeln: eins.iter().filter_map(|p| p.spitze).max(),
        takt_anfang: mittel(anfang.iter().map(|p| p.takt)),
        takt_ende: mittel(ende.iter().map(|p| p.takt)),
        leistung_anfang: mittel(anfang.iter().map(|p| p.leistung)),
        leistung_ende: mittel(ende.iter().map(|p| p.leistung)),
        tempo_anfang: tempo(anfang),
        tempo_ende: tempo(ende),
        waerme: waerme(&ruhe, &verlauf),
        passiv_grenze: eins.iter().chain(&viele).filter_map(|p| p.passiv).min(),
        abgebrochen: stopp_alle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bekannte_ergebnisse_stimmen() {
        let ist: Vec<String> = BEKANNT.iter().map(|b| format!("{:#018X}", block(b.0))).collect();
        assert!(BEKANNT.iter().all(|(saat, soll)| block(*saat) == *soll), "{ist:?}");
    }

    #[test]
    fn nur_glaubwuerdige_temperaturen() {
        let z = |g| vec![("TZ00".to_string(), g)];
        assert_eq!(waerme(&z(40), &[z(45), z(62)]), Waerme::Gemessen { ruhe: 40, hoechst: 62 });
        for (ruhe, verlauf) in [(z(28), vec![z(28), z(29)]), (Vec::new(), Vec::new()), (z(17), vec![z(24)]), (z(40), Vec::new())] {
            assert!(matches!(waerme(&ruhe, &verlauf), Waerme::NichtMessbar(_)), "{ruhe:?} {verlauf:?}");
        }
        assert_eq!((grad(0), grad(301), grad(5000)), (None, Some(28), None));
    }
}
