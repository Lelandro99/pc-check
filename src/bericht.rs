//! Schreibt den Bericht als einzelne HTML-Datei ohne Zugriff aufs Netz.
//! Das kleine Skript klappt nur Einzelheiten auf, lesbar ist alles auch ohne.

use crate::bewerten::{self, Befund, Bereich, Stufe};
use crate::laufwerke::attributname;
use crate::ratgeber::{self, Rat};
use crate::symbole;
use crate::text::{html, mal, mehrzahl, menge, platz, tausender};
use crate::werte::*;
use crate::zeit;

/// Überschrift, die sagt, wie es dem PC geht.
pub fn urteil(befunde: &[Befund]) -> String {
    let zahl = |s: Stufe| befunde.iter().filter(|b| b.stufe == s).count() as u64;
    match (zahl(Stufe::Kritisch), zahl(Stufe::Warnung), zahl(Stufe::Tipp)) {
        (0, 0, 0) => "Alles in Ordnung".into(),
        (0, 0, n) => format!("Alles in Ordnung, {}", mehrzahl(n, "Tipp", "Tipps")),
        (0, n, _) => format!("{} solltest du dir ansehen", mehrzahl(n, "Sache", "Dinge")),
        (n, _, _) => format!("{} sofort Aufmerksamkeit", mehrzahl(n, "Sache braucht", "Dinge brauchen")),
    }
}

pub fn klasse(s: Stufe) -> (&'static str, &'static str) {
    match s {
        Stufe::Kritisch => ("kritisch", "Sofort"),
        Stufe::Warnung => ("warnung", "Prüfen"),
        Stufe::Tipp => ("tipp", "Tipp"),
        Stufe::Gut => ("gut", "Gut"),
    }
}

fn oder_strich(text: &str) -> String {
    if text.is_empty() { "–".into() } else { html(text) }
}

/// Eine Liste aus Name und Wert. Leere Werte fallen weg.
fn werteliste(paare: Vec<(&str, Option<String>)>) -> String {
    let zeilen: String = paare
        .into_iter()
        .filter_map(|(name, wert)| Some((name, wert.filter(|w| !w.trim().is_empty())?)))
        .map(|(name, wert)| format!("<div><dt>{}</dt><dd>{}</dd></div>", html(name), html(&wert)))
        .collect();
    format!("<dl>{zeilen}</dl>")
}

fn tabelle(kopf: &[&str], zeilen: impl Iterator<Item = Vec<String>>) -> String {
    let kopf: String = kopf.iter().map(|k| format!("<th scope=\"col\">{}</th>", html(k))).collect();
    let zeilen: String = zeilen.map(|z| format!("<tr>{}</tr>", z.iter().map(|f| format!("<td>{}</td>", oder_strich(f))).collect::<String>())).collect();
    format!("<div class=\"rollen\"><table><thead><tr>{kopf}</tr></thead><tbody>{zeilen}</tbody></table></div>")
}

/// Prüfsumme des Skripts, nur genau dieses darf der Browser ausführen.
const SKRIPT_HASH: &str = "sha256-7gcotAPtxY5ujR8j4HlklzAkKcivaUQ7b1Iw7x1rvI0=";
const SKRIPT: &str = include_str!("bericht.js");

const BEREICHE: [Bereich; 12] = [
    Bereich::Prozessor,
    Bereich::Grafik,
    Bereich::Speicher,
    Bereich::Laufwerke,
    Bereich::Platz,
    Bereich::Abstuerze,
    Bereich::Windows,
    Bereich::Sicherheit,
    Bereich::Autostart,
    Bereich::Treiber,
    Bereich::Netzwerk,
    Bereich::Akku,
];

/// Sprungmarke und Überschrift eines Bereichs.
fn name(b: Bereich) -> (&'static str, &'static str) {
    match b {
        Bereich::Prozessor => ("prozessor", "Prozessor"),
        Bereich::Grafik => ("grafik", "Grafik"),
        Bereich::Speicher => ("arbeitsspeicher", "Arbeitsspeicher"),
        Bereich::Laufwerke => ("laufwerke", "Laufwerke"),
        Bereich::Platz => ("speicherplatz", "Speicherplatz"),
        Bereich::Abstuerze => ("abstuerze", "Abstürze"),
        Bereich::Windows => ("windows", "Windows"),
        Bereich::Sicherheit => ("sicherheit", "Sicherheit"),
        Bereich::Autostart => ("autostart", "Autostart"),
        Bereich::Treiber => ("treiber", "Treiber"),
        Bereich::Netzwerk => ("netzwerk", "Netzwerk"),
        Bereich::Akku => ("akku", "Akku"),
    }
}

