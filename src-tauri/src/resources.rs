//! 内置文本资源：随包 JSON，而不是硬编码在逻辑里，方便后续替换和社区维护。

use std::sync::OnceLock;

use serde::Deserialize;

use crate::settings::Equivalent;

const QUOTES: &str = include_str!("../resources/quotes.json");
const ITEMS: &str = include_str!("../resources/items.json");

#[derive(Debug, Clone, Deserialize)]
pub struct BuiltinItem {
    pub name: String,
    pub unit: String,
    pub price: f64,
}

fn quotes() -> &'static Vec<String> {
    static CELL: OnceLock<Vec<String>> = OnceLock::new();
    CELL.get_or_init(|| {
        serde_json::from_str(QUOTES).unwrap_or_else(|_| vec!["看清每一秒的价值".into()])
    })
}

fn items() -> &'static Vec<BuiltinItem> {
    static CELL: OnceLock<Vec<BuiltinItem>> = OnceLock::new();
    CELL.get_or_init(|| {
        serde_json::from_str(ITEMS).unwrap_or_else(|_| {
            vec![BuiltinItem {
                name: "咖啡".into(),
                unit: "杯".into(),
                price: 30.0,
            }]
        })
    })
}

/// 内置语录
pub fn builtin_quotes() -> &'static [String] {
    quotes()
}

/// 内置物品单价的默认值（用户可改，改的是自己的配置副本）
pub fn default_equivalents() -> Vec<Equivalent> {
    items()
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
    fn resources_are_valid() {
        assert!(builtin_quotes().len() >= 20);
        assert!(!default_equivalents().is_empty());
        assert!(default_equivalents().iter().all(|e| e.price > 0.0));
    }
}
