use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tinysquosh_core::{
    codec,
    domain::{EncodeSettings, OutputFormat},
    engine::{Engine, ImportFile},
    seed::sample_image,
};

fn jpeg_source(width: u32, height: u32) -> tinysquosh_core::error::Result<Vec<u8>> {
    Ok(codec::compress(
        &sample_image(width, height, 0)?,
        &EncodeSettings {
            format: Some(OutputFormat::Jpeg),
            quality: Some(96),
            ..Default::default()
        },
    )?
    .bytes)
}

fn benchmark_jpeg() -> tinysquosh_core::error::Result<()> {
    let source = jpeg_source(3000, 2000)?;
    codec::compress(&source, &Default::default())?;
    let mut times = Vec::new();
    for _ in 0..9 {
        let started = Instant::now();
        let result = codec::compress(&source, &Default::default())?;
        times.push(started.elapsed().as_secs_f64() * 1000.0);
        assert!(!result.bytes.is_empty() && !result.thumbnail.is_empty());
    }
    times.sort_by(f64::total_cmp);
    println!(
        "{}",
        serde_json::json!({
            "source": "deterministic 3000x2000 JPEG", "sourceBytes": source.len(),
            "runsMs": times, "medianCodecMs": times[times.len() / 2]
        })
    );
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("jpeg-6mp") {
        return Ok(benchmark_jpeg()?);
    }
    let directory = tempfile::tempdir()?;
    let engine = Engine::open(directory.path())?;
    engine.start();
    let mut results = Vec::new();
    let source = jpeg_source(1200, 800)?;
    for run in 0..5 {
        let files = (0..20)
            .map(|index| ImportFile::new(format!("image-{index}.jpg"), source.clone()))
            .collect();
        let started = Instant::now();
        let job = engine.submit_bytes(
            &format!("benchmark-{run}"),
            files,
            Default::default(),
            "desktop",
        )?;
        let done = engine
            .wait_for_job(&job.id, Duration::from_secs(60))
            .await?;
        let elapsed = started.elapsed().as_millis();
        assert_eq!(done.status, "completed");
        results.push(elapsed);
        engine.remove(
            &done
                .images
                .iter()
                .map(|image| image.id.clone())
                .collect::<Vec<_>>(),
        )?;
    }
    results.sort();
    println!(
        "{}",
        serde_json::json!({"build":"release","source":"deterministic 1200x800 JPEG (not a photo corpus)","jobsPerRun":20,"concurrentEncoders":2,"runsMs":results,"medianBatchMs":results[2],"sourceBytes":source.len(),"peakStrongReferences":Arc::strong_count(&engine)})
    );
    engine.shutdown();
    Ok(())
}
