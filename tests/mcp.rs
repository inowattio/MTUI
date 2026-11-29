use crate::common::mock_state;
use axum::body::{self, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use mtui::api::ApiState;
use mtui::custom::{CustomRepr, CustomRule};
use mtui::mcp::handler;
use mtui::register::RegisterType;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

async fn mcp_state() -> ApiState {
    let state = mock_state().await;
    state.allow_mcp.store(true, Ordering::Relaxed);
    state
}

async fn send(state: ApiState, message: Value) -> (StatusCode, Value) {
    let response = handler(
        State(state),
        HeaderMap::new(),
        Bytes::from(message.to_string()),
    )
    .await;
    let status = response.status();
    let bytes = body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, body)
}

async fn call_tool(state: ApiState, name: &str, arguments: Value) -> Value {
    let message = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    });
    send(state, message).await.1["result"].clone()
}

#[tokio::test]
async fn initialize_echoes_a_supported_version_and_falls_back_otherwise() {
    let state = mcp_state().await;
    let init = |version: &str| {
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "initialize",
            "params": { "protocolVersion": version, "capabilities": {}, "clientInfo": { "name": "t", "version": "0" } }
        })
    };

    let (_, body) = send(state.clone(), init("2025-06-18")).await;
    assert_eq!(body["id"], 7);
    assert_eq!(body["result"]["protocolVersion"], "2025-06-18");
    assert!(body["result"]["capabilities"]["tools"].is_object());

    for unsupported in ["1999-01-01", "2025-03-26"] {
        let (_, body) = send(state.clone(), init(unsupported)).await;
        assert_eq!(body["result"]["protocolVersion"], "2025-11-25");
    }
}

#[tokio::test]
async fn an_unsupported_protocol_version_header_is_a_bad_request() {
    let state = mcp_state().await;
    let ping = Bytes::from(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string());
    let with = |version: &str| {
        let mut headers = HeaderMap::new();
        headers.insert(
            "mcp-protocol-version",
            HeaderValue::from_str(version).unwrap(),
        );
        headers
    };

    let response = handler(State(state.clone()), with("2025-03-26"), ping.clone()).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let response = handler(State(state), with("2025-06-18"), ping).await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn malformed_ids_and_versions_are_invalid_requests() {
    let state = mcp_state().await;
    let invalid = [
        (
            json!({ "jsonrpc": "2.0", "id": null, "method": "ping" }),
            Value::Null,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": [1], "method": "ping" }),
            Value::Null,
        ),
        (json!({ "id": 3, "method": "ping" }), json!(3)),
        (
            json!({ "jsonrpc": "1.0", "id": "a", "method": "ping" }),
            json!("a"),
        ),
    ];
    for (message, id) in invalid {
        let (status, body) = send(state.clone(), message.clone()).await;
        assert_eq!(status, StatusCode::OK, "{message}");
        assert_eq!(body["error"]["code"], -32600, "{message}");
        assert_eq!(body["id"], id, "{message}");
        assert!(body.get("result").is_none(), "{message}");
    }

    let (_, body) = send(
        state,
        json!({ "jsonrpc": "2.0", "id": "a", "method": "ping" }),
    )
    .await;
    assert_eq!(body["id"], "a");
    assert!(body["result"].is_object());
}

#[tokio::test]
async fn the_endpoint_is_missing_while_the_setting_is_off() {
    let state = mcp_state().await;
    state.allow_mcp.store(false, Ordering::Relaxed);
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" });
    let (status, _) = send(state, message).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn notifications_are_accepted_without_a_body() {
    let state = mcp_state().await;
    let message = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let (status, _) = send(state, message).await;
    assert_eq!(status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn unknown_methods_and_malformed_bodies_are_json_rpc_errors() {
    let state = mcp_state().await;
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/list" });
    let (_, body) = send(state.clone(), message).await;
    assert_eq!(body["error"]["code"], -32601);

    let response = handler(State(state), HeaderMap::new(), Bytes::from("{")).await;
    let bytes = body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"]["code"], -32700);
}

#[tokio::test]
async fn every_listed_tool_has_a_schema() {
    let state = mcp_state().await;
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let (_, body) = send(state, message).await;
    let tools = body["result"]["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "device_status",
            "list_registers",
            "read_registers",
            "write_registers",
            "raw_function"
        ]
    );
    assert!(tools.iter().all(|t| t["inputSchema"]["type"] == "object"));
}

#[tokio::test]
async fn reads_return_values_and_device_errors_are_tool_errors() {
    let state = mcp_state().await;
    let ok = call_tool(
        state.clone(),
        "read_registers",
        json!({ "type": "holding", "address": 0, "count": 1 }),
    )
    .await;
    assert_eq!(ok["isError"], false);
    assert_eq!(
        ok["structuredContent"]["values"].as_array().unwrap().len(),
        1
    );

    let failed = call_tool(
        state.clone(),
        "read_registers",
        json!({ "type": "holding", "address": 1108, "count": 2 }),
    )
    .await;
    assert_eq!(failed["isError"], true);
    assert!(
        failed["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("0x20"),
        "{failed}"
    );

    let invalid = call_tool(state, "read_registers", json!({ "type": "holding" })).await;
    assert_eq!(invalid["isError"], true);
    assert!(
        invalid["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("invalid arguments")
    );
}

#[tokio::test]
async fn the_api_settings_gate_the_tools() {
    let state = mcp_state().await;
    state.read_only.store(true, Ordering::Relaxed);
    let write = call_tool(
        state.clone(),
        "write_registers",
        json!({ "type": "holding", "address": 0, "values": [1] }),
    )
    .await;
    assert_eq!(write["isError"], true);
    assert!(
        write["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("read-only")
    );

    let raw = call_tool(state.clone(), "raw_function", json!({ "code": 65 })).await;
    assert_eq!(raw["isError"], true);
    assert!(
        raw["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("disabled")
    );

    let unit = call_tool(
        state,
        "read_registers",
        json!({ "type": "holding", "address": 0, "count": 1, "unit_id": 5 }),
    )
    .await;
    assert!(
        unit["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("unit id override")
    );
}

#[tokio::test]
async fn writes_go_through_when_allowed() {
    let state = mcp_state().await;
    let write = call_tool(
        state,
        "write_registers",
        json!({ "type": "holding", "address": 50, "values": [42] }),
    )
    .await;
    assert_eq!(write["isError"], false);
    assert_eq!(write["structuredContent"]["written"], 1);
}

fn rule(address: u16, repr: CustomRepr) -> CustomRule {
    CustomRule {
        address,
        repr,
        ..Default::default()
    }
}

#[tokio::test]
async fn reads_decode_only_when_asked() {
    let state = mcp_state().await;
    state
        .registers
        .lock()
        .unwrap()
        .rules
        .insert((RegisterType::Holding, 0), rule(0, CustomRepr::U16));
    let read =
        |decode: bool| json!({ "type": "holding", "address": 0, "count": 1, "decode": decode });

    let plain = call_tool(state.clone(), "read_registers", read(false)).await;
    assert!(
        plain["structuredContent"].get("decoded").is_none(),
        "{plain}"
    );

    let decoded = call_tool(state, "read_registers", read(true)).await;
    let content = &decoded["structuredContent"];
    assert_eq!(content["decoded"][0]["address"], 0, "{decoded}");
    assert_eq!(
        content["decoded"][0]["value"].as_f64(),
        content["values"][0].as_f64()
    );
}
