//! Keeps the screen on while something plays, with a power request: unlike a
//! thread state, `powercfg /requests` names it and says why.

use spectrifex_domain::log_warn;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Power::{
    PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired, PowerSetRequest,
};
use windows::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
use windows::Win32::System::Threading::{
    POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
};
use windows::core::{PWSTR, w};

/// A request that the screen stays on, set or not. Dropping it lets go.
pub struct DisplayAwake {
    request: HANDLE,
    on: bool,
}

impl DisplayAwake {
    pub fn new() -> Result<Self, String> {
        let reason = w!("Reproduciendo un vídeo");
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: PWSTR(reason.as_ptr().cast_mut()),
            },
        };
        // SAFETY: the context and its constant text live through the call,
        // which copies them and writes to neither.
        let request = unsafe { PowerCreateRequest(&context) }
            .map_err(|e| format!("PowerCreateRequest: {e}"))?;
        Ok(Self { request, on: false })
    }

    /// Idempotent.
    pub fn set(&mut self, on: bool) {
        if on == self.on {
            return;
        }
        let request = self.request;
        let change = on.then_some(PowerSetRequest as unsafe fn(_, _) -> _);
        let change = change.unwrap_or(PowerClearRequest);
        // SAFETY: a request made above and not yet closed.
        let done = unsafe { change(request, PowerRequestDisplayRequired) };
        if let Err(error) = done {
            return log_warn!("the screen could not be kept on: {error}");
        }
        self.on = on;
    }
}

impl Drop for DisplayAwake {
    fn drop(&mut self) {
        self.set(false);
        // SAFETY: the handle is this value's own and is not used again.
        if let Err(error) = unsafe { CloseHandle(self.request) } {
            log_warn!("the power request did not close: {error}");
        }
    }
}
