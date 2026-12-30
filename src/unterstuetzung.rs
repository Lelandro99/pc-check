//! Bis wann Microsoft eine Windows-Fassung mit Sicherheitsupdates versorgt.
//!
//! Stand Dezember 2026. Quellen:
//! <https://learn.microsoft.com/en-us/windows/release-health/windows11-release-information>
//! <https://learn.microsoft.com/en-us/windows/release-health/release-information>
//! <https://learn.microsoft.com/en-us/lifecycle/products/windows-11-home-and-pro>
//! <https://learn.microsoft.com/en-us/lifecycle/products/windows-11-enterprise-and-education>

/// Letzter Tag mit Updates als „2027-10-12“. `None`, wenn nichts Belegtes bekannt ist.
pub fn ende(build: u32, edition: &str) -> Option<&'static str> {
    let privat = edition.starts_with("Core") || edition.starts_with("Professional");
    let firma = matches!(edition, "Enterprise" | "Education" | "IoTEnterprise");
    let iot = edition.starts_with("IoTEnterpriseS");
    if edition.starts_with("EnterpriseS") || iot {
        // Langzeit-Fassungen (LTSC) haben eigene Fristen.
        return match build {
            10240 => Some("2025-10-14"),
            14393 => Some("2026-10-13"),
            17763 => Some("2029-01-09"),
            19044 => Some(if iot { "2032-01-13" } else { "2027-01-12" }),
            26100 => Some(if iot { "2034-10-10" } else { "2029-10-09" }),
            _ => None,
        };
    }
    if !privat && !firma {
        return None;
    }
    let (kurz, lang) = match build {
        // Alle normalen Fassungen von Windows 10 sind spätestens mit 22H2 ausgelaufen.
        10240..=19045 => ("2025-10-14", "2025-10-14"),
        22000 => ("2023-10-10", "2024-10-08"),
        22621 => ("2024-10-08", "2025-10-14"),
        22631 => ("2025-11-11", "2026-11-10"),
        26100 => ("2026-10-13", "2027-10-12"),
        26200 => ("2027-10-12", "2028-10-10"),
        28000 => ("2028-03-14", "2029-03-13"),
        26300 => ("2028-10-10", "2029-10-09"),
        _ => return None,
    };
    Some(if privat { kurz } else { lang })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fristen_nach_ausgabe() {
        assert_eq!(ende(19045, "Core"), Some("2025-10-14"));
        assert_eq!(ende(26100, "Professional"), Some("2026-10-13"));
        assert_eq!(ende(26100, "Enterprise"), Some("2027-10-12"));
        assert_eq!(ende(26200, "CoreSingleLanguage"), Some("2027-10-12"));
        assert_eq!(ende(19044, "EnterpriseS"), Some("2027-01-12"));
        assert_eq!(ende(99999, "Core"), None);
        assert_eq!(ende(26200, "ServerStandard"), None);
        assert_eq!(ende(26200, ""), None);
    }
}
