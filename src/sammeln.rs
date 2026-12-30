//! Fragt Windows nach Hardware, Treibern, Autostart und Sicherheit.

use crate::werte::*;
use crate::{ereignisse, grafik, laufwerke, system, zeit};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::path::Path;
use std::thread;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
use wmi::{COMLibrary, WMIConnection};

/// Verbindung zu einem Bereich der Windows-Verwaltung. Merkt sich, was fehlschlug.
struct Quelle {
    verbindung: Option<WMIConnection>,
    luecken: Vec<String>,
}

impl Quelle {
    fn neu(bereich: &str) -> Quelle {
        let verbindung = COMLibrary::new().and_then(|com| WMIConnection::with_namespace_path(bereich, com)).ok();
        Quelle { verbindung, luecken: Vec::new() }
    }

    fn fragen<T: DeserializeOwned>(&mut self, was: &str, frage: &str) -> Vec<T> {
        let antwort = self.verbindung.as_ref().and_then(|v| v.raw_query::<T>(frage).ok());
        antwort.unwrap_or_else(|| {
            self.luecken.push(was.to_string());
            Vec::new()
        })
    }
}

fn sauber(text: Option<String>) -> String {
    let t = text.unwrap_or_default();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let klein = t.to_lowercase();
    let platzhalter =
        ["default string", "system product name", "system manufacturer", "unknown", "undefined", "not specified", "not available", "none", "o.e.m.", "n/a"];
    if klein.starts_with("to be filled") || platzhalter.contains(&klein.as_str()) { String::new() } else { t }
}

/// Macht aus „P0 CHANNEL A“ und „DIMM 0“ ein lesbares „Kanal A, DIMM 0“.
fn steckplatz(bank: &str, platz: &str) -> String {
    match bank.to_uppercase().split_once("CHANNEL ") {
        Some((_, kanal)) => format!("Kanal {kanal}, {platz}"),
        None => platz.to_string(),
    }
}

/// Speicherkanal aus „P0 CHANNEL A“, „ChannelB-DIMM0“ oder „DIMM_A1“. Sonst unbekannt.
fn kanal(bank: &str, platz: &str) -> Option<String> {
    let aus = |text: &str| {
        let t = text.to_uppercase();
        let rest = t.split_once("CHANNEL").or_else(|| t.split_once("DIMM_")).map(|(_, r)| r.trim_start_matches([' ', '_', '-']))?;
        let mut zeichen = rest.chars();
        let erstes = zeichen.next().filter(char::is_ascii_alphanumeric)?;
        Some(erstes.to_string())
    };
    aus(platz).or_else(|| aus(bank))
}

/// NVIDIA versteckt die bekannte Nummer in den letzten fünf Ziffern: 32.0.16.2147 ist 621.47.
fn treiberversion(version: &str, karte: &str) -> String {
    let ziffern: Vec<char> = version.chars().filter(char::is_ascii_digit).collect();
    if !karte.contains("NVIDIA") || ziffern.len() < 7 {
        return version.to_string();
    }
    let ende: String = ziffern[ziffern.len() - 5..].iter().collect();
    format!("{}.{}", &ende[..3], &ende[3..])
}

fn cim(text: Option<String>) -> Option<i64> {
    zeit::aus_cim(&text?)
}

fn schluessel(wurzel: winreg::HKEY, pfad: &str) -> Option<RegKey> {
    RegKey::predef(wurzel).open_subkey_with_flags(pfad, KEY_READ | KEY_WOW64_64KEY).ok()
}

fn zahl(wurzel: winreg::HKEY, pfad: &str, name: &str) -> Option<u32> {
    schluessel(wurzel, pfad)?.get_value(name).ok()
}

#[derive(Default)]
struct Hardware {
    system: System,
    cpu: Cpu,
    ram: Ram,
    grafik: Vec<Grafik>,
    partitionen: Vec<Partition>,
    speicher: Vec<(String, u64)>,
    akku: Option<Akku>,
    luecken: Vec<String>,
}

