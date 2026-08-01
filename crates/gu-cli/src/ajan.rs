//! `gu ajan` — oturum tarafında duran uzun ömürlü süreç.
//!
//! **Neden `gud` değil de burası:** ekran (Mutter/KWin), portal kısayolu ve OSD
//! hepsi **oturum** veri yolunda yaşıyor; root bir system daemon'ın oturum bus'ı
//! yok. Bu yapısal bir sınır, tercih değil.
//!
//! **Neden yoklama, sinyal değil:** kaynak değişiminin iki bağımsız işareti var —
//! `ACAD/online` (UPower bunu bildiriyor) ve `ucsi-source-psy-*` watt'ı (UPower
//! **bildirmiyor**, USB-C güç sözleşmesi yeniden pazarlık edilince sessizce
//! değişiyor). İkisini birden yakalamanın güvenilir yolu 1 sn'lik yoklama;
//! maliyeti ölçülebilir değil (birkaç sysfs okuması).
//!
//! **Oturma gecikmesi:** kaynak değişimi 2 sn boyunca kararlı kalmadan
//! uygulanmaz. Fişi takıp çekerken profil zıplamasın diye.

use gu_core::ekran;
use gu_core::kural::{self, HzHedefi};
use gu_core::profil;
use gu_core::GucKaynagi;
use std::time::{Duration, Instant};

/// Kaynak bu süre kararlı kalmadan uygulanmaz.
const OTURMA: Duration = Duration::from_secs(2);
/// Kendi yazdığımız profil bu süre içinde "kullanıcı seçimi" sayılmaz.
const KENDI_YAZMA_PENCERESI: Duration = Duration::from_secs(6);
const TIK: Duration = Duration::from_millis(1000);

pub fn calistir(tek_seferlik: bool) -> i32 {
    let mut son_uygulanan: Option<GucKaynagi> = None;
    let mut bekleyen: Option<(GucKaynagi, Instant)> = None;
    let mut son_profil = profil::etkin();
    let mut kendi_yazdi: Option<Instant> = None;

    log("ajan başladı");

    loop {
        let kaynak = GucKaynagi::algila();

        // --- kaynak değişimi: oturma gecikmesiyle ---
        let degisti = son_uygulanan.as_ref() != Some(&kaynak);
        if degisti {
            match &bekleyen {
                Some((b, _)) if *b == kaynak => {}
                _ => bekleyen = Some((kaynak.clone(), Instant::now())),
            }
        } else {
            bekleyen = None;
        }

        let hazir = bekleyen
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() >= OTURMA);

        if hazir || (tek_seferlik && son_uygulanan.is_none()) {
            uygula(&kaynak);
            son_uygulanan = Some(kaynak.clone());
            bekleyen = None;
            kendi_yazdi = Some(Instant::now());
            son_profil = profil::etkin();
        }

        // --- kullanıcı profili elle değiştirdiyse öğren ---
        let simdiki = profil::etkin();
        if simdiki != son_profil {
            let bizim = kendi_yazdi.is_some_and(|t| t.elapsed() < KENDI_YAZMA_PENCERESI);
            if !bizim && let Some(p) = simdiki {
                kural::hatirla(&kaynak, p);
                log(&format!("öğrenildi: {} → {}", kaynak.anahtar(), p.ad()));
            }
            son_profil = simdiki;
        }

        if tek_seferlik {
            return 0;
        }
        std::thread::sleep(TIK);
    }
}

fn uygula(kaynak: &GucKaynagi) {
    let h = kural::hedef(kaynak);
    log(&format!(
        "kaynak {} → profil {} ({}), hz {}",
        kaynak,
        h.profil.map(|p| p.ad()).unwrap_or("dokunma"),
        if h.hatirlanan { "hatırlanan" } else { "kural" },
        h.hz.insan()
    ));

    // Profil — ppd üzerinden, etki teyidiyle. `dokunma` ise atlanır.
    match h.profil {
        Some(p) => {
            let s = profil::uygula(p, 0);
            log(&format!("  profil: {} {}", s.isaret(), s));
        }
        None => log("  profil: dokunulmadı"),
    }

    // Ekran — arka uç yoksa sessizce atlanır (§8.2 kural 11).
    let Some(e) = ekran::arka_uc_sec() else {
        log("  ekran: arka uç yok, atlandı");
        return;
    };
    let Ok(d) = e.durum() else {
        log("  ekran: durum okunamadı");
        return;
    };
    let hedef_mhz = match h.hz {
        HzHedefi::Dokunma => {
            log("  ekran: dokunulmadı");
            return;
        }
        HzHedefi::Azami => match d.azami_mhz() {
            Some(m) => m,
            None => return,
        },
        HzHedefi::Sabit(m) => m,
    };
    let Some(k) = d.en_yakin(hedef_mhz).cloned() else {
        return;
    };
    if k.simdiki {
        log(&format!("  ekran: zaten {:.3} Hz", k.hz()));
        return;
    }
    match e.kip_uygula(&k.kimlik) {
        Ok(()) => {
            std::thread::sleep(Duration::from_millis(300));
            let teyit = e.durum().ok().and_then(|d| d.simdiki().cloned());
            match teyit {
                Some(t) if t.mhz == k.mhz => log(&format!("  ekran: ✔ {:.3} Hz", t.hz())),
                Some(t) => log(&format!("  ekran: ✘ ETKİ YOK — hâlâ {:.3} Hz", t.hz())),
                None => log("  ekran: ? geri okunamadı"),
            }
        }
        Err(h) => log(&format!("  ekran: ✘ {h}")),
    }
}

