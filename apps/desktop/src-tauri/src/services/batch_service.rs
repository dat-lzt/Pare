use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use tauri::{AppHandle, Emitter};

use crate::domain::error::{ErrorCode, PareError};
use crate::domain::path_rules::output_nested_in_input;
use crate::domain::settings::SettingsV2;
use crate::domain::types::{
    BatchFinishedPayload, BatchRequest, FileStatus, FileUpdate, JobRequest, Kind,
};
use crate::infra::engines::EngineSet;
use crate::infra::logger::write_debug;
use crate::services::pipeline_service::process_job;

trait BatchEmitter: Send + Sync {
    fn emit_update(&self, update: FileUpdate);
    fn emit_finished(&self, payload: BatchFinishedPayload);
}

struct TauriEmitter(AppHandle);

impl BatchEmitter for TauriEmitter {
    fn emit_update(&self, update: FileUpdate) {
        let _ = self.0.emit("file-updated", update);
    }

    fn emit_finished(&self, payload: BatchFinishedPayload) {
        let _ = self.0.emit("batch-finished", payload);
    }
}

struct SessionState {
    jobs: VecDeque<JobRequest>,
    removed: HashSet<String>,
    active: usize,
    finished: bool,
}

struct BatchSession {
    id: u64,
    cancel: Arc<AtomicBool>,
    settings: SettingsV2,
    output_dir: PathBuf,
    log_path: Option<PathBuf>,
    state: Mutex<SessionState>,
    cv: Condvar,
}

pub struct BatchService {
    next_id: AtomicU64,
    active: Mutex<Option<Arc<BatchSession>>>,
}

impl Default for BatchService {
    fn default() -> Self {
        Self::new()
    }
}

impl BatchService {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            active: Mutex::new(None),
        }
    }

    pub fn start_batch(
        &self,
        app: AppHandle,
        request: BatchRequest,
        log_path: Option<PathBuf>,
    ) -> Result<u64, PareError> {
        self.start_batch_with(Arc::new(TauriEmitter(app)), request, log_path)
    }

    fn start_batch_with(
        &self,
        emitter: Arc<dyn BatchEmitter>,
        request: BatchRequest,
        log_path: Option<PathBuf>,
    ) -> Result<u64, PareError> {
        let settings = request.settings.normalized();
        let output = PathBuf::from(request.output_dir.trim());
        if request.output_dir.trim().is_empty() {
            return Err(PareError::new(ErrorCode::OutputDirEmpty));
        }
        if output_nested_in_input(&output, &request.roots) {
            return Err(PareError::new(ErrorCode::OutputNestedInInput));
        }
        std::fs::create_dir_all(&output).map_err(|_| PareError::new(ErrorCode::PermissionDenied))?;

        let jobs: VecDeque<JobRequest> = request
            .jobs
            .into_iter()
            .filter(|j| j.kind != Kind::Other)
            .collect();
        if jobs.is_empty() {
            return Err(PareError::new(ErrorCode::NoProcessableJobs));
        }

        let mut active_slot = self.active.lock().expect("active");
        if let Some(current) = active_slot.as_ref() {
            let st = current.state.lock().expect("state");
            if !st.finished && !current.cancel.load(Ordering::Relaxed) {
                return Err(PareError::new(ErrorCode::BatchAlreadyRunning));
            }
        }

        let batch_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let workers = usize::from(settings.concurrency.max(1));
        let session = Arc::new(BatchSession {
            id: batch_id,
            cancel: Arc::new(AtomicBool::new(false)),
            settings,
            output_dir: output,
            log_path,
            state: Mutex::new(SessionState {
                jobs,
                removed: HashSet::new(),
                active: 0,
                finished: false,
            }),
            cv: Condvar::new(),
        });
        *active_slot = Some(session.clone());
        drop(active_slot);

        for _ in 0..workers {
            let emitter_clone = emitter.clone();
            let session_clone = session.clone();
            thread::spawn(move || worker_loop(emitter_clone, session_clone));
        }
        Ok(batch_id)
    }

    pub fn enqueue(&self, batch_id: u64, jobs: Vec<JobRequest>) -> Result<(), PareError> {
        let active = self.active.lock().expect("active").clone();
        let Some(session) = active else {
            return Err(PareError::new(ErrorCode::BatchNotRunning));
        };
        if session.id != batch_id || session.cancel.load(Ordering::Relaxed) {
            return Err(PareError::new(ErrorCode::BatchNotRunning));
        }
        let mut st = session.state.lock().expect("state");
        if st.finished {
            return Err(PareError::new(ErrorCode::BatchNotRunning));
        }
        for job in jobs {
            if job.kind != Kind::Other {
                st.jobs.push_back(job);
            }
        }
        session.cv.notify_all();
        Ok(())
    }

    pub fn cancel(&self, batch_id: Option<u64>) {
        let active = self.active.lock().expect("active").clone();
        let Some(session) = active else {
            return;
        };
        if let Some(target) = batch_id {
            if session.id != target {
                return;
            }
        }
        session.cancel.store(true, Ordering::Relaxed);
        let mut st = session.state.lock().expect("state");
        st.jobs.clear();
        session.cv.notify_all();
    }

    pub fn remove_waiting(&self, batch_id: u64, id: &str) {
        let active = self.active.lock().expect("active").clone();
        let Some(session) = active else {
            return;
        };
        if session.id != batch_id {
            return;
        }
        let mut st = session.state.lock().expect("state");
        st.removed.insert(id.to_string());
        st.jobs.retain(|job| job.id != id);
    }
}

