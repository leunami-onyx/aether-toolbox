#![cfg_attr(windows, windows_subsystem = "windows")]

//! Aether Toolbox: satu exe Rust berisi modul Unbloat, Driver,
//! Aplikasi OEM, dan Info Perangkat. Kode modul dipakai ulang
//! dari Unbloat v0.3.4 dan Aether Driver v0.1.0.

mod cleanup;
mod driver;
mod installer;
mod unbloat;
mod winframe;

use driver::model::{mask_serial, serial_label, DeviceStatus};
use eframe::egui;

const LOGO_RGBA: &[u8] = include_bytes!("../assets/logo.rgba");
const LOGO_SIZE: usize = 128;

// ---------- Berkas bersama ----------

pub fn toolbox_log_path() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("AetherToolbox");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("aether-toolbox.log")
}

pub fn toolbox_config_path() -> std::path::PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("AetherToolbox");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.txt")
}

fn simpan_prefs(terang: bool, english: bool) {
    let _ = std::fs::write(
        toolbox_config_path(),
        format!(
            "tema={0}\nbahasa={1}\ntheme={2}\nlang={3}\n",
            if terang { "terang" } else { "gelap" },
            if english { "english" } else { "indonesia" },
            if terang { "light" } else { "dark" },
            if english { "en" } else { "id" }
        ),
    );
}

pub(crate) fn append_log(line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(toolbox_log_path())
    {
        let _ = writeln!(f, "{}", line);
    }
}

// ---------- Palet getartcraft, sama dengan Unbloat ----------

#[derive(Clone, Copy)]
struct Palet {
    latar: egui::Color32,
    kartu: egui::Color32,
    kartu_hover: egui::Color32,
    teks: egui::Color32,
    teks_redup: egui::Color32,
    kontrol: egui::Color32,
    segment: egui::Color32,
    garis: egui::Color32,
}

const PALET_GELAP: Palet = Palet {
    latar: egui::Color32::from_rgb(24, 22, 19),
    kartu: egui::Color32::from_rgb(36, 33, 28),
    kartu_hover: egui::Color32::from_rgb(46, 42, 36),
    teks: egui::Color32::from_rgb(245, 240, 232),
    teks_redup: egui::Color32::from_rgb(168, 159, 145),
    kontrol: egui::Color32::from_rgb(48, 44, 38),
    segment: egui::Color32::from_rgb(28, 25, 21),
    garis: egui::Color32::from_rgb(150, 140, 124),
};

const PALET_TERANG: Palet = Palet {
    latar: egui::Color32::from_rgb(245, 240, 232),
    kartu: egui::Color32::from_rgb(255, 252, 246),
    kartu_hover: egui::Color32::from_rgb(238, 231, 218),
    teks: egui::Color32::from_rgb(20, 18, 16),
    teks_redup: egui::Color32::from_rgb(105, 98, 88),
    kontrol: egui::Color32::from_rgb(235, 228, 214),
    segment: egui::Color32::from_rgb(232, 224, 208),
    garis: egui::Color32::from_rgb(38, 34, 29),
};

const AKSEN: egui::Color32 = egui::Color32::from_rgb(37, 64, 220);
const AKSI_UTAMA: egui::Color32 = egui::Color32::from_rgb(232, 72, 28);
const HIJAU: egui::Color32 = egui::Color32::from_rgb(34, 140, 80);
const KUNING: egui::Color32 = egui::Color32::from_rgb(196, 138, 28);

fn visuals_tema(palet: Palet, terang: bool) -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.dark_mode = !terang;
    v.panel_fill = palet.latar;
    v.window_fill = palet.latar;
    v.faint_bg_color = palet.kartu;
    v.extreme_bg_color = palet.segment;
    v.code_bg_color = palet.segment;
    v.override_text_color = Some(palet.teks);
    v.hyperlink_color = AKSEN;
    v.warn_fg_color = KUNING;
    v.selection.bg_fill = AKSEN;
    v.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
    v.window_stroke = egui::Stroke::new(1.0_f32, palet.garis);
    v.window_corner_radius = egui::CornerRadius::same(2);
    v.menu_corner_radius = egui::CornerRadius::same(2);
    let widget = |bg: egui::Color32, fg: egui::Color32| egui::style::WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: egui::Stroke::new(1.0_f32, palet.garis),
        corner_radius: egui::CornerRadius::same(2),
        fg_stroke: egui::Stroke::new(1.0_f32, fg),
        expansion: 0.0,
    };
    v.widgets.noninteractive = widget(palet.kartu, palet.teks);
    v.widgets.inactive = widget(palet.kontrol, palet.teks);
    v.widgets.hovered = widget(palet.kartu_hover, palet.teks);
    v.widgets.active = widget(AKSEN, palet.teks);
    v.widgets.open = widget(palet.kartu_hover, palet.teks);
    v
}

