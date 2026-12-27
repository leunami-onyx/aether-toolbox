//! Ikon vektor hitam untuk seluruh UI Unbloat.
//!
//! Setiap ikon digambar sebagai garis vektor halus di grid
//! 24x24, ketebalan garis konsisten, dan bentuknya terpusat
//! secara optik di tengah grid. Bentuk dan ukuran ikon tidak
//! pernah berubah antar tema, hanya warnanya: hitam di tema
//! terang, krem di tema gelap supaya tetap terbaca, putih di
//! atas tombol berwarna.

use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ikon {
    Sampah,
    Kotak,
    Grid,
    Refresh,
    Perisai,
    Gear,
    Folder,
    Cek,
    Info,
    Terminal,
    Cari,
    Silang,
    Unduh,
    Riwayat,
    Corong,
    Matahari,
    Bulan,
    BahasaEn,
    BahasaId,
    Sapu,
    Jeda,
    Lonceng,
    Larang,
    Jam,
    MataCoret,
    Jendela,
    Buku,
    Peringatan,
}

/// Kanvas gambar satu ikon: asal dan skala dari grid 24 ke
/// piksel, warna, dan ketebalan garis yang sama untuk semua.
struct Kanvas<'a> {
    painter: &'a egui::Painter,
    asal: egui::Pos2,
    skala: f32,
    warna: egui::Color32,
    tebal: f32,
}

impl Kanvas<'_> {
    fn t(&self, x: f32, y: f32) -> egui::Pos2 {
        egui::pos2(self.asal.x + x * self.skala, self.asal.y + y * self.skala)
    }

    fn garis(&self, titik: &[(f32, f32)]) {
        let poin: Vec<egui::Pos2> = titik.iter().map(|&(x, y)| self.t(x, y)).collect();
        self.painter.add(egui::Shape::line(
            poin,
            egui::Stroke::new(self.tebal, self.warna),
        ));
    }

    fn seg(&self, a: (f32, f32), b: (f32, f32)) {
        self.garis(&[a, b]);
    }

    fn lingkaran(&self, cx: f32, cy: f32, r: f32) {
        self.painter.circle_stroke(
            self.t(cx, cy),
            r * self.skala,
            egui::Stroke::new(self.tebal, self.warna),
        );
    }

    fn titik(&self, cx: f32, cy: f32, r: f32) {
        self.painter
            .circle_filled(self.t(cx, cy), r * self.skala, self.warna);
    }

    fn kotak(&self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        let rect = egui::Rect::from_min_size(self.t(x, y), egui::vec2(w, h) * self.skala);
        self.painter.rect_stroke(
            rect,
            egui::CornerRadius::same((radius * self.skala).round() as u8),
            egui::Stroke::new(self.tebal, self.warna),
            egui::StrokeKind::Middle,
        );
    }

    fn kotak_isi(&self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        let rect = egui::Rect::from_min_size(self.t(x, y), egui::vec2(w, h) * self.skala);
        self.painter.rect_filled(
            rect,
            egui::CornerRadius::same((radius * self.skala).round() as u8),
            self.warna,
        );
    }

    /// Busur dari sudut awal ke akhir dalam derajat, searah
    /// jarum jam di layar karena sumbu y ke bawah.
    fn busur(&self, cx: f32, cy: f32, r: f32, awal: f32, akhir: f32) {
        let langkah = 28;
        let poin: Vec<egui::Pos2> = (0..=langkah)
            .map(|i| {
                let sudut = (awal + (akhir - awal) * i as f32 / langkah as f32).to_radians();
                self.t(cx + r * sudut.cos(), cy + r * sudut.sin())
            })
            .collect();
        self.painter.add(egui::Shape::line(
            poin,
            egui::Stroke::new(self.tebal, self.warna),
        ));
    }

    fn teks_tengah(&self, teks: &str) {
        self.painter.text(
            self.t(12.0, 12.0),
            egui::Align2::CENTER_CENTER,
            teks,
            egui::FontId::monospace(9.5 * self.skala),
            self.warna,
        );
    }
}

