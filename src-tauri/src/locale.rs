use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

fn supported_language(lang_id: u16) -> &'static str {
    // PRIMARYLANGID removes the sublanguage bits from a Windows LANGID.
    if lang_id & 0x03ff == 0x12 {
        "ko"
    } else {
        "en"
    }
}

#[tauri::command]
pub fn display_language() -> &'static str {
    supported_language(unsafe { GetUserDefaultUILanguage() })
}

pub fn text(ko: &'static str, en: &'static str) -> &'static str {
    if display_language() == "ko" {
        ko
    } else {
        en
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supports_korean_and_defaults_to_english() {
        assert_eq!(supported_language(0x0412), "ko");
        assert_eq!(supported_language(0x0409), "en");
        assert_eq!(supported_language(0x040c), "en");
    }
}
