use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::seed;

use super::AppState;

/// `POST /api/demo/reset` — truncates and re-seeds the demo database.
pub async fn reset(State(state): State<AppState>) -> AppResult<Json<Value>> {
    seed::reset_and_seed(&state.pool)
        .await
        .map_err(AppError::internal)?;
    tracing::info!("demo data reset via API");
    Ok(Json(json!({
        "status": "ok",
        "message": "Data demo berhasil direset ke kondisi awal."
    })))
}
