use std::num::NonZeroIsize;

use raw_window_handle as rwh;

/// A minimal, cloneable copy of the Win32 window handles needed by wgpu to
/// create a surface.  Mirrors the `RawWindow` pattern used in `gpui_linux`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RawWindow {
    pub hwnd: isize,
    pub hinstance: isize,
}

// Safety: `RawWindow` holds raw integer copies of Win32 HWND / HINSTANCE
// values.  These integers are valid for the lifetime of the native window and
// are used only for passing to wgpu for surface creation, which requires
// Send + Sync on the window type.
unsafe impl Send for RawWindow {}
unsafe impl Sync for RawWindow {}

impl rwh::HasWindowHandle for RawWindow {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        let Some(non_zero) = NonZeroIsize::new(self.hwnd) else {
            log::error!("RawWindow.hwnd is zero when getting window handle.");
            return Err(rwh::HandleError::Unavailable);
        };
        let mut handle = rwh::Win32WindowHandle::new(non_zero);
        handle.hinstance = NonZeroIsize::new(self.hinstance);
        Ok(unsafe { rwh::WindowHandle::borrow_raw(handle.into()) })
    }
}

impl rwh::HasDisplayHandle for RawWindow {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        Ok(rwh::DisplayHandle::windows())
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use raw_window_handle::RawWindowHandle;

    #[test]
    fn raw_window_handle_carries_hwnd_and_hinstance() {
        let raw = RawWindow {
            hwnd: 0x1234,
            hinstance: 0x9abc,
        };
        let handle = raw.window_handle().expect("window handle should be available");
        match handle.as_raw() {
            RawWindowHandle::Win32(w) => {
                assert_eq!(w.hwnd.get(), 0x1234);
                assert_eq!(w.hinstance.map(|i| i.get()), Some(0x9abc));
            }
            other => panic!("expected Win32 handle, got {other:?}"),
        }
    }
}
