use super::plugin::{Plugin, PluginInfo};
use std::collections::HashMap;

pub struct PluginRegistry {
    plugins: HashMap<String, Box<dyn Plugin>>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self {
            plugins: HashMap::new(),
        }
    }

    pub fn register(&mut self, plugin: Box<dyn Plugin>) {
        let key = plugin.config_key();
        self.plugins.insert(key, plugin);
    }

    /// Resolve by "namespace.capability" (explicit) or "capability" (auto-resolve)
    pub fn resolve(&self, target: &str) -> Result<&dyn Plugin, ResolveError> {
        // If contains a dot, treat as namespace.capability
        if let Some((ns, cap)) = target.rsplit_once('.') {
            if let Some(p) = self.find_by_qualified(ns, cap) {
                return Ok(p);
            }
            return Err(ResolveError::NotFound {
                namespace: ns.to_string(),
                capability: cap.to_string(),
            });
        }

        // No dot — auto-resolve by capability name
        let matches: Vec<&dyn Plugin> = self.plugins.values()
            .filter(|p| p.capabilities().iter().any(|c| *c == target))
            .map(|p| p.as_ref())
            .collect();

        match matches.len() {
            0 => Err(ResolveError::NoMatch { capability: target.to_string() }),
            1 => Ok(matches[0]),
            _ => Err(ResolveError::Ambiguous {
                capability: target.to_string(),
                options: matches.iter().map(|p| p.config_key()).collect(),
            }),
        }
    }

    fn find_by_qualified(&self, namespace: &str, capability: &str) -> Option<&dyn Plugin> {
        self.plugins.values()
            .find(|p| {
                p.namespace() == namespace
                    && p.capabilities().iter().any(|c| *c == capability)
            })
            .map(|p| p.as_ref())
    }

    pub fn list_all(&self) -> Vec<PluginInfo> {
        self.plugins.values().map(|p| p.info()).collect()
    }
}

#[derive(Debug)]
pub enum ResolveError {
    NotFound { namespace: String, capability: String },
    NoMatch { capability: String },
    Ambiguous { capability: String, options: Vec<String> },
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::NotFound { namespace, capability } => {
                write!(f, "Plugin '{namespace}.{capability}' not found")
            }
            ResolveError::NoMatch { capability } => {
                write!(f, "No plugin provides capability '{capability}'")
            }
            ResolveError::Ambiguous { capability, options } => {
                write!(f, "Multiple plugins provide '{capability}'. Please specify:\n")?;
                for opt in options {
                    writeln!(f, "  devra run {opt} ...")?;
                }
                Ok(())
            }
        }
    }
}