/// Wie es einem Bereich geht: Klasse, Wort und ein Satz. Ohne Messung gilt er nie als gut.
fn lage(w: &Werte, liste: &[Befund], b: Bereich) -> (&'static str, &'static str, String) {
    let eigene: Vec<&Befund> = liste.iter().filter(|f| f.bereich == b).collect();
    if let Some(f) = eigene.iter().find(|f| f.stufe > Stufe::Gut) {
        let (art, wort) = klasse(f.stufe);
        let mehr = eigene.iter().filter(|f| f.stufe > Stufe::Gut).count() - 1;
        let zusatz = if mehr > 0 { format!(" (und {mehr} weitere)") } else { String::new() };
        return (art, wort, format!("{}{zusatz}", f.titel));
    }
    let ungetestet = match b {
        Bereich::Prozessor => w.prozessortest.is_none(),
        Bereich::Grafik => w.grafik.iter().all(|g| g.test.is_none()),
        Bereich::Speicher => w.speichertest.is_none(),
        _ => false,
    };
    match eigene.first() {
        Some(f) if !ungetestet => {
            let satz = match b {
                Bereich::Laufwerke if eigene.len() > 1 => format!("Alle {} Laufwerke sind gesund", eigene.len()),
                Bereich::Platz => "Überall genug freier Platz".into(),
                Bereich::Sicherheit => "Schutz ist eingerichtet".into(),
                _ => f.titel.clone(),
            };
            ("gut", "Gut", satz)
        }
        _ if ungetestet => {
            let grund = match w.ohne_test {
                Some(OhneTest::Gewuenscht) => "Belastungstest mit --schnell weggelassen",
                Some(OhneTest::Akkubetrieb) => "Belastungstest im Akkubetrieb weggelassen",
                None => "Kein Belastungstest möglich",
            };
            ("offen", "Nicht geprüft", grund.into())
        }
        _ => ("offen", "Nicht messbar", "Dazu gab es keine Angaben".into()),
    }
}

fn tempo_netz(bit: u64) -> String {
    let mbit = bit / 1_000_000;
    if mbit >= 1000 { format!("{} Gbit/s", (mbit as f64 / 1000.0).to_string().replace('.', ",")) } else { format!("{mbit} Mbit/s") }
}

fn ghz(mhz: u32) -> String {
    format!("{:.2} GHz", f64::from(mhz) / 1000.0).replace('.', ",")
}

/// Der eine Messwert auf der Kachel.
fn messwert(w: &Werte, b: Bereich) -> Option<String> {
    match b {
        Bereich::Prozessor => {
            let t = w.prozessortest.as_ref();
            match t.map(|t| &t.waerme) {
                Some(Waerme::Gemessen { hoechst, .. }) => Some(format!("{hoechst} °C unter Last")),
                _ => t.and_then(|t| t.takt_ende).map(|m| format!("{} unter Last", ghz(m))),
            }
        }
        Bereich::Grafik => {
            let g = w.grafik.first()?;
            match g.test.as_ref().and_then(|t| t.temperatur) {
                Some(t) => Some(format!("{t} °C unter Last")),
                None => g.temperatur.map(|t| format!("{t} °C")),
            }
        }
        Bereich::Speicher => (w.ram.gesamt > 0).then(|| format!("{} von {} frei", platz(w.ram.frei), platz(w.ram.gesamt))),
        Bereich::Laufwerke => {
            let system = w.partitionen.iter().find(|p| p.system).and_then(|p| p.laufwerk);
            let tempo = w.laufwerke.iter().find(|l| Some(l.nummer) == system).and_then(|l| l.tempo);
            match tempo {
                Some(t) => Some(format!("{} MB/s Lesen", tausender(t.am_stueck / 1_000_000))),
                None => (!w.laufwerke.is_empty()).then(|| mehrzahl(w.laufwerke.len() as u64, "Laufwerk", "Laufwerke")),
            }
        }
        Bereich::Platz => w.partitionen.iter().find(|p| p.system).map(|p| format!("{} frei auf {}", platz(p.frei), p.buchstabe)),
        Bereich::Abstuerze => (!w.luecken.iter().any(|l| l == "Ereignisanzeige")).then(|| {
            let n = w.ereignisse.iter().filter(|e| e.art == EreignisArt::Bluescreen).map(|e| u64::from(e.anzahl)).sum();
            mehrzahl(n, "Bluescreen", "Bluescreens")
        }),
        Bereich::Windows => (!w.system.ausgabe.is_empty()).then(|| format!("Fassung {}", w.system.ausgabe)),
        Bereich::Sicherheit => w.sicherheit.secure_boot.map(|s| format!("Secure Boot {}", if s { "an" } else { "aus" })),
        Bereich::Autostart => (!w.autostart.is_empty()).then(|| format!("{} aktiv", w.autostart.iter().filter(|a| a.aktiv).count())),
        Bereich::Treiber => (!w.treiber.is_empty()).then(|| format!("{} Fremdtreiber", w.treiber.len())),
        Bereich::Netzwerk => w.netz.first().map(|n| format!("{} {}", tempo_netz(n.bit_pro_sekunde), if n.kabel { "Kabel" } else { "WLAN" })),
        Bereich::Akku => bewerten::akku_prozent(w).map(|p| format!("{p} % Kapazität")),
    }
}

fn kachel(w: &Werte, liste: &[Befund], b: Bereich) -> String {
    let (art, wort, satz) = lage(w, liste, b);
    let (id, titel) = name(b);
    format!(
        "<li><a class=\"{art}\" href=\"#{id}\"><span class=\"kopfzeile\">{}<b>{titel}</b><span class=\"stufe\">{}{wort}</span></span><span class=\"satz\">{}</span><span class=\"wert\">{}</span></a></li>",
        symbole::bereich(b),
        symbole::stufe(art),
        html(&satz),
        html(&messwert(w, b).unwrap_or_else(|| "nicht messbar".into()))
    )
}

fn rat(r: &Rat) -> String {
    let punkte = |p: &[&str]| p.iter().map(|p| format!("<li>{}</li>", html(p))).collect::<String>();
    format!(
        "<details class=\"rat\"><summary>Bedeutung, Ursachen und Lösung</summary><h4>Was bedeutet das?</h4><p>{}</p><h4>Mögliche Ursachen</h4><ul>{}</ul><h4>So behebst du es</h4><ol>{}</ol><h4>Woran du merkst, dass es behoben ist</h4><p>{}</p></details>",
        html(r.bedeutet),
        punkte(r.ursachen),
        punkte(r.schritte),
        html(r.behoben)
    )
}

