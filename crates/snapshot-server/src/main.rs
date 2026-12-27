//! JSON-RPC 2.0 over stdio, one JSON object per line. Used by the VS Code extension. Logs go to stderr.
//! The protocol is documented in docs/protocol.md.

mod handlers;

use std::io::{self, BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

pub const PROTOCOL_VERSION: u64 = 1;

/// A JSON-RPC error.
#[derive(Debug)]
pub struct Error {
    pub code: i64,
    pub message: String,
}

impl Error {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Error { code, message: message.into() }
    }
}

/// Any handler failure (bad settings, unreadable root, git error, ...).
impl From<String> for Error {
    fn from(message: String) -> Self {
        Error::new(-32000, message)
    }
}

/// Shared writer: worker threads send progress and results while the main loop keeps reading.
#[derive(Clone)]
pub struct Out(Arc<Mutex<io::Stdout>>);

impl Out {
    pub fn send(&self, msg: &Value) {
        let mut out = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(out, "{msg}");
        let _ = out.flush();
    }

    pub fn reply(&self, id: &Value, result: Result<Value, Error>) {
        self.send(&match result {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": e.code, "message": e.message}}),
        });
    }
}

fn main() {
    let out = Out(Arc::new(Mutex::new(io::stdout())));
    let mut state = handlers::State::default();
    let mut stdin = io::stdin().lock();
    let mut buf = Vec::new();
    // Ends when the parent closes stdin: no orphan servers. Bytes, not lines: invalid UTF-8 gets -32700, not an exit.
    loop {
        buf.clear();
        if !matches!(stdin.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
            break;
        }
        let line = buf.trim_ascii();
        if line.is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_slice(line) {
            Ok(v) => v,
            Err(e) => {
                out.reply(&Value::Null, Err(Error::new(-32700, format!("parse error: {e}"))));
                continue;
            }
        };
        if !msg.is_object() {
            out.reply(&Value::Null, Err(Error::new(-32600, "expected one JSON object per line (batches are not supported)")));
            continue;
        }
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
        let result = catch_unwind(AssertUnwindSafe(|| state.handle(&method, &params, id.as_ref(), &out)))
            .unwrap_or_else(|_| Some(Err(Error::new(-32603, format!("internal error in `{method}`")))));
        // `None`: a worker thread replies later. Notifications (no id) get no reply.
        if let (Some(id), Some(result)) = (id, result) {
            out.reply(&id, result);
        }
    }
    state.finish();
}
