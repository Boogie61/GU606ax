//! Fan eğrisi — `asus_custom_fan_curve` hwmon'u.
//!
//! Bu alanda dört ölçülmüş mayın var; dördü de koda yazılı:
//!
//! 1. **`pwmN_enable` ters belgelenmişti.** `1` = özel eğri AÇIK, `2` = firmware,
//!    `3` = fabrikayı yeniden oku + kapat. Ölçüm 2026-07-31: ikisi de `2` idi,
//!    yani özel eğri hiç devrede değildi. `1` yazınca fan 2699 → 4465 rpm.
//!
//! 2. **Kafes `ceil`, `floor` değil.** Sürücü okurken `raw = 255·%/100` (floor),
//!    yazarken `% = 100·raw/255` (floor). `floor` kafesi round-trip'te 101 yüzde
//!    değerinin 95'ini aşağı kaydırıyor — "eğrinin aşağı yürümesi" tam olarak bu.
//!    `ceil` kafesinde 101/101 kararlı.
//!
//! 3. **Geri okuma hiçbir şey doğrulamıyor.** `fan_curve_show()` sürücünün RAM
//!    cache'inden (`data->percents[]`) okuyor, firmware'e hiç gitmiyor. Tek
//!    geçerli kanıt **RPM ölçümü** (`acpi_fan/fan1_input`, eşik 8 RPM, ≥90 s).
//!
//! 4. **Her profil değişimi eğriyi sessizce kapatıyor.** Kernel
//!    `throttle_thermal_policy_write()` sonunda `custom_fan_curves[*].enabled =
//!    false` yapıyor. Bunu ancak sürekli nöbet tutan bir şey düzeltebilir —
//!    `gud`'un varlık sebebi budur.
//!
//! Ek: eğri değerleri **profile bağlı**. Sürücü profil değişince o profilin
//! fabrika eğrisini yeniden okuyor, yani okunan eğri hangi profilde okunduğuna
//! göre farklı. Cache tutulacaksa profil de saklanmalı.

use crate::profil::Profil;
use crate::sysfs;
use std::io;
use std::path::{Path, PathBuf};

pub const NOKTA: usize = 8;
/// 70 °C üstünde asgari duty: `(T − 70) × 1,2` yüzde.
pub const GUVENLIK_ESIGI_C: u8 = 70;
pub const GUVENLIK_KATSAYI: f64 = 1.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fan {
    Cpu,
    Gpu,
}

impl Fan {
    pub fn indeks(&self) -> usize {
        match self {
            Fan::Cpu => 1,
            Fan::Gpu => 2,
        }
    }
    pub fn ad(&self) -> &'static str {
        match self {
            Fan::Cpu => "cpu",
            Fan::Gpu => "gpu",
        }
    }
}

/// Yüzde 0-255 ham değere — **ceil kafesi**.
pub fn yuzde_ham(y: u8) -> u8 {
    (((y.min(100) as u16) * 255 + 99) / 100) as u8
}

/// Ham 0-255 yüzdeye — sürücünün yaptığı dönüşümün aynısı (floor).
pub fn ham_yuzde(h: u8) -> u8 {
    ((h as u16) * 100 / 255) as u8
}

/// Sekiz noktalı eğri. Kanonik birim **yüzde**; ham pwm asla kalıcılaştırılmaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Egri {
    pub sicaklik: [u8; NOKTA],
    pub yuzde: [u8; NOKTA],
}

impl Egri {
    /// Güvenlik kuralını uygula: 70 °C üstündeki her nokta en az
    /// `(T − 70) × 1,2` yüzde olmalı.
    ///
    /// ⚠️ Bu **yazma yolunda** uygulanır, arayüzde değil. G-Helper'ın hatası
    /// kuralı yalnız grafik sürüklemesine koymaktı; CLI/D-Bus'tan gelen eğri
    /// korumasız kalıyordu.
    pub fn guvenlik_uygula(&mut self) -> bool {
        let mut degisti = false;
        for i in 0..NOKTA {
            let t = self.sicaklik[i];
            if t > GUVENLIK_ESIGI_C {
                let asgari = (((t - GUVENLIK_ESIGI_C) as f64) * GUVENLIK_KATSAYI).ceil() as u8;
                if self.yuzde[i] < asgari {
                    self.yuzde[i] = asgari.min(100);
                    degisti = true;
                }
            }
        }
        degisti
    }

