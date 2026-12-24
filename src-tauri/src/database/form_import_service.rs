// SPDX-License-Identifier: AGPL-3.0-only
//! Impor isian formulir dari satu berkas Excel atau CSV: daftar acuan, kegiatan, dataset, kolom,
//! variabel, rekap, indikator, aturan pemeriksaan, widget, dan pemetaan portal.
//! Spesifikasi: `docs/spec/impor-isian.md`.
//!
//! Pratinjau menjalankan penyimpanan yang sesungguhnya lalu membatalkannya, jadi yang lolos di
//! pratinjau pasti lolos saat disimpan. Yang sudah ada tidak ditimpa: hanya isian kosong yang diisi.
//!
//! AREA BERISIKO: menulis struktur data dan audit. Butuh tinjauan manusia.
use crate::database::audit::buat_batch;
use crate::database::dashboard_service::{self, WidgetInput};
use crate::database::indicator_service::{self, HitungAcuan, IndicatorInput, IndicatorMetadata, IndicatorVariabel};
use crate::database::mapping_service::{self, MappingInput};
use crate::database::metadata_service::{self, Kegiatan, MetadataDataset, MetadataVariabel};
use crate::database::models::{BuatDatasetInput, BuatVariableInput, Dataset, Variable};
use crate::database::quality_service::{self, AturanImpor, AturanInput};
use crate::database::recap_service::{self, RekapInput};
use crate::database::record_column_service::{self, kode_kolom, KolomInput};
use crate::database::ref_list_service::{self, padat, TUNGGAL};
use crate::database::{dataset_service, variable_service};
use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Awal catatan batch; riwayat perubahan mengenali impor isian darinya.
pub const PENANDA_BATCH: &str = "Impor isian";
/// Profil portal yang dipakai halaman Lembar Input SDI.
const PROFIL_PORTAL: &str = "karangasem-sdi-sektoral";

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

// ── Susunan berkas ───────────────────────────────────────────────────────────

/// Nama kolom, wajib atau tidak, dan cara mengisinya.
#[derive(Debug)]
pub struct Kol(pub &'static str, pub bool, pub &'static str);

#[derive(Debug)]
pub struct Lembar {
    pub nama: &'static str,
    pub kolom: &'static [Kol],
}

const YA: &str = "Ya atau Tidak";
const NAMA_DATASET: &str = "Nama dataset. Boleh kosong bila berkasnya memuat satu dataset saja";

/// Semua lembar yang dikenal, urut pemrosesan: yang dirujuk lebih dulu daripada yang merujuk.
pub const LEMBAR: [Lembar; 10] = [
    Lembar {
        nama: "Daftar Acuan",
        kolom: &[
            Kol("Daftar", true, "Nama daftarnya, misalnya OPD. Ulangi di setiap baris"),
            Kol("Nama Baris", true, "Satu nama per baris"),
        ],
    },
    Lembar {
        nama: "Kegiatan",
        kolom: &[
            Kol("Judul Kegiatan", true, "Judul kegiatan statistik"),
            Kol("Penyelenggara", false, ""),
            Kol("Unit Penanggung Jawab", false, "Misalnya nama bidang"),
            Kol("Tujuan", false, ""),
            Kol("Cara Pengumpulan Data", false, "Kompilasi produk administrasi, Pencacahan lengkap, Survei, atau Cara lain"),
            Kol("Metode Pengumpulan", false, "Misalnya Pengumpulan data sekunder"),
            Kol("Sarana Pengumpulan", false, ""),
            Kol("Unit Observasi", false, "Misalnya Desa"),
            Kol("Jadwal", false, ""),
            Kol("Frekuensi", false, "Misalnya Tahunan"),
            Kol("Cakupan Wilayah", false, ""),
            Kol("Tahun Kegiatan", false, "Empat angka. Kosong berarti mengikuti periode data"),
            Kol("Penanggung Jawab Teknis", false, "Jabatan"),
            Kol("Alamat Penyelenggara", false, ""),
            Kol("Nomor Rekomendasi BPS", false, ""),
            Kol("Sektor", false, ""),
            Kol("Tingkat Penyajian", false, ""),
            Kol("Rencana Rilis", false, ""),
            Kol("Latar Belakang", false, ""),
            Kol("Pemeriksaan Kualitas", false, ""),
        ],
    },
    Lembar {
        nama: "Dataset",
        kolom: &[
            Kol("Nama", true, "Nama dataset"),
            Kol("Satu Baris Mewakili", true, "Desa, Kecamatan, Tanpa acuan, atau nama daftar buatan sendiri. Untuk daftar rincian: rincian rekapnya"),
            Kol("Daftar Wilayah", false, "Hanya bila ada lebih dari satu daftar wilayah"),
            Kol("Tipe Periode", false, "Tahunan (bawaan), Semesteran, Triwulanan, Bulanan, Tanggal, atau Tanpa periode"),
            Kol("Bentuk Data", false, "Angka (bawaan), Daftar rincian, atau Daftar pegawai"),
            Kol("Satu Baris Adalah Satu", false, "Hanya untuk daftar rincian, misalnya barang"),
            Kol("Deskripsi", false, ""),
            Kol("Domain", false, "Misalnya pemberdayaan"),
            Kol("Penanggung Jawab", false, ""),
            Kol("Sumber", false, ""),
            Kol("Klaster", false, "Pilihan di tab Metadata, misalnya Ekonomi"),
            Kol("Klasifikasi", false, "Terbuka, Terbatas, atau Tertutup"),
            Kol("Jenis Data", false, "Misalnya Data statistik"),
            Kol("Produsen Data", false, ""),
            Kol("Pengompilasi", false, ""),
            Kol("Waktu Pengumpulan", false, ""),
            Kol("Jadwal Pemutakhiran", false, ""),
            Kol("Kegiatan Statistik", false, "Judul kegiatan yang sudah ada atau yang ada di lembar Kegiatan"),
            Kol("Tahun Daftar Data", false, "Empat angka"),
            Kol("Nomor Berita Acara", false, ""),
            Kol("Tanggal Berita Acara", false, "TTTT-BB-HH"),
        ],
    },
    Lembar {
        nama: "Kolom",
        kolom: &[
            Kol("Dataset", false, NAMA_DATASET),
            Kol("Nama", true, "Nama kolom pada dataset daftar rincian"),
            Kol("Tipe Data", true, "Teks, Bilangan bulat, Bilangan desimal, Tanggal, Ya/Tidak, atau Pilihan dari daftar"),
            Kol("Daftar Acuan", false, "Hanya untuk pilihan dari daftar: Desa, Kecamatan, atau nama daftarnya"),
            Kol("Satuan", false, ""),
            Kol("Definisi", false, ""),
            Kol("Wajib Diisi", false, YA),
            Kol("Pengenal", false, "Ya untuk satu kolom yang isinya tidak pernah kembar, misalnya nomor register"),
            Kol("Data Pribadi", false, "Ya untuk nama orang, NIP, dan sejenisnya"),
        ],
    },
    Lembar {
        nama: "Variabel",
        kolom: &[
            Kol("Dataset", false, NAMA_DATASET),
            Kol("Nama", true, "Nama variabel"),
            Kol("Kode", false, "Kosong berarti dibuat dari namanya"),
            Kol("Tipe Data", true, "Bilangan bulat, Bilangan desimal, Teks, Tanggal, Ya/Tidak, atau Kategori"),
            Kol("Satuan", false, ""),
            Kol("Konsep", false, ""),
            Kol("Definisi", false, ""),
            Kol("Wajib Diisi", false, YA),
            Kol("Alias", false, ""),
            Kol("Referensi Waktu", false, ""),
            Kol("Referensi Pemilihan", false, ""),
            Kol("Klasifikasi Isian", false, "Misalnya 1 = Aktif, 2 = Tidak aktif"),
            Kol("Kalimat Pertanyaan", false, ""),
            Kol("Dapat Diakses Umum", false, "Ya (bawaan) atau Tidak"),
        ],
    },
    Lembar {
        nama: "Rekap",
        kolom: &[
            Kol("Dataset", false, NAMA_DATASET),
            Kol("Nama Rekap", true, "Misalnya Jumlah barang rusak berat"),
            Kol("Kolom Dijumlahkan", false, "Kosong berarti menghitung banyaknya baris"),
            Kol("Hanya Baris yang", false, "Nama kolom penyaring. Kosong berarti semua baris"),
            Kol("Berisi", false, "Isi kolom penyaring yang dihitung"),
            Kol("Satuan", false, ""),
        ],
    },
    Lembar {
        nama: "Indikator",
        kolom: &[
            Kol("Kode", false, "Kosong berarti dibuat dari namanya. Baris lanjutan mengulang kodenya atau mengosongkan Kode dan Nama"),
            Kol("Nama", true, "Nama indikator"),
            Kol("Satuan", false, ""),
            Kol("Formula", true, "Memakai alias, misalnya ratio(binaan, kelompok) * 100"),
            Kol("Alias", false, "Sebutan bilangan di formula. Satu baris untuk satu bilangan"),
            Kol("Cara Hitung", false, "Jumlahkan nilai (bawaan), Hitung baris yang berisi, Hitung baris dengan teks, atau Jumlah baris daftar acuan"),
            Kol("Dataset", false, "Dataset asal bilangan, atau nama daftar acuannya"),
            Kol("Variabel", false, "Kode atau nama variabel. Untuk daftar acuan wilayah: Desa saja, Desa dan kelurahan, Kelurahan saja, atau Kecamatan"),
            Kol("Teks yang Dihitung", false, "Hanya untuk Hitung baris dengan teks"),
            Kol("Tahun Sebelumnya", false, "Ya bila bilangan ini memakai data tahun lalu"),
            Kol("Konsep", false, ""),
            Kol("Definisi", false, ""),
            Kol("Interpretasi", false, ""),
            Kol("Metode Penghitungan", false, "Kalimat"),
            Kol("Ukuran", false, "Jumlah, Persentase, Rasio, Indeks, Rata-rata, Selisih, Nilai, atau Skor"),
            Kol("Klasifikasi Penyajian", false, ""),
            Kol("Level Estimasi", false, ""),
            Kol("Kegiatan Penghasil", false, ""),
            Kol("Dasar Hukum", false, "Tulis RPJMD bila indikator RPJMD"),
            Kol("Indikator Pembangun", false, "Hanya untuk indikator komposit"),
            Kol("Boleh Dipublikasikan", false, "Ya (bawaan) atau Tidak"),
        ],
    },
    Lembar {
        nama: "Aturan",
        kolom: &[
            Kol("Dataset", false, NAMA_DATASET),
            Kol("Jenis Aturan", true, "Cakupan data, Rentang nilai, Perubahan antarperiode, Dua data harus sama, Total sama dengan jumlah rincian, atau Bagian tidak melebihi keseluruhan"),
            Kol("Cakupan", false, "Untuk cakupan data: Semua desa dan kelurahan, Semua desa (tanpa kelurahan), Semua kecamatan, Kabupaten, Semua baris di daftar, atau Nilai keseluruhan"),
            Kol("Data", false, "Variabel yang diperiksa, totalnya, atau bagiannya"),
            Kol("Pembanding", false, "Variabel, indikator, atau variabel dataset lain dengan tulisan Dataset > variabel. Rincian dipisah titik koma"),
            Kol("Dibandingkan Per", false, "Untuk dua data harus sama: Kabupaten (bawaan), Kecamatan, Desa, Totalnya, atau Setiap baris"),
            Kol("Batas Bawah", false, "Untuk rentang nilai"),
            Kol("Batas Atas", false, "Untuk rentang nilai, atau persen perubahan terbesar"),
            Kol("Selisih Diterima", false, "Kosong berarti nol"),
            Kol("Bila Tidak Terpenuhi", false, "Galat (bawaan) atau Peringatan"),
        ],
    },
    Lembar {
        nama: "Widget",
        kolom: &[
            Kol("Bentuk", true, "Kartu, Batang, Tren, atau Tabel"),
            Kol("Indikator", true, "Kode atau nama indikator. Tabel boleh memuat sampai 8, dipisah titik koma"),
            Kol("Ukuran", false, "Kecil, Sedang, atau Lebar"),
            Kol("Judul", false, "Kosong berarti dibuat otomatis"),
        ],
    },
    Lembar {
        nama: "Pemetaan Portal",
        kolom: &[
            Kol("Bidang", true, ""),
            Kol("Sub Bidang", false, ""),
            Kol("Kategori Laporan", false, ""),
            Kol("Judul Kolom", true, "Judul kolom di portal"),
            Kol("Satuan Unit", false, ""),
            Kol("Tipe Sumber", false, "Indikator (bawaan) atau Variabel"),
            Kol("Sumber", true, "Kode atau nama indikator atau variabel"),
        ],
    },
];