fn style_tema(palet: Palet, terang: bool) -> egui::Style {
    let mut style = egui::Style::default();
    style.spacing.item_spacing = egui::vec2(12.0, 10.0);
    style.spacing.button_padding = egui::vec2(16.0, 9.0);
    style.spacing.window_margin = egui::Margin::same(20);
    style.spacing.indent = 20.0;
    use egui::{FontFamily, FontId, TextStyle};
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(27.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(15.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(12.5, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();
    style.visuals = visuals_tema(palet, terang);
    style
}

fn terapkan_tema(ctx: &egui::Context, terang: bool) {
    ctx.set_style_of(egui::Theme::Light, style_tema(PALET_TERANG, true));
    ctx.set_style_of(egui::Theme::Dark, style_tema(PALET_GELAP, false));
    ctx.set_theme(if terang {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
}

// ---------- Ikon vektor garis ----------

#[derive(Clone, Copy, PartialEq)]
enum Ikon {
    Sapu,
    Chip,
    Kotak,
    Info,
    Matahari,
    Bulan,
    Bahasa,
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn gambar_ikon(painter: &egui::Painter, rect: egui::Rect, ikon: Ikon, warna: egui::Color32) {
    let s = egui::Stroke::new(1.8_f32, warna);
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    let p = |fx: f32, fy: f32| egui::pos2(rect.left() + w * fx, rect.top() + h * fy);
    match ikon {
        Ikon::Sapu => {
            painter.line_segment([p(0.68, 0.08), p(0.42, 0.52)], s);
            painter.line_segment([p(0.30, 0.50), p(0.56, 0.62)], s);
            painter.line_segment([p(0.30, 0.50), p(0.14, 0.92)], s);
            painter.line_segment([p(0.42, 0.56), p(0.38, 0.92)], s);
            painter.line_segment([p(0.56, 0.62), p(0.66, 0.92)], s);
            painter.line_segment([p(0.14, 0.92), p(0.66, 0.92)], s);
        }
        Ikon::Chip => {
            painter.rect_stroke(
                egui::Rect::from_center_size(c, egui::vec2(w * 0.52, h * 0.52)),
                1.0,
                s,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                egui::Rect::from_center_size(c, egui::vec2(w * 0.22, h * 0.22)),
                1.0,
                s,
                egui::StrokeKind::Inside,
            );
            for f in [0.32, 0.5, 0.68] {
                painter.line_segment([p(f, 0.06), p(f, 0.24)], s);
                painter.line_segment([p(f, 0.76), p(f, 0.94)], s);
                painter.line_segment([p(0.06, f), p(0.24, f)], s);
                painter.line_segment([p(0.76, f), p(0.94, f)], s);
            }
        }
        Ikon::Kotak => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(0.14, 0.22), p(0.86, 0.86)),
                1.0,
                s,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.14, 0.42), p(0.86, 0.42)], s);
            painter.line_segment([p(0.42, 0.22), p(0.42, 0.42)], s);
            painter.line_segment([p(0.58, 0.22), p(0.58, 0.42)], s);
        }
        Ikon::Info => {
            painter.circle_stroke(c, w * 0.42, s);
            painter.circle_filled(p(0.5, 0.30), 1.8, warna);
            painter.line_segment([p(0.5, 0.44), p(0.5, 0.72)], s);
        }
        Ikon::Matahari => {
            painter.circle_stroke(c, w * 0.24, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let d = egui::vec2(a.cos(), a.sin());
                painter.line_segment([c + d * w * 0.34, c + d * w * 0.46], s);
            }
        }
        Ikon::Bulan => {
            // Bulan sabit: busur luar kiri, busur dalam kanan.
            let luar: Vec<egui::Pos2> = (0..=24)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_3
                        + i as f32 / 24.0 * std::f32::consts::PI * 1.66;
                    c + egui::vec2(a.cos(), a.sin()) * w * 0.40
                })
                .collect();
            painter.add(egui::Shape::line(luar, s));
            let dalam: Vec<egui::Pos2> = (0..=24)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_3
                        + i as f32 / 24.0 * std::f32::consts::PI * 1.66;
                    egui::pos2(c.x + w * 0.18, c.y - h * 0.06)
                        + egui::vec2(a.cos(), a.sin()) * w * 0.32
                })
                .collect();
            painter.add(egui::Shape::line(dalam, s));
        }
        Ikon::Bahasa => {
            painter.circle_stroke(c, w * 0.42, s);
            painter.line_segment([p(0.08, 0.5), p(0.92, 0.5)], s);
            painter.line_segment([p(0.5, 0.08), p(0.5, 0.92)], s);
        }
        Ikon::Minimize => {
            painter.line_segment([p(0.18, 0.55), p(0.82, 0.55)], s);
        }
        Ikon::Maximize => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(0.20, 0.20), p(0.80, 0.80)),
                0.0,
                s,
                egui::StrokeKind::Inside,
            );
        }
        Ikon::Restore => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(0.16, 0.34), p(0.68, 0.86)),
                0.0,
                s,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.34, 0.34), p(0.34, 0.16)], s);
            painter.line_segment([p(0.34, 0.16), p(0.86, 0.16)], s);
            painter.line_segment([p(0.86, 0.16), p(0.86, 0.68)], s);
            painter.line_segment([p(0.86, 0.68), p(0.68, 0.68)], s);
        }
        Ikon::Close => {
            painter.line_segment([p(0.22, 0.22), p(0.78, 0.78)], s);
            painter.line_segment([p(0.78, 0.22), p(0.22, 0.78)], s);
        }
    }
}

// ---------- Aplikasi ----------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Modul {
    Unbloat,
    Driver,
    Cleanup,
    Oem,
    Info,
    About,
}

struct ToolboxApp {
    modul: Modul,
    terang: bool,
    english: bool,
    unbloat: unbloat::UnbloatApp,
    driver: driver::App,
    cleanup: cleanup::CleanupApp,
    logo: Option<egui::TextureHandle>,
    splash_mulai: std::time::Instant,
    splash_selesai: bool,
    serial_visible: bool,
    confirm_serial: bool,
}