fn befunde(liste: &[Befund], b: Bereich) -> String {
    let eigene = || liste.iter().filter(move |f| f.bereich == b);
    let wichtig: String = eigene()
        .filter(|f| f.stufe != Stufe::Gut)
        .map(|f| {
            let (art, wort) = klasse(f.stufe);
            format!(
                "<li class=\"{art}\"><p class=\"stufe\">{}{wort}</p><h3>{}</h3><p><b>Was ist los?</b> {}</p>{}</li>",
                symbole::stufe(art),
                html(&f.titel),
                html(&f.text),
                f.rat.map(rat).unwrap_or_default()
            )
        })
        .collect();
    let gut: String = eigene()
        .filter(|f| f.stufe == Stufe::Gut)
        .map(|f| {
            let zusatz = if f.text.is_empty() { String::new() } else { format!(" <span>{}</span>", html(&f.text)) };
            format!("<li class=\"gut\">{}<div>{}{zusatz}</div></li>", symbole::stufe("gut"), html(&f.titel))
        })
        .collect();
    let mut aus = String::new();
    if !wichtig.is_empty() {
        aus += &format!("<ul class=\"befunde\">{wichtig}</ul>");
    }
    if !gut.is_empty() {
        aus += &format!("<ul class=\"haken\">{gut}</ul>");
    }
    aus
}

fn balken(prozent: u64, art: &str, beschreibung: &str) -> String {
    let p = prozent.min(100);
    format!("<div class=\"balken {art}\" role=\"img\" aria-label=\"{}\"><i style=\"width:{p}%\"></i></div>", html(beschreibung))
}

fn laufwerk(l: &Laufwerk, liste: &[Befund], w: &Werte) -> String {
    let stufe = liste.iter().filter(|b| b.laufwerk == Some(l.nummer)).map(|b| b.stufe).max();
    let art = match l.art {
        Art::Ssd => "SSD",
        Art::Festplatte => "Festplatte",
        Art::Unbekannt => "Laufwerk",
    };
    let mut teile: Vec<&str> = w.partitionen.iter().filter(|p| p.laufwerk == Some(l.nummer)).map(|p| p.buchstabe.as_str()).collect();
    teile.sort_unstable();
    let mut unterzeile = format!("{art}, {}, {}", l.anschluss, menge(l.bytes));
    if !teile.is_empty() {
        unterzeile += &format!(", enthält {}", teile.join(" "));
    }
    let lesen = l.tempo.map(|t| format!("{} MB/s", tausender(t.am_stueck / 1_000_000)));
    let zugriff = l.tempo.and_then(|t| t.zugriff).map(|z| format!("{} µs", tausender(z)));
    let Some(g) = &l.gesundheit else {
        let grund = bewerten::warum_unbekannt(l, w.ohne_rechte);
        return format!(
            "<article class=\"laufwerk\"><header><div><h3>{}</h3><p>{}</p></div><div class=\"zustand\"><strong>unbekannt</strong></div></header><p>{}</p>{}</article>",
            html(&l.name),
            html(&unterzeile),
            html(grund),
            werteliste(vec![("Lesetempo am Stück", lesen), ("Zufälliger Zugriff, 4 KB", zugriff)])
        );
    };
    let (farbe, _) = klasse(stufe.unwrap_or(Stufe::Gut));
    let (gross, klein, linie) = match g.verbraucht {
        Some(v) => {
            let rest = 100 - u64::from(v.min(100));
            (format!("{rest} %"), "Lebensdauer übrig", balken(rest, farbe, &format!("{rest} Prozent der Lebensdauer übrig")))
        }
        None => {
            let wort = match stufe {
                Some(Stufe::Kritisch) => "in Gefahr",
                Some(Stufe::Warnung) => "auffällig",
                _ => "gesund",
            };
            (wort.to_string(), "laut Messwerten", String::new())
        }
    };
    let anzahl = |n: Option<u64>| n.map(tausender);
    let stunden = g.stunden.map(|h| if h >= 48 { format!("{} Std. ({} Tage)", tausender(h), tausender(h / 24)) } else { format!("{h} Std.") });
    let liste = werteliste(vec![
        ("Lesetempo am Stück", lesen),
        ("Zufälliger Zugriff, 4 KB", zugriff),
        ("Temperatur", g.temperatur.map(|t| format!("{t} °C"))),
        ("Betriebszeit", stunden),
        ("Eingeschaltet", g.einschaltungen.map(|n| mehrzahl(n, "Mal", "Mal"))),
        ("Geschrieben", g.geschrieben.map(menge)),
        ("Gelesen", g.gelesen.map(menge)),
        ("Reserve", g.reserve.map(|r| format!("{r} %"))),
        ("Lesefehler", anzahl(g.lesefehler)),
        ("Ersetzte Stellen", anzahl(g.ersetzte_sektoren)),
        ("Unlesbare Stellen", anzahl(g.wartende_sektoren)),
        ("Kabelfehler", anzahl(g.kabelfehler)),
        ("Strom weg ohne Herunterfahren", anzahl(g.stromausfaelle)),
        ("Firmware", Some(l.firmware.clone())),
    ]);
    let smart = if g.attribute.is_empty() {
        String::new()
    } else {
        let zeilen = g.attribute.iter().map(|a| {
            vec![a.id.to_string(), attributname(a.id).to_string(), a.wert.to_string(), a.schlechtester.to_string(), a.grenze.to_string(), tausender(a.roh)]
        });
        let kopf = ["Nr.", "Bedeutung", "Wert", "Schlechtester", "Grenze", "Rohwert"];
        format!("<details><summary>Alle SMART-Werte</summary>{}</details>", tabelle(&kopf, zeilen))
    };
    format!(
        "<article class=\"laufwerk\"><header><div><h3>{}</h3><p>{}</p></div><div class=\"zustand {farbe}\"><strong>{gross}</strong><small>{klein}</small></div></header>{linie}{liste}{smart}</article>",
        html(&l.name),
        html(&unterzeile)
    )
}