pub const PETUNJUK: &str = "Petunjuk";

/// Satu lembar seperti dibaca sidecar.
#[derive(Debug, Clone)]
pub struct LembarBaca {
    pub nama: String,
    pub kolom: Vec<String>,
    pub baris: Vec<Value>,
    /// Nomor baris di berkas, sejajar dengan `baris`.
    pub nomor: Vec<i64>,
}

#[derive(Debug, Clone)]
struct Baris {
    lembar: &'static Lembar,
    nomor: i64,
    sel: HashMap<String, String>,
}

impl Baris {
    fn isi(&self, kolom: &str) -> Option<&str> {
        debug_assert!(self.lembar.kolom.iter().any(|k| k.0 == kolom), "{kolom} tidak ada di {}", self.lembar.nama);
        self.sel.get(&padat(kolom)).map(String::as_str)
    }
    fn teks(&self, kolom: &str) -> Option<String> {
        self.isi(kolom).map(String::from)
    }
    fn ya(&self, kolom: &str) -> Result<Option<bool>, String> {
        let Some(t) = self.isi(kolom) else { return Ok(None) };
        match padat(t).as_str() {
            "ya" | "y" | "true" | "benar" | "1" | "x" => Ok(Some(true)),
            "tidak" | "t" | "false" | "salah" | "0" => Ok(Some(false)),
            _ => Err(format!("{kolom} berisi \"{t}\". Tulis Ya atau Tidak.")),
        }
    }
    fn angka(&self, kolom: &str) -> Result<Option<f64>, String> {
        let Some(t) = self.isi(kolom) else { return Ok(None) };
        // Sel angka sampai di sini bertitik desimal; ketikan orang memakai koma.
        let rapi = t.trim_end_matches('%').trim();
        let rapi = if rapi.contains(',') { rapi.replace('.', "").replace(',', ".") } else { rapi.to_string() };
        rapi.parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(Some)
            .ok_or_else(|| format!("{kolom} berisi \"{t}\", bukan angka."))
    }
}

#[derive(Debug, Default)]
pub struct Berkas {
    baris: Vec<Baris>,
    /// Hal yang tidak ikut dibaca, untuk diberitahukan ke pengguna.
    pub catatan: Vec<String>,
}

fn sel_teks(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "Ya" } else { "Tidak" }.to_string(),
        Value::Null => String::new(),
        v => record_column_service::teks_nilai(v).trim().to_string(),
    }
}

/// Lembar dikenali dari namanya. Berkas CSV tidak punya nama lembar, jadi dikenali dari kolomnya:
/// semua kolom wajib ada dan tidak ada kolom asing.
fn kenali(l: &LembarBaca) -> Option<&'static Lembar> {
    if let Some(k) = LEMBAR.iter().find(|k| padat(k.nama) == padat(&l.nama)) {
        return Some(k);
    }
    let punya: HashSet<String> = l.kolom.iter().map(|k| padat(k)).collect();
    // Kolom dan Variabel bisa sama-sama cocok; variabel jauh lebih sering dipakai.
    LEMBAR
        .iter()
        .filter(|k| {
            k.kolom.iter().all(|c| !c.1 || punya.contains(&padat(c.0)))
                && punya.iter().all(|p| k.kolom.iter().any(|c| padat(c.0) == *p))
        })
        .min_by_key(|k| k.nama == "Kolom")
}

pub fn susun(isi: Vec<LembarBaca>) -> Result<Berkas, String> {
    let mut b = Berkas::default();
    let mut dilewati = Vec::new();
    let belum_diisi: Vec<&str> =
        isi.iter().filter(|l| l.baris.is_empty()).filter_map(|l| kenali(l).map(|k| k.nama)).collect();
    for l in isi {
        if l.baris.is_empty() || padat(&l.nama) == padat(PETUNJUK) {
            continue;
        }
        let Some(k) = kenali(&l) else {
            dilewati.push(l.nama);
            continue;
        };
        let punya: HashMap<String, &String> = l.kolom.iter().map(|k| (padat(k), k)).collect();
        let kurang: Vec<&str> =
            k.kolom.iter().filter(|c| c.1 && !punya.contains_key(&padat(c.0))).map(|c| c.0).collect();
        if !kurang.is_empty() {
            return Err(format!("Lembar {} belum punya isi di kolom {}.", l.nama, kurang.join(", ")));
        }
        let asing: Vec<String> = l
            .kolom
            .iter()
            .filter(|c| !k.kolom.iter().any(|x| padat(x.0) == padat(c)))
            .map(|c| c.replace('_', " "))
            .collect();
        if !asing.is_empty() {
            b.catatan.push(format!("Kolom {} di lembar {} tidak dikenal, jadi tidak dibaca.", asing.join(", "), l.nama));
        }
        for (i, v) in l.baris.iter().enumerate() {
            let sel: HashMap<String, String> = punya
                .iter()
                .map(|(p, asli)| (p.clone(), sel_teks(&v[asli.as_str()])))
                .filter(|(_, t)| !t.is_empty())
                .collect();
            if !sel.is_empty() {
                b.baris.push(Baris { lembar: k, nomor: l.nomor.get(i).copied().unwrap_or(i as i64 + 2), sel });
            }
        }
    }
    if b.baris.is_empty() && !belum_diisi.is_empty() {
        return Err(format!(
            "Tidak ada isian yang bisa dibaca karena lembar {} belum diisi. Isi mulai baris di bawah judul kolom, simpan berkasnya, lalu impor lagi.",
            belum_diisi.join(", ")
        ));
    }
    if b.baris.is_empty() {
        let nama: Vec<&str> = LEMBAR.iter().map(|l| l.nama).collect();
        return Err(format!("Tidak ada isian yang bisa dibaca. Nama lembar yang dikenal: {}. Unduh templatnya untuk contoh.", nama.join(", ")));
    }
    if !dilewati.is_empty() {
        b.catatan.push(format!("Lembar yang tidak dibaca: {}.", dilewati.join(", ")));
    }
    Ok(b)
}

