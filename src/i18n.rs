pub const LANGUAGES: [&str; 8] = [
    "English",
    "Français",
    "Deutsch",
    "简体中文",
    "日本語",
    "Русский",
    "العربية",
    "فارسی",
];
include!(concat!(env!("OUT_DIR"), "/messages.rs"));
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete() {
        let mut seen = std::collections::HashSet::new();
        for line in include_str!("../translations.txt").lines() {
            let key = line.split('|').next().unwrap();
            assert!(seen.insert(key));
            for l in 0..8 {
                assert!(!tr(l, key).is_empty());
            }
        }
        assert_eq!(tr(0, "settings"), "Settings");
        assert_eq!(tr(7, "settings"), "تنظیمات");
    }
}
