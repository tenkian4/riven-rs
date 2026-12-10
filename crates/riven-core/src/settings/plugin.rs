use std::collections::HashMap;
use std::str::FromStr;

/// Per-plugin settings, loaded from environment variables.
/// Prefix: RIVEN_PLUGIN_SETTING__{PLUGIN_PREFIX}__{KEY}
#[derive(Debug, Clone)]
pub struct PluginSettings {
    values: HashMap<String, String>,
    /// Maps normalized (lowercase) setting key -> exact environment variable name
    /// for keys populated from the process environment. Environment variables
    /// always take precedence over DB overrides.
    env_vars: HashMap<String, String>,
}

impl PluginSettings {
    pub fn load(prefix: &str) -> Self {
        let env_prefix = format!("RIVEN_PLUGIN_SETTING__{prefix}__");
        let mut values = HashMap::new();
        let mut env_vars = HashMap::new();
        for (key, value) in std::env::vars() {
            if let Some(suffix) = key.strip_prefix(&env_prefix) {
                let normalized = suffix.to_lowercase();
                if !value.trim().is_empty() {
                    env_vars.insert(normalized.clone(), key);
                }
                values.insert(normalized, value);
            }
        }

        Self { values, env_vars }
    }

    /// Returns the environment variable name controlling `key`, if any.
    pub fn env_var_for(&self, key: &str) -> Option<&str> {
        self.env_vars.get(&key.to_lowercase()).map(String::as_str)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values
            .get(&key.to_lowercase())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
    }

    pub fn get_or(&self, key: &str, default: &str) -> String {
        self.get(key).unwrap_or(default).to_string()
    }

    pub fn get_bool(&self, key: &str) -> bool {
        self.get(key)
            .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
    }

    pub fn get_parsed_or<T>(&self, key: &str, default: T) -> T
    where
        T: FromStr,
    {
        self.get(key)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }

    pub fn get_list(&self, key: &str) -> Vec<String> {
        self.get(key)
            .map(|v| {
                serde_json::from_str::<Vec<String>>(v)
                    .unwrap_or_else(|_| v.split(',').map(|s| s.trim().to_string()).collect())
            })
            .unwrap_or_default()
    }

    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn has_effective_values(&self) -> bool {
        self.values.keys().any(|key| self.get(key).is_some())
    }

    /// Merge DB-stored settings (JSON object of string values) into this map.
    /// Environment variables always take precedence over DB values.
    pub fn merge_db_override(&mut self, db_value: &serde_json::Value) {
        let Some(obj) = db_value.as_object() else {
            return;
        };

        for (key, value) in obj {
            let normalized = key.to_lowercase();
            if self.env_vars.contains_key(&normalized) {
                continue;
            }
            match setting_value_to_string(value) {
                Some(v) => {
                    self.values.insert(normalized, v);
                }
                None => {
                    self.values.remove(&normalized);
                }
            }
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        let map = self
            .values
            .iter()
            .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
            .collect();
        serde_json::Value::Object(map)
    }
}

#[cfg(test)]
impl PluginSettings {
    pub(super) fn from_pairs(values: &[(&str, &str)]) -> Self {
        Self {
            values: values
                .iter()
                .map(|(key, value)| (key.to_lowercase(), value.to_string()))
                .collect(),
            env_vars: HashMap::new(),
        }
    }

    pub(super) fn from_env_pairs(prefix: &str, values: &[(&str, &str)]) -> Self {
        let mut map = HashMap::new();
        let mut env_vars = HashMap::new();
        for (key, value) in values {
            let normalized = key.to_lowercase();
            if !value.trim().is_empty() {
                env_vars.insert(
                    normalized.clone(),
                    format!("RIVEN_PLUGIN_SETTING__{prefix}__{}", key.to_uppercase()),
                );
            }
            map.insert(normalized, value.to_string());
        }
        Self {
            values: map,
            env_vars,
        }
    }
}

fn setting_value_to_string(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) if !s.is_empty() => Some(s.clone()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => Some(value.to_string()),
        _ => None,
    }
}
