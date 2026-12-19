use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

use super::AppState;

pub async fn health(State(state): State<AppState>) -> Json<Value> {
    let db_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await
        .is_ok();
    Json(json!({
        "status": if db_ok { "ok" } else { "degraded" },
        "service": "SiapKredit",
        "demo_mode": state.config.demo_mode.as_str(),
        "llm_configured": state.llm.is_some(),
        "database": if db_ok { "ok" } else { "unreachable" }
    }))
}
