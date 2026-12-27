pub mod catalog;
pub mod install;
pub mod lang;
pub mod model;
pub mod oem;
pub mod scan;

use catalog::Candidate;
use eframe::egui;
use lang::{strings, Lang};
use model::{
    candidate_list_height, classify_check_outcome, classify_update, clean_install_available,
    clean_install_button_state, compare_versions, installed_version_unknown, CheckOutcome,
    CleanInstallButton, hwid_variants, mask_serial, normalize_hwid, serial_label, Device,
    DeviceStatus, SystemInfo, UpdateState,
};
use std::cmp::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};

const LOGO_RGBA: &[u8] = include_bytes!("../../assets/logo.rgba");
const LOGO_SIZE: usize = 128;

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
const MERAH: egui::Color32 = egui::Color32::from_rgb(200, 52, 36);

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
    v.error_fg_color = MERAH;
    v.selection.bg_fill = AKSEN;
    v.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
    v.window_stroke = egui::Stroke::new(1.0_f32, palet.garis);
    v.window_corner_radius = egui::CornerRadius::same(2);
    v.menu_corner_radius = egui::CornerRadius::same(2);
    v.window_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: egui::Color32::from_black_alpha(70),
    };
    v.popup_shadow = egui::Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: egui::Color32::from_black_alpha(60),
    };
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
    // Kedua sisi tema diisi metrik yang sama, tema aktif dikunci
    // ke pilihan pengguna. Beralih tema hanya mengganti warna.
    ctx.set_style_of(egui::Theme::Light, style_tema(PALET_TERANG, true));
    ctx.set_style_of(egui::Theme::Dark, style_tema(PALET_GELAP, false));
    ctx.set_theme(if terang {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
}

// ---------- Ikon vektor garis, hitam di terang, krem di gelap ----------
#[derive(Clone, Copy, PartialEq)]
enum Ikon {
    Pindai,
    Cari,
    Unduh,
    Matahari,
    Bulan,
    Bahasa,
    Perisai,
    Centang,
    Peringatan,
    Chip,
}

fn gambar_ikon(painter: &egui::Painter, rect: egui::Rect, ikon: Ikon, warna: egui::Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.32;
    let stroke = egui::Stroke::new(1.8_f32, warna);
    match ikon {
        Ikon::Pindai => {
            // Panah melingkar.
            let mut points = Vec::new();
            for i in 0..=20 {
                let a = -0.4 + (i as f32 / 20.0) * std::f32::consts::TAU * 0.82;
                points.push(egui::pos2(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            painter.add(egui::Shape::line(points, stroke));
            let tip = egui::pos2(c.x + r * 0.92, c.y - r * 0.39);
            painter.line_segment([tip, egui::pos2(tip.x - r * 0.55, tip.y - r * 0.1)], stroke);
            painter.line_segment([tip, egui::pos2(tip.x - r * 0.1, tip.y + r * 0.55)], stroke);
        }
        Ikon::Cari => {
            painter.circle_stroke(egui::pos2(c.x - r * 0.25, c.y - r * 0.25), r * 0.75, stroke);
            painter.line_segment(
                [
                    egui::pos2(c.x + r * 0.3, c.y + r * 0.3),
                    egui::pos2(c.x + r, c.y + r),
                ],
                stroke,
            );
        }
        Ikon::Unduh => {
            painter.line_segment(
                [egui::pos2(c.x, c.y - r), egui::pos2(c.x, c.y + r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - r * 0.5, c.y),
                    egui::pos2(c.x, c.y + r * 0.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x + r * 0.5, c.y),
                    egui::pos2(c.x, c.y + r * 0.5),
                ],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(c.x - r, c.y + r), egui::pos2(c.x + r, c.y + r)],
                stroke,
            );
        }
        Ikon::Matahari => {
            painter.circle_stroke(c, r * 0.55, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                painter.line_segment(
                    [
                        egui::pos2(c.x + r * 0.8 * a.cos(), c.y + r * 0.8 * a.sin()),
                        egui::pos2(c.x + r * 1.1 * a.cos(), c.y + r * 1.1 * a.sin()),
                    ],
                    stroke,
                );
            }
        }
        Ikon::Bulan => {
            let mut points = Vec::new();
            for i in 0..=24 {
                let a = std::f32::consts::FRAC_PI_2 + (i as f32 / 24.0) * std::f32::consts::PI;
                points.push(egui::pos2(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            for i in 0..=24 {
                let a = -std::f32::consts::FRAC_PI_2 - (i as f32 / 24.0) * std::f32::consts::PI;
                points.push(egui::pos2(
                    c.x + r * 0.45 + r * 0.72 * a.cos(),
                    c.y + r * a.sin(),
                ));
            }
            painter.add(egui::Shape::line(points, stroke));
        }
        Ikon::Bahasa => {
            painter.circle_stroke(c, r, stroke);
            painter.line_segment([egui::pos2(c.x - r, c.y), egui::pos2(c.x + r, c.y)], stroke);
            let mut points = Vec::new();
            for i in 0..=20 {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 20.0) * std::f32::consts::TAU;
                points.push(egui::pos2(c.x + r * 0.45 * a.cos(), c.y + r * a.sin()));
            }
            painter.add(egui::Shape::line(points, stroke));
        }
        Ikon::Perisai => {
            let points = vec![
                egui::pos2(c.x, c.y - r),
                egui::pos2(c.x + r * 0.8, c.y - r * 0.65),
                egui::pos2(c.x + r * 0.8, c.y + r * 0.15),
                egui::pos2(c.x, c.y + r),
                egui::pos2(c.x - r * 0.8, c.y + r * 0.15),
                egui::pos2(c.x - r * 0.8, c.y - r * 0.65),
                egui::pos2(c.x, c.y - r),
            ];
            painter.add(egui::Shape::line(points, stroke));
        }
        Ikon::Centang => {
            painter.line_segment(
                [
                    egui::pos2(c.x - r, c.y + r * 0.1),
                    egui::pos2(c.x - r * 0.25, c.y + r * 0.75),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - r * 0.25, c.y + r * 0.75),
                    egui::pos2(c.x + r, c.y - r * 0.7),
                ],
                stroke,
            );
        }
        Ikon::Peringatan => {
            let points = vec![
                egui::pos2(c.x, c.y - r),
                egui::pos2(c.x + r, c.y + r * 0.8),
                egui::pos2(c.x - r, c.y + r * 0.8),
                egui::pos2(c.x, c.y - r),
            ];
            painter.add(egui::Shape::line(points, stroke));
            painter.line_segment(
                [
                    egui::pos2(c.x, c.y - r * 0.25),
                    egui::pos2(c.x, c.y + r * 0.3),
                ],
                stroke,
            );
            painter.circle_filled(egui::pos2(c.x, c.y + r * 0.55), 1.6, warna);
        }
        Ikon::Chip => {
            let kotak = egui::Rect::from_center_size(c, egui::vec2(r * 1.3, r * 1.3));
            painter.rect_stroke(kotak, 0.0, stroke, egui::StrokeKind::Inside);
            for i in -1..=1 {
                let offset = i as f32 * r * 0.45;
                painter.line_segment(
                    [
                        egui::pos2(c.x + offset, c.y - r * 0.65),
                        egui::pos2(c.x + offset, c.y - r),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(c.x + offset, c.y + r * 0.65),
                        egui::pos2(c.x + offset, c.y + r),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(c.x - r * 0.65, c.y + offset),
                        egui::pos2(c.x - r, c.y + offset),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(c.x + r * 0.65, c.y + offset),
                        egui::pos2(c.x + r, c.y + offset),
                    ],
                    stroke,
                );
            }
        }
    }
}

// ---------- Kejadian dari thread pekerja ----------
enum WorkerEvent {
    Log(String),
    ScanDone(Result<(SystemInfo, Vec<Device>), String>),
    OemDownloadDone {
        name: String,
        result: Result<std::path::PathBuf, String>,
    },
    SearchDone {
        instance_id: String,
        result: Result<Vec<Candidate>, String>,
    },
    UpdateCheckDone {
        generation: u64,
        hwid: String,
        instance_ids: Vec<String>,
        result: Result<Vec<Candidate>, String>,
        from_cache: bool,
    },
    LinkDone {
        update_id: String,
        result: Result<String, String>,
    },
    InstallDone {
        instance_id: String,
        result: Result<String, String>,
    },
    ExportDone {
        result: Result<
            (
                std::path::PathBuf,
                std::collections::HashMap<String, String>,
            ),
            String,
        >,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Updates,
    Missing,
    Problems,
    UpToDate,
}

#[derive(Clone)]
struct DriverCheck {
    state: UpdateState,
    candidates: Vec<Candidate>,
}

#[derive(Clone)]
struct ExportRow {
    device: Device,
    state: UpdateState,
    candidate: Option<Candidate>,
}

fn export_rank(state: UpdateState) -> u8 {
    match state {
        UpdateState::UpdateAvailable => 0,
        UpdateState::Missing => 1,
        UpdateState::CheckFailed => 2,
        UpdateState::UnknownVersion => 3,
        UpdateState::Checking => 4,
        UpdateState::NoCatalog => 5,
        UpdateState::NotChecked => 6,
        UpdateState::Skipped => 7,
        UpdateState::UpToDate => 8,
    }
}

fn export_status(state: UpdateState, indonesian: bool) -> &'static str {
    match (state, indonesian) {
        (UpdateState::UpdateAvailable, false) => "Update available",
        (UpdateState::UpdateAvailable, true) => "Perlu update",
        (UpdateState::Missing, false) => "Missing driver",
        (UpdateState::Missing, true) => "Driver hilang",
        (UpdateState::UpToDate, false) => "Up to date",
        (UpdateState::UpToDate, true) => "Sudah terbaru",
        (UpdateState::Checking, false) => "Checking",
        (UpdateState::Checking, true) => "Sedang dicek",
        (UpdateState::NoCatalog, false) => "Not in catalog",
        (UpdateState::NoCatalog, true) => "Tidak ada di katalog",
        (UpdateState::CheckFailed, false) => "Check failed",
        (UpdateState::CheckFailed, true) => "Gagal dicek",
        (UpdateState::UnknownVersion, false) => "Installed version unknown",
        (UpdateState::UnknownVersion, true) => "Versi terpasang tidak diketahui",
        (UpdateState::Skipped, false) => "Skipped",
        (UpdateState::Skipped, true) => "Dilewati",
        (UpdateState::NotChecked, false) => "Not checked yet",
        (UpdateState::NotChecked, true) => "Belum dicek",
    }
}

fn build_export_text(
    system: &SystemInfo,
    rows: &[ExportRow],
    links: &std::collections::HashMap<String, String>,
    indonesian: bool,
) -> String {
    let mut out = String::new();
    out.push_str(if indonesian {
        "Aether Toolbox - Daftar Driver\n"
    } else {
        "Aether Toolbox - Driver List\n"
    });
    out.push_str(&format!(
        "{}: {} {}\n",
        if indonesian { "PC" } else { "PC" },
        system.manufacturer,
        system.model
    ));
    out.push_str(if indonesian {
        "Sumber tautan: Microsoft Update Catalog. Clean install tersedia per driver di aplikasi.\n\n"
    } else {
        "Link source: Microsoft Update Catalog. Clean install is available per driver in the app.\n\n"
    });
    for row in rows {
        let device = &row.device;
        out.push_str(&format!(
            "[{}] {}\n",
            export_status(row.state, indonesian),
            device.name
        ));
        out.push_str(&format!(
            "  {}: {} | {}: {} | {}: {}\n",
            if indonesian { "Terpasang" } else { "Installed" },
            if device.driver_version.is_empty() {
                "-"
            } else {
                &device.driver_version
            },
            if indonesian { "Kelas" } else { "Class" },
            if device.class.is_empty() {
                "-"
            } else {
                &device.class
            },
            if indonesian { "Penyedia" } else { "Provider" },
            if device.driver_provider.is_empty() {
                "-"
            } else {
                &device.driver_provider
            },
        ));
        if let Some(candidate) = &row.candidate {
            out.push_str(&format!(
                "  {}: {} ({}) - {}\n",
                if indonesian { "Kandidat" } else { "Candidate" },
                candidate.version,
                candidate.date,
                candidate.title
            ));
            let link = candidate
                .download_url
                .as_ref()
                .or_else(|| links.get(&candidate.update_id));
            out.push_str(&format!(
                "  {}: {}\n",
                if indonesian {
                    "Tautan unduhan"
                } else {
                    "Download link"
                },
                link.map(|s| s.as_str()).unwrap_or("-")
            ));
        } else {
            out.push_str(&format!(
                "  {}: -\n",
                if indonesian {
                    "Tautan unduhan"
                } else {
                    "Download link"
                }
            ));
        }
        out.push_str(&format!(
            "  {}: {}\n\n",
            if indonesian {
                "ID perangkat keras"
            } else {
                "Hardware ID"
            },
            device.primary_hwid().unwrap_or("-")
        ));
    }
    out
}

fn export_driver_list(
    system: &SystemInfo,
    rows: &[ExportRow],
    indonesian: bool,
) -> Result<
    (
        std::path::PathBuf,
        std::collections::HashMap<String, String>,
    ),
    String,
> {
    let mut links: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut wanted: Vec<String> = Vec::new();
    for row in rows {
        if let Some(candidate) = &row.candidate {
            if let Some(url) = &candidate.download_url {
                links.insert(candidate.update_id.clone(), url.clone());
            } else if !wanted.contains(&candidate.update_id) {
                wanted.push(candidate.update_id.clone());
            }
        }
    }
    // Minta tautan resmi katalog, empat pekerja. Ini hanya
    // membaca tautan, paket driver tidak diunduh.
    let chunks: Vec<Vec<String>> = (0..4)
        .map(|i| {
            wanted
                .iter()
                .skip(i)
                .step_by(4)
                .cloned()
                .collect::<Vec<_>>()
        })
        .filter(|c| !c.is_empty())
        .collect();
    let resolved: Vec<(String, String)> = std::thread::scope(|scope| {
        let handles: Vec<_> = chunks
            .into_iter()
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .into_iter()
                        .filter_map(|update_id| {
                            catalog::download_links(&update_id)
                                .ok()
                                .and_then(|files| files.into_iter().next())
                                .map(|file| (update_id, file.url))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    for (update_id, url) in resolved {
        links.insert(update_id, url);
    }
    let text = build_export_text(system, rows, &links, indonesian);
    let dir = oem::oem_download_dir();
    let path = dir.join("aether-toolbox-driver-list.txt");
    std::fs::write(&path, text).map_err(|e| format!("Cannot write {}: {}", path.display(), e))?;
    Ok((path, links))
}

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Drivers,
    Oem,
}

pub struct App {
    terang: bool,
    lang: Lang,
    logo: Option<egui::TextureHandle>,
    devices: Vec<Device>,
    scanned: bool,
    scanning: bool,
    searching: bool,
    filter: Filter,
    search_text: String,
    selected: Option<usize>,
    candidates: Vec<Candidate>,
    candidates_for: String,
    selected_candidate: Option<usize>,
    log_lines: Vec<String>,
    log_path: std::path::PathBuf,
    system: SystemInfo,
    view: View,
    serial_visible: bool,
    oem_downloading: Option<String>,
    oem_downloaded: std::collections::HashMap<String, std::path::PathBuf>,
    confirm_run: Option<String>,
    confirm_serial: bool,
    checks: std::collections::HashMap<String, DriverCheck>,
    checking_updates: bool,
    check_done: usize,
    check_total: usize,
    check_succeeded: usize,
    check_failed: usize,
    check_cache_hits: usize,
    check_fail_examples: Vec<(String, String)>,
    check_outcome: Option<CheckOutcome>,
    check_generation: u64,
    action_result: Option<(bool, String)>,
    exporting: bool,
    resolving_link: Option<String>,
    pending_copy: Option<String>,
    pending_select_instance: Option<String>,
    rescan_pending: bool,
    installing: Option<String>,
    confirm_install: Option<String>,
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
}

/// Indeks kandidat terpilih bawaan: kandidat optimal yang
/// belum terpasang. Semua kandidat tertolak/tidak lebih baru
/// berarti tidak ada pilihan bawaan; daftar tetap tampil
/// sebagai info, tombol install tidak ditawarkan.
fn optimal_candidate_index(candidates: &[Candidate], installed_version: &str) -> Option<usize> {
    let optimal = catalog::select_optimal_candidate(candidates, installed_version)?;
    candidates
        .iter()
        .position(|candidate| candidate.update_id == optimal.update_id)
}

fn log_path() -> std::path::PathBuf {
    crate::toolbox_log_path()
}

fn config_path() -> std::path::PathBuf {
    crate::toolbox_config_path()
}

impl App {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        let mut terang = true;
        let mut lang = Lang::En;
        if let Ok(text) = std::fs::read_to_string(config_path()) {
            for line in text.lines() {
                match line.trim() {
                    "theme=dark" => terang = false,
                    "theme=light" => terang = true,
                    "lang=id" => lang = Lang::Id,
                    "lang=en" => lang = Lang::En,
                    _ => {}
                }
            }
        }
        // Untuk tangkapan layar pengujian.
        if std::env::var("AETHER_TOOLBOX_THEME").as_deref() == Ok("dark") {
            terang = false;
        }
        if std::env::var("AETHER_TOOLBOX_LANG").as_deref() == Ok("id") {
            lang = Lang::Id;
        }
        let mut app = App {
            terang,
            lang,
            logo: None,
            devices: Vec::new(),
            scanned: false,
            scanning: false,
            searching: false,
            filter: Filter::All,
            search_text: String::new(),
            selected: None,
            candidates: Vec::new(),
            candidates_for: String::new(),
            selected_candidate: None,
            log_lines: Vec::new(),
            log_path: log_path(),
            system: SystemInfo::default(),
            view: if std::env::var("AETHER_TOOLBOX_VIEW").as_deref() == Ok("oem") {
                View::Oem
            } else {
                View::Drivers
            },
            serial_visible: false,
            oem_downloading: None,
            oem_downloaded: std::collections::HashMap::new(),
            confirm_run: None,
            confirm_serial: false,
            checks: std::collections::HashMap::new(),
            checking_updates: false,
            check_done: 0,
            check_total: 0,
            check_succeeded: 0,
            check_failed: 0,
            check_cache_hits: 0,
            check_fail_examples: Vec::new(),
            check_outcome: None,
            check_generation: 0,
            action_result: None,
            exporting: false,
            resolving_link: None,
            pending_copy: None,
            pending_select_instance: None,
            rescan_pending: false,
            installing: None,
            confirm_install: None,
            tx,
            rx,
        };
        app.log(format!(
            "Aether Toolbox {} Driver module started. Log file: {}",
            env!("CARGO_PKG_VERSION"),
            app.log_path.display()
        ));
        if std::env::var("AETHER_TOOLBOX_DEMO").is_ok() {
            app.start_scan();
        }
        app
    }

    fn save_config(&self) {
        let text = format!(
            "tema={0}\nbahasa={1}\ntheme={2}\nlang={3}\n",
            if self.terang { "terang" } else { "gelap" },
            if self.lang == Lang::Id {
                "indonesia"
            } else {
                "english"
            },
            if self.terang { "light" } else { "dark" },
            if self.lang == Lang::Id { "id" } else { "en" }
        );
        let _ = std::fs::write(config_path(), text);
    }

    fn palet(&self) -> Palet {
        if self.terang {
            PALET_TERANG
        } else {
            PALET_GELAP
        }
    }

    fn log(&mut self, line: String) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let _ = writeln!(f, "{}", line);
        }
        for part in line.lines() {
            self.log_lines.push(part.to_string());
        }
        if self.log_lines.len() > 400 {
            let excess = self.log_lines.len() - 400;
            self.log_lines.drain(..excess);
        }
    }

    pub fn start_scan(&mut self) {
        if self.scanning {
            self.rescan_pending = true;
            return;
        }
        self.rescan_pending = false;
        self.scanning = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let tx_log = tx.clone();
            let result = scan::scan_devices(&mut |s| {
                let _ = tx_log.send(WorkerEvent::Log(s.to_string()));
            });
            let _ = tx.send(WorkerEvent::ScanDone(result));
        });
    }

    fn update_state(&self, device: &Device) -> UpdateState {
        self.checks
            .get(&device.instance_id)
            .map(|c| c.state)
            .unwrap_or(if device.status == DeviceStatus::MissingDriver {
                UpdateState::Missing
            } else {
                UpdateState::NotChecked
            })
    }

    /// Cek otomatis semua perangkat ke katalog sesudah pindai.
    /// Perangkat dengan hardware ID sama digabung satu pencarian,
    /// yang bermasalah didahulukan. Query berjalan SATU pekerja
    /// berurutan dengan jeda, hasil sukses di-cache 6 jam, HWID
    /// inbox/virtual dilewati, dan query berhenti sesudah 3
    /// halaman block berturut-turut: 4 pekerja paralel 67 query
    /// membuat katalog memblokir 55 query di the test machine
    /// 2026-12-23. Yang dihitung need update hanya kandidat
    /// optimal aplikabel yang belum terpasang.
    fn start_update_check(&mut self) {
        self.check_generation += 1;
        let generation = self.check_generation;
        self.checks.clear();
        let mut groups: std::collections::HashMap<String, (String, Vec<String>, u8)> =
            std::collections::HashMap::new();
        let mut order: Vec<String> = Vec::new();
        let mut skipped = 0usize;
        for device in &self.devices {
            // HWID pertama yang layak ditanyakan ke katalog;
            // enumerator inbox/virtual dilewati, bukan di-query.
            let Some(hwid) = device
                .hardware_ids
                .iter()
                .find(|hwid| catalog::catalog_query_worthwhile(hwid))
                .cloned()
            else {
                skipped += 1;
                self.checks.insert(
                    device.instance_id.clone(),
                    DriverCheck {
                        state: UpdateState::Skipped,
                        candidates: Vec::new(),
                    },
                );
                continue;
            };
            let upper = normalize_hwid(&hwid);
            let key = hwid_variants(&hwid)
                .last()
                .cloned()
                .unwrap_or_else(|| upper.clone());
            let priority: u8 = match device.status {
                DeviceStatus::MissingDriver => 0,
                DeviceStatus::Problem => 1,
                DeviceStatus::Ok => match device.class.as_str() {
                    "Display" | "Net" | "Media" | "Bluetooth" => 2,
                    "System" | "USB" | "HDC" | "SCSIAdapter" | "NetService" => 3,
                    _ => 4,
                },
            };
            self.checks.insert(
                device.instance_id.clone(),
                DriverCheck {
                    state: UpdateState::Checking,
                    candidates: Vec::new(),
                },
            );
            match groups.get_mut(&key) {
                Some((_, ids, prio)) => {
                    ids.push(device.instance_id.clone());
                    *prio = (*prio).min(priority);
                }
                None => {
                    order.push(key.clone());
                    groups.insert(
                        key,
                        (hwid.clone(), vec![device.instance_id.clone()], priority),
                    );
                }
            }
        }
        let mut jobs: Vec<(String, Vec<String>, u8)> = order
            .into_iter()
            .filter_map(|k| groups.remove(&k))
            .collect();
        jobs.sort_by_key(|j| j.2);
        self.check_total = jobs.len();
        self.check_done = 0;
        self.check_succeeded = 0;
        self.check_failed = 0;
        self.check_cache_hits = 0;
        self.check_fail_examples.clear();
        self.check_outcome = None;
        self.checking_updates = !jobs.is_empty();
        self.log(format!(
            "Automatic update check: {} unique hardware ID(s) against Microsoft Update Catalog ({} device(s) skipped as inbox/virtual, successful results cached for 6 hours, queries run one at a time)",
            jobs.len(),
            skipped
        ));
        if jobs.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut stopper = catalog::BlockStopper::new(3);
            let mut stopped = false;
            for (hwid, ids, _) in jobs {
                if stopped {
                    let _ = tx.send(WorkerEvent::UpdateCheckDone {
                        generation,
                        hwid,
                        instance_ids: ids,
                        result: Err(
                            "Catalog check stopped after 3 consecutive blocked responses; this device was not checked"
                                .to_string(),
                        ),
                        from_cache: false,
                    });
                    continue;
                }
                let (result, from_cache) =
                    match catalog::search_cached(&hwid, &mut |_| {}, true) {
                        Ok((rows, cached)) => (Ok(rows), cached),
                        Err(e) => (Err(e), false),
                    };
                let block = result
                    .as_ref()
                    .err()
                    .map(|e| catalog::is_block_error(e))
                    .unwrap_or(false);
                if stopper.record(result.is_ok(), block) {
                    stopped = true;
                    let _ = tx.send(WorkerEvent::Log(
                        "Catalog appears to be blocking requests (3 consecutive blocked pages); stopping the remaining queries instead of hammering it. Results are incomplete."
                            .to_string(),
                    ));
                }
                let _ = tx.send(WorkerEvent::UpdateCheckDone {
                    generation,
                    hwid,
                    instance_ids: ids,
                    result,
                    from_cache,
                });
                if !from_cache {
                    std::thread::sleep(std::time::Duration::from_millis(1200));
                }
            }
        });
    }

    fn start_search(&mut self) {
        let Some(device) = self.selected.and_then(|i| self.devices.get(i)).cloned() else {
            return;
        };
        let Some(hwid) = device
            .hardware_ids
            .iter()
            .find(|hwid| catalog::catalog_query_worthwhile(hwid))
            .cloned()
            .or_else(|| device.primary_hwid().map(|s| s.to_string()))
        else {
            self.log(format!("Device {} has no hardware ID", device.name));
            return;
        };
        self.searching = true;
        self.candidates.clear();
        self.selected_candidate = None;
        self.candidates_for = device.instance_id.clone();
        self.log(
            "Find driver manual search: bypassing the 6-hour catalog cache for this device"
                .to_string(),
        );
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let tx_log = tx.clone();
            let result = catalog::search_cached(
                &hwid,
                &mut |s| {
                    let _ = tx_log.send(WorkerEvent::Log(s.to_string()));
                },
                false,
            )
            .map(|(rows, _from_cache)| rows);
            let _ = tx.send(WorkerEvent::SearchDone {
                instance_id: device.instance_id.clone(),
                result,
            });
        });
    }

    fn start_copy_link(&mut self, candidate: Candidate) {
        if let Some(url) = candidate.download_url.clone() {
            self.pending_copy = Some(url);
            return;
        }
        if self.resolving_link.is_some() {
            return;
        }
        self.resolving_link = Some(candidate.update_id.clone());
        self.action_result = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = catalog::download_links(&candidate.update_id).and_then(|files| {
                files
                    .into_iter()
                    .next()
                    .map(|f| f.url)
                    .ok_or_else(|| "Catalog returned no download link".to_string())
            });
            let _ = tx.send(WorkerEvent::LinkDone {
                update_id: candidate.update_id.clone(),
                result,
            });
        });
    }

    fn start_clean_install(&mut self, device: Device, candidate: Candidate) {
        if self.installing.is_some() {
            return;
        }
        self.installing = Some(device.instance_id.clone());
        self.confirm_install = None;
        self.action_result = None;
        self.log(format!(
            "Clean install started: {} {} -> {}",
            device.name, device.driver_version, candidate.version
        ));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let tx_log = tx.clone();
            let result = install::clean_install(&device, &candidate, &mut |s| {
                let _ = tx_log.send(WorkerEvent::Log(s.to_string()));
            });
            let _ = tx.send(WorkerEvent::InstallDone {
                instance_id: device.instance_id.clone(),
                result,
            });
        });
    }

    fn start_export(&mut self) {
        if self.exporting || !self.scanned {
            return;
        }
        self.exporting = true;
        self.action_result = None;
        let mut rows: Vec<ExportRow> = self
            .devices
            .iter()
            .map(|device| ExportRow {
                device: device.clone(),
                state: self.update_state(device),
                candidate: self.checks.get(&device.instance_id).and_then(|c| {
                    catalog::select_optimal_candidate(&c.candidates, &device.driver_version)
                }),
            })
            .collect();
        rows.sort_by(|a, b| {
            export_rank(a.state)
                .cmp(&export_rank(b.state))
                .then_with(|| a.device.name.cmp(&b.device.name))
        });
        let system = self.system.clone();
        let indonesian = self.lang == Lang::Id;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = export_driver_list(&system, &rows, indonesian);
            let _ = tx.send(WorkerEvent::ExportDone { result });
        });
    }

    fn start_oem_download(&mut self, entry: oem::OemEntry) {
        if self.oem_downloading.is_some() {
            return;
        }
        self.oem_downloading = Some(entry.name.clone());
        self.log(format!(
            "OEM download: {} {} from {}",
            entry.name, entry.version, entry.url
        ));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let dir = oem::oem_download_dir();
            let dest = dir.join(oem::file_name_from_url(&entry.url));
            let tx_log = tx.clone();
            let result =
                catalog::download_file(&entry.url, &dest, 0, &mut |_| {}).and_then(|bytes| {
                    use sha2::{Digest, Sha256};
                    let data =
                        std::fs::read(&dest).map_err(|e| format!("Cannot read download: {}", e))?;
                    let hash = format!("{:x}", Sha256::digest(&data));
                    let _ = tx_log.send(WorkerEvent::Log(format!(
                        "OEM download size {} bytes sha256 {}",
                        bytes, hash
                    )));
                    Ok(dest.clone())
                });
            let _ = tx.send(WorkerEvent::OemDownloadDone {
                name: entry.name.clone(),
                result,
            });
        });
    }

    pub fn open_url(&mut self, url: &str) {
        self.log(format!("Opening {}", url));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", url])
                .creation_flags(0x0800_0000)
                .spawn();
        }
        #[cfg(not(windows))]
        {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }

    fn open_folder(&mut self, path: &std::path::Path) {
        self.log(format!("Opening folder {}", path.display()));
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
        }
        #[cfg(not(windows))]
        {
            let _ = std::process::Command::new("xdg-open").arg(path).spawn();
        }
    }

    pub fn poll_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                WorkerEvent::Log(line) => self.log(line),
                WorkerEvent::ScanDone(result) => {
                    self.scanning = false;
                    match result {
                        Ok((system, devices)) => {
                            self.log(format!(
                                "PC: {} {} serial {}",
                                system.manufacturer,
                                system.model,
                                if system.serial.is_empty() {
                                    "not detected".to_string()
                                } else {
                                    mask_serial(&system.serial)
                                }
                            ));
                            self.log(format!("Scan complete: {} device(s)", devices.len()));
                            self.system = system;
                            self.devices = devices;
                            self.scanned = true;
                            self.selected = self
                                .pending_select_instance
                                .take()
                                .and_then(|id| {
                                    self.devices.iter().position(|d| d.instance_id == id)
                                })
                                .or(if self.devices.is_empty() {
                                    None
                                } else {
                                    Some(0)
                                });
                            self.candidates.clear();
                            self.selected_candidate = None;
                            if self.rescan_pending {
                                self.start_scan();
                            } else {
                                self.start_update_check();
                            }
                        }
                        Err(e) => {
                            self.log(format!("Scan failed: {}", e));
                            if self.rescan_pending {
                                self.start_scan();
                            }
                        }
                    }
                }
                WorkerEvent::SearchDone {
                    instance_id,
                    result,
                } => {
                    self.searching = false;
                    if instance_id == self.candidates_for {
                        match result {
                            Ok(rows) => {
                                self.log(format!("Candidates: {}", rows.len()));
                                let installed = self
                                    .devices
                                    .iter()
                                    .find(|d| d.instance_id == instance_id)
                                    .map(|d| d.driver_version.clone())
                                    .unwrap_or_default();
                                self.selected_candidate =
                                    optimal_candidate_index(&rows, &installed);
                                if self.selected_candidate.is_none() && !rows.is_empty() {
                                    self.log(
                                        "No applicable newer candidate: the installed driver is the most optimal applicable one known, or every candidate is already known not applicable."
                                            .to_string(),
                                    );
                                }
                                self.candidates = rows;
                            }
                            Err(e) => {
                                self.log(format!("Catalog search failed: {}", e));
                                let s = strings(self.lang);
                                self.action_result =
                                    Some((false, format!("{}: {}", s.check_failed, e)));
                            }
                        }
                    }
                }
                WorkerEvent::UpdateCheckDone {
                    generation,
                    hwid,
                    instance_ids,
                    result,
                    from_cache,
                } => {
                    if generation == self.check_generation {
                        self.check_done += 1;
                        if from_cache {
                            self.check_cache_hits += 1;
                        }
                        match &result {
                            Ok(_) => self.check_succeeded += 1,
                            Err(e) => {
                                self.check_failed += 1;
                                // Kegagalan tidak ditelan, tetapi
                                // juga tidak mengotori log 55
                                // baris: simpan beberapa contoh,
                                // ringkasannya ditulis di akhir.
                                if self.check_fail_examples.len() < 3 {
                                    self.check_fail_examples
                                        .push((hwid.clone(), e.clone()));
                                }
                            }
                        }
                        if self.check_done >= self.check_total {
                            self.checking_updates = false;
                        }
                        for id in &instance_ids {
                            let Some(device) =
                                self.devices.iter().find(|d| &d.instance_id == id).cloned()
                            else {
                                continue;
                            };
                            let check = match &result {
                                Ok(rows) => {
                                    // Need update hanya untuk
                                    // kandidat optimal aplikabel
                                    // yang belum terpasang.
                                    // Kandidat lebih tinggi yang
                                    // tidak aplikabel (null INF,
                                    // tidak ada model build ini)
                                    // dan downgrade tidak dihitung;
                                    // tanpa kandidat optimal,
                                    // terpasang sudah yang paling
                                    // optimal yang diketahui.
                                    let optimal = catalog::select_optimal_candidate(
                                        rows,
                                        &device.driver_version,
                                    );
                                    let catalog_version = match &optimal {
                                        Some(candidate) => Some(candidate.version.clone()),
                                        None if !rows.is_empty()
                                            && !device.driver_version.is_empty() =>
                                        {
                                            Some(device.driver_version.clone())
                                        }
                                        None => None,
                                    };
                                    DriverCheck {
                                        state: classify_update(
                                            device.status,
                                            &device.driver_version,
                                            catalog_version.as_deref(),
                                        ),
                                        candidates: rows.clone(),
                                    }
                                }
                                Err(_) => DriverCheck {
                                    state: if device.status == DeviceStatus::MissingDriver {
                                        UpdateState::Missing
                                    } else {
                                        UpdateState::CheckFailed
                                    },
                                    candidates: Vec::new(),
                                },
                            };
                            if check.state == UpdateState::UpdateAvailable {
                                if let Some(best) = catalog::select_optimal_candidate(
                                    &check.candidates,
                                    &device.driver_version,
                                ) {
                                    self.log(format!(
                                        "Update available (optimal applicable, not installed yet): {} {} -> {}",
                                        device.name, device.driver_version, best.version
                                    ));
                                }
                            }
                            if self
                                .selected
                                .and_then(|i| self.devices.get(i))
                                .map(|d| &d.instance_id)
                                == Some(id)
                                && self.candidates.is_empty()
                            {
                                self.selected_candidate = optimal_candidate_index(
                                    &check.candidates,
                                    &device.driver_version,
                                );
                                self.candidates = check.candidates.clone();
                                self.candidates_for = id.clone();
                            }
                            self.checks.insert(id.clone(), check);
                        }
                        if !self.checking_updates {
                            let updates = self
                                .devices
                                .iter()
                                .filter(|d| self.update_state(d) == UpdateState::UpdateAvailable)
                                .count();
                            let missing = self
                                .devices
                                .iter()
                                .filter(|d| self.update_state(d) == UpdateState::Missing)
                                .count();
                            let current = self
                                .devices
                                .iter()
                                .filter(|d| self.update_state(d) == UpdateState::UpToDate)
                                .count();
                            let unknown = self
                                .devices
                                .iter()
                                .filter(|d| self.update_state(d) == UpdateState::UnknownVersion)
                                .count();
                            let outcome = classify_check_outcome(
                                self.check_total,
                                self.check_succeeded,
                                self.check_failed,
                            );
                            self.check_outcome = Some(outcome);
                            if self.check_failed > 0 {
                                self.log(catalog::summarize_failures(
                                    &self.check_fail_examples,
                                    self.check_failed,
                                ));
                            }
                            // Ringkasan wajib menyebut query yang
                            // gagal. 0/0/0 dari puluhan HWID adalah
                            // cek gagal, bukan tidak ada update.
                            // Need update hanya kandidat optimal
                            // aplikabel yang belum terpasang.
                            match outcome {
                                CheckOutcome::Complete => {
                                    self.log(format!("Automatic update check done: {} need update (optimal applicable, not installed yet), {} missing, {} up to date/optimal, {} unknown version ({} of {} catalog queries succeeded, {} from 6-hour cache)", updates, missing, current, unknown, self.check_succeeded, self.check_total, self.check_cache_hits));
                                }
                                CheckOutcome::Incomplete => {
                                    self.log(format!("Automatic update check INCOMPLETE: {} need update (optimal applicable, not installed yet), {} missing, {} up to date/optimal, {} unknown version, but {} of {} catalog queries FAILED ({} from 6-hour cache). Devices without an update shown may simply not have been checked.", updates, missing, current, unknown, self.check_failed, self.check_total, self.check_cache_hits));
                                }
                                CheckOutcome::Failed => {
                                    self.log(format!("Automatic update check FAILED: {} of {} catalog queries failed, none succeeded. Update status is unknown; this does not mean there are no updates.", self.check_failed, self.check_total));
                                }
                            }
                            if outcome == CheckOutcome::Complete
                                && self.filter == Filter::All
                                && (updates > 0 || missing > 0)
                            {
                                self.filter = Filter::Updates;
                            }
                        }
                    }
                }
                WorkerEvent::OemDownloadDone { name, result } => {
                    self.oem_downloading = None;
                    match result {
                        Ok(path) => {
                            self.log(format!("OEM download ready: {}", path.display()));
                            self.oem_downloaded.insert(name, path);
                        }
                        Err(e) => self.log(format!("OEM download failed: {}", e)),
                    }
                }
                WorkerEvent::LinkDone { update_id, result } => {
                    self.resolving_link = None;
                    match result {
                        Ok(url) => {
                            for cand in &mut self.candidates {
                                if cand.update_id == update_id {
                                    cand.download_url = Some(url.clone());
                                }
                            }
                            for check in self.checks.values_mut() {
                                for cand in &mut check.candidates {
                                    if cand.update_id == update_id {
                                        cand.download_url = Some(url.clone());
                                    }
                                }
                            }
                            self.log(format!("Official download link resolved: {}", url));
                            self.pending_copy = Some(url);
                        }
                        Err(e) => {
                            self.log(format!("Download link failed: {}", e));
                            self.action_result = Some((false, e));
                        }
                    }
                }
                WorkerEvent::InstallDone {
                    instance_id,
                    result,
                } => {
                    self.installing = None;
                    self.pending_select_instance = Some(instance_id);
                    match result {
                        Ok(message) => {
                            self.log(message.clone());
                            self.action_result = Some((true, message));
                        }
                        Err(e) => {
                            self.log(format!("Clean install FAILED: {}", e));
                            self.action_result = Some((false, e));
                        }
                    }
                    self.start_scan();
                }
                WorkerEvent::ExportDone { result } => {
                    self.exporting = false;
                    match result {
                        Ok((path, links)) => {
                            for cand in &mut self.candidates {
                                if let Some(url) = links.get(&cand.update_id) {
                                    cand.download_url = Some(url.clone());
                                }
                            }
                            for check in self.checks.values_mut() {
                                for cand in &mut check.candidates {
                                    if let Some(url) = links.get(&cand.update_id) {
                                        cand.download_url = Some(url.clone());
                                    }
                                }
                            }
                            let s = strings(self.lang);
                            let message = format!("{} {}", s.export_saved, path.display());
                            self.log(message.clone());
                            self.action_result = Some((true, message));
                        }
                        Err(e) => {
                            let s = strings(self.lang);
                            let message = format!("{}: {}", s.export_failed, e);
                            self.log(message.clone());
                            self.action_result = Some((false, message));
                        }
                    }
                }
            }
        }
    }

    fn oem_view(&mut self, ui: &mut egui::Ui, palet: Palet, s: &'static lang::Strings) {
        ui.label(
            egui::RichText::new(s.oem_title)
                .size(12.0)
                .family(egui::FontFamily::Monospace)
                .color(palet.teks_redup),
        );
        ui.label(
            egui::RichText::new(s.oem_intro)
                .size(13.5)
                .color(palet.teks_redup),
        );
        ui.label(
            egui::RichText::new(s.serial_note)
                .size(12.5)
                .color(palet.teks_redup),
        );
        ui.add_space(6.0);
        if !self.scanned {
            ui.label(egui::RichText::new(s.scan_first).color(palet.teks_redup));
            return;
        }
        let brand = oem::normalize_manufacturer(&self.system.manufacturer);
        let entries = oem::matching_entries(&self.system.manufacturer, &self.system.model);
        let support = oem::support_page(&brand);
        egui::ScrollArea::vertical().id_salt("oem").show(ui, |ui| {
            if entries.is_empty() {
                ui.label(
                    egui::RichText::new(if support.is_some() {
                        s.oem_no_entries
                    } else {
                        s.oem_unknown_brand
                    })
                    .color(palet.teks),
                );
                ui.add_space(6.0);
            }
            for entry in &entries {
                egui::Frame::new()
                    .fill(palet.kartu)
                    .stroke(egui::Stroke::new(1.0_f32, palet.garis))
                    .corner_radius(2.0)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} {}",
                                        entry.name, entry.version
                                    ))
                                    .size(16.0)
                                    .strong()
                                    .color(palet.teks),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} \u{00b7} {} {}",
                                        if entry.model_pattern.is_empty() {
                                            entry.brand.clone()
                                        } else {
                                            format!("{} {}", entry.brand, entry.model_pattern)
                                        },
                                        s.verified_label,
                                        entry.verified
                                    ))
                                    .size(12.5)
                                    .family(egui::FontFamily::Monospace)
                                    .color(palet.teks_redup),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let downloaded = self.oem_downloaded.get(&entry.name).cloned();
                                    if let Some(path) = downloaded {
                                        let confirm = self.confirm_run.as_deref()
                                            == Some(entry.name.as_str());
                                        let run_label = if confirm {
                                            s.oem_confirm_run
                                        } else {
                                            s.oem_run_installer
                                        };
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new(run_label)
                                                        .color(egui::Color32::WHITE),
                                                )
                                                .fill(AKSI_UTAMA)
                                                .corner_radius(2.0)
                                                .min_size(egui::vec2(190.0, 40.0)),
                                            )
                                            .clicked()
                                        {
                                            if confirm {
                                                self.confirm_run = None;
                                                self.log(format!(
                                                    "User runs OEM installer {}",
                                                    path.display()
                                                ));
                                                #[cfg(windows)]
                                                {
                                                    use std::os::windows::process::CommandExt;
                                                    let _ = std::process::Command::new("cmd")
                                                        .args([
                                                            "/C",
                                                            "start",
                                                            "",
                                                            &path.display().to_string(),
                                                        ])
                                                        .creation_flags(0x0800_0000)
                                                        .spawn();
                                                }
                                                #[cfg(not(windows))]
                                                {
                                                    let _ = std::process::Command::new("xdg-open")
                                                        .arg(&path)
                                                        .spawn();
                                                }
                                            } else {
                                                self.confirm_run = Some(entry.name.clone());
                                            }
                                        }
                                        if ui
                                            .add(
                                                egui::Button::new(s.oem_open_folder)
                                                    .fill(palet.kontrol)
                                                    .corner_radius(2.0)
                                                    .min_size(egui::vec2(130.0, 40.0)),
                                            )
                                            .clicked()
                                        {
                                            if let Some(parent) = path.parent() {
                                                let parent = parent.to_path_buf();
                                                self.open_folder(&parent);
                                            }
                                        }
                                    } else if entry.kind == "download" {
                                        let busy = self.oem_downloading.as_deref()
                                            == Some(entry.name.as_str());
                                        let label = if busy {
                                            s.oem_downloading
                                        } else {
                                            s.oem_download
                                        };
                                        if ui
                                            .add_enabled(
                                                self.oem_downloading.is_none(),
                                                egui::Button::new(
                                                    egui::RichText::new(label)
                                                        .color(egui::Color32::WHITE),
                                                )
                                                .fill(AKSEN)
                                                .corner_radius(2.0)
                                                .min_size(egui::vec2(150.0, 40.0)),
                                            )
                                            .clicked()
                                        {
                                            self.start_oem_download(entry.clone());
                                        }
                                    } else {
                                        let label = if entry.kind == "store" {
                                            s.oem_open_store
                                        } else {
                                            s.oem_open_page
                                        };
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new(label)
                                                        .color(egui::Color32::WHITE),
                                                )
                                                .fill(AKSEN)
                                                .corner_radius(2.0)
                                                .min_size(egui::vec2(190.0, 40.0)),
                                            )
                                            .clicked()
                                        {
                                            self.open_url(&entry.url.clone());
                                        }
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(if self.lang == Lang::Id {
                                &entry.risk_id
                            } else {
                                &entry.risk_en
                            })
                            .size(13.0)
                            .color(palet.teks_redup),
                        );
                        if self.oem_downloaded.contains_key(&entry.name) {
                            ui.label(
                                egui::RichText::new(s.oem_downloaded)
                                    .size(12.5)
                                    .color(HIJAU),
                            );
                        }
                    });
                ui.add_space(8.0);
            }
            if let Some(page) = &support {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(s.oem_open_support)
                                .fill(palet.kontrol)
                                .corner_radius(2.0)
                                .min_size(egui::vec2(240.0, 40.0)),
                        )
                        .clicked()
                    {
                        self.open_url(&page.url.clone());
                    }
                    if !page.serial_url.is_empty() && !self.system.serial.is_empty() {
                        let label = if self.confirm_serial {
                            s.oem_confirm_serial
                        } else {
                            s.oem_open_support_serial
                        };
                        if ui
                            .add(
                                egui::Button::new(label)
                                    .fill(palet.kontrol)
                                    .corner_radius(2.0)
                                    .min_size(egui::vec2(280.0, 40.0)),
                            )
                            .clicked()
                        {
                            if self.confirm_serial {
                                self.confirm_serial = false;
                                let url = page.serial_url.replace("{serial}", &self.system.serial);
                                self.log(
                                    "User confirmed opening vendor support with serial".to_string(),
                                );
                                self.open_url(&url);
                            } else {
                                self.confirm_serial = true;
                            }
                        }
                    }
                });
            }
        });
    }

    fn visible_devices(&self) -> Vec<usize> {
        let query = self.search_text.to_lowercase();
        self.devices
            .iter()
            .enumerate()
            .filter(|(_, d)| match self.filter {
                Filter::All => true,
                Filter::Updates => matches!(
                    self.update_state(d),
                    UpdateState::UpdateAvailable | UpdateState::Missing
                ),
                Filter::Problems => d.status != DeviceStatus::Ok,
                Filter::Missing => self.update_state(d) == UpdateState::Missing,
                Filter::UpToDate => self.update_state(d) == UpdateState::UpToDate,
            })
            .filter(|(_, d)| {
                query.is_empty()
                    || d.name.to_lowercase().contains(&query)
                    || d.class.to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    }

    fn sorted_visible(&self) -> Vec<usize> {
        let mut visible = self.visible_devices();
        let rank = |state: UpdateState| match state {
            UpdateState::UpdateAvailable => 0,
            UpdateState::Missing => 1,
            UpdateState::Checking => 2,
            UpdateState::CheckFailed => 3,
            UpdateState::UnknownVersion => 4,
            UpdateState::NoCatalog => 5,
            UpdateState::NotChecked => 6,
            UpdateState::Skipped => 7,
            UpdateState::UpToDate => 8,
        };
        visible.sort_by(|a, b| {
            rank(self.update_state(&self.devices[*a]))
                .cmp(&rank(self.update_state(&self.devices[*b])))
                .then_with(|| self.devices[*a].name.cmp(&self.devices[*b].name))
        });
        visible
    }
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

impl App {
    pub fn set_prefs(&mut self, terang: bool, english: bool) {
        self.terang = terang;
        self.lang = if english { Lang::En } else { Lang::Id };
    }
    pub fn set_view(&mut self, view: View) {
        self.view = view;
    }
    pub fn system(&self) -> &SystemInfo {
        &self.system
    }
    pub fn devices(&self) -> &[Device] {
        &self.devices
    }
    pub fn scanned(&self) -> bool {
        self.scanned
    }
    pub fn scanning(&self) -> bool {
        self.scanning
    }
    pub fn ui(&mut self, ctx: &egui::Context) {
        self.poll_events();
        if let Some(url) = self.pending_copy.take() {
            ctx.copy_text(url);
            self.action_result = Some((true, strings(self.lang).link_copied.to_string()));
        }
        if self.scanning
            || self.searching
            || self.checking_updates
            || self.exporting
            || self.resolving_link.is_some()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        terapkan_tema(ctx, self.terang);
        let palet = self.palet();
        let s = strings(self.lang);
        let warna_ikon = palet.teks;

        if self.logo.is_none() {
            let image = egui::ColorImage::from_rgba_unmultiplied([LOGO_SIZE, LOGO_SIZE], LOGO_RGBA);
            self.logo = Some(ctx.load_texture("logo", image, egui::TextureOptions::LINEAR));
        }

        // ---------- Bilah aksi modul ----------
        egui::TopBottomPanel::top("aksi-driver")
            .exact_height(58.0)
            .frame(
                egui::Frame::new()
                    .fill(palet.latar)
                    .inner_margin(egui::Margin::symmetric(20, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new(if self.view == View::Oem {
                            t_oem_title(self.lang)
                        } else {
                            t_driver_title(self.lang)
                        })
                        .size(13.0)
                        .monospace()
                        .strong()
                        .color(palet.teks_redup),
                    );
                    ui.label(
                        egui::RichText::new(if self.lang == Lang::En {
                            "Driver list and official Microsoft Update Catalog links. Export the list as text."
                        } else {
                            "Daftar driver dan tautan resmi Microsoft Update Catalog. Ekspor daftar sebagai teks."
                        })
                        .size(12.5)
                        .color(palet.teks_redup),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let export_label = if self.exporting { s.exporting } else { s.export_text };
                        let export_button = egui::Button::new(
                            egui::RichText::new(export_label).size(14.5).color(palet.teks),
                        )
                        .fill(palet.kontrol)
                        .stroke(egui::Stroke::new(1.0_f32, palet.garis))
                        .corner_radius(2.0)
                        .min_size(egui::vec2(150.0, 42.0));
                        if ui
                            .add_enabled(
                                self.scanned && !self.exporting && !self.scanning && !self.checking_updates,
                                export_button,
                            )
                            .clicked()
                        {
                            self.start_export();
                        }
                        let scan_label = if self.scanning { s.scanning } else { s.scan };
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::vec2(196.0, 42.0),
                            if self.scanning {
                                egui::Sense::hover()
                            } else {
                                egui::Sense::click()
                            },
                        );
                        ui.painter().rect_filled(rect, 2.0, AKSI_UTAMA);
                        let icon_rect = egui::Rect::from_center_size(
                            egui::pos2(rect.left() + 26.0, rect.center().y),
                            egui::vec2(20.0, 20.0),
                        );
                        gambar_ikon(ui.painter(), icon_rect, Ikon::Pindai, egui::Color32::WHITE);
                        ui.painter().text(
                            egui::pos2(rect.left() + 44.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            scan_label,
                            egui::FontId::new(15.0, egui::FontFamily::Proportional),
                            egui::Color32::WHITE,
                        );
                        if resp.clicked() {
                            self.start_scan();
                        }
                    });
                });
            });

        // ---------- Catatan bawah ----------
        egui::TopBottomPanel::bottom("catatan")
            .exact_height(72.0)
            .frame(
                egui::Frame::new()
                    .fill(palet.latar)
                    .inner_margin(egui::Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(s.log_title)
                            .size(12.0)
                            .family(egui::FontFamily::Monospace)
                            .color(palet.teks_redup),
                    );
                    ui.label(
                        egui::RichText::new(self.log_path.display().to_string())
                            .size(12.0)
                            .family(egui::FontFamily::Monospace)
                            .color(palet.teks_redup),
                    );
                });
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.log_lines {
                            ui.label(
                                egui::RichText::new(line)
                                    .size(12.5)
                                    .family(egui::FontFamily::Monospace)
                                    .color(palet.teks),
                            );
                        }
                    });
            });

        // ---------- Isi ----------
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palet.latar)
                    .inner_margin(egui::Margin::symmetric(20, 8)),
            )
            .show(ctx, |ui| {
                if cfg!(not(windows)) {
                    ui.label(egui::RichText::new(s.demo_banner).size(13.0).color(KUNING));
                    ui.add_space(4.0);
                }
                // ----- Info PC -----
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    if self.scanned {
                        let brand = oem::normalize_manufacturer(&self.system.manufacturer);
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: {} {}",
                                s.device_info, brand, self.system.model
                            ))
                            .size(13.5)
                            .color(palet.teks),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: {}",
                                serial_label(&brand),
                                if self.system.serial.is_empty() {
                                    s.serial_none.to_string()
                                } else if self.serial_visible {
                                    self.system.serial.clone()
                                } else {
                                    mask_serial(&self.system.serial)
                                }
                            ))
                            .size(13.0)
                            .family(egui::FontFamily::Monospace)
                            .color(palet.teks_redup),
                        );
                        if !self.system.serial.is_empty() {
                            if ui
                                .small_button(if self.serial_visible {
                                    s.serial_hide
                                } else {
                                    s.serial_show
                                })
                                .clicked()
                            {
                                self.serial_visible = !self.serial_visible;
                            }
                            if ui.small_button(s.serial_copy).clicked() {
                                ui.ctx().copy_text(self.system.serial.clone());
                            }
                        }
                    }
                });
                ui.add_space(6.0);
                if let Some((ok, message)) = self.action_result.clone() {
                    let color = if ok { HIJAU } else { MERAH };
                    egui::Frame::new()
                        .fill(palet.kartu)
                        .stroke(egui::Stroke::new(1.5_f32, color))
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(if ok {
                                        s.action_success
                                    } else {
                                        s.action_failed
                                    })
                                    .size(13.0)
                                    .strong()
                                    .color(color),
                                );
                                ui.label(
                                    egui::RichText::new(&message).size(13.5).color(palet.teks),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button(s.dismiss).clicked() {
                                            self.action_result = None;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }
                if self.view == View::Oem {
                    self.oem_view(ui, palet, s);
                    return;
                }
                let total_width = ui.available_width();
                let left_width = (total_width * 0.46).max(360.0);
                ui.horizontal_top(|ui| {
                    // ----- Kiri: daftar perangkat -----
                    ui.vertical(|ui| {
                        ui.set_width(left_width);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(s.devices)
                                    .size(12.0)
                                    .family(egui::FontFamily::Monospace)
                                    .color(palet.teks_redup),
                            );
                            if self.scanned {
                                let problems = self
                                    .devices
                                    .iter()
                                    .filter(|d| d.status != DeviceStatus::Ok)
                                    .count();
                                let updates = self
                                    .devices
                                    .iter()
                                    .filter(|d| {
                                        self.update_state(d) == UpdateState::UpdateAvailable
                                    })
                                    .count();
                                let missing = self
                                    .devices
                                    .iter()
                                    .filter(|d| self.update_state(d) == UpdateState::Missing)
                                    .count();
                                let current = self
                                    .devices
                                    .iter()
                                    .filter(|d| self.update_state(d) == UpdateState::UpToDate)
                                    .count();
                                ui.label(
                                    egui::RichText::new(if self.checking_updates {
                                        format!(
                                            "{} {}/{}",
                                            s.checking_updates, self.check_done, self.check_total
                                        )
                                    } else {
                                        format!(
                                            "{} {} \u{00b7} {} {} \u{00b7} {} {} \u{00b7} {} {}",
                                            self.devices.len(),
                                            s.summary,
                                            updates,
                                            s.filter_updates.to_lowercase(),
                                            missing,
                                            s.filter_missing.to_lowercase(),
                                            current,
                                            s.filter_uptodate.to_lowercase()
                                        )
                                    })
                                    .size(12.5)
                                    .color(if updates > 0 {
                                        KUNING
                                    } else {
                                        palet.teks_redup
                                    }),
                                );
                                let _ = problems;
                            }
                        });
                        // Cek katalog yang gagal/tidak lengkap
                        // wajib tampil sebagai gagal, bukan seolah
                        // tidak ada update.
                        if !self.checking_updates {
                            match self.check_outcome {
                                Some(CheckOutcome::Failed) => {
                                    ui.label(
                                        egui::RichText::new(s.catalog_check_failed_banner
                                            .replacen("{}", &self.check_failed.to_string(), 1)
                                            .replacen("{}", &self.check_total.to_string(), 1))
                                        .size(12.5)
                                        .strong()
                                        .color(MERAH),
                                    );
                                }
                                Some(CheckOutcome::Incomplete) => {
                                    ui.label(
                                        egui::RichText::new(s.catalog_check_incomplete_banner
                                            .replacen("{}", &self.check_failed.to_string(), 1)
                                            .replacen("{}", &self.check_total.to_string(), 1))
                                        .size(12.5)
                                        .strong()
                                        .color(KUNING),
                                    );
                                }
                                _ => {}
                            }
                        }
                        ui.horizontal_wrapped(|ui| {
                            for (filter, label) in [
                                (Filter::All, s.filter_all),
                                (Filter::Updates, s.filter_updates),
                                (Filter::Missing, s.filter_missing),
                                (Filter::Problems, s.filter_problems),
                                (Filter::UpToDate, s.filter_uptodate),
                            ] {
                                let selected = self.filter == filter;
                                let text =
                                    egui::RichText::new(label).size(13.5).color(if selected {
                                        egui::Color32::WHITE
                                    } else {
                                        palet.teks
                                    });
                                let button = egui::Button::new(text)
                                    .fill(if selected { AKSEN } else { palet.kontrol })
                                    .stroke(egui::Stroke::new(1.0_f32, palet.garis))
                                    .corner_radius(2.0)
                                    .min_size(egui::vec2(0.0, 34.0));
                                if ui.add(button).clicked() {
                                    self.filter = filter;
                                }
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search_text)
                                    .hint_text(s.search_hint)
                                    .desired_width(150.0),
                            );
                        });
                        ui.add_space(4.0);
                        let list_height = ui.available_height();
                        egui::ScrollArea::vertical()
                            .id_salt("daftar")
                            .max_height(list_height)
                            .show(ui, |ui| {
                                if !self.scanned {
                                    ui.label(
                                        egui::RichText::new(s.scan_first).color(palet.teks_redup),
                                    );
                                    return;
                                }
                                let visible = self.sorted_visible();
                                if visible.is_empty() {
                                    ui.label(
                                        egui::RichText::new(s.no_devices).color(palet.teks_redup),
                                    );
                                }
                                for index in visible {
                                    let device = &self.devices[index];
                                    let selected = self.selected == Some(index);
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), 58.0),
                                        egui::Sense::click(),
                                    );
                                    let fill = if selected {
                                        palet.kartu_hover
                                    } else if resp.hovered() {
                                        palet.kartu_hover
                                    } else {
                                        palet.kartu
                                    };
                                    ui.painter().rect_filled(rect, 2.0, fill);
                                    ui.painter().rect_stroke(
                                        rect,
                                        2.0,
                                        egui::Stroke::new(
                                            1.0_f32,
                                            if selected { AKSEN } else { palet.garis },
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                    let (status_text, status_color, ikon) = match self
                                        .update_state(device)
                                    {
                                        UpdateState::UpdateAvailable => {
                                            (s.update_available, KUNING, Ikon::Peringatan)
                                        }
                                        UpdateState::Missing => {
                                            (s.status_missing, MERAH, Ikon::Peringatan)
                                        }
                                        UpdateState::UpToDate => {
                                            (s.up_to_date, HIJAU, Ikon::Centang)
                                        }
                                        UpdateState::Checking => {
                                            (s.checking_updates, palet.teks_redup, Ikon::Pindai)
                                        }
                                        UpdateState::NoCatalog => {
                                            (s.no_catalog, palet.teks_redup, Ikon::Centang)
                                        }
                                        UpdateState::CheckFailed => {
                                            (s.check_failed, MERAH, Ikon::Peringatan)
                                        }
                                        UpdateState::UnknownVersion => {
                                            (s.unknown_version, KUNING, Ikon::Peringatan)
                                        }
                                        _ => match device.status {
                                            DeviceStatus::Ok => (s.status_ok, HIJAU, Ikon::Centang),
                                            DeviceStatus::Problem => {
                                                (s.status_problem, KUNING, Ikon::Peringatan)
                                            }
                                            DeviceStatus::MissingDriver => {
                                                (s.status_missing, MERAH, Ikon::Peringatan)
                                            }
                                        },
                                    };
                                    let icon_rect = egui::Rect::from_center_size(
                                        egui::pos2(rect.left() + 24.0, rect.center().y),
                                        egui::vec2(20.0, 20.0),
                                    );
                                    gambar_ikon(ui.painter(), icon_rect, ikon, status_color);
                                    let name = truncate(&device.name, 44);
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 44.0, rect.top() + 18.0),
                                        egui::Align2::LEFT_CENTER,
                                        name,
                                        egui::FontId::new(14.5, egui::FontFamily::Proportional),
                                        palet.teks,
                                    );
                                    let available = self
                                        .checks
                                        .get(&device.instance_id)
                                        .and_then(|c| c.candidates.first())
                                        .map(|c| c.version.clone())
                                        .unwrap_or_default();
                                    let version_text = if self.update_state(device)
                                        == UpdateState::UpdateAvailable
                                        && !available.is_empty()
                                    {
                                        format!("{} -> {}", device.driver_version, available)
                                    } else if device.driver_version.is_empty() {
                                        s.none_label.to_string()
                                    } else {
                                        device.driver_version.clone()
                                    };
                                    let sub = format!(
                                        "{} \u{00b7} {} \u{00b7} {}",
                                        if device.class.is_empty() {
                                            s.none_label
                                        } else {
                                            &device.class
                                        },
                                        status_text,
                                        version_text
                                    );
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 44.0, rect.top() + 40.0),
                                        egui::Align2::LEFT_CENTER,
                                        truncate(&sub, 58),
                                        egui::FontId::new(12.5, egui::FontFamily::Monospace),
                                        palet.teks_redup,
                                    );
                                    if resp.clicked() && self.selected != Some(index) {
                                        self.selected = Some(index);
                                        let id = self.devices[index].instance_id.clone();
                                        self.candidates = self
                                            .checks
                                            .get(&id)
                                            .map(|c| c.candidates.clone())
                                            .unwrap_or_default();
                                        self.selected_candidate = if self.candidates.is_empty() {
                                            None
                                        } else {
                                            Some(0)
                                        };
                                        self.candidates_for = if self.candidates.is_empty() {
                                            String::new()
                                        } else {
                                            id
                                        };
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // ----- Kanan: detail dan kandidat -----
                    ui.vertical(|ui| {
                        let Some(device) = self.selected.and_then(|i| self.devices.get(i)).cloned()
                        else {
                            // Baris aksi tetap tampil walau belum ada
                            // device terpilih, kedua tombol nonaktif.
                            ui.horizontal(|ui| {
                                let find = egui::Button::new(
                                    egui::RichText::new(s.find_driver)
                                        .size(14.5)
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(AKSEN)
                                .corner_radius(2.0)
                                .min_size(egui::vec2(170.0, 42.0));
                                ui.add_enabled(false, find);
                                let clean = egui::Button::new(
                                    egui::RichText::new(s.clean_install)
                                        .size(14.5)
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(AKSI_UTAMA)
                                .corner_radius(2.0)
                                .min_size(egui::vec2(320.0, 42.0));
                                ui.add_enabled(false, clean);
                            });
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(s.clean_no_candidate)
                                    .size(12.5)
                                    .color(palet.teks_redup),
                            );
                            ui.label(
                                egui::RichText::new(s.pick_device).color(palet.teks_redup),
                            );
                            return;
                        };
                        ui.horizontal(|ui| {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                            gambar_ikon(ui.painter(), rect, Ikon::Chip, warna_ikon);
                            ui.label(
                                egui::RichText::new(&device.name)
                                    .size(18.0)
                                    .strong()
                                    .color(palet.teks),
                            );
                        });
                        ui.label(
                            egui::RichText::new(s.current_driver)
                                .size(12.0)
                                .family(egui::FontFamily::Monospace)
                                .color(palet.teks_redup),
                        );
                        let kosong = s.none_label;
                        ui.label(format!(
                            "{}: {}    {}: {}    {}: {}",
                            s.version_label,
                            if device.driver_version.is_empty() {
                                kosong
                            } else {
                                &device.driver_version
                            },
                            s.date_label,
                            if device.driver_date.is_empty() {
                                kosong
                            } else {
                                &device.driver_date
                            },
                            s.provider_label,
                            if device.driver_provider.is_empty() {
                                kosong
                            } else {
                                &device.driver_provider
                            },
                        ));
                        ui.label(format!(
                            "{}: {}    {}: {}",
                            s.inf_label,
                            if device.inf_name.is_empty() {
                                kosong
                            } else {
                                &device.inf_name
                            },
                            s.class_label,
                            if device.class.is_empty() {
                                kosong
                            } else {
                                &device.class
                            },
                        ));
                        {
                            let state = self.update_state(&device);
                            let available = self
                                .checks
                                .get(&device.instance_id)
                                .and_then(|c| c.candidates.first())
                                .map(|c| format!("{} ({})", c.version, c.date))
                                .unwrap_or_else(|| kosong.to_string());
                            let (label, color) = match state {
                                UpdateState::UpdateAvailable => (s.update_available, KUNING),
                                UpdateState::Missing => (s.status_missing, MERAH),
                                UpdateState::UpToDate => (s.up_to_date, HIJAU),
                                UpdateState::Checking => (s.checking_updates, palet.teks_redup),
                                UpdateState::NoCatalog => (s.no_catalog, palet.teks_redup),
                                UpdateState::CheckFailed => (s.check_failed, MERAH),
                                UpdateState::UnknownVersion => (s.unknown_version, KUNING),
                                _ => (s.not_checked, palet.teks_redup),
                            };
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} \u{00b7} {}: {} \u{00b7} {}: {}",
                                    label,
                                    s.installed_label,
                                    if device.driver_version.is_empty() {
                                        kosong
                                    } else {
                                        &device.driver_version
                                    },
                                    s.available_label,
                                    available
                                ))
                                .size(13.5)
                                .strong()
                                .color(color),
                            );
                            ui.label(
                                egui::RichText::new(s.auto_check_note)
                                    .size(12.5)
                                    .color(palet.teks_redup),
                            );
                        }
                        ui.label(
                            egui::RichText::new(s.hardware_id)
                                .size(12.0)
                                .family(egui::FontFamily::Monospace)
                                .color(palet.teks_redup),
                        );
                        ui.label(
                            egui::RichText::new(device.primary_hwid().unwrap_or(kosong))
                                .size(12.5)
                                .family(egui::FontFamily::Monospace)
                                .color(palet.teks),
                        );
                        ui.add_space(4.0);
                        // Baris aksi: Find driver dan Download and
                        // clean install berdampingan, selalu terlihat
                        // di 1366x768 tanpa scroll panel detail.
                        let selected_candidate = self
                            .selected_candidate
                            .and_then(|i| self.candidates.get(i))
                            .cloned();
                        let clean_state = clean_install_button_state(
                            selected_candidate.is_some(),
                            selected_candidate
                                .as_ref()
                                .map(|c| {
                                    c.rejected_reason.is_none()
                                        && clean_install_available(
                                            device.status,
                                            &device.driver_version,
                                            &c.version,
                                        )
                                })
                                .unwrap_or(false),
                            installed_version_unknown(device.status, &device.driver_version),
                            self.installing.as_deref() == Some(device.instance_id.as_str()),
                            selected_candidate
                                .as_ref()
                                .map(|c| {
                                    self.confirm_install.as_deref()
                                        == Some(c.update_id.as_str())
                                })
                                .unwrap_or(false),
                        );
                        ui.horizontal(|ui| {
                            let label = if self.searching {
                                s.finding
                            } else {
                                s.find_driver
                            };
                            let button = egui::Button::new(
                                egui::RichText::new(label)
                                    .size(14.5)
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(AKSEN)
                            .corner_radius(2.0)
                            .min_size(egui::vec2(170.0, 42.0));
                            if ui.add_enabled(!self.searching, button).clicked() {
                                self.start_search();
                            }
                            let clean_label = if clean_state == CleanInstallButton::Installing {
                                s.clean_installing
                            } else {
                                s.clean_install
                            };
                            let clean_button = egui::Button::new(
                                egui::RichText::new(clean_label)
                                    .size(14.5)
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(AKSI_UTAMA)
                            .corner_radius(2.0)
                            .min_size(egui::vec2(320.0, 42.0));
                            if ui
                                .add_enabled(
                                    clean_state == CleanInstallButton::Ready
                                        && self.installing.is_none(),
                                    clean_button,
                                )
                                .clicked()
                            {
                                if let Some(candidate) = &selected_candidate {
                                    self.confirm_install = Some(candidate.update_id.clone());
                                }
                            }
                        });
                        match clean_state {
                            CleanInstallButton::DisabledNoCandidate => {
                                ui.label(
                                    egui::RichText::new(if self.candidates.is_empty() {
                                        s.clean_no_candidate
                                    } else {
                                        s.clean_pick_candidate
                                    })
                                    .size(12.5)
                                    .color(palet.teks_redup),
                                );
                            }
                            CleanInstallButton::DisabledNotNewer => {
                                let rejected = selected_candidate
                                    .as_ref()
                                    .map(|c| c.rejected_reason.is_some())
                                    .unwrap_or(false);
                                ui.label(
                                    egui::RichText::new(if rejected {
                                        s.clean_not_applicable
                                    } else {
                                        s.clean_unavailable
                                    })
                                    .size(12.5)
                                    .color(KUNING),
                                );
                            }
                            CleanInstallButton::DisabledUnknownVersion => {
                                ui.label(
                                    egui::RichText::new(s.clean_unknown_version)
                                        .size(12.5)
                                        .color(KUNING),
                                );
                            }
                            CleanInstallButton::Installing => {
                                ui.label(
                                    egui::RichText::new(s.clean_installing)
                                        .size(13.5)
                                        .strong()
                                        .color(KUNING),
                                );
                            }
                            CleanInstallButton::Confirming => {
                                if let Some(candidate) = &selected_candidate {
                                    let critical =
                                        install::is_critical(&device.class, &device.name);
                                    ui.label(
                                        egui::RichText::new(if critical {
                                            s.clean_warning_critical
                                        } else if install::is_software_component(&device) {
                                            s.clean_warning_component
                                        } else {
                                            s.clean_warning
                                        })
                                        .size(12.5)
                                        .color(if critical { MERAH } else { palet.teks }),
                                    );
                                    ui.horizontal(|ui| {
                                        let confirm = egui::Button::new(
                                            egui::RichText::new(s.clean_confirm)
                                                .size(14.5)
                                                .color(egui::Color32::WHITE),
                                        )
                                        .fill(MERAH)
                                        .corner_radius(2.0)
                                        .min_size(egui::vec2(240.0, 42.0));
                                        if ui
                                            .add_enabled(self.installing.is_none(), confirm)
                                            .clicked()
                                        {
                                            self.start_clean_install(
                                                device.clone(),
                                                candidate.clone(),
                                            );
                                        }
                                        let cancel = egui::Button::new(s.clean_cancel)
                                            .fill(palet.kontrol)
                                            .stroke(egui::Stroke::new(1.0_f32, palet.garis))
                                            .corner_radius(2.0)
                                            .min_size(egui::vec2(120.0, 42.0));
                                        if ui.add(cancel).clicked() {
                                            self.confirm_install = None;
                                        }
                                    });
                                }
                            }
                            CleanInstallButton::Ready => {
                                ui.label(
                                    egui::RichText::new(
                                        if install::is_software_component(&device) {
                                            s.manual_note_component
                                        } else {
                                            s.manual_note
                                        },
                                    )
                                    .size(12.0)
                                    .color(palet.teks_redup),
                                );
                            }
                        }
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(s.candidates)
                                .size(12.0)
                                .family(egui::FontFamily::Monospace)
                                .color(palet.teks_redup),
                        );
                        let cand_height = candidate_list_height(ui.available_height());
                        egui::ScrollArea::vertical()
                            .id_salt("kandidat")
                            .max_height(cand_height)
                            .show(ui, |ui| {
                                if self.candidates.is_empty() && !self.searching {
                                    if self.candidates_for == device.instance_id {
                                        ui.label(
                                            egui::RichText::new(s.no_candidates)
                                                .color(palet.teks_redup),
                                        );
                                    }
                                }
                                for (index, cand) in self.candidates.clone().iter().enumerate() {
                                    let selected = self.selected_candidate == Some(index);
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), 74.0),
                                        egui::Sense::click(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        2.0,
                                        if selected || resp.hovered() {
                                            palet.kartu_hover
                                        } else {
                                            palet.kartu
                                        },
                                    );
                                    ui.painter().rect_stroke(
                                        rect,
                                        2.0,
                                        egui::Stroke::new(
                                            1.0_f32,
                                            if selected { AKSEN } else { palet.garis },
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                    // Kotak pilihan manual.
                                    let box_rect = egui::Rect::from_center_size(
                                        egui::pos2(rect.left() + 22.0, rect.center().y),
                                        egui::vec2(18.0, 18.0),
                                    );
                                    ui.painter().rect_stroke(
                                        box_rect,
                                        2.0,
                                        egui::Stroke::new(1.4_f32, palet.teks),
                                        egui::StrokeKind::Inside,
                                    );
                                    if selected {
                                        gambar_ikon(
                                            ui.painter(),
                                            box_rect.shrink(2.0),
                                            Ikon::Centang,
                                            AKSEN,
                                        );
                                    }
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 48.0, rect.top() + 16.0),
                                        egui::Align2::LEFT_CENTER,
                                        truncate(&cand.title, 62),
                                        egui::FontId::new(14.5, egui::FontFamily::Proportional),
                                        palet.teks,
                                    );
                                    let relasi = if cand.rejected_reason.is_some() {
                                        format!(" \u{00b7} {}", s.not_applicable_label)
                                    } else if installed_version_unknown(
                                        device.status,
                                        &device.driver_version,
                                    ) {
                                        format!(" \u{00b7} {}", s.installed_unknown)
                                    } else if device.driver_version.is_empty() {
                                        String::new()
                                    } else if compare_versions(
                                        &cand.version,
                                        &device.driver_version,
                                    ) == Ordering::Greater
                                    {
                                        format!(" \u{00b7} {}", s.newer)
                                    } else {
                                        format!(" \u{00b7} {}", s.same_or_older)
                                    };
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 48.0, rect.top() + 38.0),
                                        egui::Align2::LEFT_CENTER,
                                        format!(
                                            "{} \u{00b7} {} \u{00b7} {}{}",
                                            cand.version,
                                            cand.date,
                                            format_size(cand.size_bytes),
                                            relasi
                                        ),
                                        egui::FontId::new(12.5, egui::FontFamily::Monospace),
                                        palet.teks_redup,
                                    );
                                    let products = if let Some(reason) =
                                        &cand.rejected_reason
                                    {
                                        truncate(reason, 92)
                                    } else if cand.mentions_windows10() {
                                        truncate(&cand.products, 78)
                                    } else {
                                        format!(
                                            "{} \u{00b7} {}",
                                            s.win11_warning,
                                            truncate(&cand.products, 40)
                                        )
                                    };
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 48.0, rect.top() + 58.0),
                                        egui::Align2::LEFT_CENTER,
                                        products,
                                        egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                        if cand.rejected_reason.is_some() {
                                            MERAH
                                        } else if cand.mentions_windows10() {
                                            palet.teks_redup
                                        } else {
                                            KUNING
                                        },
                                    );
                                    if resp.clicked() {
                                        self.selected_candidate = Some(index);
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(s.download_link)
                                .size(12.0)
                                .family(egui::FontFamily::Monospace)
                                .color(palet.teks_redup),
                        );
                        if let Some(candidate) = self
                            .selected_candidate
                            .and_then(|i| self.candidates.get(i))
                            .cloned()
                        {
                            if let Some(url) = candidate.download_url.clone() {
                                ui.label(
                                    egui::RichText::new(truncate(&url, 86))
                                        .size(12.0)
                                        .family(egui::FontFamily::Monospace)
                                        .color(palet.teks),
                                );
                                ui.horizontal(|ui| {
                                    let copy_button = egui::Button::new(
                                        egui::RichText::new(s.copy_link)
                                            .size(14.5)
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(AKSI_UTAMA)
                                    .corner_radius(2.0)
                                    .min_size(egui::vec2(240.0, 42.0));
                                    if ui.add(copy_button).clicked() {
                                        self.pending_copy = Some(url.clone());
                                    }
                                    let open_button = egui::Button::new(s.open_link)
                                        .fill(palet.kontrol)
                                        .stroke(egui::Stroke::new(1.0_f32, palet.garis))
                                        .corner_radius(2.0)
                                        .min_size(egui::vec2(140.0, 42.0));
                                    if ui.add(open_button).clicked() {
                                        self.open_url(&url);
                                    }
                                });
                            } else {
                                let resolving = self.resolving_link.as_deref()
                                    == Some(candidate.update_id.as_str());
                                let label = if resolving {
                                    s.getting_link
                                } else {
                                    s.copy_link
                                };
                                let button = egui::Button::new(
                                    egui::RichText::new(label)
                                        .size(14.5)
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(AKSI_UTAMA)
                                .corner_radius(2.0)
                                .min_size(egui::vec2(240.0, 42.0));
                                if ui
                                    .add_enabled(self.resolving_link.is_none(), button)
                                    .clicked()
                                {
                                    self.start_copy_link(candidate);
                                }
                            }
                        }
                        ui.label(
                            egui::RichText::new(
                                if install::is_software_component(&device) {
                                    s.manual_note_component
                                } else {
                                    s.manual_note
                                },
                            )
                            .size(12.0)
                            .color(palet.teks_redup),
                        );
                    });
                });
            });
    }
}

