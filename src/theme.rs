//! Lightweight shared Win32 styling. Buttons remain native HWNDs and retain
//! tab focus, accessible names and the standard click/keyboard semantics.
use super::*;

const fn rgb(hex: u32) -> u32 {
    ((hex & 0xff) << 16) | (hex & 0xff00) | ((hex >> 16) & 0xff)
}
const PANEL: u32 = rgb(0xf5f6f8);
const TEXT: u32 = rgb(0x20252e);
const MUTED: u32 = rgb(0x485466);
const BORDER: u32 = rgb(0xcbd1db);
const WHITE: u32 = rgb(0xffffff);
const BLUE: u32 = rgb(0x2458b9);
const RED: u32 = rgb(0xad293b);

pub(super) const MAIN_WIDTH: i32 = 336;
pub(super) const MAIN_HEIGHT: i32 = 94;
pub(super) static mut PANEL_BRUSH: H = 0;
pub(super) static mut LABEL: H = 0;
pub(super) static mut STATUS_FONT: H = 0;
static mut ICONS: H = 0;
// A small process-local font cache; each HWND uses its monitor's DPI.
static mut FONT_CACHE: [(u32, [H; 3]); 12] = [(0, [0; 3]); 12];

pub(super) fn scale(v: i32, dpi: u32) -> i32 {
    ((v as i64 * dpi as i64 + 48) / 96) as i32
}
#[cfg(test)]
#[test]
fn logical_pixel_scaling() {
    for (dpi, width) in [(96, 336), (120, 420), (144, 504), (192, 672)] {
        assert_eq!(scale(MAIN_WIDTH, dpi), width);
    }
}
pub(super) unsafe fn window_dpi(h: H) -> u32 {
    GetDpiForWindow(h).max(96)
}
pub(super) unsafe fn adjust_bounds(r: &mut Rect, style: u32, ex: u32, dpi: u32) -> bool {
    r.right = scale(r.right, dpi);
    r.bottom = scale(r.bottom, dpi);
    AdjustWindowRectExForDpi(r, style, 0, ex, dpi) != 0
}
pub(super) unsafe fn font_for(h: H, kind: usize) -> H {
    let dpi = window_dpi(h);
    for i in 0..12 {
        let entry = FONT_CACHE[i];
        if entry.0 == dpi {
            return entry.1[kind];
        }
        if entry.0 == 0 {
            let fonts = [
                CreateFontW(
                    -scale(14, dpi),
                    0,
                    0,
                    0,
                    500,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    w!("Segoe UI"),
                ),
                CreateFontW(
                    -scale(13, dpi),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    w!("Segoe UI"),
                ),
                CreateFontW(
                    -scale(16, dpi),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    w!("Segoe MDL2 Assets"),
                ),
            ];
            if fonts.iter().all(|&f| f != 0) {
                FONT_CACHE[i] = (dpi, fonts);
                return fonts[kind];
            }
            for f in fonts {
                if f != 0 {
                    DeleteObject(f);
                }
            }
            break;
        }
    }
    [LABEL, STATUS_FONT, ICONS][kind]
}

pub(super) unsafe fn dpi_changed(h: H, wparam: W, l: L) {
    if l == 0 {
        return;
    }
    let new = (wparam & 0xffff) as u32;
    let old = (GetPropW(h, w!("MacroTaskDpi")) as u32).max(96);
    if new == 0 {
        return;
    }
    SetPropW(h, w!("MacroTaskDpi"), new as H);
    let r = &*(l as *const Rect);
    SetWindowPos(
        h,
        0,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        0x14,
    );
    let ratio = |x: i32| (x as i64 * new as i64 / old as i64) as i32;
    let mut child = GetWindow(h, 5); // GW_CHILD
    while child != 0 {
        let mut rect: Rect = core::mem::zeroed();
        if GetWindowRect(child, &mut rect) != 0 {
            let mut p = Point {
                x: rect.left,
                y: rect.top,
            };
            ScreenToClient(h, &mut p);
            let id = GetDlgCtrlID(child);
            let height = if id == 209 || (312..=315).contains(&id) {
                scale(130, new)
            } else {
                ratio(rect.bottom - rect.top)
            };
            SetWindowPos(
                child,
                0,
                ratio(p.x),
                ratio(p.y),
                ratio(rect.right - rect.left),
                height,
                0x14,
            );
            SendMessageW(
                child,
                0x30,
                font_for(child, if matches!(id, 109 | 206 | 304) { 1 } else { 0 }) as W,
                1,
            );
            InvalidateRect(child, null(), 1);
        }
        child = GetWindow(child, 2); // GW_HWNDNEXT
    }
}

