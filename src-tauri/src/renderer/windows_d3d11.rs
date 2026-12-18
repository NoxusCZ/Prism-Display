use super::*;
pub fn view(window: &tauri::WebviewWindow) -> ResultOf<*mut c_void> {
    window
        .hwnd()
        .map(|h| h.0)
        .map_err(|e| crate::error::Error::Message(e.to_string()))
}
