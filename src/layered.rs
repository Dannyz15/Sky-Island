//! Showing the notch's picture on Windows. The place of the window, its size and its picture are handed over in one call, so
//! they change in the same frame on the screen. Moving the window and then painting it cannot do that: Windows shows the old
//! picture at the new place for a frame, and while the notch opens everything on it jumps to the left.

use tiny_skia::Pixmap;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOREDRAW, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ULW_ALPHA,
    UpdateLayeredWindow, WS_EX_LAYERED,
};

/// A picture in memory that Windows can take the window's picture from. It is kept from frame to frame, and only made anew
/// when the window needs a bigger one.
pub(crate) struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u32,
    size: (i32, i32),
}

impl Canvas {
    fn new(w: i32, h: i32) -> Option<Self> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            // Negative: the first row is the top one.
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        // SAFETY: the bitmap is made with a valid header, and what is made is released in `drop` (or here, when a part fails).
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) if !bits.is_null() => bitmap,
                _ => {
                    let _ = DeleteDC(dc);
                    return None;
                }
            };
            let before = SelectObject(dc, bitmap.into());
            Some(Self { dc, bitmap, before, bits: bits.cast(), size: (w, h) })
        }
    }

    /// Show `picture` in the window `hwnd`, with its top left corner at `at` on the screen (where it is now if `None`). Says
    /// whether Windows took it.
    pub(crate) fn show(kept: &mut Option<Self>, hwnd: isize, picture: &Pixmap, at: Option<(i32, i32)>) -> bool {
        let (w, h) = (picture.width() as i32, picture.height() as i32);
        if kept.as_ref().is_none_or(|c| c.size.0 < w || c.size.1 < h) {
            let old = kept.as_ref().map_or((0, 0), |c| c.size);
            *kept = Self::new(w.max(old.0), h.max(old.1));
        }
        let Some(canvas) = kept else { return false };
        // SAFETY: the bitmap has `size.0 * size.1` pixels of four bytes, and nothing else uses them while this runs.
        let pixels = unsafe { std::slice::from_raw_parts_mut(canvas.bits, (canvas.size.0 * canvas.size.1) as usize) };
        for (to, from) in pixels.chunks_exact_mut(canvas.size.0 as usize).zip(picture.pixels().chunks_exact(w as usize)) {
            for (dst, src) in to.iter_mut().zip(from) {
                *dst = packed(src.red(), src.green(), src.blue(), src.alpha());
            }
        }
        let hwnd = HWND(hwnd as *mut _);
        let place = at.map(|(x, y)| POINT { x, y });
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        // SAFETY: the handle is this app's own live window, and everything pointed to lives until the call returns.
        unsafe {
            // The window library sets the styles anew when the window is shown or hidden, which drops this one.
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            if style as u32 & WS_EX_LAYERED.0 == 0 {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
            }
            let mut now = RECT::default();
            let _ = GetWindowRect(hwnd, &mut now);
            let now = (now.right - now.left, now.bottom - now.top);
            // The window does not take its size from the picture. It gets room for it before, and gives up what is too much
            // after: neither shows, because the picture on the screen only changes with the picture itself.
            resize(hwnd, now, (now.0.max(w), now.1.max(h)));
            let place = place.as_ref().map(std::ptr::from_ref);
            let shown =
                UpdateLayeredWindow(hwnd, None, place, Some(&SIZE { cx: w, cy: h }), Some(canvas.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok();
            resize(hwnd, (now.0.max(w), now.1.max(h)), (w, h));
            shown
        }
    }
}

/// Give the window `hwnd` the size `to`, if it has another one now, where it is.
fn resize(hwnd: HWND, from: (i32, i32), to: (i32, i32)) {
    if from != to {
        // SAFETY: the handle is this app's own live window.
        let _ = unsafe { SetWindowPos(hwnd, None, 0, 0, to.0, to.1, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOREDRAW) };
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: these were made in `new` and are released once, the bitmap after it is taken out of the context.
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// A pixel the way Windows wants it. Clicks and drops fall through pixels that are not there at all, so an empty one gets the
/// least there is, which cannot be seen: the whole window keeps answering to the mouse.
fn packed(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_be_bytes([a.max(1), r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pixel_keeps_its_colour_and_an_empty_one_still_answers_to_the_mouse() {
        assert_eq!(packed(0x11, 0x22, 0x33, 0xFF), 0xFF11_2233);
        assert_eq!(packed(0, 0, 0, 0), 0x0100_0000);
    }

    #[test]
    fn the_kept_picture_only_grows() {
        let mut kept = Canvas::new(40, 10);
        assert!(kept.is_some());
        // No window: Windows does not take the picture, but the canvas is made big enough for both sizes.
        assert!(!Canvas::show(&mut kept, 0, &Pixmap::new(20, 30).unwrap(), None));
        assert_eq!(kept.map(|c| c.size), Some((40, 30)));
    }
}
