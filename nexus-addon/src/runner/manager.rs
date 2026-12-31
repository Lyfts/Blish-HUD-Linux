use super::{Result, RunnerError};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::ErrorKind,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Mutex, OnceLock},
};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const DETACHED_PROCESS: u32 = 0x00000008;

pub static BLISH_MANAGER: OnceLock<Mutex<BlishManager>> = OnceLock::new();

fn default_launch_on_startup() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
struct RunnerConfig {
    #[serde(default = "default_launch_on_startup")]
    launch_on_startup: bool,
}

impl Default for RunnerConfig {
    fn default() -> Self {
        Self {
            launch_on_startup: true,
        }
    }
}

pub struct BlishManager {
    blish_dir: PathBuf,
    exe_path: PathBuf,
    config_path: PathBuf,
    config: RunnerConfig,
    running_process: Option<Child>,
    last_error: Option<String>,
}

impl BlishManager {
    pub fn new(blish_dir: PathBuf) -> Self {
        let exe_path = blish_dir.join("Blish HUD.exe");
        let config_path = blish_dir.join("runner_config.json");
        let config = Self::load_config(&config_path);

        Self {
            blish_dir,
            exe_path,
            config_path,
            config,
            running_process: None,
            last_error: None,
        }
    }

    fn load_config(config_path: &Path) -> RunnerConfig {
        match fs::read_to_string(config_path) {
            Ok(contents) => match serde_json::from_str::<RunnerConfig>(&contents) {
                Ok(cfg) => cfg,
                Err(err) => {
                    log::warn!(
                        "Failed to parse config at {}: {err}; using defaults",
                        config_path.display()
                    );
                    RunnerConfig::default()
                }
            },
            Err(err) if err.kind() == ErrorKind::NotFound => RunnerConfig::default(),
            Err(err) => {
                log::warn!(
                    "Failed to read config at {}: {err}; using defaults",
                    config_path.display()
                );
                RunnerConfig::default()
            }
        }
    }

    fn save_config(&self) -> Result<()> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                RunnerError::Config(format!(
                    "Failed to create config directory {}: {err}",
                    parent.display()
                ))
            })?;
        }

        let json = serde_json::to_string_pretty(&self.config)
            .map_err(|err| RunnerError::Config(format!("Failed to serialize config: {err}")))?;

        fs::write(&self.config_path, json).map_err(|err| {
            RunnerError::Config(format!(
                "Failed to write config {}: {err}",
                self.config_path.display()
            ))
        })
    }

    pub fn exe_exists(&self) -> bool {
        self.exe_path.is_file()
    }

    pub fn exe_path(&self) -> &Path {
        &self.exe_path
    }

    pub fn launch_on_startup(&self) -> bool {
        self.config.launch_on_startup
    }

    pub fn set_launch_on_startup(&mut self, value: bool) -> Result<()> {
        self.config.launch_on_startup = value;
        if let Err(err) = self.save_config() {
            self.last_error = Some(err.to_string());
            return Err(err);
        }
        self.last_error = None;
        Ok(())
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    fn cleanup_finished(&mut self) {
        if let Some(child) = self.running_process.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    log::info!("Blish HUD exited with status: {status}");
                    self.running_process = None;
                }
                Ok(None) => {}
                Err(err) => {
                    log::warn!("Failed to query Blish HUD process status: {err}");
                    self.running_process = None;
                }
            }
        }
    }

    pub fn is_running(&mut self) -> bool {
        self.cleanup_finished();
        self.running_process.is_some()
    }

    pub fn launch(&mut self) -> Result<()> {
        self.cleanup_finished();
        if self.running_process.is_some() {
            return Ok(());
        }

        if !self.exe_path.is_file() {
            let msg = format!("Blish HUD.exe not found at {}", self.exe_path.display());
            self.last_error = Some(msg.clone());
            return Err(RunnerError::ProcessLaunch(msg));
        }

        let pid = std::process::id().to_string();
        log::info!(
            "Launching {} with --pid {pid} (cwd: {})",
            self.exe_path.display(),
            self.blish_dir.display()
        );

        match Command::new(&self.exe_path)
            .current_dir(&self.blish_dir)
            .arg("--pid")
            .arg(&pid)
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => {
                log::info!("Started Blish HUD (PID {})", child.id());
                self.running_process = Some(child);
                self.last_error = None;
                Ok(())
            }
            Err(err) => {
                let msg = format!("Failed to launch {}: {err}", self.exe_path.display());
                self.last_error = Some(msg.clone());
                Err(RunnerError::ProcessLaunch(msg))
            }
        }
    }

    pub fn stop(&mut self) -> Result<()> {
        self.cleanup_finished();
        let Some(mut child) = self.running_process.take() else {
            return Ok(());
        };

        let pid = child.id();
        log::info!("Stopping Blish HUD (PID {pid})");

        if let Err(err) = child.kill() {
            if err.kind() != ErrorKind::InvalidInput {
                let msg = format!("Failed to stop Blish HUD (PID {pid}): {err}");
                self.last_error = Some(msg.clone());
                return Err(RunnerError::ProcessStop(msg));
            }
        }

        let _ = child.wait();
        self.last_error = None;
        Ok(())
    }

    pub fn restart(&mut self) -> Result<()> {
        self.stop()?;
        self.launch()
    }
}
