//! Lightweight shared Win32 styling. Buttons remain native HWNDs and retain
//! tab focus, accessible names and the standard click/keyboard semantics.
use super::*;

const fn rgb(hex: u32) -> u32 {
    ((hex & 0xff) << 16) | (hex & 0xff00) | ((hex >> 16) & 0xff)
}
const PANEL: u32 = rgb(0xf5f7fb);
const TEXT: u32 = rgb(0x243247);
const MUTED: u32 = rgb(0x596b82);
const BORDER: u32 = rgb(0xd5deeb);
const WHITE: u32 = rgb(0xffffff);
const BLUE: u32 = rgb(0x2864d7);
const RED: u32 = rgb(0xbd3447);

pub(super) const MAIN_WIDTH: i32 = 336;
pub(super) const MAIN_HEIGHT: i32 = 80;
pub(super) static mut PANEL_BRUSH: H = 0;
pub(super) static mut LABEL: H = 0;
pub(super) static mut STATUS_FONT: H = 0;
static mut ICONS: H = 0;

pub(super) unsafe fn init_theme() {
    PANEL_BRUSH = CreateSolidBrush(PANEL);
    LABEL = CreateFontW(-14, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
    STATUS_FONT = CreateFontW(-13, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
    ICONS = CreateFontW(
        -16,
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
    );
    if PANEL_BRUSH == 0 || LABEL == 0 || ICONS == 0 || STATUS_FONT == 0 {
        ExitProcess(4);
    }
}

pub(super) unsafe fn release_theme() {
    for object in [PANEL_BRUSH, LABEL, STATUS_FONT, ICONS] {
        DeleteObject(object);
    }
}

// Windows 11 accepts these caption/corner preferences; earlier Windows
// versions simply keep their standard non-client chrome on failure.
pub(super) unsafe fn style_window(h: H) {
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
        109 | 206 => MUTED,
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
    if !matches!(d.id, 101 | 102 | 106 | 107 | 108 | 201 | 202 | 203 | 204) {
        return;
    }
    let dc = d.dc;
    let disabled = d.state & 4 != 0;
    let pressed = d.state & 1 != 0;
    let hover = d.state & 0x40 != 0;
    let focused = d.state & 0x10 != 0 && d.state & 0x200 == 0;
    let stopping = (d.id == 101 && MODE == 1) || (d.id == 102 && MODE == 2);
    // Soft secondary cards, a warm record action, and a strong primary Play/Apply.
    let (mut bg, mut ink, mut edge) = if stopping {
        (RED, WHITE, RED)
    } else {
        match d.id {
            101 => (rgb(0xffedf0), RED, rgb(0xf2c8cf)),
            102 | 203 => (BLUE, WHITE, BLUE),
            _ => (WHITE, TEXT, BORDER),
        }
    };
    if disabled {
        bg = rgb(0xe9edf3);
        ink = rgb(0x8794a7);
        edge = rgb(0xe1e6ee);
    } else if pressed {
        bg = if stopping || d.id == 101 {
            rgb(0xa42c3e)
        } else if d.id == 102 || d.id == 203 {
            rgb(0x1d4faf)
        } else {
            rgb(0xdde7f5)
        };
        if stopping || matches!(d.id, 101 | 102 | 203) {
            ink = WHITE;
        }
        edge = bg;
    } else if hover {
        bg = if stopping {
            rgb(0xb22c3d)
        } else if d.id == 101 {
            rgb(0xfce1e6)
        } else if matches!(d.id, 102 | 203) {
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
    RoundRect(
        dc,
        d.rect.left,
        d.rect.top,
        d.rect.right,
        d.rect.bottom,
        12,
        12,
    );
    let old_mode = SetBkMode(dc, 1);
    let old_color = SetTextColor(dc, ink);
    let old_font = SelectObject(dc, LABEL);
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
            16
        } else {
            18
        }
    } else {
        0
    };
    let gap = if n > 0 && icon != 0 {
        if compact {
            3
        } else {
            5
        }
    } else {
        0
    };
    let total = glyph_width + gap + text_size.cx;
    let start = (d.rect.left + (d.rect.right - d.rect.left - total) / 2).max(d.rect.left + 2);
    if icon != 0 {
        SelectObject(dc, ICONS);
        let mut r = Rect {
            left: start,
            top: d.rect.top,
            right: start + glyph_width,
            bottom: d.rect.bottom,
        };
        DrawTextW(dc, &icon, 1, &mut r, 0x825);
    }
    if n > 0 {
        SelectObject(dc, LABEL);
        let mut r = Rect {
            left: start + glyph_width + gap,
            top: d.rect.top,
            right: d.rect.right - 2,
            bottom: d.rect.bottom,
        };
        DrawTextW(dc, label.as_ptr(), n, &mut r, 0x824); // left / vcenter / single-line / no prefix
    }
    SelectObject(dc, old_font);
    SetBkMode(dc, old_mode);
    SetTextColor(dc, old_color);
    SetDCBrushColor(dc, old_bg);
    SetDCPenColor(dc, old_edge);
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
}