fn partition(p: &Partition) -> String {
    let belegt = p.bytes.saturating_sub(p.frei);
    let prozent = (belegt * 100).checked_div(p.bytes).unwrap_or(0);
    let farbe = if prozent >= 95 { "warnung" } else { "belegt" };
    let zusatz = if p.system { " mit Windows" } else { "" };
    let art = if p.dateisystem.is_empty() { String::new() } else { format!(", {}", p.dateisystem) };
    format!(
        "<div class=\"platz\"><p><b>{}{zusatz}</b><span>{} frei von {}{}</span></p>{}</div>",
        html(&p.buchstabe),
        platz(p.frei),
        platz(p.bytes),
        html(&art),
        balken(prozent, farbe, &format!("{prozent} Prozent belegt"))
    )
}

fn datum(d: Option<i64>) -> Option<String> {
    d.map(zeit::datum)
}

fn mit_datum(text: &str, d: Option<i64>) -> Option<String> {
    (!text.is_empty()).then(|| datum(d).map_or(text.to_string(), |d| format!("{text} vom {d}")))
}

fn prozessor(w: &Werte) -> String {
    let c = &w.cpu;
    let mut paare = vec![
        ("Modell", Some(c.name.clone())),
        ("Kerne", (c.kerne > 0).then(|| format!("{} Kerne, {} Threads", c.kerne, c.threads))),
        ("Grundtakt", (c.takt_mhz > 0).then(|| ghz(c.takt_mhz))),
        ("Auslastung beim Start", c.last.map(|l| format!("{l} %"))),
        ("Microcode", c.microcode.map(|m| format!("0x{m:X}"))),
    ];
    if let Some(t) = &w.prozessortest {
        let schritte = |n: u64| (n > 0).then(|| format!("{} Mio. Schritte/s", tausender(n)));
        let takt = |m: Option<u32>| Some(m.map(ghz).unwrap_or_else(|| "nicht messbar".into()));
        let leistung = t.leistung_anfang.zip(t.leistung_ende).map(|(a, e)| format!("{a} % am Anfang, {e} % am Ende"));
        let waerme = match &t.waerme {
            Waerme::Gemessen { ruhe, hoechst } => Some(format!("{ruhe} °C vorher, höchstens {hoechst} °C")),
            Waerme::NichtMessbar(grund) => Some(format!("nicht messbar: {grund}")),
            Waerme::Ungeprueft => None,
        };
        paare.extend([
            ("Tempo mit einem Kern", schritte(t.einzeln)),
            ("Tempo mit allen Kernen", schritte(t.alle)),
            ("Takt mit einem Kern", takt(t.takt_einzeln)),
            ("Takt aller Kerne, Anfang", takt(t.takt_anfang)),
            ("Takt aller Kerne, Ende", takt(t.takt_ende)),
            ("Anteil vom Grundtakt", leistung),
            ("Temperatur", waerme),
            ("Bremse durch Windows", t.passiv_grenze.map(|g| if g >= 100 { "keine".into() } else { format!("auf {g} %") })),
            ("Rechenfehler", Some(tausender(t.fehler))),
        ]);
    }
    werteliste(paare)
}

fn drosselung(bits: u64) -> String {
    let gruende: Vec<&str> =
        [(0x8, "Notbremse der Hardware"), (0x20 | 0x40, "Temperatur"), (0x80, "Stromversorgung"), (0x4, "Leistungsgrenze (unter Volllast normal)")]
            .iter()
            .filter(|g| bits & g.0 != 0)
            .map(|g| g.1)
            .collect();
    if gruende.is_empty() { "keine".into() } else { gruende.join(", ") }
}

