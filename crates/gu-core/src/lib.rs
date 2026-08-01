//! `gu-core` — GU606AX donanım katmanı.
//!
//! Strateji: `00-STRATEJI.md`. Bu crate'in tamamı §8'deki dört değişmez kurala
//! tabidir:
//!
//! 1. Düğüm her erişimde `name` ile çözülür, indeks önbelleğe alınmaz.
//! 2. ppd/asusd önce, biz sonra yazarız.
//! 3. EPP profilden bağımsız uygulanır.
//! 4. Değeri değil **etkiyi** doğrularız.

pub mod aura;
pub mod ekran;
pub mod fan;
pub mod geribildirim;
pub mod guc;
pub mod kisayol;
pub mod kol;
pub mod kural;
pub mod niyet;
pub mod ppd;
pub mod profil;
pub mod sensor;
pub mod sonuc;
pub mod sysfs;

pub use aura::Aura;
pub use geribildirim::{Bildirim, Ikon};
pub use guc::GucKaynagi;
pub use kisayol::Tus;
pub use profil::Profil;
pub use sensor::Telemetri;
pub use sonuc::{Etki, OlcumEngeli, Sonuc};
