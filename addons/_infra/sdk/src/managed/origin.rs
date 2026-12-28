//! Where an add-on downloads from. The tests of the add-on put a [`Shelf`] in its place.
use std::{
    future::{poll_fn, Future},
    pin::Pin,
    sync::{Arc, Mutex},
    task::Poll,
};

pub struct File {
    pub content: Vec<u8>,
    /// The SHA-256 that came with the answer, when the origin sends it.
    pub sha256: Option<String>,
}

pub type Answer = Pin<Box<dyn Future<Output = Result<File, String>> + Send>>;
/// Receives how many bytes have arrived and, when the origin says it, how many there are.
pub type Arrived = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;

pub trait Origin: Send + Sync {
    /// Refuses more than `limit` bytes. Dropping the answer stops it.
    fn get(&self, url: &str, limit: u64, arrived: Arrived) -> Answer;
}

/// Gets files that only work together, at the same time and with one progress for all of them:
/// the total is known when the origin has said the size of each one. `limit` is for each file.
/// The first failure stops the others.
pub async fn get_all(
    origin: &dyn Origin,
    urls: &[&str],
    limit: u64,
    arrived: Arrived,
) -> Result<Vec<File>, String> {
    let sizes = Arc::new(Mutex::new(vec![(0, None); urls.len()]));
    let mut files: Vec<_> = urls.iter().map(|_| None).collect();
    let mut answers: Vec<_> = urls
        .iter()
        .enumerate()
        .map(|(index, url)| {
            let (sizes, arrived) = (sizes.clone(), arrived.clone());
            let one: Arrived = Arc::new(move |size, total| {
                let mut sizes = sizes.lock().unwrap_or_else(|error| error.into_inner());
                sizes[index] = (size, total);
                let downloaded = sizes.iter().map(|(size, _)| size).sum();
                arrived(downloaded, sizes.iter().map(|(_, total)| *total).sum());
            });
            origin.get(url, limit, one)
        })
        .collect();
    poll_fn(|context| {
        for (answer, file) in answers.iter_mut().zip(&mut files) {
            if file.is_none() {
                if let Poll::Ready(arrived) = answer.as_mut().poll(context) {
                    *file = Some(arrived?);
                }
            }
        }
        if files.iter().all(Option::is_some) {
            Poll::Ready(Ok::<_, String>(()))
        } else {
            Poll::Pending
        }
    })
    .await?;
    Ok(files.into_iter().flatten().collect())
}

#[cfg(feature = "origin-fixture")]
pub use shelf::Shelf;

#[cfg(feature = "origin-fixture")]
mod shelf {
    use super::*;
    use std::{
        collections::BTreeMap,
        sync::{Mutex, MutexGuard},
    };
    use tokio::sync::watch;

    /// An origin without a network, with the files that a test puts there.
    pub struct Shelf {
        files: Mutex<BTreeMap<String, Vec<u8>>>,
        sums: Mutex<BTreeMap<String, String>>,
        asked: Mutex<Vec<String>>,
        held: watch::Sender<bool>,
    }

    impl Default for Shelf {
        fn default() -> Self {
            Self {
                files: Mutex::default(),
                sums: Mutex::default(),
                asked: Mutex::default(),
                held: watch::Sender::new(false),
            }
        }
    }

    fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
        value.lock().unwrap_or_else(|error| error.into_inner())
    }

    impl Shelf {
        pub fn put(&self, url: &str, content: impl Into<Vec<u8>>) {
            lock(&self.files).insert(url.into(), content.into());
        }

        /// The SHA-256 that comes with the file of this address.
        pub fn sum(&self, url: &str, sha256: impl Into<String>) {
            lock(&self.sums).insert(url.into(), sha256.into());
        }

        /// From now on nothing answers.
        pub fn clear(&self) {
            lock(&self.files).clear();
        }

        /// While `held`, only half of each file arrives.
        pub fn hold(&self, held: bool) {
            self.held.send_replace(held);
        }

        /// How many times something was asked from an address that contains `part`.
        pub fn asked(&self, part: &str) -> usize {
            let asked = lock(&self.asked);
            asked.iter().filter(|url| url.contains(part)).count()
        }
    }

    impl Origin for Shelf {
        fn get(&self, url: &str, limit: u64, arrived: Arrived) -> Answer {
            lock(&self.asked).push(url.into());
            let content = lock(&self.files).get(url).cloned();
            let sha256 = lock(&self.sums).get(url).cloned();
            let mut held = self.held.subscribe();
            Box::pin(async move {
                let content = content.ok_or("error sending request: no route")?;
                let total = content.len() as u64;
                if total > limit {
                    return Err("larger than the size limit".into());
                }
                arrived(total / 2, Some(total));
                let _ = held.wait_for(|held| !held).await;
                arrived(total, Some(total));
                Ok(File { content, sha256 })
            })
        }
    }
}

#[cfg(all(test, feature = "origin-fixture"))]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    };

    #[tokio::test]
    async fn a_shelf_answers_with_what_the_test_put_there() {
        let shelf = Shelf::default();
        let silent: Arrived = Arc::new(|_, _| {});
        assert!(shelf.get("a/file", 8, silent.clone()).await.is_err());
        shelf.put("a/file", "content");
        assert!(shelf.get("a/file", 3, silent).await.is_err());

        let arrived = Arc::new(Mutex::new(Vec::new()));
        let seen = arrived.clone();
        let progress: Arrived =
            Arc::new(move |size, total| seen.lock().unwrap().push((size, total)));
        let file = shelf.get("a/file", 8, progress).await.unwrap();
        assert_eq!(file.content, b"content");
        assert_eq!(*arrived.lock().unwrap(), [(3, Some(7)), (7, Some(7))]);
        assert_eq!((shelf.asked("file"), shelf.asked("other")), (3, 0));

        shelf.hold(true);
        let size = Arc::new(AtomicU64::new(0));
        let seen = size.clone();
        let progress: Arrived = Arc::new(move |size, _| seen.store(size, Ordering::Relaxed));
        let waiting = tokio::spawn(shelf.get("a/file", 8, progress));
        while size.load(Ordering::Relaxed) == 0 {
            tokio::task::yield_now().await;
        }
        assert!(!waiting.is_finished());
        shelf.hold(false);
        assert_eq!(waiting.await.unwrap().unwrap().content.len(), 7);
    }

    #[tokio::test]
    async fn files_that_go_together_have_one_progress_that_never_goes_back() {
        let shelf = Shelf::default();
        shelf.put("a", "1234");
        shelf.put("b", "123456");
        shelf.sum("b", "sum");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let steps = seen.clone();
        let progress: Arrived =
            Arc::new(move |size, total| steps.lock().unwrap().push((size, total)));
        let files = get_all(&shelf, &["a", "b"], 8, progress.clone()).await;
        let files = files.unwrap();
        assert_eq!(files[0].content, b"1234");
        assert_eq!(files[1].content, b"123456");
        assert_eq!(files[1].sha256.as_deref(), Some("sum"));
        let steps = seen.lock().unwrap().clone();
        // Without the size of every file there is no percentage.
        assert_eq!(steps[0], (2, None));
        assert!(steps.windows(2).all(|pair| pair[0].0 <= pair[1].0));
        assert_eq!(steps.last(), Some(&(10, Some(10))));
        assert!(get_all(&shelf, &["a", "c"], 8, progress).await.is_err());
    }
}
