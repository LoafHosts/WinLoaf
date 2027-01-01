//! The installer's window. It looks like the notch, but is made of Windows' own texts and buttons,
//! which only draw themselves here. So the keyboard and screen readers work as everywhere.

use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicIsize, Ordering::SeqCst};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, InvalidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_NOFOCUSRECT};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};
use windows_numerics::Vector2;

const REMOVE: i32 = 100;

// What a text is, as the id of its control.
const HEADLINE: i32 = 1000;
pub const PLAIN: i32 = 1001;
pub const POINT: i32 = 1002;
const CREDIT: i32 = 1003;
const SMALL: i32 = 1004;
/// The bar that moves while something is done.
const BAR: i32 = 1005;

const BACK: u32 = 0x0f0f0c;
const TEXT: u32 = 0xf4efe4;
const SOFT: u32 = 0xa8a192;
const CHIP: u32 = 0x2a2822;
const HOVER: u32 = 0x37342b;
const ACCENT: u32 = 0x6644dd;
const BRIGHT: u32 = 0x7a5cf0;

const WIDTH: f32 = 540.0;
const PAD: f32 = 32.0;
const BUTTON: (f32, f32) = (92.0, 38.0);

#[derive(Clone, Copy)]
pub enum Choice {
    Install,
    Remove,
    Nothing,
}

pub type Part = (i32, String);

pub fn ask(headline: &str, parts: &[Part], there: bool) -> Choice {
    let mut buttons = vec![(IDOK.0, if there { "Update" } else { "Install" })];
    if there {
        buttons.push((REMOVE, "Remove"));
    }
    buttons.push((IDCANCEL.0, "Cancel"));
    match show(headline, parts, &buttons, None) {
        id if id == IDOK.0 => Choice::Install,
        REMOVE => Choice::Remove,
        _ => Choice::Nothing,
    }
}

pub fn tell(headline: &str, text: &str) {
    show(
        headline,
        &[(PLAIN, text.into())],
        &[(IDCANCEL.0, "Close")],
        None,
    );
}

type Job = fn(&dyn Fn(&str)) -> std::result::Result<(), String>;

/// Runs `job` beside a window that shows what it says. It cannot be closed half way.
pub fn work(headline: &str, job: Job) -> std::result::Result<(), String> {
    // Room for two lines.
    show(headline, &[(PLAIN, "\n".into())], &[], Some(job));
    let result = RESULT.lock().unwrap().take();
    result.unwrap_or(Err(
        "The window could not be shown. Nothing was changed.".into()
    ))
}

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static PRESSED: AtomicI32 = AtomicI32::new(0);
static RESULT: Mutex<Option<std::result::Result<(), String>>> = Mutex::new(None);

/// The window that is open, so that Windows asks in front of it.
pub fn current() -> HWND {
    HWND(WINDOW.load(SeqCst) as *mut _)
}

fn say(text: &str) {
    let window = current();
    unsafe {
        let _ = SetDlgItemTextW(window, PLAIN, &HSTRING::from(text));
        if let Ok(line) = GetDlgItem(Some(window), PLAIN) {
            let _ = InvalidateRect(Some(line), None, true);
        }
    }
}

fn show(headline: &str, parts: &[Part], buttons: &[(i32, &str)], job: Option<Job>) -> i32 {
    PRESSED.store(IDCANCEL.0, SeqCst);
    let Ok(window) = (unsafe { build(headline, parts, buttons, job.is_some()) }) else {
        return IDCANCEL.0;
    };
    WINDOW.store(window.0 as isize, SeqCst);
    if let Some(job) = job {
        std::thread::spawn(move || {
            let result = job(&say);
            *RESULT.lock().unwrap() = Some(result);
            let window = HWND(WINDOW.load(SeqCst) as *mut _);
            let _ = unsafe { PostMessageW(Some(window), WM_APP, WPARAM(0), LPARAM(0)) };
        });
    }
    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            // Enter presses the button in focus, and not always the first one.
            if message.message == WM_KEYDOWN && message.wParam.0 == usize::from(VK_RETURN.0) {
                SendMessageW(GetFocus(), BM_CLICK, None, None);
            } else if !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    // Let go while the thread still runs. Direct2D can hang when it goes with its thread.
    PAINT.take();
    PRESSED.load(SeqCst)
}

