use serde_json::json;
use std::sync::Arc;
use tinysquosh_core::{runtime::AppRuntime, web};

#[tokio::test]
async fn browser_adapter_requires_same_origin_and_private_cookie_and_persists_settings() {
    let data = tempfile::tempdir().unwrap();
    let runtime = AppRuntime::open(data.path()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let ui = tempfile::tempdir().unwrap();
    std::fs::write(
        ui.path().join("index.html"),
        "<!doctype html><title>test</title>",
    )
    .unwrap();
    let router = web::router(runtime.clone(), ui.path(), address.port());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let origin = format!("http://{address}");
    let client = reqwest::Client::new();
    let shell = client.get(&origin).send().await.unwrap();
    let cookie = shell
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    assert!(shell.headers().contains_key("content-security-policy"));
    assert_eq!(
        client
            .post(format!("{origin}/api/rpc"))
            .header("Origin", &origin)
            .json(&json!({"method":"workspace","args":{}}))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    assert_eq!(
        client
            .post(format!("{origin}/api/rpc"))
            .header("Cookie", &cookie)
            .header("Origin", "https://evil.example")
            .json(&json!({"method":"workspace","args":{}}))
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    let workspace = client
        .post(format!("{origin}/api/rpc"))
        .header("Cookie", &cookie)
        .header("Origin", &origin)
        .json(&json!({"method":"workspace","args":{}}))
        .send()
        .await
        .unwrap();
    assert_eq!(workspace.status(), 200);
    assert_eq!(
        workspace.json::<serde_json::Value>().await.unwrap()["jobs"],
        json!([])
    );
    runtime
        .dispatch(
            "saveSettings",
            json!({"mcpEnabled":false,"mcpPort":47832,"allowedRoots":[]}),
        )
        .await
        .unwrap();
    assert!(!runtime.engine.store.settings().unwrap().mcp_enabled);
    let cloned = Arc::clone(&runtime);
    assert!(!cloned.mcp.status().await.running);
    server.abort();
}