impl ToolboxApp {
    fn new() -> Self {
        let unbloat = unbloat::UnbloatApp::new();
        let mut terang = unbloat.tema_terang();
        let mut english = unbloat.bahasa_english();
        if std::env::var("AETHER_TOOLBOX_THEME").as_deref() == Ok("dark") {
            terang = false;
        }
        if std::env::var("AETHER_TOOLBOX_THEME").as_deref() == Ok("light") {
            terang = true;
        }
        if std::env::var("AETHER_TOOLBOX_LANG").as_deref() == Ok("id") {
            english = false;
        }
        if std::env::var("AETHER_TOOLBOX_LANG").as_deref() == Ok("en") {
            english = true;
        }
        let modul = match std::env::var("AETHER_TOOLBOX_MODULE").as_deref() {
            Ok("driver") => Modul::Driver,
            Ok("cleanup") => Modul::Cleanup,
            Ok("oem") => Modul::Oem,
            Ok("info") => Modul::Info,
            Ok("about") => Modul::About,
            _ => Modul::Unbloat,
        };
        let mut unbloat = unbloat;
        if std::env::var("AETHER_TOOLBOX_CATEGORY").as_deref() == Ok("update") {
            unbloat.buka_kategori_update();
        }
        let mut driver = driver::App::new();
        driver.set_prefs(terang, english);
        append_log(&format!(
            "Aether Toolbox {} started. Log file: {}",
            env!("CARGO_PKG_VERSION"),
            toolbox_log_path().display()
        ));
        let splash_selesai = std::env::var("AETHER_TOOLBOX_NO_SPLASH").is_ok()
            || std::env::var("AETHER_TOOLBOX_MODULE").is_ok();
        Self {
            modul,
            terang,
            english,
            unbloat,
            driver,
            cleanup: cleanup::CleanupApp::new(),
            logo: None,
            splash_mulai: std::time::Instant::now(),
            splash_selesai,
            serial_visible: false,
            confirm_serial: false,
        }
    }

    fn palet(&self) -> Palet {
        if self.terang {
            PALET_TERANG
        } else {
            PALET_GELAP
        }
    }

    fn t<'a>(&self, en: &'a str, id: &'a str) -> &'a str {
        if self.english {
            en
        } else {
            id
        }
    }

    fn logo_tex(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        if self.logo.is_none() {
            let image = egui::ColorImage::from_rgba_unmultiplied([LOGO_SIZE, LOGO_SIZE], LOGO_RGBA);
            self.logo = Some(ctx.load_texture("logo-toolbox", image, egui::TextureOptions::LINEAR));
        }
        self.logo.clone().unwrap()
    }