    /// Sıcaklıklar artan mı, yüzdeler azalmıyor mu.
    ///
    /// Firmware katlanmış eğriyi **reddetmiyor**, saçmalık olarak okuyor —
    /// o yüzden reddi biz yapıyoruz.
    pub fn dogrula(&self) -> Result<(), String> {
        for i in 1..NOKTA {
            if self.sicaklik[i] < self.sicaklik[i - 1] {
                return Err(format!(
                    "sıcaklıklar artmalı: nokta {} ({} °C) < nokta {} ({} °C)",
                    i + 1,
                    self.sicaklik[i],
                    i,
                    self.sicaklik[i - 1]
                ));
            }
            if self.yuzde[i] < self.yuzde[i - 1] {
                return Err(format!(
                    "duty azalmamalı: nokta {} (%{}) < nokta {} (%{})",
                    i + 1,
                    self.yuzde[i],
                    i,
                    self.yuzde[i - 1]
                ));
            }
        }
        if self.yuzde.iter().any(|&y| y > 100) {
            return Err("duty %100'ü aşamaz".into());
        }
        Ok(())
    }
}

fn hwmon() -> Option<PathBuf> {
    sysfs::hwmon("asus_custom_fan_curve")
}

fn nokta_yolu(h: &std::path::Path, fan: Fan, i: usize, alan: &str) -> PathBuf {
    h.join(format!("pwm{}_auto_point{}_{alan}", fan.indeks(), i + 1))
}

/// Sürücünün **cache'inden** okur — firmware'i doğrulamaz (mayın 3).
pub fn oku(fan: Fan) -> Option<Egri> {
    let h = hwmon()?;
    let mut e = Egri { sicaklik: [0; NOKTA], yuzde: [0; NOKTA] };
    for i in 0..NOKTA {
        e.sicaklik[i] = sysfs::oku_i64(nokta_yolu(&h, fan, i, "temp"))? as u8;
        e.yuzde[i] = ham_yuzde(sysfs::oku_i64(nokta_yolu(&h, fan, i, "pwm"))? as u8);
    }
    Some(e)
}

/// `pwmN_enable` — `1` özel eğri açık, `2` firmware, `3` fabrikayı oku+kapat.
pub fn etkin_mi(fan: Fan) -> Option<bool> {
    let h = hwmon()?;
    Some(sysfs::oku_i64(h.join(format!("pwm{}_enable", fan.indeks())))? == 1)
}

/// Eğriyi yaz ve **en sonda** etkinleştir.
///
/// Sıra önemli: 16 değer inmeden `enable=1` yazmak yarım eğriyi devreye sokar.
/// Hata **yutulmaz** — asusctl'in `write_to_device()`'ı son adımı `.ok()` ile
/// yutup yine `Ok(())` dönüyor, tam olarak `Sonuc`'un yakalamak için var olduğu hata.
pub fn yaz(fan: Fan, egri: &Egri) -> io::Result<()> {
    let h = hwmon().ok_or_else(|| io::Error::other("asus_custom_fan_curve hwmon yok"))?;
    let mut e = egri.clone();
    e.guvenlik_uygula();
    e.dogrula().map_err(io::Error::other)?;

    for i in 0..NOKTA {
        sysfs::yaz(nokta_yolu(&h, fan, i, "temp"), &e.sicaklik[i].to_string())?;
        sysfs::yaz(
            nokta_yolu(&h, fan, i, "pwm"),
            &yuzde_ham(e.yuzde[i]).to_string(),
        )?;
    }
    // EN SONDA.
    sysfs::yaz(h.join(format!("pwm{}_enable", fan.indeks())), "1")
}

