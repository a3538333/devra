use crate::output::{ExecuteData, ExecuteErrorData, ExecuteOutput};

pub fn execute(target: &str) -> i32 {
    match crate::runtime::external::install_plugin(target) {
        Ok(info) => {
            let data = serde_json::json!({
                "installed": format!("{}.{}", info.namespace, info.name),
                "source": target,
            });
            crate::output::print_output(&ExecuteOutput::Success(
                ExecuteData::new("install", "builtin", data),
            ));
            0
        }
        Err(e) => {
            crate::output::print_output(&ExecuteOutput::Error(
                ExecuteErrorData::new("install", "builtin", "INSTALL_ERROR", &e.to_string()),
            ));
            1
        }
    }
}
