//! طبقة HTTP محلية فوق المحرك: REST + SSE للأحداث، وتقديم مجلد `ui/`.
//!
//! الخادم يستمع على 127.0.0.1 فقط، ويُستخدم في وضع `--web` داخل المتصفح:
//! نفس الواجهة ونفس المحرك بدون نافذة Tauri.

use axum::{routing::get, Json, Router};
use serde::Serialize;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use tower_http::services::{ServeDir, ServeFile};

/// المنفذ الافتراضي في وضع المتصفح.
pub const DEFAULT_PORT: u16 = 8741;

/// الخادم لا يستمع إلا على loopback.
pub const BIND_ADDR: Ipv4Addr = Ipv4Addr::LOCALHOST;

/// أخطاء الخادم.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// فشل فتح المنفذ أو الشبكة.
    #[error("تعذّر تشغيل الخادم المحلي: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Serialize)]
struct Health {
    status: &'static str,
    app: &'static str,
    version: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        app: "videoforge",
        version: env!("CARGO_PKG_VERSION"),
    })
}

/// بناء الـ router: الواجهة الثابتة من `ui_dir` + نقاط الـ API.
pub fn router(ui_dir: impl AsRef<Path>) -> Router {
    let index = ui_dir.as_ref().join("index.html");
    Router::new()
        .route("/api/health", get(health))
        .fallback_service(ServeDir::new(ui_dir).not_found_service(ServeFile::new(index)))
}

/// تشغيل الخادم على `127.0.0.1:port`.
pub async fn serve(ui_dir: PathBuf, port: u16) -> Result<(), Error> {
    let addr = SocketAddr::from((BIND_ADDR, port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("VideoForge: http://{addr}/");
    axum::serve(listener, router(ui_dir)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_is_used() {
        assert!(BIND_ADDR.is_loopback());
        assert_eq!(DEFAULT_PORT, 8741);
    }
}
