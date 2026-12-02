//! Shared desktop locale. Only user-facing presentation uses translated strings.
use std::sync::{
    OnceLock,
    atomic::{AtomicU8, Ordering},
};
#[path = "i18n_catalog.rs"]
mod catalog;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    Cs = 1,
    En = 2,
    De = 3,
}
impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Cs => "cs",
            Self::En => "en",
            Self::De => "de",
        }
    }
    pub fn currency(self) -> &'static str {
        match self {
            Self::Cs => "CZK",
            Self::En => "USD",
            Self::De => "EUR",
        }
    }
    fn from_primary(id: u16) -> Self {
        match id & 0x03ff {
            0x05 => Self::Cs,
            0x07 => Self::De,
            _ => Self::En,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Mode {
    Auto = 0,
    Cs = 1,
    En = 2,
    De = 3,
}
impl Mode {
    fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cs => "cs",
            Self::En => "en",
            Self::De => "de",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "cs" => Self::Cs,
            "en" => Self::En,
            "de" => Self::De,
            _ => Self::Auto,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Auto => t("Podle systému"),
            Self::Cs => "Čeština",
            Self::En => "English",
            Self::De => "Deutsch",
        }
    }
}
static MODE: AtomicU8 = AtomicU8::new(0);
static OS: OnceLock<Language> = OnceLock::new();
const REGISTRY: &str = r"Software\Instax Desktop";
fn os_language() -> Language {
    *OS.get_or_init(|| {
        Language::from_primary(unsafe {
            windows_sys::Win32::Globalization::GetUserDefaultUILanguage()
        })
    })
}
fn mode() -> Mode {
    match MODE.load(Ordering::Relaxed) {
        1 => Mode::Cs,
        2 => Mode::En,
        3 => Mode::De,
        _ => Mode::Auto,
    }
}
pub fn language() -> Language {
    match mode() {
        Mode::Auto => os_language(),
        Mode::Cs => Language::Cs,
        Mode::En => Language::En,
        Mode::De => Language::De,
    }
}
pub fn currency_symbol(currency: &str) -> &str {
    match currency {
        "CZK" => "Kč",
        "EUR" => "€",
        "USD" => "$",
        _ => currency,
    }
}
pub fn format_price(amount: f64, currency: &str) -> String {
    let amount = format!("{amount:.2}");
    match currency {
        "CZK" | "EUR" => format!("{} {}", amount.replace('.', ","), currency_symbol(currency)),
        "USD" => format!("${amount}"),
        _ => format!("{amount} {currency}"),
    }
}
pub fn init() {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let stored = key
        .open_subkey(REGISTRY)
        .and_then(|k| k.get_value::<String, _>("Language"))
        .unwrap_or_default();
    MODE.store(Mode::parse(&stored) as u8, Ordering::Relaxed);
    let _ = os_language();
}
fn save(selected: Mode) -> std::io::Result<()> {
    let (key, _) =
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(REGISTRY)?;
    key.set_value("Language", &selected.code())?;
    MODE.store(selected as u8, Ordering::Relaxed);
    Ok(())
}
pub fn t(key: &str) -> &str {
    translate(language(), key)
}
fn translate(lang: Language, key: &str) -> &str {
    match (lang, catalog::lookup(key)) {
        (Language::En, Some((en, _))) => en,
        (Language::De, Some((_, de))) => de,
        _ => key,
    }
}
/// Keep canonical status and error strings intact. Translate known prefixes at display time.
pub fn message(raw: &str) -> String {
    let exact = t(raw);
    if exact != raw {
        return exact.to_owned();
    }
    for prefix in [
        "Spojení přerušeno:",
        "USB · přenos",
        "Přenos fotografie ·",
        "BLE · blok",
        "USB RGB · blok",
        "Link COM · blok",
        "Automatická detekce ·",
        "Tiskárna nenalezena nebo neověřena.",
    ] {
        if let Some(rest) = raw.strip_prefix(prefix) {
            return format!("{}{}", t(prefix), rest);
        }
    }
    raw.to_owned()
}
pub fn controls(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let id = egui::Id::new("instax-language-save-error");
    ui.label(t("Jazyk rozhraní"));
    let mut selected = mode();
    egui::ComboBox::from_id_salt("instax-language-mode")
        .selected_text(selected.label())
        .width(ui.available_width().min(300.))
        .show_ui(ui, |ui| {
            for m in [Mode::Auto, Mode::Cs, Mode::En, Mode::De] {
                ui.selectable_value(&mut selected, m, m.label());
            }
        });
    if selected != mode() {
        let failed = save(selected).is_err();
        ctx.data_mut(|d| d.insert_temp(id, failed));
        ctx.request_repaint();
    }
    if ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
        ui.colored_label(crate::style::error(ui), t("Nastavení jazyka nelze uložit."));
    }
    ui.label(format!("{}: {}", t("Jazyk Windows"), os_language().code()));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn currency_mapping() {
        assert_eq!(Language::Cs.currency(), "CZK");
        assert_eq!(Language::En.currency(), "USD");
        assert_eq!(Language::De.currency(), "EUR");
        assert_eq!(format_price(24., "CZK"), "24,00 Kč");
        assert_eq!(format_price(0.95, "EUR"), "0,95 €");
        assert_eq!(format_price(1.2, "USD"), "$1.20");
    }
    #[test]
    fn locale_mapping() {
        assert_eq!(Language::from_primary(0x0405), Language::Cs);
        assert_eq!(Language::from_primary(0x0807), Language::De);
        assert_eq!(Language::from_primary(0x040c), Language::En);
        assert_eq!(translate(Language::Cs, "Historie"), "Historie");
        assert_eq!(translate(Language::En, "Historie"), "History");
        assert_eq!(translate(Language::De, "Historie"), "Verlauf");
        assert_eq!(translate(Language::En, "FI033"), "FI033");
        assert_eq!(Mode::parse("unknown"), Mode::Auto);
    }
}
