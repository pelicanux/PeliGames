use crate::protocol::{RpcError, TransferProgress as DownloadProgress};
use serde::Serialize;
use serde_json::Value;
use std::{
    future::Future,
    sync::{Arc, Mutex, MutexGuard},
};
use tokio::sync::Notify;

#[derive(Clone, Default, Serialize)]
pub struct Status {
    pub id: u64,
    pub done: bool,
    pub progress: Option<DownloadProgress>,
    pub result: Option<Value>,
    pub error: Option<String>,
    /// The action that stops the job, while it can be stopped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancel: Option<String>,
}

/// Tells how far a job is.
pub type Report = Arc<dyn Fn(DownloadProgress) + Send + Sync>;

#[derive(Default)]
struct Current {
    status: Status,
    /// Tells the running job that the person stopped it.
    stopped: Arc<Notify>,
}

/// One bounded operation per service; terminal results survive until the next start.
#[derive(Clone, Default)]
pub struct Jobs(Arc<Mutex<Current>>);

impl Jobs {
    fn current(&self) -> MutexGuard<'_, Current> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn start<F, Fut>(&self, runtime: &tokio::runtime::Runtime, work: F) -> Result<u64, RpcError>
    where
        F: FnOnce(Report) -> Fut,
        Fut: Future<Output = Result<Value, String>> + Send + 'static,
    {
        self.start_stoppable(runtime, "", |progress, _| work(progress))
    }

    /// Like `start`, for work with parts that the person can stop. `action` is the `id` that
    /// `native.action` receives to stop it, which answers with [`Jobs::stop`].
    pub fn start_stoppable<F, Fut>(
        &self,
        runtime: &tokio::runtime::Runtime,
        action: &str,
        work: F,
    ) -> Result<u64, RpcError>
    where
        F: FnOnce(Report, Stop) -> Fut,
        Fut: Future<Output = Result<Value, String>> + Send + 'static,
    {
        let mut current = self.current();
        if current.status.id != 0 && !current.status.done {
            return Err(error("An Add-on operation is already running"));
        }
        let id = current
            .status
            .id
            .checked_add(1)
            .ok_or_else(|| error("Restart the Add-on service"))?;
        *current = Current {
            status: Status {
                id,
                ..Default::default()
            },
            ..Default::default()
        };
        let stop = Stop {
            jobs: self.clone(),
            action: action.into(),
            stopped: current.stopped.clone(),
        };
        drop(current);
        let jobs = self.clone();
        let report = move |value| {
            let status = &mut jobs.current().status;
            if status.id == id && !status.done {
                status.progress = Some(value);
            }
        };
        let future = work(Arc::new(report), stop);
        let jobs = self.clone();
        runtime.spawn(async move {
            let result = tokio::spawn(future)
                .await
                .unwrap_or_else(|_| Err("Add-on operation failed".into()));
            let status = &mut jobs.current().status;
            if status.id != id {
                return;
            }
            status.done = true;
            status.cancel = None;
            match result {
                Ok(value) => status.result = Some(value),
                Err(message) => status.error = Some(message),
            }
        });
        Ok(id)
    }

    /// Stops the running job, if it is in a part that can be stopped. Returns whether it was.
    pub fn stop(&self) -> bool {
        let mut current = self.current();
        let accepted = current.status.cancel.take().is_some();
        if accepted {
            current.stopped.notify_one();
        }
        accepted
    }

    pub fn status(&self, id: u64) -> Result<Status, RpcError> {
        let status = &self.current().status;
        if id == 0 || status.id != id {
            return Err(error("Add-on operation is no longer available"));
        }
        Ok(status.clone())
    }

    pub fn idle(&self) -> Result<(), RpcError> {
        let status = &self.current().status;
        if status.id != 0 && !status.done {
            return Err(error("Wait for the current Add-on operation"));
        }
        Ok(())
    }
}

/// Tells which parts of a job can be stopped.
pub struct Stop {
    jobs: Jobs,
    action: String,
    stopped: Arc<Notify>,
}

