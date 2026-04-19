use crate::error::{DevraError, Result};
use crate::output::{ExecuteData, ExecuteErrorData, ExecuteOutput};
use super::{HttpArgs, FormPart};

pub fn execute(args: &HttpArgs) -> Result<ExecuteOutput> {
    let rt = tokio::runtime::Runtime::new().map_err(|e| {
        DevraError::ExecutionFailed(format!("Failed to create tokio runtime: {e}"))
    })?;

    rt.block_on(async { execute_async(args).await })
}

async fn execute_async(args: &HttpArgs) -> Result<ExecuteOutput> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(args.timeout))
        .build()
        .map_err(|e| DevraError::ExecutionFailed(format!("Failed to build HTTP client: {e}")))?;

    let mut req = match args.method.as_str() {
        "GET" => client.get(&args.url),
        "POST" => client.post(&args.url),
        "PUT" => client.put(&args.url),
        "DELETE" => client.delete(&args.url),
        "PATCH" => client.patch(&args.url),
        "HEAD" => client.head(&args.url),
        "OPTIONS" => client.request(reqwest::Method::OPTIONS, &args.url),
        other => return Err(DevraError::InvalidArguments(format!("Unsupported HTTP method: {other}"))),
    };

    for (key, value) in &args.headers {
        req = req.header(key.as_str(), value.as_str());
    }

    // Multipart form or plain body
    if !args.form_fields.is_empty() {
        let mut form = reqwest::multipart::Form::new();
        for part in &args.form_fields {
            match part {
                FormPart::Field { key, value } => {
                    form = form.text(key.clone(), value.clone());
                }
                FormPart::File { key, path } => {
                    let data = std::fs::read(path).map_err(|e| {
                        DevraError::ExecutionFailed(format!("Failed to read file '{path}': {e}"))
                    })?;
                    let filename = std::path::Path::new(path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let part = reqwest::multipart::Part::bytes(data)
                        .file_name(filename);
                    form = form.part(key.clone(), part);
                }
            }
        }
        req = req.multipart(form);
    } else if let Some(body) = &args.body {
        req = req.body(body.clone());
    }

    let resp = req.send().await.map_err(|e| {
        DevraError::ExecutionFailed(format!("Request failed: {e}"))
    })?;

    let status = resp.status().as_u16();
    let resp_headers = resp.headers().clone();
    let resp_bytes = resp.bytes().await.map_err(|e| {
        DevraError::ExecutionFailed(format!("Failed to read response body: {e}"))
    })?;

    // Save to file if -o specified
    if let Some(ref path) = args.output_file {
        std::fs::write(path, &resp_bytes).map_err(|e| {
            DevraError::ExecutionFailed(format!("Failed to write output file '{path}': {e}"))
        })?;
    }

    let mut header_map = serde_json::Map::new();
    for (k, v) in resp_headers.iter() {
        if let Ok(val) = v.to_str() {
            header_map.insert(k.to_string(), serde_json::Value::String(val.to_string()));
        }
    }

    let body_text = String::from_utf8_lossy(&resp_bytes);
    let parsed_body = serde_json::from_str(&body_text).unwrap_or_else(|_| {
        serde_json::Value::String(body_text.to_string())
    });

    let mut data = serde_json::json!({
        "status": status,
        "headers": header_map,
        "body": parsed_body,
    });

    if let Some(ref path) = args.output_file {
        if let serde_json::Value::Object(ref mut map) = data {
            map.insert("saved_to".to_string(), serde_json::Value::String(path.clone()));
        }
    }

    if status >= 400 {
        Ok(ExecuteOutput::Error(
            ExecuteErrorData::new("http", "native", "HTTP_ERROR", &format!("HTTP {status}")),
        ))
    } else {
        Ok(ExecuteOutput::Success(
            ExecuteData::new("http", "native", data),
        ))
    }
}