fn grafik(w: &Werte) -> String {
    let mut aus = String::new();
    for g in &w.grafik {
        let n = &g.nvidia;
        let t = g.test.as_ref();
        let mhz = |m: Option<u32>| m.map(|m| format!("{} MHz", tausender(m.into())));
        let watt = |m: Option<u32>| m.map(|m| format!("{} W", m / 1000));
        aus += &format!(
            "<h3>{}</h3>{}",
            html(&g.name),
            werteliste(vec![
                ("Treiber", mit_datum(&g.treiber, g.treiber_datum)),
                ("Temperatur", g.temperatur.map(|t| format!("{t} °C"))),
                ("Temperatur im Test", t.and_then(|t| t.temperatur).map(|t| format!("höchstens {t} °C"))),
                ("Bremst ab", n.temperatur_grenze.map(|t| format!("{t} °C"))),
                ("Lüfter", g.luefter.map(|l| if l == 0 { "steht".into() } else { format!("{l} %") })),
                ("Grafikspeicher", g.speicher.zip(g.speicher_belegt).map(|(s, b)| format!("{} von {} belegt", platz(b), platz(s)))),
                ("Takt", mhz(n.takt)),
                ("Höchster Takt", mhz(n.takt_hoechstens)),
                ("Speichertakt", mhz(n.speichertakt)),
                ("Leistungsaufnahme", watt(n.leistung)),
                ("Leistungsgrenze", watt(n.leistung_grenze)),
                ("Drosselgründe", n.drosselung.map(drosselung)),
                ("Auslastung", n.auslastung.map(|a| format!("{a} %"))),
                ("PCIe-Leitungen", g.leitungen.map(|(ist, m)| format!("{ist} von {m}"))),
                ("PCIe-Generation", n.generation.map(|(ist, m)| format!("{ist} von {m}"))),
                ("Speicherfehler", n.speicherfehler.map(tausender)),
                ("Rechentempo", t.filter(|t| t.tempo >= 1.0).map(|t| format!("{} Mrd. Schritte/s", tausender(t.tempo.round() as u64)))),
                ("Rechenfehler", t.filter(|t| t.problem.is_none()).map(|t| tausender(t.fehler))),
            ])
        );
    }
    let bilder = w.bildschirme.iter().map(|b| ("Bildschirm", Some(format!("{} × {} mit {} Hz", b.breite, b.hoehe, b.hertz))));
    if !w.bildschirme.is_empty() {
        aus += &format!("<h3>Bildschirme</h3>{}", werteliste(bilder.collect()));
    }
    aus
}

fn arbeitsspeicher(w: &Werte) -> String {
    let r = &w.ram;
    let einbau = |r: &Riegel| {
        let soll = bewerten::nenntakt(&r.typ).filter(|t| *t > r.takt.saturating_add(100)).map(|t| format!(" (verkauft für {t})")).unwrap_or_default();
        // Virtuelle Rechner nennen keinen Takt.
        let takt = if r.takt > 0 { format!("{} MT/s{soll}", r.takt) } else { "unbekannt".into() };
        vec![r.platz.clone(), platz(r.bytes), format!("{} {}", r.hersteller, r.typ).trim().to_string(), takt]
    };
    let mut kanaele: Vec<&str> = r.riegel.iter().filter_map(|r| r.kanal.as_deref()).collect();
    kanaele.sort_unstable();
    kanaele.dedup();
    // Nur melden, was sicher ist.
    let kanaele = match (r.riegel.len(), kanaele.len()) {
        (0, _) => None,
        (1, _) => Some("1 Kanal".to_string()),
        (_, n @ 2..) => Some(format!("{n} Kanäle")),
        _ => Some("nicht sicher ableitbar".to_string()),
    };
    let t = w.speichertest.as_ref();
    let mut aus = werteliste(vec![
        ("Nutzbar", (r.gesamt > 0).then(|| platz(r.gesamt))),
        ("Gerade frei", (r.gesamt > 0).then(|| platz(r.frei))),
        ("Steckplätze", r.steckplaetze.map(|s| format!("{} von {s} belegt", r.riegel.len()))),
        ("Betrieb", kanaele),
        ("Im Test geprüft", t.map(|t| platz(t.geprueft))),
        ("Fehlerhafte Stellen", t.map(|t| tausender(t.fehler))),
        ("Kopiertempo", t.filter(|t| t.tempo > 0).map(|t| format!("{}/s", menge(t.tempo)))),
    ]);
    if !r.riegel.is_empty() {
        aus += &tabelle(&["Platz", "Größe", "Typ", "Takt"], r.riegel.iter().map(einbau));
    }
    if !w.speicher.is_empty() {
        aus += "<h3>Größte Verbraucher beim Start</h3>";
        aus += &tabelle(&["Programm", "Speicher"], w.speicher.iter().map(|(name, bytes)| vec![name.clone(), platz(*bytes)]));
    }
    aus
}

fn windows(w: &Werte) -> String {
    let s = &w.system;
    let laufzeit = s.gestartet.map(|g| {
        let stunden = (w.zeit - g).max(0) / 3600;
        if stunden >= 48 { format!("{} Tage", stunden / 24) } else { mehrzahl(stunden as u64, "Stunde", "Stunden") }
    });
    let sekunden = |ms: Option<u64>| Some(ms.map_or("nicht messbar".into(), |ms| format!("{} Sekunden", ms / 1000)));
    werteliste(vec![
        ("Windows", Some(format!("{} {}", s.windows, s.ausgabe))),
        ("Build", Some(s.build.clone())),
        ("Updates bis", Some(datum(bewerten::windows_ende(w)).unwrap_or_else(|| "nicht bekannt".into()))),
        ("Letztes Update", datum(w.sicherheit.letztes_update)),
        ("Installiert", datum(s.installiert)),
        ("Läuft seit", laufzeit),
        ("Startdauer von Windows", sekunden(s.startdauer)),
        ("Startzeit des BIOS", sekunden(s.bios_zeit)),
        ("Mainboard", Some(s.board.clone())),
        ("Gerät", w.akku.is_some().then(|| format!("{} {}", s.hersteller, s.modell))),
        ("BIOS", mit_datum(&s.bios, s.bios_datum)),
    ])
}

