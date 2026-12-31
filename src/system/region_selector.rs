/// Screen rectangle in physical virtual-screen pixels.
#[derive(Debug, Clone, Copy)]
pub struct CaptureRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Shows a fullscreen translucent region-selection overlay.
/// Returns `Some(CaptureRegion)` on mouse release, or `None` if cancelled (ESC / right-click / tiny drag).
#[cfg(target_os = "windows")]
pub fn select_screen_region() -> Option<CaptureRegion> {
    use std::cell::RefCell;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen,
        CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
        Rectangle, SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_NOCLIP, DT_SINGLELINE,
        DT_VCENTER, HGDIOBJ, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetSystemMetrics, LoadCursorW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
        SetLayeredWindowAttributes, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW,
        IDC_CROSS, LWA_ALPHA, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SW_SHOW, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
    };

    #[derive(Default)]
    struct OverlayState {
        virt_x: i32,
        virt_y: i32,
        virt_w: i32,
        virt_h: i32,
        dragging: bool,
        start_x: i32,
        start_y: i32,
        cur_x: i32,
        cur_y: i32,
        result: Option<CaptureRegion>,
    }

    thread_local! {
        static STATE: RefCell<OverlayState> = RefCell::new(OverlayState::default());
    }

    fn loword_i16(v: isize) -> i32 {
        (v as u32 & 0xFFFF) as i16 as i32
    }
    fn hiword_i16(v: isize) -> i32 {
        ((v as u32 >> 16) & 0xFFFF) as i16 as i32
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_LBUTTONDOWN => {
                let x = loword_i16(lparam.0);
                let y = hiword_i16(lparam.0);
                STATE.with(|st| {
                    let mut s = st.borrow_mut();
                    s.dragging = true;
                    s.start_x = x;
                    s.start_y = y;
                    s.cur_x = x;
                    s.cur_y = y;
                });
                let _ = SetCapture(hwnd);
                let _ = InvalidateRect(hwnd, None, false);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let should_repaint = STATE.with(|st| {
                    let mut s = st.borrow_mut();
                    if s.dragging {
                        s.cur_x = loword_i16(lparam.0);
                        s.cur_y = hiword_i16(lparam.0);
                        true
                    } else {
                        false
                    }
                });
                if should_repaint {
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let x = loword_i16(lparam.0);
                let y = hiword_i16(lparam.0);
                STATE.with(|st| {
                    let mut s = st.borrow_mut();
                    if s.dragging {
                        s.dragging = false;
                        s.cur_x = x;
                        s.cur_y = y;
                        let left = s.start_x.min(s.cur_x);
                        let top = s.start_y.min(s.cur_y);
                        let w = (s.start_x - s.cur_x).unsigned_abs();
                        let h = (s.start_y - s.cur_y).unsigned_abs();
                        if w >= 8 && h >= 8 {
                            s.result = Some(CaptureRegion {
                                x: s.virt_x + left,
                                y: s.virt_y + top,
                                width: w,
                                height: h,
                            });
                        }
                    }
                });
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                let _ = ReleaseCapture();
                STATE.with(|st| {
                    st.borrow_mut().result = None;
                });
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wparam.0 == VK_ESCAPE.0 as usize {
                    let _ = ReleaseCapture();
                    STATE.with(|st| {
                        st.borrow_mut().result = None;
                    });
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);

                STATE.with(|st| {
                    let s = st.borrow();
                    let w = s.virt_w.max(1);
                    let h = s.virt_h.max(1);

                    let mem_dc = CreateCompatibleDC(hdc);
                    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
                    let old_bmp = SelectObject(mem_dc, HGDIOBJ(mem_bmp.0));

                    // Dim dark backdrop (BGR: RGB(15, 23, 42) = 0x2A170F)
                    let bg_brush = CreateSolidBrush(COLORREF(0x002A_170F));
                    let full_rect = RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    };
                    FillRect(mem_dc, &full_rect, bg_brush);
                    let _ = DeleteObject(HGDIOBJ(bg_brush.0));

                    let _ = SetBkMode(mem_dc, TRANSPARENT);
                    SetTextColor(mem_dc, COLORREF(0x00FF_FFFF));

                    if s.dragging {
                        let left = s.start_x.min(s.cur_x);
                        let top = s.start_y.min(s.cur_y);
                        let right = s.start_x.max(s.cur_x);
                        let bottom = s.start_y.max(s.cur_y);

                        // Selection interior & accent blue border (RGB(59, 130, 246) -> BGR 0xF6823B)
                        let sel_brush = CreateSolidBrush(COLORREF(0x007A_4C24));
                        let sel_pen = CreatePen(PS_SOLID, 2, COLORREF(0x00F6_823B));
                        let old_brush = SelectObject(mem_dc, HGDIOBJ(sel_brush.0));
                        let old_pen = SelectObject(mem_dc, HGDIOBJ(sel_pen.0));
                        let _ = Rectangle(mem_dc, left, top, right, bottom);
                        SelectObject(mem_dc, old_brush);
                        SelectObject(mem_dc, old_pen);
                        let _ = DeleteObject(HGDIOBJ(sel_brush.0));
                        let _ = DeleteObject(HGDIOBJ(sel_pen.0));

                        let label = format!(
                            "{} × {}  ·  松开识别 / ESC 取消",
                            (right - left).max(0),
                            (bottom - top).max(0)
                        );
                        let mut wide: Vec<u16> = label.encode_utf16().collect();
                        let mut label_rect = RECT {
                            left,
                            top: (top - 26).max(8),
                            right: (left + 260).min(w - 8),
                            bottom: (top - 4).max(30),
                        };
                        DrawTextW(
                            mem_dc,
                            &mut wide,
                            &mut label_rect,
                            DT_SINGLELINE | DT_VCENTER | DT_NOCLIP,
                        );
                    } else {
                        let hint = "拖拽鼠标框选 OCR 识别区域  ·  ESC 或右键取消";
                        let mut wide: Vec<u16> = hint.encode_utf16().collect();
                        let mut hint_rect = RECT {
                            left: 0,
                            top: 28,
                            right: w,
                            bottom: 64,
                        };
                        DrawTextW(
                            mem_dc,
                            &mut wide,
                            &mut hint_rect,
                            DT_CENTER | DT_SINGLELINE | DT_VCENTER,
                        );
                    }

                    let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
                    SelectObject(mem_dc, old_bmp);
                    let _ = DeleteObject(HGDIOBJ(mem_bmp.0));
                    let _ = DeleteDC(mem_dc);
                });

                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe {
        let virt_x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let virt_y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let virt_w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let virt_h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);

        STATE.with(|st| {
            *st.borrow_mut() = OverlayState {
                virt_x,
                virt_y,
                virt_w,
                virt_h,
                ..Default::default()
            };
        });

        let hmodule = GetModuleHandleW(None).ok()?;
        let hinst = HINSTANCE(hmodule.0);
        let class_name: Vec<u16> = "PotGpuiRegionSelectorOverlay\0".encode_utf16().collect();
        let cursor = LoadCursorW(None, IDC_CROSS).unwrap_or_default();

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hCursor: cursor,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP | WS_VISIBLE,
            virt_x,
            virt_y,
            virt_w,
            virt_h,
            HWND::default(),
            None,
            hinst,
            None,
        )
        .ok()?;

        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 115, LWA_ALPHA);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = InvalidateRect(hwnd, None, false);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Wait briefly so DWM finishes hiding the overlay before screen capture
        std::thread::sleep(std::time::Duration::from_millis(60));
        STATE.with(|st| st.borrow().result)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn select_screen_region() -> Option<CaptureRegion> {
    None
}