fn hardware() -> Hardware {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Rechner {
        manufacturer: Option<String>,
        model: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Board {
        manufacturer: Option<String>,
        product: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Bios {
        #[serde(rename = "SMBIOSBIOSVersion")]
        version: Option<String>,
        release_date: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Windows {
        caption: Option<String>,
        install_date: Option<String>,
        last_boot_up_time: Option<String>,
        total_visible_memory_size: Option<u64>,
        free_physical_memory: Option<u64>,
        system_drive: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Prozessor {
        name: Option<String>,
        number_of_cores: Option<u32>,
        number_of_logical_processors: Option<u32>,
        max_clock_speed: Option<u32>,
        load_percentage: Option<u16>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Modul {
        device_locator: Option<String>,
        bank_label: Option<String>,
        capacity: Option<u64>,
        manufacturer: Option<String>,
        part_number: Option<String>,
        configured_clock_speed: Option<u32>,
        speed: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Feld {
        memory_devices: Option<u16>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Karte {
        name: Option<String>,
        driver_version: Option<String>,
        driver_date: Option<String>,
        #[serde(rename = "PNPDeviceID")]
        kennung: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Platte {
        #[serde(rename = "DeviceID")]
        buchstabe: Option<String>,
        file_system: Option<String>,
        size: Option<u64>,
        free_space: Option<u64>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Prozess {
        name: Option<String>,
        working_set_size: Option<u64>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Batterie {
        estimated_charge_remaining: Option<u16>,
    }

    let mut q = Quelle::neu("ROOT\\CIMV2");
    let mut h = Hardware::default();
    for r in q.fragen::<Rechner>("Gerätename", "SELECT Manufacturer, Model FROM Win32_ComputerSystem") {
        h.system.hersteller = sauber(r.manufacturer);
        h.system.modell = sauber(r.model);
    }
    for b in q.fragen::<Board>("Mainboard", "SELECT Manufacturer, Product FROM Win32_BaseBoard") {
        h.system.board = format!("{} {}", sauber(b.manufacturer), sauber(b.product)).trim().to_string();
    }
    for b in q.fragen::<Bios>("BIOS", "SELECT SMBIOSBIOSVersion, ReleaseDate FROM Win32_BIOS") {
        h.system.bios = sauber(b.version);
        h.system.bios_datum = cim(b.release_date);
    }
    let mut systemlaufwerk = "C:".to_string();
    let frage = "SELECT Caption, InstallDate, LastBootUpTime, TotalVisibleMemorySize, FreePhysicalMemory, SystemDrive FROM Win32_OperatingSystem";
    for w in q.fragen::<Windows>("Windows-Version", frage) {
        h.system.windows = sauber(w.caption).trim_start_matches("Microsoft ").to_string();
        h.system.installiert = cim(w.install_date);
        h.system.gestartet = cim(w.last_boot_up_time);
        h.ram.gesamt = w.total_visible_memory_size.unwrap_or(0) * 1024;
        h.ram.frei = w.free_physical_memory.unwrap_or(0) * 1024;
        systemlaufwerk = w.system_drive.unwrap_or(systemlaufwerk);
    }
    if let Some(k) = schluessel(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") {
        // Ältere Ausgaben von Windows 10 kennen nur „ReleaseId“.
        h.system.ausgabe = k.get_value("DisplayVersion").or_else(|_| k.get_value("ReleaseId")).unwrap_or_default();
        let build: String = k.get_value("CurrentBuild").unwrap_or_default();
        let stand: u32 = k.get_value("UBR").unwrap_or_default();
        h.system.build = format!("{build}.{stand}");
        h.system.edition = k.get_value("EditionID").unwrap_or_default();
    }
    let plan = schluessel(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes")
        .and_then(|k| k.get_value::<String, _>("ActivePowerScheme").ok());
    h.system.energiesparplan = plan.is_some_and(|p| p.eq_ignore_ascii_case("a1841308-3541-4fab-bc81-f71556f20b4a"));

    h.system.tpm = system::tpm();
    h.system.bios_zeit = system::bios_zeit();

    let frage = "SELECT Name, NumberOfCores, NumberOfLogicalProcessors, MaxClockSpeed, LoadPercentage FROM Win32_Processor";
    for p in q.fragen::<Prozessor>("Prozessor", frage) {
        h.cpu = Cpu {
            name: sauber(p.name),
            kerne: h.cpu.kerne + p.number_of_cores.unwrap_or(0),
            threads: h.cpu.threads + p.number_of_logical_processors.unwrap_or(0),
            takt_mhz: p.max_clock_speed.unwrap_or(0),
            last: p.load_percentage,
            ..Default::default()
        };
    }
    h.cpu.kennung = system::kennung();
    h.cpu.microcode = system::microcode();
    h.cpu.hoechstzustand = system::hoechstzustand();
    let frage = "SELECT DeviceLocator, BankLabel, Capacity, Manufacturer, PartNumber, ConfiguredClockSpeed, Speed FROM Win32_PhysicalMemory";
    h.ram.riegel = q
        .fragen::<Modul>("Speicherriegel", frage)
        .into_iter()
        .map(|m| (sauber(m.bank_label.clone()), sauber(m.device_locator.clone()), m))
        .map(|(bank, ort, m)| Riegel {
            kanal: kanal(&bank, &ort),
            platz: steckplatz(&bank, &ort),
            bytes: m.capacity.unwrap_or(0),
            hersteller: sauber(m.manufacturer),
            typ: sauber(m.part_number),
            takt: m.configured_clock_speed.filter(|t| *t > 0).or(m.speed).unwrap_or(0),
        })
        .collect();
    let plaetze = q.fragen::<Feld>("Speicherplätze", "SELECT MemoryDevices FROM Win32_PhysicalMemoryArray");
    h.ram.steckplaetze = plaetze.iter().filter_map(|f| f.memory_devices).map(u32::from).max();

    h.grafik = q
        .fragen::<Karte>("Grafikkarte", "SELECT Name, DriverVersion, DriverDate, PNPDeviceID FROM Win32_VideoController")
        .into_iter()
        // Virtuelle Karten von Fernwartung und Aufnahmeprogrammen sagen nichts über den PC.
        .filter(|k| k.kennung.as_deref().is_some_and(|p| p.starts_with("PCI\\")))
        .map(|k| Grafik {
            treiber: treiberversion(&sauber(k.driver_version), k.name.as_deref().unwrap_or("")),
            name: sauber(k.name),
            treiber_datum: cim(k.driver_date),
            ..Default::default()
        })
        .collect();
    let frage = "SELECT DeviceID, FileSystem, Size, FreeSpace FROM Win32_LogicalDisk WHERE DriveType = 3";
    h.partitionen = q
        .fragen::<Platte>("Speicherplatz", frage)
        .into_iter()
        .filter_map(|p| {
            let buchstabe = p.buchstabe?;
            Some(Partition {
                system: buchstabe.eq_ignore_ascii_case(&systemlaufwerk),
                laufwerk: laufwerke::nummer_von(&buchstabe),
                buchstabe,
                dateisystem: sauber(p.file_system),
                bytes: p.size?,
                frei: p.free_space?,
            })
        })
        .collect();

    let mut summe: HashMap<String, u64> = HashMap::new();
    for p in q.fragen::<Prozess>("Laufende Programme", "SELECT Name, WorkingSetSize FROM Win32_Process") {
        let name = sauber(p.name);
        if !["System", "System Idle Process", "Memory Compression", "Registry", ""].contains(&name.as_str()) {
            *summe.entry(name).or_default() += p.working_set_size.unwrap_or(0);
        }
    }
    h.speicher = summe.into_iter().collect();
    h.speicher.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    h.speicher.truncate(6);

    let batterie = q.fragen::<Batterie>("Akku", "SELECT EstimatedChargeRemaining FROM Win32_Battery").into_iter().next();
    h.luecken = q.luecken;
    h.akku = batterie.map(|b| akku(b.estimated_charge_remaining));
    h
}

fn akku(ladestand: Option<u16>) -> Akku {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Neu {
        designed_capacity: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Voll {
        full_charged_capacity: Option<u32>,
    }
    let mut q = Quelle::neu("ROOT\\WMI");
    let neu = q.fragen::<Neu>("", "SELECT DesignedCapacity FROM BatteryStaticData");
    let voll = q.fragen::<Voll>("", "SELECT FullChargedCapacity FROM BatteryFullChargedCapacity");
    let summe = |w: Vec<Option<u32>>| {
        let s: u64 = w.into_iter().flatten().map(u64::from).sum();
        (s > 0).then_some(s)
    };
    Akku {
        ladestand,
        neu_mwh: summe(neu.into_iter().map(|n| n.designed_capacity).collect()),
        voll_mwh: summe(voll.into_iter().map(|v| v.full_charged_capacity).collect()),
    }
}

pub fn platten() -> (Vec<Laufwerk>, Vec<String>) {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Platte {
        device_id: Option<String>,
        friendly_name: Option<String>,
        media_type: Option<u16>,
        bus_type: Option<u16>,
        size: Option<u64>,
        firmware_version: Option<String>,
        health_status: Option<u16>,
    }
    let mut q = Quelle::neu("ROOT\\Microsoft\\Windows\\Storage");
    let frage = "SELECT DeviceId, FriendlyName, MediaType, BusType, Size, FirmwareVersion, HealthStatus FROM MSFT_PhysicalDisk";
    let mut liste: Vec<Laufwerk> = q
        .fragen::<Platte>("Laufwerke", frage)
        .into_iter()
        .filter_map(|p| {
            let bus = p.bus_type.unwrap_or(0);
            let name = sauber(p.friendly_name);
            Some(Laufwerk {
                nummer: p.device_id?.parse().ok()?,
                virtuell: matches!(bus, 14..=16) || name.to_lowercase().contains("virtual"),
                name,
                art: match p.media_type {
                    Some(3) => Art::Festplatte,
                    Some(4) => Art::Ssd,
                    _ if bus == 17 => Art::Ssd,
                    _ => Art::Unbekannt,
                },
                anschluss: match bus {
                    3 => "ATA",
                    7 => "USB",
                    8 => "RAID",
                    10 => "SAS",
                    11 => "SATA",
                    12 | 13 => "Speicherkarte",
                    14..=16 => "virtuell",
                    17 => "NVMe",
                    _ => "unbekannter Anschluss",
                }
                .into(),
                usb: matches!(bus, 7 | 12 | 13),
                bytes: p.size.unwrap_or(0),
                firmware: sauber(p.firmware_version),
                windows_urteil: p.health_status,
                gesundheit: None,
                tempo: None,
            })
        })
        .collect();
    liste.sort_by_key(|l| l.nummer);
    for l in liste.iter_mut().filter(|l| l.offen() && l.anschluss != "SATA") {
        l.gesundheit = laufwerke::nvme(l.nummer);
    }
    (liste, q.luecken)
}

fn geraete_und_treiber() -> (Vec<Geraet>, Vec<Treiber>, Vec<String>) {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Pnp {
        name: Option<String>,
        config_manager_error_code: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Signiert {
        device_name: Option<String>,
        driver_provider_name: Option<String>,
        driver_version: Option<String>,
        driver_date: Option<String>,
    }
    let mut q = Quelle::neu("ROOT\\CIMV2");
    let frage = "SELECT Name, ConfigManagerErrorCode FROM Win32_PnPEntity WHERE ConfigManagerErrorCode <> 0";
    let geraete = q
        .fragen::<Pnp>("Gerätemanager", frage)
        .into_iter()
        .map(|g| Geraet {
            name: Some(sauber(g.name)).filter(|n| !n.is_empty()).unwrap_or_else(|| "Unbekanntes Gerät".into()),
            code: g.config_manager_error_code.unwrap_or(0),
        })
        .collect();
    let frage = "SELECT DeviceName, DriverProviderName, DriverVersion, DriverDate FROM Win32_PnPSignedDriver WHERE DriverProviderName <> 'Microsoft'";
    let mut treiber: Vec<Treiber> = q
        .fragen::<Signiert>("Treiberliste", frage)
        .into_iter()
        .filter(|t| t.driver_provider_name.is_some())
        .map(|t| Treiber {
            geraet: sauber(t.device_name),
            anbieter: sauber(t.driver_provider_name),
            version: sauber(t.driver_version),
            datum: cim(t.driver_date),
        })
        .collect();
    treiber.sort_by(|a, b| (&a.anbieter, &a.geraet, &a.version).cmp(&(&b.anbieter, &b.geraet, &b.version)));
    treiber.dedup_by(|a, b| (&a.anbieter, &a.geraet, &a.version) == (&b.anbieter, &b.geraet, &b.version));
    (geraete, treiber, q.luecken)
}

fn sicherheit() -> (Sicherheit, Vec<String>) {
    #[derive(Deserialize)]
    struct Schutz {
        #[serde(rename = "displayName")]
        name: Option<String>,
        #[serde(rename = "productState")]
        zustand: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Update {
        installed_on: Option<String>,
    }
    let mut luecken = Vec::new();
    let mut s = Sicherheit::default();
    let mut q = Quelle::neu("ROOT\\SecurityCenter2");
    for v in q.fragen::<Schutz>("Virenschutz", "SELECT displayName, productState FROM AntiVirusProduct") {
        let z = v.zustand.unwrap_or(0);
        s.virenschutz.push(Virenschutz { name: sauber(v.name), aktiv: z >> 12 & 0xF == 1, aktuell: z & 0xF0 == 0 });
    }
    luecken.append(&mut q.luecken);
    // Windows Server führt die Liste nicht. Das heißt nicht, dass kein Schutz läuft.
    if s.virenschutz.is_empty() && luecken.is_empty() {
        luecken.push("Virenschutz".into());
    }
    // Fehlt diese Liste, gilt einfach die Windows-Firewall.
    let fremd = q.fragen::<Schutz>("", "SELECT displayName, productState FROM FirewallProduct");
    s.firewall_fremd = fremd.into_iter().find(|f| f.zustand.unwrap_or(0) >> 12 & 0xF == 1).map(|f| sauber(f.name));
    let mut q = Quelle::neu("ROOT\\CIMV2");
    let updates = q.fragen::<Update>("Windows-Updates", "SELECT InstalledOn FROM Win32_QuickFixEngineering");
    s.letztes_update = updates.into_iter().filter_map(|u| zeit::aus_us(&u.installed_on?)).max();
    luecken.append(&mut q.luecken);

    let firewall = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";
    for (profil, name) in [("StandardProfile", "private Netzwerke"), ("PublicProfile", "öffentliche Netzwerke")] {
        // Eine Vorgabe der Firma geht vor.
        let an = zahl(HKEY_LOCAL_MACHINE, &format!(r"SOFTWARE\Policies\Microsoft\WindowsFirewall\{profil}"), "EnableFirewall")
            .or_else(|| zahl(HKEY_LOCAL_MACHINE, &format!(r"{firewall}\{profil}"), "EnableFirewall"));
        if an == Some(0) {
            s.firewall_aus.push(name.into());
        }
    }
    s.secure_boot = zahl(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled").map(|v| v == 1);
    s.benutzerkontensteuerung = zahl(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "EnableLUA").map(|v| v == 1);
    s.trim_aus = zahl(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\FileSystem", "DisableDeleteNotification") == Some(1);
    s.neustart_noetig = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
    ]
    .iter()
    .any(|p| schluessel(HKEY_LOCAL_MACHINE, p).is_some());
    (s, luecken)
}

fn netz() -> (Vec<Netz>, Vec<String>) {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Karte {
        interface_description: Option<String>,
        ndis_physical_medium: Option<u32>,
        receive_link_speed: Option<u64>,
        hardware_interface: Option<bool>,
        media_connect_state: Option<u32>,
    }
    let mut q = Quelle::neu("ROOT\\StandardCimv2");
    let frage = "SELECT InterfaceDescription, NdisPhysicalMedium, ReceiveLinkSpeed, HardwareInterface, MediaConnectState FROM MSFT_NetAdapter";
    let netz = q
        .fragen::<Karte>("Netzwerk", frage)
        .into_iter()
        .filter(|k| k.hardware_interface == Some(true) && k.media_connect_state == Some(1))
        // 14 ist ein Netzwerkkabel (manche Treiber melden 0), 9 ist WLAN, alles andere sind Sonderfälle wie Bluetooth.
        .filter(|k| matches!(k.ndis_physical_medium, Some(0 | 9 | 14)))
        .map(|k| Netz { name: sauber(k.interface_description), kabel: k.ndis_physical_medium != Some(9), bit_pro_sekunde: k.receive_link_speed.unwrap_or(0) })
        .collect();
    (netz, q.luecken)
}

/// Ersetzt den Benutzerordner und Kontokennungen, damit nichts davon im Bericht steht.
fn ohne_namen(text: &str) -> String {
    let ordner = std::env::var("USERPROFILE").unwrap_or_default();
    // Die ASCII-Fassung ändert nie die Länge, deshalb passen die Stellen zum Original.
    let (klein, suche) = (text.to_ascii_lowercase(), ordner.to_ascii_lowercase());
    let (mut aus, mut ab) = (String::new(), 0);
    while let Some(treffer) = klein[ab..].find(&suche).filter(|_| !suche.is_empty()) {
        aus += &text[ab..ab + treffer];
        aus += "%USERPROFILE%";
        ab += treffer + suche.len();
    }
    aus += &text[ab..];
    // Umlaute in anderer Schreibweise findet die Suche oben nicht, dann lieber alles verbergen.
    if !ordner.is_empty() && aus.to_lowercase().contains(&ordner.to_lowercase()) {
        return "(Pfad verborgen)".into();
    }
    while let Some(start) = aus.find("S-1-5-21-") {
        let laenge = aus[start + 1..].find(|c: char| c != '-' && !c.is_ascii_digit()).map_or(aus.len() - start, |n| n + 1);
        aus.replace_range(start..start + laenge, "(Konto)");
    }
    aus
}

fn autostart() -> Vec<Autostart> {
    const ORT: &str = r"Software\Microsoft\Windows\CurrentVersion";
    // Ungerade erste Zahl heißt: im Task-Manager abgeschaltet.
    let abgeschaltet = |wurzel, art: &str, name: &str| {
        schluessel(wurzel, &format!(r"{ORT}\Explorer\StartupApproved\{art}"))
            .and_then(|k| k.get_raw_value(name).ok())
            .is_some_and(|w| w.bytes.first().is_some_and(|b| b & 1 == 1))
    };
    let mut liste = Vec::new();
    let quellen = [
        (HKEY_CURRENT_USER, KEY_WOW64_64KEY, "Run", false),
        (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, "Run", true),
        (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, "Run32", true),
    ];
    for (wurzel, sicht, art, fuer_alle) in quellen {
        let Ok(k) = RegKey::predef(wurzel).open_subkey_with_flags(format!(r"{ORT}\Run"), KEY_READ | sicht) else { continue };
        for (name, _) in k.enum_values().flatten() {
            let befehl: String = k.get_value(&name).unwrap_or_default();
            liste.push(Autostart { aktiv: !abgeschaltet(wurzel, art, &name), befehl: ohne_namen(&befehl), fuer_alle, name: ohne_namen(&name) });
        }
    }
    let ordner = r"Microsoft\Windows\Start Menu\Programs\Startup";
    for (umgebung, wurzel, fuer_alle) in [("APPDATA", HKEY_CURRENT_USER, false), ("ProgramData", HKEY_LOCAL_MACHINE, true)] {
        let Some(basis) = std::env::var_os(umgebung) else { continue };
        let Ok(eintraege) = std::fs::read_dir(Path::new(&basis).join(ordner)) else { continue };
        for e in eintraege.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            liste.push(Autostart {
                aktiv: !abgeschaltet(wurzel, "StartupFolder", &name),
                befehl: "Autostart-Ordner".into(),
                fuer_alle,
                name: ohne_namen(name.trim_end_matches(".lnk")),
            });
        }
    }
    liste.sort_by_key(|a| (!a.aktiv, a.name.to_lowercase()));
    liste
}

/// Sammelt alles gleichzeitig, damit es schnell geht.
pub fn alles() -> Werte {
    let mut w = Werte { zeit: zeit::jetzt(), ..Default::default() };
    thread::scope(|s| {
        let hardware = s.spawn(hardware);
        let platten = s.spawn(platten);
        let treiber = s.spawn(geraete_und_treiber);
        let sicherheit = s.spawn(sicherheit);
        let netz = s.spawn(netz);
        let ereignisse = s.spawn(ereignisse::sammeln);
        w.autostart = autostart();
        w.bildschirme = grafik::bildschirme();
        let nvidia = grafik::nvidia();

        let mut luecken = Vec::new();
        if let Ok(h) = hardware.join() {
            (w.system, w.cpu, w.ram, w.grafik) = (h.system, h.cpu, h.ram, h.grafik);
            (w.partitionen, w.speicher, w.akku) = (h.partitionen, h.speicher, h.akku);
            luecken.extend(h.luecken);
        }
        if let Ok((l, fehlt)) = platten.join() {
            w.laufwerke = l;
            luecken.extend(fehlt);
        }
        if let Ok((g, t, fehlt)) = treiber.join() {
            (w.geraete, w.treiber) = (g, t);
            luecken.extend(fehlt);
        }
        if let Ok((si, fehlt)) = sicherheit.join() {
            w.sicherheit = si;
            luecken.extend(fehlt);
        }
        if let Ok((n, fehlt)) = netz.join() {
            w.netz = n;
            luecken.extend(fehlt);
        }
        let (e, a, lesbar) = ereignisse.join().unwrap_or_default();
        (w.ereignisse, w.abstuerze) = (e, a);
        if !lesbar {
            luecken.push("Ereignisanzeige".into());
        }
        grafik::ergaenzen(&mut w.grafik, nvidia);
        w.luecken = luecken;
    });
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benutzerordner_wird_verborgen() {
        let ordner = std::env::var("USERPROFILE").unwrap();
        let text = format!("\"{}\\App\\a.exe\" --pfad {}\\b", ordner.to_uppercase(), ordner);
        assert_eq!(ohne_namen(&text), "\"%USERPROFILE%\\App\\a.exe\" --pfad %USERPROFILE%\\b");
        assert_eq!(ohne_namen(r"C:\Windows\x.exe"), r"C:\Windows\x.exe");
        assert_eq!(ohne_namen(r"C:\a\S-1-5-21-11-22-33-1000\b.exe S-1-5-21-7"), r"C:\a\(Konto)\b.exe (Konto)");
    }

    #[test]
    fn versionen_und_steckplaetze() {
        assert_eq!(treiberversion("32.0.16.2147", "NVIDIA GeForce RTX 3060"), "621.47");
        assert_eq!(treiberversion("31.0.24027.1012", "AMD Radeon RX 6800"), "31.0.24027.1012");
        assert_eq!(steckplatz("P0 CHANNEL A", "DIMM 1"), "Kanal A, DIMM 1");
        assert_eq!(steckplatz("BANK 0", "ChannelA-DIMM0"), "ChannelA-DIMM0");
        assert_eq!(kanal("P0 CHANNEL B", "DIMM 1").as_deref(), Some("B"));
        assert_eq!(kanal("BANK 2", "DIMM_A1").as_deref(), Some("A"));
        assert_eq!(kanal("BANK 0", "ChannelA-DIMM0").as_deref(), Some("A"));
        assert_eq!(kanal("BANK 0", "DIMM 0"), None);
    }

    #[test]
    fn platzhalter_des_herstellers_fallen_weg() {
        assert_eq!(sauber(Some("To Be Filled By O.E.M.".into())), "");
        assert_eq!(sauber(Some("  AMD   Ryzen 5  ".into())), "AMD Ryzen 5");
    }
}
