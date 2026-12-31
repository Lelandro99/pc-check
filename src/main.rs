//! PC-Control: prüft einen Windows-PC und schreibt einen verständlichen Bericht.

mod beispiel;
mod belastung;
mod bericht;
mod bewerten;
mod ereignisse;
mod grafik;
mod grafiktest;
mod laufwerke;
mod ratgeber;
mod rechte;
mod sammeln;
mod speichertest;
mod symbole;
mod system;
mod tempo;
mod text;
mod unterstuetzung;
mod werte;
mod zeit;

use bewerten::Stufe;
use std::ffi::OsString;
use std::fs::File;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use werte::{OhneTest, Werte};
use windows_sys::Win32::System::Console::GetConsoleProcessList;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const HILFE: &str = "\
PC-Control prüft diesen PC und schreibt einen Bericht als HTML-Datei.
Das Programm liest nur, es verändert nichts und schickt nichts ins Internet.

Aufruf: pc-control [Angaben]

  --schnell         ohne Belastungstests, dafür in wenigen Sekunden fertig
  --ohne-admin      nicht nach Administratorrechten fragen
                    (dann fehlen die Gesundheitswerte von SATA-Laufwerken)
  --ziel DATEI      Bericht in diese Datei schreiben
  --nicht-oeffnen   Bericht nicht im Browser öffnen
  --beispiel        Beispielbericht mit erfundenen Werten schreiben
  --hilfe           diese Hilfe zeigen";

#[derive(Default, Debug, PartialEq)]
struct Angaben {
    schnell: bool,
    ohne_admin: bool,
    nicht_oeffnen: bool,
    beispiel: bool,
    hilfe: bool,
    ziel: Option<PathBuf>,
    helfer: Option<String>,
}

fn angaben(liste: impl Iterator<Item = OsString>) -> Result<Angaben, String> {
    let mut a = Angaben::default();
    let mut liste = liste;
    while let Some(wort) = liste.next() {
        match wort.to_str() {
            Some("--schnell") => a.schnell = true,
            Some("--ohne-admin") => a.ohne_admin = true,
            Some("--nicht-oeffnen" | "--nicht-öffnen") => a.nicht_oeffnen = true,
            Some("--beispiel") => a.beispiel = true,
            Some("--hilfe" | "--help" | "-h" | "/?") => a.hilfe = true,
            Some("--ziel") => a.ziel = Some(liste.next().ok_or("Nach --ziel fehlt der Dateiname.")?.into()),
            Some("--helfer") => a.helfer = Some(liste.next().and_then(|k| k.into_string().ok()).unwrap_or_default()),
            _ => return Err(format!("Unbekannte Angabe: {}. Hilfe gibt es mit --hilfe.", wort.to_string_lossy())),
        }
    }
    Ok(a)
}

fn sammeln(ohne_admin: bool) -> Werte {
    println!("Lese Hardware, Treiber, Autostart und Ereignisse …");
    let mut w = sammeln::alles();
    // Was jetzt noch keine Werte hat, braucht einen ATA-Befehl und dafür Administratorrechte.
    if !w.laufwerke.iter().any(|l| l.offen()) {
        return w;
    }
    let gefunden = if rechte::ist_admin() {
        println!("Lese die Laufwerke …");
        Some(rechte::direkt())
    } else if ohne_admin {
        None
    } else {
        println!("Für die Gesundheit der SATA-Laufwerke fragt Windows gleich nach Administratorrechten.");
        println!("„Nein“ ist auch in Ordnung, dann fehlen nur diese Werte.");
        rechte::holen()
    };
    w.ohne_rechte = gefunden.is_none();
    let mut gefunden = gefunden.unwrap_or_default();
    for l in &mut w.laufwerke {
        if let Some(m) = gefunden.remove(&l.nummer) {
            l.gesundheit = l.gesundheit.take().or(m.gesundheit);
            l.tempo = m.tempo;
        }
    }
    w
}

/// Misst Tempo und Stabilität. Die Belastungstests entfallen mit `--schnell` und im Akkubetrieb.
fn messen(w: &mut Werte, schnell: bool) {
    w.ohne_test = if schnell { Some(OhneTest::Gewuenscht) } else { system::im_akkubetrieb().then_some(OhneTest::Akkubetrieb) };
    println!("Messe das Lesetempo des Systemlaufwerks …");
    let nummer = w.partitionen.iter().find(|p| p.system).and_then(|p| p.laufwerk);
    if let Some(l) = w.laufwerke.iter_mut().find(|l| Some(l.nummer) == nummer) {
        l.tempo = tempo::system();
    }
    match w.ohne_test {
        Some(OhneTest::Gewuenscht) => println!("Ohne Belastungstests (--schnell)."),
        Some(OhneTest::Akkubetrieb) => println!("Akkubetrieb: Die Belastungstests entfallen."),
        None => {
            println!("Belastungstests, etwa 20 Sekunden. Der PC kann dabei kurz lauter werden.");
            let test = belastung::prozessor();
            // Wurde der Prozessor zu heiß, folgt keine weitere Last.
            let zu_heiss = test.abgebrochen;
            w.prozessortest = Some(test);
            if !zu_heiss {
                println!("  Arbeitsspeicher …");
                w.speichertest = speichertest::testen(w.ram.frei);
                grafik::mit_karten(|messer| grafiktest::testen(&mut w.grafik, messer));
            }
        }
    }
}

