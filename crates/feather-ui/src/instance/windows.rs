use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE},
};

pub(super) struct Signal(OwnedHandle);

impl Signal {
    pub fn claim(build_id: &str) -> io::Result<Option<Self>> {
        // The event is session-local and auto-resets on each successful wait.
        let name: Vec<_> = format!("Local\\Feather.Activate.{build_id}\0")
            .encode_utf16()
            .collect();
        // SAFETY: name is NUL-terminated. The returned handle belongs to us.
        let raw = unsafe { CreateEventW(ptr::null(), 0, 0, name.as_ptr()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: read the creation result before calling any other Win32 API.
        let existing = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        // SAFETY: the non-null event handle is closed exactly once by OwnedHandle.
        let event = unsafe { OwnedHandle::from_raw_handle(raw) };
        if existing {
            // SAFETY: event remains owned for this call.
            if unsafe { SetEvent(event.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            return Ok(None);
        }
        Ok(Some(Self(event)))
    }

    pub fn wait(&self) -> io::Result<()> {
        // SAFETY: the event is live throughout the wait and has a single waiter.
        if unsafe { WaitForSingleObject(self.0.as_raw_handle(), INFINITE) } == WAIT_OBJECT_0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

#[cfg(test)]
#[test]
fn event_is_scoped_by_build_id_and_released_on_exit() {
    let build_id = uuid::Uuid::new_v4().to_string();
    let first = Signal::claim(&build_id).unwrap().unwrap();
    let _other = Signal::claim(&format!("{build_id}-dev")).unwrap().unwrap();
    assert!(Signal::claim(&build_id).unwrap().is_none());
    // SAFETY: the event is still owned by first. Bound the wait in tests.
    assert_eq!(
        unsafe { WaitForSingleObject(first.0.as_raw_handle(), 1000) },
        WAIT_OBJECT_0
    );
    drop(first);
    assert!(Signal::claim(&build_id).unwrap().is_some());
}
