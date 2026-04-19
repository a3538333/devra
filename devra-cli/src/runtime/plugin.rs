use serde::Serialize;

use crate::error::Result;
use crate::output::ExecuteOutput;

pub trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn capabilities(&self) -> Vec<&str>;
    fn namespace(&self) -> &str;
    fn config_key(&self) -> String {
        format!("{}.{}", self.namespace(), self.name())
    }
    fn execute(
        &self,
        args: &[String],
        backend_override: Option<&str>,
        authorize: bool,
        config: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<ExecuteOutput>;
    fn available_backends(&self) -> Vec<String>;
    fn info(&self) -> PluginInfo;
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginInfo {
    pub name: String,
    pub namespace: String,
    pub version: String,
    pub capabilities: Vec<String>,
    pub backends: Vec<String>,
    pub builtin: bool,
}
