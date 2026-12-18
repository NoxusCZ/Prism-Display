use super::*;
pub fn view(window: &tauri::WebviewWindow) -> ResultOf<*mut c_void> {
    window
        .ns_view()
        .map_err(|e| crate::error::Error::Message(e.to_string()))
}
