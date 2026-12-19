use std::env;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoMode {
    Live,
    Scripted,
}

impl DemoMode {
    pub fn is_scripted(self) -> bool {
        self == DemoMode::Scripted
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DemoMode::Live => "live",
            DemoMode::Scripted => "scripted",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub demo_mode: DemoMode,
    pub llm_provider: String,
    pub llm_model: String,
    pub llm_api_key: String,
    pub llm_base_url: String,
    pub upload_dir: String,
    pub frontend_dist: String,
}

impl Config {
    /// Reads configuration from the environment. Loads `backend/.env` if present.
    pub fn from_env() -> Self {
        // Running from the repository root (e.g. `cargo run --manifest-path backend/Cargo.toml`)
        // should behave exactly like running from `backend/`, so relative paths line up.
        if !std::path::Path::new("Cargo.toml").exists() && std::path::Path::new("backend/Cargo.toml").exists() {
            let _ = std::env::set_current_dir("backend");
        }
        dotenvy::dotenv().ok();
        let get = |key: &str| env::var(key).unwrap_or_default();
        let demo_mode = match get("DEMO_MODE").to_lowercase().as_str() {
            "scripted" => DemoMode::Scripted,
            _ => DemoMode::Live,
        };
        Self {
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://siapkredit:siapkredit@localhost:5432/siapkredit".into()),
            port: get("PORT").parse().unwrap_or(8080),
            demo_mode,
            llm_provider: {
                let v = get("LLM_PROVIDER").to_lowercase();
                if v.is_empty() { "anthropic".into() } else { v }
            },
            llm_model: get("LLM_MODEL"),
            llm_api_key: get("LLM_API_KEY"),
            llm_base_url: get("LLM_BASE_URL"),
            upload_dir: {
                let v = get("UPLOAD_DIR");
                if v.is_empty() { "./uploads".into() } else { v }
            },
            frontend_dist: {
                let v = get("FRONTEND_DIST");
                if v.is_empty() { "../frontend/dist".into() } else { v }
            },
        }
    }
}
