//! Kleine Abfragen direkt bei Windows: Stromversorgung, Energiesparplan,
//! TPM, Startzeit und Angaben zum Prozessor.

use crate::werte::Tpm;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, PowerGetActiveScheme, PowerReadACValueIndex, SYSTEM_POWER_STATUS};
use windows_sys::core::GUID;
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};

/// Läuft der PC gerade ohne Netzteil?
pub fn im_akkubetrieb() -> bool {
    // SAFETY: Die Struktur besteht nur aus Zahlen, Windows füllt sie.
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut s) != 0 && s.ACLineStatus == 0
    }
}

/// „Maximaler Leistungszustand des Prozessors“ im aktiven Energiesparplan, am Netzteil.
pub fn hoechstzustand() -> Option<u32> {
    const PROZESSOR: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
    const HOECHSTENS: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec);
    let mut plan: *mut GUID = std::ptr::null_mut();
    // SAFETY: Windows legt die Kennung des Plans an, sie wird danach freigegeben.
    unsafe {
        if PowerGetActiveScheme(std::ptr::null_mut(), &mut plan) != 0 || plan.is_null() {
            return None;
        }
        let mut wert = 0;
        let antwort = PowerReadACValueIndex(std::ptr::null_mut(), plan, &PROZESSOR, &HOECHSTENS, &mut wert);
        LocalFree(plan.cast());
        (antwort == 0).then_some(wert)
    }
}

/// Fragt die TPM-Dienste von Windows, das geht ohne besondere Rechte.
pub fn tpm() -> Tpm {
    #[repr(C)]
    #[derive(Default)]
    struct Angaben {
        struktur: u32,
        fassung: u32,
        schnittstelle: u32,
        stand: u32,
    }
    type Abfrage = unsafe extern "system" fn(u32, *mut c_void) -> u32;
    let name: Vec<u16> = "tbs.dll\0".encode_utf16().collect();
    // SAFETY: Der Name endet mit null, gesucht wird nur im Systemordner. Form laut
    // Microsoft: Tbsi_GetDeviceInfo(Größe, Ziel). Das Ziel ist so groß wie angegeben.
    unsafe {
        let griff = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if griff.is_null() {
            return Tpm::Unbekannt;
        }
        let Some(zeiger) = GetProcAddress(griff, c"Tbsi_GetDeviceInfo".as_ptr().cast()) else { return Tpm::Unbekannt };
        let abfrage = std::mem::transmute::<unsafe extern "system" fn() -> isize, Abfrage>(zeiger);
        let mut a = Angaben::default();
        match abfrage(size_of::<Angaben>() as u32, (&raw mut a).cast()) {
            0 if a.fassung == 1 => Tpm::Fassung(1),
            0 if a.fassung == 2 => Tpm::Fassung(2),
            // TBS_E_TPM_NOT_FOUND
            0x8028_400F => Tpm::Fehlt,
            _ => Tpm::Unbekannt,
        }
    }
}

fn schluessel(pfad: &str) -> Option<RegKey> {
    RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(pfad, KEY_READ | KEY_WOW64_64KEY).ok()
}

/// Zeit, die das BIOS beim letzten Start vor Windows gebraucht hat.
pub fn bios_zeit() -> Option<u64> {
    let k = schluessel(r"SYSTEM\CurrentControlSet\Control\Session Manager\Power")?;
    k.get_value::<u32, _>("FwPOSTTime").ok().filter(|z| *z > 0).map(u64::from)
}

/// Die Fassung steht je nach Hersteller allein oder in der oberen Hälfte.
fn microcode_aus(bytes: &[u8]) -> Option<u32> {
    let zahl = |ab: usize| Some(u32::from_le_bytes(bytes.get(ab..ab + 4)?.try_into().ok()?));
    zahl(4).filter(|z| *z > 0).or_else(|| zahl(0).filter(|z| *z > 0))
}

pub fn microcode() -> Option<u32> {
    let k = schluessel(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")?;
    microcode_aus(&k.get_raw_value("Update Revision").ok()?.bytes)
}

/// Familie, Modell und Stepping laut CPUID, Blatt 1. 0 auf anderen Bauarten.
pub fn kennung() -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::x86_64::__cpuid(1).eax
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microcode_in_beiden_formen() {
        assert_eq!(microcode_aus(&[0, 0, 0, 0, 0x2B, 0x01, 0, 0]), Some(0x12B));
        assert_eq!(microcode_aus(&[0x2F, 0x01, 0, 0]), Some(0x12F));
        assert_eq!(microcode_aus(&[0; 8]), None);
        assert_eq!(microcode_aus(&[1, 2]), None);
    }
}
