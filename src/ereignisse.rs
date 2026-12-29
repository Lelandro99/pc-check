//! Sucht in der Ereignisanzeige nach Abstürzen und Hardwarefehlern der letzten 30 Tage.

use crate::werte::{Ereignis, EreignisArt};
use crate::zeit;
use std::collections::HashMap;
use windows_sys::Win32::System::EventLog::{
    EVT_HANDLE, EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderEventXml,
};

const HOECHSTENS: usize = 2000;

fn breit(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Schließt den Griff von selbst.
struct Griff(EVT_HANDLE);

impl Drop for Griff {
    fn drop(&mut self) {
        // SAFETY: Der Griff kam von Windows und wird genau einmal geschlossen.
        unsafe { EvtClose(self.0) };
    }
}

fn als_xml(ereignis: &Griff) -> Option<String> {
    let mut puffer = vec![0u16; 8192];
    for _ in 0..2 {
        let (mut benutzt, mut werte) = (0u32, 0u32);
        // SAFETY: Größe und Zeiger gehören zum selben Puffer.
        let gut = unsafe { EvtRender(0, ereignis.0, EvtRenderEventXml, (puffer.len() * 2) as u32, puffer.as_mut_ptr().cast(), &mut benutzt, &mut werte) };
        let zeichen = benutzt as usize / 2;
        if gut != 0 {
            return Some(String::from_utf16_lossy(&puffer[..zeichen.saturating_sub(1)]));
        }
        if zeichen <= puffer.len() {
            return None;
        }
        puffer.resize(zeichen, 0);
    }
    None
}

/// Liefert die Ereignisse als XML, die neuesten zuerst. `None` heißt: nicht lesbar.
fn suchen(protokoll: &str, bedingung: &str) -> Option<Vec<String>> {
    let frage = format!("*[System[TimeCreated[timediff(@SystemTime) <= 2592000000] and {bedingung}]]");
    let (p, f) = (breit(protokoll), breit(&frage));
    // SAFETY: Beide Texte enden mit null und leben über den Aufruf hinaus.
    let griff = unsafe { EvtQuery(0, p.as_ptr(), f.as_ptr(), EvtQueryChannelPath | EvtQueryReverseDirection) };
    if griff == 0 {
        return None;
    }
    let ergebnis = Griff(griff);
    let mut liste = Vec::new();
    while liste.len() < HOECHSTENS {
        let mut griffe: [EVT_HANDLE; 64] = [0; 64];
        let mut anzahl = 0u32;
        // SAFETY: Das Feld fasst so viele Griffe, wie angegeben.
        let gut = unsafe { EvtNext(ergebnis.0, griffe.len() as u32, griffe.as_mut_ptr(), 1000, 0, &mut anzahl) };
        if gut == 0 || anzahl == 0 {
            break;
        }
        for g in griffe.into_iter().take(anzahl as usize) {
            liste.extend(als_xml(&Griff(g)));
        }
    }
    Some(liste)
}

fn zwischen<'a>(text: &'a str, vor: &str, nach: &str) -> Option<&'a str> {
    let ab = text.find(vor)? + vor.len();
    let bis = text[ab..].find(nach)? + ab;
    Some(&text[ab..bis])
}

fn zeitpunkt(xml: &str) -> Option<i64> {
    let ab = xml.find("SystemTime=")? + "SystemTime=".len() + 1;
    zeit::aus_iso(xml.get(ab..)?)
}

/// Name des abgestürzten Programms, er steht im ersten Datenfeld.
fn programm(xml: &str) -> Option<String> {
    let daten = &xml[xml.find("<EventData")?..];
    let feld = &daten[daten.find("<Data")? + 5..];
    let name = zwischen(feld, ">", "<")?.trim();
    (!name.is_empty()).then(|| name.replace("&amp;", "&").replace("&apos;", "'"))
}

/// Ereignisse, abgestürzte Programme und ob alles lesbar war.
pub fn sammeln() -> (Vec<Ereignis>, Vec<(String, u32)>, bool) {
    use EreignisArt::*;
    let arten = [
        (Bluescreen, "Provider[@Name='Microsoft-Windows-WER-SystemErrorReporting'] and (EventID=1001)"),
        (HartAus, "Provider[@Name='Microsoft-Windows-Kernel-Power'] and (EventID=41)"),
        (
            Laufwerksfehler,
            "((Provider[@Name='disk'] and (EventID=7 or EventID=11 or EventID=51 or EventID=52)) or (Provider[@Name='storahci' or @Name='stornvme'] and (EventID=129 or EventID=11)))",
        ),
        (Dateisystem, "Provider[@Name='Ntfs' or @Name='Microsoft-Windows-Ntfs'] and (EventID=55)"),
        (Hardwarefehler, "Provider[@Name='Microsoft-Windows-WHEA-Logger'] and (Level=1 or Level=2 or Level=3)"),
        (Grafiktreiber, "Provider[@Name='Display'] and (EventID=4101)"),
    ];
    let mut lesbar = true;
    let mut lesen = |protokoll, bedingung| {
        let treffer = suchen(protokoll, bedingung);
        lesbar &= treffer.is_some();
        treffer.unwrap_or_default()
    };
    let ereignisse = arten
        .into_iter()
        .filter_map(|(art, bedingung)| {
            let treffer = lesen("System", bedingung);
            let zuletzt = treffer.first().and_then(|x| zeitpunkt(x));
            (!treffer.is_empty()).then_some(Ereignis { art, anzahl: treffer.len() as u32, zuletzt })
        })
        .collect();

    let mut summe: HashMap<String, u32> = HashMap::new();
    for xml in lesen("Application", "Provider[@Name='Application Error'] and (EventID=1000)") {
        if let Some(name) = programm(&xml) {
            *summe.entry(name).or_default() += 1;
        }
    }
    let mut abstuerze: Vec<_> = summe.into_iter().collect();
    abstuerze.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    abstuerze.truncate(10);
    (ereignisse, abstuerze, lesbar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liest_programm_und_zeit() {
        let xml = "<Event><System><Provider Name='Application Error'/><TimeCreated SystemTime='2026-12-29T01:36:00.5Z'/></System>\
                   <EventData><Data Name='AppName'>spiel &amp; mehr.exe</Data><Data>1.0</Data></EventData></Event>";
        assert_eq!(programm(xml).as_deref(), Some("spiel & mehr.exe"));
        assert_eq!(zeitpunkt(xml), zeit::aus_iso("2026-12-29T01:36:00"));
        assert_eq!(programm("<Event><EventData/></Event>"), None);
        assert_eq!(zeitpunkt("SystemTime="), None);
    }
}
