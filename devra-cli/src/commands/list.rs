use crate::runtime::Runtime;

pub fn execute(runtime: &Runtime) -> i32 {
    let plugins = runtime.list_plugins();
    let data = serde_json::to_value(&plugins).unwrap_or_else(|_| serde_json::Value::Null);
    let output = crate::output::ExecuteData::new("list", "builtin", data);
    crate::output::print_output(&crate::output::ExecuteOutput::Success(output));
    0
}
