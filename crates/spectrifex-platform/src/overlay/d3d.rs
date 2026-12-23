//! What every call to Direct3D of this module does with its answer.

pub fn failed(call: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |error| format!("tarjeta, {call}: {error}")
}

/// What a call that went well was to give.
pub fn created<T>(object: Option<T>) -> Result<T, String> {
    object.ok_or_else(|| "Direct3D no dio el objeto".into())
}