fn sicherheit(w: &Werte) -> String {
    let s = &w.sicherheit;
    let an = |b: Option<bool>| Some(b.map_or("nicht messbar", |b| if b { "an" } else { "aus" }).to_string());
    let virus: Vec<String> = s.virenschutz.iter().map(|v| format!("{}{}", v.name, if v.aktiv { " (an)" } else { " (aus)" })).collect();
    let firewall = match &s.firewall_fremd {
        Some(name) => name.clone(),
        None if s.firewall_aus.is_empty() => "an".into(),
        None => format!("aus für {}", s.firewall_aus.join(", ")),
    };
    let tpm = match w.system.tpm {
        Tpm::Unbekannt => "nicht messbar".into(),
        Tpm::Fehlt => "nicht vorhanden oder abgeschaltet".into(),
        Tpm::Fassung(v) => format!("Fassung {v}"),
    };
    werteliste(vec![
        ("Virenschutz", Some(if virus.is_empty() { "nicht messbar".into() } else { virus.join(", ") })),
        ("Firewall", Some(firewall)),
        ("Benutzerkontensteuerung", an(s.benutzerkontensteuerung)),
        ("Secure Boot", an(s.secure_boot)),
        ("TPM", Some(tpm)),
    ])
}

fn netz(w: &Werte) -> String {
    let netze = w.netz.iter().map(|n| (if n.kabel { "Netzwerkkabel" } else { "WLAN" }, Some(format!("{}, {}", tempo_netz(n.bit_pro_sekunde), n.name))));
    werteliste(netze.collect())
}

fn akku(w: &Werte) -> String {
    let Some(a) = &w.akku else { return String::new() };
    werteliste(vec![
        ("Ladestand", a.ladestand.map(|l| format!("{l} %"))),
        ("Neu", a.neu_mwh.map(|m| format!("{} Wh", m / 1000))),
        ("Heute voll geladen", a.voll_mwh.map(|m| format!("{} Wh", m / 1000))),
    ])
}

fn autostart(w: &Werte) -> String {
    let zeile = |a: &Autostart| vec![a.name.clone(), if a.fuer_alle { "alle Nutzer" } else { "nur du" }.into(), a.befehl.clone()];
    let kopf = ["Programm", "Gilt für", "Befehl"];
    let (an, aus): (Vec<_>, Vec<_>) = w.autostart.iter().partition(|a| a.aktiv);
    let mut text = String::new();
    if !an.is_empty() {
        text += &tabelle(&kopf, an.iter().map(|a| zeile(a)));
    }
    if !aus.is_empty() {
        let titel = mehrzahl(aus.len() as u64, "abgeschalteter Eintrag", "abgeschaltete Einträge");
        text += &format!("<details><summary>{titel}</summary>{}</details>", tabelle(&kopf, aus.iter().map(|a| zeile(a))));
    }
    text
}

fn treiber(w: &Werte) -> String {
    if w.treiber.is_empty() {
        return String::new();
    }
    let zeilen = w.treiber.iter().map(|t| vec![t.geraet.clone(), t.anbieter.clone(), t.version.clone(), t.datum.map(zeit::datum).unwrap_or_default()]);
    let titel = mehrzahl(w.treiber.len() as u64, "Treiber", "Treiber");
    format!(
        "<p>Ein altes Datum ist kein Fehler. Tausche Treiber nur, wenn ein Gerät Ärger macht, und lade sie nur beim Hersteller.</p><details class=\"treiber\"><summary>{titel}, die nicht von Microsoft stammen</summary>{}</details>",
        tabelle(&["Gerät", "Anbieter", "Version", "Datum"], zeilen)
    )
}

fn abstuerze(w: &Werte) -> String {
    if w.abstuerze.is_empty() {
        return String::new();
    }
    let zeilen = w.abstuerze.iter().map(|(name, n)| vec![name.clone(), mal(*n)]);
    format!("<p>Diese Programme sind in den letzten 30 Tagen abgestürzt.</p>{}", tabelle(&["Programm", "Wie oft"], zeilen))
}

fn ereignisse(w: &Werte) -> String {
    let art = |a: EreignisArt| match a {
        EreignisArt::Bluescreen => "Bluescreen",
        EreignisArt::HartAus => "Ausgegangen ohne Herunterfahren",
        EreignisArt::Laufwerksfehler => "Laufwerksfehler",
        EreignisArt::Dateisystem => "Dateisystem beschädigt",
        EreignisArt::Hardwarefehler => "Hardwarefehler",
        EreignisArt::Grafiktreiber => "Grafiktreiber zurückgesetzt",
        EreignisArt::Grafikfehler => "Fehler des Grafiktreibers",
        EreignisArt::FehlerKern => "Hardwarefehler im Prozessorkern",
        EreignisArt::FehlerCache => "Hardwarefehler im Zwischenspeicher",
        EreignisArt::FehlerSpeicher => "Hardwarefehler im Arbeitsspeicher",
        EreignisArt::FehlerPcie => "PCIe-Übertragungsfehler",
        EreignisArt::TaktBegrenzt => "Takt von der Firmware begrenzt",
        EreignisArt::UpdateFehler => "Update fehlgeschlagen",
    };
    let mut aus = String::new();
    if !w.ereignisse.is_empty() {
        let zeilen = w.ereignisse.iter().map(|e| vec![art(e.art).to_string(), mal(e.anzahl), datum(e.zuletzt).unwrap_or_default()]);
        aus += &tabelle(&["Ereignis", "Wie oft", "Zuletzt"], zeilen);
    }
    aus + &abstuerze(w)
}

