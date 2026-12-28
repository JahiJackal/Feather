use directories::BaseDirs;
use std::{
    fs::{self, File},
    io::{self, ErrorKind},
    os::unix::{fs::FileTypeExt, net::UnixDatagram},
    path::Path,
};

pub(super) struct Signal(UnixDatagram);

impl Signal {
    pub fn claim(build_id: &str) -> io::Result<Option<Self>> {
        let dirs = BaseDirs::new().ok_or_else(|| io::Error::other("no user directory"))?;
        let dir = dirs
            .runtime_dir()
            .unwrap_or_else(|| dirs.cache_dir())
            .join("feather");
        fs::create_dir_all(&dir)?;
        Self::claim_in(&dir, build_id)
    }

    fn claim_in(dir: &Path, build_id: &str) -> io::Result<Option<Self>> {
        // Serialize only the connect/bind sequence. A socket pathname can
        // outlive its process, so probe it before replacing a stale socket.
        let guard = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("launch.lock"))?;
        guard.lock()?;
        let short = &build_id[..build_id.len().min(16)];
        let path = dir.join(format!("a-{short}.sock"));
        let sender = UnixDatagram::unbound()?;
        sender.set_nonblocking(true)?;
        match sender.send_to(&[1], &path) {
            Ok(_) => return Ok(None),
            // A full queue already contains an activation request.
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(None),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e)
                if e.kind() == ErrorKind::ConnectionRefused
                    && fs::symlink_metadata(&path)?.file_type().is_socket() =>
            {
                fs::remove_file(&path)?;
            }
            Err(e) => return Err(e),
        }
        UnixDatagram::bind(path).map(Self).map(Some)
    }

    pub fn wait(&self) -> io::Result<()> {
        self.0.recv(&mut [0]).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    #[cfg_attr(not(feature = "instance-socket-tests"), ignore = "requires local sockets")]
    fn launches_queue_by_build_id_and_recover_after_exit() {
        let temp_dir = std::env::temp_dir();
        let dir = tempfile::Builder::new()
            .prefix("f-")
            .tempdir_in(if cfg!(target_os = "macos") {
                Path::new("/tmp")
            } else {
                &temp_dir
            })
            .unwrap();
        let claim = |v| Signal::claim_in(dir.path(), v).unwrap();
        let id = super::super::build_id(&b"binary one"[..]).unwrap();
        let first = claim(&id).unwrap();
        first
            .0
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let _other = claim("another-build").unwrap();
        assert!(claim(&id).is_none());
        first.wait().unwrap();
        drop(first);
        assert!(claim(&id).is_some());
    }
}