/// Isi templat: lembar petunjuk, lalu satu lembar kosong untuk setiap jenis yang diminta.
pub fn templat(diminta: &[String]) -> Value {
    let dipakai: Vec<&Lembar> =
        LEMBAR.iter().filter(|l| diminta.is_empty() || diminta.iter().any(|d| d == l.nama)).collect();
    let petunjuk: Vec<Value> = dipakai
        .iter()
        .flat_map(|l| l.kolom.iter().map(|k| json!([l.nama, k.0, if k.1 { "Wajib" } else { "" }, k.2])))
        .collect();
    let mut lembar: Vec<Value> = dipakai
        .iter()
        .map(|l| json!({ "name": l.nama, "columns": l.kolom.iter().map(|k| k.0).collect::<Vec<_>>(), "rows": [] }))
        .collect();
    lembar.push(json!({
        "name": PETUNJUK,
        "title": "Cara mengisi",
        "notes": ["Lembar dan kolom yang tidak dipakai boleh dikosongkan atau dihapus. Nama lembar dan judul kolom jangan diubah."],
        "columns": ["Lembar", "Kolom", "Wajib", "Isian"],
        "rows": petunjuk,
    }));
    json!(lembar)
}

// ── Hasil ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub lembar: String,
    pub baris: i64,
    pub nama: String,
    /// baru | dilengkapi | ada | galat
    pub status: String,
    pub pesan: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HasilIsian {
    pub items: Vec<Item>,
    pub catatan: Vec<String>,
}

enum Nasib {
    Baru(Option<String>),
    Dilengkapi(String),
    Ada(Option<String>),
}

/// Mengisi yang masih kosong dan mencatat yang isinya berbeda.
#[derive(Default)]
struct Pengisi {
    diisi: Vec<String>,
    beda: Vec<String>,
}

impl Pengisi {
    fn isi(&mut self, tujuan: &mut Option<String>, baru: Option<String>, kolom: &str) {
        let Some(baru) = baru else { return };
        match tujuan.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            None => {
                *tujuan = Some(baru);
                self.diisi.push(kolom.into());
            }
            Some(lama) if lama == baru => {}
            Some(_) => self.beda.push(kolom.into()),
        }
    }
    fn banding(&mut self, sama: bool, kolom: &str) {
        if !sama {
            self.beda.push(kolom.into());
        }
    }
    fn nasib(self, baru: bool) -> Nasib {
        let beda = (!self.beda.is_empty())
            .then(|| format!("Berbeda dari berkas dan tidak diubah: {}.", self.beda.join(", ")));
        if baru {
            Nasib::Baru(None)
        } else if self.diisi.is_empty() {
            Nasib::Ada(beda)
        } else {
            let diisi = format!("Diisi: {}.", self.diisi.join(", "));
            Nasib::Dilengkapi(beda.map_or(diisi.clone(), |b| format!("{diisi} {b}")))
        }
    }
}

// ── Pengimpor ────────────────────────────────────────────────────────────────

struct Pengimpor<'a, 'b> {
    tx: &'a Transaction<'b>,
    batch: i64,
    oleh: &'a str,
    /// Dataset untuk baris yang tidak menyebut dataset.
    bawaan: Option<i64>,
    /// Entitas yang sudah disebut di berkas ini, supaya baris kembar ketahuan.
    disebut: HashSet<(&'static str, String)>,
    indikator_baru: Vec<i64>,
}

fn tipe_periode(t: &str) -> Result<&'static str, String> {
    Ok(match padat(t).as_str() {
        "tahunan" => "tahunan",
        "semesteran" => "semesteran",
        "triwulanan" => "triwulanan",
        "bulanan" => "bulanan",
        "tanggal" | "harian" => "tanggal",
        "tanpaperiode" => "tanpa_periode",
        _ => return Err(format!("Tipe Periode \"{t}\" tidak dikenal. Pilih Tahunan, Semesteran, Triwulanan, Bulanan, Tanggal, atau Tanpa periode.")),
    })
}

fn tipe_data(t: &str) -> Result<&'static str, String> {
    Ok(match padat(t).as_str() {
        "bilanganbulat" | "integer" => "integer",
        "bilangandesimal" | "desimal" | "decimal" => "decimal",
        "teks" | "text" => "text",
        "tanggal" | "date" => "date",
        "yatidak" | "boolean" => "boolean",
        "kategori" | "category" => "category",
        "pilihandaridaftar" | "list" => "list",
        _ => return Err(format!("Tipe Data \"{t}\" tidak dikenal. Pilih Bilangan bulat, Bilangan desimal, Teks, Tanggal, Ya/Tidak, atau Kategori.")),
    })
}

fn pecah(t: &str) -> Vec<&str> {
    t.split([';', '\n']).map(str::trim).filter(|s| !s.is_empty()).collect()
}

/// Kode dari nama: "Jumlah KK" menjadi jumlah_kk.
fn kode_dari(nama: &str) -> String {
    kode_kolom(&nama.replace(|c: char| !c.is_alphanumeric(), " ")).trim_matches('_').to_string()
}

/// Satu yang cocok menurut kode persis, atau menurut nama yang tidak kembar.
fn cari_satu<'t, T>(
    semua: &'t [T],
    teks: &str,
    kode: impl Fn(&T) -> &str,
    nama: impl Fn(&T) -> &str,
) -> Result<Option<&'t T>, String> {
    if let Some(x) = semua.iter().find(|x| kode(x).eq_ignore_ascii_case(teks)) {
        return Ok(Some(x));
    }
    let cocok: Vec<&T> = semua.iter().filter(|x| padat(nama(x)) == padat(teks)).collect();
    match cocok.as_slice() {
        [] => Ok(None),
        [x] => Ok(Some(x)),
        _ => Err(format!("Ada {} yang bernama \"{teks}\". Tulis kodenya.", cocok.len())),
    }
}

impl Pengimpor<'_, '_> {
    fn sekali(&mut self, lembar: &'static str, kunci: &str) -> Result<(), String> {
        if self.disebut.insert((lembar, padat(kunci))) {
            Ok(())
        } else {
            Err("Tertulis lebih dari sekali di berkas ini.".into())
        }
    }

    fn cari_dataset(&self, nama: &str) -> Result<Option<Dataset>, String> {
        Ok(dataset_service::daftar_dataset(self.tx)?.into_iter().find(|d| padat(&d.name) == padat(nama)))
    }

    fn dataset(&self, nama: Option<&str>) -> Result<Dataset, String> {
        match nama {
            Some(n) => self.cari_dataset(n)?.ok_or_else(|| format!("Dataset \"{n}\" belum ada. Tambahkan di lembar Dataset atau periksa namanya.")),
            None => {
                let id = self.bawaan.ok_or("Kolom Dataset wajib diisi.")?;
                dataset_service::ambil_dataset(self.tx, id)
            }
        }
    }

    fn variabel(&self, ds: &Dataset, teks: &str) -> Result<Variable, String> {
        let semua = variable_service::daftar_variable(self.tx, ds.id)?;
        cari_satu(&semua, teks, |v| &v.code, |v| &v.name)?
            .cloned()
            .ok_or_else(|| format!("Variabel \"{teks}\" tidak ada di dataset {}.", ds.name))
    }

    fn cari_indikator(&self, teks: &str) -> Result<Option<i64>, String> {
        let semua: Vec<(i64, String, String)> = self
            .tx
            .prepare("SELECT id, code, name FROM indicator WHERE archived_at IS NULL")
            .map_err(err)?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?;
        Ok(cari_satu(&semua, teks, |i| &i.1, |i| &i.2)?.map(|i| i.0))
    }

