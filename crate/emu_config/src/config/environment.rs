// Ver: 12 File: crate/emu_config/src/config/environment.rs

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ============================================================
// Окружение: плоская карта, ключи регистронезависимы
// ============================================================
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct EnvironmentConfig {
    pub variables: HashMap<String, String>,
}

impl Default for EnvironmentConfig {
    fn default() -> Self {
        let mut variables = HashMap::new();
        variables.insert("PATH".into(), "C:\\".into());
        variables.insert("COMSPEC".into(), "C:\\COMMAND.COM".into());
        variables.insert("PROMPT".into(), "$P$G".into());
        Self { variables }
    }
}

impl EnvironmentConfig {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.variables
            .get(&key.to_ascii_uppercase())
            .map(|s| s.as_str())
    }
}

impl<'de> Deserialize<'de> for EnvironmentConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let mut raw: Vec<(String, String)> = HashMap::<String, String>::deserialize(deserializer)?
            .into_iter()
            .collect();
        // Q144=A: детерминированный порядок. Побеждает лексикографически
        // больший ИСХОДНЫЙ ключ (побайтово: 'p' > 'P').
        raw.sort_by(|a, b| a.0.cmp(&b.0));

        let mut variables: HashMap<String, String> = HashMap::new();
        let mut origin: HashMap<String, String> = HashMap::new();
        for (k, v) in raw {
            let key = k.to_ascii_uppercase();
            if let Some(prev_key) = origin.insert(key.clone(), k.clone()) {
                let prev_val = variables.get(&key).cloned().unwrap_or_default();
                log::warn!(
                    "[environment] два ключа '{}' и '{}' нормализуются в '{}'; \
                     используется '{}' = '{}', отброшено '{}' = '{}'",
                    prev_key,
                    k,
                    key,
                    k,
                    v,
                    prev_key,
                    prev_val
                );
            }
            variables.insert(key, v);
        }
        Ok(Self { variables })
    }
}
