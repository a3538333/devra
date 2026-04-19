pub mod http;
pub mod file;

use crate::runtime::registry::PluginRegistry;

pub fn register_builtins(registry: &mut PluginRegistry) {
    registry.register(Box::new(http::HttpPlugin::new()));
    registry.register(Box::new(file::FilePlugin::new()));
}
