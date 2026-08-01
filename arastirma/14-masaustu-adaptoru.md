# 14 — Masaüstü adaptör katmanı (GNOME 50 + KDE Plasma 6)

**Tarih:** 2026-08-01
**Girdi:** `arastirma/10-kde-guc-powerdevil.md`, `11-capraz-kisayol.md`,
`12-capraz-ekran.md`, `13-capraz-tepsi-bildirim.md` (~9 700 satır) +
`00-STRATEJI.md` r2 + bu belge için 2026-08-01'de bu makinede alınan ölçümler.
**Amaç:** r2'nin K4 kararını (*"hedef masaüstü GNOME **ve** KDE Plasma"*)
uygulanabilir bir tasarıma çevirmek ve r2'de değişecek maddeleri kesin olarak
listelemek.

> **Etiketler:** `[ÖLÇÜM]` = bu makinede bugün çalıştırıldı ·
> `[KAYNAK]` = upstream kaynak kodu okundu · `[ÇIKARIM]` = doğrulanmadı.
> **KDE bu makinede KURULU DEĞİL.** Bu belgedeki hiçbir KDE davranışı
> "ölçüldü" değildir — hepsi `[KAYNAK]` ya da `[ÇIKARIM]`'dır.

---

## 0. Otuz saniyelik özet

1. **"Masaüstü adaptörü" tek bir katman değil, dört ayrı boyuttur** ve dördü
   birbirinden çok farklı maliyette. Güç profilinde adaptör **hiç gerekmiyor**
   (iki masaüstü de aynı ppd yüzeyini okuyor); tepside **tek implementasyon**
   yetiyor (`ksni`); ekranda **iki arka uç** şart; geri bildirimde **iki arka uç**
   ama ikincisi opsiyonel.
2. **Kısayolda KDE'ye özel kod YAZILMAYACAK.** XDG GlobalShortcuts portalı iki
   masaüstünde de çalışıyor; portal istemcisi **GNOME'da bugün test edilebilir**.
   Alt sınır ilan edilir: **Plasma 6.5+**. Bu tek kararla planlanan kör kodun
   ~%80'i yok oluyor (11 §G karar matrisi, `KdeNativeBackend` satırı).
3. **Portal istemcisi GUI'de değil, `gu ajan`'da (systemd --user) yaşar.**
   Portal kısayolu yalnız kayıt yapan süreç yaşarken çalışıyor (11 §G);
   ajan zaten Faz 2'nin Hz otomasyonu için sürekli açık olmak zorunda.
   r2 §Faz 5'in *"portal istemcisi GUI'de"* cümlesi bu yüzden düzeltiliyor.
4. **İki soyutlama önerisi yanlış çizilmişti ve bu belgede düzeltildi:**
   `Kalicilik` (12 §4.2) çağrı parametresi olmaktan çıkıp **yetenek sorgusu**
   oldu; `Feedback::show` (13 §5.1) **dönüş değeri kazandı** (`GosterimSonucu`)
   çünkü KDE'de OSD sessizce yutulabiliyor ve "hata dönmedi" ≠ "kullanıcı gördü".
5. **Kör kod bütçesi ~75 satır** (kscreen-doctor komut çalıştırma ~40,
   `osdService` çağrısı ~20, portal `configure()` v2 yolu ~15). Hepsi
   `dogrulanmis: false` bayrağıyla işaretlenir ve `gu doctor` bunu kullanıcıya
   **açıkça yazar**.
6. **Plasma ŞİMDİ kurulmasın.** Faz 2 GNOME'da bitene kadar kurulacak bir şey
   yok. Kurulduğunda: `plasma-meta` **değil** 7 paketlik minimal küme
   (137 paket / 196,6 MiB `[ÖLÇÜM]`), ve **ayrı `kdetest` kullanıcısıyla** —
   çünkü `/home` ayrı bir btrfs subvolume ve snapper'ın **yalnız `root`
   yapılandırması var** `[ÖLÇÜM]`, yani `~/.config` kirlenmesi geri alınamaz.
7. **Dört belgenin atladığı dördüncü boyut: ikon adları.** 13 §2.1'in önerdiği
   üç ikon adı **hiçbir temada çözülmüyor** `[ÖLÇÜM]`. Adaptörün dördüncü tablosu
   bu belgede §2.7'de.

---

## 1. Karar özeti — tek tablo