/// Özel eğriyi kapat, firmware'e dön.
pub fn kapat(fan: Fan) -> io::Result<()> {
    let h = hwmon().ok_or_else(|| io::Error::other("asus_custom_fan_curve hwmon yok"))?;
    sysfs::yaz(h.join(format!("pwm{}_enable", fan.indeks())), "2")
}

/// Yalnız `enable=1` yaz — eğri zaten yerinde, profil değişimi kapatmışsa.
/// `gud`'un nöbet döngüsünün sıcak yolu.
pub fn yeniden_etkinlestir(fan: Fan) -> io::Result<()> {
    let h = hwmon().ok_or_else(|| io::Error::other("asus_custom_fan_curve hwmon yok"))?;
    sysfs::yaz(h.join(format!("pwm{}_enable", fan.indeks())), "1")
}

// ---------------------------------------------------------------- hazır eğriler
//
// Editör değil **hazır eğri** — alanda dört mayın var ve her biri sessizce
// yanlış sonuç üretiyor. Kullanıcı hazır eğrilerden şikâyet ederse editör gelir.

/// Ölçülmüş **fabrika** eğrileri — hazır eğrilerin karşılaştırma tabanı.
///
/// `[ÖLÇÜM 2026-08-01]` `asus_custom_fan_curve` hwmon'undan, `pwm1_enable=2`
/// (firmware) hâlindeyken okundu. Boştaki (48 °C) gerçek RPM: cpu 2698, gpu 2300.
pub const FABRIKA_QUIET_CPU: ([u8; NOKTA], [u8; NOKTA]) =
    ([0, 55, 59, 63, 67, 71, 75, 79], [0, 4, 10, 17, 21, 33, 43, 50]);

/// Profil ve fana göre hazır eğri.
///
/// **Tasarım kuralı: boşta fabrikadan sessiz olacak.** İlk sürümde `Balanced`
/// presetinin ilk noktası %10'du; ölçüm boşta 2698 → **3120 rpm** gösterdi, yani
/// eğri fanı susturmak yerine hızlandırıyordu. Projenin çıkış noktası
/// "boşta dönen fanlar" olduğu için bu bir regresyondu.
///
/// Şimdi ilk iki nokta **sıfır** — 55 °C altında fan firmware'den daha sessiz.
/// Yük tarafı güvenlik kuralına (`(T−70)×1,2`) ve dik rampaya bırakılıyor.
pub fn hazir(profil: Profil, fan: Fan) -> Egri {
    let sicaklik = match fan {
        Fan::Cpu => [0, 55, 60, 65, 70, 75, 80, 85],
        Fan::Gpu => [0, 50, 55, 60, 65, 70, 75, 80],
    };
    let yuzde = match profil {
        // Boşta tamamen sessiz; ısınınca fabrikanın altında kalıp geç tırmanır.
        Profil::Quiet => [0, 0, 6, 14, 24, 36, 52, 70],
        // Fabrikaya yakın ama boşta sıfır.
        Profil::Balanced => [0, 3, 10, 20, 32, 46, 64, 82],
        // Erken ve sert — sıcaklığı düşük tutmak öncelik.
        Profil::Performance => [0, 18, 32, 48, 62, 76, 90, 100],
    };
    let mut e = Egri { sicaklik, yuzde };
    e.guvenlik_uygula();
    e
}

// ---------------------------------------------------------------- yapılandırma
//
// Eğriler artık kodda gömülü değil. `hazir()` yalnız **başlangıç noktası**;
// kullanıcı düzenledikçe `/etc/gu/egriler` kazanır.
//
// Neden /etc: eğriyi uygulayan `gud` root ve sistem servisi; kullanıcının ev
// dizinini okumak (hangi kullanıcı?) yanlış olurdu. Yazma root ister — GUI
// `pkexec` ile çağırır.

