//! Schreibt den Bericht als einzelne HTML-Datei, ohne Skripte und ohne Zugriff aufs Netz.

use crate::bewerten::{self, Befund, Stufe};
use crate::laufwerke::attributname;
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

fn abschnitt(titel: &str, inhalt: &str) -> String {
    if inhalt.is_empty() { String::new() } else { format!("<section><h2>{}</h2>{inhalt}</section>", html(titel)) }
}

fn balken(prozent: u64, art: &str, beschreibung: &str) -> String {
    let p = prozent.min(100);
    format!("<div class=\"balken {art}\" role=\"img\" aria-label=\"{}\"><i style=\"width:{p}%\"></i></div>", html(beschreibung))
}

fn befunde(liste: &[Befund]) -> String {
    let wichtig: String = liste
        .iter()
        .filter(|b| b.stufe != Stufe::Gut)
        .map(|b| {
            let (art, wort) = klasse(b.stufe);
            format!("<li class=\"{art}\"><b class=\"marke\">{wort}</b><div><h3>{}</h3><p>{}</p></div></li>", html(&b.titel), html(&b.text))
        })
        .collect();
    let gut: String = liste
        .iter()
        .filter(|b| b.stufe == Stufe::Gut)
        .map(|b| {
            let zusatz = if b.text.is_empty() { String::new() } else { format!(" <span>{}</span>", html(&b.text)) };
            format!("<li>{}{zusatz}</li>", html(&b.titel))
        })
        .collect();
    let mut aus = String::new();
    if !wichtig.is_empty() {
        aus += &format!("<ul class=\"befunde\">{wichtig}</ul>");
    }
    if !gut.is_empty() {
        aus += &format!("<h2>In Ordnung</h2><ul class=\"haken\">{gut}</ul>");
    }
    format!("<section>{aus}</section>")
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
    let Some(g) = &l.gesundheit else {
        let grund = bewerten::warum_unbekannt(l, w.ohne_rechte);
        return format!(
            "<article class=\"laufwerk\"><header><div><h3>{}</h3><p>{}</p></div><div class=\"zustand\"><strong>unbekannt</strong></div></header><p>{}</p></article>",
            html(&l.name),
            html(&unterzeile),
            html(grund)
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

fn technik(w: &Werte) -> String {
    let s = &w.system;
    let datum = |d: Option<i64>| d.map(zeit::datum);
    let mit_datum = |text: &str, d: Option<i64>| if text.is_empty() { None } else { Some(datum(d).map_or(text.to_string(), |d| format!("{text} vom {d}"))) };
    let laufzeit = s.gestartet.map(|g| {
        let stunden = (w.zeit - g).max(0) / 3600;
        if stunden >= 48 { format!("{} Tage", stunden / 24) } else { mehrzahl(stunden as u64, "Stunde", "Stunden") }
    });
    let mut aus = format!(
        "<h3>System</h3>{}",
        werteliste(vec![
            ("Mainboard", Some(s.board.clone())),
            ("Gerät", w.akku.is_some().then(|| format!("{} {}", s.hersteller, s.modell))),
            ("BIOS", mit_datum(&s.bios, s.bios_datum)),
            ("Windows", Some(format!("{} {}", s.windows, s.ausgabe))),
            ("Build", Some(s.build.clone())),
            ("Installiert", datum(s.installiert)),
            ("Läuft seit", laufzeit),
        ])
    );
    let c = &w.cpu;
    aus += &format!(
        "<h3>Prozessor</h3>{}",
        werteliste(vec![
            ("Modell", Some(c.name.clone())),
            ("Kerne", (c.kerne > 0).then(|| format!("{} Kerne, {} Threads", c.kerne, c.threads))),
            ("Grundtakt", (c.takt_mhz > 0).then(|| format!("{:.1} GHz", f64::from(c.takt_mhz) / 1000.0).replace('.', ","))),
            ("Auslastung", c.last.map(|l| format!("{l} % beim Test"))),
        ])
    );
    let r = &w.ram;
    let einbau = |r: &Riegel| {
        let soll = bewerten::nenntakt(&r.typ).filter(|t| *t > r.takt + 100).map(|t| format!(" (verkauft für {t})")).unwrap_or_default();
        // Virtuelle Rechner nennen keinen Takt.
        let takt = if r.takt > 0 { format!("{} MT/s{soll}", r.takt) } else { "unbekannt".into() };
        vec![r.platz.clone(), platz(r.bytes), format!("{} {}", r.hersteller, r.typ).trim().to_string(), takt]
    };
    aus += &format!(
        "<h3>Arbeitsspeicher</h3>{}",
        werteliste(vec![
            ("Nutzbar", (r.gesamt > 0).then(|| platz(r.gesamt))),
            ("Gerade frei", (r.gesamt > 0).then(|| platz(r.frei))),
            ("Steckplätze", r.steckplaetze.map(|s| format!("{} von {s} belegt", r.riegel.len()))),
        ])
    );
    if !r.riegel.is_empty() {
        aus += &tabelle(&["Platz", "Größe", "Typ", "Takt"], r.riegel.iter().map(einbau));
    }
    if !w.speicher.is_empty() {
        let zeilen = w.speicher.iter().map(|(name, bytes)| vec![name.clone(), platz(*bytes)]);
        aus += &format!("<details><summary>Größte Verbraucher beim Test</summary>{}</details>", tabelle(&["Programm", "Speicher"], zeilen));
    }
    for g in &w.grafik {
        aus += &format!(
            "<h3>Grafikkarte</h3>{}",
            werteliste(vec![
                ("Modell", Some(g.name.clone())),
                ("Treiber", mit_datum(&g.treiber, g.treiber_datum)),
                ("Temperatur", g.temperatur.map(|t| format!("{t} °C"))),
                ("Lüfter", g.luefter.map(|l| if l == 0 { "steht".into() } else { format!("{l} %") })),
                ("Grafikspeicher", g.speicher.zip(g.speicher_belegt).map(|(s, b)| format!("{} von {} belegt", platz(b), platz(s)))),
                ("PCIe-Leitungen", g.leitungen.map(|(ist, m)| format!("{ist} von {m}"))),
            ])
        );
    }
    let bilder = w.bildschirme.iter().map(|b| ("Bildschirm", Some(format!("{} × {} mit {} Hz", b.breite, b.hoehe, b.hertz))));
    let netze = w.netz.iter().map(|n| {
        let mbit = n.bit_pro_sekunde / 1_000_000;
        let tempo = if mbit >= 1000 { format!("{} Gbit/s", (mbit as f64 / 1000.0).to_string().replace('.', ",")) } else { format!("{mbit} Mbit/s") };
        (if n.kabel { "Netzwerkkabel" } else { "WLAN" }, Some(format!("{tempo}, {}", n.name)))
    });
    aus += &format!("<h3>Bildschirme und Netzwerk</h3>{}", werteliste(bilder.chain(netze).collect()));
    if let Some(a) = &w.akku {
        aus += &format!(
            "<h3>Akku</h3>{}",
            werteliste(vec![
                ("Ladestand", a.ladestand.map(|l| format!("{l} %"))),
                ("Neu", a.neu_mwh.map(|m| format!("{} Wh", m / 1000))),
                ("Heute voll geladen", a.voll_mwh.map(|m| format!("{} Wh", m / 1000))),
            ])
        );
    }
    aus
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

fn grenzen(w: &Werte) -> String {
    let mut punkte = vec![
        "Prozessor-Temperatur und Gehäuselüfter: Windows gibt sie nicht zuverlässig her. Dafür bräuchte es einen eigenen Treiber, und den installiert PC-Check bewusst nicht.".to_string(),
        "Defekter Arbeitsspeicher: Das findet nur ein eigener Test, zum Beispiel die „Windows-Speicherdiagnose“ im Startmenü.".to_string(),
    ];
    if !w.luecken.is_empty() {
        punkte.push(format!("Nicht auslesbar waren diesmal: {}.", w.luecken.join(", ")));
    }
    let punkte: String = punkte.iter().map(|p| format!("<li>{}</li>", html(p))).collect();
    format!("<ul class=\"punkte\">{punkte}</ul>")
}

pub fn schreiben(w: &Werte, liste: &[Befund]) -> String {
    let grafik: Vec<&str> = w.grafik.iter().map(|g| g.name.as_str()).collect();
    let geraet = if w.akku.is_some() { format!("{} {}", w.system.hersteller, w.system.modell) } else { String::new() };
    let speicher = if w.ram.gesamt > 0 { format!("{} RAM", platz(w.ram.riegel.iter().map(|r| r.bytes).sum::<u64>().max(w.ram.gesamt))) } else { String::new() };
    let kern = [geraet.trim(), &w.cpu.name, &grafik.join(", "), &speicher].into_iter().filter(|t| !t.is_empty()).map(html).collect::<Vec<_>>().join(" · ");
    let hinweis = if w.beispiel { "<p class=\"beispiel\">Beispielbericht: Alle Werte sind erfunden.</p>" } else { "" };
    let laufwerke: String = w.laufwerke.iter().map(|l| laufwerk(l, liste, w)).collect();
    let teile = [
        befunde(liste),
        abschnitt("Laufwerke", &laufwerke),
        abschnitt("Speicherplatz", &w.partitionen.iter().map(partition).collect::<String>()),
        abschnitt("Technik", &technik(w)),
        abschnitt("Startet mit Windows", &autostart(w)),
        abschnitt("Abgestürzte Programme", &abstuerze(w)),
        abschnitt("Treiber", &treiber(w)),
        abschnitt("Was dieser Bericht nicht zeigt", &grenzen(w)),
    ]
    .concat();
    format!(
        "<!doctype html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>PC-Check vom {datum}</title>\n\
         <style>{stil}</style>\n</head>\n<body>\n<main>\n{hinweis}\
         <header class=\"kopf\"><p>PC-Check vom {datum}, {uhr} Uhr</p><h1>{urteil}</h1><p>{kern}</p></header>\n\
         {teile}\n<footer><p>In diesem Bericht stehen keine Seriennummern, kein Nutzername und kein Rechnername. Die Namen deiner Programme stehen drin, schau also kurz drüber, bevor du ihn weitergibst.</p>\
         <p>Erstellt mit PC-Check {version}. Das Programm liest nur und hat nichts verändert.</p></footer>\n</main>\n</body>\n</html>\n",
        datum = zeit::datum(w.zeit),
        uhr = zeit::uhrzeit(w.zeit),
        urteil = html(&urteil(liste)),
        stil = include_str!("bericht.css"),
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
        w.ram.riegel = vec![Riegel { platz: "M0001".into(), bytes: 1 << 30, hersteller: String::new(), typ: String::new(), takt: 0 }];
        let seite = schreiben(&w, &[]);
        assert!(seite.contains("unbekannt") && !seite.contains("0 MT/s"));
    }

    #[test]
    fn urteil_nennt_das_dringendste() {
        let b = |stufe| Befund { stufe, titel: String::new(), text: String::new(), laufwerk: None };
        assert_eq!(urteil(&[b(Stufe::Kritisch), b(Stufe::Warnung)]), "1 Sache braucht sofort Aufmerksamkeit");
        assert_eq!(urteil(&[b(Stufe::Warnung), b(Stufe::Warnung), b(Stufe::Tipp)]), "2 Dinge solltest du dir ansehen");
        assert_eq!(urteil(&[b(Stufe::Tipp), b(Stufe::Gut)]), "Alles in Ordnung, 1 Tipp");
    }
}
