use std::time::Duration;

use base64::Engine as _;
use rmcp::{
    ServiceExt,
    model::CallToolRequestParams,
    transport::{
        StreamableHttpClientTransport, streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use serde_json::json;
use tinysquosh_core::{engine::Engine, mcp::McpController};

#[tokio::test]
async fn official_client_discovers_tools_compresses_and_replays_a_submission() {
    let data = tempfile::tempdir().unwrap();
    let engine = Engine::open(data.path()).unwrap();
    engine.start();
    let controller = McpController::new(engine.clone());
    controller.start_on(0).await.unwrap();
    let status = controller.status().await;
    let token = engine.store.settings().unwrap().mcp_token;
    let transport = StreamableHttpClientTransport::with_client(
        reqwest::Client::new(),
        StreamableHttpClientTransportConfig::with_uri(status.url.unwrap()).auth_header(token),
    );
    let client = ().serve(transport).await.unwrap();
    let tools = client.list_all_tools().await.unwrap();
    let compress_tool = tools.iter().find(|t| t.name == "compress_images").unwrap();
    assert_eq!(
        compress_tool.input_schema["properties"]["settings"]["properties"]["metadata"]["enum"],
        json!(["strip", "colorProfile", "preserve"])
    );
    let image = image::RgbImage::from_pixel(64, 48, image::Rgb([120, 180, 80]));
    let mut png = Vec::new();
    use image::ImageEncoder;
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&image, 64, 48, image::ExtendedColorType::Rgb8)
        .unwrap();
    let args = json!({"idempotencyKey":"mcp-intent", "settings":{"metadata":"preserve"}, "images":[{"name":"agent.png","dataBase64":base64::engine::general_purpose::STANDARD.encode(png)}]});
    let request = CallToolRequestParams::new("compress_images")
        .with_arguments(args.as_object().unwrap().clone());
    let first = client.call_tool(request.clone()).await.unwrap();
    let first = serde_json::to_value(first).unwrap();
    let id = first["structuredContent"]["job"]["id"].as_str().unwrap();
    let done = engine
        .wait_for_job(id, Duration::from_secs(10))
        .await
        .unwrap();
    assert_eq!(done.status, "completed");
    assert_eq!(
        serde_json::to_value(&done.images[0].settings).unwrap()["metadata"],
        "preserve"
    );
    let replay = serde_json::to_value(client.call_tool(request).await.unwrap()).unwrap();
    assert_eq!(replay["structuredContent"]["job"]["id"], id);
    client.cancel().await.unwrap();
    controller.stop().await;
    engine.shutdown();
}

#[tokio::test]
async fn token_origin_host_and_path_boundaries_and_listener_shutdown_are_real() {
    let data = tempfile::tempdir().unwrap();
    let engine = Engine::open(data.path()).unwrap();
    let controller = McpController::new(engine.clone());
    controller.start_on(0).await.unwrap();
    let url = controller.status().await.url.unwrap();
    let client = reqwest::Client::new();
    let request = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}});
    assert_eq!(
        client
            .post(&url)
            .json(&request)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let token = engine.store.settings().unwrap().mcp_token;
    assert_eq!(
        client
            .post(&url)
            .bearer_auth(&token)
            .header("Origin", "https://evil.example")
            .json(&request)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        client
            .post(&url)
            .bearer_auth(&token)
            .header("Host", "evil.example")
            .json(&request)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    let secret = data.path().join("outside.png");
    std::fs::write(&secret, b"ungranted").unwrap();
    assert!(
        engine
            .import_paths("denied", &[secret], Default::default(), "mcp", true)
            .is_err()
    );
    controller.stop().await;
    assert!(!controller.status().await.running);
    assert!(client.post(&url).json(&request).send().await.is_err());
}

#[tokio::test]
async fn inline_images_larger_than_the_sdk_default_body_limit_are_accepted() {
    let data = tempfile::tempdir().unwrap();
    let engine = Engine::open(data.path()).unwrap();
    engine.start();
    let controller = McpController::new(engine.clone());
    controller.start_on(0).await.unwrap();
    let url = controller.status().await.url.unwrap();
    let token = engine.store.settings().unwrap().mcp_token;
    let mut image = tinysquosh_core::seed::sample_image(32, 24, 0).unwrap();
    image.resize(4 * 1024 * 1024, 0);
    let body = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"compress_images","arguments":{"idempotencyKey":"large-inline","images":[{"name":"large.png","dataBase64":base64::engine::general_purpose::STANDARD.encode(image)}]}}});
    let response = reqwest::Client::new()
        .post(&url)
        .bearer_auth(token)
        .header("Accept", "application/json, text/event-stream")
        .header("MCP-Protocol-Version", "2025-11-25")
        .json(&body)
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success());
    let response: serde_json::Value = response.json().await.unwrap();
    let id = response["result"]["structuredContent"]["job"]["id"]
        .as_str()
        .unwrap();
    assert_eq!(
        engine
            .wait_for_job(id, Duration::from_secs(10))
            .await
            .unwrap()
            .status,
        "completed"
    );
    controller.stop().await;
    engine.shutdown();
}

