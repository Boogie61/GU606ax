//! `gud` — GU606AX sistem daemon'u.
//!
//! **Tek işi var ve yerine konamaz:** kernel her profil değişiminde
//! `custom_fan_curves[*].enabled = false` yapıyor. Yani özel fan eğrisi profil
//! değiştikçe sessizce düşüyor ve bunu ancak sürekli nöbet tutan bir şey
//! düzeltebilir. `gud`'un doğum gerekçesi budur; başka hiçbir şey için root
//! gerekmiyor.
//!
//! **Neden `poll(POLLPRI)`:** `/sys/firmware/acpi/platform_profile` dört yazma
//! yolunun (sınıf düğümü, toplu düğüm, Fn tuşu, `ttp`) dördünde de uyandırılan
//! tek düğüm. Sınıf düğümünün kendi `profile` attribute'u `sysfs_notify`
//! **etmiyor** — orayı izlersek quiet yazan her yolu kaçırırız.
//!
//! ⚠️ **Busy-loop tuzağı:** taze bir fd'de okumadan `poll` edilirse
//! `POLLPRI|POLLERR` anında ve sürekli dönüyor → %100 CPU. Her turda **EOF'a
//! kadar okunup** sonra `poll` edilir. `POLLIN` izlenmez (sysfs
//! `DEFAULT_POLLMASK` ile daima hazır görünür).
//!
//! **Toplu düğümün DEĞERİ kullanılmaz** — iki sağlayıcının kesişimi olduğu için
//! `quiet` orada yok ve sağlayıcılar ayrıştığında `custom` dönüyor.
//! Yalnız olay kaynağıdır; gerçek profil `throttle_thermal_policy`'den okunur.

use gu_core::fan::{self, EgriKumesi, Fan};
use gu_core::profil::{self, Profil};
use std::fs::File;
use std::io::Read;
use std::os::unix::io::AsRawFd;
use std::time::{Duration, Instant};

const TOPLU: &str = "/sys/firmware/acpi/platform_profile";
/// EPP ve eğri durumu sinyal üretmiyor — periyodik güvenlik ağı.
const PERIYOT: Duration = Duration::from_secs(10);
/// Profil değişiminden sonra sürücünün oturması için.
const OTURMA_MS: u64 = 250;

fn log(m: &str) {
    println!("gud: {m}");
}

fn main() -> std::process::ExitCode {
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };

    let arg: Vec<String> = std::env::args().skip(1).collect();
    match arg.first().map(String::as_str) {
        Some("--kur") => return std::process::ExitCode::from(kur() as u8),
        Some("--kaldir") => return std::process::ExitCode::from(kaldir() as u8),
        Some("--tek") => {
            uygula(profil::etkin());
            return std::process::ExitCode::SUCCESS;
        }
        Some(b) => {
            eprintln!("bilinmeyen argüman: {b} (--kur|--kaldir|--tek)");
            return std::process::ExitCode::from(2);
        }
        None => {}
    }

    if unsafe { libc::geteuid() } != 0 {
        eprintln!("gud root gerektiriyor (fan eğrisi düğümleri 644 root:root)");
        return std::process::ExitCode::FAILURE;
    }

    nobet()
}

fn nobet() -> std::process::ExitCode {
    let Ok(mut f) = File::open(TOPLU) else {
        eprintln!("{TOPLU} açılamadı");
        return std::process::ExitCode::FAILURE;
    };

    log("nöbet başladı");
    let mut son = profil::etkin();
    uygula(son);
    let mut son_periyodik = Instant::now();

    loop {
        // ⚠️ ÖNCE EOF'a kadar oku — yoksa poll anında dönüp busy-loop kurar.
        let mut yut = String::new();
        let _ = f.read_to_string(&mut yut);
        use std::io::Seek;
        let _ = f.rewind();

        let mut pfd = libc::pollfd {
            fd: f.as_raw_fd(),
            events: libc::POLLPRI | libc::POLLERR,
            revents: 0,
        };
        // Zaman aşımı periyodik denetimi de sürüyor.
        let n = unsafe { libc::poll(&mut pfd, 1, PERIYOT.as_millis() as i32) };

        if n > 0 {
            // Olay geldi: sürücünün oturmasını bekle, sonra GERÇEK profili oku.
            std::thread::sleep(Duration::from_millis(OTURMA_MS));
            let simdi = profil::etkin();
            if simdi != son {
                log(&format!(
                    "profil {} → {}",
                    son.map(|p| p.ad()).unwrap_or("?"),
                    simdi.map(|p| p.ad()).unwrap_or("?")
                ));
                uygula(simdi);
                son = simdi;
            } else {
                // Profil aynı ama olay geldi — eğri yine de düşmüş olabilir.
                nobet_tut(simdi);
            }
        } else if son_periyodik.elapsed() >= PERIYOT {
            nobet_tut(profil::etkin());
            son_periyodik = Instant::now();
        }
    }
}

