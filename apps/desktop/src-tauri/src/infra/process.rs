use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::domain::error::{ErrorCode, PareError};

const MAX_STDERR_BYTES: usize = 2048;

pub enum ToolRun {
    Ok { stdout: Vec<u8> },
    Skipped,
    Failed(PareError),
    TimedOut(PareError),
    Cancelled,
}

pub enum ToolOutcome {
    Exited {
        code: Option<i32>,
        success: bool,
        stdout: Vec<u8>,
        stderr: String,
    },
    Failed(PareError),
    TimedOut(PareError),
    Cancelled,
}

pub fn run_tool(
    engine: &str,
    bin: &Path,
    args: &[String],
    cancel: &AtomicBool,
    timeout: Duration,
    capture_stdout: bool,
) -> ToolRun {
    match run_tool_outcome(engine, bin, args, cancel, timeout, capture_stdout) {
        ToolOutcome::Exited {
            code,
            success,
            stdout,
            stderr,
        } => {
            if success {
                ToolRun::Ok { stdout }
            } else {
                let detail = if stderr.is_empty() {
                    format!("exit code {}", code.unwrap_or(-1))
                } else {
                    stderr
                };
                ToolRun::Failed(
                    PareError::new(ErrorCode::EngineFailed)
                        .with_engine(engine)
                        .with_detail(detail),
                )
            }
        }
        ToolOutcome::Failed(err) => ToolRun::Failed(err),
        ToolOutcome::TimedOut(err) => ToolRun::TimedOut(err),
        ToolOutcome::Cancelled => ToolRun::Cancelled,
    }
}

pub fn run_tool_outcome(
    engine: &str,
    bin: &Path,
    args: &[String],
    cancel: &AtomicBool,
    timeout: Duration,
    capture_stdout: bool,
) -> ToolOutcome {
    if cancel.load(Ordering::Relaxed) {
        return ToolOutcome::Cancelled;
    }

    let mut command = Command::new(bin);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    lower_priority(&mut command);

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            return ToolOutcome::Failed(
                PareError::new(ErrorCode::EngineFailed)
                    .with_engine(engine)
                    .with_detail(truncate_utf8(&err.to_string(), MAX_STDERR_BYTES)),
            )
        }
    };

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let stdout_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            if capture_stdout {
                let _ = pipe.read_to_end(&mut buf);
            } else {
                let _ = std::io::copy(&mut pipe, &mut std::io::sink());
            }
        }
        buf
    });

    let stderr_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            let mut chunk = [0u8; 1024];
            while let Ok(read) = pipe.read(&mut chunk) {
                if read == 0 {
                    break;
                }
                if buf.len() < MAX_STDERR_BYTES {
                    let take = (MAX_STDERR_BYTES - buf.len()).min(read);
                    buf.extend_from_slice(&chunk[..take]);
                }
            }
        }
        buf
    });

    let started = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_handle.join();
            let _ = stderr_handle.join();
            return ToolOutcome::Cancelled;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_handle.join();
            let _ = stderr_handle.join();
            return ToolOutcome::TimedOut(
                PareError::new(ErrorCode::EngineTimeout).with_engine(engine),
            );
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout = stdout_handle.join().unwrap_or_default();
                let stderr = stderr_handle.join().unwrap_or_default();
                let detail = String::from_utf8_lossy(&stderr).trim().to_string();
                let detail = truncate_utf8(&detail.replace('\n', " "), MAX_STDERR_BYTES);
                return ToolOutcome::Exited {
                    code: status.code(),
                    success: status.success(),
                    stdout,
                    stderr: detail,
                };
            }
            Ok(None) => thread::sleep(Duration::from_millis(30)),
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return ToolOutcome::Failed(
                    PareError::new(ErrorCode::EngineFailed)
                        .with_engine(engine)
                        .with_detail(truncate_utf8(&err.to_string(), MAX_STDERR_BYTES)),
                );
            }
        }
    }
}

pub fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    input[..end].to_string()
}

fn lower_priority(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            command.pre_exec(|| {
                setpriority(0, 0, 10);
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // BELOW_NORMAL_PRIORITY_CLASS
        command.creation_flags(0x0000_4000);
    }
}

#[cfg(unix)]
unsafe extern "C" {
    fn setpriority(which: i32, who: u32, prio: i32) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_on_utf8_boundary() {
        let s = "你好世界";
        assert_eq!(truncate_utf8(s, 7), "你好");
    }

    #[cfg(unix)]
    #[test]
    fn cancels_long_running_stdout_command() {
        use std::sync::Arc;
        let cancel = Arc::new(AtomicBool::new(false));
        let trigger = cancel.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            trigger.store(true, Ordering::Relaxed);
        });
        let started = Instant::now();
        let res = run_tool(
            "sleep",
            Path::new("/bin/sleep"),
            &["5".into()],
            &cancel,
            Duration::from_secs(10),
            true,
        );
        assert!(matches!(res, ToolRun::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
