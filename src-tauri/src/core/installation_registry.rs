//! Compatibility adapter; metadata storage belongs to the shared Rust core.
use super::InstallationRecord;
use std::path::Path;
pub(super) fn read(index:&Path,directory:&Path)->Result<Option<InstallationRecord>,String>{peligames_core::installation_registry::read(index,directory)}
pub(super) fn peek(index:&Path,directory:&Path)->Result<Option<InstallationRecord>,String>{peligames_core::installation_registry::peek(index,directory)}
pub(super) fn store(index:&Path,record:&InstallationRecord)->Result<(),String>{peligames_core::installation_registry::store(index,record)}
pub(super) fn forget(index:&Path,directory:&Path)->Result<(),String>{peligames_core::installation_registry::forget(index,directory)}
