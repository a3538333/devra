use crate::output::{ExecuteData, ExecuteErrorData, ExecuteOutput};

pub fn execute(target: &str) -> i32 {
    match crate::runtime::external::remove_plugin(target) {
        Ok(()) => {
            let data = serde_json::json!({ "uninstalled": target });
            crate::output::print_output(&ExecuteOutput::Success(
                ExecuteData::new("uninstall", "builtin", data),
            ));
            0
        }
        Err(e) => {
            crate::output::print_output(&ExecuteOutput::Error(
                ExecuteErrorData::new("uninstall", "builtin", "UNINSTALL_ERROR", &e.to_string()),
            ));
            1
        }
    }
}
