use serde::Deserialize;
use std::{
    io::Read,
    path::{Path, PathBuf},
};

const MAX_CONFIG_BYTES: u64 = 65_536;

pub fn configuration_path() -> std::path::PathBuf {
    std::env::var_os("HAVEN_CAMERA_CONFIG")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            let executable = std::env::current_exe().unwrap_or_default();
            let home = std::env::var_os("HOME").map(PathBuf::from);
            default_configuration_path(&executable, home.as_deref())
        })
}

fn default_configuration_path(executable: &Path, home: Option<&Path>) -> PathBuf {
    if bundle_executable_directory(executable).is_some()
        && let Some(home) = home
    {
        return home.join("Library/Application Support/Haven/camera.json");
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("private/camera.json")
}

pub(super) fn bundle_executable_directory(executable: &Path) -> Option<&Path> {
    let directory = executable.parent()?;
    let contents = directory.parent()?;
    let bundle = contents.parent()?;
    (directory.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then_some(directory)
}

#[derive(Clone, Deserialize)]
pub(crate) struct Config {
    pub host: String,
    pub email: String,
    pub password: String,
    pub cameras: Vec<Camera>,
}

#[derive(Clone, Deserialize)]
pub(crate) struct Camera {
    pub id: String,
    pub name: String,
    pub lan_audio: Option<LanAudio>,
}

#[derive(Clone, Deserialize)]
pub(crate) struct LanAudio {
    pub address: String,
    pub local_key: String,
    pub password: String,
    pub uid: String,
}

impl Config {
    pub(crate) fn load(path: &Path) -> Result<Self, String> {
        let file = std::fs::File::open(path)
            .map_err(|_| "Camera configuration missing. See docs/features/first-camera.md.")?;
        let metadata = file
            .metadata()
            .map_err(|_| "Cannot read camera configuration.")?;
        if !metadata.is_file() || metadata.len() > MAX_CONFIG_BYTES {
            return Err("Camera configuration must be a file of at most 64 KiB.".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(
                    "Camera configuration requires owner-only permissions (chmod 600).".into(),
                );
            }
        }
        let mut bytes = Vec::new();
        file.take(MAX_CONFIG_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read camera configuration.")?;
        if bytes.len() as u64 > MAX_CONFIG_BYTES {
            return Err("Camera configuration is too large.".into());
        }
        let config: Self =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid camera configuration.")?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), String> {
        if self.host != "protect-eu.ismartlife.me" {
            return Err("The first camera trial supports Tuya EU Central only.".into());
        }
        if self.email.trim().is_empty() || self.password.is_empty() {
            return Err("Tuya credentials are missing.".into());
        }
        if self.cameras.len() != 1 {
            return Err("Configure exactly one camera for the first camera trial.".into());
        }
        let camera = &self.cameras[0];
        if camera.id.trim().is_empty()
            || camera.id.len() > 128
            || camera.name.trim().is_empty()
            || camera.name.len() > 100
        {
            return Err("Camera ID and name must be valid.".into());
        }
        if let Some(lan) = &camera.lan_audio
            && (!lan
                .address
                .parse::<std::net::Ipv4Addr>()
                .is_ok_and(|address| address.is_private())
                || lan.local_key.len() != 16
                || lan.password.is_empty()
                || lan.password.len() > 128
                || lan.uid.trim().is_empty()
                || lan.uid.len() > 128)
        {
            return Err(
                "LAN audio requires a private IPv4 address and valid device credentials.".into(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_app_uses_private_user_configuration_and_development_keeps_the_checkout() {
        let home = Path::new("/Users/example");
        let installed = Path::new("/Applications/Haven.app/Contents/MacOS/haven");
        assert_eq!(
            default_configuration_path(installed, Some(home)),
            home.join("Library/Application Support/Haven/camera.json")
        );
        let development = Path::new("/project/target/debug/haven");
        assert_eq!(
            default_configuration_path(development, Some(home)),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("private/camera.json")
        );
        assert!(bundle_executable_directory(Path::new("/project/Contents/MacOS/haven")).is_none());
    }

    fn config() -> Config {
        Config {
            host: "protect-eu.ismartlife.me".into(),
            email: "test@example.com".into(),
            password: "test".into(),
            cameras: vec![Camera {
                id: "one".into(),
                name: "Nursery".into(),
                lan_audio: None,
            }],
        }
    }

    #[test]
    fn restricts_the_trial_to_one_camera_and_the_existing_region() {
        let mut value = config();
        assert!(value.validate().is_ok());
        value.cameras.push(value.cameras[0].clone());
        assert!(value.validate().is_err());
        value.cameras.pop();
        value.host = "localhost".into();
        assert!(value.validate().is_err());
    }

    #[test]
    fn rejects_missing_credentials_and_invalid_camera_identity() {
        let mut value = config();
        value.email = " ".into();
        assert!(value.validate().is_err());
        value = config();
        value.password.clear();
        assert!(value.validate().is_err());
        value = config();
        value.cameras[0].id = " ".into();
        assert!(value.validate().is_err());
        value = config();
        value.cameras[0].name = "x".repeat(101);
        assert!(value.validate().is_err());
    }

    #[test]
    fn restricts_lan_audio_to_private_addresses_and_complete_credentials() {
        let mut value = config();
        value.cameras[0].lan_audio = Some(LanAudio {
            address: "192.168.0.136".into(),
            local_key: "0123456789abcdef".into(),
            password: "device-password".into(),
            uid: "account-user".into(),
        });
        assert!(value.validate().is_ok());
        for address in [
            "127.0.0.1",
            "8.8.8.8",
            "camera.example",
            "192.168.0.136:6668",
        ] {
            value.cameras[0].lan_audio.as_mut().unwrap().address = address.into();
            assert!(value.validate().is_err());
        }
        let lan = value.cameras[0].lan_audio.as_mut().unwrap();
        lan.address = "192.168.0.136".into();
        lan.password.clear();
        assert!(value.validate().is_err());
        let lan = value.cameras[0].lan_audio.as_mut().unwrap();
        lan.password = "device-password".into();
        lan.local_key.clear();
        assert!(value.validate().is_err());
    }

    #[test]
    fn loads_only_private_bounded_configuration_without_exposing_parse_errors() {
        let path =
            std::env::temp_dir().join(format!("haven-camera-config-{}.json", uuid::Uuid::new_v4()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write;
        let mut file = options.open(&path).unwrap();
        file.write_all(br#"{"host":"protect-eu.ismartlife.me","email":"test@example.com","password":"secret","cameras":[{"id":"one","name":"Nursery"}]}"#).unwrap();
        assert!(Config::load(&path).is_ok());
        file.set_len(MAX_CONFIG_BYTES + 1).unwrap();
        assert!(Config::load(&path).is_err());
        file.set_len(0).unwrap();
        assert_eq!(
            Config::load(&path).err().unwrap(),
            "Invalid camera configuration."
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert!(Config::load(&path).err().unwrap().contains("owner-only"));
        }
        std::fs::remove_file(path).unwrap();
    }
}
