//! 内置文本资源：随包 JSON，而不是硬编码在逻辑里，方便后续替换和社区维护。
//! 中英文各一份，按当前的界面语言取。

use std::sync::OnceLock;

use serde::Deserialize;

use crate::i18n::Lang;
use crate::settings::Equivalent;

const QUOTES_ZH: &str = include_str!("../resources/quotes.json");
const QUOTES_EN: &str = include_str!("../resources/quotes.en-US.json");
const ITEMS_ZH: &str = include_str!("../resources/items.json");
const ITEMS_EN: &str = include_str!("../resources/items.en-US.json");

#[derive(Debug, Clone, Deserialize)]
pub struct BuiltinItem {
    pub name: String,
    pub unit: String,
    pub price: f64,
}

fn quotes(lang: Lang) -> &'static Vec<String> {
    static ZH: OnceLock<Vec<String>> = OnceLock::new();
    static EN: OnceLock<Vec<String>> = OnceLock::new();
    // 文件坏了也不让应用起不来：退回一句最要紧的话
    let fallback = || {
        vec![
            "看清每一秒的价值".to_string(),
            "See the value of every second.".to_string(),
        ]
    };
    match lang {
        Lang::ZhCn => {
            ZH.get_or_init(|| serde_json::from_str(QUOTES_ZH).unwrap_or_else(|_| fallback()))
        }
        Lang::EnUs => {
            EN.get_or_init(|| serde_json::from_str(QUOTES_EN).unwrap_or_else(|_| fallback()))
        }
    }
}

fn items(lang: Lang) -> &'static Vec<BuiltinItem> {
    static ZH: OnceLock<Vec<BuiltinItem>> = OnceLock::new();
    static EN: OnceLock<Vec<BuiltinItem>> = OnceLock::new();
    let fallback = || {
        vec![BuiltinItem {
            name: "coffee".into(),
            unit: String::new(),
            price: 5.0,
        }]
    };
    match lang {
        Lang::ZhCn => {
            ZH.get_or_init(|| serde_json::from_str(ITEMS_ZH).unwrap_or_else(|_| fallback()))
        }
        Lang::EnUs => {
            EN.get_or_init(|| serde_json::from_str(ITEMS_EN).unwrap_or_else(|_| fallback()))
        }
    }
}

/// 内置语录
pub fn builtin_quotes(lang: Lang) -> &'static [String] {
    quotes(lang)
}

/// 内置物品单价的默认值（用户可改，改的是自己的配置副本）
pub fn default_equivalents(lang: Lang) -> Vec<Equivalent> {
    items(lang)
        .iter()
        .map(|i| Equivalent {
            name: i.name.clone(),
            unit: i.unit.clone(),
            price: i.price,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resources_are_valid_in_every_language() {
        for lang in [Lang::ZhCn, Lang::EnUs] {
            assert!(builtin_quotes(lang).len() >= 20, "{lang:?} 的内置语录太少");
            let items = default_equivalents(lang);
            assert!(!items.is_empty());
            assert!(items.iter().all(|e| e.price > 0.0));
        }
    }
}
