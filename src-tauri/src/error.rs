use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiagnosticError {
    pub code: String,
    pub message: String,
    pub file: String,
    pub line: u32,
    pub context: String,
}

#[macro_export]
macro_rules! diagnose_err {
    ($code:expr, $msg:expr, $ctx:expr) => {
        $crate::error::DiagnosticError {
            code: ($code).to_string(),
            message: ($msg).to_string(),
            file: file!().to_string(),
            line: line!(),
            context: ($ctx).to_string(),
        }
    };
}
