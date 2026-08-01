//! Niyet kilidi — hızlı ardışık tuş basışları için.
//!
//! Sorun ölçüldü: bir `performance → quiet` geçişi ~700 ms sürüyor (ppd →
//! `asus-ppd-izle` köprüsü → sysfs). Bu süre içinde ROG tuşuna ikinci kez
//! basılırsa `dongu` **güncel `ttp`'yi** okur — yani henüz uygulanmamış olan
//! önceki geçişi görmez ve döngüyü yanlış yerden ilerletir.
//!
//! Çözüm: son **niyet** kısa ömürlü bir dosyada tutulur. Pencere içindeyse
//! döngü mevcut durumdan değil, son niyetten ilerler.
//!
//! Bildirim `replaces_id`'si de burada — üç basışta üç balon birikmesin.

use crate::geribildirim::calisma_dizini;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Bu süre içindeki ikinci basış "aynı seri"nin parçası sayılır.
/// Ölçülen geçiş süresi ~700 ms; pencere onun iki katından biraz fazla.
pub const PENCERE_MS: u128 = 1800;

fn simdi_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn dosya(ad: &str) -> PathBuf {
    calisma_dizini().join(ad)
}

/// Son niyeti oku — pencere geçtiyse `None`.
pub fn oku(ad: &str) -> Option<String> {
    let icerik = std::fs::read_to_string(dosya(ad)).ok()?;
    let (deger, ts) = icerik.trim().split_once(' ')?;
    let ts: u128 = ts.parse().ok()?;
    (simdi_ms().saturating_sub(ts) < PENCERE_MS).then(|| deger.to_string())
}

/// Niyeti kaydet. Yazma hatası sessizce yutulur — kilit bir iyileştirme,
/// zorunluluk değil; `/run` yoksa uygulama yine çalışmalı.
pub fn yaz(ad: &str, deger: &str) {
    let _ = std::fs::write(dosya(ad), format!("{deger} {}", simdi_ms()));
}

/// Bildirim kimliğini oku (yaşlanma denetimi yok — balon uzun ömürlü olabilir).
pub fn bildirim_id(ad: &str) -> u32 {
    std::fs::read_to_string(dosya(ad))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

pub fn bildirim_id_yaz(ad: &str, id: u32) {
    let _ = std::fs::write(dosya(ad), id.to_string());
}