    fn ui_splash(&mut self, ctx: &egui::Context) -> bool {
        const DURASI: f32 = 1.4;
        let lewat = self.splash_mulai.elapsed().as_secs_f32();
        if lewat >= DURASI || ctx.input(|i| i.pointer.any_click()) {
            self.splash_selesai = true;
            return false;
        }
        let palet = self.palet();
        let alfa = (lewat / 0.35).min(1.0) * ((DURASI - lewat) / 0.35).min(1.0);
        let logo = self.logo_tex(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palet.latar))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.28).max(40.0));
                    ui.add(
                        egui::Image::new(&logo)
                            .fit_to_exact_size(egui::vec2(128.0, 128.0))
                            .corner_radius(egui::CornerRadius::same(2))
                            .tint(egui::Color32::from_white_alpha(
                                (alfa.clamp(0.0, 1.0) * 255.0) as u8,
                            )),
                    );
                    ui.add_space(18.0);
                    ui.label(
                        egui::RichText::new("Aether Toolbox")
                            .size(40.0)
                            .strong()
                            .color(palet.teks.gamma_multiply(alfa)),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Aether Studio by Imanuel")
                            .size(16.0)
                            .color(palet.teks_redup.gamma_multiply(alfa)),
                    );
                });
            });
        ctx.request_repaint();
        true
    }

    /// Title bar kustom menyatu dengan header: logo, judul,
    /// navigasi modul, toggle bahasa/tema, tombol jendela.
    /// Tinggi tetap 64 di semua modul, tema, dan bahasa.
    fn ui_titlebar(&mut self, ctx: &egui::Context) {
        let palet = self.palet();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        egui::TopBottomPanel::top("titlebar")
            .exact_height(64.0)
            .frame(
                egui::Frame::new()
                    .fill(palet.latar)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .stroke(egui::Stroke::new(1.0_f32, palet.garis)),
            )
            .show(ctx, |ui| {
                // Area seret di belakang semua kontrol.
                let bar_rect = ui.max_rect();
                let drag = ui.interact(
                    bar_rect,
                    egui::Id::new("titlebar-drag"),
                    egui::Sense::click_and_drag(),
                );
                if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), 44.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let logo = self.logo_tex(ctx);
                        ui.add(
                            egui::Image::new(&logo)
                                .fit_to_exact_size(egui::vec2(42.0, 42.0))
                                .corner_radius(egui::CornerRadius::same(2)),
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(176.0, 44.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    egui::RichText::new("Aether Toolbox")
                                        .size(21.0)
                                        .strong()
                                        .color(palet.teks),
                                );
                                ui.label(
                                    egui::RichText::new("Imanuel \u{00b7} Aether Studio")
                                        .size(12.0)
                                        .color(palet.teks_redup),
                                );
                            },
                        );
                        // Navigasi modul.
                        let nav: [(Modul, Ikon, &str, &str); 6] = [
                            (Modul::Unbloat, Ikon::Sapu, "Unbloat", "Unbloat"),
                            (Modul::Driver, Ikon::Chip, "Driver", "Driver"),
                            (Modul::Cleanup, Ikon::Sapu, "Cleanup", "Bersih"),
                            (Modul::Oem, Ikon::Kotak, "OEM Apps", "Aplikasi OEM"),
                            (Modul::Info, Ikon::Info, "Device Info", "Perangkat"),
                            (Modul::About, Ikon::Info, "About", "Tentang"),
                        ];
                        for (modul, ikon, en, id) in nav {
                            let dipilih = self.modul == modul;
                            let label = self.t(en, id);
                            let (rect, resp) = ui
                                .allocate_exact_size(egui::vec2(124.0, 42.0), egui::Sense::click());
                            let bg = if dipilih {
                                AKSEN
                            } else if resp.hovered() {
                                palet.kartu_hover
                            } else {
                                palet.kontrol
                            };
                            let fg = if dipilih {
                                egui::Color32::WHITE
                            } else {
                                palet.teks
                            };
                            ui.painter().rect_filled(rect, 2.0, bg);
                            ui.painter().rect_stroke(
                                rect,
                                2.0,
                                egui::Stroke::new(
                                    1.0_f32,
                                    if dipilih { AKSEN } else { palet.garis },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            let icon_rect = egui::Rect::from_center_size(
                                egui::pos2(rect.left() + 22.0, rect.center().y),
                                egui::vec2(20.0, 20.0),
                            );
                            gambar_ikon(ui.painter(), icon_rect, ikon, fg);
                            ui.painter().text(
                                egui::pos2(rect.left() + 38.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                label,
                                egui::FontId::new(13.5, egui::FontFamily::Proportional),
                                fg,
                            );
                            if resp.clicked() {
                                self.modul = modul;
                                append_log(&format!("Module opened: {}", en));
                            }
                        }
                        // Kluster kanan: bahasa, tema, tombol jendela.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            // Close, hover merah-oranye khas tema.
                            if tombol_jendela(
                                ui,
                                Ikon::Close,
                                palet,
                                true,
                                self.t("Close", "Tutup"),
                            ) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if tombol_jendela(
                                ui,
                                if maximized {
                                    Ikon::Restore
                                } else {
                                    Ikon::Maximize
                                },
                                palet,
                                false,
                                if maximized {
                                    self.t("Restore", "Pulihkan")
                                } else {
                                    self.t("Maximize", "Maksimalkan")
                                },
                            ) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                            }
                            if tombol_jendela(
                                ui,
                                Ikon::Minimize,
                                palet,
                                false,
                                self.t("Minimize", "Minimalkan"),
                            ) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                            }
                            ui.add_space(10.0);
                            // Toggle tema, ikon saja.
                            let (rect, resp) = ui
                                .allocate_exact_size(egui::vec2(42.0, 42.0), egui::Sense::click());
                            ui.painter().rect_filled(
                                rect,
                                2.0,
                                if resp.hovered() {
                                    palet.kartu_hover
                                } else {
                                    palet.kontrol
                                },
                            );
                            ui.painter().rect_stroke(
                                rect,
                                2.0,
                                egui::Stroke::new(1.0_f32, palet.garis),
                                egui::StrokeKind::Inside,
                            );
                            gambar_ikon(
                                ui.painter(),
                                rect.shrink(11.0),
                                if self.terang {
                                    Ikon::Bulan
                                } else {
                                    Ikon::Matahari
                                },
                                palet.teks,
                            );
                            if resp
                                .on_hover_text(if self.terang {
                                    self.t("Dark theme", "Tema gelap")
                                } else {
                                    self.t("Light theme", "Tema terang")
                                })
                                .clicked()
                            {
                                self.terang = !self.terang;
                                terapkan_tema(ctx, self.terang);
                                simpan_prefs(self.terang, self.english);
                            }
                            // Toggle bahasa EN/ID.
                            let (rect, resp) = ui
                                .allocate_exact_size(egui::vec2(64.0, 42.0), egui::Sense::click());
                            ui.painter().rect_filled(
                                rect,
                                2.0,
                                if resp.hovered() {
                                    palet.kartu_hover
                                } else {
                                    palet.kontrol
                                },
                            );
                            ui.painter().rect_stroke(
                                rect,
                                2.0,
                                egui::Stroke::new(1.0_f32, palet.garis),
                                egui::StrokeKind::Inside,
                            );
                            let icon_rect = egui::Rect::from_center_size(
                                egui::pos2(rect.left() + 18.0, rect.center().y),
                                egui::vec2(18.0, 18.0),
                            );
                            gambar_ikon(ui.painter(), icon_rect, Ikon::Bahasa, palet.teks);
                            ui.painter().text(
                                egui::pos2(rect.left() + 32.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                if self.english { "EN" } else { "ID" },
                                egui::FontId::new(14.0, egui::FontFamily::Monospace),
                                palet.teks,
                            );
                            if resp
                                .on_hover_text(if self.english {
                                    "Bahasa Indonesia"
                                } else {
                                    "English"
                                })
                                .clicked()
                            {
                                self.english = !self.english;
                                simpan_prefs(self.terang, self.english);
                            }
                        });
                    },
                );
            });
    }

    /// Resize dari tepi dan sudut, karena dekorasi bawaan mati.
    fn ui_resize_edges(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let rect = ctx.screen_rect();
        let e = 6.0;
        let c = 14.0;
        use egui::ResizeDirection as D;
        let zones: [(egui::Rect, D, egui::CursorIcon); 8] = [
            (
                egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + e)),
                D::North,
                egui::CursorIcon::ResizeNorth,
            ),
            (
                egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - e), rect.max),
                D::South,
                egui::CursorIcon::ResizeSouth,
            ),
            (
                egui::Rect::from_min_max(rect.min, egui::pos2(rect.left() + e, rect.bottom())),
                D::West,
                egui::CursorIcon::ResizeWest,
            ),
            (
                egui::Rect::from_min_max(egui::pos2(rect.right() - e, rect.top()), rect.max),
                D::East,
                egui::CursorIcon::ResizeEast,
            ),
            (
                egui::Rect::from_min_size(rect.min, egui::vec2(c, c)),
                D::NorthWest,
                egui::CursorIcon::ResizeNorthWest,
            ),
            (
                egui::Rect::from_min_size(
                    egui::pos2(rect.right() - c, rect.top()),
                    egui::vec2(c, c),
                ),
                D::NorthEast,
                egui::CursorIcon::ResizeNorthEast,
            ),
            (
                egui::Rect::from_min_size(
                    egui::pos2(rect.left(), rect.bottom() - c),
                    egui::vec2(c, c),
                ),
                D::SouthWest,
                egui::CursorIcon::ResizeSouthWest,
            ),
            (
                egui::Rect::from_min_size(
                    egui::pos2(rect.right() - c, rect.bottom() - c),
                    egui::vec2(c, c),
                ),
                D::SouthEast,
                egui::CursorIcon::ResizeSouthEast,
            ),
        ];
        egui::Area::new(egui::Id::new("resize-edges"))
            .fixed_pos(rect.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for (zone, dir, cursor) in zones {
                    let resp = ui.interact(
                        zone,
                        egui::Id::new(("resize", dir as u8)),
                        egui::Sense::drag(),
                    );
                    if resp.hovered() || resp.dragged() {
                        ctx.set_cursor_icon(cursor);
                    }
                    if resp.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                    }
                }
            });
    }

    fn ui_info(&mut self, ctx: &egui::Context) {
        let palet = self.palet();
        // Log bawah sama seperti modul Driver.
        egui::TopBottomPanel::bottom("info-log")
            .exact_height(64.0)
            .frame(
                egui::Frame::new()
                    .fill(palet.latar)
                    .inner_margin(egui::Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "LOG  {}",
                        toolbox_log_path().display()
                    ))
                    .size(12.0)
                    .family(egui::FontFamily::Monospace)
                    .color(palet.teks_redup),
                );
                ui.label(
                    egui::RichText::new(self.t(
                        "The serial is masked in the log and never sent anywhere by this app.",
                        "Serial tersamar di log dan tidak pernah dikirim ke mana pun oleh aplikasi ini.",
                    ))
                    .size(12.5)
                    .color(palet.teks_redup),
                );
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palet.latar)
                    .inner_margin(egui::Margin::symmetric(20, 14)),
            )
            .show(ctx, |ui| {
                if cfg!(not(windows)) {
                    ui.label(
                        egui::RichText::new(self.t(
                            "Demo mode: values below are examples, real detection only works on Windows.",
                            "Mode demo: nilai di bawah contoh, deteksi nyata hanya bekerja di Windows.",
                        ))
                        .size(13.0)
                        .color(KUNING),
                    );
                    ui.add_space(6.0);
                }
                ui.label(
                    egui::RichText::new(self.t("DEVICE INFO", "INFO PERANGKAT"))
                        .size(13.0)
                        .monospace()
                        .strong()
                        .color(palet.teks_redup),
                );
                ui.add_space(8.0);
                if !self.driver.scanned() {
                    ui.label(
                        egui::RichText::new(self.t(
                            "Not scanned yet. Scan reads manufacturer, model, serial, Windows, CPU, RAM, GPU, and driver status in one pass.",
                            "Belum dipindai. Pindaian membaca manufacturer, model, serial, Windows, CPU, RAM, GPU, dan status driver dalam satu jalan.",
                        ))
                        .color(palet.teks_redup),
                    );
                    ui.add_space(10.0);
                    let label = if self.driver.scanning() {
                        self.t("Scanning...", "Memindai...")
                    } else {
                        self.t("Scan device", "Pindai perangkat")
                    };
                    if ui
                        .add_enabled(
                            !self.driver.scanning(),
                            egui::Button::new(
                                egui::RichText::new(label).color(egui::Color32::WHITE),
                            )
                            .fill(AKSI_UTAMA)
                            .corner_radius(2.0)
                            .min_size(egui::vec2(220.0, 44.0)),
                        )
                        .clicked()
                    {
                        self.driver.start_scan();
                    }
                    return;
                }
                let system = self.driver.system().clone();
                let brand = driver::oem::normalize_manufacturer(&system.manufacturer);
                let devices = self.driver.devices();
                let total = devices.len();
                let problem = devices
                    .iter()
                    .filter(|d| d.status == DeviceStatus::Problem)
                    .count();
                let missing = devices
                    .iter()
                    .filter(|d| d.status == DeviceStatus::MissingDriver)
                    .count();
                let kosong = self.t("not detected", "tidak terdeteksi").to_string();
                let nilai = |v: &str| {
                    if v.trim().is_empty() {
                        kosong.clone()
                    } else {
                        v.to_string()
                    }
                };
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let rows: Vec<(String, String)> = vec![
                        (
                            self.t("Manufacturer", "Manufacturer").to_string(),
                            nilai(&brand),
                        ),
                        (self.t("Model", "Model").to_string(), nilai(&system.model)),
                        (
                            self.t("Windows", "Windows").to_string(),
                            nilai(&system.windows),
                        ),
                        ("CPU".to_string(), nilai(&system.cpu)),
                        ("RAM".to_string(), nilai(&system.ram)),
                        ("GPU".to_string(), nilai(&system.gpu)),
                        (
                            self.t("Drivers", "Driver").to_string(),
                            if self.english {
                                format!(
                                    "{} devices, {} with problems, {} missing a driver",
                                    total, problem, missing
                                )
                            } else {
                                format!(
                                    "{} perangkat, {} bermasalah, {} driver hilang",
                                    total, problem, missing
                                )
                            },
                        ),
                    ];
                    for (label, value) in rows {
                        baris_info(ui, palet, &label, &value, None);
                    }
                    // Serial termasking dengan Show/Hide/Copy.
                    let serial_label_text = serial_label(&brand).to_string();
                    let serial_value = if system.serial.is_empty() {
                        kosong.clone()
                    } else if self.serial_visible {
                        system.serial.clone()
                    } else {
                        mask_serial(&system.serial)
                    };
                    let mut aksi_serial: Option<&str> = None;
                    egui::Frame::new()
                        .fill(palet.kartu)
                        .stroke(egui::Stroke::new(1.0_f32, palet.garis))
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(200.0, 24.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(&serial_label_text)
                                                .size(12.5)
                                                .monospace()
                                                .color(palet.teks_redup),
                                        );
                                    },
                                );
                                ui.label(
                                    egui::RichText::new(&serial_value)
                                        .size(15.0)
                                        .family(egui::FontFamily::Monospace)
                                        .color(palet.teks),
                                );
                                if !system.serial.is_empty() {
                                    if ui
                                        .small_button(if self.serial_visible {
                                            self.t("Hide", "Sembunyikan")
                                        } else {
                                            self.t("Show", "Tampilkan")
                                        })
                                        .clicked()
                                    {
                                        aksi_serial = Some("toggle");
                                    }
                                    if ui
                                        .small_button(self.t("Copy", "Salin"))
                                        .clicked()
                                    {
                                        aksi_serial = Some("copy");
                                    }
                                }
                            });
                        });
                    match aksi_serial {
                        Some("toggle") => self.serial_visible = !self.serial_visible,
                        Some("copy") => {
                            ui.ctx().copy_text(system.serial.clone());
                            append_log("Serial copied by user (value not logged)");
                        }
                        _ => {}
                    }
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(self.t(
                            "Drivers match by hardware ID and OEM apps by manufacturer and model. The serial only helps the vendor support page show the exact configuration and warranty.",
                            "Driver dicocokkan dengan ID perangkat keras dan aplikasi OEM dengan manufacturer dan model. Serial hanya membantu halaman dukungan vendor menampilkan konfigurasi persis dan garansi.",
                        ))
                        .size(12.5)
                        .color(palet.teks_redup),
                    );
                    ui.add_space(12.0);
                    if let Some(page) = driver::oem::support_page(&brand) {
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(self.t(
                                        "Open vendor support page",
                                        "Buka halaman dukungan vendor",
                                    ))
                                    .fill(palet.kontrol)
                                    .corner_radius(2.0)
                                    .min_size(egui::vec2(280.0, 42.0)),
                                )
                                .clicked()
                            {
                                self.driver.open_url(&page.url.clone());
                            }
                            if !page.serial_url.is_empty() && !system.serial.is_empty() {
                                let label = if self.confirm_serial {
                                    self.t(
                                        "Click again to confirm sending serial",
                                        "Klik lagi untuk konfirmasi kirim serial",
                                    )
                                } else {
                                    self.t(
                                        "Open support with serial",
                                        "Buka dukungan dengan serial",
                                    )
                                };
                                if ui
                                    .add(
                                        egui::Button::new(label)
                                            .fill(palet.kontrol)
                                            .corner_radius(2.0)
                                            .min_size(egui::vec2(320.0, 42.0)),
                                    )
                                    .clicked()
                                {
                                    if self.confirm_serial {
                                        self.confirm_serial = false;
                                        let url =
                                            page.serial_url.replace("{serial}", &system.serial);
                                        append_log(
                                            "User confirmed opening vendor support with serial",
                                        );
                                        self.driver.open_url(&url);
                                    } else {
                                        self.confirm_serial = true;
                                    }
                                }
                            }
                        });
                    }
                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new(self.t("Scan again", "Pindai lagi"))
                                .fill(palet.kontrol)
                                .corner_radius(2.0)
                                .min_size(egui::vec2(180.0, 42.0)),
                        )
                        .clicked()
                    {
                        self.driver.start_scan();
                    }
                    if problem + missing > 0 {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(self.t(
                                "Some devices need attention. Open the Driver module to find official drivers.",
                                "Ada perangkat yang butuh perhatian. Buka modul Driver untuk mencari driver resmi.",
                            ))
                            .color(HIJAU),
                        );
                    }
                });
            });
    }

    fn ui_about(&mut self, ctx: &egui::Context) {
        let palet = self.palet();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palet.latar)
                    .inner_margin(egui::Margin::symmetric(20, 14)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let logo = self.logo_tex(ctx);
                        ui.add(
                            egui::Image::new(&logo)
                                .fit_to_exact_size(egui::vec2(72.0, 72.0))
                                .corner_radius(egui::CornerRadius::same(2)),
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("Aether Toolbox")
                                    .size(30.0)
                                    .strong()
                                    .color(palet.teks),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {}",
                                    self.t("Version", "Versi"),
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .size(14.0)
                                .color(palet.teks_redup),
                            );
                            ui.label(
                                egui::RichText::new("Aether Studio by Imanuel")
                                    .size(14.0)
                                    .color(palet.teks_redup),
                            );
                            ui.label(
                                egui::RichText::new(self.t(
                                    "Core modules tested on Windows 10 22H2; Cleanup ready to test, not yet proven",
                                    "Modul inti diuji di Windows 10 22H2; Cleanup siap dites, belum terbukti",
                                ))
                                .size(13.0)
                                .strong()
                                .color(HIJAU),
                            );
                        });
                    });
                    ui.add_space(14.0);
                    ui.label(
                        egui::RichText::new(self.t(
                            "One lightweight Windows toolbox: debloat, official drivers, cleanup, OEM companion apps, and device info, in a single exe. Everything is manual, nothing installs or removes itself.",
                            "Satu kotak perkakas Windows yang ringan: debloat, driver resmi, bersih-bersih, aplikasi pendukung OEM, dan info perangkat, dalam satu exe. Semua manual, tidak ada yang memasang atau menghapus sendiri.",
                        ))
                        .size(15.0)
                        .color(palet.teks),
                    );
                    ui.add_space(14.0);
                    let modul: [(&str, &str, &str, &str); 5] = [
                        (
                            "Unbloat",
                            "Unbloat",
                            "Remove bloatware for real, calm telemetry, download Brave, and set the Windows Update mode: Normal, Recommended Half, Recommended Full, No Auto Update, or Fully Off.",
                            "Hapus bloatware sampai bersih, tenangkan telemetri, unduh Brave, dan atur mode Windows Update: Normal, Rekomendasi Half, Rekomendasi Full, Tanpa Update Otomatis, atau Full mati.",
                        ),
                        (
                            "Driver",
                            "Driver",
                            "Scan devices, list official Microsoft Update Catalog drivers matched by hardware ID, copy download links, export the list as text, or clean install one driver at a time with version verification.",
                            "Pindai perangkat, tampilkan daftar driver resmi Microsoft Update Catalog yang dicocokkan dengan ID perangkat keras, salin tautan unduhan, ekspor daftar sebagai teks, atau clean install satu driver sekali jalan dengan verifikasi versi.",
                        ),
                        (
                            "Cleanup",
                            "Bersih",
                            "Disk cleaner with preview and disk map, startup manager, Game/Work speed profile, context menu manager, and winget upgrades with an optional weekly schedule. Manual; toggles and profiles are reversible and verified, disk cleaning and Recycle Bin emptying are permanent. No background service.",
                            "Pembersih disk dengan preview dan peta disk, manajer startup, profil kecepatan Game/Work, manajer menu klik kanan, dan upgrade winget dengan jadwal mingguan opsional. Manual; toggle dan profil bisa dibalik dan diverifikasi, pembersihan disk dan pengosongan Recycle Bin permanen. Tanpa background service.",
                        ),
                        (
                            "OEM Apps",
                            "Aplikasi OEM",
                            "Companion apps for your brand and model, only from official vendor links, for all brands in the catalog.",
                            "Aplikasi pendukung untuk merek dan model kamu, hanya dari tautan resmi vendor, untuk semua brand di katalog.",
                        ),
                        (
                            "Device Info",
                            "Info Perangkat",
                            "Manufacturer, model, masked serial, Windows version, CPU, RAM, GPU, and driver summary.",
                            "Manufacturer, model, serial tersamar, versi Windows, CPU, RAM, GPU, dan ringkasan driver.",
                        ),
                    ];
                    for (en_nama, id_nama, en, id) in modul {
                        egui::Frame::new()
                            .fill(palet.kartu)
                            .stroke(egui::Stroke::new(1.0_f32, palet.garis))
                            .corner_radius(2.0)
                            .inner_margin(egui::Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new(self.t(en_nama, id_nama))
                                        .size(16.0)
                                        .strong()
                                        .color(palet.teks),
                                );
                                ui.label(
                                    egui::RichText::new(self.t(en, id))
                                        .size(14.0)
                                        .color(palet.teks_redup),
                                );
                            });
                        ui.add_space(8.0);
                    }
                    ui.add_space(6.0);
                    baris_info(
                        ui,
                        palet,
                        self.t("Technology", "Teknologi"),
                        self.t(
                            "Rust, one exe, egui interface. Installer and portable builds, no bundled browser.",
                            "Rust, satu exe, antarmuka egui. Ada versi installer dan portable, tanpa browser tertanam.",
                        ),
                        None,
                    );
                    baris_info(
                        ui,
                        palet,
                        self.t("Official sources", "Sumber resmi"),
                        self.t(
                            "Drivers come from Microsoft Update Catalog. OEM apps come from official vendor links only. The serial number is never sent anywhere and is masked in the log. The Unbloat and Driver modules were tested on Windows 10 22H2 on Imanuel\u{2019}s laptop; this combined Toolbox build is awaiting its device test.",
                            "Driver berasal dari Microsoft Update Catalog. Aplikasi OEM hanya dari tautan resmi vendor. Serial number tidak pernah dikirim ke mana pun dan tersamar di log. Modul Unbloat dan Driver sudah diuji di Windows 10 22H2 di laptop Imanuel; build gabungan Toolbox ini menunggu tes perangkatnya.",
                        ),
                        None,
                    );
                    baris_info(
                        ui,
                        palet,
                        self.t("License", "Lisensi"),
                        "MIT License, Copyright (c) 2026 Imanuel",
                        None,
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(self.t("LINKS", "TAUTAN"))
                            .size(12.5)
                            .monospace()
                            .strong()
                            .color(palet.teks_redup),
                    );
                    ui.add_space(6.0);
                    let tautan: [(&str, &str, &str); 4] = [
                        (
                            "GitHub leunami-onyx",
                            "GitHub leunami-onyx",
                            "https://github.com/leunami-onyx",
                        ),
                        (
                            "Web profile",
                            "Web profile",
                            "https://is.gd/imnlvfx",
                        ),
                        (
                            "Web profile (direct)",
                            "Web profile (langsung)",
                            "https://leunami-onyx.github.io/imanuel-profile/",
                        ),
                        (
                            "Unbloat repository (predecessor, to be archived)",
                            "Repo Unbloat (pendahulu, akan diarsipkan)",
                            "https://github.com/leunami-onyx/unbloat",
                        ),
                    ];
                    for (en, id, url) in tautan {
                        ui.horizontal(|ui| {
                            ui.hyperlink_to(
                                egui::RichText::new(self.t(en, id)).size(14.5),
                                url,
                            );
                            ui.label(
                                egui::RichText::new(url)
                                    .size(12.5)
                                    .family(egui::FontFamily::Monospace)
                                    .color(palet.teks_redup),
                            );
                        });
                        ui.add_space(4.0);
                    }
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            self.t("Log file", "File log"),
                            toolbox_log_path().display()
                        ))
                        .size(13.0)
                        .family(egui::FontFamily::Monospace)
                        .color(palet.teks_redup),
                    );
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(self.t("Open log folder", "Buka folder log"))
                                .fill(palet.kontrol)
                                .corner_radius(2.0)
                                .min_size(egui::vec2(220.0, 42.0)),
                        )
                        .clicked()
                    {
                        let dir = toolbox_log_path()
                            .parent()
                            .map(|p| p.to_path_buf())
                            .unwrap_or_else(std::env::temp_dir);
                        append_log("User opened the log folder from About");
                        #[cfg(windows)]
                        {
                            let _ = std::process::Command::new("explorer.exe")
                                .arg(&dir)
                                .spawn();
                        }
                        #[cfg(not(windows))]
                        {
                            let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                        }
                    }
                });
            });
    }
}

