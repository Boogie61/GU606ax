//! `gu json` — GUI'nin tek veri kaynağı.
//!
//! GUI metin çıktısı ayrıştırmaz. Faz 4'te `gud` gelince bu fonksiyonun içi
//! D-Bus'a döner; GUI'de tek satır değişmez.
//!
//! **Kural:** buradaki her sayı **geri okunmuş** olmalı, niyet değil.

use gu_core::kural::{self, HzHedefi, ProfilHedefi};
use gu_core::fan::{self, EgriKumesi, Fan};
use gu_core::{Aura, GucKaynagi, aura, ekran, kisayol, profil, sensor};
use serde_json::{Value, json};

pub fn dokum() -> Value {
    let t = sensor::Telemetri::topla();
    let kaynak = GucKaynagi::algila();
    let etkin = profil::etkin();

    json!({
        "guc": {
            "kaynak": kaynak.anahtar(),
            "kaynak_insan": kaynak.to_string(),
            "ac": kaynak.ac_mi(),
            "watt": match &kaynak {
                GucKaynagi::AcGuclu { watt } => *watt,
                GucKaynagi::AcZayif { watt } => Some(*watt),
                GucKaynagi::Pil => None,
            },
            "turbo_serbest": kaynak.turbo_serbest(),
            "pil": {
                "yuzde": t.pil_yuzde,
                "watt": t.pil_watt,
                "saglik": t.pil_saglik,
                "sarj_siniri": t.sarj_siniri,
            },
        },
        "profil": {
            "etkin": etkin.map(|p| p.ad()),
            "etkin_insan": etkin.map(|p| p.turkce()),
            "ttp": profil::ttp(),
            "sysfs": profil::oku_sysfs().map(|p| p.ad()),
            "epp": sensor::epp(),
            "ppd": gu_core::ppd::Ppd::baglan().and_then(|p| p.aktif()).ok(),
            "secenekler": ["quiet", "balanced", "performance"],
        },
        "termal": {
            "pkg_temp": t.pkg_temp,
            "cpu_fan": t.cpu_fan,
            "gpu_fan": t.gpu_fan,
            "ozel_egri": sensor::ozel_egri_acik(),
        },
        "gpu": {
            "dgpu_durum": t.dgpu_durum,
            // hwmon'da nvidia sensörü yok; NVML kartı uyandırır → hiç okunmaz.
            "sicaklik": Value::Null,
        },
        "aura": aura_dokum(),
        "ekran": ekran_dokum(),
        "kisayol": kisayol_dokum(),
        "kurallar": kural_dokum(),
        "fan": fan_dokum(),
    })
}

fn aura_dokum() -> Value {
    match Aura::baglan() {
        Ok(a) => {
            let e = a.efekt().ok();
            let m = a.mod_no().ok();
            json!({
                "var": true,
                "mod": m,
                "mod_adi": m.map(aura::mod_adi),
                "parlaklik": a.parlaklik().ok(),
                "parlaklik_secenekler": a.desteklenen_parlaklik().unwrap_or_default(),
                "renk1": e.as_ref().map(|e| aura::hex_yaz(e.renk1)),
                "renk2": e.as_ref().map(|e| aura::hex_yaz(e.renk2)),
                "hiz": e.as_ref().map(|e| e.hiz.clone()),
                "yon": e.as_ref().map(|e| e.yon.clone()),
                "iki_renkli": m.map(aura::iki_renkli),
                "hizli": m.map(aura::hizli),
                "hizlar": aura::HIZLAR,
                "yonler": aura::YONLER,
                "modlar": a.desteklenen().unwrap_or_default().iter()
                    .map(|&n| json!({"no": n, "ad": aura::mod_adi(n)}))
                    .collect::<Vec<_>>(),
            })
        }
        Err(_) => json!({ "var": false }),
    }
}

