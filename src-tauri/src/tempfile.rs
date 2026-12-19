use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub struct TempFile {
    path: PathBuf,
}

impl TempFile {
    pub fn new(prefix: &str, ext: &str) -> std::io::Result<Self> {
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for _ in 0..8 {
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let file_name = format!("bios_flasher_{prefix}_{pid}_{nanos}_{seq}.{ext}");
            let path = std::env::temp_dir().join(file_name);
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            opts.mode(0o600);
            match opts.open(&path) {
                Ok(_) => return Ok(Self { path }),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::new(
            ErrorKind::AlreadyExists,
            "Gagal membuat nama temp file unik setelah 8 percobaan",
        ))
    }

    pub fn with_data(prefix: &str, ext: &str, data: &[u8]) -> std::io::Result<Self> {
        let tmp = Self::new(prefix, ext)?;
        tmp.write_all(data)?;
        Ok(tmp)
    }

    pub fn write_all(&self, data: &[u8]) -> std::io::Result<()> {
        let mut opts = OpenOptions::new();
        opts.write(true).truncate(true);
        #[cfg(unix)]
        opts.mode(0o600);
        let mut f = opts.open(&self.path)?;
        f.write_all(data)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn path_str(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
