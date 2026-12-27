//! The bitmap the clock is drawn into, and getting it on screen.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    context: HDC,
    bitmap: HBITMAP,
    bits: *mut u32,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        unsafe {
            let context = CreateCompatibleDC(null_mut());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // negative means the first row is at the top
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(context, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bits.is_null(), "couldn't create the clock's bitmap");
            SelectObject(context, bitmap);
            Self {
                width,
                height,
                context,
                bitmap,
                bits: bits.cast(),
            }
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        // Safe because the bitmap is this size and lives as long as the canvas.
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.width * self.height) }
    }

    /// For a transparent window: hands the bitmap to Windows, which keeps its own copy, moving and
    /// resizing the window to fit.
    pub fn show(&self, window: HWND, position: Option<POINT>) {
        let size = SIZE {
            cx: self.width as i32,
            cy: self.height as i32,
        };
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let position = position
            .as_ref()
            .map_or(null(), |position| position as *const POINT);
        unsafe {
            GdiFlush();
            UpdateLayeredWindow(
                window,
                null_mut(),
                position,
                &size,
                self.context,
                &origin,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }

    /// For a window with a backdrop: a plain copy, which keeps the transparency for Windows to fill in.
    pub fn paint(&self, window: HWND) {
        let (width, height) = (self.width as i32, self.height as i32);
        unsafe {
            let mut paint = zeroed();
            let target = BeginPaint(window, &mut paint);
            GdiFlush();
            BitBlt(target, 0, 0, width, height, self.context, 0, 0, SRCCOPY);
            EndPaint(window, &paint);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.context);
            DeleteObject(self.bitmap);
        }
    }
}