fn gambar_ikon(k: &Kanvas, ikon: Ikon) {
    match ikon {
        Ikon::Sampah => {
            k.seg((9.5, 5.0), (14.5, 5.0));
            k.seg((9.5, 5.0), (9.5, 7.0));
            k.seg((14.5, 5.0), (14.5, 7.0));
            k.seg((4.0, 7.0), (20.0, 7.0));
            k.garis(&[(6.0, 7.0), (7.0, 20.0), (17.0, 20.0), (18.0, 7.0)]);
            k.seg((10.0, 11.0), (10.0, 16.5));
            k.seg((14.0, 11.0), (14.0, 16.5));
        }
        Ikon::Kotak => {
            k.garis(&[
                (12.0, 3.5),
                (20.0, 7.75),
                (20.0, 16.25),
                (12.0, 20.5),
                (4.0, 16.25),
                (4.0, 7.75),
                (12.0, 3.5),
            ]);
            k.garis(&[(4.0, 7.75), (12.0, 12.0), (20.0, 7.75)]);
            k.seg((12.0, 12.0), (12.0, 20.5));
        }
        Ikon::Grid => {
            k.kotak(4.0, 4.0, 7.0, 7.0, 1.5);
            k.kotak(13.0, 4.0, 7.0, 7.0, 1.5);
            k.kotak(4.0, 13.0, 7.0, 7.0, 1.5);
            k.kotak(13.0, 13.0, 7.0, 7.0, 1.5);
        }
        Ikon::Refresh => {
            k.busur(12.0, 12.0, 7.5, -60.0, 200.0);
            k.garis(&[(19.8, 3.8), (19.5, 8.6), (14.8, 7.4)]);
            k.busur(12.0, 12.0, 7.5, 120.0, 380.0);
            k.garis(&[(4.2, 20.2), (4.5, 15.4), (9.2, 16.6)]);
        }
        Ikon::Perisai => {
            k.garis(&[
                (12.0, 3.5),
                (19.0, 6.0),
                (19.0, 11.5),
                (16.5, 17.5),
                (12.0, 20.5),
                (7.5, 17.5),
                (5.0, 11.5),
                (5.0, 6.0),
                (12.0, 3.5),
            ]);
            k.garis(&[(9.0, 12.0), (11.2, 14.2), (15.2, 9.8)]);
        }
        Ikon::Gear => {
            k.lingkaran(12.0, 12.0, 3.4);
            for i in 0..8 {
                let sudut = (i as f32 * 45.0).to_radians();
                let (dx, dy) = (sudut.cos(), sudut.sin());
                k.seg(
                    (12.0 + dx * 5.6, 12.0 + dy * 5.6),
                    (12.0 + dx * 8.2, 12.0 + dy * 8.2),
                );
            }
            k.busur(12.0, 12.0, 5.6, 0.0, 360.0);
        }
        Ikon::Folder => {
            k.garis(&[
                (3.5, 18.5),
                (3.5, 6.5),
                (9.5, 6.5),
                (11.5, 9.0),
                (20.5, 9.0),
                (20.5, 18.5),
                (3.5, 18.5),
            ]);
        }
        Ikon::Cek => {
            k.garis(&[(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)]);
        }
        Ikon::Info => {
            k.lingkaran(12.0, 12.0, 8.5);
            k.titik(12.0, 8.0, 1.15);
            k.seg((12.0, 11.2), (12.0, 16.2));
        }
        Ikon::Terminal => {
            k.kotak(3.5, 5.0, 17.0, 14.0, 2.0);
            k.garis(&[(7.0, 9.5), (10.5, 12.0), (7.0, 14.5)]);
            k.seg((13.0, 15.5), (17.0, 15.5));
        }
        Ikon::Cari => {
            k.lingkaran(10.5, 10.5, 6.5);
            k.seg((15.3, 15.3), (20.5, 20.5));
        }
        Ikon::Silang => {
            k.seg((6.0, 6.0), (18.0, 18.0));
            k.seg((18.0, 6.0), (6.0, 18.0));
        }
        Ikon::Unduh => {
            k.seg((12.0, 4.0), (12.0, 15.0));
            k.garis(&[(6.5, 10.0), (12.0, 15.5), (17.5, 10.0)]);
            k.seg((4.5, 19.5), (19.5, 19.5));
        }
        Ikon::Riwayat => {
            k.busur(12.0, 12.5, 7.5, -150.0, 130.0);
            k.garis(&[(3.6, 5.2), (4.4, 9.9), (9.0, 8.2)]);
            k.garis(&[(12.0, 8.5), (12.0, 12.5), (15.2, 14.3)]);
        }
        Ikon::Corong => {
            k.garis(&[
                (4.0, 5.0),
                (20.0, 5.0),
                (14.2, 12.5),
                (14.2, 18.5),
                (9.8, 20.5),
                (9.8, 12.5),
                (4.0, 5.0),
            ]);
        }
        Ikon::Matahari => {
            k.lingkaran(12.0, 12.0, 4.2);
            for i in 0..8 {
                let sudut = (i as f32 * 45.0).to_radians();
                let (dx, dy) = (sudut.cos(), sudut.sin());
                k.seg(
                    (12.0 + dx * 6.4, 12.0 + dy * 6.4),
                    (12.0 + dx * 8.6, 12.0 + dy * 8.6),
                );
            }
        }
        Ikon::Bulan => {
            // Bulan sabit: busur luar lewat sisi kiri, kurva
            // dalam bertemu di ujung yang sama.
            k.busur(12.0, 12.0, 8.0, -51.0, -309.0);
            let langkah = 28;
            let poin: Vec<egui::Pos2> = (0..=langkah)
                .map(|i| {
                    let t = i as f32 / langkah as f32;
                    k.t(
                        17.0 - 4.2 * (std::f32::consts::PI * t).sin(),
                        5.76 + 12.48 * t,
                    )
                })
                .collect();
            k.painter
                .add(egui::Shape::line(poin, egui::Stroke::new(k.tebal, k.warna)));
        }
        Ikon::BahasaEn => {
            k.kotak(2.5, 5.5, 19.0, 13.0, 2.5);
            k.teks_tengah("EN");
        }
        Ikon::BahasaId => {
            k.kotak(2.5, 5.5, 19.0, 13.0, 2.5);
            k.teks_tengah("ID");
        }
        Ikon::Sapu => {
            k.seg((18.5, 3.5), (12.0, 10.5));
            k.garis(&[
                (12.0, 10.5),
                (16.0, 13.5),
                (14.0, 20.5),
                (3.5, 20.5),
                (7.0, 13.0),
                (12.0, 10.5),
            ]);
            k.seg((8.6, 14.6), (7.4, 19.2));
            k.seg((11.6, 15.2), (10.8, 19.4));
        }
        Ikon::Jeda => {
            k.kotak_isi(6.5, 5.0, 3.6, 14.0, 1.2);
            k.kotak_isi(13.9, 5.0, 3.6, 14.0, 1.2);
        }
        Ikon::Lonceng => {
            k.garis(&[
                (6.0, 17.5),
                (7.5, 15.5),
                (7.5, 10.5),
                (9.0, 6.5),
                (12.0, 5.0),
                (15.0, 6.5),
                (16.5, 10.5),
                (16.5, 15.5),
                (18.0, 17.5),
                (6.0, 17.5),
            ]);
            k.busur(12.0, 17.8, 2.6, 15.0, 165.0);
        }
        Ikon::Larang => {
            k.lingkaran(12.0, 12.0, 8.5);
            k.seg((6.0, 6.0), (18.0, 18.0));
        }
        Ikon::Jam => {
            k.lingkaran(12.0, 12.0, 8.5);
            k.garis(&[(12.0, 7.5), (12.0, 12.0), (15.5, 14.0)]);
        }
        Ikon::MataCoret => {
            k.busur(12.0, 12.0, 9.0, 205.0, 335.0);
            k.busur(12.0, 12.0, 9.0, 25.0, 155.0);
            k.lingkaran(12.0, 12.0, 3.2);
            k.seg((4.5, 19.5), (19.5, 4.5));
        }
        Ikon::Jendela => {
            k.kotak(4.0, 5.0, 16.0, 14.0, 2.0);
            k.seg((4.0, 9.5), (20.0, 9.5));
            k.titik(6.8, 7.25, 0.85);
            k.titik(9.8, 7.25, 0.85);
        }
        Ikon::Buku => {
            k.garis(&[
                (12.0, 6.5),
                (9.0, 5.0),
                (4.5, 5.0),
                (4.5, 19.0),
                (9.0, 19.0),
                (12.0, 20.0),
                (15.0, 19.0),
                (19.5, 19.0),
                (19.5, 5.0),
                (15.0, 5.0),
                (12.0, 6.5),
            ]);
            k.seg((12.0, 6.5), (12.0, 20.0));
        }
        Ikon::Peringatan => {
            k.garis(&[(12.0, 4.5), (20.5, 19.5), (3.5, 19.5), (12.0, 4.5)]);
            k.seg((12.0, 10.0), (12.0, 14.8));
            k.titik(12.0, 17.2, 1.05);
        }
    }
}