/// Kullanıcının seçebildiği eğri kümesi. Üç donanım profili + **Manuel**.
///
/// `Manuel` bir donanım profili **değil**: seçildiğinde `gud` platform profili
/// ne olursa olsun bu eğriyi uygular. G-Helper'ın "Manual" kipinin karşılığı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EgriKumesi {
    Sessiz,
    Dengeli,
    Performans,
    Manuel,
}

impl EgriKumesi {
    pub const HEPSI: [EgriKumesi; 4] = [
        EgriKumesi::Sessiz,
        EgriKumesi::Dengeli,
        EgriKumesi::Performans,
        EgriKumesi::Manuel,
    ];

    pub fn ad(&self) -> &'static str {
        match self {
            EgriKumesi::Sessiz => "quiet",
            EgriKumesi::Dengeli => "balanced",
            EgriKumesi::Performans => "performance",
            EgriKumesi::Manuel => "manuel",
        }
    }

    pub fn turkce(&self) -> &'static str {
        match self {
            EgriKumesi::Sessiz => "Sessiz",
            EgriKumesi::Dengeli => "Dengeli",
            EgriKumesi::Performans => "Performans",
            EgriKumesi::Manuel => "Manuel",
        }
    }

    pub fn ayristir(s: &str) -> Option<EgriKumesi> {
        match s.trim().to_ascii_lowercase().as_str() {
            "quiet" | "sessiz" => Some(EgriKumesi::Sessiz),
            "balanced" | "dengeli" => Some(EgriKumesi::Dengeli),
            "performance" | "performans" => Some(EgriKumesi::Performans),
            "manuel" | "manual" => Some(EgriKumesi::Manuel),
            _ => None,
        }
    }

    /// Donanım profilinin karşılığı. `Manuel`'in yok — o profilden bağımsız.
    pub fn profil(&self) -> Option<Profil> {
        match self {
            EgriKumesi::Sessiz => Some(Profil::Quiet),
            EgriKumesi::Dengeli => Some(Profil::Balanced),
            EgriKumesi::Performans => Some(Profil::Performance),
            EgriKumesi::Manuel => None,
        }
    }

    pub fn profilden(p: Profil) -> EgriKumesi {
        match p {
            Profil::Quiet => EgriKumesi::Sessiz,
            Profil::Balanced => EgriKumesi::Dengeli,
            Profil::Performance => EgriKumesi::Performans,
        }
    }
}

pub const AYAR_DIZINI: &str = "/etc/gu";

fn egri_dosyasi() -> PathBuf {
    Path::new(AYAR_DIZINI).join("egriler")
}

fn mod_dosyasi() -> PathBuf {
    Path::new(AYAR_DIZINI).join("egri-modu")
}

fn satirlar() -> Vec<(String, String)> {
    std::fs::read_to_string(egri_dosyasi())
        .unwrap_or_default()
        .lines()
        .filter(|s| !s.trim_start().starts_with('#'))
        .filter_map(|s| {
            let (a, b) = s.split_once('=')?;
            Some((a.trim().to_string(), b.trim().to_string()))
        })
        .collect()
}

fn dizi_coz(s: &str) -> Option<[u8; NOKTA]> {
    let v: Vec<u8> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == NOKTA).then(|| {
        let mut a = [0u8; NOKTA];
        a.copy_from_slice(&v);
        a
    })
}

