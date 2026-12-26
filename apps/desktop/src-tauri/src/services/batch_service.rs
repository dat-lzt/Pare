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
            let app_clone = app.clone();
            let session_clone = session.clone();
            thread::spawn(move || worker_loop(app_clone, session_clone));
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

fn worker_loop(app: AppHandle, session: Arc<BatchSession>) {
    let engines = EngineSet;
    loop {
        let job = {
            let mut st = session.state.lock().expect("state");
            loop {
                if session.cancel.load(Ordering::Relaxed) && st.jobs.is_empty() {
                    maybe_finish(&app, &session, &mut st);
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
                    maybe_finish(&app, &session, &mut st);
                    return;
                }
                st = session.cv.wait(st).expect("wait");
            }
        };

        let _ = app.emit(
            "file-updated",
            FileUpdate {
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
            },
        );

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

        let _ = app.emit(
            "file-updated",
            FileUpdate {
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
            },
        );

        let mut st = session.state.lock().expect("state");
        st.active = st.active.saturating_sub(1);
        maybe_finish(&app, &session, &mut st);
        session.cv.notify_all();
    }
}

fn maybe_finish(app: &AppHandle, session: &BatchSession, st: &mut SessionState) {
    if st.finished {
        return;
    }
    if st.jobs.is_empty() && st.active == 0 {
        st.finished = true;
        let _ = app.emit(
            "batch-finished",
            BatchFinishedPayload {
                batch_id: session.id,
                cancelled: session.cancel.load(Ordering::Relaxed),
            },
        );
        session.cv.notify_all();
    }
}