fn baris_info(ui: &mut egui::Ui, palet: Palet, label: &str, value: &str, _extra: Option<()>) {
    egui::Frame::new()
        .fill(palet.kartu)
        .stroke(egui::Stroke::new(1.0_f32, palet.garis))
        .corner_radius(2.0)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(200.0, 24.0), egui::Sense::hover());
                ui.painter().text(
                    egui::pos2(rect.left(), rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::new(12.5, egui::FontFamily::Monospace),
                    palet.teks_redup,
                );
                ui.add(
                    egui::Label::new(egui::RichText::new(value).size(15.0).color(palet.teks))
                        .wrap(),
                );
            });
        });
    ui.add_space(8.0);
}

/// Tombol jendela 46x42, ikon vektor di tengah, hover jelas.
/// Close hover merah-oranye khas tema dengan ikon putih.
fn tombol_jendela(ui: &mut egui::Ui, ikon: Ikon, palet: Palet, close: bool, tooltip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(46.0, 42.0), egui::Sense::click());
    let hovered = resp.hovered();
    let bg = if close && hovered {
        AKSI_UTAMA
    } else if hovered {
        palet.kartu_hover
    } else {
        palet.kontrol
    };
    let fg = if close && hovered {
        egui::Color32::WHITE
    } else {
        palet.teks
    };
    ui.painter().rect_filled(rect, 2.0, bg);
    ui.painter().rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0_f32, palet.garis),
        egui::StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(16.0, 16.0));
    gambar_ikon(ui.painter(), icon_rect, ikon, fg);
    resp.on_hover_text(tooltip).clicked()
}