fn dizi_yaz(a: &[u8; NOKTA]) -> String {
    a.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

/// Kullanıcının kaydettiği eğri; yoksa `hazir()`.
///
/// `Manuel` için varsayılan `Dengeli`'nin hazır eğrisidir — boş bir eğriyle
/// başlamak fanı durdurur ve tehlikeli olurdu.
pub fn egri(kume: EgriKumesi, fan: Fan) -> Egri {
    let temel = match kume.profil() {
        Some(p) => hazir(p, fan),
        None => hazir(Profil::Balanced, fan),
    };
    let anahtar = |alan: &str| format!("{}.{}.{alan}", kume.ad(), fan.ad());
    let s = satirlar();
    let bul = |alan: &str| {
        s.iter()
            .find(|(a, _)| *a == anahtar(alan))
            .and_then(|(_, b)| dizi_coz(b))
    };
    let mut e = Egri {
        sicaklik: bul("temp").unwrap_or(temel.sicaklik),
        yuzde: bul("yuzde").unwrap_or(temel.yuzde),
    };
    // Kullanıcı ne yazarsa yazsın güvenlik kuralı yazma yolunda geçerli.
    e.guvenlik_uygula();
    e
}

/// Eğriyi kaydet. Root gerekir.
pub fn egri_kaydet(kume: EgriKumesi, fan: Fan, e: &Egri) -> io::Result<()> {
    e.dogrula().map_err(io::Error::other)?;
    std::fs::create_dir_all(AYAR_DIZINI)?;
    let mut hepsi = satirlar();
    for (alan, deger) in [
        ("temp", dizi_yaz(&e.sicaklik)),
        ("yuzde", dizi_yaz(&e.yuzde)),
    ] {
        let anahtar = format!("{}.{}.{alan}", kume.ad(), fan.ad());
        match hepsi.iter_mut().find(|(a, _)| *a == anahtar) {
            Some(g) => g.1 = deger,
            None => hepsi.push((anahtar, deger)),
        }
    }
    let metin: String = std::iter::once(
        "# gu fan eğrileri — `gu fan` ya da GUI düzenler.\n\
         # <küme>.<fan>.temp  = 8 sıcaklık (°C, artan)\n\
         # <küme>.<fan>.yuzde = 8 duty (%, azalmayan)\n\
         # küme: quiet | balanced | performance | manuel\n\
         # fan:   cpu | gpu\n\
         # 70 °C üstünde (T-70)*1,2 asgari duty kuralı yazma yolunda zorlanır.\n"
            .to_string(),
    )
    .chain(hepsi.iter().map(|(a, b)| format!("{a}={b}\n")))
    .collect();
    std::fs::write(egri_dosyasi(), metin)
}

pub fn egri_sil(kume: EgriKumesi, fan: Fan) -> io::Result<()> {
    let onek = format!("{}.{}.", kume.ad(), fan.ad());
    let kalan: Vec<(String, String)> =
        satirlar().into_iter().filter(|(a, _)| !a.starts_with(&onek)).collect();
    let metin: String = kalan.iter().map(|(a, b)| format!("{a}={b}\n")).collect();
    std::fs::write(egri_dosyasi(), metin)
}

/// Manuel kip açık mı — açıksa `gud` profilden bağımsız Manuel eğrisini uygular.
pub fn manuel_mi() -> bool {
    std::fs::read_to_string(mod_dosyasi())
        .map(|s| s.trim() == "manuel")
        .unwrap_or(false)
}

pub fn manuel_ayarla(acik: bool) -> io::Result<()> {
    std::fs::create_dir_all(AYAR_DIZINI)?;
    std::fs::write(mod_dosyasi(), if acik { "manuel\n" } else { "oto\n" })
}

/// `gud`'un uygulayacağı küme: manuel kip açıksa Manuel, değilse profilinki.
pub fn etkin_kume(p: Option<Profil>) -> EgriKumesi {
    if manuel_mi() {
        EgriKumesi::Manuel
    } else {
        p.map(EgriKumesi::profilden).unwrap_or(EgriKumesi::Dengeli)
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn ceil_kafesi_round_tripte_kararli() {
        // floor kafesi 101 değerin 95'ini bozuyordu; ceil hiçbirini bozmamalı.
        let bozuk: Vec<u8> = (0..=100).filter(|&y| ham_yuzde(yuzde_ham(y)) != y).collect();
        assert!(bozuk.is_empty(), "ceil kafesinde bozulan yüzdeler: {bozuk:?}");
    }

    #[test]
    fn floor_kafesi_gercekten_bozuyor() {
        // Eski kuralın neden yanlış olduğunun kanıtı — belgedeki iddianın testi.
        let floor = |y: u8| ((y as u16 * 255) / 100) as u8;
        let bozuk = (0..=100u8).filter(|&y| ham_yuzde(floor(y)) != y).count();
        assert!(bozuk > 90, "floor kafesi 90'dan fazla değeri bozmalıydı, {bozuk} bozdu");
    }

    #[test]
    fn guvenlik_kurali_yazma_yolunda() {
        let mut e = Egri {
            sicaklik: [0, 55, 60, 65, 70, 75, 80, 85],
            yuzde: [0, 0, 0, 0, 0, 0, 0, 0],
        };
        assert!(e.guvenlik_uygula());
        // 70 °C ve altı serbest.
        assert_eq!(e.yuzde[4], 0, "70 °C tam eşikte, zorlanmamalı");
        // 75 → (75-70)*1.2 = 6
        assert_eq!(e.yuzde[5], 6);
        // 85 → (85-70)*1.2 = 18
        assert_eq!(e.yuzde[7], 18);
    }

    #[test]
    fn katlanmis_egri_reddediliyor() {
        let e = Egri {
            sicaklik: [0, 55, 50, 65, 70, 75, 80, 85],
            yuzde: [0, 10, 20, 30, 40, 50, 60, 70],
        };
        assert!(e.dogrula().is_err(), "azalan sıcaklık reddedilmeliydi");

        let e = Egri {
            sicaklik: [0, 55, 60, 65, 70, 75, 80, 85],
            yuzde: [0, 10, 5, 30, 40, 50, 60, 70],
        };
        assert!(e.dogrula().is_err(), "azalan duty reddedilmeliydi");
    }

    #[test]
    fn hazir_egriler_gecerli() {
        for p in Profil::HEPSI {
            for f in [Fan::Cpu, Fan::Gpu] {
                let e = hazir(p, f);
                assert!(e.dogrula().is_ok(), "{p:?}/{f:?}: {:?}", e.dogrula());
            }
        }
    }

    #[test]
    fn hazir_egriler_guvenlik_kuralina_uyuyor() {
        for p in Profil::HEPSI {
            let mut e = hazir(p, Fan::Cpu);
            assert!(
                !e.guvenlik_uygula(),
                "{p:?} hazır eğrisi güvenlik kuralını ihlal ediyor"
            );
        }
    }

    #[test]
    fn bosta_fabrikadan_sessiz() {
        // Regresyon testi: ilk sürümde Balanced'ın ilk noktası %10'du ve boştaki
        // fan 2698 → 3120 rpm'e ÇIKIYORDU. Projenin çıkış noktası "boşta dönen
        // fanlar" olduğu için bu kabul edilemez.
        let (fab_t, fab_y) = FABRIKA_QUIET_CPU;
        for p in [Profil::Quiet, Profil::Balanced] {
            let e = hazir(p, Fan::Cpu);
            assert_eq!(e.yuzde[0], 0, "{p:?}: boşta (temp 0) duty sıfır olmalı");
            // 55 °C civarında fabrikanın üstüne çıkmamalı.
            let fab55 = fab_y[fab_t.iter().position(|&t| t >= 55).unwrap()];
            assert!(
                e.yuzde[1] <= fab55,
                "{p:?}: 55 °C'de %{} > fabrika %{fab55}",
                e.yuzde[1]
            );
        }
    }

    #[test]
    fn sessiz_performanstan_daha_sakin() {
        // ⚠️ u32'ye genişlet: performans toplamı 426, u8'de taşıyor ve test
        // sessizce yanlış sonuç veriyordu.
        let topla = |e: &Egri| e.yuzde.iter().map(|&y| y as u32).sum::<u32>();
        let s = topla(&hazir(Profil::Quiet, Fan::Cpu));
        let d = topla(&hazir(Profil::Balanced, Fan::Cpu));
        let p = topla(&hazir(Profil::Performance, Fan::Cpu));
        assert!(s < d, "sessiz ({s}) dengeliden ({d}) sakin olmalı");
        assert!(d < p, "dengeli ({d}) performanstan ({p}) sakin olmalı");
    }
}
