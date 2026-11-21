//! Small MCP result helpers used by the Runner tool layer.
//!
//! Protocol parsing, negotiation, transport, sessions, cancellation, and Streamable HTTP are
//! owned by rmcp. This module carries no protocol implementation.

use serde_json::{Value, json};

use crate::contract::{JsonObject, RESULT_TYPE_COMPLETE, ToolErrorContent, ToolErrorContentCode};

pub struct ToolCall {
    pub name: String,
    pub arguments: JsonObject,
}

pub fn structured_result(structured: Value) -> JsonObject {
    let mut result = JsonObject::new();
    result.insert(
        "resultType".to_string(),
        Value::String(RESULT_TYPE_COMPLETE.to_string()),
    );
    result.insert("isError".to_string(), Value::Bool(false));
    result.insert("structuredContent".to_string(), structured);
    result.insert("content".to_string(), json!([]));
    result
}

pub fn tool_error_result(
    code: ToolErrorContentCode,
    message: &str,
    details: Option<JsonObject>,
) -> JsonObject {
    let structured = ToolErrorContent {
        code,
        message: message.to_string(),
        details,
    };
    let mut result = JsonObject::new();
    result.insert(
        "resultType".to_string(),
        Value::String(RESULT_TYPE_COMPLETE.to_string()),
    );
    result.insert("isError".to_string(), Value::Bool(true));
    result.insert(
        "structuredContent".to_string(),
        serde_json::to_value(&structured).unwrap_or_else(|_| json!({})),
    );
    result.insert(
        "content".to_string(),
        json!([{ "type": "text", "text": message }]),
    );
    result
}

pub fn internal_tool_error(error: &anyhow::Error) -> JsonObject {
    if let Some(failure) = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<crate::network::TransportFailure>())
    {
        let details = json!({"source":"runner.tools_call", "diagnostic":failure})
            .as_object()
            .cloned();
        return tool_error_result(
            ToolErrorContentCode::InternalError,
            failure.message,
            details,
        );
    }
    let mut details = JsonObject::new();
    details.insert(
        "source".to_string(),
        Value::String("runner.tools_call".to_string()),
    );
    details.insert(
        "causes".to_string(),
        json!(error.chain().map(ToString::to_string).collect::<Vec<_>>()),
    );
    tool_error_result(
        ToolErrorContentCode::InternalError,
        "runner tool execution failed",
        Some(details),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_result_does_not_duplicate_structured_payload_into_content() {
        let structured = json!({"nested":{"value":"sentinel"}});
        let result = structured_result(structured.clone());
        assert_eq!(result.get("structuredContent"), Some(&structured));
        assert_eq!(result.get("content"), Some(&json!([])));
    }
}
