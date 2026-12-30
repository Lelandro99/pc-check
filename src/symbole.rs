//! Eigene kleine Zeichnungen als SVG, eine je Bereich und je Stufe.

use crate::bewerten::Bereich;

fn svg(inhalt: &str) -> String {
    format!(
        "<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{inhalt}</svg>"
    )
}

pub fn bereich(b: Bereich) -> String {
    svg(match b {
        Bereich::Prozessor => {
            "<rect x=\"6\" y=\"6\" width=\"12\" height=\"12\" rx=\"1.5\"/><path d=\"M9 6V3M15 6V3M9 21v-3M15 21v-3M6 9H3M6 15H3M21 9h-3M21 15h-3\"/>"
        }
        Bereich::Grafik => "<path d=\"M3 4v16M3 7h18v9H3M7 16v3h7v-3\"/><circle cx=\"15\" cy=\"11.5\" r=\"2.5\"/>",
        Bereich::Speicher => "<path d=\"M3 7h18v9h-8v-2h-2v2H3zM7 10v3M11 10v3M15 10v3M18 16v2M6 16v2\"/>",
        Bereich::Laufwerke => "<rect x=\"3\" y=\"5\" width=\"18\" height=\"14\" rx=\"2\"/><path d=\"M3 14h18M7 16.5h.01M11 16.5h.01\"/>",
        Bereich::Platz => "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M12 3v9l7 5.5\"/>",
        Bereich::Abstuerze => "<path d=\"M3 12h4l2.500-7 4 14 2.500-7h5\"/>",
        Bereich::Windows => "<path d=\"M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z\"/>",
        Bereich::Sicherheit => "<path d=\"M12 3l8 3v5c0 5-3.500 8.500-8 10-4.500-1.500-8-5-8-10V6z\"/>",
        Bereich::Autostart => "<path d=\"M12 3v8M7 6a8 8 0 1 0 10 0\"/>",
        Bereich::Treiber => {
            "<path d=\"M14.500 5a4.500 4.500 0 0 0-4 6L4 17.500 6.500 20l6.500-6.500a4.500 4.500 0 0 0 6-5.500l-3 3-3-3 3-3a4.500 4.500 0 0 0-1.500-.500z\"/>"
        }
        Bereich::Netzwerk => "<path d=\"M9 4h6v5H9zM3 15h6v5H3zM15 15h6v5h-6zM12 9v3M6 15v-3h12v3\"/>",
        Bereich::Akku => "<rect x=\"3\" y=\"7\" width=\"16\" height=\"10\" rx=\"2\"/><path d=\"M22 10v4M7 10v4M11 10v4\"/>",
    })
}

/// Zeichen für die Stufe. Die Form unterscheidet sich, nicht nur die Farbe.
pub fn stufe(klasse: &str) -> String {
    svg(match klasse {
        "kritisch" => "<path d=\"M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 8v5M12 16.500h.01\"/>",
        "warnung" => "<path d=\"M12 4l9.500 16h-19zM12 10v4M12 17h.01\"/>",
        "tipp" => "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M12 11v6M12 7.500h.01\"/>",
        "gut" => "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M8 12.500l2.800 2.800L16 9.500\"/>",
        _ => "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M8 12h8\"/>",
    })
}
