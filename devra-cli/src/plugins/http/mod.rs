mod curl_adapter;
mod native;

use crate::error::{DevraError, Result};
use crate::output::ExecuteOutput;
use crate::runtime::adapter::Adapter;
use crate::runtime::plugin::{Plugin, PluginInfo};

pub struct HttpPlugin {
    curl: curl_adapter::CurlAdapter,
}

impl HttpPlugin {
    pub fn new() -> Self {
        Self {
            curl: curl_adapter::CurlAdapter,
        }
    }
}

impl Plugin for HttpPlugin {
    fn name(&self) -> &str { "http" }
    fn version(&self) -> &str { "0.1.0" }
    fn capabilities(&self) -> Vec<&str> { vec!["http"] }
    fn namespace(&self) -> &str { "devra" }

    fn execute(&self, args: &[String], backend_override: Option<&str>, _authorize: bool, _config: Option<&serde_json::Map<String, serde_json::Value>>) -> Result<ExecuteOutput> {
        let parsed = HttpArgs::parse(args)?;

        let use_curl = match backend_override {
            Some("curl") => true,
            Some("native") => false,
            _ => self.curl.detect(),
        };

        if use_curl {
            if !self.curl.detect() {
                return Err(DevraError::BackendNotAvailable("curl not found on system".to_string()));
            }
            self.curl.execute(&parsed)
        } else {
            native::execute(&parsed)
        }
    }

    fn available_backends(&self) -> Vec<String> {
        let mut backends = vec!["native".to_string()];
        if self.curl.detect() {
            backends.push("curl".to_string());
        }
        backends
    }

    fn info(&self) -> PluginInfo {
        PluginInfo {
            name: "http".to_string(),
            namespace: "devra".to_string(),
            version: "0.1.0".to_string(),
            capabilities: vec!["http".to_string()],
            backends: self.available_backends(),
            builtin: true,
        }
    }
}

#[derive(Debug)]
pub struct HttpArgs {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub form_fields: Vec<FormPart>,
    pub output_file: Option<String>,
    pub timeout: u64,
}

#[derive(Debug, Clone)]
pub enum FormPart {
    /// Regular form field: key=value
    Field { key: String, value: String },
    /// File upload: key=@filepath
    File { key: String, path: String },
}

impl HttpArgs {
    pub fn parse(args: &[String]) -> Result<Self> {
        if args.len() < 2 {
            return Err(DevraError::InvalidArguments(
                "Usage: devra run http <method> <url> [-H header] [-b body] [-F formfield] [-o output] [--timeout secs]".to_string(),
            ));
        }

        let method = args[0].to_uppercase();
        let url = args[1].clone();
        let mut headers = Vec::new();
        let mut body = None;
        let mut form_fields = Vec::new();
        let mut output_file = None;
        let mut timeout = 30u64;

        let mut i = 2;
        while i < args.len() {
            match args[i].as_str() {
                "-H" | "--header" => {
                    if i + 1 >= args.len() {
                        return Err(DevraError::InvalidArguments("Missing header value after -H".to_string()));
                    }
                    let header = &args[i + 1];
                    if let Some((k, v)) = header.split_once(':') {
                        headers.push((k.trim().to_string(), v.trim().to_string()));
                    } else {
                        return Err(DevraError::InvalidArguments(
                            format!("Invalid header format: {header}. Expected 'Key: Value'"),
                        ));
                    }
                    i += 2;
                }
                "-b" | "--body" => {
                    if i + 1 >= args.len() {
                        return Err(DevraError::InvalidArguments("Missing body value after -b".to_string()));
                    }
                    let body_val = &args[i + 1];
                    if body_val == "-" {
                        let stdin = std::io::read_to_string(std::io::stdin())
                            .map_err(|e| DevraError::ExecutionFailed(format!("Failed to read stdin: {e}")))?;
                        body = Some(stdin);
                    } else if let Some(path) = body_val.strip_prefix('@') {
                        let content = std::fs::read_to_string(path).map_err(|e| {
                            DevraError::InvalidArguments(format!("Failed to read body file '{path}': {e}"))
                        })?;
                        body = Some(content);
                    } else {
                        body = Some(body_val.clone());
                    }
                    i += 2;
                }
                "-F" | "--form" => {
                    if i + 1 >= args.len() {
                        return Err(DevraError::InvalidArguments("Missing form field after -F".to_string()));
                    }
                    let field = &args[i + 1];
                    if let Some((key, val)) = field.split_once('=') {
                        if let Some(filepath) = val.strip_prefix('@') {
                            form_fields.push(FormPart::File {
                                key: key.to_string(),
                                path: filepath.to_string(),
                            });
                        } else {
                            form_fields.push(FormPart::Field {
                                key: key.to_string(),
                                value: val.to_string(),
                            });
                        }
                    } else {
                        return Err(DevraError::InvalidArguments(
                            format!("Invalid form field: {field}. Expected 'key=value' or 'key=@filepath'"),
                        ));
                    }
                    i += 2;
                }
                "-o" | "--output" => {
                    if i + 1 >= args.len() {
                        return Err(DevraError::InvalidArguments("Missing output file path after -o".to_string()));
                    }
                    output_file = Some(args[i + 1].clone());
                    i += 2;
                }
                "--timeout" => {
                    if i + 1 >= args.len() {
                        return Err(DevraError::InvalidArguments("Missing timeout value".to_string()));
                    }
                    timeout = args[i + 1].parse().map_err(|_| {
                        DevraError::InvalidArguments("Timeout must be a number".to_string())
                    })?;
                    i += 2;
                }
                other => {
                    return Err(DevraError::InvalidArguments(format!("Unknown argument: {other}")));
                }
            }
        }

        Ok(Self { method, url, headers, body, form_fields, output_file, timeout })
    }
}