unsafe fn build(
    headline: &str,
    parts: &[Part],
    buttons: &[(i32, &str)],
    busy: bool,
) -> Result<HWND> {
    unsafe {
        let paint = Paint::new()?;
        let scale = paint.scale;
        let px = |n: f32| (n * scale).round() as i32;
        let inner = WIDTH - 2.0 * PAD;

        // Every part with its top and height.
        let mut y = 28.0;
        let mut rows: Vec<(i32, &str, f32, f32)> = Vec::new();
        let mut add = |id: i32, text, before: f32| -> Result<()> {
            let height = if id == BAR {
                4.0
            } else {
                paint.height(id, text, inner)? / scale
            };
            rows.push((id, text, y + before, height.ceil()));
            y += before + height.ceil();
            Ok(())
        };
        add(HEADLINE, headline, 0.0)?;
        for (id, text) in parts {
            add(*id, text, if *id == POINT { 11.0 } else { 16.0 })?;
        }
        if busy {
            add(BAR, "", 14.0)?;
        }
        add(CREDIT, "Made by BradfordLH \u{1f35e}", 30.0)?;
        add(SMALL, "With AI", 1.0)?;
        let bottom = y;
        let height = bottom + 24.0;

        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: CreateSolidBrush(COLORREF(BACK.swap_bytes() >> 8)),
            lpszClassName: w!("WinLoafSetup"),
            ..Default::default()
        };
        // It is there already from the second window on.
        RegisterClassW(&class);
        let (wide, high) = (px(WIDTH), px(height));
        let window = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_CONTROLPARENT,
            class.lpszClassName,
            w!("WinLoaf Notch"),
            WS_POPUP | WS_SYSMENU | WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN) - wide) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - high) / 2,
            wide,
            high,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            size_of_val(&round) as u32,
        );
        PAINT.set(Some(paint));

        let child = |class, text: &str, style, id: i32, (x, y, w, h): (f32, f32, f32, f32)| {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                &HSTRING::from(text),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                px(x),
                px(y),
                px(w),
                px(h),
                Some(window),
                Some(HMENU(id as isize as *mut _)),
                Some(instance.into()),
                None,
            )
        };
        const OWN_TEXT: u32 = 0xd;
        for (id, text, top, height) in rows {
            child(w!("STATIC"), text, OWN_TEXT, id, (PAD, top, inner, height))?;
        }
        let style = WS_TABSTOP.0 | BS_OWNERDRAW as u32;
        let mut x = WIDTH - PAD - buttons.len() as f32 * (BUTTON.0 + 8.0) + 8.0;
        for (i, (id, name)) in buttons.iter().enumerate() {
            let place = (x, bottom - BUTTON.1, BUTTON.0, BUTTON.1);
            let button = child(w!("BUTTON"), name, style, *id, place)?;
            if i == 0 {
                let _ = SetFocus(Some(button));
            }
            x += BUTTON.0 + 8.0;
        }
        if busy {
            SetTimer(Some(window), 1, 16, None);
        }
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        Ok(window)
    }
}