/// Eğri düşmüşse sessizce geri koy. Sıcak yol — yalnız `enable` yazar.
fn nobet_tut(p: Option<Profil>) {
    if !ayar_acik() {
        return;
    }
    for f in [Fan::Cpu, Fan::Gpu] {
        if fan::etkin_mi(f) == Some(false) {
            match fan::yeniden_etkinlestir(f) {
                Ok(()) => log(&format!(
                    "{} eğrisi düşmüştü, geri kondu ({})",
                    f.ad(),
                    fan::etkin_kume(p).ad()
                )),
                Err(e) => log(&format!("{} yeniden etkinleştirilemedi: {e}", f.ad())),
            }
        }
    }
}

/// Profile göre hazır eğriyi tam olarak yaz (16 değer + en sonda enable).
fn uygula(p: Option<Profil>) {
    if !ayar_acik() {
        log("fan eğrisi yönetimi kapalı (/etc/gu/fan-egrisi yok)");
        return;
    }
    // Manuel kip açıksa profil dinlenmez — kullanıcının Manuel eğrisi uygulanır.
    let kume = fan::etkin_kume(p);
    if kume != EgriKumesi::Manuel && p.is_none() {
        log("profil okunamadı, eğri uygulanmadı");
        return;
    }
    for f in [Fan::Cpu, Fan::Gpu] {
        let e = fan::egri(kume, f);
        match fan::yaz(f, &e) {
            Ok(()) => {
                // Geri okuma sürücü cache'inden geliyor, DOĞRULAMAZ (mayın 3).
                // Tek geçerli kanıt RPM; onu `gu fan olc` yapıyor.
                let etkin = fan::etkin_mi(f) == Some(true);
                log(&format!(
                    "{} eğrisi yazıldı ({}{}) enable={} — etki teyidi RPM ile yapılır",
                    f.ad(),
                    kume.ad(),
                    if kume == EgriKumesi::Manuel { ", profilden bağımsız" } else { "" },
                    if etkin { "1" } else { "?" }
                ));
            }
            Err(h) => log(&format!("{} eğrisi yazılamadı: {h}", f.ad())),
        }
    }
}

/// Fan eğrisi yönetimi açık mı. Varsayılan **kapalı** — kullanıcı açıkça
/// açmadan `gud` fanlara dokunmaz.
fn ayar_acik() -> bool {
    std::path::Path::new("/etc/gu/fan-egrisi").exists()
}

// ---------------------------------------------------------------- kurulum
const BIRIM: &str = "\
[Unit]
Description=gud — GU606AX fan egrisi nobetcisi
# ⚠️ After=power-profiles-daemon.service YAZILMAZ: ppd'nin unit'indeki
# After=multi-user.target ile birleşince siralama dongusu kapaniyor ve systemd
# servisin baslatma isini SESSIZCE siliyor (2026-07-30'da olculdu).
After=dbus.service
Wants=dbus.service

[Service]
Type=simple
ExecStart=/usr/local/bin/gud
Restart=on-failure
RestartSec=5

# Sertlestirme — bu dort satir yanlis yazilirsa daemon SESSIZCE islevsiz kalir.
# asusd.service'te ilk ikisi bilerek false; sablonu korukorune kopyalayan biri
# onlari 'duzeltip' daemon'u calismaz hale getirir.
PrivateDevices=false
ProtectKernelTunables=false
ReadWritePaths=/sys
ProtectSystem=strict
ProtectHome=yes
NoNewPrivileges=yes
RestrictAddressFamilies=AF_UNIX AF_NETLINK

[Install]
WantedBy=multi-user.target
";

fn kur() -> i32 {
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("kurulum root gerektiriyor:  sudo gud --kur");
        return 1;
    }
    let kendim = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("kendi yolum bulunamadı: {e}");
            return 1;
        }
    };
    let hedef = "/usr/local/bin/gud";
    if kendim.display().to_string() != hedef
        && let Err(e) = std::fs::copy(&kendim, hedef)
    {
        eprintln!("kopyalanamadı → {hedef}: {e}");
        return 1;
    }
    println!("✔ {hedef}");

    if let Err(e) = std::fs::write("/etc/systemd/system/gud.service", BIRIM) {
        eprintln!("birim yazılamadı: {e}");
        return 1;
    }
    println!("✔ /etc/systemd/system/gud.service");

    let _ = std::fs::create_dir_all("/etc/gu");
    println!("\nFan eğrisi yönetimi **varsayılan kapalı**. Açmak için:");
    println!("  sudo touch /etc/gu/fan-egrisi");
    println!("  sudo systemctl enable --now gud");
    println!("\nDurum:  systemctl status gud");
    println!("Günlük: journalctl -u gud -f");
    0
}

fn kaldir() -> i32 {
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("kaldırma root gerektiriyor:  sudo gud --kaldir");
        return 1;
    }
    for a in [
        vec!["disable", "--now", "gud.service"],
        vec!["daemon-reload"],
    ] {
        let _ = std::process::Command::new("systemctl").args(&a).status();
    }
    let _ = std::fs::remove_file("/etc/systemd/system/gud.service");
    // Fanları firmware'e geri bırak.
    for f in [Fan::Cpu, Fan::Gpu] {
        let _ = fan::kapat(f);
    }
    println!("✔ gud kaldırıldı, fanlar firmware eğrisine döndü");
    0
}