/// Speichert neben dem Programm, sonst im Ordner für vorübergehende Dateien.
/// Vorhandene Berichte bleiben erhalten.
fn speichern(ziel: Option<&Path>, zeitpunkt: i64, seite: &str) -> Result<PathBuf, String> {
    if let Some(z) = ziel {
        std::fs::write(z, seite).map_err(|f| format!("{} lässt sich nicht schreiben: {f}", z.display()))?;
        return Ok(z.to_path_buf());
    }
    let neben = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf()));
    let mut grund = String::new();
    for ordner in neben.into_iter().chain([std::env::temp_dir()]) {
        for n in 1..100 {
            let zusatz = if n == 1 { String::new() } else { format!("_{n}") };
            let pfad = ordner.join(format!("PC-Control_{}{zusatz}.html", zeit::dateiname(zeitpunkt)));
            match File::create_new(&pfad).and_then(|mut d| d.write_all(seite.as_bytes())) {
                Ok(()) => return Ok(pfad),
                Err(f) if f.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(f) => {
                    grund = f.to_string();
                    break;
                }
            }
        }
    }
    Err(format!("Der Bericht ließ sich nicht speichern: {grund}"))
}

fn oeffnen(pfad: &Path) -> bool {
    let voll = std::path::absolute(pfad).unwrap_or_else(|_| pfad.to_path_buf());
    let datei: Vec<u16> = voll.as_os_str().encode_wide().chain([0]).collect();
    let befehl: Vec<u16> = "open\0".encode_utf16().collect();
    let leer = std::ptr::null();
    // SAFETY: Beide Texte enden mit null, die übrigen Angaben dürfen fehlen.
    let antwort = unsafe { ShellExecuteW(std::ptr::null_mut(), befehl.as_ptr(), datei.as_ptr(), leer, leer, SW_SHOWNORMAL) };
    antwort as usize > 32
}

/// Wurde das Programm per Doppelklick gestartet? Dann schließt sich das Fenster am Ende von selbst.
fn eigenes_fenster() -> bool {
    let mut liste = [0u32; 2];
    // SAFETY: Das Feld fasst so viele Einträge, wie angegeben.
    unsafe { GetConsoleProcessList(liste.as_mut_ptr(), liste.len() as u32) == 1 }
}

fn ausfuehren(a: Angaben) -> Result<(), String> {
    if a.hilfe {
        println!("{HILFE}");
        return Ok(());
    }
    println!("PC-Control {}\n", env!("CARGO_PKG_VERSION"));
    let w = if a.beispiel {
        beispiel::werte()
    } else {
        let mut w = sammeln(a.ohne_admin);
        messen(&mut w, a.schnell);
        w
    };
    let befunde = bewerten::alles(&w);
    let pfad = speichern(a.ziel.as_deref(), w.zeit, &bericht::schreiben(&w, &befunde))?;
    println!("\n{}\n", bericht::urteil(&befunde));
    for b in befunde.iter().filter(|b| b.stufe > Stufe::Gut) {
        println!("  - {}: {}", bericht::klasse(b.stufe).1, b.titel);
    }
    println!("\nBericht: {}", pfad.display());
    if !a.nicht_oeffnen && !oeffnen(&pfad) {
        println!("Der Browser ließ sich nicht starten. Öffne die Datei bitte selbst.");
    }
    Ok(())
}

fn main() -> ExitCode {
    let a = angaben(std::env::args_os().skip(1));
    // Der Helfer hat ein unsichtbares Fenster und darf nie auf eine Eingabe warten.
    if let Ok(Angaben { helfer: Some(kennung), .. }) = &a {
        return if rechte::helfer(kennung) { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    let ergebnis = a.and_then(ausfuehren);
    if let Err(f) = &ergebnis {
        eprintln!("{f}");
    }
    if eigenes_fenster() {
        println!("\nZum Schließen Enter drücken.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    if ergebnis.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lies(text: &str) -> Result<Angaben, String> {
        angaben(text.split_whitespace().map(OsString::from))
    }

    #[test]
    fn angaben_werden_verstanden() {
        assert_eq!(lies("").unwrap(), Angaben::default());
        assert!(lies("--schnell").unwrap().schnell);
        let a = lies("--ohne-admin --ziel a.html --nicht-oeffnen").unwrap();
        assert!(a.ohne_admin && a.nicht_oeffnen && a.ziel == Some("a.html".into()));
        assert!(lies("--ziel").is_err());
        assert!(lies("--quatsch").is_err());
    }

    #[test]
    fn vorhandene_berichte_bleiben_erhalten() {
        // Neben dem Testprogramm im Bauordner, mit einer Zeit, die sonst nie vorkommt.
        let zeitpunkt = i64::from(std::process::id()) * 60;
        let eins = speichern(None, zeitpunkt, "eins").unwrap();
        let zwei = speichern(None, zeitpunkt, "zwei").unwrap();
        assert_ne!(eins, zwei);
        assert_eq!(std::fs::read_to_string(&eins).unwrap(), "eins");
        for p in [eins, zwei] {
            std::fs::remove_file(p).unwrap();
        }
    }
}
