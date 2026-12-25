//! Outro processo, já aberto.

use super::calls;
use std::{io, os::windows::io::OwnedHandle};

pub(crate) fn id(process: &OwnedHandle) -> io::Result<u32> {
    calls::process_id(process)
}

pub(crate) fn is_running(process: &OwnedHandle) -> bool {
    calls::is_running(process)
}
