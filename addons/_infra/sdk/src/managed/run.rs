//! Running an operation as a job that the card follows and the person can stop.
use super::{Activity, Operation};
use crate::{
    jobs::{Jobs, Report},
    protocol::RpcError,
};
use serde_json::{json, Value};
use std::future::Future;

impl Activity {
    /// Starts `arrive`, which the person can stop, and then `keep`, which they cannot: replace
    /// files only there. The card of each one of `components` shows it. Both give the reason of
    /// a failure in the language of the person.
    ///
    /// Returns the answer to `native.action`. The job is stopped by [`Operation::Cancel`] of the
    /// first component, which has to call [`Jobs::stop`].
    pub fn start<T, A, K>(
        &self,
        (jobs, runtime): (&Jobs, &tokio::runtime::Runtime),
        components: &[&str],
        operation: Operation,
        arrive: impl FnOnce(Report) -> A,
        keep: impl FnOnce(T, Report) -> K + Send + 'static,
    ) -> Result<Value, RpcError>
    where
        T: Send + 'static,
        A: Future<Output = Result<T, String>> + Send + 'static,
        K: Future<Output = Result<(), String>> + Send + 'static,
    {
        jobs.idle()?;
        let cancel = Operation::Cancel.id(components.first().copied().unwrap_or_default());
        let work = self.begin(components, operation);
        let job = jobs.start_stoppable(runtime, &cancel, |report, stop| {
            let arriving = arrive(report.clone());
            async move {
                let result = match stop.during(arriving).await {
                    None => {
                        work.cancel();
                        return Ok(Value::Null);
                    }
                    Some(Ok(arrived)) => keep(arrived, report).await,
                    Some(Err(reason)) => Err(reason),
                };
                work.finish(result.clone());
                result.map(|()| Value::Null)
            }
        })?;
        Ok(json!({"job": job, "refresh": true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const TOOL: &str = "management.tool";

    fn ended(jobs: &Jobs, answer: &Value) -> Option<String> {
        let id = answer["job"].as_u64().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let status = jobs.status(id).unwrap();
            if status.done {
                return status.error;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn the_card_follows_a_job_until_it_ends_fails_or_is_stopped() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let (jobs, activity) = (Jobs::default(), Activity::default());
        let start = |arrives: Result<u8, String>, waits: bool| {
            let arrive = move |_| async move {
                if waits {
                    std::future::pending::<()>().await;
                }
                arrives
            };
            let keep = |number, _| async move {
                let kept = number == 1;
                kept.then_some(()).ok_or_else(|| "not kept".into())
            };
            let download = Operation::Download;
            activity.start((&jobs, &runtime), &[TOOL], download, arrive, keep)
        };
        let answer = start(Ok(1), false).unwrap();
        assert_eq!(answer["refresh"], true);
        assert_eq!(ended(&jobs, &answer), None);
        assert_eq!(activity.status(TOOL).finished, Some(Operation::Download));

        for (arrives, reason) in [(Ok(2), "not kept"), (Err("no answer".into()), "no answer")] {
            let answer = start(arrives, false).unwrap();
            assert_eq!(ended(&jobs, &answer).as_deref(), Some(reason));
            assert_eq!(activity.status(TOOL).failed.unwrap().1, reason);
        }

        let answer = start(Ok(1), true).unwrap();
        assert_eq!(activity.status(TOOL).working, Some(Operation::Download));
        // Another request does not touch what is running.
        assert!(start(Ok(1), false).is_err());
        assert!(activity.running());
        let id = answer["job"].as_u64().unwrap();
        while jobs.status(id).unwrap().cancel.is_none() {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(
            jobs.status(id).unwrap().cancel.unwrap(),
            "management.tool.cancel"
        );
        assert!(jobs.stop());
        assert_eq!(ended(&jobs, &answer), None);
        assert_eq!(activity.status(TOOL).cancelled, Some(Operation::Download));
        assert!(!activity.running());
    }
}
