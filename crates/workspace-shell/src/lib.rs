//! Shared shell tokens from specification v1.1 §15. Home retains its T10 theme.
#![forbid(unsafe_code)]

/// Opaque sRGB values encoded as 0xRRGGBB.
#[derive(Clone, Copy)]
pub struct Color {
    pub dark: u32,
    pub light: u32,
}

impl Color {
    const fn new(dark: u32, light: u32) -> Self {
        Self { dark, light }
    }
}

pub const SURFACE_DESKTOP: Color = Color::new(0x171B20, 0xEAF0F4);
pub const SURFACE_WINDOW: Color = Color::new(0x171B20, 0xF3F5F7);
pub const SURFACE_CONTENT: Color = Color::new(0x191E23, 0xFFFFFF);
pub const SURFACE_SIDEBAR: Color = Color::new(0x1D2329, 0xF3F5F7);
pub const SURFACE_PANEL: Color = Color::new(0x1D2329, 0xF8FAFB);
pub const SURFACE_TOOLBAR: Color = Color::new(0x222930, 0xF3F5F7);
pub const SURFACE_DIALOG: Color = Color::new(0x222930, 0xFFFFFF);
pub const SURFACE_MENU: Color = Color::new(0x222930, 0xFFFFFF);
pub const SURFACE_INPUT: Color = Color::new(0x15191D, 0xFFFFFF);
pub const SURFACE_TERMINAL: Color = Color::new(0x111417, 0xF8FAFB);
pub const SURFACE_TOOLTIP: Color = Color::new(0x282F37, 0xFFFFFF);
pub const TEXT_PRIMARY: Color = Color::new(0xE6EBEF, 0x202830);
pub const TEXT_SECONDARY: Color = Color::new(0xA6B2BE, 0x435362);
pub const ICON_PRIMARY: Color = Color::new(0xB5C0CA, 0x435362);
pub const STATUS_NEUTRAL: Color = Color::new(0xB5C0CA, 0x435362);
pub const TEXT_MUTED: Color = Color::new(0x97A8B8, 0x536575);
pub const STATUS_UNKNOWN: Color = Color::new(0x97A8B8, 0x536575);
pub const TEXT_DISABLED: Color = Color::new(0x8195A7, 0x718495);
pub const ICON_DISABLED: Color = Color::new(0x8195A7, 0x718495);
pub const BORDER_CONTROL: Color = Color::new(0x8195A7, 0x718495);
pub const TEXT_ACCENT: Color = Color::new(0x91BFE5, 0x245C89);
pub const ICON_ACTIVE: Color = Color::new(0x6096BA, 0x245C89);
pub const BORDER_FOCUS: Color = Color::new(0x91BFE5, 0x245C89);
pub const BORDER_SELECTED: Color = Color::new(0x6096BA, 0x245C89);
pub const ACTION_FOCUS: Color = Color::new(0x91BFE5, 0x245C89);
pub const STATUS_INFO: Color = Color::new(0x63B8CC, 0x245C89);
pub const TEXT_ON_ACCENT: Color = Color::new(0xFFFFFF, 0xFFFFFF);
pub const BORDER_SUBTLE: Color = Color::new(0x35414D, 0xD4DCE3);
pub const BORDER_DEFAULT: Color = Color::new(0x46525E, 0xBEC9D3);
pub const ACTION_PRIMARY: Color = Color::new(0x38668C, 0x38668C);
pub const ACTION_PRIMARY_HOVER: Color = Color::new(0x305A7C, 0x305A7C);
pub const ACTION_PRIMARY_PRESSED: Color = Color::new(0x294C68, 0x294C68);
pub const ACTION_HOVER: Color = Color::new(0x2B3540, 0xEAF0F4);
pub const ACTION_PRESSED: Color = Color::new(0x303841, 0xE1E7EC);
pub const ACTION_SELECTED: Color = Color::new(0x303C48, 0xDCEAF6);
pub const STATUS_SUCCESS: Color = Color::new(0x79B894, 0x20683F);
pub const STATUS_WARNING: Color = Color::new(0xD4AB68, 0x805000);
pub const STATUS_ERROR: Color = Color::new(0xD97979, 0xA12C34);
pub const BORDER_ERROR: Color = Color::new(0xD97979, 0xA12C34);
pub const ACTION_DESTRUCTIVE: Color = Color::new(0xD97979, 0xA12C34);