| alt sistem | GNOME yolu | KDE Plasma 6 yolu | ortak soyutlama | adaptör gerekli mi |
|---|---|---|---|---|
| **Güç profili** (oku/yaz/hold) | system bus `org.freedesktop.UPower.PowerProfiles` | **aynı** (Plasma 6.3+; ≤6.2 `net.hadess.PowerProfiles`) | **YOK** — tek kod yolu | ❌ **hayır** |
| **Güç profili — OSD** | yok (`ShowOSD` allow-list ile kapalı `[ÖLÇÜM]`) | `org.kde.osdService.powerProfileChanged(s)` — korumasız `[KAYNAK]` | `Feedback` trait (§2.3) | ✅ evet, küçük |
| **Kısayol** | `gsettings org.gnome.settings-daemon.plugins.media-keys custom-keybindings` (birincil) | **XDG portal** (`org.freedesktop.portal.GlobalShortcuts`) | `ShortcutBackend` trait (§2.4) | ✅ evet, ama **KDE'ye özel kod yok** |
| **Ekran Hz** | `org.gnome.Mutter.DisplayConfig` (zbus) | `kscreen-doctor -j` + sayısal mod id (alt süreç) | `Ekran` trait (§2.2) | ✅ evet, **iki gerçek arka uç** |
| **Bildirim** | `org.freedesktop.Notifications` (gnome-shell 50.3) | **aynı** (Plasma) — davranış farkları hint'lerle kapanıyor | tek kod yolu + ortak hint kümesi | ⚠️ yarı — tek kod, iki davranış notu |
| **Tepsi (SNI)** | uzantı gerekiyor (`appindicatorsupport`) | `kded6` modülü, her zaman açık `[KAYNAK]` | `ksni` 0.3.6 — **tek `impl Tray`** | ❌ hayır (yalnız yetenek probe'u) |
| **İkon adları** | Adwaita `power-profile-*-symbolic` `[ÖLÇÜM]` | Breeze `battery-profile-powersave` / `speedometer` `[KAYNAK]` | `IkonSeti` eşleme tablosu (§2.7) | ✅ evet — **dört belgede yoktu** |
| **Renk şeması (tema)** | `org.freedesktop.portal.Settings` `Read("org.freedesktop.appearance","color-scheme")` `[ÖLÇÜM: v v u 1]` | **aynı** | tek kod yolu | ❌ hayır |
| **Oturum ajanı başlatma** | `~/.config/autostart/*.desktop` → gnome-session (`app-gnome-<id>-<pid>.scope` `[ÖLÇÜM]`) | `~/.config/autostart/*.desktop` → `xdg-desktop-autostart.target` | tek `.desktop` dosyası | ❌ hayır (§7.2 tuzağı hariç) |

**Tablonun okunuşu — üç satır belirleyici:**

- **Güç profili satırı**, r2'nin en pahalı korkusunu iptal ediyor: iki masaüstü
  de aynı system-bus yüzeyini okuyor, dolayısıyla **bugün GNOME'da yazılan kod
  KDE'de aynen çalışır**. Riskli olan kod değil, ppd'nin `Profiles` dizisinin
  **sırası / uzunluğu / `Driver` alanı** — ve bu, `busctl` ile bugün ölçülebilir
  (10 §5.4-4, `gu doctor`).
- **Kısayol satırı** bir *destek kararına* indirgendi: portal iki tarafta da
  varsa KDE'ye özel kod gerekmez. Alt sınır **Plasma 6.5+** ilan ediliyor.
- **Ekran satırı** tek gerçek "iki arka uç" alanı — ve orada bile KDE tarafının
  **JSON ayrıştırıcısı KDE kurulu olmadan %100 test edilebilir** (sabit fixture).

---

## 2. Arayüz tanımları

### 2.1 Katman haritası — hangi kod nerede yaşar ve neden

```
┌─ system bus (root) ───────────────────────────────────────────────┐
│  gud                                                              │
│    · sysfs yazımı (fan eğrisi, ttp, EPP)                          │
│    · ppd'yi DİNLER (PropertiesChanged), quiet'i kendi yazar        │
│    · ksni tepsi ikonu (opsiyonel, varsayılan KAPALI)              │
│    ⛔ EKRANA DOKUNMAZ   ⛔ KISAYOL KURMAZ   ⛔ PORTAL ÇAĞIRMAZ      │
│    ⚠️ oturum veri yoluna erişimi YOK → org.kde.osdService de YOK   │
└───────────────────────────────────────────────────────────────────┘
┌─ session bus (kullanıcı) ─────────────────────────────────────────┐
│  gu ajan   (aynı `gu` ikilisi, `gu ajan` alt komutu,              │
│             ~/.config/autostart/dev.gu606ax.Gu-agent.desktop)      │
│    · Ekran trait  (mutter D-Bus / kscreen-doctor)                 │
│    · ShortcutBackend (portal ya da gsettings)  ← SÜREÇ YAŞAMALI   │
│    · Feedback trait (FdoNotify / KdeOsd)                          │
│    · UPower + ucsi-source-psy izleyici                            │
│    · org.gu606ax.Oturum  @ /org/gu606ax/Oturum  yayınlar          │
│  gu CLI    (tek atış: `gu profil`, `gu ekran 60`, `gu doctor`)     │
│  GUI       (Python/GTK4) → org.gu606ax.Oturum + org.gu606ax.Gud   │
└───────────────────────────────────────────────────────────────────┘
```

**Üç kural, üçü de gerekçeli:**

1. **Oturum veri yolu API'lerine root daemon erişemez** — bu bir tercih değil,
   yapısal bir sınır. `gud` root çalışıyor; `DBUS_SESSION_BUS_ADDRESS` yok,
   `WAYLAND_DISPLAY` yok, `XDG_RUNTIME_DIR` yok. `/run/user/1000/bus` soketine
   root olarak bağlanmak teknik olarak mümkün ama **hangi kullanıcının hangi
   oturumu** sorusu cevapsız ve `kscreen-doctor` root için tanımsız
   (12 §4.3). → **Ekran, kısayol, OSD, portal: hepsi oturum tarafında.**
2. **Portal istemcisi GUI'de değil ajanda.** Portal kısayolu yalnız kayıt yapan
   süreç yaşarken çalışıyor (11 §G, `keeps_alive()`). GUI kapanabilir, ajan
   kapanmaz. Bu, r2 §Faz 5'teki *"portal istemcisi GUI'de"* cümlesinin
   düzeltilmesi demek.
3. **Trait'ler `gu-core`'da, arka uçlar `gu-core`'un alt modüllerinde.**
   Python GUI hiçbir masaüstü API'sini kendisi çağırmaz — `org.gu606ax.Oturum`'u
   çağırır. Böylece "GNOME tarafını PyGObject'le, KDE tarafını subprocess'le
   yazmak" (iki dilde iki soyutlama) tuzağına düşülmüyor (12 §4.3).

**Dosya yerleşimi:**

```
crates/gu-core/src/
  masaustu/mod.rs          MasaustuYetenekleri probe (§3), IkonSeti (§2.7)
  ekran/mod.rs             trait Ekran + tipler + arka uç seçimi
  ekran/mutter.rs          zbus → org.gnome.Mutter.DisplayConfig
  ekran/kscreen.rs         JSON ayrıştırıcı (TEST EDİLEBİLİR) + komut (KÖR)
  geribildirim/mod.rs      trait Feedback, GosterimSonucu
  geribildirim/fdo.rs      org.freedesktop.Notifications  (iki masaüstü)
  geribildirim/kde_osd.rs  org.kde.osdService             (KÖR, varsayılan kapalı)
  kisayol/mod.rs           trait ShortcutBackend, Assignment, BackendCaps
  kisayol/portal.rs        XDG GlobalShortcuts  (iki masaüstü, GNOME'da test)
  kisayol/gnome.rs         gsettings custom-keybindings
crates/gu-cli/src/
  ajan.rs                  `gu ajan` — org.gu606ax.Oturum sunucusu
gud/src/tepsi.rs           ksni (opsiyonel, varsayılan kapalı)
paket/dev.gu606ax.Gu.desktop            uygulama girdisi (portal app_id + bildirim)
paket/dev.gu606ax.Gu-agent.desktop      autostart girdisi (ajan)
paket/ikonlar/hicolor/...               kendi ikonlarımız (§2.7)
```

### 2.2 `Ekran` — 12 §4.2'nin **düzeltilmiş** hâli

12 §4.2 `Kalicilik`'i çağrı parametresi yapmış ve iki arka ucun **ayrık**
destek kümelerini aynı imzanın altına saklamıştı: GNOME'da `Kalici` →
`Desteklenmiyor`, KDE'de `Gecici` → arka uç eski modu saklayıp geri yazarak
**taklit ediyor**. Taklit iki kez `kwinoutputconfig.json` yazar ve KWin'in
hotplug/suspend'deki kendi geri yüklemesiyle yarışır. **Yetenek farkı
gizlenmemeli, sorulabilir olmalı:**

```rust
// gu-core/src/ekran/mod.rs

/// Tazeleme hızı her yerde milihertz (mHz). KDE'nin doğal birimi,
/// GNOME'un f64'ünü kayıpsız taşır. 240.000 Hz -> 240_000 mHz.
pub type MilliHz = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vrr { Kapali, Acik, Otomatik }          // KDE: never/always/automatic

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenkModu { Varsayilan, Bt2100, SdrNative }   // GNOME color-mode 0/1/2
                                                      // KDE: (hdr, wcg) çifti

#[derive(Clone, Debug)]
pub struct Mod {
    pub genislik: u32,
    pub yukseklik: u32,
    pub hz: MilliHz,
    pub vrr_yetenegi: bool,      // GNOME: "+vrr" ikizi var mı
    pub tercih_edilen: bool,
    pub simdiki: bool,
}

#[derive(Clone, Debug)]
pub struct EkranDurumu {
    pub baglayici: String,           // "eDP-1"
    pub dahili: bool,
    pub simdiki: Mod,
    pub modlar: Vec<Mod>,
    pub renk_modu: RenkModu,
    pub vrr: Vrr,
    pub min_hz: Option<MilliHz>,     // GNOME "min-refresh-rate" = 48 [ÖLÇÜM]
}

/// 🔴 DEĞİŞTİ — enum artık çağrı parametresi DEĞİL, YETENEK SORGUSU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KaliciligiDestegi {
    /// GNOME: method=1 diske yazmaz; method=2 20 sn modal diyalog açar
    /// -> sessiz kalıcılık YOK.
    YalnizGecici,
    /// KDE: Workspace::applyOutputConfiguration her başarılı uygulamadan sonra
    /// KOŞULSUZ storeConfig() çağırıyor -> geçici mod YOK.
    YalnizKalici,
    Ikisi,
    Yok,
}

/// Geri alma işareti — taklidi ARKA UCA değil ÇAĞIRANA bırakıyoruz.
#[derive(Clone, Debug)]
pub struct GeriAlmaIsareti {
    pub baglayici: String,
    pub onceki_hz: MilliHz,
    pub onceki_vrr: Vrr,
    pub onceki_renk_modu: RenkModu,
}

/// r2 §8.1'in beş durumlu Sonuc'unun ekran karşılığı.
#[derive(Debug)]
pub enum EkranSonuc {
    Uygulandi { isaret: GeriAlmaIsareti },
    YazildiEtkiYok,          // komut kabul edildi, geri okuma DEĞİŞMEMİŞ
    YazildiEtkiOlculemedi,   // geri okuma yapılamadı (kscreen-doctor -j hata)
    Desteklenmiyor,
    Hata(String),
}

pub trait Ekran: Send + Sync {
    fn durum(&self) -> Result<Vec<EkranDurumu>, Hata>;

    /// Hedefe EN YAKIN modu seçer. Tam eşleşme ARAMAZ —
    /// bu panelde 59.972 / 59.987 / 60.000 üç ayrı mod [ÖLÇÜM].
    /// GNOME arka ucu color-mode + rgb-range'i HER ÇAĞRIDA geri gönderir.
    fn hz_uygula(&self, baglayici: &str, hedef: MilliHz, vrr: Option<Vrr>)
        -> EkranSonuc;

    /// Uygulamadan geçerliliğini sınar. GNOME: method=0. KDE: mod listesi.
    fn dogrula(&self, baglayici: &str, hedef: MilliHz) -> bool;

    /// Uygulamanın kendi geri alma yolu — taklit ARKA UÇTA DEĞİL.
    fn geri_al(&self, isaret: &GeriAlmaIsareti) -> EkranSonuc;

    /// GNOME: MonitorsChanged (D-Bus). KDE: yoklama [ÇIKARIM].
    fn degisim_izle(&self, geri_cagri: Box<dyn Fn() + Send>);

    fn kalicilik_destegi(&self) -> KaliciligiDestegi;
    fn arka_uc_adi(&self) -> &'static str;   // "gnome-mutter" | "kde-kscreen-doctor"

    /// 🔴 YENİ — bu arka uç gerçek bir masaüstünde ÇALIŞTIRILDI mı.
    /// `gu doctor` ve `gu ekran durum` bunu kullanıcıya YAZAR.
    fn dogrulanmis(&self) -> bool;
}
```

**Neden `Kalicilik` parametresi kaldırıldı:** iki arka ucun destek kümesi
ayrık. Parametre kalsaydı çağıran her zaman `Desteklenmiyor` ihtimalini
taşımak zorunda kalırdı ve KDE tarafında sessiz bir taklit (iki disk yazımı +
KWin ile yarış) devreye girerdi. Artık:

- GNOME'da `hz_uygula` **her zaman geçicidir** (`method=1`). Kalıcılık
  uygulamanın kendi ayar dosyasında + açılışta yeniden uygulamada.
- KDE'de `hz_uygula` **her zaman kalıcıdır** (protokolde geçici bayrağı yok).
  Geri almak isteyen `geri_al(isaret)` çağırır — açıkça, iki disk yazımının
  farkında olarak.
- `kalicilik_destegi()` GUI'nin "AC'ye takınca geri al" onay kutusunu
  göstermesine ya da gizlemesine yarar.

**Arka uç seçimi** (12 §4.2'den korundu, `dogrulanmis` eklendi):

```rust
pub fn ekran_arka_ucu() -> Result<Box<dyn Ekran>, Hata> {
    if dbus_adi_var(SESSION, "org.gnome.Mutter.DisplayConfig") {
        return Ok(Box::new(MutterEkran::yeni()?));       // dogrulanmis() = true
    }
    if dbus_adi_var(SESSION, "org.kde.KWin") {
        let yol = which("kscreenctl").or_else(|| which("kscreen-doctor"))
            .ok_or(Hata::AracYok("kscreen-doctor kurulu değil (paket: libkscreen)"))?;
        return Ok(Box::new(KScreenEkran::yeni(yol)?));   // dogrulanmis() = false
    }
    Err(Hata::DesteklenmeyenMasaustu)
}
```

**Oturum D-Bus arayüzü** (12 §6.3'ten, `org.gu606ax.Gud`'dan **ayrıldı**):

```
org.gu606ax.Ekran      (SESSION bus, ad org.gu606ax.Oturum, yol /org/gu606ax/Oturum)
  property  Baglayici     s
  property  SimdikiHz     u      (mHz)
  property  ModlarHz      au     (mHz, azalan)
  property  RenkModu      s      "varsayilan"|"bt2100"|"sdr-native"
  property  Vrr           s      "kapali"|"acik"|"otomatik"
  property  ArkaUc        s      "gnome-mutter"|"kde-kscreen-doctor"
  property  ArkaUcDogrulandi  b  ← YENİ
  method    HzUygula(u hedef_mhz)   → (s sonuc, s ayrinti)
  method    HzGeriAl()              → (s sonuc, s ayrinti)
  method    HzDogrula(u hedef_mhz)  → b
  signal    EkranDegisti(a{sv})
```

### 2.3 `Feedback` — 13 §5.1'in **düzeltilmiş** hâli

13 §5.1'in imzası `fn show(&self, kind: FeedbackKind)` — dönüş değeri yok. Ama
aynı belge kendi tuzak listesinde iki şey söylüyor: (a) KDE'de
`~/.config/plasmashellrc` `[OSD] Enabled=false` ise `showText` **başarılı döner
ama ekranda hiçbir şey çıkmaz** (`init()` başında `if (!readEntry("Enabled",
true)) return false;`), (b) KDE 1 saniye içinde birebir aynı bildirimi
`org.freedesktop.Notifications.Error.ExcessNotificationGeneration` ile
**reddediyor** ve `replaces_id` bunu atlatmıyor. Yani **görünürlük hiçbir zaman
doğrulanamaz** ve bu, yorum satırına değil imzaya yazılmalı:

```rust
// gu-core/src/geribildirim/mod.rs

pub enum FeedbackKind {
    /// ppd_name YALNIZ "power-saver" | "balanced" | "performance" olabilir.
    /// KDE powerProfileChanged() bilinmeyen dizede BOŞ OSD çiziyor [KAYNAK].
    ProfileChanged { ppd_name: &'static str, label: String, detail: Option<String> },
    Info  { ikon: Ikon, text: String },
    Error { ikon: Ikon, summary: String, body: String },
}

/// 🔴 YENİ — "hata dönmedi" ASLA "kullanıcı gördü" demek değil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GosterimSonucu {
    /// FDO bildirimi: sunucu geçerli bir id döndürdü.
    Gonderildi { id: u32 },
    /// KDE OSD yolunun VARSAYILAN cevabı. Çağrı OK döndü ama
    /// [OSD] Enabled=false olabilir, System Tray silinmiş olabilir.
    GorunurlukBilinmiyor,
    /// KDE ExcessNotificationGeneration ya da başka sunucu reddi.
    /// ⚠️ ROG tuşuna hızlı basma senaryosu buraya düşer — YUTULACAK.
    Reddedildi(String),
    /// Ne org.kde.plasmashell ne org.freedesktop.Notifications var.
    ArkaUcYok,
}

pub trait Feedback: Send + Sync {
    fn show(&self, kind: FeedbackKind) -> GosterimSonucu;
    fn backend_name(&self) -> &'static str;   // "fdo-notify" | "kde-osd" | "null"
    fn dogrulanmis(&self) -> bool;            // kde-osd: false
}
```

`GorunurlukBilinmiyor` varyantının tek işi `gu doctor`'ın *"OSD çalışıyor"* diye
yalan söylemesini engellemek. `gu doctor` çıktısı: *"Geri bildirim arka ucu:
kde-osd — çağrı kabul edildi, görünürlük doğrulanamaz (plasmashellrc [OSD]
Enabled kontrol edin)"*.

**Eşleme tablosu** (13 §5.3, aynen korundu):

| `FeedbackKind` | KDE arka ucu | GNOME / FDO arka ucu |
|---|---|---|
| `ProfileChanged` (ppd adı bilinen) | `osdService.powerProfileChanged(ppd_name)` — ikon+çeviri KDE'den | `Notify(transient, urgency=1, replaces_id, timeout=2000)` |
| `ProfileChanged` (özel etiket) | `osdService.showText(ikon, "Sessiz · 60 W")` | aynı `Notify` |
| `Info` | `osdService.showText(ikon, text)` | `Notify(transient)` |
| `Error` | **`Notify`** (OSD **değil**) + `urgency=2` + eylem düğmesi | `Notify` + `urgency=2` |

⚠️ **`urgency=2` yalnız gerçek hatalarda.** KDE'de `setUrgency()` Critical'da
`timeout=0` yapıyor → bildirim **hiç sönmez**. Profil değişiminde asla kullanma.

**Ortak hint kümesi** — her çağrıda, masaüstü tespiti yapmadan (bilinmeyen hint
iki tarafta da sessizce yok sayılıyor):

```
desktop-entry               = "dev.gu606ax.Gu"     ← §7.1'deki çelişki düzeltildi
transient                   = true                 (hata için false)
urgency                     = 1                    (hata için 2)
x-kde-user-action-feedback  = <b> true             ← gerçek 'b' varyantı, string DEĞİL
x-kde-display-appname       = "GU606AX"
expire_timeout              = 2000                 (KDE onurlandırır, GNOME yok sayar)
```

`x-kde-user-action-feedback` KDE'de Rahatsız Etme filtresini atlıyor
(`filterAcceptsRow()` içinde urgency filtresinden **önce** `return true`) —
tam ekran oyunda KDE varsayılan olarak DND'ye giriyor (`WhenFullscreen`
default `true`), yani ROG tuşuna basınca geri bildirim görmenin tek yolu bu.
13 §8'in açık sorusu gereği **`zbus` ile gerçek `b` tipli varyant** gönderilir,
`Hint::Custom` (string) ile değil.

### 2.4 `ShortcutBackend` — 11 §F.2'den korundu, **iki uygulamayla**

11 §F.2'nin arayüzü doğru çizilmiş ve **korunuyor** — özellikle üç durumlu
`Assignment`, çünkü KDE reddedilen kısayolu **boş tetikleyiciyle kalıcı olarak
kaydediyor** (`if (result == Rejected) newShortcut.keySequence = {};`) ve ikili
(var/yok) model orada kırılıyor.

```rust
// gu-core/src/kisayol/mod.rs   (11 §F.2'den, değişmedi)

pub struct ShortcutRequest {
    pub id: &'static str,                     // "profil_dongu" | "aura_dongu"
    pub description: String,
    /// YALNIZ XF86Launch1..4. Gerekçe §2.4 altındaki kural.
    pub preferred: &'static [&'static str],
}

pub enum Assignment {
    Missing,                                   // backend bu id'yi bilmiyor
    Unassigned,                                // biliyor ama tetikleyici BOŞ
    Assigned { trigger_description: String },  // yerelleştirilmiş metin, PARSE ETME
}

pub enum Edge { Pressed, Released }

pub struct ShortcutEvent {
    pub id: String,
    pub edge: Edge,
    /// MUTLAK DEĞİL — yalnız FARK için (uzun basma ölçümü).
    pub timestamp_ms: u64,
    pub activation_token: Option<String>,      // yalnız portal yolunda dolu
}

#[async_trait]
pub trait ShortcutBackend: Send + Sync {
    fn name(&self) -> &'static str;
    async fn is_available() -> bool where Self: Sized;
    fn caps(&self) -> BackendCaps;
    /// Portal: bir oturumda BİR KEZ çağrılabilir (spec kuralı).
    async fn bind(&mut self, reqs: &[ShortcutRequest])
        -> Result<Vec<(String, Assignment)>>;
    async fn list(&self) -> Result<Vec<(String, Assignment)>>;
    async fn configure(&self) -> Result<()>;
    /// bind()'DAN ÖNCE abone olunmalı (asusctl kuralı).
    fn events(&self) -> BoxStream<'static, ShortcutEvent>;
    fn dogrulanmis(&self) -> bool;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BackendCaps {
    pub release_events: bool,        // uzun basma ölçülebilir mi
    pub can_configure: bool,
    pub needs_consent: bool,
    pub works_on_lockscreen: bool,
    pub works_without_session: bool,
    pub multi_trigger: bool,
}
```

**🔴 Yazılacak iki uygulama — `KdeNativeBackend` YOK:**

| uygulama | GNOME | KDE | test edilebilirlik |
|---|---|---|---|
| `GnomeNativeBackend` (gsettings) | ✅ **birincil** | ❌ | ✅ bugün |
| `XdgPortalBackend` (portal) | ✅ yedek + geliştirme ortamı | ✅ **birincil** | ✅ **bugün, GNOME'da** (`version = 1` `[ÖLÇÜM]`) |
| ~~`KdeNativeBackend`~~ | — | ~~Plasma 6.0–6.4~~ | ❌ **YAZILMAYACAK** |
| `EvdevBackend` | — | — | Faz 8, üç tetikleyiciden biri olmadan yok |

**`KdeNativeBackend` neden yazılmıyor — dört üst üste doğrulanmamış varsayım:**

1. `setShortcutKeys(as, a(ai), u)` çağrısında `(ai)` marshalling: tek kombinasyon
   `[16777379]` mi, QKeySequence'in 4 slotu için `[16777379,0,0,0]` mi? 11 §H.3
   bunu açıkça `[ÇIKARIM — imzalar XML'den kesin, çalıştırılmadı]` diye
   işaretlemiş (açık soru J.5).
2. `getComponent()`'in döndürdüğü nesne yolu biçimi (`/component/dev_gu606ax_Gu`)
   — üretim kuralı (nokta→alt çizgi) kaynak koddan gösterilmemiş.
3. `doRegister(as)` için actionId'nin 4 elemanlı olması ve alan sırası.
4. `~/.local/share/kglobalaccel/*.desktop` sıcak yüklenmiyor (J.4);
   `kbuildsycoca6` kaçış kapısı hiç denenmemiş.

Dördü de **sessiz başarısızlık** üretiyor: çağrı OK döner, tuşa basılır, hiçbir
şey olmaz. **Alternatif maliyetsiz:** Arch/CachyOS bugün Plasma **6.7.3**
gönderiyor `[ÖLÇÜM: pacman -Si plasma-desktop → 6.7.3-1]`; portal 6.5+'ta tam
çalışıyor (version=2, `ConfigureShortcuts`). **Alt sınır: Plasma 6.5+.**

**Değişmez kural (r2 §8.2'ye 11. kural olarak girecek):**

> Portal `preferred_trigger` olarak **yalnız `XF86Launch1..4`** gönder.
> `_EVDEVK` ailesi keysym'leri (`XF86Fn_F5`, `XF86ALSToggle`, …) KDE'de
> `QXkbCommon::keysymToQtKey` 0 döndürdüğü için **sessizce boş kısayola**
> dönüşür; ham keycode (`0x9c`) KDE'de hiç ayrıştırılamaz; `CAPS` modifier'ı
> GNOME'da bozuk hızlandırıcı üretir. Modifier + bilinmeyen tuş = **sessiz
> bozukluk** (`Ctrl+0` → portable metin `"Ctrl+"`, geçerli görünür, anlamsız).

**Qt eşlemesi — J.2 açık sorusu KAYNAK KODUYLA KAPANDI.** `qtbase/src/gui/
platform/unix/qxkbcommon.cpp` KeyTbl: `Xkb2Qt<XKB_KEY_XF86Launch0,
Qt::Key_Launch0>, Xkb2Qt<XKB_KEY_XF86Launch1, Qt::Key_Launch1>, …` — Qt4'teki
+2 kayması **Qt6'da yok, eşleme 1:1**. Yerel doğrulama `[ÖLÇÜM, PyQt6 6.11]`:
`Key_Launch1..4 = 16777379..82`, portable metin `"Launch (1)".."Launch (4)"`.
KDE kurmaya gerek kalmadı.

**KDE'de kurulmayacak kısayol:** PowerDevil zaten `Meta+B` ve `Qt::Key_Battery`
ile ppd profil döngüsü sunuyor (KGlobalAccel bileşen `powerdevil`, eylem
`powerProfile`). gud/ajan KDE'de **profil-döngü kısayolu kurmaz** — yalnız
`XF86Launch1/3` (ROG) ve `XF86Launch4` (Fn+F4, Aura).

### 2.5 Güç profili — **soyutlama YOK**, ve bu bilinçli

İki masaüstü de aynı system-bus `org.freedesktop.UPower.PowerProfiles`
yüzeyini okuyor. `trait PowerBackend` **yazılmayacak**. Bunun yerine
**sözleşme kuralları** (10 §5.4, `gud`'un köprü modu):

1. **ppd'nin `ActiveProfile`'ını ASLA yazma** (gud). Yazarsan GNOME'un
   `last-selected-power-profile` GSetting'i ve KDE'nin `configuredProfile`'ı
   ile senkronsuz kalır, ve ppd **tüm hold'ları düşürür**.
2. **`PropertiesChanged` dinle**; `ActiveProfile` değişimini olay kaynağı say;
   `quiet`'i `asus-wmi` sınıf düğümüne kendin yaz.
3. **Otomasyon `HoldProfile` kullanır**, `ActiveProfile` değil.
   `ApplicationId = "dev.gu606ax.Gu"` (eşleşen `.desktop` şart — KDE
   `KService::serviceByStorageId(id + ".desktop")` ile ikon+isim çözüyor;
   GNOME g-c-c gösteriyor, Quick Settings göstermiyor).
   `Reason` **doğrudan kullanıcıya gösteriliyor** → anlaşılır Türkçe yaz.
   Yalnız `power-saver` ve `performance` tutulabilir.
4. `gu` CLI (kullanıcı komutu) `ActiveProfile` **yazabilir** — o kullanıcı
   niyetidir, hold'ların düşmesi doğru davranıştır.

**`gu doctor` — yedi kontrol** (10 §5.4-4; altısı masaüstünden bağımsız,
**bugün GNOME'da çalıştırılabilir**):

| # | kontrol | başarısızlıkta ne olur |
|---|---|---|
| 1 | `Profiles` sırası `power-saver, balanced, performance` mi | KDE'de fare tekerleği + `Meta+B` yönü bozulur, slider doğru görünmeye devam eder |
| 2 | `Profiles` uzunluğu 3 mü | KDE slider'ı `from:0,to:2` SABİT çiziyor → var olmayan konuma sürükleme → "Failed to activate X mode" |
| 3 | İlk elemanın `Driver`'ı `"placeholder"` mı | PowerDevil profil listesini **komple boşaltır** (diğer elemanlara bakmaz) |
| 4 | `net.hadess.PowerProfiles` **de** sahipli mi | Plasma ≤6.2 yalnız o adı arıyor → güç kipi kaybolur |
| 5 | `/etc/tuned/ppd.conf` varsa sıra doğru mu | NixOS#482325'in kök sebebi (INI üreticisi alfabetik sıralıyor) |
| 6 | `charge_control_end_threshold` kaç sahipli | bu makinede zaten **iki** (asusd + UPower 1.91.3); KDE kurulunca **üç** |
| 7 | KDE varsa `powermanagementprofilesrc` `PowerProfile` anahtarları boş mu | doluysa her AC/pil geçişinde `setProfile()` → gud'un hold'u düşer |

⚠️ 7. kontrolün grup adları `[ÇIKARIM]` (kcfg'deki `$(ProfileId)` + `Performance`
hiyerarşisinden). **Yanlış grup adı arayan bir kontrol her zaman "temiz" der ve
gerçek çakışmayı kaçırır** — Plasma oturumunda doğrulanana kadar `gu doctor`
bu satırı `[DOĞRULANMADI]` etiketiyle basmalı.

**Şarj eşiği:** gud **kendi yazmasın**. Bu makinede zaten asusd
(`xyz.ljones.ChargeControlEndThreshold`) + UPower 1.91.3 yazıyor; KDE kurulunca
PowerDevil üçüncü olur **ve boot'ta yeniden yazmaz** (bug 450551 açık). Yazma
gerekiyorsa asusd D-Bus'ı üzerinden geç.

### 2.6 Tepsi — tek `impl Tray`, adaptör yok

`ksni` 0.3.6 (zbus 5, **GTK yok**, rust-version 1.80) `gud` içinde tek
`impl Tray` ile iki masaüstünü de karşılıyor. Adaptör gerekmiyor; gereken tek
şey **yetenek probe'u**: `org.kde.StatusNotifierWatcher` session bus'ta sahipli
mi. `[ÖLÇÜM 2026-08-01]` bu makinede **sahipli** (`b true`) — çünkü
`appindicatorsupport` uzantısı açık. Yani **SNI kodu GNOME'da bugün test
edilebiliyor, kör değil.**

⚠️ **13 no'lu belgenin bir iddiası bugün yanlışlandı** `[ÖLÇÜM]`:
`gnome-shell-extension-appindicator` paketi bu makinede **KURULU DEĞİL**
(`pacman -Q` hata veriyor); uzantı `~/.local/share/gnome-shell/extensions/
appindicatorsupport@rgcjonas.gmail.com/` altında, extensions.gnome.org'dan elle
kurulmuş. Yani mevcut kurulum tam da belgenin "kırılgan değil" demek için
dışlamak istediği üçüncü-parti yol; GNOME 51 geçişinde kırılabilir.
→ README'de tek satır: `sudo pacman -S gnome-shell-extension-appindicator`
(resmî `extra` deposunda, `1:64-1`).

**Kurallar (13 §6.2'den):** varsayılan **KAPALI**; asla birincil arayüz değil;
`ItemIsMenu = false`; menüde **her koşulda** "Pencereyi aç" girdisi (GNOME
uzantısı `ItemIsMenu`'yu hiç okumuyor, sol tık menü açıyor; KDE'de sol tık
`Activate()` çağırıyor); `assume_sni_available = false` (GNOME'da uzantı yoksa
sonsuza kadar beklememek için); `watcher_offline(reason) -> true` ile sessizce
vazgeç.

### 2.7 🔴 İkon adları — **dört belgenin atladığı dördüncü boyut**

13 §2.1/§3.9 `battery-profile-powersave-symbolic`, `speedometer-symbolic`,
`battery-profile-performance-symbolic` öneriyor. `[ÖLÇÜM 2026-08-01]`
**üçü de Adwaita'da YOK.** Adwaita'daki gerçek adlar:

```
/usr/share/icons/Adwaita/symbolic/status/power-profile-balanced-symbolic.svg
/usr/share/icons/Adwaita/symbolic/status/power-profile-performance-symbolic.svg
/usr/share/icons/Adwaita/symbolic/status/power-profile-power-saver-symbolic.svg
```

Breeze'deki adlar ise `-symbolic` **eksiz** (`battery-profile-powersave`,
`speedometer`) `[KAYNAK, doğrulanmadı — Breeze kurulu değil]`. Önerilen adlar
hiçbir temada çözülmüyor → SNI ikonu, bildirim ikonu ve
`osdService.showText(ikon, …)` **üç yerde de boş çıkar.**

**Çözüm — iki katmanlı:**

```rust
// gu-core/src/masaustu/ikon.rs

/// Mantıksal ikon. Dize ASLA doğrudan kullanılmaz.
#[derive(Clone, Copy, Debug)]
pub enum Ikon { Sessiz, Dengeli, Performans, Fan, Uyari, Uygulama }

impl Ikon {
    /// Öncelik sırası: kendi ikonumuz → masaüstünün ikonu → genel yedek.
    /// Çağıran ilk ÇÖZÜLEBİLEN adı kullanır (GTK: IconTheme::has_icon,
    /// ksni: Icon::Name listesi, D-Bus: ilk ad).
    pub fn adaylar(&self, m: Masaustu) -> &'static [&'static str] {
        match (self, m) {
            (Ikon::Sessiz, Masaustu::Gnome) => &[
                "dev.gu606ax.Gu-sessiz-symbolic",
                "power-profile-power-saver-symbolic",   // [ÖLÇÜM] Adwaita'da VAR
                "battery-symbolic",
            ],
            (Ikon::Sessiz, Masaustu::Kde) => &[
                "dev.gu606ax.Gu-sessiz",
                "battery-profile-powersave",            // [KAYNAK] Breeze
                "battery",
            ],
            (Ikon::Dengeli, Masaustu::Gnome) => &[
                "dev.gu606ax.Gu-dengeli-symbolic",
                "power-profile-balanced-symbolic", "battery-symbolic"],
            (Ikon::Dengeli, Masaustu::Kde) => &[
                "dev.gu606ax.Gu-dengeli", "speedometer", "battery"],
            (Ikon::Performans, Masaustu::Gnome) => &[
                "dev.gu606ax.Gu-performans-symbolic",
                "power-profile-performance-symbolic", "battery-symbolic"],
            (Ikon::Performans, Masaustu::Kde) => &[
                "dev.gu606ax.Gu-performans", "battery-profile-performance", "battery"],
            // Fan / Uyari / Uygulama benzer
            _ => &["dev.gu606ax.Gu"],
        }
    }
}
```

**Ve kendi ikonlarımızı kur** (`paket/ikonlar/hicolor/symbolic/status/` →
`/usr/share/icons/hicolor/…`). `dev.gu606ax.Gu-*` adları her temada çözülür ve
adaptörü tamamen atlatır. Masaüstüne özel adlar yalnızca **yerel görünüm**
tercihi olarak ikinci sırada dener.

⚠️ **İstisna — `powerProfileChanged(s)`:** bu çağrı ikon adı **almıyor**, KDE
kendi ikonunu ve kendi çevirisini kullanıyor. Yani KDE'de profil OSD'si için
ikon sorunu **hiç yok**. Sorun yalnız `showText(ikon, metin)`, SNI ve bildirim
için geçerli.

### 2.8 Python (GUI) tarafı — protokoller

GUI **hiçbir masaüstü API'sini kendisi çağırmaz**. Yalnız üç şey doğrudan:
(a) `org.gu606ax.Oturum` ve `org.gu606ax.Gud` proxy'leri, (b) renk şeması
portali, (c) GTK'nın kendi ikon teması.

```python
# gu_gui/masaustu.py
from gi.repository import Gio, GLib

def renk_semasi() -> int:
    """0 = tercih yok, 1 = koyu, 2 = açık.
    İKİ MASAÜSTÜNDE DE AYNI YOL. gsettings KULLANMA — Plasma'da yok.
    [ÖLÇÜM 2026-08-01, bu makine]: v v u 1"""
    p = Gio.DBusProxy.new_for_bus_sync(
        Gio.BusType.SESSION, Gio.DBusProxyFlags.NONE, None,
        "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings", None)
    v = p.call_sync("Read",
        GLib.Variant("(ss)", ("org.freedesktop.appearance", "color-scheme")),
        Gio.DBusCallFlags.NONE, -1, None)
    return v.unpack()[0]   # iç içe variant açılır
    # Değişimi izlemek için: "SettingChanged" sinyaline abone ol.
```

`ShortcutBackend`'in Python karşılığı (11 §F.2'deki ABC) **yazılmayacak** —
kısayol tamamen ajanda. GUI yalnız `org.gu606ax.Oturum`'un
`KisayolDurumu a{s(ss)}` property'sini okuyup gösterir ve
`KisayolKur()` / `KisayolYapilandir()` metotlarını çağırır.

---

## 3. Masaüstü tespiti ve yetenek probe'u

### 3.1 Tek kural

> **`XDG_CURRENT_DESKTOP` ile karar VERİLMEZ.** Yalnızca günlüğe yazılır.

Gerekçeler (11 §F.1'den, dört belgede tutarlı):
- Değer çok biçimli ve `:` ile ayrılmış olabilir (`"ubuntu:GNOME"`,
  `"GNOME-Classic:GNOME"`).
- Kullanıcı GNOME oturumunda KDE uygulaması çalıştırabilir.
- `xdg-desktop-portal`'ın hangi backend'i seçtiği `*-portals.conf` ile **ayrıca**
  yapılandırılabilir — ortam değişkeni ile portal backend'i **aynı şey değil**.
- `gud` bir **sistem** servisidir; ortamında `XDG_CURRENT_DESKTOP` **hiç yoktur**.

### 3.2 Probe tablosu — tam komutlar

Hepsi bu makinede bugün çalıştırıldı `[ÖLÇÜM 2026-08-01]`:

| ne soruyoruz | komut | bu makinede |
|---|---|---|
| Portal kısayolu var mı / hangi sürüm | `busctl --user get-property org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts version` | **`u 1`** (GNOME 50 · Plasma 6.5+ → `u 2`) |
| KDE oturumu mu | `busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus NameHasOwner s "org.kde.Solid.PowerManagement"` | `b false` |
| GNOME Shell var mı | … `NameHasOwner s "org.gnome.Shell"` | `b true` |
| KDE OSD var mı | … `NameHasOwner s "org.kde.plasmashell"` | `b false` |
| Ekran arka ucu | … `NameHasOwner s "org.gnome.Mutter.DisplayConfig"` / `"org.kde.KWin"` | mutter |
| SNI barındırıcı var mı | … `NameHasOwner s "org.kde.StatusNotifierWatcher"` | **`b true`** (uzantı) |
| Bildirim sunucusu | `busctl --user call … org.freedesktop.Notifications … GetServerInformation` | `"gnome-shell" "GNOME" "50.3" "1.2"` |
| KDE ekran aracı | `which kscreen-doctor kscreenctl` | yok |

### 3.3 Probe kodu

```rust
// gu-core/src/masaustu/mod.rs

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Masaustu { Gnome, Kde, Bilinmiyor }

#[derive(Clone, Debug)]
pub struct MasaustuYetenekleri {
    pub masaustu: Masaustu,          // yalnız İKON SETİ ve GÜNLÜK için
    pub portal_kisayol_surumu: Option<u32>,   // None | 1 | >=2
    pub gsettings_media_keys: bool,
    pub kde_osd: bool,               // org.kde.plasmashell
    pub sni_watcher: bool,           // org.kde.StatusNotifierWatcher
    pub ekran_arka_uc: Option<&'static str>,
    pub bildirim_sunucusu: Option<(String, String)>,  // (name, version)
    /// Yalnız GÜNLÜK. Karar verme.
    pub xdg_current_desktop: Option<String>,
}

pub fn probe(session: &zbus::Connection) -> MasaustuYetenekleri {
    let ad = |n: &str| dbus_adi_var(session, n);

    // 1) Masaüstü kimliği — İKİ bağımsız işaretle, ikisi de bus adı
    let masaustu = if ad("org.kde.Solid.PowerManagement") || ad("org.kde.KWin") {
        Masaustu::Kde
    } else if ad("org.gnome.Shell") || ad("org.gnome.Mutter.DisplayConfig") {
        Masaustu::Gnome
    } else { Masaustu::Bilinmiyor };

    // 2) YETENEK — "kim olduğunu" değil "ne var" sor
    MasaustuYetenekleri {
        masaustu,
        portal_kisayol_surumu: portal_surumu(session, "GlobalShortcuts"),
        gsettings_media_keys: sema_var("org.gnome.settings-daemon.plugins.media-keys"),
        kde_osd:     ad("org.kde.plasmashell"),
        sni_watcher: ad("org.kde.StatusNotifierWatcher"),
        ekran_arka_uc: if ad("org.gnome.Mutter.DisplayConfig") { Some("gnome-mutter") }
                       else if ad("org.kde.KWin") { Some("kde-kscreen-doctor") }
                       else { None },
        bildirim_sunucusu: fdo_server_info(session).ok(),
        xdg_current_desktop: std::env::var("XDG_CURRENT_DESKTOP").ok(),
    }
}
```

### 3.4 Arka uç seçim kuralları — "özellik varsa kullan, yoksa sessizce gizle"

```
KISAYOL:
  masaustu == Gnome  &&  gsettings_media_keys        -> GnomeNativeBackend
  portal_kisayol_surumu >= 1                         -> XdgPortalBackend
  yoksa                                              -> devre dışı, GUI'de
                                                        "bu masaüstünde
                                                         desteklenmiyor" + neden

EKRAN:
  ekran_arka_uc == Some("gnome-mutter")              -> MutterEkran
  ekran_arka_uc == Some("kde-kscreen-doctor")
     && which("kscreen-doctor"|"kscreenctl")         -> KScreenEkran
  ekran_arka_uc == Some("kde-...") && araç yok       -> Hata::AracYok
                                                        (kullanıcıya paket adı)
  None                                               -> Hz özelliği GİZLENİR

GERİ BİLDİRİM:
  kde_osd && yapilandirma.kde_osd_acik               -> KdeOsdFeedback
  bildirim_sunucusu.is_some()                        -> FdoNotifyFeedback
  yoksa                                              -> NullFeedback (yalnız log)

TEPSİ:
  yapilandirma.tepsi_acik && sni_watcher             -> ksni spawn
  yapilandirma.tepsi_acik && !sni_watcher            -> spawn DENENMEZ,
                                                        GUI'de tek satır kurulum
                                                        önerisi (pacman komutu)
  varsayılan                                         -> KAPALI
```

**"Sessizce gizle" ilkesi:** desteklenmeyen bir özellik **hata vermez, düğme
göstermez**. Tek istisna kullanıcı o özelliği açıkça istediğinde (ör. tepsi
anahtarını açtığında) — o zaman **neden çalışmadığı** + tek satır çözüm
gösterilir. Bu, r2'nin "sessiz otomasyon yapma" ilkesinin görünürlük tarafı.

### 3.5 Dinamik yeniden seçim

`org.kde.plasmashell` ve `org.freedesktop.Notifications` için
**`NameOwnerChanged` sinyaline abone ol** ve sahiplik değişince arka ucu
yeniden seç. Sebep (13 §5.2): `gud`/ajan plasmashell'den **önce** başlarsa
arka uç yanlış seçilir ve OSD hiç kullanılmaz. KDE'nin SNI watcher'ı `kded6`'da
**phase 1** olduğu için o sorun değil — yalnız OSD ve bildirim için geçerli.

`org.gnome.Mutter.DisplayConfig` / `org.kde.KWin` için de aynısı gerekli
(compositor yeniden başlayabilir), ama orada ek bir şey var: GNOME'da
`MonitorsChanged` dinlenip **geçici 60 Hz yeniden uygulanmalı**
(suspend/resume/hotplug'da `monitors.xml`'deki 240 Hz geri geliyor).

---

## 4. Kör kod politikası

### 4.1 Risk sınıflandırması — alt sistem başına

| alt sistem | KDE'ye özel satır | bugün test edilebilir mi | kör risk |
|---|---|---|---|
| Güç profili (ppd) | **0** | ✅ tamamen (busctl) | **YOK** |
| Tepsi (`ksni`) | **0** | ✅ **watcher bu makinede sahipli** `[ÖLÇÜM]` | **YOK** |
| Bildirim (FDO) | 0 (yalnız hint'ler) | ✅ GNOME'da | **DÜŞÜK** — KDE'ye özel davranışlar (ExcessNotificationGeneration, expire_timeout) yalnız *ek*, kırmaz |
| Kısayol — portal | 0 | ✅ **GNOME'da, `version = 1`** `[ÖLÇÜM]` | **DÜŞÜK** — yalnız `configure()` (v2) yolu kör |
| Kısayol — kglobalaccel | ~200 | ❌ | 🔴 **YÜKSEK → YAZILMAYACAK** |
| Ekran — JSON ayrıştırıcı | ~80 | ✅ **sabit fixture ile** | **YOK** |
| Ekran — komut çalıştırma | ~40 | ❌ | 🟡 **ORTA ama gürültülü** — geri okuma yanlış modu gösterir, sessizce geçmez |
| OSD — `osdService` | ~20 | ❌ | 🟡 **ORTA ve SESSİZ** — `[OSD] Enabled=false` çağrıyı yutuyor |

### 4.2 Karar

> **Kör kod bütçesi: ~75 satır.** Kabul ediliyor.

**Şimdi yazılacaklar:**

1. **Üç trait'in tamamı** (`Ekran`, `Feedback`, `ShortcutBackend`) + probe
   katmanı. Soyutlamayı sonraya bırakmanın gerekçesi yok: KDE arka uçlarının
   **şekli** artık tahmin değil, dört belge KDE kaynak kodunu okudu.
   *"KDE gerçeğini bilmeden soyutlamıyoruz; biliyoruz, yalnızca
   çalıştırmadık."*
2. `MutterEkran` — tam.
3. `KScreenEkran::json_ayristir()` — **tam ve birim testli** (sabit fixture).
   Komut çalıştırma `todo!()` **değil**, yazılır ama `dogrulanmis() = false`.
4. `FdoNotifyFeedback` — tam, GNOME'da test edilir.
5. `KdeOsdFeedback` — yazılır, **yapılandırmayla varsayılan KAPALI**
   (`[geribildirim] kde_osd = false`). Açılması için Plasma oturumunda insan
   gözüyle doğrulama şartı.
6. `GnomeNativeBackend` + `XdgPortalBackend` — ikisi de tam, ikisi de GNOME'da
   test edilir.
7. `ksni` tepsi — **kör değil**, bugün yazılıp test edilir.
8. `IkonSeti` — tam; Adwaita tarafı ölçüldü, Breeze tarafı yedek zincirinin
   ikinci halkası (çözülmezse kendi ikonumuz devrede).

**Yazılmayacaklar:**

- `KdeNativeBackend` (kglobalaccel) — Plasma 6.5+ alt sınırı ilan edildi.
- `Kalicilik` taklidi (KDE'de geçici mod uydurmak) — `geri_al()` ile açık yapıldı.
- KDE'ye özel güç profili kodu — gerekmiyor.
- KDE'ye özel tepsi kodu — gerekmiyor.

### 4.3 İşaretleme mekanizması — üç katman

**(a) Kod içi.** Her arka uçta `fn dogrulanmis(&self) -> bool` ve dosya
başında zorunlu blok:

```rust
//! ⚠️ KÖR KOD — 2026-08-01 itibarıyla HİÇBİR Plasma oturumunda çalıştırılmadı.
//! Dayanak: arastirma/12-capraz-ekran.md §2.3, §2.6 (kaynak kodu okundu).
//! Doğrulanmamış varsayımlar:
//!   1. `kscreen-doctor output.eDP-1.mode.<N>` sayısal id kabul ediyor
//!   2. Mod değişimi HDR/VRR'a dokunmuyor (delta protokolü) [ÇIKARIM]
//!   3. Uygulama hatasında çıkış kodu 0 (stdout'ta "applying config failed!")
//! Doğrulandığında: bu blok silinir, `dogrulanmis()` true olur,
//! ve `testler/kde-dogrulama.md`'ye tarihli sonuç yazılır.
#![doc = "durum: DOGRULANMADI"]
```

**(b) Çalışma zamanı.** `gu doctor` ve `gu ekran durum` **açıkça yazar**:

```
Ekran arka ucu : kde-kscreen-doctor   ⚠️ HİÇ TEST EDİLMEDİ
Geri bildirim  : kde-osd              ⚠️ görünürlük doğrulanamaz
Kısayol        : xdg-portal (v2)      ✔ (configure() yolu test edilmedi)
```

**(c) Depo.** `testler/kde-dogrulama.md` — her kör varsayım bir satır, üç
sütun: *varsayım · nasıl doğrulanır · sonuç (tarih)*. Plasma oturumu açıldığında
bu dosya baştan sona koşulur. Dosya boşken bile **var olmalı**; kör kod ekleyen
her commit oraya bir satır ekler.

### 4.4 Bugün GNOME'da kapatılabilecek açık sorular

Bunlar Plasma gerektirmiyor, **Faz 1–2 sırasında yapılacak**:

| # | soru | yöntem | süre |
|---|---|---|---|
| J.10 | ROG tuşu `XF86Launch1` mi `XF86Launch3` mü | `xkbcli interactive-wayland` `[ÖLÇÜM: /usr/bin/xkbcli kurulu]`, tuşa bas | 2 dk |
| J.3 | Portal `app_id` `.desktop` + menüden başlatınca otomatik çözülüyor mu | `.desktop` kur, menüden başlat, `CreateSession` çağır. `[ÖLÇÜM]` bu makinede scope biçimi `app-gnome-<AppID>-<PID>.scope` — yani mekanizma çalışıyor | 30 dk |
| — | ppd `Profiles` sırası/uzunluğu/`Driver` | `busctl --system get-property … Profiles` | 1 dk |
| — | SNI: `ksni` gerçekten görünüyor mu | watcher sahipli `[ÖLÇÜM]`, `ksni` spawn et | 1 saat |
| — | `x-kde-user-action-feedback` `b` varyantı gönderimi | zbus ile gönder, GNOME'un yok saydığını doğrula | 15 dk |
| — | Portal `bind()` + `Activated` akışı uçtan uca | GNOME 50, version=1 | 2 saat |
| J.2 | Qt `XF86LaunchN → Key_LaunchN` 1:1 mi | **KAPANDI** — `qxkbcommon.cpp` KeyTbl `[KAYNAK]` + PyQt6 `[ÖLÇÜM]` | — |

**Plasma gerektiren, otomatikleştirilemeyen üç şey** (hepsi göz teması istiyor):
`osdService.showText`'in gerçekten ekrana bir şey çizmesi ·
`kscreen-doctor`'ın mod değişiminde HDR/VRR'ı koruması ·
`Meta+B` / slider davranışı.

---

## 5. Plasma kurulum kararı

### 5.1 Karar

> **ŞİMDİ KURULMASIN.** Tetikleyici: `KScreenEkran` komut yolu + `KdeOsdFeedback`
> yazıldıktan **sonra**, yani **Faz 2'nin sonunda**. Kurulduğunda `plasma-meta`
> **değil** minimal küme, ve **ayrı `kdetest` kullanıcısıyla**.

**Şimdi kurmama gerekçesi:** kurulduğunda test edilecek bir şey yok. §4.4'teki
altı ölçüm Plasma gerektirmiyor ve önce onlar bitmeli. Ayrıca kurulum
`~/.config`'i kirletme riski taşıyor ve bu risk **geri alınamaz** (§5.3).

**Alternatif — VM.** `kglobalaccel` marshalling'i, `kscreen-doctor` JSON'u ve
`osdService` davranışı bir QEMU sanal makinesinde tamamen ölçülebilir. Metale
kurulması gereken tek şey **ROG tuşunun KWin'den geçip geçmediği (J.1)** — ve
onun keysym tarafı bugün GNOME'da `xkbcli` ile, Qt eşlemesi tarafı ise kaynak
koddan zaten kapandı (§2.4). **VM seçilirse metal riski sıfır olur.**

### 5.2 Kurulum komutları

```fish
# 0) EMNİYET AĞI  (snapper + limine-snapper-sync bu makinede kurulu)
sudo snapper -c root create -d "plasma-oncesi"
pacman -Qq  | sort > ~/plasma-oncesi-tum.txt
pacman -Qqe | sort > ~/plasma-oncesi-explicit.txt

# 1) MİNİMAL KURULUM — 137 paket / 196,6 MiB  [ÖLÇÜM 2026-08-01, --print ile]
sudo pacman -S --needed plasma-desktop kscreen kglobalacceld \
     xdg-desktop-portal-kde plasma-pa plasma-nm breeze
```

`plasma-desktop` zaten `plasma-workspace` + `kwin` + `powerdevil` +
`systemsettings` + `polkit-kde-agent` + `kded` çekiyor `[ÖLÇÜM: pacman -Si]`.
Bu kümede **drkonqi, discover, plasma-login-manager, print-manager,
plasma-welcome, krdp, kwallet-pam, spectacle HİÇBİRİ YOK** `[ÖLÇÜM: dry-run
paket listesi tarandı]`.

**`plasma-meta` neden değil** (212 paket / 462 MiB) — üç somut yan etki:

- 🔴 **`drkonqi` sistem genelinde coredump işlemeyi değiştirir.**
  `/usr/lib/systemd/system/systemd-coredump@.service.wants/drkonqi-coredump-processor@.service`
  bir **`.wants` sembolik bağı** — `systemctl enable` gerekmez, paket kurulur
  kurulmaz etkin olur ve **GNOME oturumundaki çökmeleri de etkiler**.
  `gud`/GUI geliştirirken çökme davranışın değişir.
- 🟡 `plasma-login-manager` → `plasmalogin.service` + PAM dosyaları. Arch
  paketleri servis enable etmez, GDM kalır. **Sakın `systemctl enable
  plasmalogin` yazma.**
- 🟡 `discover`, `print-manager`, `plasma-welcome`, `spectacle` → mimetype /
  varsayılan-uygulama / menü kirlenmesi.

### 5.3 🔴 En önemli adım: ayrı test kullanıcısı

```fish
sudo useradd -m -G wheel -s /usr/bin/fish kdetest
sudo passwd kdetest
# GDM -> "Kullanıcı değiştir" -> kdetest -> dişli ikonu -> "Plasma (Wayland)"
# TÜM KDE ölçümleri bu kullanıcıyla. Ana hesabını Plasma'ya HİÇ sokma.
```

**Neden zorunlu** `[ÖLÇÜM]`: `/` = `@` subvolume, **`/home` = `@home`
subvolume**, ve `/etc/snapper/configs/` içinde **yalnız `root`** var. Yani
**snapper snapshot'ı `~/.config`'i KORUMAZ.** Plasma'ya ana kullanıcıyla bir
kez girersen `kdeglobals`, `kwinrc`, `kwinoutputconfig.json`,
`kglobalshortcutsrc`, `plasma*rc`, `powermanagementprofilesrc` oluşur ve
GNOME'daki Qt uygulamalarının görünümünü de etkileyebilir. `userdel -r` ile
`kdetest`'in ev dizini temiz siliniyor.

### 5.4 Kurulumdan sonra, Plasma'ya girmeden önce doğrula

```fish
systemctl is-enabled display-manager          # gdm.service olmalı
systemctl is-enabled plasmalogin              # disabled/not-found olmalı
ls /usr/lib/systemd/system/systemd-coredump@.service.wants/ 2>/dev/null  # BOŞ
ls /usr/share/wayland-sessions/               # gnome.desktop + plasma.desktop
cat /usr/share/xdg-desktop-portal/gnome-portals.conf   # DEĞİŞMEMİŞ olmalı
grep -L "OnlyShowIn=KDE" /etc/xdg/autostart/*.desktop  # GNOME'a sızacak autostart'lar
```

**Portal çakışması — YOK, ve gerekçesi ölçülü** `[ÖLÇÜM]`:

```
/usr/share/xdg-desktop-portal/gnome-portals.conf:
  [preferred]
  default=gnome;gtk;
/usr/share/xdg-desktop-portal/portals/gnome.portal:  UseIn=gnome
```

`xdg-desktop-portal` önce `XDG_CURRENT_DESKTOP`'taki her ad için
`<masaüstü>-portals.conf` arıyor. GNOME oturumunda `gnome-portals.conf`
bulunuyor ve `default=gnome;gtk;` kde arka ucunu **hiçbir zaman** seçmiyor.
**GNOME tarafı korunuyor.**

⚠️ **Ters yönde bir zayıflık:** Arch'ın `xdg-desktop-portal-kde 6.7.3-1` paketi
`/usr/share/xdg-desktop-portal/` altına **yalnız `portals/kde.portal`** koyuyor;
**`kde-portals.conf` YOK**. Plasma oturumunda seçim eski `UseIn=KDE`
mekanizmasına düşüyor. Çalışır ama kırılgan; Plasma'da portal beklenmedik
davranırsa **ilk bakılacak yer burası**. Gerekirse:

```fish
mkdir -p ~/.config/xdg-desktop-portal
printf '[preferred]\ndefault=kde\n' > ~/.config/xdg-desktop-portal/kde-portals.conf
```

### 5.5 Geri alma

```fish
# a) Paketler
sudo pacman -Rns plasma-desktop kscreen kglobalacceld \
     xdg-desktop-portal-kde plasma-pa plasma-nm breeze
sudo pacman -Rns (pacman -Qtdq)      # yetim süprümü; çıktı boşalana kadar TEKRARLA

# b) Kalan artık kontrolü
comm -13 ~/plasma-oncesi-tum.txt (pacman -Qq | sort | psub)

# c) Test kullanıcısı + ev dizini
sudo userdel -r kdetest

# d) NİHAİ kaçış (yalnız / için — /home DAHİL DEĞİL)
sudo snapper -c root list
sudo snapper -c root undochange <onceki>..<sonraki>
#   ya da limine önyükleyicisinden "plasma-oncesi" snapshot'ına boot et
```

### 5.6 Kurulunca ilk oturumda koşulacak liste

`testler/kde-dogrulama.md`'nin ilk sürümü (kdetest oturumunda, tek seferde):

1. `xkbcli interactive-wayland` → ROG tuşu → keysym; **Sistem Ayarları'nda
   görünen metin `"Launch (1)"` mi** (J.1).
2. `kscreen-doctor -j` ham çıktısını **dosyaya kaydet** → `KScreenEkran`
   birim testinin gerçek fixture'ı olur.
3. `kscreen-doctor output.eDP-1.mode.<N>` sayısal id ile 60 Hz → `-j` ile
   `hdr`/`wcg`/`vrrPolicy` **değişmedi mi**.
4. Başarısız bir mod uygula → çıkış kodu gerçekten 0 mı, stdout'ta
   `applying config failed!` var mı.
5. `gdbus call --session --dest org.kde.plasmashell --object-path
   /org/kde/osdService --method org.kde.osdService.showText "battery" "gu test"`
   → **ekranda bir şey çıkıyor mu** (göz).
6. `…powerProfileChanged "performance"` → KDE'nin kendi OSD'si çıkıyor mu.
7. `~/.config/plasmashellrc` `[OSD] Enabled` varsayılanı gerçekten `true` mu.
8. Portal `version` → `u 2` mi; `ConfigureShortcuts` çalışıyor mu.
9. `busctl --user get-property org.kde.KGlobalAccel …` ile **var olan bir
   kısayolun** `shortcutKeys` yapısını oku → `(ai)` gerçek biçimi (J.5).
   *(`KdeNativeBackend` yazılmasa bile bu bilgi belgeye geçmeli.)*
10. `powermanagementprofilesrc` gerçek grup adları (`gu doctor` 7. kontrolü).
11. `charge_control_end_threshold` KDE kurulunca kaç yazıcı, boot'ta ne oluyor.

---

## 6. `00-STRATEJI.md` (r2) — değişecek maddelerin tam listesi

Aşağıdaki liste **doğrudan uygulanacak**. Satır numaraları 2026-08-01
tarihli r2'ye göredir.

---

### 6.1 · §K4 (satır 194–202) — kilitlenen karar

**ESKİ:**
> **K4 · Hedef masaüstü: GNOME **ve** KDE Plasma.** … ayrı bir araştırma
> turuyla yeniden yazılacak; sonuçlar `arastirma/10..14`.
> ⚠️ **KDE bu makinede kurulu değil** … Yazılacak KDE arka ucu test edilemez —
> "kör kod" politikası §K4 ekinde belirlenecek.

**YENİ:**
> **K4 · Hedef masaüstü: GNOME **ve** KDE Plasma 6.5+.** Araştırma tamamlandı
> (`arastirma/10..14`, ~9 700 satır). Tasarım `arastirma/14-masaustu-adaptoru.md`.
> **Dört sonuç:**
> 1. **Adaptör tek katman değil, dört boyut.** Güç profilinde adaptör
>    **gerekmiyor** (iki masaüstü aynı ppd system-bus yüzeyini okuyor);
>    tepside tek `impl` yetiyor (`ksni`); ekranda iki gerçek arka uç şart;
>    geri bildirimde iki arka uç, ikincisi opsiyonel.
> 2. **KDE'ye özel kısayol kodu YAZILMAYACAK.** XDG GlobalShortcuts portalı
>    iki masaüstünde de çalışıyor ve **GNOME'da bugün test edilebiliyor**
>    (`version = 1` [ÖLÇÜM]). **Alt sınır: Plasma 6.5+** (6.0–6.4 kısmi,
>    <6.0 portal kısayolu kurmuyor).
> 3. **Kör kod bütçesi ~75 satır**: `kscreen-doctor` komut çalıştırma (~40),
>    `org.kde.osdService` çağrısı (~20), portal `configure()` v2 yolu (~15).
>    Her biri `dogrulanmis() = false` ile işaretlenir; `gu doctor` bunu
>    kullanıcıya **açıkça yazar**; `testler/kde-dogrulama.md` her kör
>    varsayımı satır satır tutar.
> 4. **Plasma Faz 2 sonuna kadar kurulmayacak**; kurulduğunda `plasma-meta`
>    değil 7 paketlik minimal küme (137 paket / 196,6 MiB [ÖLÇÜM]) ve
>    **ayrı `kdetest` kullanıcısıyla** — `/home` ayrı subvolume ve snapper'ın
>    yalnız `root` yapılandırması var [ÖLÇÜM], yani `~/.config` kirlenmesi
>    geri alınamaz. Ayrıntı: `14-masaustu-adaptoru.md` §5.

---

### 6.2 · §2 "Hedef değil" (satır 266–270) — bir madde ekle

**EKLE:**
> - GNOME ve KDE dışındaki masaüstleri (Hyprland, Sway, XFCE). Kod bunları
>   **engellemez** — portal ve FDO bildirimi orada da çalışabilir — ama
>   test edilmez ve `Ekran` arka ucu yoktur (`wlr-output-management`'ı ne
>   mutter ne KWin destekliyor). Desteklenmeyen masaüstünde ilgili özellikler
>   **sessizce gizlenir**, hata verilmez.

---

### 6.3 · §4 Ç6 (satır 347) — tepsi kararı

**ESKİ:**
> | Ç6 | **Tepsi ikonu** r1 Faz 2'de var | **Kaldırıldı** (üç öneri de aynı fikirde) | GNOME'un resmî `status-icons` uzantısı yalnız XEmbed (X11); çalışan şey üçüncü parti `appindicatorsupport`; libayatana GTK3 → GTK4 uygulamasına ikinci toolkit |

**YENİ:**
> | Ç6 | **Tepsi ikonu** r1 Faz 2'de var | **KOŞULLU KABUL:** `gud` içinde `ksni` 0.3.6, yapılandırmayla açılır, **varsayılan KAPALI**, asla birincil arayüz değil | Eski gerekçenin **yalnız Python/GTK4 yolu** için geçerli olduğu görüldü: `libayatana-appindicator` gerçekten GTK3 çekiyor ve GTK4'te `Gtk.Menu` yok. Ama `ksni` (zbus 5, **GTK yok**) `gud` içinde çalışıyor ve **iki masaüstünü de tek `impl Tray` ile karşılıyor**. `[ÖLÇÜM 2026-08-01]` `org.kde.StatusNotifierWatcher` bu makinede **sahipli** → SNI kodu GNOME'da bugün test edilebiliyor. KDE'de SNI `kded6` modülü (phase 1, her zaman açık). Tespit: watcher bus adı. Ayrıntı: `13` §6.2, `14` §2.6 |

---

### 6.4 · §5.2 ödünç alınacaklar tablosu (satır 371) — `notify-rust` gerekçesi + iki yeni satır

**ESKİ:**
> | **`notify-rust` 4.18** | AL | `org.gnome.Shell.ShowOSD` üç isimlik allow-list ile kapalı; `libmutter-18`'de layer-shell yok |

**YENİ (üç satır):**
> | **`notify-rust` 4.18** | AL | **GNOME'da tek yol** (`ShowOSD` üç isimlik `DBusSenderChecker` ile kapalı `[ÖLÇÜM: "Call failed: Access denied"]`; `libmutter-18`'de layer-shell yok). **KDE'de `org.kde.osdService.showText` TERCİH EDİLİR** — korumasız (`registerObject(… ExportAllSlots \| ExportAllSignals)`, polkit yok), ekran ortası, birikmez, bildirim filtresinden hiç geçmez. ⚠️ `x-kde-user-action-feedback` hint'i **gerçek `b` varyantı** olarak gönderilmeli → `zbus` ile elle, `Hint::Custom` (string) ile değil |
> | **`ksni` 0.3.6** | AL (koşullu) | Tepsi ikonu için tek yol; **zbus 5, GTK bağımlılığı YOK**, `gud`'un zaten taşıdığı ağırlık. `watcher_offline(reason) -> true` ile GNOME'da uzantı yoksa sessizce vazgeçer. `assume_sni_available = false` kalmalı |
> | **`ashpd` 0.13.13** | AL (Faz 2+) | XDG GlobalShortcuts portalı — **iki masaüstünde de aynı kod**. ⚠️ `is_valid_app_id`: en az iki segment, segment rakamla başlayamaz. app_id = `dev.gu606ax.Gu` |

---

### 6.5 · §6.1 sahiplik tablosu (satır 394–403) — iki satır düzelt, iki satır ekle

**ESKİ (iki satır):**
> | ekran Hz | hiç kimse | **`gu`/GUI (oturum)** | oturum | oturum |
> | tuşlar | hiç kimse | **gsettings + `gu`** | + portal | + portal |

**YENİ (dört satır):**
> | ekran Hz | hiç kimse | **`gu ajan` (oturum, `Ekran` trait)** | ajan | ajan |
> | tuşlar | hiç kimse | **GNOME: gsettings · KDE: portal** (ikisi de `gu ajan`'da) | ajan | ajan |
> | bildirim / OSD | hiç kimse | **`gu ajan` (`Feedback` trait)** | ajan | ajan |
> | tepsi (SNI) | hiç kimse | — (kapalı) | **gud (`ksni`, varsayılan kapalı)** | gud |

**EKLE (tablonun altına):**
> ⚠️ **`gud` oturum veri yoluna erişemez.** Ekran, kısayol, portal ve OSD
> alanlarının hiçbiri `gud`'da olamaz — `DBUS_SESSION_BUS_ADDRESS`,
> `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR` yok ve `kscreen-doctor` root için
> tanımsız. Bu bir tercih değil, yapısal sınır (`12` §4.3).
> Tepsi (SNI) istisnadır: `ksni` `org.kde.StatusNotifierWatcher`'ı **kendi**
> oturum bağlantısıyla bulur — bu yüzden `gud`'un tepsi taşıması için
> oturum bus'ına erişmesi gerekir; **eğer erişemiyorsa tepsi de ajana taşınır**
> (Faz 3'te karar verilir, `[AÇIK]`).

---

### 6.6 · §8.2 değişmez kurallar (satır 536–562) — üç yeni kural

**EKLE:**
> 11. 🆕 **Masaüstü tespiti `XDG_CURRENT_DESKTOP` ile YAPILMAZ — D-Bus adı
>     yoklamasıyla yapılır.** KDE: `org.kde.Solid.PowerManagement` /
>     `org.kde.KWin`; GNOME: `org.gnome.Shell` /
>     `org.gnome.Mutter.DisplayConfig`; OSD: `org.kde.plasmashell`;
>     SNI: `org.kde.StatusNotifierWatcher`. Ortam değişkeni yalnız **günlüğe**
>     yazılır. Gerekçe: değer çok biçimli (`"ubuntu:GNOME"`), kullanıcı
>     karışık uygulama çalıştırabilir, portal seçimi `*-portals.conf` ile
>     ayrıca yapılandırılabilir, ve **`gud`'un ortamında hiç yoktur**.
>     Ayrıca `org.kde.plasmashell` ve `org.freedesktop.Notifications` için
>     `NameOwnerChanged` dinlenip arka uç **yeniden seçilir**.
> 12. 🆕 **Kısayol tetikleyicisi olarak yalnız `XF86Launch1..4` istenir.**
>     `_EVDEVK` keysym'leri (`XF86Fn_F5`, `XF86ALSToggle`, …) KDE'de
>     `QXkbCommon::keysymToQtKey` 0 döndürdüğü için **sessizce boş kısayola**
>     dönüşür; ham keycode (`0x9c`) KDE'de ayrıştırılamaz; `CAPS` modifier'ı
>     GNOME'da bozuk hızlandırıcı üretir.
> 13. 🆕 **Tazeleme hızı her yerde mHz (`u32`) tutulur**; mod kimlikleri
>     (GNOME dize, KDE **istemci tarafında** `static uint id = 1` ile üretilen
>     sayı) arka uç sınırını **geçmez** ve kalıcı yapılandırmaya **yazılmaz** —
>     `(genişlik, yükseklik, mHz)` üçlüsü saklanır.

---

### 6.7 · §9 D-Bus arayüzü (satır 608–628) — ekran satırı ayrılıyor

**ESKİ (satır 627):**
> ```
> org.gu606ax.Ekran       method   HzUygula(u)              (oturum tarafında)
> ```

**YENİ:** bu satır `org.gu606ax.Gud` bloğundan **ÇIKARILIR**; blok bittikten
sonra yeni bir bölüm eklenir:

> ### Oturum tarafı — ayrı süreç, ayrı veri yolu
>
> `gud` root ve **system** bus'ta; ekran/kısayol/OSD ise oturum veri yolunda
> yaşamak zorunda. İkisi **farklı süreç, farklı ayrıcalık**.
> Ad `org.gu606ax.Oturum` (**session** bus, `/org/gu606ax/Oturum`),
> sahibi `gu ajan` (aynı `gu` ikilisi, `systemd --user` /
> `~/.config/autostart`).
>
> ```
> org.gu606ax.Ekran
>   property  Baglayici          s
>   property  SimdikiHz          u        (mHz)
>   property  ModlarHz           au       (mHz, azalan)
>   property  RenkModu           s        "varsayilan"|"bt2100"|"sdr-native"
>   property  Vrr                s        "kapali"|"acik"|"otomatik"
>   property  ArkaUc             s        "gnome-mutter"|"kde-kscreen-doctor"
>   property  ArkaUcDogrulandi   b
>   method    HzUygula(u hedef_mhz)   → (s sonuc, s ayrinti)
>   method    HzGeriAl()              → (s sonuc, s ayrinti)
>   method    HzDogrula(u hedef_mhz)  → b
>   signal    EkranDegisti(a{sv})
>
> org.gu606ax.Kisayol
>   property  ArkaUc             s        "gnome-native"|"xdg-portal"
>   property  Durum              a{s(ss)} id → (durum, tetikleyici_metni)
>   method    Kur()                   → (s sonuc, s ayrinti)
>   method    Yapilandir()            → (s sonuc, s ayrinti)
>   signal    KisayolTetiklendi(s id, s edge)
>
> org.gu606ax.Masaustu
>   property  Yetenekler         a{sv}    §3.3'teki probe çıktısı
> ```
>
> ⚠️ `HzUygula` imzası `(u) → (s sonuc, s ayrinti)` — §9'un *"yetki gerektiren
> her şey metot olur ve `(s sonuc, s ayrinti)` döner"* kuralı gereği.
> `kscreen-doctor`'ın **yalancı çıkış kodu** tam olarak
> `YazildiEtkiOlculemedi`'nin varlık sebebidir.

---

### 6.8 · §7 depo düzeni (satır 476–492) — yeni yollar

**EKLE (`crates/gu-core/` altına):**
> ```
>     gu-core/src/masaustu/      probe, IkonSeti                       (Faz 1)
>     gu-core/src/ekran/         trait Ekran + mutter.rs + kscreen.rs  (Faz 2)
>     gu-core/src/geribildirim/  trait Feedback + fdo.rs + kde_osd.rs  (Faz 1)
>     gu-core/src/kisayol/       trait ShortcutBackend + portal.rs
>                                + gnome.rs   (kde.rs YOK — §K4-2)      (Faz 1)
>     gu-cli/src/ajan.rs         `gu ajan` — org.gu606ax.Oturum         (Faz 2)
>   paket/dev.gu606ax.Gu.desktop         uygulama girdisi  ← FAZ 1'E ÇEKİLDİ
>   paket/dev.gu606ax.Gu-agent.desktop   autostart girdisi
>   paket/ikonlar/hicolor/               kendi ikonlarımız (§14 §2.7)
>   testler/kde-dogrulama.md             KÖR VARSAYIM DEFTERİ
> ```

---

### 6.9 · Faz 1 — "Bildirim" maddesi (satır 695–697)

**ESKİ:**
> - **Bildirim:** `notify-send`/`notify-rust`, `replaces_id` + `transient` +
>   `urgency=low`. Metin: *"Sessiz — 60 W USB-C, pil %81"*.
>   `replaces_id` olmadan ROG tuşuna üç kez basınca üç bildirim birikir.

**YENİ:**
> - **Bildirim / geri bildirim:** `gu-core::geribildirim::Feedback` trait'i
>   üzerinden. Faz 1'de **yalnız `FdoNotifyFeedback`** (`notify-rust` 4.18) —
>   iki masaüstünde de çalışır, GNOME'da bugün test edilir.
>   `replaces_id` + `transient=true` + `urgency=1` + `expire_timeout=2000`.
>   Metin: *"Sessiz — 60 W USB-C, pil %81"*.
>   Her çağrıda gönderilecek ortak hint kümesi:
>   `desktop-entry="dev.gu606ax.Gu"`, `x-kde-user-action-feedback=<b>true`
>   (KDE'de Rahatsız Etme'yi atlar; GNOME sessizce yok sayar),
>   `x-kde-display-appname="GU606AX"`.
>   ⚠️ Üç davranış farkı koda yazılacak:
>   (a) `expire_timeout` GNOME'da **tamamen yok sayılıyor**
>   (`messageTray.js NOTIFICATION_TIMEOUT = 4000` sabit), KDE'de gerçek süre;
>   (b) KDE 1 sn içinde **birebir aynı** bildirimi
>   `ExcessNotificationGeneration` ile reddediyor ve `replaces_id` bunu
>   **atlatmıyor** → ROG tuşuna hızlı basma senaryosu buraya düşer, hata
>   **yutulacak** (en fazla `debug` log);
>   (c) KDE'de `urgency=2` bildirimi **hiç söndürmüyor** (`setUrgency()`
>   `timeout=0` yapıyor) → profil değişiminde **asla critical kullanma**.
>   `Feedback::show` **`GosterimSonucu` döndürür** — `GorunurlukBilinmiyor`
>   varyantı `gu doctor`'ın "OSD çalışıyor" diye yalan söylemesini engeller.
> - **İkon adları `Ikon` enum'undan çözülür**, dize sabit kodlanmaz.
>   `[ÖLÇÜM 2026-08-01]` Adwaita'da geçerli adlar
>   `power-profile-{power-saver,balanced,performance}-symbolic`;
>   Breeze'de `-symbolic` **eksiz** ve farklı (`battery-profile-powersave`,
>   `speedometer`). Yedek zinciri: kendi ikonumuz → masaüstü ikonu → genel.

---

### 6.10 · Faz 1 — "Kısayol" maddesi (satır 698–700)

**ESKİ:**
> - **Kısayol:** `gsettings` ile iki custom-keybinding: **`XF86Launch1` VE
>   `XF86Launch3`** → `gu profil dongu` … `XF86Launch4` (Fn+F4) Faz 3'te
>   Aura'ya ayrılır.

**YENİ:**
> - **Kısayol:** `gu-core::kisayol::ShortcutBackend` trait'i, **iki uygulama**:
>   - **`GnomeNativeBackend`** (GNOME'da birincil): `gsettings
>     org.gnome.settings-daemon.plugins.media-keys custom-keybindings`.
>     `binding` **tek değer aldığı için** `XF86Launch1` ve `XF86Launch3` için
>     **iki ayrı custom girdi**. ROG tuşunun WMI'den mi HID'den mi geldiği
>     fiziksel olarak doğrulanmadı; ikisini bağlamanın maliyeti bir satır.
>     `XF86Launch4` (Fn+F4) Faz 3'te Aura'ya ayrılır.
>   - **`XdgPortalBackend`** (KDE'de birincil, GNOME'da yedek ve **geliştirme
>     ortamı**): `org.freedesktop.portal.GlobalShortcuts`.
>     `[ÖLÇÜM]` bu makinede `version = 1`, yani **GNOME'da bugün test edilebilir**.
>   - **`KdeNativeBackend` YAZILMAYACAK** (§K4-2). Alt sınır Plasma 6.5+.
>   - Arka uç seçimi **yetenek probe'uyla**, `XDG_CURRENT_DESKTOP` ile değil.
>   - KDE'de **profil-döngü kısayolu KURULMAZ**: PowerDevil zaten `Meta+B` ve
>     `Qt::Key_Battery` sunuyor (KGlobalAccel bileşen `powerdevil`, eylem
>     `powerProfile`). Yalnız ROG tuşu ve Fn+F4 kurulur.
>   - Üç durumlu `Assignment{Missing, Unassigned, Assigned}` **şart**: KDE
>     reddedilen kısayolu **boş tetikleyiciyle kalıcı kaydediyor**, ikili model
>     orada kırılır.
>   - `trigger_description` **parse edilmez, yalnız gösterilir** (iki tarafta
>     da yerelleştirilmiş metin).
> - 🆕 **`dev.gu606ax.Gu.desktop` Faz 3'ten Faz 1'e çekildi**, maliyeti sıfır.
>   Hem portal `app_id` çözümü hem `Registry.Register` hem KDE'nin
>   `KService::serviceByStorageId()` hold çözümü hem bildirimin
>   `desktop-entry` hint'i bu tek dosyaya bağlı.
>   `[ÖLÇÜM 2026-08-01]` bu makinede GNOME'un scope biçimi
>   `app-gnome-<AppID>-<PID>.scope` → otomatik `app_id` çözümü mekanizması
>   çalışıyor. ⚠️ **Terminalden başlatılan süreçte `app_id` boş kalır** ve
>   `xdg-desktop-portal >= 1.21` `CreateSession`'ı *"An app id is required"*
>   ile **reddeder** — geliştirme sırasında en sık görülecek hata.
>   Çözüm: bağlantıdaki **ilk portal çağrısı** `Registry.Register` olsun.

---

### 6.11 · Faz 1 — bitiş kriteri (satır 707–710)

**EKLE (mevcut kriterlerin sonuna):**
> - `gu doctor` §14 §2.5'teki **yedi ppd kontrolünü** çalıştırıyor ve
>   `Profiles` sırası/uzunluğu/`Driver` alanını raporluyor (KDE kurulu
>   olmadan, bugün ölçülebilir).
> - `gu doctor` hangi masaüstü arka uçlarını seçtiğini ve her birinin
>   **doğrulanmış olup olmadığını** yazıyor.
> - Kısayol arka ucu `XDG_CURRENT_DESKTOP` okumadan seçiliyor
>   (kod incelemesi kriteri).

---

### 6.12 · Faz 1 "Kalan iş" notu (satır 736–739)

**ESKİ:**
> **Kalan iş (KDE araştırması bekliyor):** kısayol bağlaması, bildirim,
> `gu aura` sarmalayıcısı.

**YENİ:**
> **Kalan iş (KDE araştırması TAMAMLANDI — `arastirma/14-masaustu-adaptoru.md`):**
> `masaustu` probe modülü · `Feedback` trait + `FdoNotifyFeedback` ·
> `ShortcutBackend` trait + `GnomeNativeBackend` + `XdgPortalBackend` ·
> `dev.gu606ax.Gu.desktop` · `Ikon` eşleme tablosu · `gu aura` sarmalayıcısı.
> **Önce yapılacak iki ölçüm (ikisi de bugün, Plasma gerekmiyor):**
> (1) `xkbcli interactive-wayland` ile ROG tuşunun keysym'i (J.10);
> (2) `.desktop` kurup menüden başlatarak portal `app_id` otomatik çözümü (J.3).

---

### 6.13 · Faz 2 — ekran maddesi (satır 748–752)

**ESKİ:**
> - `gu ekran 60|max|oto`: `org.gnome.Mutter.DisplayConfig` — `GetCurrentState`'ten
>   serial + mod kimliği, `ApplyMonitorsConfig`. **Oturum veri yolu, root yok**
>   (`ApplyMonitorsConfigAllowed = true` [ÖLÇÜLDÜ]).
>   ⚠️ `+vrr` varyantı **korunur**; **geçici** (persistent olmayan) yöntem seçilir
>   ki `monitors.xml` ve HDR `colormode: bt2100` bozulmasın.

**YENİ:**
> - `gu ekran 60|max|oto|durum`: `gu-core::ekran::Ekran` trait'i üzerinden,
>   **iki arka uç**. Seçim **D-Bus adı yoklamasıyla**
>   (`org.gnome.Mutter.DisplayConfig` / `org.kde.KWin`), `XDG_CURRENT_DESKTOP`
>   ile **değil**. Katman: `gu ajan` (oturum). **`gud` ekrana hiç dokunmaz.**
> - **GNOME:** `GetCurrentState` → serial + mod kimliği + `color-mode` +
>   `rgb-range`; `ApplyMonitorsConfig(serial, method=1, …,
>   {"color-mode": <u>, "rgb-range": <u>})`.
>   🔴 **`color-mode` her çağrıda tekrar gönderilmezse HDR KAPANIYOR**
>   (`color-mode 1 → 0`) `[ÖLÇÜM]`. Sebep `meta-monitor-manager.c`'de
>   `MetaColorMode color_mode = META_COLOR_MODE_DEFAULT;` + `g_variant_lookup`
>   ile üzerine yazma. Aynısı `rgb-range` için de geçerli.
>   **r2'nin "geçici yöntem seçilir ki HDR bozulmasın" cümlesi yarı yanlıştı:**
>   `method=1` `monitors.xml`'i korur, **canlı HDR'ı korumaz.**
>   `method=2` **kullanılmaz** — `request_persistent_confirmation()` 20 sn'lik
>   modal onay diyaloğu açıyor ve onay D-Bus'ta teşhir edilmemiş.
>   Mod kimliği **birebir dize** eşleşmesi ister: `"2560x1600@60"` → `InvalidArgs`,
>   `"2560x1600@60.000"` doğru.
>   ⚠️ `MonitorsChanged` dinlenir: `method=1` yapılandırması
>   suspend/resume/hotplug'da **kayboluyor** (`ensure_configured()` önce
>   `monitors.xml`'i uyguluyor) → yeniden uygulama şart.
> - **KDE:** `kscreen-doctor -j` ile oku → hedefe en yakın modun **SAYISAL
>   `id`**'sini seç → `kscreen-doctor output.eDP-1.mode.<N>`.
>   Mod adı (`WxH@Hz`) **kullanılmaz**: `findMode()` `qRound` ile eşleştiriyor,
>   bu panelde 60.000 / 59.987 / 59.972 **üçü de `@60`'a yuvarlanıyor**.
>   Çıkış kodu **yalancıdır** (`applying config failed!` yazıp `exit(0)`)
>   → stdout aranır **ve** `-j` ile geri okunur.
>   HDR/VRR mod değişiminden etkilenmez (delta protokolü) `[ÇIKARIM]`, ama
>   her uygulama `~/.config/kwinoutputconfig.json`'a **yazılır**;
>   **KDE'de "geçici mod" diye bir şey yok** → geri alma uygulamanın
>   sorumluluğu (`Ekran::geri_al(isaret)`).
> - `Kalicilik` **çağrı parametresi değil yetenek sorgusudur**
>   (`kalicilik_destegi() -> KaliciligiDestegi`): GNOME `YalnizGecici`,
>   KDE `YalnizKalici`. Taklit **yapılmaz**; geri alma açık bir metottur.
> - Kurallar (değişmedi): PIL → 60 Hz + hatırlanan (varsayılan quiet);
>   AC_ZAYIF → 60/120 Hz + balanced (**asla performance**);
>   AC_GUCLU → 240 Hz + hatırlanan.
> - Tetikleyici: `gu ajan` (`systemd --user` + `~/.config/autostart`),
>   UPower `OnBattery` + `ucsi-source-psy-*` değişimi, **2 sn oturma gecikmesi**.

---

### 6.14 · Faz 2 — bitiş kriteri (satır 758–763)

**EKLE:**
> - [ ] GNOME'da 240→60→240 sonrası `GetCurrentState`'te `color-mode == 1`,
>       **10/10** — en kritik regresyon testi.
> - [ ] `~/.config/monitors.xml` **bayt bayt değişmemiş** (`method=1`
>       doğrulaması) — bugün ölçüldü, otomatik teste dönmeli.
> - [ ] suspend/resume sonrası pilde **hâlâ 60 Hz** (yani `MonitorsChanged`
>       yeniden uygulaması çalışıyor).
> - [ ] `gu ekran durum` **hangi arka ucu kullandığını ve doğrulanmış olup
>       olmadığını** yazıyor.
> - [ ] KDE arka ucunun **JSON ayrıştırıcısı** sabit fixture ile birim testli
>       ve 59.972 / 59.987 / 60.000 üçlüsünü doğru ayırıyor — **KDE kurulu
>       olmadan test edilebilen tek şey bu**.
> - [ ] `gu ajan` `~/.config/autostart/dev.gu606ax.Gu-agent.desktop` ile
>       oturum açılışında kendiliğinden başlıyor ve portal kısayolu ajanın
>       ömrü boyunca yaşıyor.

---

### 6.15 · Faz 5 — GUI maddesi (satır 856–860)

**ESKİ:**
> **Tepsi ikonu YOK** (§4 Ç6). Portal istemcisi **GUI'de**, `gud`'da değil: portal
> oturum veri yolunda yaşıyor, root system daemon'ın oturum bus'ı yok — bu,
> Rust/Python bölünmesinin bağımsız doğrulaması. **`.desktop` dosyası zorunlu**
> (`Registry.Register` app_id'nin `.desktop` basename'iyle eşleşmesini şart koşuyor).
> `ashpd` GlobalShortcuts **varsayılan KAPALI**; gsettings yolu birincil kalır.

**YENİ:**
> **Portal istemcisi `gu ajan`'da, GUI'de DEĞİL** — portalın en sert kısıtı
> *"kısayol yalnız kayıt yapan süreç yaşarken çalışır"*. GUI kapanabilir, ajan
> kapanmaz; ajan zaten Faz 2'nin Hz otomasyonu için sürekli açık.
> (r2'nin *"portal oturum veri yolunda yaşıyor, root daemon'ın oturum bus'ı
> yok"* gerekçesi **doğru ve aynen geçerli** — yalnız sonucu GUI değil ajan.)
> **`dev.gu606ax.Gu.desktop` Faz 1'de kuruluyor** (§Faz 1).
> **GNOME'da `gsettings` yolu birincil kalır**; portal **KDE'de birincil**,
> GNOME'da yedek + geliştirme ortamı.
> **Tepsi ikonu:** `gud` içinde `ksni`, **varsayılan KAPALI**, GUI'de bir
> anahtarla açılıyor; `org.kde.StatusNotifierWatcher` sahipsizse anahtar
> açıldığında **hata değil tek satır kurulum önerisi** gösteriliyor
> (`sudo pacman -S gnome-shell-extension-appindicator`). Menüde her koşulda
> "Pencereyi aç" girdisi bulunuyor (`ItemIsMenu` GNOME uzantısında hiç
> okunmuyor). Tooltip **tek bilgi kaynağı yapılmıyor** (GNOME uzantısı
> `ToolTip` property'sini XML'den bilerek çıkarmış).
> **Renk şeması** `org.freedesktop.portal.Settings`
> `Read("org.freedesktop.appearance","color-scheme")` ile okunuyor —
> **gsettings ile DEĞİL** (Plasma'da o şema yok). `[ÖLÇÜM]` bu makinede
> `v v u 1`. `SettingChanged` sinyaline abone olunuyor.

---

### 6.16 · Faz 8 (d) — GNOME OSD (satır 946)

**ESKİ:**
> **(d) Gerçek GNOME OSD'si** — isteğe bağlı Shell uzantısı.

**YENİ:**
> **(d) Gerçek GNOME OSD'si** — isteğe bağlı Shell uzantısı. **Önemi arttı:**
> KDE'deki OSD deneyiminin ne kadar iyi olduğu artık kaynak koddan biliniyor
> (`org.kde.osdService` korumasız, ekran ortası, birikmez, bildirim
> filtresinden hiç geçmez) ve GNOME'daki boşluk somutlaştı
> (`ShowOSD` → *"Call failed: Access denied"* `[ÖLÇÜM]`; `libmutter-18`'de
> layer-shell yok; `gtk4-layer-shell` kurulu değil).
>
> **(e) KDE OSD arka ucu (`KdeOsdFeedback`)** — Faz 2'de **yazılır** ama
> **varsayılan KAPALI** (`[geribildirim] kde_osd = false`). Açılması için
> gerçek bir Plasma oturumunda **göz temaslı** doğrulama şartı:
> `showText` `~/.config/plasmashellrc` `[OSD] Enabled=false` iken **sessizce
> yutuluyor** ve başarılı dönüyor → *"hata dönmedi"* doğrulama sayılmaz.
> Doğrulandığında `dogrulanmis()` true olur ve varsayılan açılır.

---

### 6.17 · §12 Reddedilenler (satır 996–997) — iki satır değişiyor, üç satır ekleniyor

**ESKİ:**
> | **Tepsi (SNI) ikonu** | GNOME'un resmî uzantısı SNI desteklemiyor; çalışan şey üçüncü parti eklenti; libayatana GTK3 |
> | **Kendi OSD penceresi** | `ShowOSD` allow-list ile kapalı; `libmutter-18`'de layer-shell yok; `gtk4-layer-shell` kurulu değil |

**YENİ:**
> | ~~**Tepsi (SNI) ikonu**~~ | **REDDEDİLENLERDEN ÇIKARILDI** → §4 Ç6 "koşullu kabul". Reddedilen yalnız **Python/GTK4 + `libayatana-appindicator`** yolu (GTK3 = ikinci toolkit, GTK4'te `Gtk.Menu` yok) ve `tray-icon` crate'i (`gtk` + `libxdo` + `libappindicator` istiyor). Kabul edilen: `gud` içinde **`ksni`**, GTK bağımlılığı yok |
> | **Kendi OSD penceresi** | `ShowOSD` allow-list ile kapalı `[ÖLÇÜM]`; `libmutter-18`'de layer-shell yok; `gtk4-layer-shell` kurulu değil. **KDE'de zaten gereksiz** — `org.kde.osdService` var ve korumasız |
> | 🆕 **`KdeNativeBackend` (kglobalaccel D-Bus / `.desktop` kısayolu)** | Dört üst üste doğrulanmamış varsayım (`(ai)` marshalling, `getComponent()` yol biçimi, `doRegister` alan sırası, `.desktop` sıcak yükleme) ve **hepsi sessiz başarısızlık** üretiyor. Portal Plasma 6.5+'ta tam çalışıyor ve **GNOME'da bugün test edilebiliyor** → alt sınır Plasma 6.5+ ilan edildi |
> | 🆕 **Ekran soyutlamasında `Kalicilik` taklidi** | KDE'de "geçici mod" uydurmak iki `kwinoutputconfig.json` yazımı + KWin'in kendi hotplug geri yüklemesiyle yarış demek. Yetenek **sorulabilir** (`kalicilik_destegi()`), geri alma **açık bir metot** |
> | 🆕 **`XDG_CURRENT_DESKTOP` ile masaüstü tespiti** | Çok biçimli, kullanıcı tarafından değiştirilebilir, portal seçimiyle aynı şey değil, ve **`gud`'un ortamında hiç yok**. Yerine D-Bus adı yoklaması (§8.2 kural 11) |
> | 🆕 **13 §2.1'in önerdiği ikon adları** | `battery-profile-powersave-symbolic` / `speedometer-symbolic` / `battery-profile-performance-symbolic` — **`[ÖLÇÜM]` üçü de Adwaita'da yok**, hiçbir temada çözülmüyor. Yerine `Ikon` enum'u + kendi ikonlarımız (§14 §2.7) |

---

### 6.18 · §11 Regresyon paketi — yeni assert'ler

**EKLE ("Yeni assert'ler" listesine):**
> - ppd `Profiles` **sırası** `power-saver, balanced, performance` ve
>   **uzunluğu 3** (KDE `Meta+B` / fare tekerleği yönü + slider `from:0,to:2`)
> - `Profiles[0].Driver != "placeholder"` (PowerDevil listeyi komple boşaltır)
> - `net.hadess.PowerProfiles` **de** sahipli (Plasma ≤6.2 uyumluluğu)
> - Adwaita'da `power-profile-{power-saver,balanced,performance}-symbolic`
>   **var** — ikon yedek zincirinin ikinci halkasının canlı testi
> - GNOME'da 60 Hz uygulamasından sonra `color-mode` **hâlâ 1**
> - `xdg-desktop-portal` `GlobalShortcuts` `version` özelliği **okunabiliyor**
>   (yoksa portal yolu tamamen kapalı demektir)
> - `~/.config/monitors.xml` `method=1` çağrısından sonra **değişmemiş**

---

### 6.19 · §13 Açık uçlar tablosu — yeni satırlar

**EKLE:**
> | 16 | **ROG tuşu `XF86Launch1` mi `XF86Launch3` mü?** (§13-7'nin kesinleşmesi) | `xkbcli interactive-wayland` `[ÖLÇÜM: kurulu]`, tuşa bas | **Faz 1, bugün** |
> | 17 | **Portal `app_id` otomatik çözülüyor mu?** (J.3) | `.desktop` kur, menüden başlat, `CreateSession` çağır | **Faz 1, bugün** |
> | 18 | **`kscreen-doctor` mod değişiminde HDR/VRR'ı gerçekten koruyor mu?** | Plasma oturumu, `testler/kde-dogrulama.md` madde 3 | Faz 2 sonu |
> | 19 | **`osdService.showText` gerçekten ekrana bir şey çiziyor mu?** — prensip olarak otomatik testle kapatılamaz (sessizce yutuluyor) | Plasma oturumu, **göz teması** | Faz 2 sonu |
> | 20 | **`powermanagementprofilesrc` gerçek grup adları** — `gu doctor`'ın 7. kontrolü bu `[ÇIKARIM]`'a dayanıyor; yanlış grup adı arayan kontrol **her zaman "temiz" der** | Plasma oturumu | Faz 2 sonu |
> | 21 | **`org.kde.KGlobalAccel.shortcutKeys` `(ai)` gerçek biçimi** (J.5) — `KdeNativeBackend` yazılmasa bile belgeye geçmeli | Plasma oturumunda var olan bir kısayolu **oku** | Faz 2 sonu |
> | 22 | **Tepsi (`ksni`) `gud`'da mı ajanda mı?** `gud` oturum bus'ına erişemiyorsa SNI de erişemez | `gud`'dan `org.kde.StatusNotifierWatcher`'a bağlanmayı dene | Faz 3 |
> | 23 | **`gnome-shell-extension-appindicator` paketten mi kurulsun?** `[ÖLÇÜM]` şu an **elle kurulmuş v64**, paket kurulu değil → GNOME 51'de kırılabilir | `sudo pacman -S gnome-shell-extension-appindicator` (resmî `extra`) | Faz 3, kullanıcı kararı |

---

## 7. Dört belgenin atladığı konular

Bu bölüm 10–13'te hiç geçmeyen ama uygulamayı bozacak konuları topluyor.

### 7.1 🔴 `app_id` / `desktop-entry` çelişkisi — **belgeler arası**

11 no'lu belge `.desktop` = `dev.gu606ax.Gu.desktop`, app_id =
`dev.gu606ax.Gu` diyor ve `kglobalshortcutsrc`'de `[dev.gu606ax.Gu]` grubunu
gösteriyor. 13 no'lu belge bildirim hint'i olarak `desktop-entry = "gu606ax"`
yazıyor. **Bu ikisi eşleşmek ZORUNDA:** KDE `KService::serviceByStorageId(
desktopEntry + ".desktop")` ile bakıyor, GNOME bildirimi uygulamaya bu adla
bağlıyor. `gu606ax.desktop` diye bir dosya olmayacağı için KDE'de per-app
bildirim ayarları ve geçmiş gruplama, GNOME'da uygulama ikonu **çalışmaz**.

> **Karar: her yerde `dev.gu606ax.Gu`.** Portal app_id, `.desktop` basename,
> bildirim `desktop-entry` hint'i, ppd `HoldProfile` `ApplicationId`,
> `ksni` app id, ikon ön eki — hepsi aynı dize.

### 7.2 🔴 Oturum ajanının nasıl başlayacağı

12 no'lu belge `MonitorsChanged`'i dinleyip 60 Hz'i yeniden uygulayan bir
oturum ajanı şart koşuyor ama **nasıl başlayacağını söylemiyor**.

**Tuzak:** `graphical-session.target` **passive** bir hedeftir;
`WantedBy=graphical-session.target` **yazılmaz** (systemd.io/DESKTOP_ENVIRONMENTS).

**İki masaüstünde de çalışan tek yol:** `~/.config/autostart/*.desktop`.

`[ÖLÇÜM 2026-08-01, bu makine]` — GNOME'da mekanizma **farklı ama sonuç aynı**:
`systemd-xdg-autostart-generator` birimleri üretiyor
(`/run/user/1000/systemd/generator.late/app-*@autostart.service` var) ama
`xdg-desktop-autostart.target` **inactive**; gnome-session autostart
uygulamalarını kendisi başlatıyor ve `app-gnome-<AppID>-<PID>.scope`
adlandırmasını veriyor — ki portal `app_id` çözümü tam da bunu istiyor.
Plasma'da ise `plasma-workspace` `xdg-desktop-autostart.target`'ı çekiyor.
**Her iki yolda da `~/.config/autostart/*.desktop` çalışıyor.**

⚠️ **İki ayrı `.desktop` gerekiyor**, tek dosya iki işe koşulamaz:
- `~/.local/share/applications/dev.gu606ax.Gu.desktop` — **uygulama girdisi**
  (menüde görünür, `NoDisplay` **yok**, portal/KService/bildirim çözümü buradan).
- `~/.config/autostart/dev.gu606ax.Gu-agent.desktop` — **ajan**
  (`NoDisplay=true`, `X-GNOME-Autostart-enabled=true`, `Exec=gu ajan`).

### 7.3 🟡 `WAYLAND_DISPLAY` / oturum ortamının aktarımı

`kscreen-doctor` `WAYLAND_DISPLAY` olmadan çalışmaz;
`org.gnome.Mutter.DisplayConfig` oturum veri yolu ister. GNOME ortamı
`gnome-session` ile, Plasma `dbus-update-activation-environment --systemd --all`
+ `~/.config/plasma-workspace/env/*.sh` ile aktarıyor — **zamanlamaları farklı**.
Ajan compositor'dan önce başlarsa iki masaüstünde de farklı şekilde kırılır.

> **Kural:** ajan başlangıçta `WAYLAND_DISPLAY` ve `DBUS_SESSION_BUS_ADDRESS`
> yoksa **hata vermez, bekler**; `Ekran` arka ucunu **ilk kullanımda** (lazy)
> seçer ve `NameOwnerChanged` ile yeniden seçer. `~/.config/autostart` yolu
> compositor'dan sonra çalıştığı için pratikte sorun çıkmamalı `[ÇIKARIM]`.

### 7.4 🟡 Plasma **X11** oturumu

12 no'lu belgenin *"KDE'de ekran yapılandırması D-Bus'ta değil Wayland
protokolünde"* iddiası **yalnız Wayland oturumu için doğru**.
`plasma-x11-session` (opsiyonel paket) altında libkscreen **XRandR** arka ucuna
düşüyor; `kwinoutputconfig.json` değil `~/.local/share/kscreen/` kullanılıyor ve
VRR/HDR alanları yok. GNOME'da X11 oturumu **yok** (`[ÖLÇÜM]`
`/usr/share/xsessions/` dizini bile yok) ama KDE'de var.

> **Kural:** `KScreenEkran` `XDG_SESSION_TYPE`'ı kontrol eder; `x11` ise
> `EkranSonuc::Desteklenmiyor` döner ve GUI Hz özelliğini gizler.

### 7.5 🟡 polkit ajanı ve TTY yolu

GNOME'da polkit ajanı `gnome-shell` içinde gömülü, Plasma'da ayrı süreç
`polkit-kde-agent-1` (`plasma-desktop` bağımlılığı `[ÖLÇÜM: pacman -Si]`).
Masaüstü tarafı şeffaf. **Ama `gu` CLI'sı TTY'den çalıştırıldığında iki
masaüstünde de ajan yoktur** → `pkttyagent` sarmalayıcısı ya da
`polkit-1/rules.d/` ile `wheel` grubuna `yes` verilmesi gerekir. Dört belge
polkit'i yalnız "devralma senaryosunda `.policy` dosyası lazım" bağlamında
anıyor, **çalışma zamanı ajan farkını hiç ele almıyor**.

---

## 8. Kaynaklar

**Bu belge için 2026-08-01'de bu makinede alınan ölçümler:**

```
busctl --user get-property org.freedesktop.portal.Desktop \
  /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts version
  -> u 1
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
  org.freedesktop.DBus NameHasOwner s "org.kde.StatusNotifierWatcher"   -> b true
busctl --user call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop \
  org.freedesktop.portal.Settings Read ss "org.freedesktop.appearance" "color-scheme"
  -> v v u 1
pacman -Q gnome-shell-extension-appindicator     -> hata: paket bulunamadı
ls ~/.local/share/gnome-shell/extensions/        -> appindicatorsupport@rgcjonas.gmail.com (elle kurulmuş)
ls /usr/share/icons/Adwaita/symbolic/status/ | grep power-profile
  -> power-profile-{balanced,performance,power-saver}-symbolic.svg
   (battery-profile-* ve speedometer-symbolic YOK)
which xkbcli                                     -> /usr/bin/xkbcli
ls /etc/snapper/configs/                         -> root   (yalnız; /home kapsam dışı)
ls /usr/share/wayland-sessions/                  -> gnome.desktop gnome-classic.desktop
ls /usr/share/xsessions/                         -> dizin YOK
pacman -Si plasma-desktop                        -> 6.7.3-1, Çakışıyor: Hiçbiri
pacman -S --print (minimal küme)                 -> 137 paket, 196,6 MiB
   (drkonqi / discover / plasma-login-manager / print-manager / plasma-welcome
    / krdp / kwallet-pam / spectacle → HİÇBİRİ YOK)
systemctl --user is-active xdg-desktop-autostart.target  -> inactive
   (ama generator.late/ içinde app-*@autostart.service birimleri VAR;
    gnome-session kendi başlatıyor: app-gnome-<AppID>-<PID>.scope)
```

**Üst kaynak belgeler:** `arastirma/10-kde-guc-powerdevil.md` (2 418 satır),
`11-capraz-kisayol.md` (3 191), `12-capraz-ekran.md` (1 929),
`13-capraz-tepsi-bildirim.md` (2 123). Bu belgedeki her KDE iddiasının
kaynak-kodu dayanağı o dosyalardadır; burada tekrarlanmadı.

**Bu belgede bağımsız olarak doğrulanan üst-kaynak iddiaları:**
`qtbase/src/gui/platform/unix/qxkbcommon.cpp` KeyTbl → `XF86LaunchN →
Key_LaunchN` **1:1** (J.2 kapandı) · PyQt6 6.11 `Key_Launch1..4 =
16777379..82`, portable metin `"Launch (1)".."Launch (4)"`.

---

*Bu belge `00-STRATEJI.md` r2'nin K4 kararının uygulama tasarımıdır. §6'daki
liste doğrudan r2'ye uygulanacak; uygulandıktan sonra r2 sürümü **r3** olur.*
