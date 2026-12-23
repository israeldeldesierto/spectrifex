//! Says when the default output of the computer is another one: headphones
//! plugged in, a speaker unplugged, a choice in the settings.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use spectrifex_domain::log_warn;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{PCWSTR, implement};

use crate::win::Event;

/// What Windows calls, on a thread of its own.
#[implement(IMMNotificationClient)]
struct Listener {
    changed: Arc<AtomicBool>,
    bell: Arc<Event>,
}

/// Whether a change of default is that of the output the player uses.
fn is_ours(flow: EDataFlow, role: ERole) -> bool {
    flow == eRender && role == eConsole
}

impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        if is_ours(flow, role) {
            self.changed.store(true, Ordering::SeqCst);
            self.bell.set();
        }
        Ok(())
    }

    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

pub struct DeviceWatch {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
    changed: Arc<AtomicBool>,
}

impl DeviceWatch {
    /// Rings `bell` on each change. COM must be initialized on this thread and
    /// outlive the value.
    pub fn new(bell: Arc<Event>) -> Result<Self, String> {
        // SAFETY: COM is initialized on this thread by the caller.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                .map_err(|e| format!("audio, sin enumerador: {e}"))?;
        let changed = Arc::new(AtomicBool::new(false));
        let client: IMMNotificationClient = Listener {
            changed: Arc::clone(&changed),
            bell,
        }
        .into();
        // SAFETY: a live enumerator and a client that lives until it is taken
        // back in `Drop`.
        unsafe { enumerator.RegisterEndpointNotificationCallback(&client) }
            .map_err(|e| format!("audio, sin avisos de dispositivo: {e}"))?;
        Ok(Self {
            enumerator,
            client,
            changed,
        })
    }

    /// Whether it changed since the last time this was asked.
    pub fn take(&self) -> bool {
        self.changed.swap(false, Ordering::SeqCst)
    }
}

impl Drop for DeviceWatch {
    fn drop(&mut self) {
        // SAFETY: registered above with this enumerator.
        let done = unsafe {
            self.enumerator
                .UnregisterEndpointNotificationCallback(&self.client)
        };
        if let Err(error) = done {
            log_warn!("audio: the device notices did not stop: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Media::Audio::{eCapture, eCommunications};

    use super::*;

    #[test]
    fn only_the_output_for_everything_counts() {
        assert!(is_ours(eRender, eConsole));
        assert!(!is_ours(eCapture, eConsole));
        assert!(!is_ours(eRender, eCommunications));
    }
}
