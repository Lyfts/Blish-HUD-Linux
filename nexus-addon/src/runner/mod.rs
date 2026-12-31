use std::fmt;

pub mod init;
pub mod manager;
pub mod ui;

#[derive(Debug)]
pub enum RunnerError {
    ProcessLaunch(String),
    ProcessStop(String),
    Config(String),
}

impl fmt::Display for RunnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProcessLaunch(msg) => write!(f, "Process launch error: {msg}"),
            Self::ProcessStop(msg) => write!(f, "Process stop error: {msg}"),
            Self::Config(msg) => write!(f, "Config error: {msg}"),
        }
    }
}

pub type Result<T> = std::result::Result<T, RunnerError>;