    fn pilihan(&self, kind: &str, kolom: &str, teks: Option<&str>) -> Result<Option<String>, String> {
        let Some(t) = teks else { return Ok(None) };
        let semua: Vec<_> =
            metadata_service::daftar_pilihan(self.tx)?.into_iter().filter(|p| p.kind == kind).collect();
        let cocok = semua.iter().find(|p| padat(&p.name) == padat(t) || padat(&p.code) == padat(t));
        cocok.map(|p| Some(p.code.clone())).ok_or_else(|| {
            let nama: Vec<&str> = semua.iter().map(|p| p.name.as_str()).collect();
            format!("{kolom} \"{t}\" tidak dikenal. Pilih {}.", nama.join(", "))
        })
    }

    /// Daftar dan tingkat baris dari "Desa", "Kecamatan", "Tanpa acuan", atau nama daftar.
    fn acuan(&self, teks: &str, wilayah: Option<&str>) -> Result<(i64, Option<String>), String> {
        let semua = ref_list_service::daftar(self.tx)?;
        let tingkat = match padat(teks).as_str() {
            "tanpaacuan" | "nilaikeseluruhan" | "keseluruhan" => return Ok((TUNGGAL, None)),
            "desa" | "desaataukelurahan" | "desadankelurahan" | "desakelurahan" => "desa",
            "kecamatan" => "kecamatan",
            nama => {
                return semua
                    .iter()
                    .find(|d| d.kind == "umum" && padat(&d.name) == nama)
                    .map(|d| (d.id, None))
                    .ok_or_else(|| format!("Daftar acuan \"{teks}\" belum ada. Tulis Desa, Kecamatan, Tanpa acuan, atau tambahkan daftarnya di lembar Daftar Acuan."));
            }
        };
        let daftar: Vec<_> = semua.iter().filter(|d| d.kind == "wilayah" && d.jumlah > 0).collect();
        let dipilih = match (wilayah, daftar.as_slice()) {
            (_, []) => return Err("Daftar wilayah belum ada. Ambil dulu dari rujukan nasional lewat Katalog, Daftar Acuan Baru.".into()),
            (Some(w), d) => d.iter().find(|d| padat(&d.name) == padat(w)).ok_or_else(|| format!("Daftar wilayah \"{w}\" tidak ditemukan."))?,
            (None, [satu]) => satu,
            (None, d) => {
                let nama: Vec<&str> = d.iter().map(|d| d.name.as_str()).collect();
                return Err(format!("Ada beberapa daftar wilayah. Isi kolom Daftar Wilayah dengan salah satunya: {}.", nama.join(", ")));
            }
        };
        Ok((dipilih.id, Some(tingkat.into())))
    }

    fn daftar_acuan(&mut self, nama: &str, baris: &[Baris]) -> Result<Nasib, String> {
        let isi: Vec<String> = baris.iter().filter_map(|b| b.teks("Nama Baris")).collect();
        let ada = ref_list_service::daftar(self.tx)?.into_iter().find(|d| padat(&d.name) == padat(nama));
        match ada {
            None => {
                ref_list_service::buat_tx(self.tx, nama, &isi, self.batch, self.oleh)?;
                Ok(Nasib::Baru(Some(format!("{} baris.", isi.len()))))
            }
            Some(d) => match ref_list_service::tambah_baris_tx(self.tx, d.id, &isi, self.batch, self.oleh)? {
                0 => Ok(Nasib::Ada(None)),
                n => Ok(Nasib::Dilengkapi(format!("{n} baris ditambahkan."))),
            },
        }
    }

    fn kegiatan(&mut self, b: &Baris) -> Result<Nasib, String> {
        let judul = b.isi("Judul Kegiatan").ok_or("Judul Kegiatan wajib diisi.")?;
        self.sekali("Kegiatan", judul)?;
        let ada = metadata_service::daftar_kegiatan(self.tx)?.into_iter().find(|k| padat(&k.title) == padat(judul));
        let baru = ada.is_none();
        let mut k = ada.unwrap_or_else(|| Kegiatan { title: judul.into(), ..Default::default() });
        let mut p = Pengisi::default();
        let cara = self.pilihan("cara_pengumpulan", "Cara Pengumpulan Data", b.isi("Cara Pengumpulan Data"))?;
        p.isi(&mut k.collection_way, cara, "Cara Pengumpulan Data");
        for (tujuan, kolom) in [
            (&mut k.organizer, "Penyelenggara"),
            (&mut k.responsible_unit, "Unit Penanggung Jawab"),
            (&mut k.objective, "Tujuan"),
            (&mut k.collection_method, "Metode Pengumpulan"),
            (&mut k.collection_tool, "Sarana Pengumpulan"),
            (&mut k.observation_unit, "Unit Observasi"),
            (&mut k.schedule, "Jadwal"),
            (&mut k.frequency, "Frekuensi"),
            (&mut k.coverage_area, "Cakupan Wilayah"),
            (&mut k.activity_year, "Tahun Kegiatan"),
            (&mut k.responsible_person, "Penanggung Jawab Teknis"),
            (&mut k.organizer_address, "Alamat Penyelenggara"),
            (&mut k.recommendation_no, "Nomor Rekomendasi BPS"),
            (&mut k.sector, "Sektor"),
            (&mut k.presentation_level, "Tingkat Penyajian"),
            (&mut k.release_plan, "Rencana Rilis"),
            (&mut k.background, "Latar Belakang"),
            (&mut k.quality_control, "Pemeriksaan Kualitas"),
        ] {
            p.isi(tujuan, b.teks(kolom), kolom);
        }
        if baru || !p.diisi.is_empty() {
            metadata_service::simpan_kegiatan_tx(self.tx, &k, Some(self.batch), self.oleh)?;
        }
        Ok(p.nasib(baru))
    }

    fn dataset_baru(&self, b: &Baris, nama: &str) -> Result<Dataset, String> {
        let mewakili = b.isi("Satu Baris Mewakili").ok_or("Satu Baris Mewakili wajib diisi, misalnya Desa.")?;
        let (list, level) = self.acuan(mewakili, b.isi("Daftar Wilayah"))?;
        let bentuk = b.isi("Bentuk Data").map(padat).unwrap_or_default();
        let (row_kind, preset, sebutan) = match bentuk.as_str() {
            "" | "angka" | "angkaperwilayahopdataudaftarlain" => ("acuan", None, None),
            "daftarrincian" | "rincian" => {
                let s = b.isi("Satu Baris Adalah Satu").ok_or("Isi kolom Satu Baris Adalah Satu, misalnya barang.")?;
                ("bebas", None, Some(s.to_string()))
            }
            "daftarpegawai" | "pegawai" => ("bebas", Some("pegawai".to_string()), Some("pegawai".to_string())),
            _ => return Err(format!("Bentuk Data \"{}\" tidak dikenal. Pilih Angka, Daftar rincian, atau Daftar pegawai.", b.isi("Bentuk Data").unwrap_or_default())),
        };
        let grain = match (&sebutan, list, level.as_deref()) {
            (Some(s), ..) => format!("Satu {s}"),
            (_, TUNGGAL, _) => "Satu nilai keseluruhan per periode".into(),
            (_, _, Some("desa")) => "Satu desa atau kelurahan per periode".into(),
            (_, _, Some(l)) => format!("Satu {l} per periode"),
            _ => format!("Satu {mewakili} per periode"),
        };
        dataset_service::buat_tx(
            self.tx,
            BuatDatasetInput {
                name: nama.into(),
                description: b.teks("Deskripsi"),
                domain: b.teks("Domain"),
                grain_desc: Some(grain),
                period_type: tipe_periode(b.isi("Tipe Periode").unwrap_or("Tahunan"))?.into(),
                owner: b.teks("Penanggung Jawab"),
                source: b.teks("Sumber"),
                list_id: Some(list),
                row_level: level,
                row_kind: Some(row_kind.into()),
                row_noun: sebutan,
                row_preset: preset,
            },
            self.batch,
            self.oleh,
        )
    }

