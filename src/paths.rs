use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum PathsError {
    NoDataDir,
    Io(io::Error),
}

impl fmt::Display for PathsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PathsError::NoDataDir => write!(f, "no application data directory"),
            PathsError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for PathsError {}

pub fn app_data_dir() -> Result<PathBuf, PathsError> {
    let base = dirs::data_dir().ok_or(PathsError::NoDataDir)?;
    let dir = base.join("boring-signal");
    fs::create_dir_all(&dir).map_err(PathsError::Io)?;
    Ok(dir)
}

pub fn instance_socket_path() -> Result<PathBuf, PathsError> {
    Ok(app_data_dir()?.join("instance.sock"))
}