fn worker_loop(emitter: Arc<dyn BatchEmitter>, session: Arc<BatchSession>) {
    let engines = EngineSet;
    loop {
        let job = {
            let mut st = session.state.lock().expect("state");
            loop {
                if session.cancel.load(Ordering::Relaxed) && st.jobs.is_empty() {
                    maybe_finish(emitter.as_ref(), &session, &mut st);
                    return;
                }
                if let Some(job) = st.jobs.pop_front() {
                    if st.removed.contains(&job.id) {
                        continue;
                    }
                    st.active += 1;
                    break job;
                }
                if st.active == 0 {
                    maybe_finish(emitter.as_ref(), &session, &mut st);
                    return;
                }
                st = session.cv.wait(st).expect("wait");
            }
        };

        emitter.emit_update(FileUpdate {
            batch_id: session.id,
            id: job.id.clone(),
            status: FileStatus::Running,
            output_bytes: None,
            output_width: None,
            output_height: None,
            delta_ratio: None,
            engine: None,
            warning_code: None,
            error: None,
            output_path: None,
            elapsed_ms: None,
        });

        let outcome = process_job(
            &engines,
            &job,
            &session.settings,
            &session.output_dir,
            &session.cancel,
        );

        if let Some(ref log) = session.log_path {
            let err_note = outcome
                .error
                .as_ref()
                .map(|e| format!("{:?}:{}", e.code, e.detail.clone().unwrap_or_default()))
                .unwrap_or_default();
            write_debug(
                Some(log.as_path()),
                &format!(
                    "[b{}] {} {:?} {}ms {}",
                    session.id, job.input_path, outcome.status, outcome.elapsed_ms, err_note
                ),
            );
        }

        emitter.emit_update(FileUpdate {
            batch_id: session.id,
            id: job.id,
            status: outcome.status,
            output_bytes: outcome.output_bytes,
            output_width: outcome.output_width,
            output_height: outcome.output_height,
            delta_ratio: outcome.delta_ratio,
            engine: outcome.engine,
            warning_code: outcome.warning_code,
            error: outcome.error,
            output_path: outcome.output_path,
            elapsed_ms: Some(outcome.elapsed_ms),
        });

        let mut st = session.state.lock().expect("state");
        st.active = st.active.saturating_sub(1);
        maybe_finish(emitter.as_ref(), &session, &mut st);
        session.cv.notify_all();
    }
}

