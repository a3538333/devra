pub mod plugin;
pub mod adapter;
pub mod registry;
pub mod external;
pub mod config;

use crate::error::{DevraError, Result};
use crate::output::TimedResult;
use registry::PluginRegistry;
use std::time::Instant;

pub struct Runtime {
    registry: PluginRegistry,
}

impl Runtime {
    pub fn new() -> Self {
        let mut registry = PluginRegistry::new();
        crate::plugins::register_builtins(&mut registry);
        external::discover_and_register(&mut registry);
        Self { registry }
    }

    pub fn execute(&self, target: &str, args: &[String], backend_override: Option<&str>, authorize: bool) -> Result<TimedResult> {
        let plugin = self.registry.resolve(target).map_err(|e| {
            match e {
                registry::ResolveError::Ambiguous { capability, options } => {
                    DevraError::ExecutionFailed(format!(
                        "Multiple plugins provide '{capability}'. Specify one:\n{}",
                        options.iter().map(|o| format!("  devra run {o} ...")).collect::<Vec<_>>().join("\n")
                    ))
                }
                registry::ResolveError::NoMatch { capability } => {
                    DevraError::PluginNotFound(capability)
                }
                registry::ResolveError::NotFound { namespace, capability } => {
                    DevraError::PluginNotFound(format!("{namespace}.{capability}"))
                }
            }
        })?;

        let config_key = plugin.config_key();
        let plugin_config = config::load_plugin_config(&config_key);

        let start = Instant::now();
        let output = plugin.execute(args, backend_override, authorize, plugin_config.as_ref())?;
        Ok(TimedResult::new(output, start))
    }

    pub fn list_plugins(&self) -> Vec<plugin::PluginInfo> {
        self.registry.list_all()
    }
}
