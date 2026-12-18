//! Warna, gaya, logo, dan komponen tampilan bersama (tema PSDKU Polnep Sukamara).
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};

pub const NAVY: Color32 = Color32::from_rgb(11, 46, 89);
pub const NAVY_DARK: Color32 = Color32::from_rgb(7, 31, 61);
pub const TEAL: Color32 = Color32::from_rgb(0, 150, 170);
pub const TEAL_LIGHT: Color32 = Color32::from_rgb(224, 246, 248);
pub const CYAN: Color32 = Color32::from_rgb(120, 230, 240);
pub const ORANGE: Color32 = Color32::from_rgb(242, 106, 0);
pub const BG: Color32 = Color32::from_rgb(242, 245, 249);
pub const TEXT: Color32 = Color32::from_rgb(31, 41, 55);
pub const MUTED: Color32 = Color32::from_rgb(107, 114, 128);
pub const BORDER: Color32 = Color32::from_rgb(222, 228, 236);
pub const GREEN: Color32 = Color32::from_rgb(21, 128, 61);
pub const GREEN_BG: Color32 = Color32::from_rgb(220, 252, 231);
pub const AMBER: Color32 = Color32::from_rgb(180, 83, 9);
pub const AMBER_BG: Color32 = Color32::from_rgb(254, 243, 199);
pub const RED: Color32 = Color32::from_rgb(185, 28, 28);
pub const RED_BG: Color32 = Color32::from_rgb(254, 226, 226);

const LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");

/// Logo sebagai gambar RGBA (lebar, tinggi, piksel).
pub fn logo_rgba() -> (u32, u32, Vec<u8>) {
    let img = image::load_from_memory(LOGO_PNG).expect("logo").to_rgba8();
    (img.width(), img.height(), img.into_raw())
}

/// Ikon jendela (taskbar) dari logo.
pub fn window_icon() -> egui::IconData {
    let img = image::load_from_memory(LOGO_PNG)
        .expect("logo")
        .resize(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

pub fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let (w, h, px) = logo_rgba();
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
    ctx.load_texture("logo", ci, egui::TextureOptions::LINEAR)
}

pub fn logo(ui: &mut egui::Ui, tex: &egui::TextureHandle, size: f32) {
    ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), [size, size])));
}

pub fn setup(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = BG;
    v.window_fill = Color32::WHITE;
    v.extreme_bg_color = Color32::from_rgb(248, 250, 252);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.selection.bg_fill = TEAL;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = TEAL;
    let r = Rounding::same(7.0);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.bg_fill = Color32::from_rgb(234, 239, 245);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(234, 239, 245);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(205, 213, 224));
    v.widgets.hovered.bg_fill = TEAL_LIGHT;
    v.widgets.hovered.weak_bg_fill = TEAL_LIGHT;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, TEAL);
    v.widgets.active.bg_fill = Color32::from_rgb(200, 238, 242);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(200, 238, 242);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, TEAL);
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 30.0;
    for (ts, font) in style.text_styles.iter_mut() {
        font.size = match ts {
            egui::TextStyle::Heading => 22.0,
            egui::TextStyle::Small => 12.0,
            egui::TextStyle::Monospace => 13.0,
            _ => 15.0,
        };
    }
    ctx.set_style(style);
}

/// Kartu putih berbayang dengan judul dan keterangan.
pub fn card<R>(ui: &mut egui::Ui, title: &str, desc: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = egui::Frame::none()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(10.0)
        .inner_margin(16.0)
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 2.0),
            blur: 8.0,
            spread: 0.0,
            color: Color32::from_black_alpha(14),
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(RichText::new(title).strong().size(16.5).color(NAVY));
            }
            if !desc.is_empty() {
                ui.label(RichText::new(desc).color(MUTED));
                ui.add_space(4.0);
            }
            add(ui)
        })
        .inner;
    ui.add_space(10.0);
    r
}

/// Label berbentuk "pil" berwarna.
pub fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::none()
        .fill(bg)
        .rounding(12.0)
        .inner_margin(egui::Margin::symmetric(10.0, 4.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).strong().size(13.5));
        });
}

/// Tombol utama (berwarna).
pub fn primary(text: &str, color: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).color(Color32::WHITE).strong())
        .fill(color)
        .stroke(Stroke::NONE)
        .rounding(8.0)
}

/// Kotak peringatan.
pub fn notice(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::none().fill(bg).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(text).color(fg));
    });
    ui.add_space(6.0);
}