pub(super) unsafe fn init_theme() {
    PANEL_BRUSH = CreateSolidBrush(PANEL);
    LABEL = font_for(0, 0);
    STATUS_FONT = font_for(0, 1);
    ICONS = font_for(0, 2);
    if PANEL_BRUSH == 0 || LABEL == 0 || ICONS == 0 || STATUS_FONT == 0 {
        ExitProcess(4);
    }
}

pub(super) unsafe fn release_theme() {
    DeleteObject(PANEL_BRUSH);
    for (_, fonts) in FONT_CACHE {
        for f in fonts {
            if f != 0 {
                DeleteObject(f);
            }
        }
    }
}

// Windows 11 accepts these caption/corner preferences; earlier Windows
// versions simply keep their standard non-client chrome on failure.
pub(super) unsafe fn style_window(h: H) {
    SetPropW(h, w!("MacroTaskDpi"), window_dpi(h) as H);
    for (attr, value) in [(33, 2), (35, PANEL), (36, TEXT)] {
        DwmSetWindowAttribute(h, attr, (&value as *const u32).cast(), 4);
    }
}

pub(super) unsafe fn control_colors(dc: H, child: H, edit: bool) -> L {
    let id = GetDlgCtrlID(child);
    let ink = match id {
        109 if MODE == 1 => RED,
        109 if MODE == 2 => BLUE,
        109 if !STOP_HOTKEY => rgb(0x9b5a10),
        206 if SETTINGS_ERROR => RED,
        304 if CLICKER_ERROR => RED,
        304 if MODE == 3 => BLUE,
        109 | 206 | 304 => MUTED,
        _ => TEXT,
    };
    SetTextColor(dc, ink);
    if edit {
        SetBkColor(dc, WHITE);
        GetStockObject(0) // WHITE_BRUSH: native text-field background
    } else {
        SetBkColor(dc, PANEL);
        SetBkMode(dc, 1);
        PANEL_BRUSH
    }
}