    fn lembar_dataset(&mut self, b: &Baris) -> Result<Nasib, String> {
        let nama = b.isi("Nama").ok_or("Nama dataset wajib diisi.")?;
        self.sekali("Dataset", nama)?;
        let ada = self.cari_dataset(nama)?;
        let baru = ada.is_none();
        let mut p = Pengisi::default();
        let d = match ada {
            None => self.dataset_baru(b, nama)?,
            Some(mut d) => {
                if let Some(t) = b.isi("Tipe Periode") {
                    p.banding(tipe_periode(t)? == d.period_type, "Tipe Periode");
                }
                if let Some(t) = b.isi("Satu Baris Mewakili") {
                    let (list, level) = self.acuan(t, b.isi("Daftar Wilayah"))?;
                    p.banding(list == d.list_id && level.is_none_or(|l| l == d.row_level), "Satu Baris Mewakili");
                }
                p.isi(&mut d.description, b.teks("Deskripsi"), "Deskripsi");
                p.isi(&mut d.domain, b.teks("Domain"), "Domain");
                p.isi(&mut d.owner, b.teks("Penanggung Jawab"), "Penanggung Jawab");
                if !p.diisi.is_empty() {
                    metadata_service::simpan_keterangan_tx(
                        self.tx, d.id, d.description.clone(), d.domain.clone(), d.owner.clone(), Some(self.batch), self.oleh,
                    )?;
                }
                d
            }
        };
        let mut m: MetadataDataset = metadata_service::ambil_dataset(self.tx, d.id)?;
        let mut q = Pengisi::default();
        for (tujuan, kind, kolom) in [
            (&mut m.cluster, "klaster", "Klaster"),
            (&mut m.access_class, "klasifikasi", "Klasifikasi"),
            (&mut m.data_kind, "jenis_data", "Jenis Data"),
        ] {
            q.isi(tujuan, self.pilihan(kind, kolom, b.isi(kolom))?, kolom);
        }
        for (tujuan, kolom) in [
            (&mut m.source, "Sumber"),
            (&mut m.primary_producer, "Produsen Data"),
            (&mut m.compiler, "Pengompilasi"),
            (&mut m.collection_time, "Waktu Pengumpulan"),
            (&mut m.update_schedule, "Jadwal Pemutakhiran"),
            (&mut m.data_list_year, "Tahun Daftar Data"),
            (&mut m.data_list_ba_number, "Nomor Berita Acara"),
            (&mut m.data_list_ba_date, "Tanggal Berita Acara"),
        ] {
            q.isi(tujuan, b.teks(kolom), kolom);
        }
        if let Some(judul) = b.isi("Kegiatan Statistik") {
            let id = metadata_service::daftar_kegiatan(self.tx)?
                .into_iter()
                .find(|k| padat(&k.title) == padat(judul))
                .and_then(|k| k.id)
                .ok_or_else(|| format!("Kegiatan \"{judul}\" belum ada. Tambahkan di lembar Kegiatan."))?;
            let mut lama = m.activity_id.map(|i| i.to_string());
            q.isi(&mut lama, Some(id.to_string()), "Kegiatan Statistik");
            m.activity_id = m.activity_id.or(Some(id));
        }
        if !q.diisi.is_empty() {
            metadata_service::simpan_dataset_tx(self.tx, &m, Some(self.batch), self.oleh)?;
        }
        p.diisi.extend(q.diisi);
        p.beda.extend(q.beda);
        Ok(p.nasib(baru))
    }

    fn kolom(&mut self, b: &Baris) -> Result<Nasib, String> {
        let ds = self.dataset(b.isi("Dataset"))?;
        let nama = b.isi("Nama").ok_or("Nama kolom wajib diisi.")?;
        if ds.row_kind != "bebas" {
            return Err(format!("Dataset {} bukan daftar rincian. Pakai lembar Variabel.", ds.name));
        }
        self.sekali("Kolom", &format!("{}/{nama}", ds.id))?;
        let tipe = match tipe_data(b.isi("Tipe Data").ok_or("Tipe Data wajib diisi.")?)? {
            "category" => "text",
            t => t,
        };
        let (list_id, list_level) = match (tipe, b.isi("Daftar Acuan")) {
            ("list", Some(d)) => {
                let (id, level) = self.acuan(d, None)?;
                (Some(id), level)
            }
            ("list", None) => return Err("Isi kolom Daftar Acuan untuk pilihan dari daftar.".into()),
            _ => (None, None),
        };
        let ada = record_column_service::daftar(self.tx, ds.id)?.into_iter().find(|k| padat(&k.name) == padat(nama));
        let mut p = Pengisi::default();
        let input = match &ada {
            None => KolomInput {
                dataset_id: ds.id,
                name: nama.into(),
                data_type: tipe.into(),
                unit: b.teks("Satuan"),
                definition: b.teks("Definisi"),
                list_id,
                list_level,
                is_required: b.ya("Wajib Diisi")?.unwrap_or(false),
                is_key: b.ya("Pengenal")?.unwrap_or(false),
                is_personal: b.ya("Data Pribadi")?.unwrap_or(false),
                ..Default::default()
            },
            Some(k) => {
                let kunci = k.role.as_deref() == Some("key");
                p.banding(k.data_type == tipe && (tipe != "list" || k.list_id == list_id), "Tipe Data");
                p.banding(b.ya("Wajib Diisi")?.is_none_or(|y| y == k.is_required), "Wajib Diisi");
                p.banding(b.ya("Pengenal")?.is_none_or(|y| y == kunci), "Pengenal");
                p.banding(b.ya("Data Pribadi")?.is_none_or(|y| y == k.is_personal), "Data Pribadi");
                let (mut unit, mut definition) = (k.unit.clone(), k.definition.clone());
                p.isi(&mut unit, b.teks("Satuan"), "Satuan");
                p.isi(&mut definition, b.teks("Definisi"), "Definisi");
                KolomInput {
                    id: Some(k.id),
                    dataset_id: ds.id,
                    name: k.name.clone(),
                    code: None,
                    definition,
                    data_type: k.data_type.clone(),
                    unit,
                    list_id: k.list_id,
                    list_level: k.list_level.clone(),
                    is_required: k.is_required,
                    is_key: kunci,
                    is_personal: k.is_personal,
                }
            }
        };
        if ada.is_none() || !p.diisi.is_empty() {
            record_column_service::simpan_tx(self.tx, &input, self.batch, self.oleh)?;
        }
        Ok(p.nasib(ada.is_none()))
    }

