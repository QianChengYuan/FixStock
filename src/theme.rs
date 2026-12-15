use egui::{
    style::WidgetVisuals, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Margin, RichText, Stroke, TextStyle, Ui,
};

#[derive(Clone, Debug)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub primary_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            bg: hex("#F4F7FB"),
            surface: Color32::WHITE,
            surface_alt: hex("#F8FAFC"),
            border: hex("#E2E8F0"),
            text: hex("#0F172A"),
            muted: hex("#64748B"),
            primary: hex("#2563EB"),
            primary_soft: hex("#EFF6FF"),
            success: hex("#16A34A"),
            warning: hex("#F59E0B"),
            danger: hex("#DC2626"),
        }
    }

    pub fn dark() -> Self {
        Self {
            bg: hex("#0B1220"),
            surface: hex("#111C2E"),
            surface_alt: hex("#152339"),
            border: hex("#24344D"),
            text: hex("#E6EDF7"),
            muted: hex("#93A4BC"),
            primary: hex("#60A5FA"),
            primary_soft: hex("#1E3A5F"),
            success: hex("#22C55E"),
            warning: hex("#FBBF24"),
            danger: hex("#EF4444"),
        }
    }
}

fn hex(value: &str) -> Color32 {
    Color32::from_hex(value).unwrap_or(Color32::WHITE)
}

pub fn apply(ctx: &egui::Context, p: &Palette, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.surface_alt;
    visuals.faint_bg_color = p.surface_alt;
    visuals.code_bg_color = p.surface_alt;
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(10);

    visuals.widgets.noninteractive = WidgetVisuals {
        bg_fill: p.surface_alt,
        weak_bg_fill: p.surface_alt,
        bg_stroke: Stroke::new(1.0_f32, p.border),
        corner_radius: CornerRadius::same(9),
        fg_stroke: Stroke::new(1.0_f32, p.muted),
        expansion: 0.0,
    };
    visuals.widgets.inactive = WidgetVisuals {
        bg_fill: p.surface,
        weak_bg_fill: p.surface_alt,
        bg_stroke: Stroke::new(1.0_f32, p.border),
        corner_radius: CornerRadius::same(9),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        expansion: 0.0,
    };
    visuals.widgets.hovered = WidgetVisuals {
        bg_fill: p.primary_soft,
        weak_bg_fill: p.primary_soft,
        bg_stroke: Stroke::new(1.0_f32, p.primary),
        corner_radius: CornerRadius::same(9),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        expansion: 0.0,
    };
    visuals.widgets.active = WidgetVisuals {
        bg_fill: p.primary,
        weak_bg_fill: p.primary,
        bg_stroke: Stroke::new(1.0_f32, p.primary),
        corner_radius: CornerRadius::same(9),
        fg_stroke: Stroke::new(1.0_f32, Color32::WHITE),
        expansion: 0.0,
    };
    visuals.widgets.open = visuals.widgets.active;
    visuals.selection.bg_fill = p.primary;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.primary);
    visuals.hyperlink_color = p.primary;
    visuals.error_fg_color = p.danger;
    visuals.warn_fg_color = p.warning;

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.window_margin = Margin::same(16);
    style.spacing.indent = 18.0;
    style.spacing.interact_size = egui::vec2(32.0, 30.0);
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(21.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        ),
    ]
    .into();
    ctx.set_style(style);
}

/// 内容区块：白色卡片 + 浅边框 + 圆角
pub fn section(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(18, 16))
        .outer_margin(Margin::symmetric(0, 8))
}

/// 指标卡：比普通区块更舒展，用于工作台数字
pub fn card(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(20, 18))
        .outer_margin(Margin::symmetric(0, 6))
}

pub fn primary_button(ui: &mut Ui, p: &Palette, text: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE).strong()).fill(p.primary))
        .clicked()
}

pub fn ghost_button(ui: &mut Ui, p: &Palette, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).color(p.muted))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, p.border)),
    )
    .clicked()
}

pub fn badge(ui: &mut Ui, p: &Palette, text: &str, tone: Color32) {
    Frame::new()
        .fill(p.surface_alt)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.colored_label(tone, RichText::new(text).small().strong());
        });
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(bytes) = load_cjk_font() {
        fonts
            .font_data
            .insert("cjk".into(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "cjk".into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "cjk".into());
    }
    ctx.set_fonts(fonts);
}

fn load_cjk_font() -> Option<Vec<u8>> {
    let candidates = [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/msyhbd.ttc",
        "C:/Windows/Fonts/simhei.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/STHeiti Light.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}