fn t_driver_title(lang: Lang) -> &'static str {
    if lang == Lang::En {
        "DRIVER"
    } else {
        "DRIVER"
    }
}
fn t_oem_title(lang: Lang) -> &'static str {
    if lang == Lang::En {
        "OEM APPS"
    } else {
        "APLIKASI OEM"
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let cut: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}\u{2026}", cut.trim_end())
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;

    #[test]
    fn export_text_berisi_status_versi_dan_link() {
        let device = Device {
            name: "Realtek Audio Effects Component".into(),
            class: "SoftwareComponent".into(),
            status: DeviceStatus::Ok,
            problem_code: 0,
            instance_id: "SWD\\X".into(),
            hardware_ids: vec!["SWC\\VEN_10EC&AID_0001".into()],
            compatible_ids: vec![],
            driver_version: "11.0.6000.1062".into(),
            driver_date: "2022-07-26".into(),
            driver_provider: "Realtek".into(),
            inf_name: "oem78.inf".into(),
        };
        let candidate = Candidate {
            update_id: "771acc0f-5f8d-41b9-bf45-30b9a89876eb".into(),
            title: "Realtek - SoftwareComponent - 12.0.6000.1905".into(),
            products: "Windows 10".into(),
            classification: "Drivers".into(),
            date: "7/9/2025".into(),
            version: "12.0.6000.1905".into(),
            size_bytes: 4276881,
            download_url: None,
            matched_hwid: String::new(),
            specificity: 0,
            rejected_reason: None,
        };
        let rows = vec![ExportRow {
            device,
            state: UpdateState::UpdateAvailable,
            candidate: Some(candidate),
        }];
        let mut links = std::collections::HashMap::new();
        links.insert(
            "771acc0f-5f8d-41b9-bf45-30b9a89876eb".to_string(),
            "https://catalog.s.download.windowsupdate.com/example.cab".to_string(),
        );
        let text = build_export_text(&SystemInfo::default(), &rows, &links, false);
        assert!(text.contains("[Update available] Realtek Audio Effects Component"));
        assert!(text.contains("Installed: 11.0.6000.1062"));
        assert!(text.contains("Candidate: 12.0.6000.1905"));
        assert!(text
            .contains("Download link: https://catalog.s.download.windowsupdate.com/example.cab"));
    }
}
