use serde_json::json;

pub fn execute() -> i32 {
    let info = json!({
        "devra": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "system_tools": detect_system_tools(),
    });

    let output = crate::output::ExecuteData::new("doctor", "builtin", info);
    crate::output::print_output(&crate::output::ExecuteOutput::Success(output));
    0
}

fn detect_system_tools() -> serde_json::Value {
    let tools = ["curl", "mysql", "psql", "redis-cli", "wget"];
    let mut map = serde_json::Map::new();
    for tool in tools {
        let available = which::which(tool).is_ok();
        map.insert(tool.to_string(), serde_json::Value::Bool(available));
    }
    serde_json::Value::Object(map)
}
