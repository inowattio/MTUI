use crate::common::mock_state;
use axum::extract::State;
use axum::http::StatusCode;
use axum::{Json, body};
use mtui::api::{ApiState, RawRequest, ReadRequest, health_handler, raw_handler, read_handler};
use mtui::app::StatTarget;
use mtui::register::RegisterType;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

fn raw(code: u8, data: &[u8], unit_id: Option<u8>) -> Json<RawRequest> {
    Json(serde_json::from_value(json!({ "code": code, "data": data, "unit_id": unit_id })).unwrap())
}

#[tokio::test]
async fn raw_is_not_implemented_until_the_setting_is_on() {
    let state = mock_state().await;
    let response = raw_handler(State(state.clone()), raw(0x41, &[0, 0], None)).await;
    assert_eq!(response.status(), StatusCode::NOT_IMPLEMENTED);

    state.allow_raw.store(true, Ordering::Relaxed);
    let response = raw_handler(State(state), raw(0x41, &[0, 0], None)).await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn raw_echoes_the_mock_payload() {
    let state = mock_state().await;
    state.allow_raw.store(true, Ordering::Relaxed);
    let response = raw_handler(State(state), raw(0x41, &[0x12, 0x34], None)).await;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parsed["data"], json!([0x12, 0x34]));
}

#[tokio::test]
async fn raw_needs_the_unit_override_for_a_unit_id_but_ignores_read_only() {
    let state = mock_state().await;
    state.allow_raw.store(true, Ordering::Relaxed);

    let response = raw_handler(State(state.clone()), raw(0x41, &[], Some(5))).await;
    assert_eq!(
        response.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "unit override off"
    );

    state.allow_unit_id.store(true, Ordering::Relaxed);
    let response = raw_handler(State(state.clone()), raw(0x41, &[], Some(5))).await;
    assert_eq!(response.status(), StatusCode::OK, "unit override on");

    state.read_only.store(true, Ordering::Relaxed);
    let response = raw_handler(State(state), raw(0x41, &[], None)).await;
    assert_eq!(response.status(), StatusCode::OK, "read-only is ignored");
}

#[tokio::test]
async fn api_reads_count_towards_the_shared_stats() {
    let state = mock_state().await;
    let read = |address: u16, count: u16| {
        Json::<ReadRequest>(
            serde_json::from_value(
                json!({ "type": "holding", "address": address, "count": count }),
            )
            .unwrap(),
        )
    };

    read_handler(State(state.clone()), read(0, 1)).await;
    read_handler(State(state.clone()), read(1108, 2)).await;

    let reads = state.stats.lock().unwrap().reads.clone();
    assert_eq!((reads.ok, reads.errors), (1, 1));
    assert_eq!(
        reads.last_error().and_then(|e| e.target),
        Some(StatTarget::Read(RegisterType::Holding, 1108, 2))
    );
}

async fn health(state: ApiState) -> Value {
    let response = health_handler(State(state)).await;
    let bytes = body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn health_reports_the_unit_and_api_settings() {
    let state = mock_state().await;
    let body = health(state.clone()).await;
    assert_eq!(body["unit_id"], 1);
    assert_eq!(body["unit_id_override"], false);
    assert_eq!(body["raw_function"], false);

    state.allow_unit_id.store(true, Ordering::Relaxed);
    state.allow_raw.store(true, Ordering::Relaxed);
    let body = health(state.clone()).await;
    assert_eq!(body["unit_id_override"], true);
    assert_eq!(body["raw_function"], true);

    *state.device.lock().unwrap() = None;
    let body = health(state).await;
    assert!(body["unit_id"].is_null());
}
