//! Zahlen und Text in deutscher Schreibweise.

/// Macht Text sicher für HTML.
pub fn html(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    for z in text.chars() {
        match z {
            '&' => aus += "&amp;",
            '<' => aus += "&lt;",
            '>' => aus += "&gt;",
            '"' => aus += "&quot;",
            '\'' => aus += "&#39;",
            _ => aus.push(z),
        }
    }
    aus
}

pub fn tausender(zahl: u64) -> String {
    let ziffern = zahl.to_string();
    let mut aus = String::new();
    for (n, z) in ziffern.chars().enumerate() {
        if n > 0 && (ziffern.len() - n).is_multiple_of(3) {
            aus.push('.');
        }
        aus.push(z);
    }
    aus
}

fn komma(wert: f64) -> String {
    if wert >= 100.0 { tausender(wert.round() as u64) } else { format!("{wert:.1}").trim_end_matches(".0").replace('.', ",") }
}

/// So wie der Hersteller auf der Packung rechnet.
pub fn menge(bytes: u64) -> String {
    match bytes as f64 {
        b if b >= 0.9995e12 => format!("{} TB", komma(b / 1e12)),
        b if b >= 0.9995e9 => format!("{} GB", komma(b / 1e9)),
        b => format!("{} MB", komma(b / 1e6)),
    }
}

/// So wie der Windows-Explorer rechnet.
pub fn platz(bytes: u64) -> String {
    const K: f64 = 1024.0;
    match bytes as f64 {
        b if b >= K * K * K * K => format!("{} TB", komma(b / (K * K * K * K))),
        b if b >= K * K * K => format!("{} GB", komma(b / (K * K * K))),
        b => format!("{} MB", komma(b / (K * K))),
    }
}

pub fn mehrzahl(anzahl: u64, eins: &str, viele: &str) -> String {
    if anzahl == 1 { format!("1 {eins}") } else { format!("{} {viele}", tausender(anzahl)) }
}

/// „einmal“, „zweimal“ und ab vier als Zahl.
pub fn mal(anzahl: u32) -> String {
    match anzahl {
        1 => "einmal".into(),
        2 => "zweimal".into(),
        3 => "dreimal".into(),
        n => format!("{}-mal", tausender(u64::from(n))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deutsche_schreibweise() {
        assert_eq!(tausender(1_234_567), "1.234.567");
        assert_eq!((tausender(0), tausender(999)), ("0".into(), "999".into()));
        assert_eq!(menge(500_107_862_016), "500 GB");
        assert_eq!(menge(19_822_078_464_000), "19,8 TB");
        assert_eq!(menge(1_000_204_886_016), "1 TB");
        assert_eq!(platz(34_277_593_088), "31,9 GB");
        assert_eq!(platz(8 << 30), "8 GB");
        assert_eq!((mal(1), mal(9)), ("einmal".into(), "9-mal".into()));
        assert_eq!(html("<a href='x'>&\""), "&lt;a href=&#39;x&#39;&gt;&amp;&quot;");
    }
}
