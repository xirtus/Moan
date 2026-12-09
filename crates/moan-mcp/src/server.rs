// SPDX-License-Identifier: GPL-3.0-only
//! Native stdio JSON-RPC 2.0 MCP server and extensible `ToolProvider` / `ResourceProvider` traits.

use crate::dsl_tools::DawToolProvider;
use crate::transaction::{McpDawSession, TransactionError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::sync::{Arc, Mutex};

pub const PROTOCOL_VERSION: &str = "2024-11-05";

/// JSON-RPC 2.0 / MCP tool schema definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// JSON-RPC 2.0 / MCP resource descriptor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceDefinition {
    pub uri: String,
    pub name: String,
    pub description: String,
    pub mime_type: String,
}

/// Structured MCP / JSON-RPC 2.0 error.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct McpError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl McpError {
    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            message: message.into(),
            data: None,
        }
    }

    pub fn method_not_found(message: impl Into<String>) -> Self {
        Self {
            code: -32601,
            message: message.into(),
            data: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: -32603,
            message: message.into(),
            data: None,
        }
    }

    pub fn transaction(err: TransactionError) -> Self {
        Self {
            code: err.code,
            message: err.message.clone(),
            data: Some(json!({ "stage": err.stage })),
        }
    }
}

impl From<TransactionError> for McpError {
    fn from(err: TransactionError) -> Self {
        Self::transaction(err)
    }
}

impl std::fmt::Display for McpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MCP error {}: {}", self.code, self.message)
    }
}

impl std::error::Error for McpError {}

/// Extensible tool provider registered into [`McpServer`].
pub trait ToolProvider: Send {
    fn tools(&self) -> Vec<ToolDefinition>;
    fn call(&mut self, name: &str, args: Value) -> Result<Value, McpError>;
}

/// Extensible resource provider registered into [`McpServer`].
pub trait ResourceProvider: Send {
    fn resources(&self) -> Vec<ResourceDefinition>;
    fn read(&self, uri: &str) -> Result<Option<String>, McpError>;
}

struct BuiltinResourceProvider {
    session: Arc<Mutex<McpDawSession>>,
}

impl ResourceProvider for BuiltinResourceProvider {
    fn resources(&self) -> Vec<ResourceDefinition> {
        vec![
            ResourceDefinition {
                uri: "moan://session/current".into(),
                name: "Current DAW Session".into(),
                description: "Active ProjectDoc, song revision, and SYMP track/insert bindings"
                    .into(),
                mime_type: "application/json".into(),
            },
            ResourceDefinition {
                uri: "moan://symp/catalog".into(),
                name: "Project SYMP Catalog".into(),
                description: "Complete list of built-in SYMP instruments and studio effects".into(),
                mime_type: "application/json".into(),
            },
        ]
    }

    fn read(&self, uri: &str) -> Result<Option<String>, McpError> {
        match uri {
            "moan://session/current" => {
                let guard = self
                    .session
                    .lock()
                    .map_err(|_| McpError::internal("session lock poisoned"))?;
                let payload = json!({
                    "song_rev": guard.song_rev,
                    "sample_rate": guard.sample_rate,
                    "project_path": guard.project_path,
                    "project": guard.project,
                    "symp_instruments": guard.symp_instruments,
                    "symp_effects": guard.symp_effects.iter().map(|((t, s), fx)| json!({
                        "track_index": t,
                        "slot_index": s,
                        "effect": fx,
                    })).collect::<Vec<_>>(),
                });
                serde_json::to_string_pretty(&payload)
                    .map(Some)
                    .map_err(|e| McpError::internal(format!("failed to serialize session: {e}")))
            }
            "moan://symp/catalog" => {
                let entries: Vec<Value> = moan_symp::CATALOG
                    .iter()
                    .map(|e| {
                        json!({
                            "id": e.id,
                            "name": e.name,
                            "category": e.category,
                            "tagline": e.tagline,
                            "kind": match e.kind {
                                moan_symp::SympKind::Instrument => "instrument",
                                moan_symp::SympKind::Effect => "effect",
                            }
                        })
                    })
                    .collect();
                serde_json::to_string_pretty(&entries)
                    .map(Some)
                    .map_err(|e| McpError::internal(format!("failed to serialize catalog: {e}")))
            }
            _ => Ok(None),
        }
    }
}

