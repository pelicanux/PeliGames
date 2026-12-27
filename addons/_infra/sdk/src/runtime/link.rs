//! Hands one external link to the add-on that registered it, without interpreting the link.
use super::{selection::Selection, transport, Error, ErrorKind, Result};
use crate::registry::Store;
use std::{process::Stdio, time::Duration};

/// Runs the verified service with the link as its only argument and waits for it to finish.
/// The service forwards the link to its running instance or keeps it until the next one.
pub async fn open_link(
    store: Store,
    id: &str,
    link: &str,
    host: &str,
    platform: &str,
    limit: Duration,
) -> Result<()> {
    let state = store.read().map_err(Error::verification)?;
    let selection = Selection::read(&state, id, host, platform)?;
    let verified = selection.verify(store, host.into(), platform.into()).await?;
    let mut command = transport::command(&verified, None);
    command
        .arg(link)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = transport::start(&mut command).await?;
    // Dropping the child after the limit also ends it.
    match tokio::time::timeout(limit, child.wait()).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(_) => Err(Error::new(ErrorKind::Remote, "The add-on refused the link")),
        Err(_) => Err(Error::new(ErrorKind::Timeout, "The add-on did not take the link in time")),
    }
}
