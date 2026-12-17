//! The run log: everything the app prints (stdout and stderr: MMS print()s,
//! script errors, panics) also goes to one file, overwritten at each start,
//! so a run's output can be read or sent afterwards. The terminal still
//! gets it all, each stream on its own descriptor as before.
//!
//! Off unless asked for: `MITTENS_RUN_LOG=1` writes `docs/.debug/last-run.log`
//! (which git ignores), any other value names the file. Unix only:
//! elsewhere output goes to the terminal alone.

const DEFAULT_PATH: &str = "docs/.debug/last-run.log";

pub fn init() {
    #[cfg(unix)]
    unix::tee_output();
}

#[cfg(unix)]
mod unix {
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::fd::FromRawFd;
    use std::sync::{Arc, Mutex};

    pub(super) fn tee_output() {
        let Ok(path) = std::env::var("MITTENS_RUN_LOG") else {
            return;
        };
        if path.is_empty() || path == "off" || path == "0" {
            return;
        }
        let path = if path == "1" { super::DEFAULT_PATH.to_string() } else { path };
        let path = std::path::PathBuf::from(path);
        if let Some(directory) = path.parent() {
            let _ = std::fs::create_dir_all(directory);
        }
        let file = match File::create(&path) {
            Ok(file) => Arc::new(Mutex::new(file)),
            Err(error) => {
                eprintln!("[run-log] couldn't create {}: {error}", path.display());
                return;
            }
        };
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
        for fd in [1, 2] {
            if !tee(fd, Arc::clone(&file)) {
                eprintln!("[run-log] couldn't copy descriptor {fd} to {}", path.display());
            }
        }
        // A panic's message is the last thing printed before the process
        // goes: give the copying threads a moment to write it out.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            let _ = std::io::stderr().flush();
            std::thread::sleep(std::time::Duration::from_millis(100));
        }));
        eprintln!("[run-log] writing this run's output to {}", path.display());
    }

    /// Point `fd` at a pipe whose reader copies everything to the original
    /// `fd` (the terminal) and to `file`.
    fn tee(fd: i32, file: Arc<Mutex<File>>) -> bool {
        let mut pipe = [0; 2];
        // SAFETY: plain descriptor calls on descriptors this function owns
        // (the pipe, the duplicate of `fd`) or on 1 and 2, which the
        // process keeps open; each File takes sole ownership of its fd.
        unsafe {
            if libc::pipe(pipe.as_mut_ptr()) != 0 {
                return false;
            }
            let original = libc::dup(fd);
            if original < 0 {
                libc::close(pipe[0]);
                libc::close(pipe[1]);
                return false;
            }
            let mut reader = File::from_raw_fd(pipe[0]);
            let mut terminal = File::from_raw_fd(original);
            // The copier first, so `fd` is only redirected once something
            // reads the pipe (a full pipe nobody reads would block writes).
            let copier = std::thread::Builder::new()
                .name(format!("run-log-{fd}"))
                .spawn(move || {
                    let mut buffer = [0u8; 8192];
                    loop {
                        match reader.read(&mut buffer) {
                            Ok(0) => break,
                            Ok(n) => {
                                let _ = terminal.write_all(&buffer[..n]);
                                if let Ok(mut file) = file.lock() {
                                    let _ = file.write_all(&buffer[..n]);
                                }
                            }
                            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                            Err(_) => break,
                        }
                    }
                });
            if copier.is_err() {
                libc::close(pipe[1]);
                return false;
            }
            let redirected = libc::dup2(pipe[1], fd) >= 0;
            libc::close(pipe[1]);
            redirected
        }
    }
}