/// Native stdio JSON-RPC 2.0 MCP server.
pub struct McpServer {
    session: Arc<Mutex<McpDawSession>>,
    providers: Vec<Box<dyn ToolProvider>>,
    resource_providers: Vec<Box<dyn ResourceProvider>>,
    initialized: bool,
}

impl McpServer {
    /// Creates an MCP server with the given `session` and registers all core DAW, DSL, SYMP,
    /// and Mix Doctor tools and resources.
    pub fn new(session: McpDawSession) -> Self {
        Self::with_shared_session(Arc::new(Mutex::new(session)))
    }

    /// Creates an MCP server sharing `session` across providers or callers.
    pub fn with_shared_session(session: Arc<Mutex<McpDawSession>>) -> Self {
        let daw_provider = Box::new(DawToolProvider::new(Arc::clone(&session)));
        let res_provider = Box::new(BuiltinResourceProvider {
            session: Arc::clone(&session),
        });
        Self {
            session,
            providers: vec![daw_provider],
            resource_providers: vec![res_provider],
            initialized: false,
        }
    }

    pub fn session(&self) -> &Arc<Mutex<McpDawSession>> {
        &self.session
    }

    /// Registers an external [`ToolProvider`] (e.g. modular bridge or Vibe Forge tools).
    pub fn register_provider(&mut self, provider: Box<dyn ToolProvider>) {
        self.providers.push(provider);
    }

    /// Registers an external [`ResourceProvider`].
    pub fn register_resource_provider(&mut self, provider: Box<dyn ResourceProvider>) {
        self.resource_providers.push(provider);
    }

    pub fn list_tools(&self) -> Vec<ToolDefinition> {
        let mut all = Vec::new();
        for p in &self.providers {
            all.extend(p.tools());
        }
        all
    }

    pub fn list_resources(&self) -> Vec<ResourceDefinition> {
        let mut all = Vec::new();
        for rp in &self.resource_providers {
            all.extend(rp.resources());
        }
        all
    }

    pub fn call_tool(&mut self, name: &str, args: Value) -> Result<Value, McpError> {
        for p in &mut self.providers {
            if p.tools().iter().any(|t| t.name == name) {
                return p.call(name, args);
            }
        }
        Err(McpError::method_not_found(format!("unknown tool '{name}'")))
    }

    pub fn read_resource(&self, uri: &str) -> Result<String, McpError> {
        for rp in &self.resource_providers {
            if let Some(content) = rp.read(uri)? {
                return Ok(content);
            }
        }
        Err(McpError::invalid_params(format!(
            "unknown resource URI '{uri}'"
        )))
    }

