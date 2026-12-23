//! `MakeWriter` over the shared log file, with size-based rotation.
//!
//! When writing a line would push the current file over `max_file_bytes`
//! (and the file is not empty), the file is rotated first: `<name>.<max_files>`
//! is removed, `<name>.<i>` is renamed to `<name>.<i+1>` for `i` from
//! `max_files - 1` down to `1`, `<name>` is renamed to `<name>.1` and a fresh
//! `<name>` is created (mode `0600`). If rotation fails the line is appended
//! to the current file instead; logging never panics and never writes to
//! stdout/stderr (SEC-13).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tracing_subscriber::fmt::MakeWriter;

use crate::sanitize::sanitize_line;

/// State shared by all writers: the current file, its size in bytes and the
/// rotation parameters.
pub(crate) struct FileState {
    file: File,
    size: u64,
    dir: PathBuf,
    file_name: String,
    max_file_bytes: u64,
    max_files: u32,
}

impl FileState {
    /// Takes ownership of an already-open log file and its current size in
    /// bytes (the rotation threshold is checked against this size).
    pub(crate) fn new(
        file: File,
        size: u64,
        dir: PathBuf,
        file_name: String,
        max_file_bytes: u64,
        max_files: u32,
    ) -> Self {
        Self {
            file,
            size,
            dir,
            file_name,
            max_file_bytes,
            max_files,
        }
    }

    fn rotated_path(&self, index: u32) -> PathBuf {
        self.dir.join(format!("{}.{index}", self.file_name))
    }

    /// Rotates the current file once. On failure the caller keeps writing to
    /// the current file; an error here must never drop the event.
    fn rotate(&mut self) -> io::Result<()> {
        let oldest = self.rotated_path(self.max_files);
        match fs::remove_file(&oldest) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(err),
        }
        for index in (1..self.max_files).rev() {
            let from = self.rotated_path(index);
            if from.symlink_metadata().is_ok() {
                fs::rename(&from, self.rotated_path(index + 1))?;
            }
        }
        fs::rename(self.dir.join(&self.file_name), self.rotated_path(1))?;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(self.dir.join(&self.file_name))?;
        self.file = file;
        self.size = 0;
        Ok(())
    }

    /// Writes one sanitized line, rotating first if it would not fit.
    fn write_line(&mut self, line: &str) -> io::Result<()> {
        let len = line.len() as u64;
        if self.size > 0 && self.size + len > self.max_file_bytes {
            // Best effort: on failure keep appending to the current file.
            let _ = self.rotate();
        }
        self.file.write_all(line.as_bytes())?;
        self.size += len;
        Ok(())
    }
}

/// Writes each formatted event with a single `write_all` under the lock, so
/// lines from concurrent events never interleave.
pub(crate) struct FileWriter {
    state: Arc<Mutex<FileState>>,
}

impl FileWriter {
    pub(crate) fn new(state: Arc<Mutex<FileState>>) -> Self {
        Self { state }
    }
}

impl Write for FileWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let line = sanitize_line(&String::from_utf8_lossy(buf));
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.write_line(&line)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .file
            .flush()
    }
}

impl<'a> MakeWriter<'a> for FileWriter {
    type Writer = FileWriter;

    fn make_writer(&'a self) -> Self::Writer {
        FileWriter::new(Arc::clone(&self.state))
    }
}