fn maybe_finish(emitter: &dyn BatchEmitter, session: &BatchSession, st: &mut SessionState) {
    if st.finished {
        return;
    }
    if st.jobs.is_empty() && st.active == 0 {
        st.finished = true;
        emitter.emit_finished(BatchFinishedPayload {
            batch_id: session.id,
            cancelled: session.cancel.load(Ordering::Relaxed),
        });
        session.cv.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{OutputFormat, Preset};
    use crate::infra::fs_safe::TempDir;
    use std::time::{Duration, Instant};

    #[derive(Default)]
    struct Collector {
        updates: Mutex<Vec<FileUpdate>>,
        finished: Mutex<Vec<BatchFinishedPayload>>,
    }

    impl BatchEmitter for Collector {
        fn emit_update(&self, update: FileUpdate) {
            self.updates.lock().unwrap().push(update);
        }

        fn emit_finished(&self, payload: BatchFinishedPayload) {
            self.finished.lock().unwrap().push(payload);
        }
    }

    fn wait_for_finish(col: &Collector, batch_id: u64, timeout: Duration) -> BatchFinishedPayload {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if let Some(p) = col.finished.lock().unwrap().iter().find(|p| p.batch_id == batch_id).cloned() {
                return p;
            }
            thread::sleep(Duration::from_millis(15));
        }
        panic!("timed out waiting for batch {batch_id}");
    }

    fn png_job(id: &str, path: &std::path::Path, rel: &str) -> JobRequest {
        let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        JobRequest {
            id: id.to_string(),
            input_path: path.to_string_lossy().to_string(),
            relative_path: rel.to_string(),
            kind: Kind::Png,
            animated: false,
            has_alpha: false,
            width: Some(16),
            height: Some(16),
            input_bytes: bytes,
        }
    }

    #[test]
    fn validates_empty_output_nested_input_and_non_processable_jobs() {
        let dir = TempDir::new("batch-validate").unwrap();
        let src = dir.path().join("in");
        std::fs::create_dir_all(&src).unwrap();
        let svc = BatchService::new();
        let col = Arc::new(Collector::default());

        let empty_out = BatchRequest {
            jobs: vec![],
            settings: SettingsV2::default(),
            output_dir: "   ".to_string(),
            roots: vec![],
        };
        assert_eq!(svc.start_batch_with(col.clone(), empty_out, None).unwrap_err().code, ErrorCode::OutputDirEmpty);

        let nested = BatchRequest {
            jobs: vec![],
            settings: SettingsV2::default(),
            output_dir: src.join("sub").to_string_lossy().to_string(),
            roots: vec![src.to_string_lossy().to_string()],
        };
        assert_eq!(svc.start_batch_with(col.clone(), nested, None).unwrap_err().code, ErrorCode::OutputNestedInInput);

        let only_other = BatchRequest {
            jobs: vec![JobRequest {
                id: "other".to_string(),
                input_path: src.join("a.txt").to_string_lossy().to_string(),
                relative_path: "a.txt".to_string(),
                kind: Kind::Other,
                animated: false,
                has_alpha: false,
                width: None,
                height: None,
                input_bytes: 5,
            }],
            settings: SettingsV2::default(),
            output_dir: dir.path().join("out").to_string_lossy().to_string(),
            roots: vec![src.to_string_lossy().to_string()],
        };
        assert_eq!(svc.start_batch_with(col, only_other, None).unwrap_err().code, ErrorCode::NoProcessableJobs);
    }

    #[test]
    fn processes_concurrent_jobs_with_unicode_paths_and_emits_once() {
        let dir = TempDir::new("batch-run").unwrap();
        let src = dir.path().join("输入 图");
        let out = dir.path().join("输出 图");
        std::fs::create_dir_all(&src).unwrap();

        let p1 = src.join("图 一.png");
        let p2 = src.join("图 二.png");
        image::RgbImage::from_pixel(32, 32, image::Rgb([40, 120, 200])).save(&p1).unwrap();
        image::RgbImage::from_pixel(32, 32, image::Rgb([200, 90, 40])).save(&p2).unwrap();

        let mut settings = SettingsV2::default();
        settings.control_mode = crate::domain::settings::ControlMode::Pro;
        settings.output_format = OutputFormat::Original;
        settings.preset = Preset::Lossless;
        settings.concurrency = 2;

        let svc = BatchService::new();
        let col = Arc::new(Collector::default());
        let bid = svc
            .start_batch_with(
                col.clone(),
                BatchRequest {
                    jobs: vec![png_job("j1", &p1, "图 一.png"), png_job("j2", &p2, "图 二.png")],
                    settings,
                    output_dir: out.to_string_lossy().to_string(),
                    roots: vec![src.to_string_lossy().to_string()],
                },
                None,
            )
            .unwrap();

        let fin = wait_for_finish(&col, bid, Duration::from_secs(15));
        assert!(!fin.cancelled);
        assert_eq!(col.finished.lock().unwrap().len(), 1);
        let updates = col.updates.lock().unwrap();
        for jid in ["j1", "j2"] {
            assert!(updates.iter().any(|u| u.batch_id == bid && u.id == jid && u.status == FileStatus::Running));
            assert!(updates.iter().any(|u| u.batch_id == bid && u.id == jid && matches!(u.status, FileStatus::Done | FileStatus::Unchanged)));
        }
        assert!(out.join("图 一.png").is_file());
        assert!(out.join("图 二.png").is_file());
    }

    #[test]
    fn cancel_isolates_old_batch_from_immediate_restart_and_guards_enqueue() {
        let dir = TempDir::new("batch-cancel").unwrap();
        let src = dir.path().join("in");
        let out = dir.path().join("out");
        std::fs::create_dir_all(&src).unwrap();

        let mut jobs = Vec::new();
        for i in 0..8 {
            let p = src.join(format!("img-{i}.png"));
            image::RgbImage::from_pixel(24, 24, image::Rgb([i * 20, 80, 160])).save(&p).unwrap();
            jobs.push(png_job(&format!("b1-{i}"), &p, &format!("img-{i}.png")));
        }

        let mut settings = SettingsV2::default();
        settings.control_mode = crate::domain::settings::ControlMode::Pro;
        settings.output_format = OutputFormat::Original;
        settings.preset = Preset::Lossless;
        settings.concurrency = 1;

        let svc = BatchService::new();
        let col = Arc::new(Collector::default());
        let b1 = svc
            .start_batch_with(
                col.clone(),
                BatchRequest {
                    jobs: jobs.clone(),
                    settings: settings.clone(),
                    output_dir: out.to_string_lossy().to_string(),
                    roots: vec![src.to_string_lossy().to_string()],
                },
                None,
            )
            .unwrap();

        // Wrong batch_id enqueue must fail cleanly
        assert_eq!(svc.enqueue(b1 + 99, vec![]).unwrap_err().code, ErrorCode::BatchNotRunning);
        svc.remove_waiting(b1, "b1-7");
        svc.cancel(Some(b1));

        // Immediate restart must get a distinct batch id and finish uncancelled
        let b2 = svc
            .start_batch_with(
                col.clone(),
                BatchRequest {
                    jobs: vec![png_job("b2-0", &src.join("img-0.png"), "restart.png")],
                    settings,
                    output_dir: out.to_string_lossy().to_string(),
                    roots: vec![src.to_string_lossy().to_string()],
                },
                None,
            )
            .unwrap();
        assert!(b2 > b1);

        let f1 = wait_for_finish(&col, b1, Duration::from_secs(15));
        let f2 = wait_for_finish(&col, b2, Duration::from_secs(15));
        assert!(f1.cancelled);
        assert!(!f2.cancelled);
        // Enqueue after completion fails with BatchNotRunning
        assert_eq!(svc.enqueue(b2, vec![]).unwrap_err().code, ErrorCode::BatchNotRunning);
    }
}
