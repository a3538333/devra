use std::process::Command;

use crate::error::{DevraError, Result};
use crate::output::{ExecuteData, ExecuteErrorData, ExecuteOutput};
use crate::runtime::adapter::Adapter;
use super::{HttpArgs, FormPart};

pub struct CurlAdapter;

impl Adapter for CurlAdapter {
    fn command_name(&self) -> &str { "curl" }

    fn build_command(&self, args: &[String]) -> Command {
        let mut cmd = Command::new("curl");
        cmd.args(args);
        cmd
    }
}

impl CurlAdapter {
    pub fn execute(&self, args: &HttpArgs) -> Result<ExecuteOutput> {
        let mut cmd = Command::new("curl");
        cmd.arg("-s")
            .arg("-D")
            .arg("-")
            .arg("-w")
            .arg("\n__DEVRA_META__\n%{http_code}\n%{time_total}")
            .arg("-X")
            .arg(&args.method)
            .arg("--max-time")
            .arg(args.timeout.to_string());

        for (key, value) in &args.headers {
            cmd.arg("-H").arg(format!("{key}: {value}"));
        }

        if !args.form_fields.is_empty() {
            for part in &args.form_fields {
                match part {
                    FormPart::Field { key, value } => {
                        cmd.arg("-F").arg(format!("{key}={value}"));
                    }
                    FormPart::File { key, path } => {
                        cmd.arg("-F").arg(format!("{key}=@{path}"));
                    }
                }
            }
        } else if let Some(body) = &args.body {
            cmd.arg("-d").arg(body);
        }

        cmd.arg(&args.url);

        let output = cmd.output().map_err(|e| {
            DevraError::ExecutionFailed(format!("Failed to run curl: {e}"))
        })?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();

        if !output.status.success() && stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            return Ok(ExecuteOutput::Error(
                ExecuteErrorData::new("http", "curl", "CURL_ERROR", &stderr)
            ));
        }

        let (data, status_code) = parse_curl_output(&stdout);

        // Save to file if -o specified
        if let Some(ref path) = args.output_file {
            let body = extract_body(&stdout);
            std::fs::write(path, &body).map_err(|e| {
                DevraError::ExecutionFailed(format!("Failed to write output file '{path}': {e}"))
            })?;
        }

        if status_code.map_or(false, |c| c >= 400) {
            Ok(ExecuteOutput::Error(
                ExecuteErrorData::new("http", "curl", "HTTP_ERROR", &format!("HTTP {}", status_code.unwrap()))
            ))
        } else {
            let mut result_data = data;
            if let Some(ref path) = args.output_file {
                if let serde_json::Value::Object(ref mut map) = result_data {
                    map.insert("saved_to".to_string(), serde_json::Value::String(path.clone()));
                }
            }
            Ok(ExecuteOutput::Success(
                ExecuteData::new("http", "curl", result_data),
            ))
        }
    }
}

fn extract_body(raw: &str) -> String {
    let parts: Vec<&str> = raw.splitn(2, "__DEVRA_META__\n").collect();
    let section = match parts.len() {
        2 => parts[0],
        _ => return raw.to_string(),
    };
    if let Some(pos) = section.find("\r\n\r\n") {
        section[pos + 4..].to_string()
    } else if let Some(pos) = section.find("\n\n") {
        section[pos + 2..].to_string()
    } else {
        section.to_string()
    }
}

fn parse_curl_output(raw: &str) -> (serde_json::Value, Option<u32>) {
    let parts: Vec<&str> = raw.splitn(2, "__DEVRA_META__\n").collect();
    let (body_section, meta_section) = match parts.len() {
        2 => (parts[0], parts[1]),
        _ => return (serde_json::Value::String(raw.to_string()), None),
    };

    let meta_lines: Vec<&str> = meta_section.trim().lines().collect();
    let status_code: Option<u32> = meta_lines.first().and_then(|s| s.parse().ok());
    let time_total: Option<f64> = meta_lines.get(1).and_then(|s| s.parse().ok());

    let (headers, body) = split_headers_body(body_section);
    let parsed_body = try_parse_json(&body);

    let mut result = serde_json::Map::new();
    if let Some(code) = status_code {
        result.insert("status".to_string(), serde_json::Value::Number(code.into()));
    }
    result.insert("headers".to_string(), headers_to_json(&headers));
    result.insert("body".to_string(), parsed_body);
    if let Some(t) = time_total {
        result.insert("time_total_s".to_string(), serde_json::Value::from(t));
    }

    (serde_json::Value::Object(result), status_code)
}

fn split_headers_body(section: &str) -> (Vec<&str>, String) {
    if let Some(pos) = section.find("\r\n\r\n") {
        let headers = section[..pos].lines().collect();
        let body = section[pos + 4..].to_string();
        (headers, body)
    } else if let Some(pos) = section.find("\n\n") {
        let headers = section[..pos].lines().collect();
        let body = section[pos + 2..].to_string();
        (headers, body)
    } else {
        (vec![], section.to_string())
    }
}

fn headers_to_json(headers: &[&str]) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for line in headers {
        if let Some((k, v)) = line.split_once(':') {
            map.insert(k.trim().to_string(), serde_json::Value::String(v.trim().to_string()));
        }
    }
    serde_json::Value::Object(map)
}

fn try_parse_json(body: &str) -> serde_json::Value {
    match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => serde_json::Value::String(body.trim_end().to_string()),
    }
}