unsafe extern "system" fn window_proc(window: HWND, what: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let busy = || unsafe { GetDlgItem(Some(window), BAR) };
    unsafe {
        match what {
            WM_DRAWITEM => {
                let item = &*(l.0 as *const DRAWITEMSTRUCT);
                PAINT.with_borrow(|p| p.as_ref().map(|p| p.draw(item)));
                return LRESULT(1);
            }
            WM_COMMAND if busy().is_err() => {
                PRESSED.store((w.0 & 0xffff) as i32, SeqCst);
                let _ = DestroyWindow(window);
            }
            WM_CLOSE if busy().is_ok() => {}
            WM_COMMAND => {}
            WM_TIMER => {
                PAINT.with_borrow_mut(|p| p.as_mut().map(|p| p.round += 0.012));
                if let Ok(bar) = busy() {
                    let _ = InvalidateRect(Some(bar), None, false);
                }
            }
            WM_SETCURSOR => {
                let over = HWND(w.0 as *mut _);
                let before = PAINT
                    .with_borrow_mut(|p| p.as_mut().map(|p| std::mem::replace(&mut p.over, over)));
                if before != Some(over) {
                    for changed in [before.unwrap_or_default(), over] {
                        if changed != window && !changed.is_invalid() {
                            let _ = InvalidateRect(Some(changed), None, false);
                        }
                    }
                }
                let hand = (1..HEADLINE).contains(&GetDlgCtrlID(over));
                let shape = if hand { IDC_HAND } else { IDC_ARROW };
                SetCursor(LoadCursorW(None, shape).ok());
                return LRESULT(1);
            }
            // It has no title bar, so it can be moved anywhere.
            WM_NCHITTEST => return LRESULT(HTCAPTION as isize),
            // The work is done.
            WM_APP => {
                let _ = DestroyWindow(window);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(window, what, w, l),
        }
    }
    LRESULT(0)
}

thread_local!(static PAINT: RefCell<Option<Paint>> = const { RefCell::new(None) });

struct Paint {
    scale: f32,
    write: IDWriteFactory,
    target: ID2D1DCRenderTarget,
    /// The control under the pointer.
    over: HWND,
    /// How often the bar went through.
    round: f32,
}

impl Paint {
    unsafe fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            // One unit is one pixel, whatever the screen's scale is.
            let properties = D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            Ok(Self {
                scale: GetDpiForSystem() as f32 / 96.0,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                target: factory.CreateDCRenderTarget(&properties)?,
                over: HWND::default(),
                round: 0.0,
            })
        }
    }

    unsafe fn layout(&self, id: i32, text: &str, width: f32) -> Result<IDWriteTextLayout> {
        let (size, weight) = match id {
            HEADLINE => (22.0, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            CREDIT => (13.0, DWRITE_FONT_WEIGHT_NORMAL),
            SMALL => (10.0, DWRITE_FONT_WEIGHT_NORMAL),
            PLAIN | POINT => (14.0, DWRITE_FONT_WEIGHT_NORMAL),
            _ => (14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD),
        };
        let text: Vec<u16> = text.encode_utf16().collect();
        let (style, stretch) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
        let font = w!("Segoe UI Variable Text");
        let size = size * self.scale;
        unsafe {
            let format =
                self.write
                    .CreateTextFormat(font, None, weight, style, stretch, size, w!(""))?;
            let width = width - self.indent(id);
            let layout = self.write.CreateTextLayout(&text, &format, width, 1e5)?;
            if id == CREDIT {
                // Smaller, the bread looks like a parcel.
                let bread = DWRITE_TEXT_RANGE {
                    startPosition: text.len() as u32 - 2,
                    length: 2,
                };
                layout.SetFontSize(21.0 * self.scale, bread)?;
            }
            Ok(layout)
        }
    }

    /// A point in a list has a dot before it.
    fn indent(&self, id: i32) -> f32 {
        if id == POINT { 18.0 * self.scale } else { 0.0 }
    }

    /// In pixels, for a width that is not.
    unsafe fn height(&self, id: i32, text: &str, width: f32) -> Result<f32> {
        let mut size = DWRITE_TEXT_METRICS::default();
        unsafe {
            self.layout(id, text, width * self.scale)?
                .GetMetrics(&mut size)?
        };
        Ok(size.height)
    }

    unsafe fn draw(&self, item: &DRAWITEMSTRUCT) -> Result<()> {
        let mut text = [0u16; 1024];
        let id = item.CtlID as i32;
        let (w, h) = (item.rcItem.right as f32, item.rcItem.bottom as f32);
        let rounded = |left: f32, right: f32, radius: f32| D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left,
                top: 0.0,
                right,
                bottom: h,
            },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            let length = GetWindowTextW(item.hwndItem, &mut text) as usize;
            let text = String::from_utf16_lossy(&text[..length]);
            let to = &self.target;
            let brush = |c: u32| to.CreateSolidColorBrush(&color(c), None);
            to.BindDC(item.hDC, &item.rcItem)?;
            to.BeginDraw();
            to.Clear(Some(&color(BACK)));
            let layout = self.layout(id, &text, w)?;
            let (mut at, mut ink) = (Vector2 { X: 0.0, Y: 0.0 }, TEXT);
            match id {
                BAR => {
                    to.FillRoundedRectangle(&rounded(0.0, w, h / 2.0), &brush(CHIP)?);
                    let left = self.round.fract() * w * 1.4 - w * 0.4;
                    let (left, right) = (left.max(0.0), (left + w * 0.4).min(w));
                    to.FillRoundedRectangle(&rounded(left, right, h / 2.0), &brush(ACCENT)?);
                }
                POINT => {
                    at.X = self.indent(id);
                    let radius = 3.0 * self.scale;
                    let dot = D2D1_ELLIPSE {
                        point: Vector2 {
                            X: radius + self.scale,
                            Y: 10.0 * self.scale,
                        },
                        radiusX: radius,
                        radiusY: radius,
                    };
                    to.FillEllipse(&dot, &brush(BRIGHT)?);
                }
                PLAIN | CREDIT | SMALL => ink = SOFT,
                HEADLINE => {}
                _ => {
                    let over = self.over == item.hwndItem;
                    let fill = match (id == IDOK.0, over) {
                        (true, false) => ACCENT,
                        (true, true) => BRIGHT,
                        (false, false) => CHIP,
                        (false, true) => HOVER,
                    };
                    let radius = 11.0 * self.scale;
                    to.FillRoundedRectangle(&rounded(0.0, w, radius), &brush(fill)?);
                    // Windows says when somebody uses the keyboard.
                    let state = item.itemState.0;
                    if state & ODS_FOCUS.0 != 0 && state & ODS_NOFOCUSRECT.0 == 0 {
                        let line = 2.0 * self.scale;
                        let mut edge = rounded(line, w - line, radius - line);
                        (edge.rect.top, edge.rect.bottom) = (line, h - line);
                        to.DrawRoundedRectangle(&edge, &brush(TEXT)?, line, None);
                    }
                    let mut size = DWRITE_TEXT_METRICS::default();
                    layout.GetMetrics(&mut size)?;
                    at = Vector2 {
                        X: (w - size.width) / 2.0,
                        Y: (h - size.height) / 2.0,
                    };
                }
            }
            // The bread is in color.
            let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
            to.DrawTextLayout(at, &layout, &brush(ink)?, options);
            to.EndDraw(None, None)
        }
    }
}

fn color(rgb: u32) -> D2D1_COLOR_F {
    let part = |shift: u32| (rgb >> shift & 0xff) as f32 / 255.0;
    D2D1_COLOR_F {
        r: part(16),
        g: part(8),
        b: part(0),
        a: 1.0,
    }
}