    fn lembar_variabel(&mut self, b: &Baris) -> Result<Nasib, String> {
        let ds = self.dataset(b.isi("Dataset"))?;
        let nama = b.isi("Nama").ok_or("Nama variabel wajib diisi.")?;
        if ds.row_kind == "bebas" {
            return Err(format!("Dataset {} berupa daftar rincian. Pakai lembar Kolom dan Rekap.", ds.name));
        }
        let kode = b.teks("Kode").unwrap_or_else(|| kode_dari(nama));
        self.sekali("Variabel", &format!("{}/{kode}", ds.id))?;
        let tipe = tipe_data(b.isi("Tipe Data").ok_or("Tipe Data wajib diisi.")?)?;
        if tipe == "list" {
            return Err("Pilihan dari daftar hanya untuk lembar Kolom. Pakai Kategori.".into());
        }
        let arsip: Option<bool> = self
            .tx
            .query_row(
                "SELECT archived_at IS NOT NULL FROM variable WHERE dataset_id = ?1 AND lower(code) = lower(?2)
                 ORDER BY archived_at IS NOT NULL LIMIT 1",
                rusqlite::params![ds.id, kode],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if arsip == Some(true) {
            return Err(format!("Kode {kode} dipakai variabel yang sudah diarsipkan. Pakai kode lain."));
        }
        let baru = arsip.is_none();
        let umum = b.ya("Dapat Diakses Umum")?;
        let mut p = Pengisi::default();
        if baru {
            variable_service::buat_tx(
                self.tx,
                BuatVariableInput {
                    dataset_id: ds.id,
                    name: nama.into(),
                    code: kode.clone(),
                    concept: b.teks("Konsep"),
                    definition: b.teks("Definisi"),
                    data_type: tipe.into(),
                    unit: b.teks("Satuan"),
                    is_required: b.ya("Wajib Diisi")?,
                },
                self.batch,
                self.oleh,
            )?;
        }
        let v = self.variabel(&ds, &kode)?;
        let mut m: MetadataVariabel = metadata_service::daftar_variabel(self.tx, ds.id)?
            .into_iter()
            .find(|m| m.variable_id == v.id)
            .ok_or("Variabel tidak ditemukan.")?;
        if !baru {
            p.banding(v.name == nama, "Nama");
            p.banding(v.data_type == tipe, "Tipe Data");
            p.banding(b.ya("Wajib Diisi")?.is_none_or(|y| y == v.is_required), "Wajib Diisi");
            p.banding(umum.is_none_or(|y| y == m.is_public), "Dapat Diakses Umum");
        }
        for (tujuan, kolom) in [
            (&mut m.unit, "Satuan"),
            (&mut m.concept, "Konsep"),
            (&mut m.definition, "Definisi"),
            (&mut m.alias, "Alias"),
            (&mut m.time_ref, "Referensi Waktu"),
            (&mut m.selection_ref, "Referensi Pemilihan"),
            (&mut m.value_domain, "Klasifikasi Isian"),
            (&mut m.question_text, "Kalimat Pertanyaan"),
        ] {
            p.isi(tujuan, b.teks(kolom), kolom);
        }
        let tertutup = baru && umum == Some(false);
        if tertutup {
            m.is_public = false;
        }
        if tertutup || !p.diisi.is_empty() {
            metadata_service::simpan_variabel_tx(self.tx, &m, Some(self.batch), self.oleh)?;
        }
        Ok(p.nasib(baru))
    }

    fn rekap(&mut self, b: &Baris) -> Result<Nasib, String> {
        let ds = self.dataset(b.isi("Dataset"))?;
        let nama = b.isi("Nama Rekap").ok_or("Nama Rekap wajib diisi.")?;
        if ds.row_kind != "bebas" {
            return Err(format!("Dataset {} bukan daftar rincian, jadi tidak punya rekap.", ds.name));
        }
        self.sekali("Rekap", &format!("{}/{nama}", ds.id))?;
        let kolom = record_column_service::daftar(self.tx, ds.id)?;
        let cari = |t: Option<&str>| -> Result<Option<i64>, String> {
            let Some(t) = t else { return Ok(None) };
            cari_satu(&kolom, t, |k| &k.code, |k| &k.name)?
                .map(|k| Some(k.id))
                .ok_or_else(|| format!("Kolom \"{t}\" tidak ada di dataset {}.", ds.name))
        };
        let (jumlahkan, saring) = (cari(b.isi("Kolom Dijumlahkan"))?, cari(b.isi("Hanya Baris yang"))?);
        if saring.is_none() && b.isi("Berisi").is_some() {
            return Err("Kolom Berisi terisi, tetapi Hanya Baris yang kosong.".into());
        }
        if let Some(r) = recap_service::daftar(self.tx, ds.id)?.into_iter().find(|r| padat(&r.name) == padat(nama)) {
            let mut p = Pengisi::default();
            p.banding(r.column_id == jumlahkan, "Kolom Dijumlahkan");
            p.banding(r.filter_column_id == saring && r.filter_value.as_deref() == b.isi("Berisi"), "Hanya Baris yang");
            return Ok(p.nasib(false));
        }
        let lewat = recap_service::buat_dan_hitung_tx(
            self.tx,
            &RekapInput {
                dataset_id: ds.id,
                name: nama.into(),
                unit: b.teks("Satuan"),
                measure: if jumlahkan.is_some() { "sum" } else { "count" }.into(),
                column_id: jumlahkan,
                filter_column_id: saring,
                filter_value: b.teks("Berisi"),
            },
            self.batch,
            self.oleh,
        )?;
        Ok(Nasib::Baru((!lewat.is_empty()).then(|| {
            format!("Periode {} sudah diperiksa, jadi belum dihitung.", lewat.join(", "))
        })))
    }

    fn bilangan(&self, b: &Baris, input: &mut IndicatorInput) -> Result<(), String> {
        let terisi = ["Alias", "Cara Hitung", "Dataset", "Variabel", "Teks yang Dihitung"].iter().any(|k| b.isi(k).is_some());
        if !terisi {
            return Ok(());
        }
        let teks = b.teks("Teks yang Dihitung");
        let cara = match b.isi("Cara Hitung").map(padat).as_deref() {
            None if teks.is_some() => "count_text",
            None | Some("jumlahkannilai" | "sum") => "sum",
            Some("hitungbarisyangberisi" | "count") => "count",
            Some("hitungbarisdenganteks" | "counttext") => "count_text",
            Some("jumlahbarisdaftaracuan") => "acuan",
            Some(_) => return Err(format!("Baris {}: Cara Hitung \"{}\" tidak dikenal. Pilih Jumlahkan nilai, Hitung baris yang berisi, Hitung baris dengan teks, atau Jumlah baris daftar acuan.", b.nomor, b.isi("Cara Hitung").unwrap_or_default())),
        };
        if teks.is_some() && cara != "count_text" {
            return Err(format!("Baris {}: Teks yang Dihitung hanya untuk Hitung baris dengan teks.", b.nomor));
        }
        let di_baris = |e: String| format!("Baris {}: {e}", b.nomor);
        if cara == "acuan" {
            let semua = ref_list_service::pilihan_hitung(self.tx)?;
            let nama = b.isi("Dataset").ok_or_else(|| di_baris("Isi kolom Dataset dengan nama daftar acuannya.".into()))?;
            let cocok: Vec<_> = semua.iter().filter(|p| padat(&p.list_name) == padat(nama)).collect();
            let pilih = match b.isi("Variabel") {
                Some(v) => cocok.iter().find(|p| padat(&p.label) == padat(v) || padat(&p.unit_kind) == padat(v)),
                None if cocok.len() == 1 => cocok.first(),
                None => None,
            }
            .ok_or_else(|| {
                di_baris(if cocok.is_empty() {
                    format!("Daftar acuan \"{nama}\" tidak ditemukan.")
                } else {
                    let label: Vec<&str> = cocok.iter().map(|p| p.label.as_str()).collect();
                    format!("Isi kolom Variabel dengan yang dihitung: {}.", label.join(", "))
                })
            })?;
            input.unit_counts.push(HitungAcuan {
                alias: b.teks("Alias").unwrap_or_else(|| kode_dari(&format!("jumlah {}", if pilih.unit_kind == "item" { &pilih.list_name } else { &pilih.unit_kind }))),
                list_id: pilih.list_id,
                unit_kind: pilih.unit_kind.clone(),
            });
            return Ok(());
        }
        let ds = self.dataset(b.isi("Dataset")).map_err(di_baris)?;
        let teks_var = b.isi("Variabel").ok_or_else(|| di_baris("Kolom Variabel wajib diisi.".into()))?;
        let v = self.variabel(&ds, teks_var).map_err(di_baris)?;
        input.variables.push(IndicatorVariabel {
            variable_id: v.id,
            alias: b.teks("Alias").unwrap_or(v.code),
            aggregate: cara.into(),
            filter_text: teks,
            period_offset: if b.ya("Tahun Sebelumnya")? == Some(true) { -1 } else { 0 },
        });
        Ok(())
    }

    fn indikator(&mut self, kelompok: &[Baris]) -> Result<Nasib, String> {
        // Keterangan boleh ditulis di baris mana pun milik indikator ini.
        let isi = |kolom: &str| kelompok.iter().find_map(|b| b.teks(kolom));
        let nama = isi("Nama").ok_or("Nama indikator wajib diisi.")?;
        let kode = isi("Kode").unwrap_or_else(|| kode_dari(&nama));
        self.sekali("Indikator", &kode)?;
        let mut input = IndicatorInput {
            code: kode.clone(),
            name: nama.clone(),
            definition: isi("Definisi"),
            interpretation: isi("Interpretasi"),
            unit: isi("Satuan"),
            formula: isi("Formula").ok_or("Formula wajib diisi.")?,
            aggregation_rule: None,
            variables: vec![],
            unit_counts: vec![],
        };
        for b in kelompok {
            self.bilangan(b, &mut input)?;
        }
        let ada: Option<(i64, bool)> = self
            .tx
            .query_row("SELECT id, archived_at IS NOT NULL FROM indicator WHERE lower(code) = lower(?1)", [&kode], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(err)?;
        let mut p = Pengisi::default();
        let id = match ada {
            Some((_, true)) => return Err(format!("Kode {kode} dipakai indikator yang sudah diarsipkan. Pakai kode lain.")),
            Some((id, false)) => {
                let mut lama = indicator_service::ambil(self.tx, id)?;
                p.banding(lama.name == nama, "Nama");
                p.banding(lama.formula == input.formula, "Formula");
                p.banding(indicator_service::sumber_sama(&lama, &input), "Bilangan dalam formula");
                p.isi(&mut lama.definition, input.definition.clone(), "Definisi");
                p.isi(&mut lama.interpretation, input.interpretation.clone(), "Interpretasi");
                p.isi(&mut lama.unit, input.unit.clone(), "Satuan");
                if !p.diisi.is_empty() {
                    indicator_service::simpan_keterangan(self.tx, &lama)?;
                }
                id
            }
            None => {
                let id = indicator_service::buat_tx(self.tx, &input)?;
                self.indikator_baru.push(id);
                id
            }
        };
        let baru = ada.is_none();
        let umum = kelompok.iter().find_map(|b| b.ya("Boleh Dipublikasikan").transpose()).transpose()?;
        let mut m = indicator_service::ambil_metadata(self.tx, id)?
            .unwrap_or(IndicatorMetadata { is_public: true, ..Default::default() });
        let mut q = Pengisi::default();
        q.isi(&mut m.measure, self.pilihan("ukuran", "Ukuran", isi("Ukuran").as_deref())?, "Ukuran");
        for (tujuan, kolom) in [
            (&mut m.concept, "Konsep"),
            (&mut m.method_text, "Metode Penghitungan"),
            (&mut m.presentation_classification, "Klasifikasi Penyajian"),
            (&mut m.estimation_level, "Level Estimasi"),
            (&mut m.producing_activity, "Kegiatan Penghasil"),
            (&mut m.legal_basis, "Dasar Hukum"),
            (&mut m.builder_indicators, "Indikator Pembangun"),
        ] {
            q.isi(tujuan, isi(kolom), kolom);
        }
        m.is_composite = m.is_composite || q.diisi.iter().any(|k| k == "Indikator Pembangun");
        let tertutup = baru && umum == Some(false);
        if tertutup {
            m.is_public = false;
        }
        q.banding(umum.is_none_or(|y| y == m.is_public), "Boleh Dipublikasikan");
        if tertutup || !q.diisi.is_empty() {
            indicator_service::simpan_metadata(self.tx, id, &m)?;
        }
        p.diisi.extend(q.diisi);
        p.beda.extend(q.beda);
        Ok(p.nasib(baru))
    }

    /// Variabel dataset ini, indikator, atau "Dataset > variabel".
    fn operan(&self, ds: &Dataset, teks: &str) -> Result<Value, String> {
        if let Some((d, v)) = teks.split_once('>') {
            let lain = self.dataset(Some(d.trim()))?;
            return Ok(json!({ "type": "variable", "id": self.variabel(&lain, v.trim())?.id }));
        }
        let semua = variable_service::daftar_variable(self.tx, ds.id)?;
        if let Some(v) = cari_satu(&semua, teks, |v| &v.code, |v| &v.name)? {
            return Ok(json!({ "type": "variable", "id": v.id }));
        }
        match self.cari_indikator(teks)? {
            Some(id) => Ok(json!({ "type": "indicator", "id": id })),
            None => Err(format!("\"{teks}\" bukan variabel dataset {} dan bukan indikator.", ds.name)),
        }
    }

    fn aturan(&mut self, b: &Baris) -> Result<Nasib, String> {
        let ds = self.dataset(b.isi("Dataset"))?;
        let jenis = b.isi("Jenis Aturan").ok_or("Jenis Aturan wajib diisi.")?;
        let data = || b.isi("Data").ok_or("Kolom Data wajib diisi untuk aturan ini.".to_string());
        let pembanding = || b.isi("Pembanding").ok_or("Kolom Pembanding wajib diisi untuk aturan ini.".to_string());
        let selisih = b.angka("Selisih Diterima")?.unwrap_or(0.0);
        let (kind, variable_id, params) = match padat(jenis).as_str() {
            "cakupandata" | "cakupan" => {
                let t = b.isi("Cakupan").ok_or("Kolom Cakupan wajib diisi untuk aturan ini.")?;
                let units = match padat(t).as_str() {
                    "semuadesadankelurahan" | "desadankelurahan" => "desa_kelurahan",
                    "semuadesatanpakelurahan" | "desatanpakelurahan" | "desasaja" => "desa",
                    "semuakecamatan" | "kecamatan" => "kecamatan",
                    "kabupaten" => "kabupaten",
                    "semuabarisdidaftar" => "item",
                    "nilaikeseluruhan" => "total",
                    _ => return Err(format!("Cakupan \"{t}\" tidak dikenal. Pilih Semua desa dan kelurahan, Semua desa (tanpa kelurahan), Semua kecamatan, Kabupaten, Semua baris di daftar, atau Nilai keseluruhan.")),
                };
                let sesuai = match ds.list_kind.as_str() {
                    "wilayah" => !matches!(units, "item" | "total"),
                    "umum" => units == "item",
                    _ => units == "total",
                };
                if !sesuai {
                    return Err(format!("Cakupan \"{t}\" tidak sesuai dengan baris dataset {}.", ds.name));
                }
                if ds.row_kind == "bebas" {
                    return Err("Daftar rincian tidak memakai aturan cakupan.".into());
                }
                ("coverage", None, json!({ "units": units }))
            }
            "rentangnilai" => {
                let (min, max) = (b.angka("Batas Bawah")?, b.angka("Batas Atas")?);
                if min.is_none() && max.is_none() {
                    return Err("Isi Batas Bawah, Batas Atas, atau keduanya.".into());
                }
                ("validity", Some(self.variabel(&ds, data()?)?.id), json!({ "min": min, "max": max }))
            }
            "perubahanantarperiode" => {
                let max = b.angka("Batas Atas")?.ok_or("Isi Batas Atas dengan persen perubahan terbesar.")?;
                ("period_change", Some(self.variabel(&ds, data()?)?.id), json!({ "max_change_pct": max }))
            }
            "duadataharussama" => {
                let level = match b.isi("Dibandingkan Per").map(padat).as_deref() {
                    None if ds.list_kind == "wilayah" => "kabupaten",
                    None | Some("totalnya" | "total") => "total",
                    Some("kabupaten" | "kabupatentotalnya") => "kabupaten",
                    Some("kecamatan") => "kecamatan",
                    Some("desa" | "desadankelurahan") => "desa",
                    Some("setiapbaris") => "item",
                    Some(_) => return Err("Dibandingkan Per tidak dikenal. Pilih Kabupaten, Kecamatan, Desa, Totalnya, atau Setiap baris.".into()),
                };
                let sesuai = match ds.list_kind.as_str() {
                    "wilayah" => !matches!(level, "item" | "total"),
                    "umum" => matches!(level, "item" | "total"),
                    _ => level == "total",
                };
                if !sesuai {
                    return Err(format!("Dibandingkan Per tidak sesuai dengan baris dataset {}.", ds.name));
                }
                ("cross_check", None, json!({
                    "left": self.operan(&ds, data()?)?, "right": self.operan(&ds, pembanding()?)?,
                    "level": level, "tolerance": selisih,
                }))
            }
            "totalsamadenganjumlahrincian" => {
                let parts: Vec<i64> = pecah(pembanding()?)
                    .into_iter()
                    .map(|t| self.variabel(&ds, t).map(|v| v.id))
                    .collect::<Result<_, _>>()?;
                ("sum_equals", None, json!({ "total": self.variabel(&ds, data()?)?.id, "parts": parts, "tolerance": selisih }))
            }
            "bagiantidakmelebihikeseluruhan" => {
                ("ratio_bound", None, json!({ "num": self.variabel(&ds, data()?)?.id, "den": self.variabel(&ds, pembanding()?)?.id }))
            }
            _ => return Err(format!("Jenis Aturan \"{jenis}\" tidak dikenal. Pilihannya ada di lembar Petunjuk templat.")),
        };
        self.sekali("Aturan", &format!("{}/{kind}/{variable_id:?}/{params}", ds.id))?;
        let severity = match b.isi("Bila Tidak Terpenuhi").map(padat).as_deref() {
            None | Some("galat") => "fail",
            Some("peringatan") => "warning",
            Some(_) => return Err("Bila Tidak Terpenuhi harus Galat atau Peringatan.".into()),
        };
        let input = AturanInput {
            id: None,
            dataset_id: ds.id,
            kind: kind.into(),
            variable_id,
            params,
            severity: severity.into(),
            reason: Some("Isian dari berkas".into()),
        };
        Ok(match quality_service::impor_aturan_tx(self.tx, &input, self.batch, self.oleh)? {
            AturanImpor::Baru => Nasib::Baru(None),
            AturanImpor::Disesuaikan => Nasib::Dilengkapi("Aturan bawaan disesuaikan.".into()),
            AturanImpor::Sama => Nasib::Ada(None),
            AturanImpor::Berbeda => Nasib::Ada(Some("Aturan ini sudah pernah Anda ubah, jadi tidak ditimpa.".into())),
        })
    }

    fn widget(&mut self, b: &Baris) -> Result<Nasib, String> {
        let bentuk = b.isi("Bentuk").ok_or("Bentuk wajib diisi.")?;
        let (kind, bawaan) = match padat(bentuk).as_str() {
            "kartu" | "kartuangka" => ("kartu", "kecil"),
            "batang" | "grafikbatang" | "grafikbatangperrincian" => ("batang", "sedang"),
            "tren" | "trenantarperiode" => ("tren", "sedang"),
            "tabel" | "tabelrincian" => ("tabel", "lebar"),
            _ => return Err(format!("Bentuk \"{bentuk}\" tidak dikenal. Pilih Kartu, Batang, Tren, atau Tabel.")),
        };
        let indicator_ids: Vec<i64> = pecah(b.isi("Indikator").ok_or("Indikator wajib diisi.")?)
            .into_iter()
            .map(|t| self.cari_indikator(t)?.ok_or_else(|| format!("Indikator \"{t}\" tidak ditemukan.")))
            .collect::<Result<_, String>>()?;
        let title = b.teks("Judul");
        if dashboard_service::daftar(self.tx)?.iter().any(|w| w.kind == kind && w.indicator_ids == indicator_ids && w.title == title) {
            return Ok(Nasib::Ada(None));
        }
        let size = b.isi("Ukuran").map_or(bawaan.to_string(), |u| u.to_lowercase());
        dashboard_service::tambah(self.tx, &WidgetInput { kind: kind.into(), title, indicator_ids, size })?;
        Ok(Nasib::Baru(None))
    }

    fn pemetaan(&mut self, b: &Baris) -> Result<Nasib, String> {
        let teks = |k: &str| b.teks(k).unwrap_or_default();
        let wajib = |k: &str| b.teks(k).ok_or_else(|| format!("{k} wajib diisi."));
        let (bidang, judul_kolom, sumber) = (wajib("Bidang")?, wajib("Judul Kolom")?, wajib("Sumber")?);
        let source_type = match b.isi("Tipe Sumber").map(padat).as_deref() {
            None | Some("indikator" | "indicator") => "indicator",
            Some("variabel" | "variable") => "variable",
            Some(_) => return Err("Tipe Sumber harus Indikator atau Variabel.".into()),
        };
        let semua: Vec<(String, String)> = self
            .tx
            .prepare(match source_type {
                "indicator" => "SELECT DISTINCT code, name FROM indicator WHERE archived_at IS NULL",
                _ => "SELECT DISTINCT v.code, v.name FROM variable v JOIN dataset d ON d.id = v.dataset_id
                      WHERE v.archived_at IS NULL AND d.archived_at IS NULL",
            })
            .map_err(err)?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?;
        let source_ref = cari_satu(&semua, &sumber, |s| &s.0, |s| &s.1)?
            .map(|s| s.0.clone())
            .ok_or_else(|| format!("Sumber \"{sumber}\" tidak ditemukan."))?;
        let input = MappingInput {
            profile_id: PROFIL_PORTAL.into(),
            bidang,
            sub_bidang: teks("Sub Bidang"),
            kategori: teks("Kategori Laporan"),
            judul_kolom,
            satuan_unit: teks("Satuan Unit"),
            source_type: source_type.into(),
            source_ref,
            aggregation: "ratio_of_sums".into(),
            unit_factor: None,
        };
        let ada = mapping_service::daftar_profil(self.tx, PROFIL_PORTAL)?.into_iter().find(|m| {
            (&m.bidang, &m.sub_bidang, &m.kategori, &m.judul_kolom)
                == (&input.bidang, &input.sub_bidang, &input.kategori, &input.judul_kolom)
        });
        if let Some(m) = ada {
            let mut p = Pengisi::default();
            p.banding(m.source_type == input.source_type && m.source_ref == input.source_ref, "Sumber");
            p.banding(input.satuan_unit.is_empty() || m.satuan_unit == input.satuan_unit, "Satuan Unit");
            return Ok(p.nasib(false));
        }
        mapping_service::buat(self.tx, &input)?;
        Ok(Nasib::Baru(None))
    }

    /// Jalankan satu isian. Bila gagal, hanya isian itu yang dibatalkan supaya sisanya tetap diperiksa.
    fn satu(&mut self, kelompok: &[Baris]) -> Result<Item, String> {
        let b = &kelompok[0];
        let nama_lembar = b.lembar.nama;
        self.tx.execute_batch("SAVEPOINT isian").map_err(err)?;
        let hasil = match nama_lembar {
            "Daftar Acuan" => match b.isi("Daftar") {
                Some(n) => self.daftar_acuan(n, kelompok),
                None => Err("Kolom Daftar wajib diisi.".into()),
            },
            "Kegiatan" => self.kegiatan(b),
            "Dataset" => self.lembar_dataset(b),
            "Kolom" => self.kolom(b),
            "Variabel" => self.lembar_variabel(b),
            "Rekap" => self.rekap(b),
            "Indikator" => self.indikator(kelompok),
            "Aturan" => self.aturan(b),
            "Widget" => self.widget(b),
            _ => self.pemetaan(b),
        };
        self.tx
            .execute_batch(if hasil.is_ok() { "RELEASE isian" } else { "ROLLBACK TO isian; RELEASE isian" })
            .map_err(err)?;
        let (status, pesan) = match hasil {
            Ok(Nasib::Baru(p)) => ("baru", p),
            Ok(Nasib::Dilengkapi(p)) => ("dilengkapi", Some(p)),
            Ok(Nasib::Ada(p)) => ("ada", p),
            Err(e) => ("galat", Some(e)),
        };
        Ok(Item { lembar: nama_lembar.into(), baris: b.nomor, nama: sebutan(b), status: status.into(), pesan })
    }
}

/// Nama yang ditampilkan di pratinjau.
fn sebutan(b: &Baris) -> String {
    let kolom = match b.lembar.nama {
        "Daftar Acuan" => "Daftar",
        "Kegiatan" => "Judul Kegiatan",
        "Rekap" => "Nama Rekap",
        "Pemetaan Portal" => "Judul Kolom",
        "Aturan" => {
            return [b.isi("Jenis Aturan"), b.isi("Data").or(b.isi("Cakupan"))].into_iter().flatten().collect::<Vec<_>>().join(": ")
        }
        "Widget" => {
            let judul = b.isi("Judul").or(b.isi("Indikator")).unwrap_or_default();
            return format!("{}: {judul}", b.isi("Bentuk").unwrap_or_default());
        }
        _ => "Nama",
    };
    b.isi(kolom).unwrap_or("(tanpa nama)").to_string()
}

/// Beberapa baris bisa membentuk satu isian: isi satu daftar, atau bilangan satu indikator.
fn kelompokkan(lembar: &Lembar, baris: Vec<Baris>) -> Vec<Vec<Baris>> {
    let mut hasil: Vec<Vec<Baris>> = Vec::new();
    for b in baris {
        let lanjut = hasil.last().is_some_and(|k: &Vec<Baris>| match lembar.nama {
            "Daftar Acuan" => b.isi("Daftar").is_none(),
            "Indikator" => {
                let awal = &k[0];
                match (b.isi("Kode"), b.isi("Nama")) {
                    (None, None) => true,
                    (Some(kode), _) => awal.isi("Kode").is_some_and(|a| a.eq_ignore_ascii_case(kode)),
                    (None, Some(nama)) => awal.isi("Kode").is_none() && awal.isi("Nama") == Some(nama),
                }
            }
            _ => false,
        });
        // Baris satu daftar boleh terpencar di lembarnya.
        let daftar = (lembar.nama == "Daftar Acuan").then(|| b.isi("Daftar").map(padat)).flatten();
        let milik = daftar.and_then(|n| hasil.iter().position(|k| k[0].isi("Daftar").map(padat).as_ref() == Some(&n)));
        match (milik, lanjut) {
            (Some(i), _) => hasil[i].push(b),
            (None, true) => hasil.last_mut().expect("ada kelompok").push(b),
            (None, false) => hasil.push(vec![b]),
        }
    }
    hasil
}

fn jalankan(tx: &Transaction, berkas: &Berkas, dataset_id: Option<i64>, sumber: &str, oleh: &str) -> Result<(Vec<Item>, Vec<i64>), String> {
    let batch = buat_batch(tx, "impor", Some(&format!("{PENANDA_BATCH}: {sumber}")), oleh)?;
    let mut p = Pengimpor { tx, batch, oleh, bawaan: dataset_id, disebut: HashSet::new(), indikator_baru: vec![] };
    let mut items = Vec::new();
    for l in &LEMBAR {
        let baris: Vec<Baris> = berkas.baris.iter().filter(|b| b.lembar.nama == l.nama).cloned().collect();
        for k in kelompokkan(l, baris) {
            items.push(p.satu(&k)?);
        }
        // Satu dataset di berkas menjadi bawaan lembar berikutnya.
        if l.nama == "Dataset" {
            let nama: Vec<&str> =
                berkas.baris.iter().filter(|b| b.lembar.nama == l.nama).filter_map(|b| b.isi("Nama")).collect();
            if let [satu] = nama.as_slice() {
                p.bawaan = p.cari_dataset(satu)?.map(|d| d.id);
            } else if nama.len() > 1 {
                p.bawaan = None;
            }
        }
    }
    Ok((items, p.indikator_baru))
}

/// Pratinjau: menjalankan impor lalu membatalkan semuanya.
pub fn periksa(conn: &mut Connection, berkas: &Berkas, dataset_id: Option<i64>, oleh: &str) -> Result<HasilIsian, String> {
    let tx = conn.transaction().map_err(err)?;
    let (items, _) = jalankan(&tx, berkas, dataset_id, "pratinjau", oleh)?;
    tx.rollback().map_err(err)?;
    Ok(HasilIsian { items, catatan: berkas.catatan.clone() })
}

/// Simpan semuanya, atau tidak sama sekali bila ada yang salah. Mengembalikan id indikator baru
/// supaya pemanggil bisa langsung menghitungnya.
pub fn terapkan(conn: &mut Connection, berkas: &Berkas, dataset_id: Option<i64>, sumber: &str, oleh: &str) -> Result<(HasilIsian, Vec<i64>), String> {
    let tx = conn.transaction().map_err(err)?;
    let (items, baru) = jalankan(&tx, berkas, dataset_id, sumber, oleh)?;
    if let Some(i) = items.iter().find(|i| i.status == "galat") {
        return Err(format!("Belum ada yang disimpan. {} baris {}: {}", i.lembar, i.baris, i.pesan.as_deref().unwrap_or_default()));
    }
    if items.iter().any(|i| i.status != "ada") {
        tx.commit().map_err(err)?;
    }
    Ok((HasilIsian { items, catatan: berkas.catatan.clone() }, baru))
}
