// SPDX-License-Identifier: AGPL-3.0-only
//! Penulis PDF kecil untuk laporan teks dan tabel A4 (fon baku Helvetica, tanpa gambar).
//! Ditulis sendiri agar tidak menambah dependency, dan hasilnya deterministik: tidak memuat
//! waktu pembuatan, sehingga isi yang sama menghasilkan hash yang sama.

const LEBAR: f64 = 595.0;
const TINGGI: f64 = 842.0;
const TEPI: f64 = 50.0;
const ISI: f64 = LEBAR - 2.0 * TEPI;

/// Lebar huruf ASCII 32..=126 dalam 1/1000 ukuran fon (metrik baku Adobe).
#[rustfmt::skip]
const REGULER: [u16; 95] = [
    278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278,556,556,556,556,556,556,556,556,
    556,556,278,278,584,584,584,556,1015,667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,278,278,278,469,556,333,556,556,500,556,556,278,556,
    556,222,222,500,222,833,556,556,556,556,333,500,278,556,500,722,500,500,500,334,260,334,584,
];
#[rustfmt::skip]
const TEBAL: [u16; 95] = [
    278,333,474,556,556,889,722,238,333,333,389,584,278,333,278,278,556,556,556,556,556,556,556,556,
    556,556,333,333,584,584,584,611,975,722,722,722,722,667,611,778,722,278,556,722,611,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,333,278,333,584,556,333,556,611,556,611,556,333,611,
    611,278,278,556,278,889,611,611,611,611,389,556,333,611,556,778,556,556,500,389,280,389,584,
];

/// Kode WinAnsi satu huruf; yang tidak ada di fon baku menjadi '?'.
fn kode(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '\u{a0}'..='\u{ff}' => c as u32 as u8,
        '–' => 0x96,
        '—' => 0x97,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '…' => 0x85,
        _ => b'?',
    }
}

fn lebar(teks: &str, ukuran: f64, tebal: bool) -> f64 {
    let tabel = if tebal { &TEBAL } else { &REGULER };
    let n: u32 = teks
        .chars()
        .map(|c| match c {
            ' '..='~' => tabel[c as usize - 32] as u32,
            '—' | '…' => 1000,
            _ => 584,
        })
        .sum();
    n as f64 * ukuran / 1000.0
}

/// Pecah teks menjadi baris selebar `maks`; kata yang lebih panjang dari baris ikut dipecah.
fn bungkus(teks: &str, maks: f64, ukuran: f64, tebal: bool) -> Vec<String> {
    let mut hasil = Vec::new();
    for paragraf in teks.split('\n') {
        let mut baris = String::new();
        for kata in paragraf.split_whitespace() {
            let calon = if baris.is_empty() { kata.to_string() } else { format!("{baris} {kata}") };
            if lebar(&calon, ukuran, tebal) <= maks {
                baris = calon;
                continue;
            }
            if !baris.is_empty() {
                hasil.push(std::mem::take(&mut baris));
            }
            for c in kata.chars() {
                baris.push(c);
                if lebar(&baris, ukuran, tebal) > maks && baris.chars().count() > 1 {
                    baris.pop();
                    hasil.push(std::mem::replace(&mut baris, c.to_string()));
                }
            }
        }
        hasil.push(baris);
    }
    hasil
}

pub struct Pdf {
    halaman: Vec<String>,
    y: f64,
    kaki: String,
}

impl Pdf {
    /// `kaki` ditulis di bawah setiap halaman bersama nomor halaman.
    pub fn baru(kaki: &str) -> Self {
        Self { halaman: vec![String::new()], y: TINGGI - TEPI, kaki: kaki.to_string() }
    }

    fn tulis(&mut self, x: f64, y: f64, teks: &str, ukuran: f64, tebal: bool) {
        let hex: String = teks.chars().map(|c| format!("{:02X}", kode(c))).collect();
        let fon = if tebal { "F2" } else { "F1" };
        if let Some(h) = self.halaman.last_mut() {
            h.push_str(&format!("BT /{fon} {ukuran} Tf {x:.2} {y:.2} Td <{hex}> Tj ET\n"));
        }
    }

    fn garis(&mut self, y: f64) {
        if let Some(h) = self.halaman.last_mut() {
            h.push_str(&format!("0.75 G 0.5 w {TEPI} {y:.2} m {:.2} {y:.2} l S\n", LEBAR - TEPI));
        }
    }

    /// Pindah halaman bila sisa ruang kurang dari `tinggi`. True bila pindah.
    fn sediakan(&mut self, tinggi: f64) -> bool {
        if self.y - tinggi >= TEPI + 20.0 {
            return false;
        }
        self.halaman.push(String::new());
        self.y = TINGGI - TEPI;
        true
    }

    fn blok(&mut self, teks: &str, ukuran: f64, tebal: bool) {
        let tinggi = ukuran * 1.4;
        for b in bungkus(teks, ISI, ukuran, tebal) {
            self.sediakan(tinggi);
            self.y -= tinggi;
            self.tulis(TEPI, self.y, &b, ukuran, tebal);
        }
    }

    pub fn judul(&mut self, teks: &str) {
        self.blok(teks, 15.0, true);
        self.y -= 4.0;
    }

    pub fn subjudul(&mut self, teks: &str) {
        self.sediakan(60.0); // jangan tertinggal sendirian di dasar halaman
        self.y -= 12.0;
        self.blok(teks, 11.0, true);
        self.y -= 3.0;
    }

