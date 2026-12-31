// Compiled into each provider, never linked by the desktop controller.
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request},
    http::StatusCode as Code,
    middleware::{self, Next},
    response::{Html, Response},
    routing::get,
};
use serde_json::{Value, json};
use std::{io, os::unix::fs::PermissionsExt};
async fn guard(req: Request, next: Next) -> Result<Response, Code> {
    let headers = req.headers();
    let one = |name: &str| {
        headers
            .get(name)
            .filter(|_| headers.get_all(name).iter().count() == 1)
            .and_then(|v| v.to_str().ok())
    };
    if !matches!(one("x-trim-isadmin"), Some("1" | "true"))
        || one("x-trim-userid").is_none_or(str::is_empty)
    {
        return Err(Code::FORBIDDEN);
    }
    if req.method() == "POST"
        && (one("x-fn-app") != Some("1") || one("content-type") != Some("application/json"))
    {
        return Err(Code::FORBIDDEN);
    }
    let mut res = next.run(req).await;
    for (k, v) in [
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        (
            "content-security-policy",
            "default-src 'self'; img-src 'self' data:; object-src 'none'; frame-ancestors 'self'; base-uri 'none'; form-action 'none'",
        ),
    ] {
        res.headers_mut().insert(k, v.parse().unwrap());
    }
    Ok(res)
}
pub async fn serve<F, Fut>(id: &str, title: &str, script: &'static str, run: F) -> io::Result<()>
where
    F: Fn(Value) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Result<Value, &'static str>> + Send + 'static,
{
    let prefix = format!("/app/fn-desktop-{id}");
    let html = format!(
        r#"<!doctype html><html class="panel" lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title><link href="{prefix}/style.css" rel="stylesheet"><body><section id="detail"><div class="row"><h2>{title}</h2></div><div id="body"></div><div class="status" role="status"></div></section><script src="{prefix}/common.js"></script><script src="{prefix}/admin.js"></script><script src="{prefix}/glass.js"></script></body></html>"#
    );
    let index = move || async move { Html(html) };
    let js = [("content-type", "text/javascript; charset=utf-8")];
    let read = run.clone();
    let routes = Router::new()
        .route("/", get(index.clone()))
        .route("/admin.js", get(move || async move { (js, script) }))
        .route(
            "/common.js",
            get(move || async move { (js, include_str!("common.js")) }),
        )
        .route(
            "/glass.js",
            get(move || async move { (js, include_str!("../../web/glass.js")) }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [("content-type", "text/css; charset=utf-8")],
                    concat!(
                        include_str!("../../web/glass.css"),
                        "\n",
                        include_str!("../../web/style.css"),
                        "\n",
                        include_str!("panel.css")
                    ),
                )
            }),
        )
        .route(
            "/api/config",
            get(move || async move {
                read(json!({"op":"admin.settings"}))
                    .await
                    .map(Json)
                    .map_err(|_| Code::CONFLICT)
            })
            .post(move |Json(data): Json<Value>| async move {
                run(json!({"op":"admin.settings","data":data}))
                    .await
                    .map(Json)
                    .map_err(|_| Code::CONFLICT)
            }),
        );
    let router = Router::new()
        .merge(routes.clone())
        .nest(&prefix, routes)
        .route(&format!("{prefix}/"), get(index))
        .layer(DefaultBodyLimit::max(2 << 20))
        .layer(middleware::from_fn(guard));
    let path =
        std::path::PathBuf::from(std::env::var_os("TRIM_APPDEST").ok_or(io::ErrorKind::NotFound)?)
            .join("app.sock");
    let listener = tokio::net::UnixListener::bind(&path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    axum::serve(listener, router).await
}
