//! Alles, was der PC-Check über einen Rechner weiß.
//! Seriennummern, Nutzername und Rechnername werden bewusst nicht erfasst.

use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Debug)]
pub struct Werte {
    pub beispiel: bool,
    /// Zeitpunkt der Messung in Sekunden seit 1970.
    pub zeit: i64,
    pub system: System,
    pub cpu: Cpu,
    pub ram: Ram,
    pub grafik: Vec<Grafik>,
    pub bildschirme: Vec<Bildschirm>,
    pub netz: Vec<Netz>,
    pub laufwerke: Vec<Laufwerk>,
    pub partitionen: Vec<Partition>,
    pub autostart: Vec<Autostart>,
    pub geraete: Vec<Geraet>,
    pub treiber: Vec<Treiber>,
    pub sicherheit: Sicherheit,
    pub akku: Option<Akku>,
    pub ereignisse: Vec<Ereignis>,
    /// Abgestürzte Programme der letzten 30 Tage mit Anzahl.
    pub abstuerze: Vec<(String, u32)>,
    /// Programme mit dem größten Verbrauch an Arbeitsspeicher in Byte.
    pub speicher: Vec<(String, u64)>,
    /// Der Nutzer wollte keine Administratorrechte geben.
    pub ohne_rechte: bool,
    /// Was sich nicht auslesen ließ.
    pub luecken: Vec<String>,
    /// Warum die Belastungstests fehlen. `None` heißt, sie sind gelaufen.
    pub ohne_test: Option<OhneTest>,
    pub prozessortest: Option<Prozessortest>,
    pub speichertest: Option<Speichertest>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OhneTest {
    /// Mit `--schnell` gestartet.
    Gewuenscht,
    Akkubetrieb,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Waerme {
    /// Grad Celsius vor der Last und höchstens.
    Gemessen { ruhe: u32, hoechst: u32 },
    /// Mit Grund.
    NichtMessbar(String),
    #[default]
    Ungeprueft,
}

#[derive(Default, Clone, Debug)]
pub struct Prozessortest {
    /// Millionen Rechenschritte pro Sekunde mit einem und mit allen Kernen.
    pub einzeln: u64,
    pub alle: u64,
    pub threads: u32,
    /// Falsche Ergebnisse.
    pub fehler: u64,
    /// Erreichter Takt in MHz: bei einem Kern, mit allen Kernen am Anfang und am Ende.
    pub takt_einzeln: Option<u32>,
    pub takt_anfang: Option<u32>,
    pub takt_ende: Option<u32>,
    /// Leistung in Prozent des Grundtakts, mit allen Kernen.
    pub leistung_anfang: Option<u32>,
    pub leistung_ende: Option<u32>,
    /// Rechentempo mit allen Kernen am Anfang und am Ende.
    pub tempo_anfang: u64,
    pub tempo_ende: u64,
    pub waerme: Waerme,
    /// Niedrigste passive Grenze in Prozent, 100 heißt: Windows bremst nicht.
    pub passiv_grenze: Option<u32>,
    /// Wegen zu hoher Temperatur abgebrochen.
    pub abgebrochen: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Speichertest {
    pub geprueft: u64,
    pub fehler: u64,
    /// Kopierte Bytes pro Sekunde.
    pub tempo: u64,
}

/// Messwerte einer NVIDIA-Karte. Unter Last stehen die höchsten gesehenen Werte.
#[derive(Default, Clone, Debug)]
pub struct Nvidia {
    pub takt: Option<u32>,
    pub takt_hoechstens: Option<u32>,
    pub speichertakt: Option<u32>,
    /// Milliwatt.
    pub leistung: Option<u32>,
    pub leistung_grenze: Option<u32>,
    /// Gründe für gebremsten Takt, Bits wie bei NVIDIA.
    pub drosselung: Option<u64>,
    /// Ab dieser Temperatur bremst die Karte.
    pub temperatur_grenze: Option<u32>,
    /// PCIe-Generation jetzt und höchstens.
    pub generation: Option<(u32, u32)>,
    pub auslastung: Option<u32>,
    /// Nicht korrigierbare Speicherfehler, nur bei Karten mit Fehlerkorrektur.
    pub speicherfehler: Option<u64>,
}

#[derive(Default, Clone, Debug)]
pub struct Grafiktest {
    /// Milliarden Rechenschritte pro Sekunde.
    pub tempo: f64,
    pub fehler: u64,
    pub temperatur: Option<u32>,
    pub abgebrochen: bool,
    /// Warum der Test nicht zu Ende lief.
    pub problem: Option<String>,
    /// Der Treiber hat die Karte während des Tests zurückgesetzt.
    pub zurueckgesetzt: bool,
}

#[derive(Default, Clone, Debug)]
pub struct System {
    pub hersteller: String,
    pub modell: String,
    pub board: String,
    pub bios: String,
    pub bios_datum: Option<i64>,
    pub windows: String,
    pub ausgabe: String,
    pub build: String,
    pub installiert: Option<i64>,
    pub gestartet: Option<i64>,
    pub energiesparplan: bool,
    /// Ausgabe laut Registrierung, zum Beispiel „Core“ oder „Professional“.
    pub edition: String,
    pub tpm: Tpm,
    /// Dauer des letzten Starts von Windows in Millisekunden.
    pub startdauer: Option<u64>,
    /// Zeit, die das BIOS vor Windows gebraucht hat, in Millisekunden.
    pub bios_zeit: Option<u64>,
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum Tpm {
    #[default]
    Unbekannt,
    Fehlt,
    Fassung(u32),
}

#[derive(Default, Clone, Debug)]
pub struct Cpu {
    pub name: String,
    pub kerne: u32,
    pub threads: u32,
    pub takt_mhz: u32,
    pub last: Option<u16>,
    /// Kennung aus CPUID, Blatt 1.
    pub kennung: u32,
    pub microcode: Option<u32>,
    /// Im Energiesparplan erlaubter höchster Leistungszustand am Netz, in Prozent.
    pub hoechstzustand: Option<u32>,
}

#[derive(Default, Clone, Debug)]
pub struct Ram {
    pub gesamt: u64,
    pub frei: u64,
    pub steckplaetze: Option<u32>,
    pub riegel: Vec<Riegel>,
}

#[derive(Default, Clone, Debug)]
pub struct Riegel {
    pub platz: String,
    pub bytes: u64,
    pub hersteller: String,
    pub typ: String,
    pub takt: u32,
    /// Speicherkanal, falls das BIOS ihn nennt.
    pub kanal: Option<String>,
}

#[derive(Default, Clone, Debug)]
pub struct Grafik {
    pub name: String,
    pub treiber: String,
    pub treiber_datum: Option<i64>,
    pub temperatur: Option<u32>,
    pub luefter: Option<u32>,
    pub speicher: Option<u64>,
    pub speicher_belegt: Option<u64>,
    /// Genutzte und mögliche PCIe-Leitungen.
    pub leitungen: Option<(u32, u32)>,
    pub nvidia: Nvidia,
    pub test: Option<Grafiktest>,
}

#[derive(Default, Clone, Debug)]
pub struct Bildschirm {
    pub breite: u32,
    pub hoehe: u32,
    pub hertz: u32,
    pub hertz_moeglich: u32,
}

#[derive(Default, Clone, Debug)]
pub struct Netz {
    pub name: String,
    pub kabel: bool,
    pub bit_pro_sekunde: u64,
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum Art {
    Ssd,
    Festplatte,
    #[default]
    Unbekannt,
}

#[derive(Default, Clone, Debug)]
pub struct Laufwerk {
    pub nummer: u32,
    pub name: String,
    pub art: Art,
    pub anschluss: String,
    pub usb: bool,
    /// Laufwerk einer virtuellen Maschine oder eine eingehängte Datei.
    pub virtuell: bool,
    pub bytes: u64,
    pub firmware: String,
    /// Urteil von Windows: 0 gut, 1 Warnung, 2 schlecht.
    pub windows_urteil: Option<u16>,
    pub gesundheit: Option<Gesundheit>,
    pub tempo: Option<Lesetempo>,
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Lesetempo {
    /// Bytes pro Sekunde beim Lesen am Stück.
    pub am_stueck: u64,
    /// Zufällige Zugriffe mit 4 KB: mittlere Zeit je Zugriff in Mikrosekunden.
    pub zugriff: Option<u64>,
}

impl Laufwerk {
    /// Fehlen Gesundheitswerte, die ein ATA-Befehl liefern könnte?
    pub fn offen(&self) -> bool {
        !self.usb && !self.virtuell && self.gesundheit.is_none()
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Gesundheit {
    /// Verbrauchter Anteil der Lebensdauer in Prozent, kann über 100 liegen.
    pub verbraucht: Option<u8>,
    pub reserve: Option<u8>,
    pub reserve_grenze: Option<u8>,
    pub temperatur: Option<i32>,
    pub temperatur_grenze: Option<i32>,
    pub stunden: Option<u64>,
    pub einschaltungen: Option<u64>,
    pub geschrieben: Option<u64>,
    pub gelesen: Option<u64>,
    /// Wie oft der Strom ohne Herunterfahren wegfiel.
    pub stromausfaelle: Option<u64>,
    pub lesefehler: Option<u64>,
    pub ersetzte_sektoren: Option<u64>,
    pub wartende_sektoren: Option<u64>,
    pub kabelfehler: Option<u64>,
    /// Warnbits einer NVMe-SSD.
    pub warnbits: u8,
    /// Das Laufwerk meldet selbst, dass es bald ausfällt.
    pub ausfall_gemeldet: bool,
    pub attribute: Vec<Attribut>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Attribut {
    pub id: u8,
    pub wert: u8,
    pub schlechtester: u8,
    pub grenze: u8,
    pub roh: u64,
}

#[derive(Default, Clone, Debug)]
pub struct Partition {
    pub buchstabe: String,
    pub dateisystem: String,
    pub bytes: u64,
    pub frei: u64,
    pub system: bool,
    /// Nummer des Laufwerks, auf dem die Partition liegt.
    pub laufwerk: Option<u32>,
}

#[derive(Default, Clone, Debug)]
pub struct Autostart {
    pub name: String,
    pub befehl: String,
    pub fuer_alle: bool,
    pub aktiv: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Geraet {
    pub name: String,
    pub code: u32,
}

#[derive(Default, Clone, Debug)]
pub struct Treiber {
    pub geraet: String,
    pub anbieter: String,
    pub version: String,
    pub datum: Option<i64>,
}

#[derive(Default, Clone, Debug)]
pub struct Sicherheit {
    pub virenschutz: Vec<Virenschutz>,
    pub firewall_aus: Vec<String>,
    /// Name einer aktiven Firewall, die nicht von Windows stammt.
    pub firewall_fremd: Option<String>,
    pub secure_boot: Option<bool>,
    pub benutzerkontensteuerung: Option<bool>,
    pub letztes_update: Option<i64>,
    pub neustart_noetig: bool,
    pub trim_aus: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Virenschutz {
    pub name: String,
    pub aktiv: bool,
    pub aktuell: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Akku {
    pub neu_mwh: Option<u64>,
    pub voll_mwh: Option<u64>,
    pub ladestand: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EreignisArt {
    Bluescreen,
    HartAus,
    Laufwerksfehler,
    Dateisystem,
    Hardwarefehler,
    Grafiktreiber,
    Grafikfehler,
    /// Hardwarefehler nach Bauteil.
    FehlerKern,
    FehlerCache,
    FehlerSpeicher,
    FehlerPcie,
    TaktBegrenzt,
    UpdateFehler,
}

#[derive(Clone, Debug)]
pub struct Ereignis {
    pub art: EreignisArt,
    pub anzahl: u32,
    pub zuletzt: Option<i64>,
}
