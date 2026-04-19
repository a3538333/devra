use crate::output::{ExecuteOutput, TimedResult};
use crate::runtime::Runtime;

pub fn execute(runtime: &Runtime, capability: &str, args: &[String], backend: Option<&str>, authorize: bool) -> i32 {
    let result = runtime.execute(capability, args, backend, authorize);

    match result {
        Ok(TimedResult { output, duration_ms }) => {
            let output = match output {
                ExecuteOutput::Success(d) => ExecuteOutput::Success(d.with_duration(duration_ms)),
                ExecuteOutput::Error(e) => ExecuteOutput::Error(e.with_duration(duration_ms)),
            };
            crate::output::print_output(&output);
            match &output {
                ExecuteOutput::Success(_) => 0,
                ExecuteOutput::Error(_) => 1,
            }
        }
        Err(e) => {
            let err_output = match &e {
                crate::error::DevraError::PermissionDenied { message, authorization } => {
                    crate::output::ExecuteErrorData::new(
                        capability,
                        "unknown",
                        "PERMISSION_DENIED",
                        message,
                    )
                    .with_authorization(authorization.clone())
                }
                _ => crate::output::ExecuteErrorData::new(
                    capability,
                    "unknown",
                    "RUNTIME_ERROR",
                    &e.to_string(),
                ),
            };
            crate::output::print_output(&crate::output::ExecuteOutput::Error(err_output));
            1
        }
    }
}
