use std::fmt;
use std::io;

#[derive(Debug)]
pub enum InstanceError {
    AlreadyRunning,
    Io(io::Error),
}

impl fmt::Display for InstanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstanceError::AlreadyRunning => write!(f, "another instance is already running"),
            InstanceError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for InstanceError {}

#[allow(unused_imports)]
#[cfg(unix)]
pub use unix::{acquire, request_show, spawn_show_receiver, InstanceGuard};

#[allow(unused_imports)]
#[cfg(not(unix))]
pub use stubs::{acquire, request_show, spawn_show_receiver, InstanceGuard};

#[cfg(unix)]
mod unix {
    use std::io::{self, ErrorKind, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::thread::JoinHandle;

    use iced::futures::channel::mpsc::UnboundedSender;

    use super::InstanceError;
    use crate::paths::instance_socket_path;
    use crate::UserEvent;

    pub struct InstanceGuard {
        listener: UnixListener,
        path: PathBuf,
    }

    impl Drop for InstanceGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn socket_path() -> Result<PathBuf, InstanceError> {
        instance_socket_path()
            .map_err(|error| InstanceError::Io(io::Error::other(error.to_string())))
    }

    pub fn acquire() -> Result<InstanceGuard, InstanceError> {
        let path = socket_path()?;
        match UnixListener::bind(&path) {
            Ok(listener) => Ok(InstanceGuard { listener, path }),
            Err(error) if error.kind() == ErrorKind::AddrInUse => {
                if request_show().is_ok() {
                    return Err(InstanceError::AlreadyRunning);
                }
                // A stale socket from a crashed instance: reclaim it.
                let _ = std::fs::remove_file(&path);
                UnixListener::bind(&path)
                    .map(|listener| InstanceGuard { listener, path })
                    .map_err(InstanceError::Io)
            }
            Err(error) => Err(InstanceError::Io(error)),
        }
    }

    pub fn request_show() -> Result<(), InstanceError> {
        let path = socket_path()?;
        let mut stream = UnixStream::connect(&path).map_err(InstanceError::Io)?;
        stream.write_all(b"show\n").map_err(InstanceError::Io)?;
        Ok(())
    }

    pub fn spawn_show_receiver(
        guard: &InstanceGuard,
        sender: UnboundedSender<UserEvent>,
    ) -> JoinHandle<()> {
        let Ok(listener) = guard.listener.try_clone() else {
            return std::thread::spawn(|| {});
        };
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stream.is_ok() && sender.unbounded_send(UserEvent::Show).is_err() {
                    break;
                }
            }
        })
    }
}

#[cfg(not(unix))]
mod stubs {
    use std::thread::JoinHandle;

    use iced::futures::channel::mpsc::UnboundedSender;

    use super::InstanceError;
    use crate::UserEvent;

    pub struct InstanceGuard;

    pub fn acquire() -> Result<InstanceGuard, InstanceError> {
        Ok(InstanceGuard)
    }

    pub fn request_show() -> Result<(), InstanceError> {
        Ok(())
    }

    pub fn spawn_show_receiver(
        _guard: &InstanceGuard,
        _sender: UnboundedSender<UserEvent>,
    ) -> JoinHandle<()> {
        std::thread::spawn(|| {})
    }
}