impl Stop {
    /// Does `work` offering to stop it, and returns `None` if the person did. `work` is then
    /// dropped where it was waiting: use this only for work that can be left at any point, such
    /// as a download to memory or to a temporary file, and not to replace files in use.
    pub async fn during<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        self.jobs.current().status.cancel = Some(self.action.clone());
        let output = tokio::select! {
            biased;
            () = self.stopped.notified() => None,
            output = work => Some(output),
        };
        // An accepted request counts even when the work ended at the same time.
        self.jobs.current().status.cancel.take().and(output)
    }
}

fn error(message: impl Into<String>) -> RpcError {
    RpcError {
        code: -32000,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    fn terminal(jobs: &Jobs, id: u64) -> Status {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let status = jobs.status(id).unwrap();
            if status.done {
                return status;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
    }
    #[test]
    fn operations_are_bounded_and_terminal_failures_do_not_block_the_next_job() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap();
        let jobs = Jobs::default();
        let (send, receive) = tokio::sync::oneshot::channel::<()>();
        let first = jobs
            .start(&runtime, move |progress| async move {
                progress(DownloadProgress {
                    phase: "downloading",
                    downloaded: 3,
                    total: Some(10),
                });
                let _ = receive.await;
                Err("Fixture download failed".into())
            })
            .unwrap();
        assert!(jobs.start(&runtime, |_| async { Ok(Value::Null) }).is_err());
        assert!(jobs.idle().is_err());
        send.send(()).unwrap();
        let done = terminal(&jobs, first);
        assert_eq!(done.error.as_deref(), Some("Fixture download failed"));
        assert_eq!(done.progress.unwrap().downloaded, 3);
        jobs.idle().unwrap();
        let second = jobs
            .start(&runtime, |_| async { Ok(Value::String("complete".into())) })
            .unwrap();
        assert!(jobs.status(first).is_err());
        assert_eq!(
            terminal(&jobs, second).result,
            Some(Value::String("complete".into()))
        );
        let panic = jobs
            .start(&runtime, |_| async { panic!("fixture task failure") })
            .unwrap();
        assert!(terminal(&jobs, panic).error.is_some());
        jobs.idle().unwrap();
    }

    #[test]
    fn only_a_part_that_can_be_left_is_stopped() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap();
        let jobs = Jobs::default();
        let offered = |id| {
            let deadline = Instant::now() + Duration::from_secs(2);
            while jobs.status(id).unwrap().cancel.is_none() {
                assert!(Instant::now() < deadline);
                std::thread::yield_now();
            }
        };
        assert!(!jobs.stop());
        let id = jobs
            .start_stoppable(&runtime, "tool.cancel", |_, stop| async move {
                let left = stop.during(std::future::pending::<()>()).await;
                Ok(Value::Bool(left.is_none()))
            })
            .unwrap();
        offered(id);
        let status = serde_json::to_value(jobs.status(id).unwrap()).unwrap();
        assert_eq!(status["cancel"], "tool.cancel");
        assert!(jobs.stop());
        assert!(!jobs.stop(), "one request is enough");
        assert_eq!(terminal(&jobs, id).result, Some(Value::Bool(true)));

        // After that part, and in jobs that do not offer it, there is nothing to stop.
        let (send, receive) = tokio::sync::oneshot::channel::<()>();
        let (reached, wait) = std::sync::mpsc::channel();
        let id = jobs
            .start_stoppable(&runtime, "tool.cancel", |_, stop| async move {
                let kept = stop.during(async { 7 }).await;
                reached.send(()).unwrap();
                let _ = receive.await;
                Ok(serde_json::json!(kept))
            })
            .unwrap();
        wait.recv().unwrap();
        assert!(!jobs.stop());
        let status = serde_json::to_value(jobs.status(id).unwrap()).unwrap();
        assert!(status.get("cancel").is_none());
        send.send(()).unwrap();
        assert_eq!(terminal(&jobs, id).result, Some(serde_json::json!(7)));
    }
}