pub(super) unsafe fn draw_button(d: &DrawItem) {
    if !matches!(
        d.id,
        101 | 102 | 106 | 107 | 108 | 110 | 111 | 112 | 402 | 403 | 405
            ..=414 | 201 | 202 | 203 | 204 | 208 | 302 | 303
    ) {
        return;
    }
    let dc = d.dc;
    let disabled = d.state & 4 != 0;
    let pressed = d.state & 1 != 0;
    let hover = d.state & 0x40 != 0;
    let focused = d.state & 0x10 != 0 && d.state & 0x200 == 0;
    let stopping =
        (d.id == 101 && MODE == 1) || (d.id == 102 && MODE == 2) || (d.id == 302 && MODE == 3);
    // Soft secondary cards, a warm record action, and a strong primary Play/Apply.
    let (mut bg, mut ink, mut edge) = if stopping {
        (RED, WHITE, RED)
    } else {
        match d.id {
            101 => (rgb(0xffedf0), RED, rgb(0xf2c8cf)),
            102 | 203 | 302 => (BLUE, WHITE, BLUE),
            _ => (WHITE, TEXT, BORDER),
        }
    };
    if disabled {
        bg = rgb(0xe9edf3);
        ink = rgb(0x657184);
        edge = rgb(0xe1e6ee);
    } else if pressed {
        bg = if stopping || d.id == 101 {
            rgb(0xa42c3e)
        } else if matches!(d.id, 102 | 203 | 302) {
            rgb(0x1d4faf)
        } else {
            rgb(0xdde7f5)
        };
        if stopping || matches!(d.id, 101 | 102 | 203 | 302) {
            ink = WHITE;
        }
        edge = bg;
    } else if hover {
        bg = if stopping {
            rgb(0xb22c3d)
        } else if d.id == 101 {
            rgb(0xfce1e6)
        } else if matches!(d.id, 102 | 203 | 302) {
            rgb(0x205ac9)
        } else {
            rgb(0xf0f5fc)
        };
    }
    if focused && !disabled {
        edge = rgb(0x6396f1);
    }

    // Erase the square owner-draw surface into the surrounding panel before
    // drawing the rounded card, so corners are visually seamless.
    FillRect(dc, &d.rect, PANEL_BRUSH);
    let old_brush = SelectObject(dc, GetStockObject(18)); // DC_BRUSH
    let old_pen = SelectObject(dc, GetStockObject(19)); // DC_PEN
    let old_bg = SetDCBrushColor(dc, bg);
    let old_edge = SetDCPenColor(dc, edge);
    let dpi = window_dpi(d.window);
    RoundRect(
        dc,
        d.rect.left,
        d.rect.top,
        d.rect.right,
        d.rect.bottom,
        scale(8, dpi),
        scale(8, dpi),
    );
    let old_mode = SetBkMode(dc, 1);
    let old_color = SetTextColor(dc, ink);
    let label_font = font_for(d.window, 0);
    let old_font = SelectObject(dc, label_font);
    let icon: u16 = if stopping {
        0xe71a
    } else {
        match d.id {
            101 => 0xe7c8,
            102 => 0xe768,
            106 => 0xec4a,
            107 => 0xe8ee,
            108 => 0xe713,
            201 => 0xe8b7,
            202 => 0xe74e,
            203 => 0xe73e,
            302 => 0xe768,
            _ => 0,
        }
    };
    let mut label = [0u16; 32];
    let n = if d.id == 108 {
        0
    } else {
        GetWindowTextW(d.window, label.as_mut_ptr(), 32)
    };
    let mut text_size = Size { cx: 0, cy: 0 };
    if n > 0 {
        GetTextExtentPoint32W(dc, label.as_ptr(), n, &mut text_size);
    }
    let compact = matches!(d.id, 106 | 107);
    let glyph_width = if icon != 0 {
        if compact {
            scale(16, dpi)
        } else {
            scale(18, dpi)
        }
    } else {
        0
    };
    let gap = if n > 0 && icon != 0 {
        if compact {
            scale(3, dpi)
        } else {
            scale(5, dpi)
        }
    } else {
        0
    };
    let total = glyph_width + gap + text_size.cx;
    let start = (d.rect.left + (d.rect.right - d.rect.left - total) / 2).max(d.rect.left + 2);
    if icon != 0 {
        SelectObject(dc, font_for(d.window, 2));
        let mut r = Rect {
            left: start,
            top: d.rect.top,
            right: start + glyph_width,
            bottom: d.rect.bottom,
        };
        DrawTextW(dc, &icon, 1, &mut r, 0x825);
    }
    if n > 0 {
        SelectObject(dc, label_font);
        let mut r = Rect {
            left: start + glyph_width + gap,
            top: d.rect.top,
            right: d.rect.right - 2,
            bottom: d.rect.bottom,
        };
        DrawTextW(dc, label.as_ptr(), n, &mut r, 0x824); // left / vcenter / single-line / no prefix
    }
    if focused && !disabled {
        let pad = scale(3, dpi);
        let r = Rect {
            left: d.rect.left + pad,
            top: d.rect.top + pad,
            right: d.rect.right - pad,
            bottom: d.rect.bottom - pad,
        };
        DrawFocusRect(dc, &r);
    }
    SelectObject(dc, old_font);
    SetBkMode(dc, old_mode);
    SetTextColor(dc, old_color);
    SetDCBrushColor(dc, old_bg);
    SetDCPenColor(dc, old_edge);
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
}
