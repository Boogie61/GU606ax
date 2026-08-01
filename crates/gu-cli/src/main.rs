//! `gu` — GU606AX kontrol aracı (Faz 1).
//!
//! Kök yetkisi **gerekmez**: profil yazımı ppd, Aura asusd üzerinden gider,
//! geri kalanı okuma.

mod ajan;
mod json;

use gu_core::geribildirim::{Bildirim, GosterimSonucu, Ikon};
use gu_core::kisayol::{self, Baglama, Tus};
use gu_core::profil::{self, Profil};
use gu_core::sensor::{self, Telemetri};
use gu_core::{Aura, GucKaynagi, Sonuc, aura, ekran, niyet};
use std::process::ExitCode;

const KULLANIM: &str = "\
gu — GU606AX kontrol aracı

KULLANIM
    gu durum                          makinenin tam durumu
    gu profil [ad|dongu]              güç profili (quiet|balanced|performance)
    gu aura [mod|dongu|durum]         klavye aydınlatma efekti
    gu aura renk <hex> [<hex2>]       efekt rengi (ff0000)
    gu aura hiz|yon|parlaklik <d>     efekt hızı / yönü / parlaklık (0-3)
    gu ekran [60|max|durum]           tazeleme hızı
    gu kisayol kur|kaldir|durum       donanım tuşu bağlamaları
    gu ajan [--kur|--kaldir|--tek]    güç kaynağı otomasyonu (systemd --user)
    gu kural [<kaynak>.<alan>=<değer>]  otomasyon kuralları
    gu fan [...]                      fan eğrileri (Sessiz/Dengeli/Performans/Manuel)
    gu guc [tcc <n>]                  güç kolları; tcc yazma root ister
    gu json                           tüm durum + kurallar (GUI bunu okur)

SEÇENEKLER
    -q, --sessiz                      tek satır çıktı (kısayoldan çağrı için)
    -b, --bildirim                    sonucu masaüstü bildirimi olarak da göster
    -h, --yardim                      bu metin

TUŞLAR (xkbcli ile ölçüldü)
    ROG   → XF86Launch1   → gu profil dongu
    Fn+F4 → XF86Launch3   → gu aura dongu
    Fn+F5/F2/F3 bağlanamaz — hid-asus onları HID seviyesinde yutuyor.

NOT
    Her yazımdan sonra etki geri okumayla doğrulanır; komutun dönüş değeri
    kanıt sayılmaz. Profil için teyit `throttle_thermal_policy`.";

fn main() -> ExitCode {
    // `gu durum | head` EPIPE'ta panic ediyordu — Rust println! broken pipe'ta
    // panikliyor ve std'de bunu kapatmanın kararlı bir yolu yok.
    // SIGPIPE'ı varsayılana döndürmek doğru CLI davranışı: süreç sessizce biter.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };

    let argv: Vec<String> = std::env::args().skip(1).collect();
    let sessiz = bayrak(&argv, "-q", "--sessiz");
    let bildirimli = bayrak(&argv, "-b", "--bildirim");
    let arg: Vec<&str> = argv
        .iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with('-'))
        .collect();

    if bayrak(&argv, "-h", "--yardim") || arg.first() == Some(&"help") {
        println!("{KULLANIM}");
        return ExitCode::SUCCESS;
    }

    match arg.first().copied() {
        None | Some("durum") => {
            durum();
            ExitCode::SUCCESS
        }
        Some("profil") => komut_profil(arg.get(1).copied(), sessiz, bildirimli),
        Some("aura") => komut_aura(arg.get(1).copied(), arg.get(2..).unwrap_or(&[]), sessiz, bildirimli),
        Some("ekran") => komut_ekran(arg.get(1).copied(), sessiz),
        Some("kisayol") => komut_kisayol(arg.get(1).copied()),
        Some("kural") => komut_kural(&arg[1..]),
        Some("fan") => komut_fan(arg.get(1..).unwrap_or(&[])),
        Some("guc") => komut_guc(arg.get(1..).unwrap_or(&[])),
        Some("json") => {
            println!("{}", serde_json::to_string_pretty(&json::dokum()).unwrap_or_default());
            ExitCode::SUCCESS
        }
        Some("ajan") => ExitCode::from(match argv.iter().find(|a| a.starts_with("--")).map(String::as_str) {
            Some("--kur") => ajan::kur() as u8,
            Some("--kaldir") => ajan::kaldir() as u8,
            Some("--tek") => ajan::calistir(true) as u8,
            _ => ajan::calistir(false) as u8,
        }),
        Some(baska) => {
            eprintln!("bilinmeyen komut: {baska}\n\n{KULLANIM}");
            ExitCode::from(2)
        }
    }
}

