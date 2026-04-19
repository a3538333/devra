use serde::Serialize;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct TimedResult {
    pub output: ExecuteOutput,
    pub duration_ms: u64,
}

impl TimedResult {
    pub fn new(output: ExecuteOutput, start: Instant) -> Self {
        Self {
            output,
            duration_ms: start.elapsed().as_millis() as u64,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub enum ExecuteOutput {
    Success(ExecuteData),
    Error(ExecuteErrorData),
}

#[derive(Debug, Clone, Serialize)]
pub struct ExecuteData {
    pub success: bool,
    pub data: serde_json::Value,
    pub error: Option<()>,
    pub meta: Meta,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExecuteErrorData {
    pub success: bool,
    pub data: Option<()>,
    pub error: ExecuteError,
    pub meta: Meta,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExecuteError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authorization: Option<AuthorizationInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthorizationInfo {
    pub capability: String,
    pub path: String,
    pub required_permission: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_permission: Option<String>,
    pub suggested_actions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Meta {
    pub provider: String,
    pub backend: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

impl ExecuteData {
    pub fn new(provider: &str, backend: &str, data: serde_json::Value) -> Self {
        Self {
            success: true,
            data,
            error: None,
            meta: Meta {
                provider: provider.to_string(),
                backend: backend.to_string(),
                duration_ms: None,
            },
        }
    }

    pub fn with_duration(mut self, ms: u64) -> Self {
        self.meta.duration_ms = Some(ms);
        self
    }
}

impl ExecuteErrorData {
    pub fn new(provider: &str, backend: &str, code: &str, message: &str) -> Self {
        Self {
            success: false,
            data: None,
            error: ExecuteError {
                code: code.to_string(),
                message: message.to_string(),
                authorization: None,
            },
            meta: Meta {
                provider: provider.to_string(),
                backend: backend.to_string(),
                duration_ms: None,
            },
        }
    }

    pub fn with_authorization(mut self, info: AuthorizationInfo) -> Self {
        self.error.authorization = Some(info);
        self
    }

    pub fn permission_denied(
        provider: &str,
        backend: &str,
        path: &str,
        required: &str,
        current: Option<&str>,
    ) -> Self {
        let capability = format!("file.{required}");
        let actions = vec![
            "grant_permission".to_string(),
            "retry_with_authorize".to_string(),
        ];
        Self::new(
            provider,
            backend,
            "PERMISSION_DENIED",
            &format!(
                "{required} access to {path} requires authorization",
                required = required.to_uppercase(),
                path = path
            ),
        )
        .with_authorization(AuthorizationInfo {
            capability,
            path: path.to_string(),
            required_permission: required.to_string(),
            current_permission: current.map(|s| s.to_string()),
            suggested_actions: actions,
        })
    }

    pub fn with_duration(mut self, ms: u64) -> Self {
        self.meta.duration_ms = Some(ms);
        self
    }
}

pub fn print_output(output: &ExecuteOutput) {
    let json = match output {
        ExecuteOutput::Success(d) => serde_json::to_string_pretty(d),
        ExecuteOutput::Error(e) => serde_json::to_string_pretty(e),
    };
    match json {
        Ok(s) => println!("{s}"),
        Err(e) => eprintln!("{{\"success\":false,\"error\":{{\"code\":\"SERIALIZE_ERROR\",\"message\":\"{e}\"}}}}"),
    }
}