fn einzelheiten(w: &Werte, b: Bereich) -> String {
    match b {
        Bereich::Prozessor => prozessor(w),
        Bereich::Grafik => grafik(w),
        Bereich::Speicher => arbeitsspeicher(w),
        Bereich::Abstuerze => ereignisse(w),
        Bereich::Windows => windows(w),
        Bereich::Sicherheit => sicherheit(w),
        Bereich::Autostart => autostart(w),
        Bereich::Treiber => treiber(w),
        Bereich::Netzwerk => netz(w),
        Bereich::Akku => akku(w),
        Bereich::Laufwerke | Bereich::Platz => String::new(),
    }
}

fn abschnitt(w: &Werte, liste: &[Befund], b: Bereich) -> String {
    let (art, wort, satz) = lage(w, liste, b);
    let (id, titel) = name(b);
    // Laufwerke und Platz stehen offen da, alles andere klappt auf.
    let offen: String = match b {
        Bereich::Laufwerke => w.laufwerke.iter().map(|l| laufwerk(l, liste, w)).collect(),
        Bereich::Platz => w.partitionen.iter().map(partition).collect(),
        _ => String::new(),
    };
    let ohne = if art == "offen" { format!("<p class=\"leise\">{}</p>", html(&satz)) } else { String::new() };
    format!(
        "<section id=\"{id}\" class=\"bereich\"><header>{}<h2>{titel}</h2><p class=\"stufe {art}\">{}{wort}</p></header>{ohne}{}{offen}<details class=\"einzel\"><summary>Messwerte und Prüfumfang</summary><p class=\"leise\">{}</p>{}</details><p class=\"hoch\"><a href=\"#oben\">Zurück zur Übersicht</a></p></section>",
        symbole::bereich(b),
        symbole::stufe(art),
        befunde(liste, b),
        html(ratgeber::geprueft(b)),
        einzelheiten(w, b)
    )
}

fn grenzen(w: &Werte) -> String {
    let mut punkte = vec![
        "Prozessor-Temperatur und Gehäuselüfter: Ohne eigenen Treiber gibt Windows sie oft nicht her, und PC-Control installiert bewusst keinen.".to_string(),
        "Arbeitsspeicher: Der kurze Mustertest prüft nur einen Teil. Gründlicher ist die „Windows-Speicherdiagnose“ im Startmenü.".to_string(),
        "Stabilität: Wenige Sekunden Last finden grobe Fehler, keine seltenen.".to_string(),
    ];
    if !w.luecken.is_empty() {
        punkte.push(format!("Nicht auslesbar waren diesmal: {}.", w.luecken.join(", ")));
    }
    let punkte: String = punkte.iter().map(|p| format!("<li>{}</li>", html(p))).collect();
    format!("<section><h2>Was dieser Bericht nicht zeigt</h2><ul class=\"punkte\">{punkte}</ul></section>")
}