#[tokio::test]
async fn disabling_after_a_concurrent_restart_leaves_the_listener_closed() {
    use tokio::io::AsyncWriteExt;
    let data = tempfile::tempdir().unwrap();
    let engine = Engine::open(data.path()).unwrap();
    let mut settings = engine.store.settings().unwrap();
    settings.mcp_port = 0;
    engine.store.set_settings(&settings).unwrap();
    let controller = McpController::new(engine.clone());
    controller.sync().await.unwrap();
    let url = controller.status().await.url.unwrap();
    let address = url.trim_start_matches("http://").trim_end_matches("/mcp");
    let mut socket = tokio::net::TcpStream::connect(address).await.unwrap();
    socket.write_all(format!("POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {}\r\nAccept: application/json, text/event-stream\r\nContent-Type: application/json\r\nContent-Length: 1000\r\n\r\n{{",settings.mcp_token).as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let restart = controller.clone();
    let restart = tokio::spawn(async move { restart.sync().await });
    tokio::time::timeout(Duration::from_secs(1), async {
        while controller.status().await.running {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    settings.mcp_enabled = false;
    engine.store.set_settings(&settings).unwrap();
    let disable = controller.clone();
    let disable = tokio::spawn(async move { disable.sync().await });
    tokio::task::yield_now().await;
    drop(socket);
    restart.await.unwrap().unwrap();
    disable.await.unwrap().unwrap();
    assert!(!controller.status().await.running);
    assert!(!engine.store.settings().unwrap().mcp_enabled);
}

#[tokio::test]
async fn wait_timeout_returns_a_pending_job_without_resubmitting() {
    let data = tempfile::tempdir().unwrap();
    let engine = Engine::open(data.path()).unwrap();
    let job = engine
        .submit_bytes(
            "pending",
            vec![tinysquosh_core::engine::ImportFile::new(
                "image.png",
                tinysquosh_core::seed::sample_image(32, 24, 0).unwrap(),
            )],
            Default::default(),
            "mcp",
        )
        .unwrap();
    assert!(
        engine
            .wait_for_job(&job.id, Duration::from_millis(1))
            .await
            .is_err()
    );
    assert_eq!(engine.store.jobs(true).unwrap().len(), 1);
    assert_eq!(engine.store.job(&job.id).unwrap().status, "queued");
}

#[tokio::test]
async fn agent_can_tune_download_and_release_a_batch_using_only_mcp() {
    use std::io::Read;

    let data = tempfile::tempdir().unwrap();
    let inputs = tempfile::tempdir().unwrap();
    let source = inputs.path().join("cover.png");
    let original = tinysquosh_core::seed::sample_image(96, 64, 0).unwrap();
    std::fs::write(&source, &original).unwrap();
    let engine = Engine::open(data.path()).unwrap();
    let mut settings = engine.store.settings().unwrap();
    settings
        .allowed_roots
        .push(inputs.path().canonicalize().unwrap().display().to_string());
    engine.store.set_settings(&settings).unwrap();
    let controller = McpController::new(engine.clone());
    controller.start_on(0).await.unwrap();
    let transport = StreamableHttpClientTransport::with_client(
        reqwest::Client::new(),
        StreamableHttpClientTransportConfig::with_uri(controller.status().await.url.unwrap())
            .auth_header(settings.mcp_token),
    );
    let client = ().serve(transport).await.unwrap();
    let call = async |name: &'static str, args: serde_json::Value| {
        let request =
            CallToolRequestParams::new(name).with_arguments(args.as_object().unwrap().clone());
        let result = client.call_tool(request).await.unwrap();
        serde_json::to_value(result).unwrap()["structuredContent"].clone()
    };
    let tools = client.list_all_tools().await.unwrap();
    for name in ["read_export", "recompress_images", "delete_job"] {
        assert!(tools.iter().any(|tool| tool.name == name));
    }
    assert_eq!(
        tools
            .iter()
            .find(|tool| tool.name == "delete_job")
            .unwrap()
            .annotations
            .as_ref()
            .unwrap()
            .destructive_hint,
        Some(true)
    );

    let created = call(
        "compress_images",
        json!({"idempotencyKey":"cover","paths":[source]}),
    )
    .await;
    let job = &created["job"]["id"];
    let id = &created["job"]["images"][0]["id"];
    let scope = json!({"jobId":job});
    assert_eq!(
        call("delete_job", scope.clone()).await["error"]["code"],
        "CONFLICT"
    );
    engine.start();
    let wait = json!({"jobId":job,"waitMs":10000});
    assert_eq!(
        call("get_job", wait.clone()).await["job"]["status"],
        "completed"
    );
    let (first, replay) = tokio::join!(
        call("export_job", scope.clone()),
        call("export_job", scope.clone())
    );
    assert_eq!(first, replay);
    assert_eq!(first["export"]["filenames"], json!(["cover-optimized.png"]));
    assert_eq!(
        std::fs::read_dir(data.path().join("exports"))
            .unwrap()
            .count(),
        1
    );

    let selection = json!({"jobId":job,"images":[{"imageId":id,"revision":1}],"settings":{"format":"webp","width":48,"quality":65}});
    let mut invalid = selection.clone();
    invalid["images"]
        .as_array_mut()
        .unwrap()
        .push(json!({"imageId":"missing","revision":1}));
    assert_eq!(
        call("recompress_images", invalid).await["error"]["code"],
        "NOT_FOUND"
    );
    let (changed, repeated) = tokio::join!(
        call("recompress_images", selection.clone()),
        call("recompress_images", selection.clone())
    );
    for result in [changed, repeated] {
        assert_eq!(result["job"]["images"][0]["revision"], 2);
    }
    let done = call("get_job", wait).await;
    assert_eq!(done["job"]["images"][0]["outputWidth"], 48);
    let mut stale = selection;
    stale["settings"]["width"] = json!(32);
    assert_eq!(
        call("recompress_images", stale).await["error"]["code"],
        "CONFLICT"
    );
    let updated = call("export_job", scope.clone()).await;
    assert_ne!(updated["export"]["key"], first["export"]["key"]);
    let single = call("export_job", json!({"jobId":job,"imageId":id})).await;
    assert_eq!(single["export"]["filename"], "cover-optimized.webp");
    assert_ne!(single["export"]["key"], updated["export"]["key"]);
    assert_eq!(
        call("export_job", json!({"jobId":job,"imageId":"missing"})).await["error"]["code"],
        "NOT_FOUND"
    );

    let download = async |key: &serde_json::Value| {
        let mut bytes = Vec::new();
        loop {
            let args = json!({"exportKey":key,"offset":bytes.len(),"maxBytes":37});
            let part = call("read_export", args.clone()).await;
            assert_eq!(part, call("read_export", args).await);
            bytes.extend(
                base64::engine::general_purpose::STANDARD
                    .decode(part["dataBase64"].as_str().unwrap())
                    .unwrap(),
            );
            if part["nextOffset"].is_null() {
                assert_eq!(part["totalBytes"], bytes.len());
                break;
            }
            assert_eq!(part["nextOffset"], bytes.len());
        }
        bytes
    };
    let webp = download(&single["export"]["key"]).await;
    assert_eq!(image::load_from_memory(&webp).unwrap().width(), 48);
    let zip = download(&updated["export"]["key"]).await;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut member = Vec::new();
    archive
        .by_name("cover-optimized.webp")
        .unwrap()
        .read_to_end(&mut member)
        .unwrap();
    assert_eq!(member, webp);
    for invalid in [
        json!({"maxBytes":0}),
        json!({"maxBytes":196609}),
        json!({"offset":webp.len()+1}),
    ] {
        let mut args = invalid;
        args["exportKey"] = single["export"]["key"].clone();
        assert_eq!(
            call("read_export", args).await["error"]["code"],
            "VALIDATION_ERROR"
        );
    }
    for _ in 0..2 {
        assert_eq!(call("delete_job", scope.clone()).await["deleted"], true);
    }
    assert_eq!(call("list_jobs", json!({})).await["jobs"], json!([]));
    for export in [first, updated, single] {
        assert_eq!(
            call("read_export", json!({"exportKey":export["export"]["key"]})).await["error"]["code"],
            "NOT_FOUND"
        );
    }
    assert_eq!(std::fs::read(source).unwrap(), original);
    assert_eq!(
        std::fs::read_dir(data.path().join("images"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(
        std::fs::read_dir(data.path().join("exports"))
            .unwrap()
            .count(),
        0
    );
    client.cancel().await.unwrap();
    controller.stop().await;
    engine.shutdown();
}
