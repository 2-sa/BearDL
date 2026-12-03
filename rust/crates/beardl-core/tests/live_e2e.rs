use beardl_core::models::{DownloadEvent, DownloadRequest, DownloadStatus, QualityPreset};
use beardl_core::process::resolve_executable;
use beardl_core::queue::DownloadManager;
use beardl_core::ytdlp::discover_media;
use std::time::Duration;
use tempfile::tempdir;
use tokio::time::timeout;

#[tokio::test]
#[ignore = "requires network access and installed yt-dlp/ffmpeg"]
async fn live_discover_and_download_short_clip() {
    let ytdlp = resolve_executable(None, "yt-dlp").expect("yt-dlp must be on PATH");
    let ffmpeg = resolve_executable(None, "ffmpeg").expect("ffmpeg must be on PATH");

    let target_url = std::env::var("BEARDL_E2E_URL")
        .unwrap_or_else(|_| "https://www.youtube.com/watch?v=jNQXAC9IVRw".to_string());
    let info = discover_media(&ytdlp, &target_url)
        .await
        .expect("discovery failed");
    assert!(!info.title.is_empty());

    let out_dir = tempdir().unwrap();
    let (mgr, mut rx) = DownloadManager::new(Some(ytdlp), Some(ffmpeg), 1);
    let id = mgr
        .enqueue(DownloadRequest::basic(
            info.url.clone(),
            info.title.clone(),
            out_dir.path().to_path_buf(),
            QualityPreset::BestVideo,
        ))
        .await;

    let final_status = timeout(Duration::from_secs(120), async {
        while let Some(ev) = rx.recv().await {
            if let DownloadEvent::StatusChanged { id: ev_id, status } = ev
                && ev_id == id
            {
                match &status {
                    DownloadStatus::Completed { .. }
                    | DownloadStatus::Failed { .. }
                    | DownloadStatus::Cancelled => return status,
                    _ => {}
                }
            }
        }
        panic!("Event channel closed unexpectedly");
    })
    .await
    .expect("live download timed out");

    let output_path = match final_status {
        DownloadStatus::Completed { output_path } => output_path,
        other => panic!("Expected Completed, got {other:?}"),
    };

    let entries: Vec<_> = std::fs::read_dir(out_dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .collect();
    assert!(!entries.is_empty(), "expected downloaded file in temp dir");

    for entry in &entries {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        assert!(
            !name_str.ends_with(".description"),
            "unexpected .description file created: {name_str}"
        );
    }

    if let Some(p) = output_path {
        assert!(p.exists(), "reported output_path does not exist: {}", p.display());
        assert!(std::fs::metadata(&p).unwrap().len() > 0);
    }

    mgr.shutdown().await;
}