pub fn schreiben(w: &Werte, liste: &[Befund]) -> String {
    let grafik: Vec<&str> = w.grafik.iter().map(|g| g.name.as_str()).collect();
    let geraet = if w.akku.is_some() { format!("{} {}", w.system.hersteller, w.system.modell) } else { String::new() };
    let speicher = if w.ram.gesamt > 0 {
        format!("{} RAM", platz(w.ram.riegel.iter().fold(0u64, |s, r| s.saturating_add(r.bytes)).max(w.ram.gesamt)))
    } else {
        String::new()
    };
    let kern = [geraet.trim(), &w.cpu.name, &grafik.join(", "), &speicher].into_iter().filter(|t| !t.is_empty()).map(html).collect::<Vec<_>>().join(" · ");
    let hinweis = if w.beispiel { "<p class=\"beispiel\">Beispielbericht: Alle Werte sind erfunden.</p>" } else { "" };
    let ohne_test = match w.ohne_test {
        Some(OhneTest::Gewuenscht) => "<p class=\"ohne\">Die Belastungstests wurden mit --schnell weggelassen.</p>",
        Some(OhneTest::Akkubetrieb) => {
            "<p class=\"ohne\">Der PC lief im Akkubetrieb, deshalb fehlen die Belastungstests. Schließe das Netzteil an und starte PC-Control noch einmal.</p>"
        }
        None => "",
    };
    let bereiche = || BEREICHE.into_iter().filter(|b| *b != Bereich::Akku || w.akku.is_some());
    let kacheln: String = bereiche().map(|b| kachel(w, liste, b)).collect();
    let abschnitte: String = bereiche().map(|b| abschnitt(w, liste, b)).collect();
    format!(
        "<!doctype html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; script-src '{SKRIPT_HASH}'\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>PC-Control vom {datum}</title>\n\
         <style>{stil}</style>\n</head>\n<body>\n<main id=\"oben\">\n{hinweis}\
         <header class=\"kopf\"><p>PC-Control vom {datum}, {uhr} Uhr</p><h1>{urteil}</h1><p>{kern}</p>{ohne_test}</header>\n\
         <nav aria-label=\"Übersicht\"><ul class=\"kacheln\">{kacheln}</ul></nav>\n\
         {abschnitte}\n{grenzen}\n<footer><p>In diesem Bericht stehen keine Seriennummern, kein Nutzername und kein Rechnername. Die Namen deiner Programme stehen drin, schau also kurz drüber, bevor du ihn weitergibst.</p>\
         <p>Erstellt mit PC-Control {version}. Das Programm liest und misst nur und hat nichts verändert.</p></footer>\n</main>\n<script>{SKRIPT}</script>\n</body>\n</html>\n",
        datum = zeit::datum(w.zeit),
        uhr = zeit::uhrzeit(w.zeit),
        urteil = html(&urteil(liste)),
        stil = include_str!("bericht.css"),
        grenzen = grenzen(w),
        version = env!("CARGO_PKG_VERSION"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fremder_text_wird_nie_zu_html() {
        let boese = "<img src=x onerror=alert(1)>\"'&";
        let mut w = crate::beispiel::werte();
        w.cpu.name = boese.into();
        w.system.board = boese.into();
        w.luecken = vec![boese.into()];
        w.speicher = vec![(boese.into(), 1)];
        w.abstuerze = vec![(boese.into(), 9)];
        w.laufwerke.iter_mut().for_each(|l| (l.name, l.firmware) = (boese.into(), boese.into()));
        w.partitionen.iter_mut().for_each(|p| p.buchstabe = boese.into());
        w.grafik.iter_mut().for_each(|g| (g.name, g.treiber) = (boese.into(), boese.into()));
        w.netz.iter_mut().for_each(|n| n.name = boese.into());
        w.autostart.iter_mut().for_each(|a| (a.name, a.befehl) = (boese.into(), boese.into()));
        w.geraete = vec![Geraet { name: boese.into(), code: 28 }];
        w.treiber.iter_mut().for_each(|t| (t.geraet, t.anbieter, t.version) = (boese.into(), boese.into(), boese.into()));
        w.ram.riegel.iter_mut().for_each(|r| (r.platz, r.hersteller, r.typ) = (boese.into(), boese.into(), boese.into()));
        w.sicherheit.virenschutz = vec![Virenschutz { name: boese.into(), aktiv: true, aktuell: true }];
        w.sicherheit.firewall_fremd = Some(boese.into());
        (w.system.edition, w.system.ausgabe, w.system.build) = (boese.into(), boese.into(), boese.into());
        w.ram.riegel.iter_mut().for_each(|r| r.kanal = Some(boese.into()));
        w.grafik.iter_mut().for_each(|g| g.test = Some(Grafiktest { problem: Some(boese.into()), ..Default::default() }));
        w.prozessortest = Some(Prozessortest { waerme: Waerme::NichtMessbar(boese.into()), ..Default::default() });
        let seite = schreiben(&w, &bewerten::alles(&w));
        assert!(!seite.contains("<img"));
        assert!(seite.matches("&lt;img").count() > 20);
    }

    #[test]
    fn leerer_bericht_geht_auch() {
        let w = Werte::default();
        assert!(schreiben(&w, &bewerten::alles(&w)).contains("Alles in Ordnung"));
    }

    #[test]
    fn riegel_ohne_takt() {
        let mut w = Werte::default();
        w.ram.riegel = vec![Riegel { platz: "M0001".into(), bytes: 1 << 30, hersteller: String::new(), typ: String::new(), takt: 0, kanal: None }];
        let seite = schreiben(&w, &[]);
        assert!(seite.contains("unbekannt") && !seite.contains("0 MT/s"));
    }

    #[test]
    fn jede_kachel_hat_ihren_abschnitt() {
        let mut w = crate::beispiel::werte();
        w.akku = Some(Akku::default());
        let seite = schreiben(&w, &bewerten::alles(&w));
        for b in BEREICHE {
            let (id, _) = name(b);
            assert!(seite.contains(&format!("href=\"#{id}\"")) && seite.contains(&format!("id=\"{id}\"")), "{id}");
        }
    }

    #[test]
    fn ohne_messung_ist_nichts_gut() {
        let w = Werte { ohne_test: Some(OhneTest::Akkubetrieb), ..Default::default() };
        let liste = bewerten::alles(&w);
        for b in [Bereich::Prozessor, Bereich::Grafik, Bereich::Speicher, Bereich::Netzwerk, Bereich::Laufwerke] {
            assert_eq!(lage(&w, &liste, b).0, "offen", "{b:?}");
        }
        assert!(schreiben(&w, &liste).contains("im Akkubetrieb"));
    }

    /// Ändert sich das Skript, muss die Prüfsumme in der Richtlinie mitziehen.
    #[test]
    fn pruefsumme_passt_zum_skript() {
        use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
        let mut summe = [0u8; 32];
        // SAFETY: Ein- und Ausgabe sind gültige Puffer mit den angegebenen Längen.
        let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, SKRIPT.as_ptr(), SKRIPT.len() as u32, summe.as_mut_ptr(), 32) };
        assert_eq!(status, 0);
        let zeichen = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut text: String = summe
            .chunks(3)
            .flat_map(|drei| {
                let zahl = drei.iter().enumerate().fold(0u32, |z, (i, b)| z | u32::from(*b) << (16 - 8 * i));
                (0..=drei.len()).map(move |i| zeichen[(zahl >> (18 - 6 * i) & 63) as usize] as char)
            })
            .collect();
        text.push('=');
        assert_eq!(SKRIPT_HASH, format!("sha256-{text}"));
    }

    #[test]
    fn urteil_nennt_das_dringendste() {
        let b = |stufe| Befund { stufe, bereich: Bereich::Windows, titel: String::new(), text: String::new(), rat: None, laufwerk: None };
        assert_eq!(urteil(&[b(Stufe::Kritisch), b(Stufe::Warnung)]), "1 Sache braucht sofort Aufmerksamkeit");
        assert_eq!(urteil(&[b(Stufe::Warnung), b(Stufe::Warnung), b(Stufe::Tipp)]), "2 Dinge solltest du dir ansehen");
        assert_eq!(urteil(&[b(Stufe::Tipp), b(Stufe::Gut)]), "Alles in Ordnung, 1 Tipp");
    }
}