impl eframe::App for ToolboxApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        winframe::maintain(frame);
        terapkan_tema(ctx, self.terang);
        // Samakan tema dan bahasa kedua modul dengan shell.
        self.unbloat.set_prefs(self.terang, self.english, ctx);
        self.driver.set_prefs(self.terang, self.english);
        self.cleanup.set_prefs(self.terang, self.english);
        // Proses latar tetap dipoll walau modulnya tidak dibuka.
        self.unbloat.poll_channels(ctx);
        self.driver.poll_events();
        self.cleanup.poll();
        if !self.splash_selesai {
            self.ui_titlebar(ctx);
            if self.ui_splash(ctx) {
                self.ui_resize_edges(ctx);
                return;
            }
        }
        self.ui_titlebar(ctx);
        match self.modul {
            Modul::Unbloat => self.unbloat.ui(ctx),
            Modul::Driver => {
                self.driver.set_view(driver::View::Drivers);
                self.driver.ui(ctx);
            }
            Modul::Cleanup => self.cleanup.ui(ctx),
            Modul::Oem => {
                self.driver.set_view(driver::View::Oem);
                self.driver.ui(ctx);
            }
            Modul::Info => self.ui_info(ctx),
            Modul::About => self.ui_about(ctx),
        }
        self.ui_resize_edges(ctx);
    }
}

fn main() -> eframe::Result {
    if let Some(code) = installer::handle_args() {
        std::process::exit(code);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: LOGO_RGBA.to_vec(),
                width: LOGO_SIZE as u32,
                height: LOGO_SIZE as u32,
            })
            // 700px tall fits a 1366x768 work area (738px) without
            // the bottom of the window falling off-screen.
            .with_inner_size([1280.0, 700.0])
            .with_min_inner_size([1100.0, 680.0])
            .with_decorations(false)
            .with_title("Aether Toolbox"),
        ..Default::default()
    };
    eframe::run_native(
        "Aether Toolbox",
        options,
        Box::new(|cc| {
            let mut app = ToolboxApp::new();
            terapkan_tema(&cc.egui_ctx, app.terang);
            app.unbloat.start_status_scan();
            if std::env::var("AETHER_TOOLBOX_DEMO").is_ok() {
                app.driver.start_scan();
            }
            Ok(Box::new(app))
        }),
    )
}