    pub fn paragraf(&mut self, teks: &str) {
        self.blok(teks, 9.5, false);
        self.y -= 3.0;
    }

    pub fn pasangan(&mut self, baris: &[(&str, String)]) {
        let isi: Vec<Vec<String>> = baris.iter().map(|(k, v)| vec![k.to_string(), v.clone()]).collect();
        self.isi_tabel(&[0.3, 0.7], None, &isi);
    }

    /// `porsi`: bagian lebar tiap kolom, berjumlah 1. Kepala diulang di halaman berikutnya.
    pub fn tabel(&mut self, porsi: &[f64], kepala: &[&str], baris: &[Vec<String>]) {
        let kepala: Vec<String> = kepala.iter().map(|k| k.to_string()).collect();
        self.isi_tabel(porsi, Some(&kepala), baris);
    }

    fn isi_tabel(&mut self, porsi: &[f64], kepala: Option<&Vec<String>>, baris: &[Vec<String>]) {
        if let Some(k) = kepala {
            self.sediakan(50.0);
            self.baris_tabel(porsi, k, true);
        }
        for b in baris {
            let baris_terbanyak = Self::sel(porsi, b, false).iter().map(Vec::len).max().unwrap_or(1);
            // Baris yang lebih tinggi dari satu halaman dibiarkan dipecah di baris_tabel.
            if self.sediakan((baris_terbanyak as f64 * 12.0 + 5.0).min(600.0)) {
                if let Some(k) = kepala {
                    self.baris_tabel(porsi, k, true);
                }
            }
            self.baris_tabel(porsi, b, false);
        }
        self.y -= 4.0;
    }

    fn sel(porsi: &[f64], isi: &[String], tebal: bool) -> Vec<Vec<String>> {
        porsi.iter().zip(isi).map(|(p, t)| bungkus(t, ISI * p - 8.0, 9.0, tebal)).collect()
    }

    fn baris_tabel(&mut self, porsi: &[f64], isi: &[String], tebal: bool) {
        let sel = Self::sel(porsi, isi, tebal);
        let n = sel.iter().map(Vec::len).max().unwrap_or(0);
        for i in 0..n {
            self.sediakan(12.0);
            self.y -= 12.0;
            let mut x = TEPI;
            for (p, s) in porsi.iter().zip(&sel) {
                if let Some(t) = s.get(i) {
                    self.tulis(x, self.y, t, 9.0, tebal);
                }
                x += ISI * p;
            }
        }
        self.y -= 5.0;
        self.garis(self.y);
    }

    pub fn selesai(mut self) -> Vec<u8> {
        let n = self.halaman.len();
        let kaki = std::mem::take(&mut self.kaki);
        let mut objek = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!(
                "<< /Type /Pages /Count {n} /Kids [{}] >>",
                (0..n).map(|i| format!("{} 0 R", 5 + i * 2)).collect::<Vec<_>>().join(" ")
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".into(),
        ];
        let halaman = std::mem::take(&mut self.halaman);
        for (i, isi) in halaman.into_iter().enumerate() {
            self.halaman = vec![isi];
            let nomor = format!("Halaman {} dari {n}", i + 1);
            self.tulis(LEBAR - TEPI - lebar(&nomor, 8.0, false), 35.0, &nomor, 8.0, false);
            let teks = bungkus(&kaki, ISI - 90.0, 8.0, false).into_iter().next().unwrap_or_default();
            self.tulis(TEPI, 35.0, &teks, 8.0, false);
            let isi = self.halaman.pop().unwrap_or_default();
            objek.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {LEBAR} {TINGGI}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                6 + i * 2
            ));
            objek.push(format!("<< /Length {} >>\nstream\n{isi}endstream", isi.len()));
        }
        let mut keluar = String::from("%PDF-1.4\n");
        let mut posisi = Vec::new();
        for (i, o) in objek.iter().enumerate() {
            posisi.push(keluar.len());
            keluar.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
        }
        let xref = keluar.len();
        keluar.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objek.len() + 1));
        for p in posisi {
            keluar.push_str(&format!("{p:010} 00000 n \n"));
        }
        keluar.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objek.len() + 1
        ));
        keluar.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baris_tidak_melebihi_lebar_dan_tidak_ada_kata_hilang() {
        let teks = "Persentase desa mandiri menurut kecamatan dan katayangsangatpanjangsekalitanpaspasi akhir";
        let b = bungkus(teks, 90.0, 9.0, false);
        assert!(b.iter().all(|x| lebar(x, 9.0, false) <= 90.0), "{b:?}");
        assert_eq!(b.concat().replace(' ', ""), teks.replace(' ', ""));
    }

    #[test]
    fn tabel_panjang_berganti_halaman_dan_posisi_objek_benar() {
        let mut p = Pdf::baru("Uji");
        p.judul("Laporan");
        let baris: Vec<Vec<String>> = (0..120).map(|i| vec![format!("Desa {i}"), "Catatan – “uji”".into()]).collect();
        p.tabel(&[0.4, 0.6], &["Wilayah", "Catatan"], &baris);
        let b = p.selesai();
        let t = String::from_utf8(b).unwrap();
        assert!(t.matches("/Type /Page ").count() >= 3);
        let mulai = t.rfind("xref\n0 ").unwrap();
        for (i, l) in t[mulai..].lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() {
            let pos: usize = l[..10].parse().unwrap();
            assert!(t[pos..].starts_with(&format!("{} 0 obj", i + 1)));
        }
    }
}