fn log(m: &str) {
    // systemd --user günlüğüne düşer; `journalctl --user -u gu-ajan` ile okunur.
    println!("gu-ajan: {m}");
}

// ---------------------------------------------------------------- kurulum
const BIRIM: &str = "\
[Unit]
Description=gu ajan — guc kaynagina gore profil ve tazeleme hizi
# Oturum veri yoluna erisim sart; grafik oturumu beklenir.
After=graphical-session.target
PartOf=graphical-session.target

[Service]
Type=simple
ExecStart=%h/.local/bin/gu ajan
Restart=on-failure
RestartSec=5

[Install]
WantedBy=graphical-session.target
";

const MASAUSTU: &str = "\
[Desktop Entry]
Type=Application
Name=gu
Comment=GU606AX kontrol araci
Categories=System;Settings;HardwareSettings;
Exec=gu-gui
Icon=power-profile-balanced-symbolic
Terminal=false
Categories=System;Settings;
NoDisplay=false
";

pub fn kur() -> i32 {
    let ev = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
    let bin_d = format!("{ev}/.local/bin");
    let unit_d = format!("{ev}/.config/systemd/user");
    let app_d = format!("{ev}/.local/share/applications");
    for d in [&bin_d, &unit_d, &app_d] {
        let _ = std::fs::create_dir_all(d);
    }

    // Kendini ~/.local/bin/gu'ya kopyala — systemd birimi sabit bir yol istiyor.
    let kaynak = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("kendi yolum bulunamadı: {e}");
            return 1;
        }
    };
    let hedef = format!("{bin_d}/gu");
    if kaynak.display().to_string() != hedef {
        if let Err(e) = std::fs::copy(&kaynak, &hedef) {
            eprintln!("kopyalanamadı → {hedef}: {e}");
            return 1;
        }
        println!("✔ {hedef}");
    }

    let birim = format!("{unit_d}/gu-ajan.service");
    if let Err(e) = std::fs::write(&birim, BIRIM) {
        eprintln!("birim yazılamadı: {e}");
        return 1;
    }
    println!("✔ {birim}");

    // .desktop — portal `Registry.Register` app_id'nin basename'iyle eşleşmesini
    // şart koşuyor, o yüzden Faz 3'ten Faz 1'e çekildi.
    let masaustu = format!("{app_d}/{}.desktop", gu_core::geribildirim::APP_ID);
    if let Err(e) = std::fs::write(&masaustu, MASAUSTU) {
        eprintln!(".desktop yazılamadı: {e}");
        return 1;
    }
    println!("✔ {masaustu}");

    for args in [
        vec!["--user", "daemon-reload"],
        vec!["--user", "enable", "--now", "gu-ajan.service"],
    ] {
        let o = std::process::Command::new("systemctl").args(&args).status();
        match o {
            Ok(s) if s.success() => {}
            _ => eprintln!("uyarı: systemctl {} başarısız", args.join(" ")),
        }
    }

    println!("\nDurum:  systemctl --user status gu-ajan");
    println!("Günlük: journalctl --user -u gu-ajan -f");
    println!("Kaldır: gu ajan --kaldir");
    0
}

pub fn kaldir() -> i32 {
    let ev = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
    for args in [
        vec!["--user", "disable", "--now", "gu-ajan.service"],
        vec!["--user", "daemon-reload"],
    ] {
        let _ = std::process::Command::new("systemctl").args(&args).status();
    }
    let _ = std::fs::remove_file(format!("{ev}/.config/systemd/user/gu-ajan.service"));
    println!("✔ gu-ajan kaldırıldı (ikili ve .desktop duruyor)");
    0
}
