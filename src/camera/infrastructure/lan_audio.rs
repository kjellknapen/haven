use super::config::{LanAudio, bundle_executable_directory};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncWriteExt, process::Command, sync::watch};

pub(in crate::camera) async fn run(
    id: String,
    config: Option<LanAudio>,
    mut stopped: watch::Receiver<bool>,
) {
    let Some(config) = config else { return };
    let mut payload = serde_json::to_vec(&serde_json::json!({
        "device_id": id,
        "address": config.address,
        "local_key": config.local_key,
        "password": config.password,
        "uid": config.uid,
    }))
    .unwrap();
    payload.push(b'\n');
    while !*stopped.borrow() {
        let result = attempt(&payload, &mut stopped).await;
        if result.is_ok() || *stopped.borrow() {
            return;
        }
        eprintln!(
            "Camera LAN audio: {} Retrying in two seconds.",
            result.unwrap_err()
        );
        tokio::select! {
            _ = stopped.changed() => return,
            _ = tokio::time::sleep(Duration::from_secs(2)) => {},
        }
    }
}

async fn attempt(payload: &[u8], stopped: &mut watch::Receiver<bool>) -> Result<(), &'static str> {
    let executable = std::env::current_exe().unwrap_or_default();
    let mut child = Command::new(helper_path(&executable))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| "Cannot start the helper; run task camera:audio:build.")?;
    let mut input = child
        .stdin
        .take()
        .ok_or("Cannot configure the LAN helper.")?;
    input
        .write_all(payload)
        .await
        .map_err(|_| "Cannot configure the LAN helper.")?;
    let result = tokio::select! {
        _ = stopped.changed() => Ok(()),
        _ = child.wait() => Err("The LAN audio session ended."),
    };
    drop(input);
    if tokio::time::timeout(Duration::from_secs(3), child.wait())
        .await
        .is_err()
    {
        let _ = child.kill().await;
    }
    result
}

fn helper_path(executable: &Path) -> PathBuf {
    bundle_executable_directory(executable)
        .map(|directory| directory.join("haven-camera-audio"))
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/haven-camera-audio")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_app_uses_its_bundled_audio_helper() {
        assert_eq!(
            helper_path(Path::new("/Applications/Haven.app/Contents/MacOS/haven")),
            PathBuf::from("/Applications/Haven.app/Contents/MacOS/haven-camera-audio")
        );
        assert_eq!(
            helper_path(Path::new("/project/target/release/haven")),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/haven-camera-audio")
        );
    }
}