fn ekran_dokum() -> Value {
    let Some(e) = ekran::arka_uc_sec() else {
        return json!({ "var": false });
    };
    let Ok(d) = e.durum() else {
        return json!({ "var": false, "arka_uc": e.ad() });
    };
    let s = d.simdiki();
    // Yalnız şu anki çözünürlük ve VRR varyantı — GUI'ye 356 kip göndermenin
    // anlamı yok, kullanıcı çözünürlük değiştirmiyor.
    let kipler: Vec<Value> = match s {
        Some(s) => d
            .kipler
            .iter()
            .filter(|k| k.genislik == s.genislik && k.yukseklik == s.yukseklik && k.vrr == s.vrr)
            .map(|k| json!({"mhz": k.mhz, "hz": k.hz(), "simdiki": k.simdiki}))
            .collect(),
        None => vec![],
    };
    json!({
        "var": true,
        "arka_uc": e.ad(),
        "dogrulanmis": e.dogrulanmis(),
        "monitor": d.ad,
        "konnektor": d.konnektor,
        "simdiki_mhz": s.map(|k| k.mhz),
        "vrr": s.map(|k| k.vrr),
        "azami_mhz": d.azami_mhz(),
        "kipler": kipler,
    })
}

fn kisayol_dokum() -> Value {
    let Some(au) = kisayol::arka_uc_sec() else {
        return json!({ "var": false });
    };
    let d = |t: kisayol::Tus| match au.durum(t) {
        kisayol::Baglama::Bizim(k) => json!({"durum": "bizim", "komut": k}),
        kisayol::Baglama::Baskasinin { ad, komut } => {
            json!({"durum": "baskasinin", "ad": ad, "komut": komut})
        }
        kisayol::Baglama::Yok => json!({"durum": "yok"}),
    };
    json!({
        "var": true,
        "arka_uc": au.ad(),
        "dogrulanmis": au.dogrulanmis(),
        "rog": d(kisayol::Tus::Rog),
        "fnf4": d(kisayol::Tus::FnF4),
    })
}

fn fan_dokum() -> Value {
    let mut kumeler = serde_json::Map::new();
    for k in EgriKumesi::HEPSI {
        let mut fanlar = serde_json::Map::new();
        for f in [Fan::Cpu, Fan::Gpu] {
            let e = fan::egri(k, f);
            fanlar.insert(
                f.ad().to_string(),
                json!({ "temp": e.sicaklik, "yuzde": e.yuzde }),
            );
        }
        kumeler.insert(
            k.ad().to_string(),
            json!({ "ad": k.turkce(), "fanlar": Value::Object(fanlar) }),
        );
    }
    json!({
        "manuel": fan::manuel_mi(),
        "etkin_kume": fan::etkin_kume(profil::etkin()).ad(),
        "cpu_acik": fan::etkin_mi(Fan::Cpu),
        "gpu_acik": fan::etkin_mi(Fan::Gpu),
        "gud_acik": std::path::Path::new("/etc/gu/fan-egrisi").exists(),
        "nokta": fan::NOKTA,
        "guvenlik_esigi_c": fan::GUVENLIK_ESIGI_C,
        "kumeler": Value::Object(kumeler),
    })
}

fn kural_dokum() -> Value {
    let mut m = serde_json::Map::new();
    for ad in kural::KAYNAKLAR {
        let Some(k) = kural::kaynaktan(ad) else { continue };
        let r = kural::kural(&k);
        let v = kural::varsayilan(&k);
        m.insert(
            ad.to_string(),
            json!({
                "hz": r.hz.yaz(),
                "hz_insan": r.hz.insan(),
                "hz_varsayilan": r.hz == v.hz,
                "hz_sessiz": r.hz_sessiz.map(|h| h.yaz()),
                "hz_sessiz_insan": r.hz_sessiz.map(|h| h.insan()),
                "hz_sessiz_varsayilan": r.hz_sessiz == v.hz_sessiz,
                "profil": r.profil.yaz(),
                "profil_varsayilan": r.profil == v.profil,
                "hatirlanan": kural::hatirlanan(&k).map(|p| p.ad()),
            }),
        );
    }
    json!({
        "dosya": kural::kural_dosyasi().display().to_string(),
        "kaynaklar": Value::Object(m),
        "alanlar": {
            "hz": ["azami", "dokunma", "<mHz>"],
            "profil": ["hatirla", "dokunma", "quiet", "balanced", "performance"],
        },
        // Tip kontrolü derleme zamanında kalsın diye.
        "_tipler": [HzHedefi::Azami.yaz(), ProfilHedefi::Hatirla.yaz()],
    })
}