/// Family and local fallback in preference order.
pub const INTER: [&str; 2] = ["Inter", "DejaVu Sans"];
pub const MONO: [&str; 2] = ["JetBrains Mono", "DejaVu Sans Mono"];

/// Size, line height in logical pixels, then weight.
#[derive(Clone, Copy)]
pub struct TypeScale(pub u16, pub u16, pub u16);

pub const CAPTION: TypeScale = TypeScale(11, 16, 400);
pub const METADATA: TypeScale = TypeScale(12, 16, 400);
pub const LABEL: TypeScale = TypeScale(12, 16, 500);
pub const TABLE_HEADER: TypeScale = TypeScale(12, 16, 600);
pub const BODY: TypeScale = TypeScale(13, 20, 400);
pub const BUTTON: TypeScale = TypeScale(13, 18, 500);
pub const NAVIGATION: TypeScale = TypeScale(13, 20, 500);
pub const SECTION_TITLE: TypeScale = TypeScale(14, 20, 600);
pub const WINDOW_TITLE: TypeScale = SECTION_TITLE;
pub const MODULE_TITLE: TypeScale = TypeScale(16, 24, 600);
pub const DIALOG_TITLE: TypeScale = MODULE_TITLE;
pub const TECHNICAL_SMALL: TypeScale = TypeScale(12, 18, 400);
pub const TECHNICAL: TypeScale = TypeScale(13, 20, 400);
pub const TERMINAL: TypeScale = TypeScale(14, 20, 400);
pub const METRIC: TypeScale = TypeScale(16, 24, 500);

/// Geometry in logical pixels, shared by both themes.
pub const GRID: u16 = 4;
pub const SPACING: [u16; 7] = [4, 8, 12, 16, 20, 24, 32];
pub const CONTROL_GAP: u16 = 8;
pub const PANEL_PADDING: u16 = 12;
pub const SECTION_GAP: u16 = 16;
pub const DIALOG_PADDING: u16 = 20;
pub const BORDER: u16 = 1;
pub const SELECTION: u16 = 2;
pub const FOCUS_RING: u16 = 2;
pub const FOCUS_OFFSET: u16 = 2;
pub const CONTROL_RADIUS: std::ops::RangeInclusive<u16> = 2..=4;
pub const PANEL_HEIGHT: u16 = 32;
pub const TITLE_BAR_HEIGHT: u16 = 32;
pub const TOOLBAR_HEIGHT: u16 = 36;
pub const STATUS_BAR_HEIGHT: u16 = 24;
pub const TAB_HEIGHT: u16 = 32;
pub const INPUT_HEIGHT: u16 = 28;
pub const MENU_ITEM_HEIGHT: u16 = 28;
pub const TABLE_HEADER_HEIGHT: u16 = 28;
pub const SIDEBAR_WIDTH: u16 = 200;
pub const SIDEBAR_RANGE: std::ops::RangeInclusive<u16> = 160..=280;
pub const COLLAPSED_WIDTH: u16 = 40;
pub const SCROLLBAR_WIDTH: u16 = 10;
pub const DIVIDER_HIT_AREA: u16 = 8;
pub const DIALOG_WIDTH: u16 = 420;
pub const LARGE_DIALOG_WIDTH: u16 = 640;
pub const MIN_TARGET: u16 = 24;
pub const OUTLINE_ICON: u16 = 16;
pub const ICON_STROKE: std::ops::RangeInclusive<f32> = 1.5..=2.0;

/// Row, button and navigation heights.
pub const COMPACT: [u16; 3] = [28, 28, 32];
pub const COMFORTABLE: [u16; 3] = [36, 36, 40];
pub const DENSE: [u16; 3] = [24, 24, 28];

#[test]
fn text_and_focus_contrast_on_shell_surfaces() {
    fn luminance(rgb: u32) -> f64 {
        let channel = |shift: u32| {
            let v = f64::from((rgb >> shift) & 255) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    for bg in [
        SURFACE_DESKTOP,
        SURFACE_PANEL,
        SURFACE_MENU,
        ACTION_HOVER,
        ACTION_PRESSED,
        ACTION_SELECTED,
    ] {
        for (fg, min) in [
            (TEXT_PRIMARY, 7.0),
            (TEXT_SECONDARY, 4.5),
            (BORDER_FOCUS, 3.0),
            (BORDER_SELECTED, 3.0),
        ] {
            for (a, b) in [(bg.dark, fg.dark), (bg.light, fg.light)] {
                let (a, b) = (luminance(a), luminance(b));
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= min);
            }
        }
    }
}