fn bayrak(argv: &[String], kisa: &str, uzun: &str) -> bool {
    argv.iter().any(|a| a == kisa || a == uzun)
}

fn bildir(ozet: &str, govde: &str, ikon: Ikon, kanal: &str) {
    let Ok(b) = Bildirim::baglan() else { return };
    let onceki = niyet::bildirim_id(kanal);
    if let GosterimSonucu::Kabul(id) = b.goster(ozet, govde, ikon, onceki) {
        niyet::bildirim_id_yaz(kanal, id);
    }
}

// ---------------------------------------------------------------- profil
fn komut_profil(hedef: Option<&str>, sessiz: bool, bildirimli: bool) -> ExitCode {
    let etkin = profil::etkin();

    let Some(istek) = hedef else {
        match etkin {
            Some(p) => println!("{p}"),
            None => {
                eprintln!("etkin profil okunamadı (throttle_thermal_policy yok)");
                return ExitCode::FAILURE;
            }
        }
        return ExitCode::SUCCESS;
    };

    let p = if istek == "dongu" || istek == "döngü" {
        // Niyet kilidi: uçuştaki bir geçiş varsa ondan devam et, ttp'den değil.
        let taban = niyet::oku("profil")
            .and_then(|s| Profil::ayristir(&s))
            .or(etkin)
            .unwrap_or(Profil::Balanced);
        taban.sonraki()
    } else {
        match Profil::ayristir(istek) {
            Some(p) => p,
            None => {
                eprintln!("bilinmeyen profil: {istek} (quiet|balanced|performance|dongu)");
                return ExitCode::from(2);
            }
        }
    };
    niyet::yaz("profil", p.ad());

    let kaynak = GucKaynagi::algila();
    if p == Profil::Performance && !kaynak.turbo_serbest() && !sessiz {
        eprintln!("uyarı: kaynak {kaynak} — bu kaynakta turbo anlamlı değil");
    }

    let sonuc = profil::uygula(p, 400);

    if bildirimli {
        let ikon = match p {
            Profil::Quiet => Ikon::Sessiz,
            Profil::Balanced => Ikon::Dengeli,
            Profil::Performance => Ikon::Performans,
        };
        let t = Telemetri::topla();
        let govde = match (t.pil_yuzde, sonuc.basarili()) {
            (Some(y), true) => format!("{kaynak} · pil %{y}"),
            (_, false) => format!("{}", sonuc),
            (None, true) => format!("{kaynak}"),
        };
        bildir(p.turkce(), &govde, ikon, "profil-bildirim");
    }

    if sessiz {
        println!("{} {}", sonuc.isaret(), p.turkce());
    } else {
        println!("{} {} — {}", sonuc.isaret(), p.turkce(), sonuc);
        if let Sonuc::GeriAlindi { fail, .. } = &sonuc {
            eprintln!("  ayarı ezen aday: {fail}");
        }
    }

    if sonuc.basarili() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

// ---------------------------------------------------------------- aura
fn komut_aura(istek: Option<&str>, ek: &[&str], sessiz: bool, bildirimli: bool) -> ExitCode {
    let a = match Aura::baglan() {
        Ok(a) => a,
        Err(_) => {
            eprintln!("asusd Aura nesnesi bulunamadı (asusd çalışıyor mu?)");
            return ExitCode::FAILURE;
        }
    };

    match istek {
        None | Some("durum") => {
            let m = a.mod_no().unwrap_or(0);
            let d = a.desteklenen().unwrap_or_default();
            println!("mod        {} ({})", aura::mod_adi(m), m);
            println!(
                "desteklenen {}",
                d.iter()
                    .map(|&n| format!("{} ({n})", aura::mod_adi(n)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            if d.len() <= 1 {
                eprintln!(
                    "\nuyarı: tek mod — /etc/asusd/asusd_user_ledmodes.ron eksik olabilir"
                );
            }
            if let Ok(e) = a.efekt() {
                print!("renk       #{}", aura::hex_yaz(e.renk1));
                if aura::iki_renkli(e.mod_no) {
                    print!("  ikinci #{}", aura::hex_yaz(e.renk2));
                }
                println!();
                if aura::hizli(e.mod_no) {
                    println!("hız/yön    {} / {}", e.hiz, e.yon);
                }
            }
            println!("parlaklık  {}/3", a.parlaklik().unwrap_or(0));
            ExitCode::SUCCESS
        }
        Some("dongu") | Some("döngü") => match a.dongu() {
            Ok(yeni) => {
                let ad = aura::mod_adi(yeni);
                if bildirimli {
                    bildir("Klavye aydınlatma", &ad, Ikon::Aura, "aura-bildirim");
                }
                println!("{}{ad}", if sessiz { "" } else { "✔ " });
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("efekt değiştirilemedi: {e}");
                ExitCode::FAILURE
            }
        },
        Some("renk") => {
            let hexler: Vec<&str> = ek.iter().copied().collect();
            let r1 = hexler.first().and_then(|h| aura::hex_coz(h));
            let r2 = hexler.get(1).and_then(|h| aura::hex_coz(h));
            if r1.is_none() && r2.is_none() {
                eprintln!("kullanım: gu aura renk <ff0000> [<0000ff>]");
                return ExitCode::from(2);
            }
            match a.renk_ayarla(r1, r2) {
                Ok(e) => {
                    // renk_ayarla yazdıktan sonra hedefe ulaşana kadar yokluyor;
                    // dönen değer GERÇEKTEN okunan efekt.
                    let tuttu = r1.is_none_or(|r| r == e.renk1) && r2.is_none_or(|r| r == e.renk2);
                    println!(
                        "{} {} · renk #{}",
                        if tuttu { "✔" } else { "✘ ETKİ YOK —" },
                        aura::mod_adi(e.mod_no),
                        aura::hex_yaz(e.renk1)
                    );
                    if aura::iki_renkli(e.mod_no) {
                        println!("  ikinci renk #{}", aura::hex_yaz(e.renk2));
                    }
                    if tuttu { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                }
                Err(e) => {
                    eprintln!("renk ayarlanamadı: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("hiz") | Some("hız") => {
            let Some(v) = ek.first() else {
                eprintln!("kullanım: gu aura hiz <Low|Med|High>");
                return ExitCode::from(2);
            };
            let esle = aura::HIZLAR.iter().find(|h| h.eq_ignore_ascii_case(v));
            match esle {
                Some(h) => match a.hiz_ayarla(h) {
                    Ok(e) => { println!("✔ hız {}", e.hiz); ExitCode::SUCCESS }
                    Err(e) => { eprintln!("{e}"); ExitCode::FAILURE }
                },
                None => { eprintln!("hız: {}", aura::HIZLAR.join("|")); ExitCode::from(2) }
            }
        }
        Some("yon") | Some("yön") => {
            let Some(v) = ek.first() else {
                eprintln!("kullanım: gu aura yon <{}>", aura::YONLER.join("|"));
                return ExitCode::from(2);
            };
            match aura::YONLER.iter().find(|y| y.eq_ignore_ascii_case(v)) {
                Some(y) => match a.yon_ayarla(y) {
                    Ok(e) => { println!("✔ yön {}", e.yon); ExitCode::SUCCESS }
                    Err(e) => { eprintln!("{e}"); ExitCode::FAILURE }
                },
                None => { eprintln!("yön: {}", aura::YONLER.join("|")); ExitCode::from(2) }
            }
        }
        Some("parlaklik") | Some("parlaklık") => {
            let Some(v) = ek.first().and_then(|v| v.parse::<u32>().ok()) else {
                eprintln!("kullanım: gu aura parlaklik <0-3>");
                return ExitCode::from(2);
            };
            match a.parlaklik_ayarla(v) {
                Ok(()) => {
                    println!("✔ parlaklık {}/3", a.parlaklik().unwrap_or(v));
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("{e}"); ExitCode::FAILURE }
            }
        }
        Some(n) => match n.parse::<u32>() {
            Ok(m) => match a.mod_ayarla(m) {
                Ok(()) => {
                    println!("✔ {}", aura::mod_adi(m));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("mod {m} ayarlanamadı: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(_) => {
                eprintln!("kullanım: gu aura [durum|dongu|<mod numarası>]");
                ExitCode::from(2)
            }
        },
    }
}

// ---------------------------------------------------------------- fan eğrisi
fn komut_fan(arg: &[&str]) -> ExitCode {
    use gu_core::fan::{self, EgriKumesi, Fan};

    let dizi = |a: &[u8; fan::NOKTA]| {
        a.iter().map(|v| format!("{v:>4}")).collect::<Vec<_>>().join("")
    };

    match arg {
        [] | ["durum"] => {
            println!(
                "kip: {}   (manuel = profilden bağımsız tek eğri)",
                if fan::manuel_mi() { "MANUEL" } else { "otomatik" }
            );
            println!("etkin küme: {}", fan::etkin_kume(profil::etkin()).turkce());
            for k in EgriKumesi::HEPSI {
                println!("\n{}", k.turkce());
                for f in [Fan::Cpu, Fan::Gpu] {
                    let e = fan::egri(k, f);
                    println!("  {} °C:{}", f.ad(), dizi(&e.sicaklik));
                    println!("  {}  %:{}", " ".repeat(f.ad().len() - 1), dizi(&e.yuzde));
                }
            }
            println!("\nDeğiştirmek:  sudo gu fan <küme> <cpu|gpu> <8 sıcaklık> <8 yüzde>");
            println!("Örnek:        sudo gu fan manuel cpu 0,55,60,65,70,75,80,85 0,5,15,25,35,50,70,90");
            println!("Kip:          sudo gu fan mod manuel   |   sudo gu fan mod oto");
            ExitCode::SUCCESS
        }
        ["mod", m] => {
            let manuel = match *m {
                "manuel" | "manual" => true,
                "oto" | "otomatik" | "auto" => false,
                _ => {
                    eprintln!("kip: manuel | oto");
                    return ExitCode::from(2);
                }
            };
            match fan::manuel_ayarla(manuel) {
                Ok(()) => {
                    println!("✔ kip: {}", if manuel { "MANUEL" } else { "otomatik" });
                    println!("  gud bir sonraki turda uygular (≤10 sn)");
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("yazılamadı: {e} (sudo gerekli olabilir)"); ExitCode::FAILURE }
            }
        }
        ["sifirla", k, f] => {
            let (Some(k), Some(f)) = (EgriKumesi::ayristir(k), fan_coz(f)) else {
                eprintln!("kullanım: sudo gu fan sifirla <küme> <cpu|gpu>");
                return ExitCode::from(2);
            };
            match fan::egri_sil(k, f) {
                Ok(()) => { println!("✔ {} / {} varsayılana döndü", k.turkce(), f.ad()); ExitCode::SUCCESS }
                Err(e) => { eprintln!("{e} (sudo gerekli olabilir)"); ExitCode::FAILURE }
            }
        }
        [k, f] => {
            let (Some(k), Some(f)) = (EgriKumesi::ayristir(k), fan_coz(f)) else {
                eprintln!("küme: quiet|balanced|performance|manuel · fan: cpu|gpu");
                return ExitCode::from(2);
            };
            let e = fan::egri(k, f);
            println!("{} / {}", k.turkce(), f.ad());
            println!("  °C:{}", dizi(&e.sicaklik));
            println!("   %:{}", dizi(&e.yuzde));
            ExitCode::SUCCESS
        }
        [k, f, temp, yuzde] => {
            let (Some(k), Some(f)) = (EgriKumesi::ayristir(k), fan_coz(f)) else {
                eprintln!("küme: quiet|balanced|performance|manuel · fan: cpu|gpu");
                return ExitCode::from(2);
            };
            let (Some(t), Some(y)) = (sekizli(temp), sekizli(yuzde)) else {
                eprintln!("sıcaklık ve yüzde 8'er değer olmalı, virgülle ayrılmış");
                return ExitCode::from(2);
            };
            let mut e = fan::Egri { sicaklik: t, yuzde: y };
            let zorlandi = e.guvenlik_uygula();
            if let Err(h) = e.dogrula() {
                eprintln!("geçersiz eğri: {h}");
                return ExitCode::from(2);
            }
            match fan::egri_kaydet(k, f, &e) {
                Ok(()) => {
                    println!("✔ {} / {} kaydedildi", k.turkce(), f.ad());
                    println!("  °C:{}", dizi(&e.sicaklik));
                    println!("   %:{}", dizi(&e.yuzde));
                    if zorlandi {
                        println!("  ⚠ 70 °C üstü noktalar (T−70)×1,2 güvenlik kuralıyla yükseltildi");
                    }
                    println!("  gud bir sonraki turda uygular (≤10 sn)");
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("{e} (sudo gerekli olabilir)"); ExitCode::FAILURE }
            }
        }
        _ => {
            eprintln!("kullanım: gu fan [durum | <küme> <fan> [<8 °C> <8 %>] | mod <manuel|oto> | sifirla <küme> <fan>]");
            ExitCode::from(2)
        }
    }
}

fn fan_coz(s: &str) -> Option<gu_core::fan::Fan> {
    match s.trim().to_ascii_lowercase().as_str() {
        "cpu" => Some(gu_core::fan::Fan::Cpu),
        "gpu" => Some(gu_core::fan::Fan::Gpu),
        _ => None,
    }
}

fn sekizli(s: &str) -> Option<[u8; gu_core::fan::NOKTA]> {
    let v: Vec<u8> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == gu_core::fan::NOKTA).then(|| {
        let mut a = [0u8; gu_core::fan::NOKTA];
        a.copy_from_slice(&v);
        a
    })
}

// ---------------------------------------------------------------- güç kolları
fn komut_guc(arg: &[&str]) -> ExitCode {
    use gu_core::kol;

    if arg.first() == Some(&"tcc") {
        let Some(t) = kol::tcc_offset() else {
            eprintln!("TCC Offset düğümü yok");
            return ExitCode::FAILURE;
        };
        let Some(v) = arg.get(1) else {
            println!("TCC Offset: {} / {}", t.simdiki, t.azami);
            println!("  yükseltmek = sıcaklık tavanını düşürmek = daha sessiz");
            println!("  kullanım: sudo gu guc tcc <0..{}>", kol::TCC_MAKUL_AZAMI);
            return ExitCode::SUCCESS;
        };
        let Ok(n) = v.parse::<i64>() else {
            eprintln!("sayı bekleniyordu: {v}");
            return ExitCode::from(2);
        };
        if n > kol::TCC_MAKUL_AZAMI {
            eprintln!(
                "⚠ {n}, makul üst sınır {}'in üstünde — tavanı bu kadar düşürmek\n\
                 makineyi sürekli kısılmada tutar. max_state {} olması bunun\n\
                 güvenli olduğu anlamına gelmiyor.",
                kol::TCC_MAKUL_AZAMI,
                t.azami
            );
            return ExitCode::from(2);
        }
        return match kol::tcc_yaz(n) {
            Ok(()) => {
                // ETKİ teyidi: geri oku. Gerçek etki yük altında ölçülür.
                let geri = kol::tcc_offset().map(|t| t.simdiki);
                if geri == Some(n) {
                    println!("✔ TCC Offset {} → {n}", t.simdiki);
                    println!("  etki teyidi yük altında: ./testler/f6-tcc.sh");
                    ExitCode::SUCCESS
                } else {
                    println!("✘ yazıldı ama geri okuma {geri:?} — ETKİ YOK");
                    ExitCode::FAILURE
                }
            }
            Err(e) => {
                eprintln!("yazılamadı: {e}");
                if unsafe { libc::geteuid() } != 0 {
                    eprintln!("  (root gerekiyor: sudo gu guc tcc {n})");
                }
                ExitCode::FAILURE
            }
        };
    }
    if let Some(b) = arg.first() {
        eprintln!("bilinmeyen alt komut: {b} (tcc)");
        return ExitCode::from(2);
    }

    println!("RAPL");
    for b in kol::rapl_bolgeleri() {
        println!(
            "  {:<16} {:<10} enerji: {}",
            b.denetleyici,
            b.ad,
            if b.enerji_okunabilir { "okunabilir" } else { "0400 — root" }
        );
        for k in &b.kisitlar {
            let p = k.pencere_us.map(|w| format!("{:.1} s", w as f64 / 1e6)).unwrap_or("-".into());
            let not = match k.ad.as_str() {
                "long_term" => "  ← PL1, çalışma limiti",
                "peak_power" => "  ← PL4, KORUMA TAVANI (hedef değil)",
                _ => "",
            };
            println!("      {:<12} {:>6.1} W   pencere {p}{not}", k.ad, k.limit_w);
        }
    }

    println!("\nTCC OFFSET  (sıcaklık tavanını düşürür — sessizlik kolu adayı)");
    match kol::tcc_offset() {
        Some(t) => println!("  {} / {}   ({})", t.simdiki, t.azami, t.yol.display()),
        None => println!("  bulunamadı"),
    }

    println!("\nUNCORE");
    match kol::uncore() {
        Some(u) => println!(
            "  {} MHz   (aralık {}–{} MHz)",
            u.simdiki_khz.map(|v| v / 1000).unwrap_or(0),
            u.asgari_khz.map(|v| v / 1000).unwrap_or(0),
            u.azami_khz.map(|v| v / 1000).unwrap_or(0)
        ),
        None => println!("  bulunamadı"),
    }

    println!("\nPPT  (asus-nb-wmi platform düğümü — armoury yolu ENODEV)");
    for (a, v) in kol::ppt_oku() {
        match v {
            Some(v) => println!("  {a:<20} {v}"),
            None => println!("  {a:<20} yok"),
        }
    }
    println!("  ⚠ birimler bilinmiyor (5/5/5/5/75 — watt olamaz); yazma birim çözülmeden yapılmaz");

    println!("\nÖLÇÜM ALTYAPISI");
    println!(
        "  perf PMU        {}",
        if kol::perf_pmu_hazir() { "hazır — eşik 3,323 W (5 s)" } else { "YOK (perf_event_paranoid > 0)" }
    );
    println!(
        "  debugfs WMI     {}",
        if kol::wmi_debugfs_var() { "var" } else { "yok ya da root gerekli" }
    );
    println!("\n⚠ Yazılabilen tek kol şu an TCC: `sudo gu guc tcc <n>`.");
    println!("  RAPL yazma gerçek adaptör takılıyken ölçülecek — 60 W'ta 110 W'lık test anlamsız.");
    ExitCode::SUCCESS
}

// ---------------------------------------------------------------- kural
fn komut_kural(arg: &[&str]) -> ExitCode {
    use gu_core::kural::{self, HzHedefi, ProfilHedefi};

    if arg.first() == Some(&"--sifirla") || arg.first() == Some(&"sifirla") {
        return match kural::sifirla() {
            Ok(()) => {
                println!("✔ kurallar varsayılana döndü");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("✘ {e}");
                ExitCode::FAILURE
            }
        };
    }

    // Atama: <kaynak>.<alan>=<değer>
    if let Some(atama) = arg.iter().find(|a| a.contains('=')) {
        let (anahtar, deger) = atama.split_once('=').unwrap();
        return match kural::kural_yaz(anahtar.trim(), deger.trim()) {
            Ok(()) => {
                println!("✔ {anahtar} = {deger}");
                println!("  dosya: {}", kural::kural_dosyasi().display());
                println!("  ajan bir sonraki kaynak değişiminde uygular;");
                println!("  hemen denemek için: gu ajan --tek");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("✘ {e}");
                ExitCode::from(2)
            }
        };
    }

    // Listele
    let simdiki = GucKaynagi::algila();
    println!("dosya: {}", kural::kural_dosyasi().display());
    println!();
    println!("{:<10} {:<10} {:<12} {:<12}", "kaynak", "hz", "hz_sessiz", "profil");
    println!("{:-<10} {:-<10} {:-<12} {:-<12}", "", "", "", "");
    for ad in kural::KAYNAKLAR {
        let Some(k) = kural::kaynaktan(ad) else { continue };
        let r = kural::kural(&k);
        let vars = kural::varsayilan(&k);
        let isaret = if k.anahtar() == simdiki.anahtar() { "◀ şu an" } else { "" };
        let d = |degisti: bool| if degisti { "*" } else { " " };
        println!(
            "{:<10} {:<10} {:<12} {:<12} {}",
            ad,
            format!("{}{}", r.hz.insan(), d(r.hz != vars.hz)),
            format!(
                "{}{}",
                r.hz_sessiz.map(|h| h.insan()).unwrap_or("yok".into()),
                d(r.hz_sessiz != vars.hz_sessiz)
            ),
            format!(
                "{}{}",
                match r.profil {
                    ProfilHedefi::Hatirla => kural::hatirlanan(&k)
                        .map(|p| format!("hatırla ({})", p.ad()))
                        .unwrap_or("hatırla (henüz yok)".into()),
                    ProfilHedefi::Dokunma => "dokunma".into(),
                    ProfilHedefi::Sabit(p) => p.ad().into(),
                },
                d(r.profil != vars.profil)
            ),
            isaret
        );
    }
    println!();
    println!("* = varsayılandan değiştirilmiş");
    println!();
    println!("hz / hz_sessiz : azami | dokunma | <mHz>   (60000 = 60 Hz) | yok");
    println!("profil         : hatirla | dokunma | quiet | balanced | performance");
    println!("hz_sessiz yalnız etkin profil Sessiz iken geçerlidir.");
    println!();
    println!("örnek: gu kural pil.hz_sessiz=60000");
    println!("       gu kural ac_zayif.profil=dokunma");
    let _ = HzHedefi::Azami;
    ExitCode::SUCCESS
}

// ---------------------------------------------------------------- ekran
fn komut_ekran(istek: Option<&str>, sessiz: bool) -> ExitCode {
    let Some(e) = ekran::arka_uc_sec() else {
        eprintln!("ekran arka ucu bulunamadı (Mutter ya da kscreen-doctor gerekiyor)");
        return ExitCode::FAILURE;
    };
    let d = match e.durum() {
        Ok(d) => d,
        Err(h) => {
            eprintln!("ekran durumu okunamadı: {h}");
            return ExitCode::FAILURE;
        }
    };

    match istek {
        None | Some("durum") => {
            println!(
                "arka uç        {} ({}, {})",
                e.ad(),
                if e.dogrulanmis() { "doğrulanmış" } else { "KÖR" },
                match e.kalicilik_destegi() {
                    ekran::KaliciligiDestegi::YalnizGecici => "yalnız geçici",
                    ekran::KaliciligiDestegi::YalnizKalici => "yalnız kalıcı",
                }
            );
            println!("monitör        {} ({})", d.ad, d.konnektor);
            match d.simdiki() {
                Some(k) => println!(
                    "şimdiki        {}×{} @ {:.3} Hz{}",
                    k.genislik,
                    k.yukseklik,
                    k.hz(),
                    if k.vrr { "  +vrr" } else { "" }
                ),
                None => println!("şimdiki        okunamadı"),
            }
            if let (Some(s), Some(azami)) = (d.simdiki(), d.azami_mhz()) {
                let uygun: Vec<String> = d
                    .kipler
                    .iter()
                    .filter(|k| {
                        k.genislik == s.genislik && k.yukseklik == s.yukseklik && k.vrr == s.vrr
                    })
                    .map(|k| format!("{:.3}", k.hz()))
                    .collect();
                println!("aynı çözünürlük {} kip: {}", uygun.len(), uygun.join(", "));
                println!("azami          {:.3} Hz", azami as f64 / 1000.0);
            }
            ExitCode::SUCCESS
        }
        Some(hedef) => {
            let mhz = match hedef {
                "max" | "azami" => match d.azami_mhz() {
                    Some(m) => m,
                    None => {
                        eprintln!("azami hız belirlenemedi");
                        return ExitCode::FAILURE;
                    }
                },
                s => match s.parse::<f64>() {
                    Ok(v) if v > 0.0 => (v * 1000.0).round() as u32,
                    _ => {
                        eprintln!("kullanım: gu ekran [durum|max|<Hz>]");
                        return ExitCode::from(2);
                    }
                },
            };
            let Some(k) = d.en_yakin(mhz).cloned() else {
                eprintln!("uygun kip bulunamadı");
                return ExitCode::FAILURE;
            };
            if k.simdiki {
                println!("✔ zaten {:.3} Hz", k.hz());
                return ExitCode::SUCCESS;
            }
            if let Err(h) = e.kip_uygula(&k.kimlik) {
                eprintln!("✘ {h}");
                return ExitCode::FAILURE;
            }
            // ETKİ teyidi: geri oku. Dönüş değeri kanıt sayılmaz — KDE'de
            // çıkış kodu yalancı, GNOME'da çağrı sessizce yutulabiliyor.
            std::thread::sleep(std::time::Duration::from_millis(300));
            let teyit = e.durum().ok().and_then(|d| d.simdiki().cloned());
            match teyit {
                Some(t) if t.mhz == k.mhz => {
                    println!("{}{:.3} Hz", if sessiz { "" } else { "✔ " }, t.hz());
                    ExitCode::SUCCESS
                }
                Some(t) => {
                    println!("✘ yazıldı ama ETKİ YOK — hâlâ {:.3} Hz", t.hz());
                    ExitCode::FAILURE
                }
                None => {
                    println!("? uygulandı, geri okunamadı");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

// ---------------------------------------------------------------- kısayol
fn komut_kisayol(alt: Option<&str>) -> ExitCode {
    let Some(au) = kisayol::arka_uc_sec() else {
        eprintln!(
            "kısayol arka ucu bulunamadı.\n\
             GNOME'da gsettings, KDE'de XDG portalı (Plasma 6.5+) gerekiyor."
        );
        return ExitCode::FAILURE;
    };

    let kendim = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "gu".into());

    let isler = [
        (Tus::Rog, format!("{kendim} profil dongu -q -b")),
        (Tus::FnF4, format!("{kendim} aura dongu -q -b")),
    ];

    match alt {
        None | Some("durum") => {
            println!(
                "arka uç       {} ({})",
                au.ad(),
                if au.dogrulanmis() { "doğrulanmış" } else { "KÖR — canlı test edilmedi" }
            );
            for (t, _) in &isler {
                let d = match au.durum(*t) {
                    Baglama::Bizim(k) => format!("bizim → {k}"),
                    Baglama::Baskasinin { ad, komut } => format!("BAŞKASININ: {ad} → {komut}"),
                    Baglama::Yok => "bağlı değil".into(),
                };
                println!("{:<8} {:<14} {d}", t.kimlik(), t.keysym());
            }
            ExitCode::SUCCESS
        }
        Some("kur") => {
            let mut hata = false;
            for (t, komut) in &isler {
                match au.kur(*t, komut) {
                    Ok(()) => println!("✔ {} → {komut}", t.keysym()),
                    Err(e) => {
                        eprintln!("✘ {}: {e}", t.keysym());
                        hata = true;
                    }
                }
            }
            if !hata {
                println!("\nROG tuşuna basıp deneyin. Kaldırmak: gu kisayol kaldir");
            }
            if hata { ExitCode::FAILURE } else { ExitCode::SUCCESS }
        }
        Some("kaldir") => {
            for (t, _) in &isler {
                match au.kaldir(*t) {
                    Ok(()) => println!("✔ {} kaldırıldı", t.keysym()),
                    Err(e) => eprintln!("✘ {}: {e}", t.keysym()),
                }
            }
            ExitCode::SUCCESS
        }
        Some(b) => {
            eprintln!("bilinmeyen alt komut: {b} (kur|kaldir|durum)");
            ExitCode::from(2)
        }
    }
}

// ---------------------------------------------------------------- durum
fn durum() {
    let t = Telemetri::topla();
    let kaynak = GucKaynagi::algila();

    println!("GÜÇ");
    println!("  kaynak         {kaynak}");
    if let (Some(y), Some(w)) = (t.pil_yuzde, t.pil_watt) {
        let yon = if kaynak.ac_mi() { "şarj/besleme" } else { "deşarj" };
        print!("  pil            %{y}  {w:.1} W {yon}");
        if let Some(s) = t.pil_saglik {
            print!("  · sağlık %{s:.0}");
        }
        if let Some(l) = t.sarj_siniri {
            print!("  · sınır %{l}");
        }
        println!();
    }

    println!("\nPROFİL");
    let etkin = profil::etkin();
    print!("  etkin          ");
    match etkin {
        Some(p) => println!("{}  (ttp={})", p.turkce(), p.beklenen_ttp()),
        None => println!("okunamadı"),
    }
    if let Some(s) = profil::oku_sysfs() {
        let uyum = if Some(s) == etkin { "" } else { "  ⚠ SAPMA" };
        println!("  asus-wmi       {s}{uyum}");
    }
    println!("  epp            {}", sensor::epp().unwrap_or("-".into()));
    match gu_core::ppd::Ppd::baglan().and_then(|p| p.aktif()) {
        Ok(a) => {
            let beklenen = etkin.map(|p| p.ppd_adi()).unwrap_or("");
            let uyum = if a == beklenen { "" } else { "  ⚠ SAPMA" };
            println!("  ppd            {a}{uyum}");
        }
        Err(_) => println!("  ppd            erişilemedi"),
    }

    println!("\nTERMAL");
    if let Some(c) = t.pkg_temp {
        println!("  paket          {c:.0} °C");
    }
    match (t.cpu_fan, t.gpu_fan) {
        (Some(c), Some(g)) => println!("  fanlar         cpu {c} rpm · gpu {g} rpm"),
        (Some(c), None) => println!("  fanlar         cpu {c} rpm"),
        _ => {}
    }
    println!(
        "  özel eğri      {}",
        match sensor::ozel_egri_acik() {
            Some(true) => "açık (pwm1_enable=1)",
            Some(false) => "kapalı — firmware eğrisi",
            None => "okunamadı",
        }
    );

    println!("\nAURA");
    match Aura::baglan() {
        Ok(a) => {
            let m = a.mod_no().unwrap_or(0);
            let d = a.desteklenen().unwrap_or_default();
            println!("  mod            {} ({m})", aura::mod_adi(m));
            println!("  desteklenen    {} efekt", d.len());
        }
        Err(_) => println!("  asusd Aura nesnesi bulunamadı"),
    }

    println!("\nKISAYOL");
    match kisayol::arka_uc_sec() {
        Some(au) => {
            println!("  arka uç        {}", au.ad());
            for tus in [Tus::Rog, Tus::FnF4] {
                let d = match au.durum(tus) {
                    Baglama::Bizim(_) => "bizim",
                    Baglama::Baskasinin { .. } => "başkasının",
                    Baglama::Yok => "bağlı değil",
                };
                println!("  {:<14} {d}", tus.keysym());
            }
        }
        None => println!("  arka uç bulunamadı"),
    }

    println!("\nGPU");
    println!(
        "  dGPU           {}",
        t.dgpu_durum.as_deref().unwrap_or("bulunamadı")
    );
    println!("  sıcaklık       yok (hwmon'da nvidia sensörü yok; NVML kartı uyandırır)");
}