    /// Processes a single newline-delimited JSON-RPC 2.0 request or notification.
    /// Returns `None` for blank lines and notifications (which must not emit responses).
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }

        let msg: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                return Some(encode_error(
                    Value::Null,
                    -32700,
                    format!("Parse error: {e}"),
                    None,
                ));
            }
        };

        let Some(obj) = msg.as_object() else {
            return Some(encode_error(
                Value::Null,
                -32600,
                "Invalid Request: expected JSON object".into(),
                None,
            ));
        };

        let id = obj.get("id").cloned();
        if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return id.map(|req_id| {
                encode_error(
                    req_id,
                    -32600,
                    "Invalid Request: jsonrpc must be '2.0'".into(),
                    None,
                )
            });
        }

        let Some(method) = obj.get("method").and_then(Value::as_str) else {
            return id.map(|req_id| {
                encode_error(
                    req_id,
                    -32600,
                    "Invalid Request: missing string method".into(),
                    None,
                )
            });
        };

        let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));

        // Notifications have no `id` field and never return a JSON-RPC response.
        let Some(req_id) = id else {
            if method == "notifications/initialized" {
                self.initialized = true;
            }
            return None;
        };

        let result = match method {
            "initialize" => self.handle_initialize(&params),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": self.list_tools() })),
            "tools/call" => self.handle_tools_call(&params),
            "resources/list" => Ok(json!({ "resources": self.list_resources() })),
            "resources/read" => self.handle_resources_read(&params),
            other => Err(McpError::method_not_found(format!(
                "method '{other}' not supported"
            ))),
        };

        Some(match result {
            Ok(payload) => encode_result(req_id, payload),
            Err(err) => encode_error(req_id, err.code, err.message, err.data),
        })
    }

    fn handle_initialize(&mut self, params: &Value) -> Result<Value, McpError> {
        let client_proto = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
            .unwrap_or(PROTOCOL_VERSION);
        let negotiated = match client_proto {
            "2024-11-05" | "2025-03-26" => client_proto,
            _ => PROTOCOL_VERSION,
        };
        self.initialized = true;
        Ok(json!({
            "protocolVersion": negotiated,
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false }
            },
            "serverInfo": {
                "name": "moan-mcp",
                "version": env!("CARGO_PKG_VERSION")
            }
        }))
    }

    fn handle_tools_call(&mut self, params: &Value) -> Result<Value, McpError> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| McpError::invalid_params("tools/call requires params.name"))?;
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let value = self.call_tool(name, args)?;
        let text = serde_json::to_string_pretty(&value)
            .map_err(|e| McpError::internal(format!("failed to serialize tool result: {e}")))?;
        Ok(json!({
            "content": [{ "type": "text", "text": text }],
            "structuredContent": value,
            "isError": false
        }))
    }

    fn handle_resources_read(&self, params: &Value) -> Result<Value, McpError> {
        let uri = params
            .get("uri")
            .and_then(Value::as_str)
            .ok_or_else(|| McpError::invalid_params("resources/read requires params.uri"))?;
        let text = self.read_resource(uri)?;
        Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": text
            }]
        }))
    }

    /// Runs the synchronous newline-delimited JSON-RPC 2.0 loop over `reader` and `writer`.
    pub fn serve<R: BufRead, W: Write>(&mut self, mut reader: R, mut writer: W) -> std::io::Result<()> {
        let mut line = String::new();
        loop {
            line.clear();
            let read = reader.read_line(&mut line)?;
            if read == 0 {
                break;
            }
            if let Some(response) = self.handle_line(&line) {
                writer.write_all(response.as_bytes())?;
                writer.write_all(b"\n")?;
                writer.flush()?;
            }
        }
        Ok(())
    }

    /// Runs the MCP server over process stdin/stdout; diagnostics are strictly kept off stdout.
    pub fn serve_stdio(&mut self) -> std::io::Result<()> {
        let stdin = std::io::stdin();
        let stdout = std::io::stdout();
        let reader = BufReader::new(stdin.lock());
        let writer = BufWriter::new(stdout.lock());
        self.serve(reader, writer)
    }
}

fn encode_result(id: Value, result: Value) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    }))
    .unwrap_or_else(|_| {
        "{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{\"code\":-32603,\"message\":\"Serialization failure\"}}".into()
    })
}

fn encode_error(id: Value, code: i32, message: String, data: Option<Value>) -> String {
    let mut err = json!({
        "code": code,
        "message": message,
    });
    if let Some(d) = data {
        if let Some(obj) = err.as_object_mut() {
            obj.insert("data".into(), d);
        }
    }
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": err
    }))
    .unwrap_or_else(|_| {
        "{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{\"code\":-32603,\"message\":\"Serialization failure\"}}".into()
    })
}
