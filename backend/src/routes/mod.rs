pub mod applications;
pub mod chat;
pub mod demo;
pub mod health;

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use axum::extract::{FromRequest, Request};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde_json::json;
use sqlx::PgPool;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::error::AppError;
use crate::llm::LlmClient;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub llm: Option<Arc<dyn LlmClient>>,
}

/// JSON body extractor that turns malformed bodies into a friendly JSON error
/// instead of Axum's plain-text rejection.
pub struct ApiJson<T>(pub T);

#[async_trait]
impl<S, T> FromRequest<S> for ApiJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(ApiJson(value)),
            Err(rejection) => {
                tracing::warn!("invalid request body: {}", rejection.body_text());
                Err(AppError::bad_request(
                    "Format permintaan tidak sesuai. Periksa kembali data yang dikirim.",
                ))
            }
        }
    }
}

async fn api_not_found(uri: Uri) -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": format!("Endpoint {} tidak ditemukan.", uri.path()) })),
    )
        .into_response()
}

fn api_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health::health))
        .route("/chat", post(chat::chat))
        .route("/applicants/:id/messages", get(chat::messages))
        .route("/applications", get(applications::list))
        .route("/applications/:id", get(applications::detail))
        .route("/applications/:id/submit", post(applications::submit))
        .route("/applications/:id/analyze", post(applications::analyze))
        .route(
            "/applications/:id/memo",
            post(applications::generate_memo).patch(applications::patch_memo),
        )
        .route("/applications/:id/decision", post(applications::decide))
        .route("/applications/:id/monitor-demo", post(applications::monitor_demo))
        .route("/demo/reset", post(demo::reset))
        .fallback(api_not_found)
}

/// Builds the full router: API, uploaded files and (when built) the SPA.
pub fn build_router(state: AppState, config: &Config) -> Router {
    let api = api_router().with_state(state);
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let mut router = Router::new()
        .nest("/api", api)
        .nest_service("/uploads", ServeDir::new(&config.upload_dir))
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let dist = Path::new(&config.frontend_dist);
    if dist.join("index.html").exists() {
        tracing::info!("Serving frontend from {}", dist.display());
        let index = dist.join("index.html");
        router = router.fallback_service(ServeDir::new(dist).fallback(ServeFile::new(index)));
    } else {
        tracing::warn!(
            "frontend build not found at {}; serving API only (run the Vite dev server for the UI)",
            dist.display()
        );
        router = router.fallback(|| async {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "Halaman tidak ditemukan." })),
            )
        });
    }
    router
}