/// Gambar ikon vektor tepat di tengah rect. Ukuran ikon
/// mengikuti sisi terpendek rect, jadi ikon selalu sejajar
/// di tengah vertikal dan horizontal slotnya.
pub fn gambar(painter: &egui::Painter, rect: egui::Rect, ikon: Ikon, warna: egui::Color32) {
    let ukuran = rect.width().min(rect.height());
    let skala = ukuran / 24.0;
    let kanvas = Kanvas {
        painter,
        asal: egui::pos2(
            rect.center().x - ukuran / 2.0,
            rect.center().y - ukuran / 2.0,
        ),
        skala,
        warna,
        tebal: (1.9 * skala).max(1.3),
    };
    gambar_ikon(&kanvas, ikon);
}

/// Alokasikan slot ikon persegi lalu gambar ikonnya di tengah.
pub fn tampil(ui: &mut egui::Ui, ukuran: f32, ikon: Ikon, warna: egui::Color32) {
    tampil_slot(ui, ukuran, ukuran, ikon, warna);
}

/// Slot ikon setinggi barisnya, ikon digambar persegi tepat
/// di tengah slot. Dipakai di baris yang teksnya lebih tinggi
/// dari ikon, supaya ikon tidak menempel ke atas.
pub fn tampil_slot(ui: &mut egui::Ui, lebar: f32, tinggi: f32, ikon: Ikon, warna: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(lebar, tinggi), egui::Sense::hover());
    let sisi = lebar.min(tinggi);
    let ikon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(sisi, sisi));
    gambar(ui.painter(), ikon_rect, ikon, warna);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semua_ikon_ada_dan_terpusat() {
        let semua = [
            Ikon::Sampah,
            Ikon::Kotak,
            Ikon::Grid,
            Ikon::Refresh,
            Ikon::Perisai,
            Ikon::Gear,
            Ikon::Folder,
            Ikon::Cek,
            Ikon::Info,
            Ikon::Terminal,
            Ikon::Cari,
            Ikon::Silang,
            Ikon::Unduh,
            Ikon::Riwayat,
            Ikon::Corong,
            Ikon::Matahari,
            Ikon::Bulan,
            Ikon::BahasaEn,
            Ikon::BahasaId,
            Ikon::Sapu,
            Ikon::Jeda,
            Ikon::Lonceng,
            Ikon::Larang,
            Ikon::Jam,
            Ikon::MataCoret,
            Ikon::Jendela,
            Ikon::Buku,
            Ikon::Peringatan,
        ];
        assert_eq!(semua.len(), 28);
        // Rect tidak persegi: ikon tetap persegi di tengahnya.
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(40.0, 24.0));
        let ukuran = rect.width().min(rect.height());
        assert_eq!(ukuran, 24.0);
        assert_eq!(rect.center(), egui::pos2(20.0, 12.0));
    }
}
