# 06 — Rust yığını: zbus, polkit, systemd, sysfs, hidraw, GTK4, paketleme, test

Araştırma tarihi: **2026-07-31**. Hedef: `gu-core` + `gu` (CLI) + `gud` (system
daemon, Rust) + Python/GTK4 GUI yığını için 2026 güncel en iyi uygulamalar.

Bu belge **arşiv**. Ham veri (sürüm tabloları, ioctl numaraları, kernel kaynak
parçaları, verbatim unit dosyaları) kısaltılmadan içeride.

Dayanak: `~/Masaüstü/GU606AX/GU606AX-UYGULAMA/` altındaki ölçümler +
`~/Projeler/gu606ax/00-STRATEJI.md`. Bu belgede yapılan **yeni ölçümler**
`[ÖLÇÜM 2026-07-31]` ile işaretli. Doğrulanmamış çıkarımlar `CIKARIM` ile.

---

## Özet

**On maddede karar:**

1. **zbus 5.18.0** (2026-07-17) güncel. `zbus_polkit` 5.0.0 onunla uyumlu
   (`zbus ^5.0.0` bağımlılığı doğrulandı). `tokio` özelliğini açıp `async-io`
   varsayılanını kapat — yoksa zbus kendi thread'ini açar.
2. **Yazılabilir D-Bus property kullanma.** Yetki gerektiren her şey **metot**
   olsun. Sebep: polkit etkileşimli diyalog 25 sn'lik D-Bus varsayılan zaman
   aşımını aşabilir ve `Properties.Set` hata yolu istemcilerde kötü.
3. **polkit subject'i `system-bus-name`** olmalı —
   `Subject::new_for_message_header(&hdr)`. `unix-process` (pid) TOCTOU'ya açık.
4. **Fan/profil/EPP için `allow_active = yes`** (ppd'nin yaptığı gibi — ölçüldü),
   **GPU modu / MUX / şarj eşiği için `auth_admin_keep`**. Gerekçe §3.4'te.
5. **`Type=dbus`** doğru seçim; `BusName=` şart, **D-Bus activation dosyası şart
   değil** — asusd bu makinede tam olarak böyle kurulu (activation dosyası yok,
   ölçüldü). `sd-notify` ancak `Type=notify`'a geçersen gerekir.
6. **`After=power-profiles-daemon.service` yasağının kök sebebi bulundu:** ppd'nin
   kendi unit'inde `After=multi-user.target` var (ölçüldü) ve systemd.target(5)
   gereği `multi-user.target`, kendi `Wants=`'ları için örtük `After=` kazanıyor.
   Üçgen tam olarak buradan kapanıyor.
7. **sysfs izlemenin kritik tuzağı ölçüldü:** taze fd'de **okumadan** `poll()`
   çağırırsan `POLLPRI|POLLERR` **anında ve sonsuza kadar** döner → %100 CPU
   busy-loop. Önce EOF'a kadar oku, sonra poll et. Her uyanışta `lseek(0)` + oku.
8. **Hangi düğümü izleyeceğin kernel kaynağından çıkarıldı:** `/sys/firmware/acpi/
   platform_profile` **üç yazma yolunun üçünde de** bildirim alıyor; sınıf düğümü
   (`platform-profile-N/profile`) yalnız ikisinde. **İzleme noktası toplu düğüm
   olmalı** — Quiet'e yazamasan bile.
9. **hidraw'da `hidapi` yerine `nix` + doğrudan ioctl** öner: ITE 8910 için
   feature report gerekiyor, `HIDIOCSFEATURE` numaraları
   `/usr/include/linux/hidraw.h`'den birebir alındı (§6). hidapi ek C bağımlılığı
   ve `hidraw` cihazını index'le değil VID:PID ile bulma işini yine sana bırakıyor.
10. **GUI:** PyGObject 3.56.3 + GTK 4.22.4 + libadwaita 1.9.2 kurulu. **PyGObject
    3.50+ ile `gi.events.GLibEventLoopPolicy` var** → `await proxy.call(...)`
    doğrudan çalışıyor, `gbulb`/`dbus-python` gerekmiyor. Tepsi ikonu Wayland'de
    **çalışır** çünkü `org.kde.StatusNotifierWatcher` bu oturumda gnome-shell
    tarafından sahipleniliyor (ölçüldü) — ama bu bir **uzantıya bağımlılık**.

**Bu araştırmanın strateji belgesini değiştiren üç bulgusu** §11'de.

---

## 1. Ölçülen ortam — bu makinede kurulu sürümler

`[ÖLÇÜM 2026-07-31]` — `pacman -Q`, `rustc --version`, `pkg-config`:

| bileşen | sürüm |
|---|---|
| rustc / cargo | **1.97.1** (8bab26f4f 2026-07-14), Arch `rust 1:1.97.1-1.1` |
| python | **3.14.6** |
| python-gobject | **3.56.3** |
| gtk4 | **1:4.22.4-1.1** (pkg-config: 4.22.4) |
| libadwaita | **1:1.9.2-1.1** (pkg-config: 1.9.2) |
| python-dbus | 1.4.0-2 (kurulu — ama kullanma, §7) |
| python-dbus-next | **kurulu değil** |
| dbus | 1.16.2-1.1 |
| **dbus-broker** | **37-3.1, aktif** (bus implementasyonu dbus-daemon değil) |
| polkit | **127-3.1** |
| systemd | **261** (261.2-1-arch) |
| gnome-shell / mutter | **50.3** |
| hidapi (C kütüphanesi) | 0.15.0-1.1 (`libhidapi` paketi ayrıca yok) |
| oturum | `XDG_SESSION_TYPE=wayland` |

### Crate sürümleri (crates.io, 2026-07-31)

| crate | en güncel | tarih | not |
|---|---|---|---|
| **zbus** | **5.18.0** | 2026-07-17 | 5.17.0 (07-07), 5.16.0 (05-29), 5.15.0 (04-26), 5.14.0 (02-22), 5.13.2 (01-19) |
| **zbus_polkit** | **5.0.0** | 2024-10-21 | eski ama zbus ^5.0.0'a bağlı → 5.18 ile uyumlu |
| **tokio** | 1.53.1 | 2026-07-20 | |
| **sd-notify** | **0.5.0** | 2026-03-09 | MSRV 1.82, `fdstore` özelliği |
| **nix** | **0.31.3** | 2026-05-11 | 0.31.0 2026-01-22 (API kırılması burada) |
| **rustix** | 1.1.4 | 2026-02-22 | nix alternatifi, no_std/no-libc yolu |
| **udev** | 0.9.3 | 2025-01-23 | libudev FFI |
| **tokio-udev** | 0.10.0 | 2025-10-08 | udev + tokio AsyncFd |
| **hidapi** | 2.6.6 | 2026-05-15 | `linux-native` özelliği C bağımlılığını kaldırıyor |
| **tempfile** | 3.27.0 | 2026-03-11 | sahte sysfs ağacı için |

Kaynaklar: `https://crates.io/api/v1/crates/<ad>` (zbus, zbus_polkit, tokio,
sd-notify, nix, rustix, udev, tokio-udev, hidapi, tempfile).

### `[ÖLÇÜM 2026-07-31]` İndeks kayması — bir kez daha doğrulandı

`04-sysfs-haritasi.md` (2026-07-30) şöyle diyordu:

```
platform-profile-0  name = SoC Power Slider
platform-profile-1  name = asus-wmi
```

Bugün (2026-07-31, aynı kernel, reboot arada olmuş):

```
platform-profile-0  name = asus-wmi          profile = quiet
platform-profile-1  name = SoC Power Slider  profile = balanced
```

**Yer değiştirmişler.** Tuzak 1 canlı. Kodda `platform-profile-0` sabiti asla
olmayacak. Aynı kural `hwmonN` ve — §6'da gösterileceği gibi — **`hidrawN`** için
de geçerli.

---

## 2. zbus 5.18 — sunucu (interface sunma) iskeleti

### 2.1 Cargo.toml

```toml
[workspace]
resolver = "3"
members = ["crates/gu-core", "crates/gu-cli", "crates/gud"]

[workspace.dependencies]
# tokio ile: async-io varsayılanını KAPAT, yoksa zbus kendi executor thread'ini açar
zbus        = { version = "5.18", default-features = false, features = ["tokio"] }
zbus_polkit = "5.0"
tokio       = { version = "1.53", features = ["rt-multi-thread", "macros", "signal", "time", "sync"] }
nix         = { version = "0.31", features = ["poll", "ioctl", "fs"] }
udev        = "0.9"
tokio-udev  = "0.10"
serde       = { version = "1", features = ["derive"] }
tracing     = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
anyhow      = "1"
thiserror   = "2"

[dev-dependencies]
tempfile    = "3.27"
```

> zbus dokümanı: "By default zbus uses `async-io` … which launches its own
> internal thread to run an executor. Additionally zbus spawns a thread per
> connection for internal tasks." tokio özelliği bunu kaldırıyor.
> — https://docs.rs/zbus/latest/zbus/#compatibility-with-async-runtimes

`blocking-api` özelliği zbus 5.0'dan itibaren kapatılabiliyor; `gud` tamamen
async olacaksa kapatmak derleme süresini kısaltır.

### 2.2 `#[interface]` makrosunun tam sözleşmesi

docs.rs/zbus/5.18.0/zbus/attr.interface.html'den (verbatim liste):

**Makro seviyesi öznitelikler:**

| öznitelik | anlamı |
|---|---|
| `name` | D-Bus arayüz adı |
| `spawn` | metot çağrıları için görev üretimi (varsayılan `true`). `false` → sıralı işlenir |
| `proxy` | eşleşen proxy tipini de üretir (istemci için) |
| `introspection_docs` | rustdoc'u introspection'a gömer (varsayılan `true`) |
| `crate` | zbus yeniden adlandırıldıysa yolu |

**Metot seviyesi:**

| öznitelik | anlamı |
|---|---|
| `name` | D-Bus metot/property adını ezer |
| `property` | metodu property yapar (`set_` öneki setter olur) |
| `signal` | gövdesiz sinyal bildirimi |
| `out_args` | çoklu dönüş için argüman adları |
| `emits_changed_signal` | `"true"` (varsayılan) / `"invalidates"` / `"const"` / `"false"` |

**Parametre seviyesi:**

| öznitelik | enjekte edilen |
|---|---|
| `object_server` | `&ObjectServer` |
| `connection` | `&Connection` |
| `header` | `Header<'_>` — **polkit için bu şart** |
| `signal_emitter` | `SignalEmitter<'_>` |

Resmî örnek (verbatim):

```rust
use zbus::interface;
use zbus::{ObjectServer, object_server::SignalEmitter, message::Header};

struct Example {
    _some_data: String,
}

#[interface(name = "org.myservice.Example")]
impl Example {
    async fn quit(
        &self,
        #[zbus(header)]
        hdr: Header<'_>,
        #[zbus(signal_emitter)]
        emitter: SignalEmitter<'_>,
        #[zbus(object_server)]
        _server: &ObjectServer,
    ) -> zbus::fdo::Result<()> {
        let path = hdr.path().unwrap();
        let msg = format!("You are leaving me on the {} path?", path);
        emitter.bye(&msg).await?;
        Ok(())
    }

    #[zbus(property, name = "TheAnswer")]
    fn answer(&self) -> u32 {
        2 * 3 * 7
    }

    #[zbus(property)]
    fn i_fail(&self) -> zbus::fdo::Result<i32> {
        Err(zbus::fdo::Error::UnknownProperty("IFail".into()))
    }

    #[zbus(signal)]
    async fn bye(signal_emitter: &SignalEmitter<'_>, message: &str) -> zbus::Result<()>;

    #[zbus(out_args("answer", "question"))]
    fn meaning_of_life(&self) -> zbus::fdo::Result<(i32, String)> {
        Ok((42, String::from("Meaning of life")))
    }
}
```

> **zbus 5 adlandırma değişikliği:** `SignalContext` → **`SignalEmitter`**,
> `#[zbus(signal_context)]` → `#[zbus(signal_emitter)]`,
> `InterfaceRef::signal_context()` → `signal_emitter()` (eskisi deprecated).
> `zbus::ConnectionBuilder` → **`zbus::connection::Builder`**.
> İnternette bulacağın zbus 3/4 örnekleri bu yüzden derlenmez.

### 2.3 Property değişiminde sinyal — resmî desen

docs.rs `InterfaceRef` sayfasından (verbatim):

```rust
struct MyIface(u32);

#[interface(name = "org.myiface.MyIface")]
impl MyIface {
   #[zbus(property)]
   async fn count(&self) -> u32 {
       self.0
   }
}

let object_server = connection.object_server();
let iface_ref = object_server.interface::<_, MyIface>(path).await?;
let mut iface = iface_ref.get_mut().await;
iface.0 = 42;
iface.count_changed(iface_ref.signal_emitter()).await?;
```

`get_mut()` uyarısı (verbatim): *"Since the `ObjectServer` will not be able to
access the interface in question until the return value of this method is
dropped, it is highly recommended that the scope of the interface returned is
restricted."*

→ **`gud`'da kural:** `get_mut()` sonucunu **asla** `await` noktası boyunca
tutma. Aşağıdaki iskelette `{ }` bloğuyla kapsam daraltılıyor.

### 2.4 `gud` iskeleti — tam, derlenebilir taslak

`crates/gud/src/main.rs`:

```rust
use std::{collections::HashMap, future::pending, sync::Arc, time::Duration};

use tokio::sync::Mutex;
use zbus::{
    connection,
    interface,
    message::Header,
    object_server::SignalEmitter,
    Connection,
};
use zbus_polkit::policykit1::{AuthorityProxy, CheckAuthorizationFlags, Subject};

const BUS_NAME: &str = "org.gu606ax.Gud";
const OBJ_PATH: &str = "/org/gu606ax/Gud";

/// gu-core'dan gelen dört sonuçlu yazma sözleşmesi (00-STRATEJI.md §4).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, zbus::zvariant::Type)]
pub enum Sonuc {
    Uygulandi,
    YazildiEtkiYok,
    Reddedildi(i32),
    GeriAlindi { fail: String },
}

pub struct Platform {
    /// Her değer GERİ OKUNMUŞ. Niyet burada tutulmaz.
    profile: String,
    epp: String,
    effective_profile: String,   // throttle_thermal_policy'den teyitli
    ac_online: bool,
    sahiplik: HashMap<String, String>,
    authority: AuthorityProxy<'static>,
    core: Arc<Mutex<gu_core::Cekirdek>>,
}

#[interface(name = "org.gu606ax.Platform")]
impl Platform {
    // ---- salt okunur property'ler --------------------------------------
    // emits_changed_signal varsayılanı "true": zbus, xxx_changed() çağrıldığında
    // org.freedesktop.DBus.Properties.PropertiesChanged yayınlar.

    #[zbus(property)]
    async fn profile(&self) -> String { self.profile.clone() }

    #[zbus(property)]
    async fn epp(&self) -> String { self.epp.clone() }

    #[zbus(property)]
    async fn effective_profile(&self) -> String { self.effective_profile.clone() }

    #[zbus(property)]
    async fn ac_online(&self) -> bool { self.ac_online }

    #[zbus(property)]
    async fn sahiplik(&self) -> HashMap<String, String> { self.sahiplik.clone() }

    /// Sürüm asla değişmez → sinyal üretme, introspection'a const yaz.
    #[zbus(property(emits_changed_signal = "const"))]
    async fn version(&self) -> &str { env!("CARGO_PKG_VERSION") }

    // ---- yetki gerektiren METOTLAR -------------------------------------
    // Yazılabilir property DEĞİL. Gerekçe §2.5.

    async fn uygula_profil(
        &mut self,
        profil: &str,
        #[zbus(header)] hdr: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<Sonuc> {
        self.yetki_iste(&hdr, "org.gu606ax.gud.set-profile").await?;

        let mut core = self.core.lock().await;
        let sonuc = core.profil_yaz(profil).map_err(to_fdo)?;

        // Geri okunmuş değerleri property'lere yaz + PropertiesChanged yay.
        self.profile = core.profil_oku().map_err(to_fdo)?;
        self.effective_profile = core.ttp_oku().map_err(to_fdo)?;
        self.profile_changed(&emitter).await?;
        self.effective_profile_changed(&emitter).await?;

        Ok(sonuc)
    }

    async fn uygula_epp(
        &mut self,
        epp: &str,
        #[zbus(header)] hdr: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<Sonuc> {
        self.yetki_iste(&hdr, "org.gu606ax.gud.set-profile").await?;
        let mut core = self.core.lock().await;
        let sonuc = core.epp_yaz(epp).map_err(to_fdo)?;
        self.epp = core.epp_oku().map_err(to_fdo)?;
        self.epp_changed(&emitter).await?;
        Ok(sonuc)
    }

    // ---- sinyaller ------------------------------------------------------

    #[zbus(signal)]
    async fn durum_degisti(
        emitter: &SignalEmitter<'_>,
        alan: &str,
        eski: &str,
        yeni: &str,
        kaynak: &str,     // "gud" | "ppd" | "asusd" | "kernel" | "bilinmiyor"
    ) -> zbus::Result<()>;
}

impl Platform {
    /// polkit kontrolü — subject DAİMA system-bus-name.
    async fn yetki_iste(&self, hdr: &Header<'_>, action: &str) -> zbus::fdo::Result<()> {
        let subject = Subject::new_for_message_header(hdr)
            .map_err(|e| zbus::fdo::Error::Failed(format!("polkit subject: {e}")))?;

        let res = self
            .authority
            .check_authorization(
                &subject,
                action,
                &HashMap::new(),
                CheckAuthorizationFlags::AllowUserInteraction.into(),
                "",                       // cancellation_id
            )
            .await
            .map_err(|e| zbus::fdo::Error::Failed(format!("polkit: {e}")))?;

        if res.is_authorized {
            Ok(())
        } else {
            Err(zbus::fdo::Error::AccessDenied(format!(
                "polkit reddetti: {action} (challenge={})",
                res.is_challenge
            )))
        }
    }
}

fn to_fdo(e: gu_core::Hata) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(e.to_string())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    // 1) polkit Authority proxy'si — SYSTEM bus.
    let sys = Connection::system().await?;
    let authority = AuthorityProxy::new(&sys).await?;

    let core = Arc::new(Mutex::new(gu_core::Cekirdek::yeni("/")?));

    let iface = Platform {
        profile: core.lock().await.profil_oku()?,
        epp: core.lock().await.epp_oku()?,
        effective_profile: core.lock().await.ttp_oku()?,
        ac_online: core.lock().await.ac_online()?,
        sahiplik: HashMap::from([
            ("profile".into(), "gud".into()),
            ("gpu".into(), "supergfxd".into()),   // henüz devralınmadı
            ("aura".into(), "asusd".into()),
        ]),
        authority,
        core: core.clone(),
    };

    // 2) Adı al ve nesneyi sun. name() build() sırasında RequestName yapar.
    let conn = connection::Builder::system()?
        .name(BUS_NAME)?
        .serve_at(OBJ_PATH, iface)?
        // Devralma senaryosu: eski bir gud varsa yerini al, ama başkası
        // bizi de değiştirebilsin (yeni sürüm kurulunca sorunsuz geçiş).
        .replace_existing_names(true)
        .allow_name_replacements(true)
        .build()
        .await?;

    // 3) sysfs nöbetçisi (bkz. §5) — POLLPRI ile toplu düğümü izler.
    tokio::spawn(sysfs_nobetci(conn.clone(), core.clone()));

    // 4) ppd nöbetçisi + HoldProfile (bağlantı açık kaldıkça tutamaç yaşar).
    tokio::spawn(ppd_nobetci(conn.clone(), core.clone()));

    // 5) Periyodik yeniden dayatma (tuzak 3b).
    tokio::spawn(yeniden_dayat(conn.clone(), core.clone(), Duration::from_secs(30)));

    pending::<()>().await;
    Ok(())
}
```

`connection::Builder` metotları (docs.rs'ten, tam liste):
`session()`, `system()`, `ibus()`, `address()`, `unix_stream()`, `tcp_stream()`,
`socket()`, `authenticated_socket()`, `auth_mechanism()`, `user_id()`, `p2p()`,
`server()`, **`serve_at(path, iface)`**, **`name(well_known_name)`**,
**`allow_name_replacements(bool)`**, **`replace_existing_names(bool)`**,
`max_queued()`, **`internal_executor(bool)`**, **`method_timeout()`**,
`unique_name()`, `build()`, `build_message_stream()`.

### 2.5 Neden yazılabilir property yerine metot — üç gerekçe

1. **Zaman aşımı.** polkit `AllowUserInteraction` ile diyalog açar; kullanıcı
   şifreyi 40 sn'de girerse metot çağrısı hâlâ açıktır. D-Bus'ın varsayılan
   metot zaman aşımı 25 sn. Metotta `method_timeout()` ile veya istemci tarafında
   `call()`'a uzun timeout vererek yönetilebilir; `Properties.Set` yolunda
   istemci timeout'unu ayarlamak çok daha zahmetli.
2. **Dönüş değeri.** `Sonuc` enum'unun dört hâli (`Uygulandi` /
   `YazildiEtkiYok` / `Reddedildi(errno)` / `GeriAlindi`) bu projenin ayırt edici
   parçası. `Properties.Set` **hiçbir şey döndürmez** — ya sessiz başarı ya hata.
   `YazildiEtkiYok` durumunu property setter ile ifade etmenin yolu yok.
3. **Header erişimi.** `#[zbus(header)]` enjeksiyonunun property **setter**'larında
   çalıştığı zbus dokümanında açıkça yazmıyor (parametre öznitelikleri "method
   parameter attributes" başlığı altında). `CIKARIM:` muhtemelen çalışır, ama
   polkit'in tek girdisi olan çağıranın kimliğini belirsiz bir davranışa
   bağlamak kötü bir bahis.

**Property'ler salt okunur kalsın.** Okuma tarafı zaten `emits-change` ile
mükemmel çalışıyor ve GUI için ideal (ppd'nin yaptığı gibi — `busctl introspect`
çıktısında ppd'nin **tüm** property'leri `emits-change`).

### 2.6 İstemci tarafı (`gu` CLI ve GUI'nin Rust muadili)

`#[interface(proxy)]` ile aynı `impl`'den proxy üretilir; ayrı `#[proxy]`
tanımlamaya gerek yok:

```rust
#[interface(name = "org.gu606ax.Platform", proxy(
    default_service = "org.gu606ax.Gud",
    default_path    = "/org/gu606ax/Gud",
    gen_blocking    = false,
))]
impl Platform { /* ... */ }
```

### 2.7 Kademeli devralmanın D-Bus tarafı: kim ayakta?

`zbus::fdo::DBusProxy` ile başka daemon'ların gelip gitmesini izle:

```rust
use zbus::fdo::DBusProxy;
use futures_util::StreamExt;

let dbus = DBusProxy::new(&sys).await?;

// Anlık: asusd/ppd/supergfxd ayakta mı?
let asusd_var = dbus.name_has_owner("xyz.ljones.Asusd".try_into()?).await?;

// Sürekli: sahiplik değişimlerini dinle
let mut akis = dbus.receive_name_owner_changed().await?;
while let Some(sig) = akis.next().await {
    let a = sig.args()?;
    // a.name, a.old_owner, a.new_owner
    // asusd düştüyse "profile" alanının sahipliğini gud'a al,
    // geri geldiyse Sahiplik property'sini güncelle ve GUI'ye bildir.
}
```

`DBusProxy` metotları: `get_name_owner`, `name_has_owner`, `list_names`,
`get_connection_unix_process_id`, `get_connection_credentials`, `request_name`,
`release_name`, `receive_name_owner_changed()`.

`get_connection_credentials` ayrıca **polkit'e alternatif hafif yol** sunar
(uid/pid/SELinux bağlamı) — ama polkit'in yerini tutmaz, çünkü "aktif oturum mu"
sorusunu yanıtlamaz.

### Kaynaklar — §2
- https://crates.io/api/v1/crates/zbus (5.18.0, 2026-07-17)
- https://docs.rs/zbus/5.18.0/zbus/attr.interface.html
- https://docs.rs/zbus/latest/zbus/connection/struct.Builder.html
- https://docs.rs/zbus/latest/zbus/object_server/struct.ObjectServer.html
- https://docs.rs/zbus/latest/zbus/object_server/struct.InterfaceRef.html
- https://docs.rs/zbus/5.18.0/zbus/index.html
- https://docs.rs/zbus/latest/zbus/fdo/struct.DBusProxy.html

---

## 3. polkit entegrasyonu

### 3.1 `zbus_polkit` API — tam imzalar

`AuthorityProxy` (docs.rs/zbus_polkit/5.0.0):

```rust
pub async fn check_authorization(
    &self,
    subject: &Subject,
    action_id: &str,
    details: &HashMap<&str, &str>,
    flags: BitFlags<CheckAuthorizationFlags>,
    cancellation_id: &str,
) -> Result<AuthorizationResult>

pub async fn register_authentication_agent(
    &self, subject: &Subject, locale: &str, object_path: &str,
) -> Result<()>

pub async fn register_authentication_agent_with_options(
    &self, subject: &Subject, locale: &str, object_path: &str,
    options: &HashMap<&str, Value<'_>>,
) -> Result<()>

pub async fn enumerate_actions(&self, locale: &str) -> Result<Vec<ActionDescription>>
pub async fn enumerate_temporary_authorizations(&self, subject: &Subject)
    -> Result<Vec<TemporaryAuthorization>>
pub async fn revoke_temporary_authorizations(&self, subject: &Subject) -> Result<()>
```

Tipler (kaynak: docs.rs source view, verbatim):

```rust
#[derive(Debug, Type, Serialize, Deserialize)]
pub struct Subject {
    pub subject_kind: String,
    pub subject_details: HashMap<String, OwnedValue>,
}

impl Subject {
    pub fn new_for_owner(pid: u32, start_time: Option<u64>, uid: Option<u32>)
        -> Result<Self, Error>;                 // subject_kind = "unix-process"
    pub fn new_for_message_header(message_header: &zbus::message::Header<'_>)
        -> Result<Self, Error>;                 // subject_kind = "system-bus-name"
}

#[bitflags]
#[repr(u32)]
pub enum CheckAuthorizationFlags {
    AllowUserInteraction = 0x01,
}

pub struct AuthorizationResult {
    pub is_authorized: bool,
    pub is_challenge: bool,
    pub details: HashMap<String, String>,
}
```

### 3.2 Subject seçimi: `system-bus-name` — ve nedeni

Üç subject türü var: `unix-process` (pid + start_time), `unix-session`,
`system-bus-name` (D-Bus benzersiz adı, `:1.117` gibi).

**`system-bus-name` kullan.** Gerekçe:

- `unix-process` klasik bir **TOCTOU** açığı: `pid` yeniden kullanılabilir.
  `new_for_owner` `start_time`'ı `/proc`'tan okuyup ekleyerek bunu yumuşatıyor
  ama yarış hâlâ mümkün (çağıran süreç ölür, pid yeniden kullanılır, polkitd
  yanlış süreci sorgular).
- `system-bus-name` ile polkitd, kimliği **bus üzerinden** çözer; bus adı
  bağlantı kapanana kadar benzersiz ve yeniden kullanılmaz.
- `Subject::new_for_message_header(&hdr)` zaten tam olarak bunu kuruyor.

`CIKARIM:` polkit'in kendi belgeleri `unix-process`'i "ırk koşuluna açık"
diye işaretliyor; bu oturumda o cümleyi birebir doğrulayamadım
(freedesktop.org WebFetch'te 403 dönüyor). Mekanizma yine de kendiliğinden açık.

### 3.3 `.policy` dosyası — `gud` için taslak

Dosya: `paket/org.gu606ax.gud.policy` → kurulum yeri
**`/usr/share/polkit-1/actions/org.gu606ax.gud.policy`** (ölçülmüş yer, §8).

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE policyconfig PUBLIC
 "-//freedesktop//DTD PolicyKit Policy Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/PolicyKit/1.0/policyconfig.dtd">

<policyconfig>

  <vendor>gu606ax</vendor>
  <vendor_url>https://github.com/&lt;kullanici&gt;/gu606ax</vendor_url>

  <!-- Günlük kullanım: profil, EPP, fan eğrisi, klavye parlaklığı.
       ppd ile aynı seviye: aktif yerel oturum sorulmadan yapabilir. -->
  <action id="org.gu606ax.gud.set-profile">
    <description>Güç profilini değiştir</description>
    <description xml:lang="en">Change the power profile</description>
    <message>Güç profilini değiştirmek için yetki gerekiyor.</message>
    <message xml:lang="en">Authentication is required to change the power profile.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <action id="org.gu606ax.gud.set-fan-curve">
    <description>Fan eğrisini değiştir</description>
    <message>Fan eğrisini değiştirmek için yetki gerekiyor.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <action id="org.gu606ax.gud.set-aura">
    <description>Klavye aydınlatmasını değiştir</description>
    <message>Klavye aydınlatmasını değiştirmek için yetki gerekiyor.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <!-- Kalıcı / donanımı riske atan: RAPL, şarj eşiği (EC'de saklanıyor),
       GPU modu (reboot/oturum kapatma gerektirir). Yönetici parolası. -->
  <action id="org.gu606ax.gud.set-power-limits">
    <description>CPU güç sınırlarını (RAPL) değiştir</description>
    <message>CPU güç sınırlarını değiştirmek için yönetici yetkisi gerekiyor.</message>
    <defaults>
      <allow_any>auth_admin</allow_any>
      <allow_inactive>auth_admin</allow_inactive>
      <allow_active>auth_admin_keep</allow_active>
    </defaults>
  </action>

  <action id="org.gu606ax.gud.set-charge-threshold">
    <description>Pil şarj eşiğini değiştir</description>
    <message>Pil şarj eşiğini değiştirmek için yönetici yetkisi gerekiyor.</message>
    <defaults>
      <allow_any>auth_admin</allow_any>
      <allow_inactive>auth_admin</allow_inactive>
      <allow_active>auth_admin_keep</allow_active>
    </defaults>
  </action>

  <action id="org.gu606ax.gud.set-gpu-mode">
    <description>GPU modunu değiştir (Eco / Hybrid / MUX)</description>
    <message>GPU modunu değiştirmek için yönetici yetkisi gerekiyor.</message>
    <defaults>
      <allow_any>auth_admin</allow_any>
      <allow_inactive>auth_admin</allow_inactive>
      <allow_active>auth_admin_keep</allow_active>
    </defaults>
    <!-- GPU modu profil değişimini de gerektirebilir: meta-yetki -->
    <annotate key="org.freedesktop.policykit.imply">org.gu606ax.gud.set-profile</annotate>
  </action>

  <!-- Devralma: başka bir daemon'ın alanını gud'a almak. Tehlikeli. -->
  <action id="org.gu606ax.gud.takeover">
    <description>Bir donanım alanının sahipliğini devral</description>
    <message>asusd/supergfxd'den bir alanı devralmak için yönetici yetkisi gerekiyor.</message>
    <defaults>
      <allow_any>auth_admin</allow_any>
      <allow_inactive>auth_admin</allow_inactive>
      <allow_active>auth_admin</allow_active>
    </defaults>
  </action>

</policyconfig>
```

**DOCTYPE notu:** iki varyant dolaşımda —
`http://www.freedesktop.org/standards/PolicyKit/1.0/policyconfig.dtd` ve
`http://www.freedesktop.org/software/polkit/policyconfig-1.dtd`. `[ÖLÇÜM]`
Bu makinedeki ppd'nin dosyası (`/usr/share/polkit-1/actions/power-profiles-daemon.policy`)
**birincisini** kullanıyor. polkit DTD'yi ağdan çekmiyor, ikisi de çalışır;
yerel örneğe uy.

### 3.4 `yes` mi `auth_admin_keep` mi — karar tablosu

Altı geçerli değer (manpages.debian.org/experimental/policykit-1/polkit.8.en.html):

| değer | anlamı |
|---|---|
| `no` | yetkili değil, sormaz |
| `yes` | sormadan yetkili |
| `auth_self` | oturum sahibinin kendi parolası |
| `auth_admin` | yönetici parolası |
| `auth_self_keep` | `auth_self` + kısa süre saklanır (~5 dk) |
| `auth_admin_keep` | `auth_admin` + kısa süre saklanır (~5 dk) |

`[ÖLÇÜM 2026-07-31]` Bu makinede yöneticinin kim olduğu:
`/usr/share/polkit-1/rules.d/50-default.rules` (verbatim):

```javascript
polkit.addAdminRule(function(action, subject) {
    return ["unix-group:wheel"];
});
```

→ `auth_admin*` = **wheel grubundaki bir kullanıcının parolası**.

`[ÖLÇÜM]` ppd'nin gerçek politikası (`pkaction --verbose` çıktısı):

```
org.freedesktop.UPower.PowerProfiles.switch-profile:
  description:       Switch Power Profile
  message:           Privileges are required to switch power profiles.
  vendor:            power-profiles-daemon
  implicit any:      no
  implicit inactive: no
  implicit active:   yes
```

**Karar kuralı — üç soru:**

1. *Etki geri alınabilir mi ve anında mı?* Evet ise → `yes`.
   (Profil, EPP, fan eğrisi, klavye rengi: bir sonraki tıkla geri döner.)
2. *Kalıcı bir donanım durumu mu yazıyor?* Evet ise → `auth_admin_keep`.
   (Şarj eşiği **EC'de saklanıyor** — `04-sysfs-haritasi.md`; RAPL sınırı;
   `charge_mode`.)
3. *Oturumu/ekranı kırabilir mi?* Evet ise → `auth_admin`, `_keep` **yok**.
   (GPU MUX, dgpu_disable, sahiplik devralma. Kullanıcı 5 dakika içinde ikinci
   kez MUX çevirmemeli.)

`_keep`'in tuzağı: geçici yetki **subject'e** bağlı. `system-bus-name` subject'i
kullanıyorsan geçici yetki de o bus adına bağlanır → **GUI kapanıp açıldığında
tekrar sorar**. `unix-session` kullansaydın oturum boyu saklanırdı.
`CIKARIM:` doğrulanmadı; Faz 1'de `pkcheck` ile ölçülmeli. Kullanıcı deneyimi
kötü çıkarsa çözüm subject'i değiştirmek değil, o eylemi `yes`'e almaktır.

### 3.5 D-Bus bus politikası — polkit'ten AYRI, ikisi de gerekli

polkit "bu kullanıcı bu eylemi yapabilir mi" der. **D-Bus bus politikası** ise
"bu süreç bu bus adına mesaj gönderebilir mi" der. İkincisi olmadan çağrı
`gud`'a hiç ulaşmaz.

Dosya: `/usr/share/dbus-1/system.d/org.gu606ax.Gud.conf`

`[ÖLÇÜM]` Bu makinede iki farklı yaklaşım kurulu. asusd'nin (verbatim,
`/usr/share/dbus-1/system.d/asusd.conf`):

```xml
<!DOCTYPE busconfig PUBLIC
          "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN"
          "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
    <policy group="adm">
        <allow send_destination="xyz.ljones.Asusd"/>
        <allow receive_sender="xyz.ljones.Asusd"/>
    </policy>
    <policy group="sudo">
        <allow send_destination="xyz.ljones.Asusd"/>
        <allow receive_sender="xyz.ljones.Asusd"/>
    </policy>
    <policy group="users">
        <allow send_destination="xyz.ljones.Asusd"/>
        <allow receive_sender="xyz.ljones.Asusd"/>
    </policy>
    <policy group="wheel">
        <allow send_destination="xyz.ljones.Asusd"/>
        <allow receive_sender="xyz.ljones.Asusd"/>
    </policy>
    <policy user="root">
        <allow own="xyz.ljones.Asusd"/>
        <allow send_destination="xyz.ljones.Asusd"/>
        <allow receive_sender="xyz.ljones.Asusd"/>
    </policy>
</busconfig>
```

ppd'nin (verbatim, `/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf`):

```xml
<?xml version="1.0" encoding="UTF-8"?> <!-- -*- XML -*- -->

<!DOCTYPE busconfig PUBLIC
 "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>

  <!-- Only root can own the service -->
  <policy user="root">
    <allow own="org.freedesktop.UPower.PowerProfiles"/>
  </policy>

  <!-- Anyone can talk to the main interface -->
  <policy context="default">
    <allow send_destination="org.freedesktop.UPower.PowerProfiles" send_interface="org.freedesktop.UPower.PowerProfiles"/>
    <allow send_destination="org.freedesktop.UPower.PowerProfiles" send_interface="org.freedesktop.DBus.Introspectable"/>
    <allow send_destination="org.freedesktop.UPower.PowerProfiles" send_interface="org.freedesktop.DBus.Properties"/>
    <allow send_destination="org.freedesktop.UPower.PowerProfiles" send_interface="org.freedesktop.DBus.Peer"/>
  </policy>

</busconfig>
```

**ppd'nin deseni doğru olan.** asusd grup listesiyle uğraşıyor (kırılgan:
kullanıcı `users` grubunda değilse konuşamaz); ppd herkese açıp gerçek kararı
polkit'e bırakıyor. `gud` için ppd desenini kopyala:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE busconfig PUBLIC
 "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <policy user="root">
    <allow own="org.gu606ax.Gud"/>
  </policy>
  <policy context="default">
    <allow send_destination="org.gu606ax.Gud" send_interface="org.gu606ax.Platform"/>
    <allow send_destination="org.gu606ax.Gud" send_interface="org.gu606ax.Telemetri"/>
    <allow send_destination="org.gu606ax.Gud" send_interface="org.gu606ax.FanEgrisi"/>
    <allow send_destination="org.gu606ax.Gud" send_interface="org.gu606ax.Aura"/>
    <allow send_destination="org.gu606ax.Gud" send_interface="org.freedesktop.DBus.Introspectable"/>
    <allow send_destination="org.gu606ax.Gud" send_interface="org.freedesktop.DBus.Properties"/>
    <allow send_destination="org.gu606ax.Gud" send_interface="org.freedesktop.DBus.Peer"/>
  </policy>
</busconfig>
```

`[ÖLÇÜM]` Bus implementasyonu bu makinede **dbus-broker 37** (dbus-daemon değil).
dbus-broker aynı `system.d/*.conf` dosyalarını okur; fark yok.

> **`[ÖLÇÜM]` asusctl HİÇ polkit politikası kurmuyor.**
> `pacman -Ql asusctl | grep polkit` → boş. Yani asusd yetkilendirmeyi tamamen
> D-Bus grup politikasına bırakmış. `gud` bunu **tekrarlamamalı**.

### Kaynaklar — §3
- https://docs.rs/zbus_polkit/5.0.0/zbus_polkit/policykit1/struct.AuthorityProxy.html
- https://docs.rs/zbus_polkit/5.0.0/zbus_polkit/policykit1/struct.Subject.html
- https://docs.rs/zbus_polkit/5.0.0/src/zbus_polkit/policykit1.rs.html
- https://crates.io/api/v1/crates/zbus_polkit/5.0.0/dependencies
- https://manpages.debian.org/experimental/policykit-1/polkit.8.en.html
- Yerel: `/usr/share/polkit-1/actions/power-profiles-daemon.policy`,
  `/usr/share/polkit-1/rules.d/50-default.rules`,
  `/usr/share/dbus-1/system.d/asusd.conf`,
  `/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf`

---

## 4. systemd

### 4.1 `Type=dbus` vs `Type=notify` — ölçülmüş gerçekler

systemd.service(5)'ten (verbatim):

> **Type=dbus:** "Behavior of **dbus** is similar to **simple**; however, units of
> this type must have the _BusName=_ specified and the service manager will
> consider the unit up when the specified bus name has been acquired… Service
> units with this option configured implicitly gain dependencies on the
> dbus.socket unit."
>
> **Type=notify:** "Behavior of **notify** is similar to **exec**; however, it is
> expected that the service sends a 'READY=1' notification message via
> sd_notify(3) when it has finished starting up."
>
> **Type=forking:** "_The use of this type is discouraged,_ _use_ **notify**_,_
> **notify-reload**_, or_ **dbus** _instead._"

`[ÖLÇÜM 2026-07-31]` Bu makinedeki iki referans daemon da **`Type=dbus`**:

```ini
# /usr/lib/systemd/system/asusd.service  (kısaltılmış, tamamı §4.5'te)
Type=dbus
BusName=xyz.ljones.Asusd
```

```ini
# /usr/lib/systemd/system/power-profiles-daemon.service
Type=dbus
BusName=org.freedesktop.UPower.PowerProfiles
```

**Karar: `gud` için `Type=dbus`.**

Gerekçe: "hazır" tanımın zaten "bus adını aldım" — istemcinin (GUI, CLI)
bekleyeceği tam olarak bu. `Type=notify` ile `READY=1`'i bus adını aldıktan
sonra göndermen gerekir; bu, `Type=dbus`'ın bedava yaptığı şeyi elle yapmaktır.

`Type=notify`'a geçmen gereken tek senaryo: bus adını almadan önce uzun bir
donanım taraması yapıyorsan ve o taramanın da "hazır"a dahil olmasını
istiyorsan. `gud`'da tarama hızlı (§5), gerekmiyor.

**Ama `sd-notify` yine de faydalı** — `Type=dbus` ile bile
`NotifyAccess=all` verirsen `STATUS=` ve `WATCHDOG=1` gönderebilirsin:

```rust
use sd_notify::NotifyState;

// Durum satırı: `systemctl status gud` çıktısında görünür.
let _ = sd_notify::notify(false, &[
    NotifyState::Status("profil=quiet epp=power sahiplik=profile,fan"),
]);

// Watchdog: WatchdogSec= ayarlıysa periyodik ping.
if let Ok(Some(usec)) = sd_notify::watchdog_enabled(false) {
    let period = Duration::from_micros(usec / 2);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(period).await;
            let _ = sd_notify::notify(false, &[NotifyState::Watchdog]);
        }
    });
}

// Kapanışta
let _ = sd_notify::notify(false, &[NotifyState::Stopping]);
```

`sd-notify` 0.5.0 API'si: `notify()`, `watchdog_enabled()`, `booted()`,
`listen_fds()`, `listen_fds_with_names()` + hepsinin `_and_unset_env` varyantı.
`NotifyState` varyantları: `Ready`, `Reloading`, `MonotonicUsecNow`, `Status`,
`Watchdog`, `Stopping`, `MainPid`, `FdStore`, `Errno`, `BusError` + özel.
Bağımlılığı yok (libc + opsiyonel sendfd).

### 4.2 D-Bus activation — `[ÖLÇÜM]` şart değil

`Type=dbus` ile `BusName=` **activation dosyası olmadan** çalışır.

`[ÖLÇÜM 2026-07-31]` Kanıt: `asusctl` paketi
`/usr/share/dbus-1/system-services/` altına **hiçbir şey kurmuyor**
(`pacman -Ql asusctl | grep dbus` → yalnız `system.d/asusd.conf`), yine de
`asusd.service` `Type=dbus` + `BusName=xyz.ljones.Asusd` ile sorunsuz çalışıyor.
asusd udev ile başlatılıyor (`/usr/lib/udev/rules.d/99-asusd.rules`,
`ENV{SYSTEMD_WANTS}+="asusd.service"`).

Activation dosyası **istiyorsan** (GUI ilk açıldığında daemon otomatik kalksın,
boot'ta gereksiz yere çalışmasın), ppd'ninki birebir şablon (verbatim,
`/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`):

```ini
#  SPDX-License-Identifier: GPL-3.0-or-later
#
# This program is free software; you can redistribute it and/or modify it
# under the terms of the GNU General Public License version 3 as published by
# the Free Software Foundation.

[D-BUS Service]
Name=org.freedesktop.UPower.PowerProfiles
Exec=/bin/false
User=root
SystemdService=power-profiles-daemon.service
```

`gud` için:

```ini
[D-BUS Service]
Name=org.gu606ax.Gud
Exec=/bin/false
User=root
SystemdService=gud.service
```

`Exec=/bin/false` kasıtlı: activation'ı systemd yapsın, D-Bus doğrudan süreç
başlatmasın. `SystemdService=` satırı bunu sağlıyor.

> **`gud` için tavsiye: activation dosyasını KOYMA, `WantedBy` ile boot'ta başlat.**
> Sebep: `gud` yalnız istemci istediğinde çalışan bir servis değil — AC/DC
> geçişinde profil dayatmak, ppd'ye `HoldProfile` tutmak ve tuzak 3b'ye karşı
> nöbet tutmak zorunda. GUI kapalıyken de çalışmalı (00-STRATEJI.md §1).

### 4.3 `After=` tuzağı — kök sebep bulundu

Kullanıcının ölçtüğü hata (`ornek/asus-ppd-izle.service` içindeki not, verbatim):

```
# ⚠️ BURAYA `After=power-profiles-daemon.service` YAZMA.
# 2026-07-30'da yazılmıştı ve systemd sıralama döngüsü kurdu:
#   multi-user.target → asus-ppd-izle → power-profiles-daemon → multi-user.target
# Döngüyü kırmak için systemd BU SERVİSİN başlatma işini sildi; servis hiç
# başlamadı ve sessizce çalışmıyor sanıldı. Günlükteki imza:
#   "Found ordering cycle ... Job asus-ppd-izle.service/start deleted"
```

**Üçgenin üç kenarı, üçü de artık kanıtlı:**

| kenar | nereden geliyor | kanıt |
|---|---|---|
| `asus-ppd-izle` → `power-profiles-daemon` | senin yazdığın `After=power-profiles-daemon.service` | belge |
| `power-profiles-daemon` → `multi-user.target` | **ppd'nin kendi unit'i**: `After=multi-user.target display-manager.target` | `[ÖLÇÜM 2026-07-31]` `/usr/lib/systemd/system/power-profiles-daemon.service` |
| `multi-user.target` → `asus-ppd-izle` | `WantedBy=multi-user.target` + systemd.target(5) örtük kuralı | systemd.target(5) |

systemd.target(5), "Default Dependencies" (verbatim):

> "Target units will automatically complement all configured dependencies of type
> _Wants=_ or _Requires=_ with dependencies of type _After=_ unless
> _DefaultDependencies=no_ is set in the specified units."

Yani `WantedBy=multi-user.target` yazdığın anda `multi-user.target` senin
servisin için örtük `After=` kazanıyor → target senden **sonra** geliyor. ppd de
target'tan sonra geldiği için, sen ppd'den sonra gelmek istersen döngü kapanıyor.

**Doğru yazım:**

```ini
[Unit]
Description=GU606AX platform kontrol daemon'u
Documentation=file:///usr/share/doc/gu606ax/README.md

# ppd D-Bus ile etkinleşiyor; sıralama gerekmiyor ve GEREKMEMELİ.
After=dbus.service
Wants=dbus.service

# asusd/supergfxd ile ÇAKIŞMA yönetimi sıralamayla DEĞİL, çalışma zamanında
# Sahiplik property'siyle yapılır (00-STRATEJI.md §5). Buraya After= yazma.

[Service]
Type=dbus
BusName=org.gu606ax.Gud
ExecStart=/usr/bin/gud
Restart=on-failure
RestartSec=2
NotifyAccess=all
WatchdogSec=60

[Install]
WantedBy=multi-user.target
```

**Üç ek kural (kullanıcının ölçtüğü belirtiden):**

1. `After=power-profiles-daemon.service`, `After=asusd.service`,
   `After=supergfxd.service` — **üçü de yasak.** Üçü de aynı türden döngü kurar
   (asusd'nin unit'inde `After=nvidia-powerd.service systemd-udevd.service` var,
   ppd'ninkinde `After=multi-user.target`).
2. Kurulumdan sonra `systemctl is-active gud` ile doğrula, **ve bir reboot
   sonrası tekrar doğrula.** Belirti ancak reboot'ta ortaya çıkıyor.
3. Döngü olup olmadığını önceden gör:
   `systemd-analyze verify /usr/lib/systemd/system/gud.service`

### 4.4 `Conflicts=` mi `Sahiplik` mi

ppd'nin unit'i (ölçüldü) şöyle yapıyor:

```ini
Conflicts=tuned.service tlp.service auto-cpufreq.service system76-power.service
```

`gud` için **`Conflicts=` kullanma.** Sebep: strateji belgesinin ana tezi
**kademeli devralma** — asusd Faz 1'de hâlâ Aura'yı yönetiyor olacak,
supergfxd Faz 5'e kadar GPU'yu. `Conflicts=asusd.service` yazarsan systemd
asusd'yi durdurur ve Aura + `asus_armoury` düğümleri kapanır.

Devralma **çalışma zamanında** yönetilir: `Sahiplik` property'si + `DBusProxy`
ile `NameOwnerChanged` izleme (§2.7) + `asusd.ron`'da ilgili otomasyonu kapatma.

### 4.5 Sertleştirme — asusd'nin unit'i model, ama üç satırı dikkat ister

`[ÖLÇÜM 2026-07-31]` `/usr/lib/systemd/system/asusd.service` (verbatim, tamamı):

```ini
[Unit]
Description=ASUS Notebook Control
StartLimitInterval=500
StartLimitBurst=5
After=nvidia-powerd.service systemd-udevd.service
Before=asus-shutdown.service

[Service]
Environment=IS_SERVICE=1
Environment=RUST_LOG="info,asusd=debug,rog_platform=debug,tracing::span=error,zbus::object_server=error,zbus::connection::handshake::common=error,zbus::connection::handshake::client=error"
# required to prevent init issues with hid_asus and MCU
ExecStartPre=/bin/sleep 1
ExecStart=/usr/bin/asusd
Restart=on-failure
RestartSec=1
Type=dbus
BusName=xyz.ljones.Asusd
SELinuxContext=system_u:system_r:unconfined_t:s0
TimeoutSec=10

AmbientCapabilities=
CapabilityBoundingSet=
MemoryDenyWriteExecute=true
NoNewPrivileges=true
LockPersonality=true
KeyringMode=private

PrivateBPF=true
PrivateIPC=true
PrivateDevices=false
PrivateNetwork=false
PrivateMounts=true
PrivateTmp=true
PrivateUsers=false

ProtectProc=default
ProtectSystem=strict
ProtectHome=true

ProtectClock=true
ProtectControlGroups=strict
ProtectHostname=true
ProtectKernelLogs=true
ProtectKernelModules=true
ProtectKernelTunables=false

RestrictAddressFamilies=AF_UNIX AF_NETLINK
RestrictNetworkInterfaces=lo
RestrictNamespaces=true
RestrictRealtime=true
RestrictSUIDSGID=true

ConfigurationDirectory=asusd

ReadOnlyPaths=/
ReadWritePaths=/etc/asusd/
ReadWritePaths=/sys/
RemoveIPC=true

SystemCallArchitectures=native
SystemCallFilter=@system-service
SystemCallFilter=~@privileged @resources

IPAddressDeny=any
SocketBindDeny=any
```

**`gud` için kritik dört satır — yanlış yaparsan sessizce kırılır:**

| satır | neden böyle |
|---|---|
| `PrivateDevices=false` | **`true` olursa `/dev/hidraw*` kaybolur** → Aura (Faz 4) çalışmaz. asusd bunu bilerek `false` bırakmış. |
| `ProtectKernelTunables=false` | **`true` olursa `/sys` salt okunur** → profil/fan/RAPL yazılamaz. |
| `ReadWritePaths=/sys/` | `ProtectSystem=strict` `/sys`'i de kilitliyor; bu satır deliği açıyor. |
| `RestrictAddressFamilies=AF_UNIX AF_NETLINK` | `AF_NETLINK` **udev olayları için şart** (§5.5). `AF_UNIX` D-Bus için. |

`gud`'a ek olarak gerekecekler:

```ini
# gud'un kendi config'i
ConfigurationDirectory=gu606ax          # /etc/gu606ax
StateDirectory=gu606ax                  # /var/lib/gu606ax  (son uygulanan durum)
ReadWritePaths=/sys/
# hidraw için: PrivateDevices=false yeterli, DeviceAllow ile daraltılabilir:
DeviceAllow=char-hidraw rw
```

`CIKARIM:` `DeviceAllow=char-hidraw rw` + `DevicePolicy=closed` kombinasyonu
hidraw'ı açık tutup gerisini kapatır; bu oturumda test edilmedi.

`SystemCallFilter=~@privileged @resources` **dikkat:** RAPL yazımı
(`intel-rapl` powercap) normal `write()` olduğu için sorun çıkarmaz, ama
`ioctl(HIDIOCSFEATURE)` `@privileged` sayılmaz — yine sorun yok. `CIKARIM:`
yine de Faz 4'te sertleştirmeyi kademeli aç, hepsini bir anda koyma.

### Kaynaklar — §4
- https://man7.org/linux/man-pages/man5/systemd.service.5.html
- https://man7.org/linux/man-pages/man5/systemd.target.5.html
- https://docs.rs/sd-notify/latest/sd_notify/
- https://crates.io/api/v1/crates/sd-notify
- Yerel: `/usr/lib/systemd/system/asusd.service`,
  `/usr/lib/systemd/system/power-profiles-daemon.service`,
  `/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`,
  `/usr/lib/udev/rules.d/99-asusd.rules`

---

## 5. sysfs'ten okuma ve izleme (Rust)

Bu bölüm belgenin en değerli kısmı: **üç ölçüm + kernel kaynağı** ile
`gud`'un nöbet mimarisi tam olarak belirleniyor.

### 5.1 `[ÖLÇÜM 2026-07-31]` `poll()` semantiği — busy-loop tuzağı

Test (`select.poll`, Python 3.14, kernel 7.1.5-1-cachyos, salt okuma):

```
=== A: aç, HEMEN poll (okuma yok) ===
  poll#0 -> POLLPRI|POLLERR
  poll#1 -> POLLPRI|POLLERR
  poll#2 -> POLLPRI|POLLERR

=== B: aç, EOF'a kadar oku, sonra poll ===
  okunan=b'quiet\n'
  poll#0 -> (hiçbir şey)
  poll#1 -> (hiçbir şey)
  poll#2 -> (hiçbir şey)

=== C: B'nin ardından lseek(0) + oku + poll ===
  okunan=b'quiet\n'
  poll#0..2 -> (hiçbir şey)

=== D: normal dosya /etc/hostname (kontrol) ===
  poll(PRI|ERR)        -> (hiçbir şey)
  poll(IN|PRI|OUT|ERR) -> POLLIN|POLLOUT
```

Aynı sonuç şu düğümlerin **hepsinde** doğrulandı:
`/sys/class/platform-profile/platform-profile-0/profile` (asus-wmi),
`platform-profile-1/profile` (SoC Power Slider),
`/sys/class/power_supply/ACAD/online`,
`/sys/class/power_supply/BAT1/status`,
`/sys/firmware/acpi/platform_profile`,
`/sys/class/leds/asus::kbd_backlight/brightness`.

**Sonuç — iki kesin kural:**

1. **`poll()`'dan önce dosyayı EOF'a kadar OKU.** Yoksa `POLLPRI|POLLERR`
   anında ve **sürekli** döner → tam hızda dönen boş döngü, bir çekirdek %100.
2. **Her uyanıştan sonra `lseek(0)` + tekrar oku.** Okuma `of->event`'i
   günceller; okumazsan bir sonraki `poll()` yine anında döner.

Ayrıca (D testinden): `poll()`'a `POLLIN` **koyma**. sysfs dosyaları
`DEFAULT_POLLMASK` (`POLLIN|POLLOUT`) ile daima hazır görünür; `POLLIN`
izlersen değişiklik olmasa da uyanırsın. **Yalnız `POLLPRI|POLLERR` izle.**

### 5.2 Neden böyle — kernel kaynağı

`fs/kernfs/file.c` (torvalds/linux master, verbatim):

```c
__poll_t kernfs_generic_poll(struct kernfs_open_file *of, poll_table *wait)
{
	struct kernfs_open_node *on = of_on(of);
	poll_wait(of->file, &on->poll, wait);
	if (of->event != atomic_read(&on->event))
		return DEFAULT_POLLMASK|EPOLLERR|EPOLLPRI;
	return DEFAULT_POLLMASK;
}

static __poll_t kernfs_fop_poll(struct file *filp, poll_table *wait)
{
	struct kernfs_open_file *of = kernfs_of(filp);
	struct kernfs_node *kn = kernfs_dentry_node(filp->f_path.dentry);
	__poll_t ret;
	if (!kernfs_get_active_of(of))
		return DEFAULT_POLLMASK|EPOLLERR|EPOLLPRI;
	if (kn->attr.ops->poll)
		ret = kn->attr.ops->poll(of, wait);
	else
		ret = kernfs_generic_poll(of, wait);
	kernfs_put_active_of(of);
	return ret;
}

void kernfs_notify(struct kernfs_node *kn)
{
	rcu_read_lock();
	on = rcu_dereference(kn->attr.open);
	if (on) {
		atomic_inc(&on->event);
		wake_up_interruptible(&on->poll);
	}
	rcu_read_unlock();
	/* schedule work to kick fsnotify */
	spin_lock_irqsave(&kernfs_notify_lock, flags);
	if (!kn->attr.notify_next) {
		kernfs_get(kn);
		kn->attr.notify_next = kernfs_notify_list;
		kernfs_notify_list = kn;
		schedule_work(&kernfs_notify_work);
	}
	spin_unlock_irqrestore(&kernfs_notify_lock, flags);
}
```

`of->event` (fd başına sayaç) `on->event` (düğüm başına sayaç) ile
karşılaştırılıyor. `of->event` **okuma sırasında** güncelleniyor
(`kernfs_fop_read_iter` / `kernfs_seq_show` içinde
`of->event = atomic_read(&of_on(of)->event);`).

`CIKARIM:` Ölçüm A'daki anlık `POLLPRI`, taze `of->event = 0` iken
`on->event >= 1` olmasından geliyor (yeni open_node `atomic_set(..., 1)` ile
başlıyor ve düğüm zaten `kernfs_notify()` almış). Kaynak satırını bu oturumda
birebir teyit edemedim (raw.githubusercontent özetleyicisi `kernfs_fop_open`'da
bir atama gösterdi, ama ölçüm bunun aksini söylüyor). **Ölçüm otoriter:
oku-sonra-poll et.**

### 5.3 inotify sysfs'te ÇALIŞIR — ama sandığın gibi değil

Yaygın "inotify sysfs'te çalışmaz" sözü **yarı doğru.**

`fs/kernfs/file.c` `kernfs_fop_write_iter()` **hiçbir `fsnotify_*` çağrısı
içermiyor** (kaynaktan doğrulandı). fsnotify yalnız `kernfs_notify_workfn()`
içinden, `fsnotify_inode(inode, FS_MODIFY)` ile üretiliyor — o da yalnız
kernel `kernfs_notify()` çağırdığında tetikleniyor.

**Yani:**

| olay | inotify `IN_MODIFY` | `poll` `POLLPRI` |
|---|---|---|
| userspace bir sysfs attribute'una `write()` yapıyor | **HAYIR** (kendiliğinden) | HAYIR (kendiliğinden) |
| sürücü `sysfs_notify()` / `kernfs_notify()` çağırıyor | **EVET** | **EVET** |

İkisi **aynı tetikleyiciye** bağlı. Yani asusd'nin profil düğümünü inotify ile
izlemesi (`watch_platform_profile changed`, `02-yol-haritasi.md` tuzak 3b)
çalışıyor — çünkü `platform_profile` sürücüsü yazma yollarında `sysfs_notify()`
çağırıyor (§5.4).

**Tercih: `poll(POLLPRI)`.** Sebepler:
- inotify bir **iş kuyruğu** üzerinden gecikmeli geliyor (`schedule_work`),
  `wake_up_interruptible` ise anında.
- inotify bir dizin/dosya adı izliyor; sysfs'te dosya yeniden yaratılırsa
  (modül reload) izleme sessizce ölür. `poll` fd'ye bağlı — fd geçersizleşirse
  `POLLERR`/`POLLHUP` alırsın, yani hatayı görürsün.
- inotify watch limitleri (`max_user_watches`) var, `poll` fd limitine tabi.

### 5.4 `[KRİTİK BULGU]` Hangi düğümü izlemelisin — kernel kaynağından

`drivers/acpi/platform_profile.c` (torvalds/linux master, verbatim):

```c
static ssize_t profile_store(struct device *dev,
			     struct device_attribute *attr,
			     const char *buf, size_t count)
{
	int index, ret;

	index = sysfs_match_string(profile_names, buf);
	if (index < 0)
		return -EINVAL;

	scoped_cond_guard(mutex_intr, return -ERESTARTSYS, &profile_lock) {
		ret = _store_class_profile(dev, &index);
		if (ret)
			return ret;
	}

	sysfs_notify(acpi_kobj, NULL, "platform_profile");

	return count;
}

static ssize_t platform_profile_store(struct kobject *kobj,
				      struct kobj_attribute *attr,
				      const char *buf, size_t count)
{
	struct aggregate_choices_data data = {
		.aggregate = { [0 ... BITS_TO_LONGS(PLATFORM_PROFILE_LAST) - 1] = ~0UL },
		.count = 0,
	};
	int ret;
	int i;

	/* Scan for a matching profile */
	i = sysfs_match_string(profile_names, buf);
	if (i < 0 || i == PLATFORM_PROFILE_CUSTOM)
		return -EINVAL;

	scoped_cond_guard(mutex_intr, return -ERESTARTSYS, &profile_lock) {
		ret = class_for_each_device(&platform_profile_class, NULL,
					    &data, _aggregate_choices);
		if (ret)
			return ret;
		if (!test_bit(i, data.aggregate))
			return -EOPNOTSUPP;

		ret = class_for_each_device(&platform_profile_class, NULL, &i,
					    _store_and_notify);
		if (ret)
			return ret;
	}

	sysfs_notify(acpi_kobj, NULL, "platform_profile");

	return count;
}

static int _notify_class_profile(struct device *dev, void *data)
{
	struct platform_profile_handler *handler = to_pprof_handler(dev);

	lockdep_assert_held(&profile_lock);
	sysfs_notify(&handler->dev.kobj, NULL, "profile");
	kobject_uevent(&handler->dev.kobj, KOBJ_CHANGE);

	return 0;
}

void platform_profile_notify(struct device *dev)
{
	scoped_cond_guard(mutex_intr, return, &profile_lock) {
		_notify_class_profile(dev, NULL);
	}
	sysfs_notify(acpi_kobj, NULL, "platform_profile");
}
EXPORT_SYMBOL_GPL(platform_profile_notify);
```

**Bildirim haritası — kim yazınca kim uyanıyor:**

| yazma yolu | `/sys/firmware/acpi/platform_profile` bildirimi | `platform-profile-N/profile` bildirimi | udev `KOBJ_CHANGE` |
|---|---|---|---|
| **sınıf düğümüne yazma** (`profile_store`) — `gud`'un Quiet için kullandığı yol | **EVET** | **HAYIR** | HAYIR |
| **toplu düğüme yazma** (`platform_profile_store`) — ppd ve asusd'nin yolu | **EVET** | **EVET** (`_store_and_notify` → `_notify_class_profile`) | **EVET** |
| **sürücü kaynaklı** (`platform_profile_notify`, ör. Fn-tuşu) | **EVET** | **EVET** | **EVET** |

> ### Karar: nöbetçi `/sys/firmware/acpi/platform_profile` düğümünü izlesin.
>
> Üç yazma yolunun **üçünde de** bildirim alan tek attribute o.
> Sınıf düğümünü izlersen **kendi yazımını ve başka bir aracın sınıf düğümüne
> doğrudan yazımını göremezsin** — ki bu makinede Quiet'e ulaşmanın tek yolu
> tam olarak o (`02-yol-haritasi.md` tuzak 2).
>
> **İroni:** Quiet'e yazamadığın düğümü, değişiklikleri duymak için izliyorsun.
> Yazma ve izleme noktaları **farklı**. Bunu koda yorum olarak yaz, yoksa
> altı ay sonra "neden toplu düğümü izliyoruz, oraya yazamıyoruz ki" diye
> birileri (sen) silecek.

`_aggregate_choices` da doğrulandı — kullanıcının "toplu düğüm iki sağlayıcının
KESİŞİMİ" ölçümü kernel kaynağıyla birebir uyuşuyor:

```c
bitmap_or(tmp, handler->choices, handler->hidden_choices,
		PLATFORM_PROFILE_LAST);
bitmap_and(data->aggregate, tmp, data->aggregate,
		PLATFORM_PROFILE_LAST);
```

### 5.5 Rust'ta sysfs nöbetçisi — çalışan kod

`nix` 0.31 API'si:

```rust
fn poll(fds: &mut [PollFd], timeout: PollTimeout) -> Result<c_int>
impl PollFd { fn new(fd: BorrowedFd, events: PollFlags) -> Self;
              fn revents(&self) -> PollFlags; }
// PollFlags: POLLIN POLLPRI POLLOUT POLLERR POLLHUP POLLNVAL
// PollTimeout: NONE (sonsuz), ZERO, From<u16> (ms), TryFrom<Duration>
```

`crates/gu-core/src/nobetci.rs`:

```rust
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use nix::poll::{poll, PollFd, PollFlags, PollTimeout};

/// Tek bir sysfs attribute'unu POLLPRI ile izler.
///
/// ÖNEMLİ (ölçüldü 2026-07-31): taze fd'de okumadan poll edersen
/// POLLPRI|POLLERR anında ve sürekli döner -> %100 CPU. İlk okuma ŞART.
pub struct SysfsIzleyici {
    yol: PathBuf,
    dosya: std::fs::File,
    son: String,
}

impl SysfsIzleyici {
    pub fn ac(yol: impl AsRef<Path>) -> std::io::Result<Self> {
        let yol = yol.as_ref().to_path_buf();
        let mut dosya = std::fs::File::open(&yol)?;
        // 1) İLK OKUMA — of->event'i on->event ile eşitler.
        let mut son = String::new();
        dosya.read_to_string(&mut son)?;
        Ok(Self { yol, dosya, son: son.trim().to_string() })
    }

    /// Değişikliği bekler ve yeni değeri döndürür.
    /// timeout None ise süresiz bekler.
    pub fn bekle(&mut self, timeout: Option<std::time::Duration>) -> std::io::Result<Option<String>> {
        let t = match timeout {
            None => PollTimeout::NONE,
            Some(d) => PollTimeout::try_from(d).unwrap_or(PollTimeout::NONE),
        };

        loop {
            // 2) YALNIZ POLLPRI|POLLERR. POLLIN koyarsan hep uyanırsın.
            let mut fds = [PollFd::new(self.dosya.as_fd(), PollFlags::POLLPRI | PollFlags::POLLERR)];
            let n = match poll(&mut fds, t) {
                Ok(n) => n,
                Err(nix::errno::Errno::EINTR) => continue,   // sinyal: tekrar dene
                Err(e) => return Err(std::io::Error::from(e)),
            };
            if n == 0 {
                return Ok(None); // timeout
            }

            let re = fds[0].revents().unwrap_or(PollFlags::empty());
            if re.contains(PollFlags::POLLNVAL) || re.contains(PollFlags::POLLHUP) {
                // Düğüm kayboldu (modül unload / cihaz gitti). Yeniden aç.
                self.dosya = std::fs::File::open(&self.yol)?;
                let mut s = String::new();
                self.dosya.read_to_string(&mut s)?;
                self.son = s.trim().to_string();
                continue;
            }

            // 3) lseek(0) + oku — bunu yapmazsan bir sonraki poll anında döner.
            self.dosya.seek(SeekFrom::Start(0))?;
            let mut s = String::new();
            self.dosya.read_to_string(&mut s)?;
            let yeni = s.trim().to_string();

            if yeni != self.son {
                self.son = yeni.clone();
                return Ok(Some(yeni));
            }
            // Değer aynı ama event geldi (başkası aynı değeri yazdı) -> beklemeye dön.
        }
    }
}
```

`gud` içinde bunu bloklamayan hâle getirmek (tokio):

```rust
async fn sysfs_nobetci(conn: zbus::Connection, core: Arc<Mutex<Cekirdek>>) {
    // poll() bloklayan bir syscall -> ayrı bir blocking thread'e al.
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(16);

    std::thread::spawn(move || {
        // TOPLU DÜĞÜM — üç yazma yolunun üçünde de bildirim alan tek attribute.
        // (Buraya YAZAMIYORUZ, quiet yok; yalnız İZLEME noktası. Bkz. 06 §5.4.)
        let mut izl = SysfsIzleyici::ac("/sys/firmware/acpi/platform_profile").unwrap();
        loop {
            match izl.bekle(None) {
                Ok(Some(yeni)) => { let _ = tx.blocking_send(yeni); }
                Ok(None) => {}
                Err(e) => { tracing::error!("sysfs nöbetçi: {e}"); std::thread::sleep(Duration::from_secs(5)); }
            }
        }
    });

    while let Some(_tetik) = rx.recv().await {
        // Kim değiştirdi? Gerçek profili asus-wmi sınıf düğümünden GERİ OKU.
        let mut c = core.lock().await;
        let gercek = c.profil_oku().unwrap_or_default();
        let ttp    = c.ttp_oku().unwrap_or_default();
        // ... PropertiesChanged yay, tuzak 3b için yeniden dayat ...
    }
}
```

### 5.6 udev olayları — ne zaman poll yerine udev

`_notify_class_profile()` `kobject_uevent(&handler->dev.kobj, KOBJ_CHANGE)`
de çağırıyor → toplu düğüme yazma ve sürücü kaynaklı değişimler **udev
"change" olayı** olarak da görünüyor.

**Hangisi hangi durumda:**

| ihtiyaç | araç | neden |
|---|---|---|
| Tek bir attribute'un **değeri** değişti mi (profil, `ACAD/online`, `BAT1/status`) | **`poll(POLLPRI)`** | doğrudan, gecikmesiz, fd'ye bağlı |
| Cihaz **geldi/gitti** (hidraw takıldı, dGPU D3cold'dan çıktı, `hwmonN` yeniden numaralandı) | **udev / netlink** | poll edecek fd yok |
| `platform-profile-N` / `hwmonN` **indeksi değişti** | **udev** (`add`/`remove`) | tuzak 1'in tek güvenilir çözümü: yeniden `name` ile çöz |
| AC takıldı/çekildi | **ikisi de** — `poll` on `ACAD/online` daha basit | udev'de USB-C gürültüsü var (tuzak 9) |
| Fan RPM / sıcaklık telemetrisi | **hiçbiri** — periyodik okuma | hwmon `sysfs_notify` çağırmıyor |

`udev` crate (0.9.3) ile senkron dinleme:

```rust
use udev::{MonitorBuilder, EventType};

let mon = MonitorBuilder::new()?
    .match_subsystem("platform-profile")?     // sınıf adı
    .match_subsystem("power_supply")?
    .match_subsystem("hidraw")?
    .listen()?;

for olay in mon.iter() {
    match olay.event_type() {
        EventType::Add | EventType::Remove => {
            // İNDEKSLERİ ÇÖPE AT. Bir sonraki erişimde name ile yeniden çöz.
            cekirdek.dugum_onbellegini_temizle();
        }
        EventType::Change => {
            // Profil değişmiş olabilir; geri oku.
        }
        _ => {}
    }
}
```

tokio ile (tokio-udev 0.10.0) — `AsyncMonitorSocket` `Stream` uygular:

```rust
use tokio_udev::{MonitorBuilder, AsyncMonitorSocket};
use futures_util::StreamExt;

let mon: AsyncMonitorSocket = MonitorBuilder::new()?
    .match_subsystem("power_supply")?
    .listen()?
    .try_into()?;

tokio::pin!(mon);
while let Some(Ok(olay)) = mon.next().await {
    // Tuzak 9: KERNEL=="ACAD" ile filtrele; USB-C kaynakları da online=1 diyor.
    if olay.sysname() != "ACAD" { continue; }
    // ...
}
```

> **`RestrictAddressFamilies=` ile ilişki:** udev monitor `AF_NETLINK` soketi
> açıyor. §4.5'teki sertleştirmede `AF_NETLINK` **listede olmalı** yoksa
> `listen()` `EAFNOSUPPORT` ile patlar. asusd de tam olarak bu yüzden
> `RestrictAddressFamilies=AF_UNIX AF_NETLINK` yazmış.

### 5.7 `[ÖLÇÜM]` hwmon telemetrisi: `poll` yok

`asus`, `coretemp`, `asus_custom_fan_curve` hwmon sürücüleri `sysfs_notify()`
çağırmıyor `CIKARIM` (hwmon çekirdeği yalnız `hwmon_notify_event()` ile
alarm/limit attribute'larında bildirir; `fanN_input` / `tempN_input` için
bildirim yok). Telemetri için **periyodik okuma** şart.

Tavsiye edilen aralık: GUI açıkken 1 sn, kapalıyken 10 sn veya durdur.
`gud` telemetri döngüsünü GUI'nin abone olup olmamasına göre aç/kapa
(`org.freedesktop.DBus.Properties` `PropertiesChanged` aboneliği yoksa oku ama
yayınlama; ya da açık bir `TelemetriBasla()/Durdur()` metodu koy).

### Kaynaklar — §5
- `[ÖLÇÜM 2026-07-31]` yerel `select.poll` deneyi, kernel 7.1.5-1-cachyos
- https://raw.githubusercontent.com/torvalds/linux/master/fs/kernfs/file.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/platform_profile.c
- https://www.kernel.org/doc/html/latest/filesystems/sysfs.html
  (not: bu sayfa `poll`/`sysfs_notify` hakkında **hiçbir şey** demiyor —
  boşluğu kaynak kodu doldurdu)
- https://docs.rs/nix/0.31.3/nix/poll/index.html
- https://crates.io/api/v1/crates/udev · https://crates.io/api/v1/crates/tokio-udev

---

## 6. hidraw (Faz 4 — Aura)

### 6.1 `[ÖLÇÜM 2026-07-31]` Cihaz tablosu ve izinler

```
crw------- 1 root root 243, 0 /dev/hidraw0
crw------- 1 root root 243, 1 /dev/hidraw1
crw------- 1 root root 243, 2 /dev/hidraw2
crw------- 1 root root 243, 3 /dev/hidraw3
crw------- 1 root root 243, 4 /dev/hidraw4
crw------- 1 root root 243, 5 /dev/hidraw5
```

| node | DRIVER | HID_ID | HID_NAME | HID_PHYS |
|---|---|---|---|---|
| hidraw0 | logitech-djreceiver | 0003:0000046D:0000C54D | Logitech USB Receiver | usb-0000:00:14.0-6/input2 |
| hidraw1 | logitech-djreceiver | 0003:0000046D:0000C54D | Logitech USB Receiver | usb-0000:00:14.0-6/input0 |
| hidraw2 | logitech-djreceiver | 0003:0000046D:0000C54D | Logitech USB Receiver | usb-0000:00:14.0-6/input1 |
| **hidraw3** | **asus** | **0003:00000B05:000019B6** | **ITE Tech. Inc. ITE Device(8910)** | **usb-0000:00:14.0-4/input0** |
| hidraw4 | logitech-hidpp-device | 0003:0000046D:000040A9 | Logitech PRO X 2 | usb-0000:00:14.0-6/input2:1 |
| hidraw5 | hid-multitouch | 0018:00002808:00000219 | ASUF1209:00 2808:0219 | i2c-ASUF1209:00 |

> **`hidraw3` sabiti yazma.** Bu makinede üç Logitech hidraw node'u var ve
> alıcı takılı değilken hepsi kayboluyor → Aura'nın node'u `hidraw0`'a kayar.
> Tuzak 1 (`platform-profile-N` / `hwmonN`) burada da geçerli.
> **VID:PID (`0b05:19b6`) + DRIVER=`asus` ile çöz.**

Çözüm kodu (udev crate ile, tarama):

```rust
pub fn aura_hidraw_bul() -> anyhow::Result<PathBuf> {
    let mut num = udev::Enumerator::new()?;
    num.match_subsystem("hidraw")?;
    for dev in num.scan_devices()? {
        // hidraw -> hid ana cihazı; HID_ID orada.
        let Some(hid) = dev.parent_with_subsystem_devtype("hid", None)?
            .or_else(|| dev.parent()) else { continue };
        let Some(id) = hid.property_value("HID_ID").and_then(|s| s.to_str()) else { continue };
        // Biçim: BUS:VVVVVVVV:PPPPPPPP  (hex, 8 hane)
        let p: Vec<&str> = id.split(':').collect();
        if p.len() == 3
            && u32::from_str_radix(p[1], 16) == Ok(0x0B05)
            && u32::from_str_radix(p[2], 16) == Ok(0x19B6)
        {
            if let Some(node) = dev.devnode() {
                return Ok(node.to_path_buf());
            }
        }
    }
    anyhow::bail!("Aura hidraw cihazı (0b05:19b6) bulunamadı")
}
```

Alternatif, bağımlılıksız: `/sys/class/hidraw/hidraw*/device/uevent` içindeki
`HID_ID` satırını oku (yukarıdaki ölçüm tam olarak böyle alındı).

### 6.2 `hidapi` mi doğrudan ioctl mi

| | `hidapi` 2.6.6 | `nix` + doğrudan ioctl |
|---|---|---|
| Bağımlılık | C `hidapi` kütüphanesi (varsayılan `linux-static-hidraw`) **veya** `linux-native` özelliğiyle saf Rust | yalnız `nix` (zaten var) |
| Cihaz bulma | `HidApi::device_list()`, VID/PID filtresi hazır | elle (§6.1) — ama zaten udev ile yapıyorsun |
| Feature report | `send_feature_report()` / `get_feature_report()` | `HIDIOCSFEATURE` / `HIDIOCGFEATURE` |
| Değişken uzunluklu ioctl | kütüphane hallediyor | `_IOC(len)` makrosunu **elle kurman** gerekiyor |
| Hata mesajı | genel (`HidError`) | ham `errno` — **bu projede daha değerli** (`Sonuc::Reddedildi(errno)`) |
| Paket boyutu | +1 C kütüphanesi ya da +vendored kod | 0 |

**Tavsiye: `nix` + doğrudan ioctl.**

Gerekçeler bu projeye özgü:
1. `Sonuc` enum'u ham `errno` istiyor (`ENOTSUP 95`, `ENODEV 19`). hidapi bunu
   yutuyor.
2. Aura protokolü tersine mühendislikle çıkarılacak; **ham byte kontrolü** şart.
   `write()` mi `HIDIOCSFEATURE` mi ayrımı denenecek — hidapi bu ikisini
   `write()` / `send_feature_report()` diye ayırıyor ama arada kendi
   report-number mantığını uyguluyor, deney sonuçlarını bulandırır.
3. `gud` zaten root; hidapi'nin izin yönetimi katkı sağlamıyor.
4. Bir bağımlılık az.

hidapi'yi seçersen `features = ["linux-native"]` ile C bağımlılığından kurtul
(saf Rust hidraw backend'i).

### 6.3 `[ÖLÇÜM]` ioctl tanımları — `/usr/include/linux/hidraw.h` verbatim

```c
struct hidraw_report_descriptor {
	__u32 size;
	__u8 value[HID_MAX_DESCRIPTOR_SIZE];
};

struct hidraw_devinfo {
	__u32 bustype;
	__s16 vendor;
	__s16 product;
};

/* ioctl interface */
#define HIDIOCGRDESCSIZE	_IOR('H', 0x01, int)
#define HIDIOCGRDESC		_IOR('H', 0x02, struct hidraw_report_descriptor)
#define HIDIOCGRAWINFO		_IOR('H', 0x03, struct hidraw_devinfo)
#define HIDIOCGRAWNAME(len)     _IOC(_IOC_READ, 'H', 0x04, len)
#define HIDIOCGRAWPHYS(len)     _IOC(_IOC_READ, 'H', 0x05, len)
/* The first byte of SFEATURE and GFEATURE is the report number */
#define HIDIOCSFEATURE(len)    _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x06, len)
#define HIDIOCGFEATURE(len)    _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x07, len)
#define HIDIOCGRAWUNIQ(len)     _IOC(_IOC_READ, 'H', 0x08, len)
/* The first byte of SINPUT and GINPUT is the report number */
#define HIDIOCSINPUT(len)    _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x09, len)
#define HIDIOCGINPUT(len)    _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x0A, len)
/* The first byte of SOUTPUT and GOUTPUT is the report number */
#define HIDIOCSOUTPUT(len)    _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x0B, len)
#define HIDIOCGOUTPUT(len)    _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x0C, len)
#define HIDIOCREVOKE	      _IOW('H', 0x0D, int) /* Revoke device access */

#define HIDRAW_FIRST_MINOR 0
#define HIDRAW_MAX_DEVICES 64
/* number of reports to buffer */
#define HIDRAW_BUFFER_SIZE 64
```

`HIDIOCREVOKE` (0x0D) **yeni ve faydalı**: `gud` Aura'yı asusd'den devralırken
kendi fd'sini korumak isterse veya bir alt sürece fd geçirip sonra iptal etmek
isterse kullanılabilir. `CIKARIM:` bu projede muhtemelen gerekmez.

`read()`/`write()` semantiği (kernel hidraw.rst, verbatim alıntılar):
- `read()`: "will read a queued report received from the HID device" — USB'de
  INTERRUPT IN endpoint'inden gelir. Numaralı raporlarda **ilk byte rapor
  numarası**.
- `write()`: "will write a report to the device" — INTERRUPT OUT endpoint varsa
  oradan, yoksa control endpoint SET_REPORT ile. **İlk byte rapor numarası**
  (numarasız cihazda 0).
- `HIDIOCSFEATURE(len)`: control endpoint üzerinden feature report gönderir,
  ilk byte rapor numarası.

### 6.4 Rust'ta `nix` ile — çalışan kod

`nix`'in `ioctl_*!` makroları **sabit** boyut istiyor. `HIDIOCSFEATURE(len)`
uzunluğu çalışma zamanında değişebiliyor; iki yol var.

**Yol A — sabit boyutlu raporlar (Aura için yeterli, tavsiye edilen):**

```rust
use nix::{ioctl_read, ioctl_readwrite_buf, ioctl_write_buf};

// _IOR('H', 0x03, struct hidraw_devinfo)
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct HidrawDevinfo {
    pub bustype: u32,
    pub vendor: i16,
    pub product: i16,
}
ioctl_read!(hidraw_getrawinfo, b'H', 0x03, HidrawDevinfo);

// _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x06, len)  -> readwrite_buf, boyut runtime
ioctl_readwrite_buf!(hidraw_setfeature, b'H', 0x06, u8);
ioctl_readwrite_buf!(hidraw_getfeature, b'H', 0x07, u8);

use std::os::fd::AsRawFd;

pub fn feature_gonder(f: &std::fs::File, paket: &mut [u8]) -> nix::Result<i32> {
    // paket[0] = rapor numarası (Aura'da genellikle 0x5d)
    unsafe { hidraw_setfeature(f.as_raw_fd(), paket) }
}

pub fn devinfo(f: &std::fs::File) -> nix::Result<HidrawDevinfo> {
    let mut info = HidrawDevinfo::default();
    unsafe { hidraw_getrawinfo(f.as_raw_fd(), &mut info)? };
    Ok(info)
}
```

`ioctl_readwrite_buf!` tam olarak `_IOC(_IOC_WRITE|_IOC_READ, ty, nr, len)`
kodlamasını üretir ve `len`'i dilim uzunluğundan alır — `HIDIOCSFEATURE(len)`
makrosunun karşılığı budur.

**Yol B — düz `write()`** (INTERRUPT OUT varsa; ITE 8910'da denenmeli):

```rust
use std::io::Write;
let mut f = std::fs::OpenOptions::new().read(true).write(true).open(&yol)?;
f.write_all(&paket)?;   // paket[0] = rapor numarası
```

**Faz 4'ün ilk deneyi tam olarak "A mı B mi" olmalı.** asusctl'in `rog-aura`
crate'i, OpenRGB'nin ASUS ITE sürücüsü ve `rogauracore` üç ayrı referans; üçü de
aynı cihaz ailesi için farklı yol seçmiş olabilir.

### 6.5 İzinler — udev kuralı gerekli mi

`gud` root çalışıyorsa **hayır**, `crw------- root root` yeterli.

Ama iki senaryoda gerekir:
1. `gud`'u `User=gu606ax` ile ayrıcalıksız çalıştırmak istersen
   (`ProtectSystem` + `CAP_DAC_OVERRIDE` yerine grup izni daha temiz).
2. Geliştirme sırasında `cargo run` ile root olmadan denemek istersen.

`paket/99-gu606ax.rules` → `/usr/lib/udev/rules.d/99-gu606ax.rules`:

```
# ASUS Aura klavye denetleyicisi (ITE 8910) — gud'un erişimi
# HID_ID biçimi: BUS:VVVVVVVV:PPPPPPPP (hex)
KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", ATTRS{idProduct}=="19b6", \
    MODE="0660", GROUP="gu606ax", TAG+="uaccess"

# Not: TAG+="uaccess" oturumdaki AKTİF kullanıcıya ACL verir. Daemon için
# GROUP= yeterlidir; uaccess'i yalnız geliştirme için ekle, üretimde çıkar
# (kullanıcı doğrudan hidraw'a yazabilirse gud'un sahipliği delinir).
```

> **`gud` root kalsın (Faz 1-4).** Ayrıcalık düşürme cazip ama bu projede
> `/sys`'e yazma, RAPL, hidraw ve `HoldProfile` bir arada gerekiyor;
> capability'lerle bölmek erken optimizasyon. §4.5'teki systemd sertleştirmesi
> zaten saldırı yüzeyini daraltıyor.

### Kaynaklar — §6
- `[ÖLÇÜM]` `/usr/include/linux/hidraw.h`, `ls -l /dev/hidraw*`,
  `/sys/class/hidraw/*/device/uevent`
- https://www.kernel.org/doc/html/latest/hid/hidraw.html
- https://crates.io/api/v1/crates/hidapi (2.6.6, 2026-05-15)
- https://crates.io/api/v1/crates/nix (0.31.3, 2026-05-11)

---

## 7. Python GUI tarafı

### 7.1 `[ÖLÇÜM]` Kurulu sürümler ve ne demek

```
python-gobject 3.56.3    gtk4 4.22.4    libadwaita 1.9.2    python 3.14.6
gi.events.GLibEventLoopPolicy  -> VAR (içe aktarma başarılı)
python-dbus 1.4.0        (kurulu)
python-dbus-next         (kurulu DEĞİL)
```

`Adw-1.typelib` ve `Gtk-4.0.typelib` `/usr/lib/girepository-1.0/` altında mevcut.

### 7.2 D-Bus: `Gio.DBusProxy` — diğer iki seçeneğe karşı

| | `Gio.DBusProxy` (GLib) | `dbus-python` | `dbus-next` |
|---|---|---|---|
| Kurulu mu | **evet** (PyGObject ile gelir) | evet | hayır |
| GTK ana döngüsü | **doğal** — aynı GMainContext | `dbus.mainloop.glib` köprüsü gerekir | asyncio, ayrı köprü |
| async/await | **PyGObject 3.50+ ile doğrudan** | hayır (bloklar) | evet |
| Property cache + `g-properties-changed` | **hazır** | elle | elle |
| Bakım durumu | GLib ile birlikte | dbus-python "yeni projeler için önerilmez" (yaygın uyarı, `CIKARIM`) | aktif ama küçük |

**Karar: `Gio.DBusProxy`.** Ek bağımlılık yok, GTK döngüsüyle aynı, property
önbelleği ve değişim sinyali bedava.

`Gio.DBusProxy` API'si (lazka.github.io/pgi-docs):

```
new_for_bus(bus_type, flags, info, name, object_path, interface_name,
            cancellable, callback, *user_data)
new_for_bus_sync(bus_type, flags, info, name, object_path, interface_name,
                 cancellable)
new_for_bus_finish(res)

get_cached_property(property_name) -> GLib.Variant
call(method_name, parameters, flags, timeout_msec, cancellable, callback, *user_data)
call_sync(method_name, parameters, flags, timeout_msec, cancellable) -> GLib.Variant
call_finish(res) -> GLib.Variant

sinyal "g-properties-changed" (changed_properties: GLib.Variant,
                               invalidated_properties: [str])
sinyal "g-signal" (sender_name: str, signal_name: str, parameters: GLib.Variant)
```

### 7.3 Tam iskelet — Adw + asyncio + system bus

`gui/gu606ax/app.py`:

```python
import asyncio

import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.events import GLibEventLoopPolicy
from gi.repository import Adw, Gio, GLib, Gtk

BUS_NAME  = "org.gu606ax.Gud"
OBJ_PATH  = "/org/gu606ax/Gud"
IFACE     = "org.gu606ax.Platform"


class GudIstemci(GLib.Object):
    """gud ile tek temas noktası. Ekranda görünen her değer BURADAN gelir."""

    def __init__(self):
        super().__init__()
        self.proxy: Gio.DBusProxy | None = None
        self._dinleyiciler = []

    async def baglan(self):
        # callback parametresi verilmezse PyGObject awaitable döndürür (3.50+).
        self.proxy = await Gio.DBusProxy.new_for_bus(
            Gio.BusType.SYSTEM,
            Gio.DBusProxyFlags.NONE,      # property'leri yükle, sinyallere bağlan
            None,                          # info (GDBusInterfaceInfo)
            BUS_NAME,
            OBJ_PATH,
            IFACE,
            None,                          # cancellable
        )
        self.proxy.connect("g-properties-changed", self._on_props)
        self.proxy.connect("g-signal", self._on_signal)
        # daemon düşerse/gelirse:
        self.proxy.connect("notify::g-name-owner", self._on_owner)
        return self

    # --- okuma: DAİMA önbellekten, önbelleği daemon dolduruyor ---
    def profil(self) -> str:
        v = self.proxy.get_cached_property("Profile")
        return v.get_string() if v else "?"

    def epp(self) -> str:
        v = self.proxy.get_cached_property("Epp")
        return v.get_string() if v else "?"

    def etkin_profil(self) -> str:
        v = self.proxy.get_cached_property("EffectiveProfile")
        return v.get_string() if v else "?"

    def daemon_ayakta(self) -> bool:
        return self.proxy is not None and self.proxy.get_name_owner() is not None

    # --- yazma: metot çağrısı, property Set DEĞİL ---
    async def uygula_profil(self, profil: str) -> tuple[str, str]:
        # timeout 120 sn: polkit diyaloğu açılabilir (varsayılan 25 sn yetmez).
        sonuc = await self.proxy.call(
            "UygulaProfil",
            GLib.Variant("(s)", (profil,)),
            Gio.DBusCallFlags.NONE,
            120_000,
            None,
        )
        return sonuc.unpack()[0]

    # --- sinyaller ---
    def _on_props(self, proxy, changed: GLib.Variant, invalidated):
        d = changed.unpack()
        for cb in self._dinleyiciler:
            cb(d)

    def _on_signal(self, proxy, sender, signal_name, params):
        if signal_name == "DurumDegisti":
            alan, eski, yeni, kaynak = params.unpack()
            # "kaynak" alanı: değeri kimin değiştirdiği (gud/ppd/asusd/kernel)
            print(f"{alan}: {eski} -> {yeni}  (kaynak: {kaynak})")

    def _on_owner(self, proxy, pspec):
        ayakta = proxy.get_name_owner() is not None
        for cb in self._dinleyiciler:
            cb({"__daemon__": ayakta})

    def dinle(self, cb):
        self._dinleyiciler.append(cb)


class AnaPencere(Adw.ApplicationWindow):
    def __init__(self, app, istemci: GudIstemci):
        super().__init__(application=app, title="GU606AX")
        self.istemci = istemci
        self.set_default_size(520, 640)

        self.toasts = Adw.ToastOverlay()
        icerik = Adw.ToolbarView()
        icerik.add_top_bar(Adw.HeaderBar())

        sayfa = Adw.PreferencesPage()
        grup = Adw.PreferencesGroup(title="Güç profili")

        self.profil_satiri = Adw.ComboRow(
            title="Profil",
            model=Gtk.StringList.new(["quiet", "balanced", "performance"]),
        )
        self.profil_satiri.connect("notify::selected", self._profil_secildi)
        grup.add(self.profil_satiri)

        # ETKİ satırı: throttle_thermal_policy'den teyitli. Niyet değil.
        self.etki_satiri = Adw.ActionRow(title="Etkin (donanımdan teyitli)",
                                         subtitle="—")
        grup.add(self.etki_satiri)

        # Daemon yoksa/başka bir daemon alanı sahipleniyorsa uyarı bandı.
        self.banner = Adw.Banner(title="", revealed=False)

        sayfa.add(grup)
        kutu = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        kutu.append(self.banner)
        kutu.append(sayfa)
        icerik.set_content(kutu)
        self.toasts.set_child(icerik)
        self.set_content(self.toasts)

        istemci.dinle(self._guncelle)
        self._guncelle({})

    def _guncelle(self, _degisenler):
        if not self.istemci.daemon_ayakta():
            self.banner.set_title("gud çalışmıyor — değerler okunamıyor")
            self.banner.set_revealed(True)
            return
        self.banner.set_revealed(False)
        self.etki_satiri.set_subtitle(self.istemci.etkin_profil() or "—")

    def _profil_secildi(self, row, _pspec):
        secim = row.get_model().get_string(row.get_selected())
        # asyncio görevine referans TUT (asyncio zayıf referans tutuyor).
        self._gorev = asyncio.ensure_future(self._uygula(secim))

    async def _uygula(self, profil: str):
        sonuc, ayrinti = await self.istemci.uygula_profil(profil)
        if sonuc == "Uygulandi":
            self.toasts.add_toast(Adw.Toast(title=f"{profil} uygulandı"))
        elif sonuc == "YazildiEtkiYok":
            self.toasts.add_toast(Adw.Toast(title="Yazıldı ama etki yok"))
        elif sonuc == "GeriAlindi":
            self.toasts.add_toast(Adw.Toast(title=f"Geri alındı: {ayrinti}"))
        else:
            self.toasts.add_toast(Adw.Toast(title=f"Reddedildi: {ayrinti}"))


class Uygulama(Adw.Application):
    def __init__(self):
        super().__init__(application_id="org.gu606ax.Gui",
                         flags=Gio.ApplicationFlags.DEFAULT_FLAGS)
        self.istemci = GudIstemci()
        self._pencere = None

    def do_startup(self):
        Adw.Application.do_startup(self)
        self._baglanti_gorevi = asyncio.ensure_future(self.istemci.baglan())

    def do_activate(self):
        if self._pencere is None:
            self._pencere = AnaPencere(self, self.istemci)
        self._pencere.present()


def main():
    # ŞART: GLib olay döngüsünü asyncio'ya bağla. asyncio.run() KULLANMA.
    asyncio.set_event_loop_policy(GLibEventLoopPolicy())
    Uygulama().run(None)


if __name__ == "__main__":
    main()
```

PyGObject dokümanından iki verbatim uyarı:

> "Prefer starting your application using `Gio.Application` or
> `Gtk.Application` instead of `asyncio.run()`, which is incompatible."
>
> "Keep a reference to the tasks you create, as `asyncio` only maintains weak
> references to them."

İkinci uyarı gerçek bir hata kaynağı: `asyncio.ensure_future(...)` sonucunu
bir yere atamazsan görev çöp toplanıp **sessizce iptal olabilir**. Yukarıdaki
kodda `self._gorev` / `self._baglanti_gorevi` bunun için.

### 7.4 libadwaita 1.9.2'de kullanılabilecek widget'lar

`[ÖLÇÜM]` 1.9.2 kurulu → aşağıdakilerin hepsi mevcut:

| widget | since | GU606AX'te kullanımı |
|---|---|---|
| `AdwToolbarView` | 1.4 | ana düzen |
| `AdwPreferencesPage/Group/Row` | 1.0 | ayar sayfaları |
| `AdwSwitchRow` | 1.4 | "AC'de otomatik profil" |
| `AdwSpinRow` | 1.4 | şarj eşiği (%), RAPL (W) |
| `AdwComboRow` | 1.0 | profil, EPP seçimi |
| `AdwBanner` | 1.3 | "gud çalışmıyor", "asusd bu alanı sahipleniyor" |
| `AdwToast` / `AdwToastOverlay` | 1.0 | `Sonuc` geri bildirimi |
| `AdwStatusPage` | 1.0 | "dGPU sıcaklık sensörü yok" |
| `AdwNavigationView` / `AdwNavigationSplitView` | 1.4 | fan eğrisi editörüne geçiş |
| `AdwBreakpoint` / `AdwBreakpointBin` | 1.4 | dar pencere uyumu |
| `AdwSpinner` | 1.6 | polkit diyaloğu beklerken |
| `AdwDialog` / `AdwAlertDialog` | 1.5 | MUX değişimi onayı |
| `AdwSidebar` / `AdwViewSwitcherSidebar` | **1.9** | çok sayfalı panel |
| `AdwShortcutsDialog` | 1.8 | kısayol yardımı |
| `AdwWrapBox` | 1.7 | telemetri kartları |

### 7.5 "Arka planda çalış" davranışı

**Önemli mimari not:** bu uygulamada GUI'nin arka planda çalışmasına **gerek
yok** — tüm nöbet `gud`'da (00-STRATEJI.md §1). GUI kapalıyken profil doğru
kalır. Bu, G-Helper'dan (tek süreç, tepside durur) ayrıldığın yer ve doğrusu bu.

GUI yine de tepside durmak isterse üç seçenek:

1. **`Gtk.Application` + `hold()`** — pencere kapanınca uygulama kapanmasın:
   ```python
   self.hold()          # referans sayacını artır
   window.connect("close-request", lambda w: (w.set_visible(False), True)[1])
   ```
   Sorun: kullanıcı için "kapattım ama kapanmadı" sürprizi. Tepsi ikonu
   olmadan yapma.

2. **XDG Background portalı** — sandbox'lı çalışacaksa veya otomatik başlatma
   izni isteyecekse:
   ```
   org.freedesktop.portal.Background.RequestBackground(
       IN  parent_window s,
       IN  options a{sv},      # reason(s), autostart(b), commandline(as),
                               # dbus-activatable(b), handle_token(s)
       OUT handle o)
   Response: background(b), autostart(b)
   ```
   Native (Flatpak dışı) kurulumda gereksiz — `~/.config/autostart/*.desktop`
   yeterli. `[ÖLÇÜM]` `xdg-desktop-portal 1.22.1` + `xdg-desktop-portal-gnome 50.0`
   kurulu, yani portal yolu bu makinede kullanılabilir.

3. **Hiç arka planda kalma** (tavsiye edilen). GUI bir "görüntüleyici/ayarlayıcı".
   Kalıcı davranışı `gud` yapıyor.

### 7.6 `[ÖLÇÜM]` Wayland'de tepsi ikonu — bu makinede çalışır, ama uzantıya bağımlı

```
$ busctl --user list | grep StatusNotifier
org.kde.StatusNotifierWatcher   51278  gnome-shell  boogie  :1.117  user@1000.service
```

`org.kde.StatusNotifierWatcher` **gnome-shell tarafından sahipleniliyor** —
yani StatusNotifierItem (SNI) protokolü bu oturumda çalışıyor. Sebep:

```
~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com
```

kurulu (`[ÖLÇÜM]`). GNOME Shell 50.3, Wayland.

**Ama:**

- GNOME'un **kendi** resmî `status-icons@gnome-shell-extensions.gcampax.github.com`
  uzantısı da kurulu — o **XEmbed** (eski X11 tepsi) destekliyor,
  **AppIndicator/SNI desteklemiyor** ve destekleme planı yok. Wayland'de
  XEmbed yok → o uzantı senin işine yaramaz.
- `libayatana-appindicator` **kurulu değil** (`pacman -Q` → yok). Depolarda var
  (`extra/libayatana-appindicator 0.6.0`, `cachyos-extra-v3` da aynısı).

**Üç seçenek:**

| seçenek | artı | eksi |
|---|---|---|
| `libayatana-appindicator` (gi: `AyatanaAppIndicator3`) | kolay API, menü hazır | GTK3 tabanlı → GTK4 uygulamasında **ikinci toolkit** yüklenir, tema/ölçek uyumsuzluğu |
| **SNI'yi elle yayınla** (`org.kde.StatusNotifierItem` + `com.canonical.dbusmenu`) `Gio.DBusConnection.register_object` ile | bağımlılık yok, GTK4 saf kalır | dbusmenu protokolünü elle yazmak ~300 satır |
| **GNOME Shell uzantısı** (JS) + `gud`'a doğrudan D-Bus | Quick Settings'e gerçek entegrasyon, GNOME'un istediği yol | ayrı dil (GJS), ayrı sürüm/uyumluluk yükü |

`CIKARIM:` Faz 2 için **tepsi ikonu koyma.** GNOME Quick Settings zaten güç
profili gösteriyor ve `gud` ppd ile senkron (HoldProfile). Tepsi ihtiyacı
ortaya çıkarsa Faz 5+'ta GNOME Shell uzantısı en doğru yol — çünkü kullanıcının
gerçekten istediği şey "Quick Settings'te profil düğmesi", tepside bir ikon değil.

### Kaynaklar — §7
- https://pygobject.gnome.org/guide/asynchronous.html
- https://pygobject.gnome.org/news/pygobject-3-56.html
- https://gitlab.gnome.org/GNOME/pygobject/-/merge_requests/189 (asyncio entegrasyonu, 3.50'de geldi)
- https://lazka.github.io/pgi-docs/Gio-2.0/classes/DBusProxy.html
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/1.9/
- https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Background.html
- https://extensions.gnome.org/extension/615/appindicator-support/
- https://github.com/ubuntu/gnome-shell-extension-appindicator
- `[ÖLÇÜM]` `busctl --user list`, `pacman -Q`, `ls ~/.local/share/gnome-shell/extensions/`

---

## 8. Arch paketleme

### 8.1 `[ÖLÇÜM]` Dosya yerleri — kurulu paketlerden çıkarıldı

`pacman -Ql` çıktılarından:

| içerik | yol | kanıt |
|---|---|---|
| systemd unit | `/usr/lib/systemd/system/` | asusctl: `asusd.service`; ppd: `power-profiles-daemon.service`; supergfxctl: `supergfxd.service` |
| systemd preset | `/usr/lib/systemd/system-preset/` | supergfxctl: `supergfxd.preset` |
| udev kuralı | `/usr/lib/udev/rules.d/` | asusctl: `99-asusd.rules`; supergfxctl: `90-supergfxd-nvidia-pm.rules` |
| D-Bus bus politikası | `/usr/share/dbus-1/system.d/` | asusctl: `asusd.conf`; supergfxctl: `org.supergfxctl.Daemon.conf` |
| D-Bus activation | `/usr/share/dbus-1/system-services/` | ppd: `org.freedesktop.UPower.PowerProfiles.service` |
| polkit eylem | `/usr/share/polkit-1/actions/` | ppd: `power-profiles-daemon.policy` |
| polkit kural (JS) | `/usr/share/polkit-1/rules.d/` (dağıtım) · `/etc/polkit-1/rules.d/` (yönetici) | `50-default.rules` |
| ikili | `/usr/bin/` | `asusd`, `asusctl`, `supergfxd`, `powerprofilesctl` |
| config | `/etc/<ad>/` | asusctl: `/etc/asusd/` |

`/etc/udev/rules.d/` **paket için değil**, yönetici için. Paket
`/usr/lib/udev/rules.d/` kullanır.

### 8.2 PKGBUILD iskeleti

`paket/PKGBUILD`:

```bash
# Maintainer: <ad> <eposta>
pkgname=gu606ax
pkgver=0.1.0
pkgrel=1
pkgdesc="ASUS ROG Zephyrus G16 (GU606AX) için güç/fan/Aura kontrol daemon'u ve GUI"
arch=('x86_64')
url="https://github.com/<kullanici>/gu606ax"
license=('GPL-3.0-or-later')
depends=('dbus' 'polkit' 'systemd-libs' 'gcc-libs' 'glibc')
# GUI ayrı bir split paket olsun; daemon'u GUI'siz kurabilmelisin.
makedepends=('cargo' 'git')
optdepends=(
  'python-gobject: GTK4 arayüzü'
  'gtk4: GTK4 arayüzü'
  'libadwaita: GTK4 arayüzü'
)
backup=('etc/gu606ax/gud.toml')
install="${pkgname}.install"
source=("$pkgname-$pkgver.tar.gz::$url/archive/v$pkgver.tar.gz")
sha256sums=('SKIP')

prepare() {
    cd "$pkgname-$pkgver"
    export RUSTUP_TOOLCHAIN=stable
    # Bağımlılıkları önden indir -> build() tamamen çevrimdışı çalışabilir.
    cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
    cd "$pkgname-$pkgver"
    export RUSTUP_TOOLCHAIN=stable
    export CARGO_TARGET_DIR=target
    cargo build --frozen --release
}

check() {
    cd "$pkgname-$pkgver"
    export RUSTUP_TOOLCHAIN=stable
    # DONANIMA DOKUNAN TESTLER --ignored ile ayrılmış (bkz. 06 §9).
    # Paket derlemesinde YALNIZ sahte-sysfs testleri koşar.
    cargo test --frozen --release
}

package() {
    cd "$pkgname-$pkgver"

    install -Dm0755 target/release/gud "$pkgdir/usr/bin/gud"
    install -Dm0755 target/release/gu  "$pkgdir/usr/bin/gu"

    # systemd
    install -Dm0644 paket/gud.service \
        "$pkgdir/usr/lib/systemd/system/gud.service"

    # D-Bus bus politikası (ŞART — yoksa istemci gud'a mesaj gönderemez)
    install -Dm0644 paket/org.gu606ax.Gud.conf \
        "$pkgdir/usr/share/dbus-1/system.d/org.gu606ax.Gud.conf"

    # polkit eylemleri
    install -Dm0644 paket/org.gu606ax.gud.policy \
        "$pkgdir/usr/share/polkit-1/actions/org.gu606ax.gud.policy"

    # udev (Aura hidraw izni — gud root ise opsiyonel)
    install -Dm0644 paket/99-gu606ax.rules \
        "$pkgdir/usr/lib/udev/rules.d/99-gu606ax.rules"

    # varsayılan config
    install -Dm0644 paket/gud.toml "$pkgdir/etc/gu606ax/gud.toml"

    # GUI
    install -dm0755 "$pkgdir/usr/share/gu606ax"
    cp -r gui/gu606ax "$pkgdir/usr/share/gu606ax/"
    install -Dm0755 gui/gu606ax-gui "$pkgdir/usr/bin/gu606ax-gui"
    install -Dm0644 paket/org.gu606ax.Gui.desktop \
        "$pkgdir/usr/share/applications/org.gu606ax.Gui.desktop"

    install -Dm0644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
    install -Dm0644 00-STRATEJI.md "$pkgdir/usr/share/doc/$pkgname/00-STRATEJI.md"
}
```

`paket/gu606ax.install`:

```bash
post_install() {
    # udev kuralları: yalnız reload yeter, initramfs GEREKMEZ
    # (güç/hidraw olayları boot'tan sonra; bkz. ornek/99-asus-profil-oto.rules notu)
    udevadm control --reload-rules 2>/dev/null || true

    cat <<'EOF'
:: gud kurulmuş ama BAŞLATILMADI. Önce çakışan otomasyonu kaldır:
::   sudo systemctl disable --now asus-ppd-izle
::   sudo rm -f /etc/udev/rules.d/99-asus-profil-oto.rules
:: ve /etc/asusd/asusd.ron içinde:
::   change_platform_profile_on_ac: false
::   change_platform_profile_on_battery: false
::   platform_profile_linked_epp: false
:: Sonra:  sudo systemctl enable --now gud
:: Doğrula: systemctl is-active gud  (ve BİR REBOOT SONRASI TEKRAR)
EOF
}

post_upgrade() {
    udevadm control --reload-rules 2>/dev/null || true
}

pre_remove() {
    systemctl disable --now gud.service 2>/dev/null || true
}

post_remove() {
    udevadm control --reload-rules 2>/dev/null || true
}
```

> **`systemd.install` / `dbus` reload'u elle yazma.** Arch'ın `pacman` hook'ları
> (`/usr/share/libalpm/hooks/`) `systemd-daemon-reload`, `dbus-reload` ve
> `systemd-udev-reload` işini zaten yapıyor — `/usr/lib/systemd/system/` ve
> `/usr/share/dbus-1/` altına dosya koyduğun anda tetiklenir. `udevadm control
> --reload-rules` çağrısı yine de zararsız güvence.

### 8.3 `[ÖLÇÜM]` Bu makinede bir tuzak: `target-cpu=native`

`/etc/makepkg.conf.d/rust.conf` (CachyOS, verbatim):

```bash
RUSTFLAGS="-C opt-level=3 -C target-cpu=native"
DEBUG_RUSTFLAGS="-C debuginfo=2"
```

`/etc/makepkg.conf`:

```
BUILDENV=(!distcc color !ccache check !sign)
OPTIONS=(strip docs !libtool !staticlibs emptydirs zipman purge !debug lto !autodeps)
```

**`-C target-cpu=native` ile derlenen paket yalnız bu CPU'da (Panther Lake)
çalışır.** Kendi makinen için sorun değil; paketi başkasına verecek ya da AUR'a
koyacaksan PKGBUILD içinde ez:

```bash
build() {
    export RUSTUP_TOOLCHAIN=stable
    export CARGO_TARGET_DIR=target
    # AUR/dağıtım için: makine-özel bayrağı temizle
    export RUSTFLAGS="${RUSTFLAGS//-C target-cpu=native/}"
    cargo build --frozen --release
}
```

`OPTIONS`'ta `check` açık → `check()` fonksiyonun **her derlemede koşacak**.
Donanıma dokunan testleri `#[ignore]` ile ayırmanın somut sebebi bu (§9).

### 8.4 Split paket önerisi

```bash
pkgbase=gu606ax
pkgname=('gu606ax' 'gu606ax-gui')
```

Gerekçe: `gud` + `gu` yalnız `dbus`/`polkit`/`systemd`'ye bağlı; GUI ise
`python-gobject` + `gtk4` + `libadwaita` çekiyor. Sunucusuz/headless denemede
GUI bağımlılıklarını kurmak zorunda kalma. Ayrıca Faz 0'da GUI **henüz yok** —
split yapı fazlarla uyumlu.

### Kaynaklar — §8
- https://wiki.archlinux.org/title/Rust_package_guidelines
  (WebFetch Anubis nedeniyle engelli; `prepare()`/`build()` gövdesi
  WebSearch alıntısından: `cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"`,
  `cargo build --frozen --release --all-features`,
  `export RUSTUP_TOOLCHAIN=stable`, `export CARGO_TARGET_DIR=target`)
- `[ÖLÇÜM]` `/usr/share/pacman/PKGBUILD.proto`, `/etc/makepkg.conf`,
  `/etc/makepkg.conf.d/rust.conf`, `pacman -Ql asusctl|power-profiles-daemon|supergfxctl`

---

## 9. Test

### 9.1 Kök yol enjeksiyonu — donanıma dokunan kodu test edilebilir yapma

**Tek kural:** `gu-core` içinde `"/sys/..."` diye başlayan **hiçbir sabit
olmayacak.** Her yol bir `kok: PathBuf` üzerine kurulacak.

```rust
// crates/gu-core/src/lib.rs
use std::path::{Path, PathBuf};

pub struct Cekirdek {
    kok: PathBuf,   // üretimde "/", testte tempdir
}

impl Cekirdek {
    pub fn yeni(kok: impl AsRef<Path>) -> std::io::Result<Self> {
        Ok(Self { kok: kok.as_ref().to_path_buf() })
    }

    fn yol(&self, goreli: &str) -> PathBuf {
        // goreli DAİMA "sys/..." ile başlar (baştaki / OLMADAN),
        // yoksa PathBuf::join mutlak yolu kökün yerine geçirir. Klasik hata.
        debug_assert!(!goreli.starts_with('/'), "göreli yol bekleniyor: {goreli}");
        self.kok.join(goreli)
    }

    /// platform-profile-N'i DAİMA name ile çöz. İndeks önbelleğe ALINMAZ.
    pub fn profil_dugumu(&self, surucu_adi: &str) -> std::io::Result<PathBuf> {
        let sinif = self.yol("sys/class/platform-profile");
        for giris in std::fs::read_dir(&sinif)? {
            let d = giris?.path();
            let ad = std::fs::read_to_string(d.join("name"))?;
            if ad.trim() == surucu_adi {
                return Ok(d.join("profile"));
            }
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("platform-profile sağlayıcısı bulunamadı: {surucu_adi}"),
        ))
    }
}
```

### 9.2 Sahte sysfs ağacı

```rust
// crates/gu-core/tests/sahte_sysfs.rs
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

pub struct SahteSysfs {
    pub dir: TempDir,
}

impl SahteSysfs {
    pub fn yeni() -> Self { Self { dir: TempDir::new().unwrap() } }

    pub fn kok(&self) -> &Path { self.dir.path() }

    pub fn dosya(&self, goreli: &str, icerik: &str) -> PathBuf {
        let p = self.dir.path().join(goreli);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, icerik).unwrap();
        p
    }

    /// GU606AX'in 2026-07-30 ölçülmüş durumunu birebir kurar.
    pub fn gu606ax() -> Self {
        let s = Self::yeni();
        // İndeksleri KASITLI olarak belge ile TERS kur: koda "0 = asus-wmi"
        // varsayımı sızmışsa test patlasın.
        s.dosya("sys/class/platform-profile/platform-profile-0/name", "SoC Power Slider\n");
        s.dosya("sys/class/platform-profile/platform-profile-0/profile", "balanced\n");
        s.dosya("sys/class/platform-profile/platform-profile-0/choices", "low-power balanced performance\n");
        s.dosya("sys/class/platform-profile/platform-profile-1/name", "asus-wmi\n");
        s.dosya("sys/class/platform-profile/platform-profile-1/profile", "quiet\n");
        s.dosya("sys/class/platform-profile/platform-profile-1/choices", "quiet balanced performance\n");

        s.dosya("sys/firmware/acpi/platform_profile", "custom\n");
        s.dosya("sys/firmware/acpi/platform_profile_choices", "balanced performance\n");
        s.dosya("sys/devices/platform/asus-nb-wmi/throttle_thermal_policy", "2\n");

        for cpu in 0..16 {
            s.dosya(&format!("sys/devices/system/cpu/cpu{cpu}/cpufreq/energy_performance_preference"), "performance\n");
        }

        s.dosya("sys/class/powercap/intel-rapl:0/name", "package-0\n");
        s.dosya("sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw", "110000000\n");
        s.dosya("sys/class/powercap/intel-rapl:0/constraint_1_power_limit_uw", "110000000\n");
        s.dosya("sys/class/powercap/intel-rapl:0/constraint_2_power_limit_uw", "239000000\n");

        s.dosya("sys/class/power_supply/ACAD/type", "Mains\n");
        s.dosya("sys/class/power_supply/ACAD/online", "1\n");
        s.dosya("sys/class/power_supply/BAT1/type", "Battery\n");
        s.dosya("sys/class/power_supply/BAT1/charge_full", "5710000\n");
        s.dosya("sys/class/power_supply/BAT1/charge_full_design", "5650000\n");
        s.dosya("sys/class/power_supply/BAT1/charge_control_end_threshold", "80\n");
        // TUZAK 9: USB-C kaynakları da online bildiriyor
        s.dosya("sys/class/power_supply/ucsi-source-psy-USBC000:001/type", "USB\n");
        s.dosya("sys/class/power_supply/ucsi-source-psy-USBC000:001/online", "1\n");
        s.dosya("sys/class/power_supply/ucsi-source-psy-USBC000:002/type", "USB\n");
        s.dosya("sys/class/power_supply/ucsi-source-psy-USBC000:002/online", "0\n");

        // hwmon — numaralar ölçülmüş sırayla, ama koda sızmamalı
        for (n, ad) in [(0,"ACAD"),(1,"acpi_fan"),(2,"acpitz_0"),(3,"BAT1"),
                        (4,"nvme"),(5,"nvme"),(6,"asus"),(7,"asus_custom_fan_curve"),
                        (8,"coretemp"),(9,"ucsi_source_psy_USBC000:001"),
                        (10,"iwlwifi_1_8"),(11,"ucsi_source_psy_USBC000:002")] {
            s.dosya(&format!("sys/class/hwmon/hwmon{n}/name"), &format!("{ad}\n"));
        }
        s.dosya("sys/class/hwmon/hwmon6/fan1_input", "2100\n");
        s.dosya("sys/class/hwmon/hwmon6/fan2_input", "1900\n");
        s.dosya("sys/class/hwmon/hwmon8/temp1_input", "52000\n");

        // asus_armoury — 5 okunur, 6 ENODEV (ENODEV'i test edemeyiz;
        // "dosya yok" ile temsil ediyoruz, kod ikisini de aynı ele almalı)
        s.dosya("sys/class/firmware-attributes/asus-armoury/attributes/dgpu_disable/current_value", "1\n");
        s.dosya("sys/class/firmware-attributes/asus-armoury/attributes/gpu_mux_mode/current_value", "1\n");
        s.dosya("sys/class/firmware-attributes/asus-armoury/attributes/nv_base_tgp/current_value", "95\n");
        s.dosya("sys/class/firmware-attributes/asus-armoury/attributes/charge_mode/current_value", "50\n");
        s.dosya("sys/class/firmware-attributes/asus-armoury/attributes/boot_sound/current_value", "0\n");
        s
    }
}

#[test]
fn dugum_name_ile_cozulur_indeks_ile_degil() {
    let s = SahteSysfs::gu606ax();
    let c = gu_core::Cekirdek::yeni(s.kok()).unwrap();
    let yol = c.profil_dugumu("asus-wmi").unwrap();
    assert!(yol.ends_with("platform-profile-1/profile"));
    assert_eq!(std::fs::read_to_string(&yol).unwrap().trim(), "quiet");
}

#[test]
fn ac_durumu_yalniz_mains_tipini_sayar() {
    let s = SahteSysfs::gu606ax();
    let c = gu_core::Cekirdek::yeni(s.kok()).unwrap();
    // İki USB-C kaynağı da online=1 olsa bile sonuç ACAD'a bağlı olmalı
    assert!(c.ac_online().unwrap());
    std::fs::write(s.kok().join("sys/class/power_supply/ACAD/online"), "0\n").unwrap();
    assert!(!c.ac_online().unwrap(), "USB-C kaynakları AC sanıldı — tuzak 9");
}

#[test]
fn fan_duty_kafese_oturur() {
    // floor(yüzde * 255 / 100) kafesi. Oku-düzenle-yaz döngüsü eğriyi
    // aşağı yürütmemeli (tuzak 4).
    for yuzde in 0..=100u32 {
        let raw = (yuzde * 255 / 100) as u8;
        let geri = (raw as u32 * 100 / 255) as u32;
        let tekrar = (geri * 255 / 100) as u8;
        assert_eq!(raw, tekrar, "yüzde={yuzde} kafeste sabit kalmıyor");
    }
}
```

**Sahte ağacın sınırı — dürüst ol:**

| gerçek sysfs davranışı | tempdir'de taklit edilebilir mi |
|---|---|
| `name` ile çözme, indeks kayması | **evet** |
| Değer okuma/yazma | **evet** |
| `ENOTSUP` (errno 95) yazmada | **hayır** — dosya sistemi kabul eder |
| `ENODEV` (errno 19) okumada | kısmen — "dosya yok" ile temsil et |
| `poll(POLLPRI)` bildirimi | **hayır** — kernfs olayı yok |
| "yazma tuttu ama etki yok" | **hayır** — bu tam olarak donanım testinin konusu |
| `charge_control_end_threshold`'un EC'de kalıcı olması | **hayır** |

Bu yüzden `Sonuc::YazildiEtkiYok` ve `Sonuc::GeriAlindi` yolları **yalnız
gerçek makinede** doğrulanabilir. Sahte ağaç bunları test etmez, **enjekte
edilebilir bir "yazma arkası" (writeback) sahtesi** test eder:

```rust
/// Testte "yazdım ama geri okuduğumda başka şey var" senaryosunu kurmak için.
pub trait Yazici {
    fn yaz(&mut self, yol: &Path, deger: &str) -> std::io::Result<()>;
    fn oku(&self, yol: &Path) -> std::io::Result<String>;
}

/// Yazımı kabul eder ama 1 okumada sonra eski değere döner (tuzak 3b taklidi).
pub struct EzenYazici { pub ezen_deger: String, pub kalan: u32 }
```

### 9.3 Gerçek makinede entegrasyon testi — güvenli koşum

```rust
// crates/gu-core/tests/donanim.rs
// Bu dosyadaki her test #[ignore]. Paket derlemesinde koşmaz.
// Elle:  cargo test --test donanim -- --ignored --test-threads=1

#[test]
#[ignore = "gerçek donanım"]
fn olculmus_gercekler_hala_gecerli() {
    let c = gu_core::Cekirdek::yeni("/").unwrap();

    // 1. ACPI toplu düğümünde quiet YOK
    let toplu = std::fs::read_to_string("/sys/firmware/acpi/platform_profile_choices").unwrap();
    assert!(!toplu.split_whitespace().any(|x| x == "quiet"),
        "REGRESYON: toplu düğümde artık quiet VAR — kernel değişmiş, 01/02 belgelerini güncelle");

    // 2. asus-wmi düğümünde quiet VAR
    let dugum = c.profil_dugumu("asus-wmi").unwrap();
    let secenekler = std::fs::read_to_string(dugum.with_file_name("choices")).unwrap();
    assert!(secenekler.split_whitespace().any(|x| x == "quiet"));

    // 3. ppt_pl1_spl ve kardeşleri ENODEV
    for attr in ["ppt_pl1_spl", "ppt_pl2_sppt", "ppt_pl3_fppt",
                 "nv_dynamic_boost", "nv_temp_target", "nv_tgp"] {
        let p = format!("/sys/class/firmware-attributes/asus-armoury/attributes/{attr}/current_value");
        let r = std::fs::read_to_string(&p);
        assert!(r.is_err(), "REGRESYON: {attr} artık okunuyor — yeni kol açılmış!");
    }

    // 4. dGPU sıcaklık sensörü yok
    assert!(c.dgpu_sicakligi().is_none(),
        "SÜRPRİZ: dGPU sıcaklık sensörü çıkmış — telemetri genişletilebilir");

    // 5. ACAD type=Mains, USB-C kaynakları değil
    assert_eq!(std::fs::read_to_string("/sys/class/power_supply/ACAD/type").unwrap().trim(), "Mains");
}

#[test]
#[ignore = "YAZAR — profili değiştirir, sonra geri alır"]
fn profil_yazimi_etkiyi_dogruluyor() {
    let mut c = gu_core::Cekirdek::yeni("/").unwrap();

    // ÖNCE mevcut durumu kaydet; test bittiğinde geri yükle.
    let onceki = c.profil_oku().unwrap();
    let onceki_epp = c.epp_oku().unwrap();
    let _geri = scopeguard::guard((), |_| {
        let mut c = gu_core::Cekirdek::yeni("/").unwrap();
        let _ = c.profil_yaz(&onceki);
        let _ = c.epp_yaz(&onceki_epp);
    });

    let sonuc = c.profil_yaz("quiet").unwrap();
    assert!(matches!(sonuc, gu_core::Sonuc::Uygulandi));

    // ETKİ doğrulaması: değer değil, ttp.
    assert_eq!(c.ttp_oku().unwrap(), "2", "profil quiet ama ttp 2 değil");

    // Tuzak 3b: 2 saniye sonra hâlâ öyle mi?
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert_eq!(c.ttp_oku().unwrap(), "2", "GeriAlindi: biri üstüne yazdı");
}
```

**Güvenlik kuralları (gerçek makine testleri için):**

1. **Her yazan test kendi durumunu geri yükler.** `scopeguard` veya
   `Drop` ile — panik hâlinde bile çalışmalı.
2. **`--test-threads=1`.** İki test aynı anda profil yazarsa ikisi de yanlış
   sonuç görür. Alternatif: `serial_test` crate'i ile `#[serial]`.
3. **`#[ignore]` zorunlu.** `/etc/makepkg.conf` `OPTIONS`'ta `check` **açık**
   (`[ÖLÇÜM]`) — ignore etmezsen paket derlerken makinenin profili değişir.
4. **MUX / `gpu_mux_mode` / `dgpu_disable` yazan test YOK.** Faz 5'e kadar
   otomatik test bunlara dokunmasın; elle, gözle, tek seferlik.
5. **`gud` çalışırken donanım testi koşturma.** İkisi aynı düğüme yazar,
   `GeriAlindi` yanlış pozitif verir. Test başında
   `systemctl is-active gud` kontrol et, aktifse `assert!`'la reddet:
   ```rust
   assert!(!std::process::Command::new("systemctl")
       .args(["is-active", "--quiet", "gud"]).status().unwrap().success(),
       "gud çalışıyor — donanım testinden önce durdur");
   ```

### 9.4 D-Bus arayüzünün testi — gerçek bus'a dokunmadan

zbus'ın `p2p` özelliği ile bus daemon'suz noktadan noktaya bağlantı kurulur;
`gud`'un arayüzü sahte bir `Cekirdek` ile ayağa kaldırılıp test istemcisinden
çağrılabilir. Alternatif: `dbus-run-session` ile geçici bir **session** bus
açıp `gud`'u oraya bağlamak (system bus yerine) — `Connection::system()`
çağrısını `Cekirdek` gibi enjekte edilebilir yap:

```rust
pub enum BusSecimi { Sistem, Ozel(zbus::Connection) }
```

polkit tarafı testte devre dışı bırakılmalı; `Yetkilendirici` trait'i:

```rust
#[async_trait::async_trait]
pub trait Yetkilendirici: Send + Sync {
    async fn izin_var_mi(&self, hdr: &Header<'_>, action: &str) -> zbus::fdo::Result<()>;
}
pub struct PolkitYetkilendirici(AuthorityProxy<'static>);
pub struct HerZamanIzinVer;    // yalnız test
```

### Kaynaklar — §9
- https://crates.io/api/v1/crates/tempfile
- `[ÖLÇÜM]` `/etc/makepkg.conf` (`OPTIONS=(... check ...)`)
- Desen kaynağı: `00-STRATEJI.md` §7 (donanım gerçekleri regresyon paketi)

---

## 10. Çelişkiler — kaynak X diyor, bu makinede Y ölçüldü

### 10.1 "inotify sysfs'te çalışmaz"

**Kaynak iddiası (yaygın internet bilgisi):** sysfs inotify desteklemez.

**Kernel kaynağı:** yarı doğru. `kernfs_notify_workfn()`
`fsnotify_inode(inode, FS_MODIFY)` çağırıyor → **inotify çalışır.** Ama
`kernfs_fop_write_iter()` **hiçbir fsnotify çağrısı içermiyor** → **düz bir
userspace yazması olay üretmez.**

**Doğru ifade:** sysfs'te inotify, `poll(POLLPRI)` ile **aynı** tetikleyiciye
bağlı: sürücünün `sysfs_notify()` çağrısı. `platform_profile` bunu çağırdığı
için asusd'nin inotify izlemesi (kullanıcının 02'de ölçtüğü davranış) doğru
çalışıyor. hwmon `fanN_input` çağırmadığı için orada ikisi de işe yaramaz.

### 10.2 `04-sysfs-haritasi.md`'deki `platform-profile-N` numaraları

**Belge (2026-07-30):** `platform-profile-0 = SoC Power Slider`,
`platform-profile-1 = asus-wmi`.

**`[ÖLÇÜM 2026-07-31]`:** tam tersi.

**Çelişki değil, tuzağın kendisi.** Belge zaten "numaralara güvenme" diyor.
Yeni olan: **belgedeki örnek çıktının kendisi de artık yanlış** — belgeyi
okuyan biri örneği kopyalarsa yanlış düğüme yazar. `04`'e bir not düşülmeli:
"aşağıdaki numaralar 2026-07-30'a ait ve o günden beri değişti".

### 10.3 asusctl polkit kullanmıyor

**Beklenti:** bir sistem daemon'u polkit ile yetkilendirir.

**`[ÖLÇÜM]`:** `pacman -Ql asusctl | grep polkit` → **boş.** asusd yetkilendirmeyi
D-Bus grup politikasına (`adm`, `sudo`, `users`, `wheel`) bırakmış.

**Sonuç:** asusd'yi polkit için referans alma; **ppd'yi al** (hem `.policy`
dosyası hem `context="default"` bus politikası var).

### 10.4 zbus dokümanı vs ölçüm: `poll` öncesi okuma

**docs / kernel kaynak özeti:** `kernfs_fop_open` içinde
`of->event = atomic_read(&of_on(of)->event);` var (raw.githubusercontent
özetleyicisinin verdiği satır) — bu doğruysa taze fd'de `poll` **beklemeli.**

**`[ÖLÇÜM 2026-07-31]`:** taze fd'de `poll` **anında ve sürekli**
`POLLPRI|POLLERR` dönüyor (üç ardışık `poll`, altı farklı attribute).

**Hangisi doğru:** ölçüm. `CIKARIM:` ya bu kernelde (7.1.5-cachyos) o atama
yok/farklı, ya da özetleyici `kernfs_fop_read_iter`'daki satırı
`kernfs_fop_open`'a atfetti. **Kodun davranışı ölçüme göre yazılmalı:
poll'dan önce oku.** Bu zaten her iki durumda da doğru olan davranış.

### 10.5 GNOME'un resmî tepsi uzantısı SNI desteklemiyor

**Beklenti:** GNOME 49+'ta tepsi ikonları için resmî bir çözüm var.

**Gerçek:** `status-icons@gnome-shell-extensions` **XEmbed** (X11) destekliyor,
AppIndicator/SNI'yi **desteklemiyor ve destekleme planı yok**. Wayland'de XEmbed
yok → resmî uzantı Wayland'de tepsi ikonu sağlamıyor.

**`[ÖLÇÜM]`:** bu makinede SNI çalışıyor ama **üçüncü parti**
`appindicatorsupport@rgcjonas.gmail.com` uzantısı sayesinde. Bu bir dağıtım
garantisi değil — kullanıcı uzantıyı kaldırırsa tepsi ikonun kaybolur.

---

## 11. Bu araştırmanın strateji belgesini değiştirmesi gereken yerler

### 11.1 `00-STRATEJI.md` §5: yazılabilir property'ler kaldırılmalı

Şu anki taslak:

```
org.gu606ax.Platform
  property  Profile            s   quiet|balanced|performance   yazılabilir
  property  Epp                s                                yazılabilir
```

**Değişsin:** `Profile` ve `Epp` **salt okunur** olsun; yazma
`UygulaProfil(s) → (s,s)` ve `UygulaEpp(s) → (s,s)` metotlarıyla yapılsın.
Üç gerekçe §2.5'te (polkit zaman aşımı, `Sonuc` dönüşü, header erişimi).

### 11.2 `00-STRATEJI.md` §8 açık ucu kapandı: yeniden dayatma periyodu

Açık soru: *"`gud`'un yeniden dayatma periyodu: sabit aralık mı, yoksa yalnız
inotify olayında mı?"*

**Cevap: ikisi de, ama olay kaynağı inotify değil `poll(POLLPRI)`, ve izlenen
düğüm `/sys/firmware/acpi/platform_profile`** (§5.4 — üç yazma yolunun üçünde de
bildirim alan tek attribute).

- **Olay tabanlı:** toplu düğüm `POLLPRI` → anında geri oku + gerekirse dayat.
  ppd/asusd/GNOME kaynaklı her değişimi yakalar.
- **Zamanlayıcı yine gerekli:** tuzak 3b'de asusd EPP'yi *asenkron* değiştiriyor
  ve EPP düğümü (`cpufreq/energy_performance_preference`) `sysfs_notify()`
  çağırmıyor `CIKARIM` → EPP değişimi olay üretmez. **EPP için periyodik geri
  okuma şart.**
- Önerilen: profil = olay tabanlı (+ yazımdan sonra 250 ms / 2 s teyit),
  EPP = 10 sn periyodik geri okuma.

### 11.3 Faz 2'ye "tepsi ikonu" koyma

§7.6: SNI çalışıyor ama bir kullanıcı uzantısına bağımlı, ve GTK3
(`libayatana-appindicator`) çekmek GTK4 uygulamasına ikinci toolkit yükler.
GNOME Quick Settings zaten güç profilini gösteriyor ve `gud` `HoldProfile` ile
onunla senkron. Tepsi isteği çıkarsa doğru çözüm **GNOME Shell uzantısı**, Faz 5+.

### 11.4 `gud.service` sertleştirmesinde dört satır kritik

§4.5: `PrivateDevices=false`, `ProtectKernelTunables=false`,
`ReadWritePaths=/sys/`, `RestrictAddressFamilies=AF_UNIX AF_NETLINK`.
Bunlar unutulursa hidraw / sysfs yazma / udev **sessizce** çalışmaz.
Faz 1'in bitiş kriterine ekle: *"unit sertleştirmesi açıkken profil yazımı ve
udev olayı testi geçiyor."*

### 11.5 Faz 0'ın bitiş kriterine bir madde daha

Mevcut: *"100 ardışık profil değişiminde sıfır yanlış düğüm yazımı."*

Ekle: *"`gu izle` komutu `/sys/firmware/acpi/platform_profile` üzerinde
`poll(POLLPRI)` ile 10 dakika boyunca %0 CPU kullanıyor."* Bu, §5.1'deki
busy-loop tuzağına düşülmediğinin tek gözlemlenebilir kanıtı.

---

## 12. Açık sorular — ölçülmedi, uydurulmadı

1. **`#[zbus(header)]` property setter'da çalışıyor mu?** Doküman "method
   parameter attributes" diyor. Metot yaklaşımını seçtiğimiz için kritik değil,
   ama kesin cevap bir mikro-testle alınır.
2. **`auth_admin_keep` geçici yetkisi `system-bus-name` subject'iyle ne kadar
   yaşıyor?** GUI kapanıp açıldığında tekrar mı soruyor? `pkcheck` ile ölçülmeli.
3. **`_store_and_notify()` gerçekten `_notify_class_profile()` çağırıyor mu?**
   `platform_profile_store()` içinde çağrıldığı görüldü ama fonksiyonun gövdesi
   bu oturumda birebir okunmadı. §5.4 tablosunun ikinci satırı buna dayanıyor.
4. **hwmon `fanN_input`/`tempN_input` `sysfs_notify()` çağırıyor mu?** `CIKARIM`
   hayır. Bir `poll` deneyiyle (fan hızlanırken) ölçülebilir.
5. **cpufreq `energy_performance_preference` `sysfs_notify()` çağırıyor mu?**
   §11.2'nin dayanağı. `CIKARIM` hayır — doğrulanmalı.
6. **ITE 8910 Aura: `write()` mi `HIDIOCSFEATURE` mi?** Faz 4'ün ilk deneyi.
7. **`DeviceAllow=char-hidraw rw` + `DevicePolicy=closed` kombinasyonu
   `/dev/hidraw3`'ü açık bırakıyor mu?** systemd 261'de test edilmedi.
8. **`gud`'u `User=` ile ayrıcalıksız çalıştırmak mümkün mü?** RAPL + sysfs +
   hidraw + `HoldProfile` bir arada gerekiyor; hangi capability seti yeter,
   ölçülmedi. Faz 1-4 için root kalması önerildi.

---

## 13. Tüm kaynaklar (tekrarsız)

**crates.io API** (2026-07-31 sorgulandı):
- https://crates.io/api/v1/crates/zbus — 5.18.0 / 2026-07-17
- https://crates.io/api/v1/crates/zbus_polkit — 5.0.0 / 2024-10-21
- https://crates.io/api/v1/crates/zbus_polkit/5.0.0/dependencies — `zbus ^5.0.0`
- https://crates.io/api/v1/crates/tokio — 1.53.1 / 2026-07-20
- https://crates.io/api/v1/crates/sd-notify — 0.5.0 / 2026-03-09
- https://crates.io/api/v1/crates/nix — 0.31.3 / 2026-05-11
- https://crates.io/api/v1/crates/rustix — 1.1.4 / 2026-02-22
- https://crates.io/api/v1/crates/udev — 0.9.3 / 2025-01-23
- https://crates.io/api/v1/crates/tokio-udev — 0.10.0 / 2025-10-08
- https://crates.io/api/v1/crates/hidapi — 2.6.6 / 2026-05-15
- https://crates.io/api/v1/crates/tempfile — 3.27.0 / 2026-03-11

**docs.rs:**
- https://docs.rs/zbus/5.18.0/zbus/index.html
- https://docs.rs/zbus/5.18.0/zbus/attr.interface.html
- https://docs.rs/zbus/latest/zbus/connection/struct.Builder.html
- https://docs.rs/zbus/latest/zbus/object_server/struct.ObjectServer.html
- https://docs.rs/zbus/latest/zbus/object_server/struct.InterfaceRef.html
- https://docs.rs/zbus/latest/zbus/fdo/struct.DBusProxy.html
- https://docs.rs/zbus_polkit/5.0.0/zbus_polkit/policykit1/struct.AuthorityProxy.html
- https://docs.rs/zbus_polkit/5.0.0/zbus_polkit/policykit1/struct.Subject.html
- https://docs.rs/zbus_polkit/5.0.0/src/zbus_polkit/policykit1.rs.html
- https://docs.rs/nix/0.31.3/nix/poll/index.html
- https://docs.rs/sd-notify/latest/sd_notify/

**Kernel:**
- https://raw.githubusercontent.com/torvalds/linux/master/fs/kernfs/file.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/platform_profile.c
- https://www.kernel.org/doc/html/latest/hid/hidraw.html
- https://www.kernel.org/doc/html/latest/filesystems/sysfs.html

**systemd / polkit / D-Bus:**
- https://man7.org/linux/man-pages/man5/systemd.service.5.html
- https://man7.org/linux/man-pages/man5/systemd.target.5.html
- https://manpages.debian.org/experimental/policykit-1/polkit.8.en.html

**GNOME / Python:**
- https://pygobject.gnome.org/guide/asynchronous.html
- https://pygobject.gnome.org/news/pygobject-3-56.html
- https://gitlab.gnome.org/GNOME/pygobject/-/merge_requests/189
- https://lazka.github.io/pgi-docs/Gio-2.0/classes/DBusProxy.html
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/1.9/
- https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Background.html
- https://extensions.gnome.org/extension/615/appindicator-support/
- https://github.com/ubuntu/gnome-shell-extension-appindicator
- https://github.com/keithvassallomt/status-tray

**Arch:**
- https://wiki.archlinux.org/title/Rust_package_guidelines *(WebFetch Anubis ile
  engelli; içerik WebSearch alıntısıyla alındı)*
- https://gitlab.com/asus-linux/asusctl (Makefile — kurulum yolları)

**Erişilemeyen kaynaklar (bu oturumda):**
`www.freedesktop.org` (403), `wiki.archlinux.org` (Anubis),
`gitlab.archlinux.org` (Anubis), `aur.archlinux.org/cgit` (Anubis),
`git.kernel.org` (Anubis), `elixir.bootlin.com` (yalnız indeks sayfası),
`dbus2.github.io/zbus/service.html` (404 — kitap yeniden yapılandırılmış).

**Yerel ölçüm kaynakları** (`[ÖLÇÜM 2026-07-31]`, hepsi salt okuma):
`/usr/lib/systemd/system/asusd.service`,
`/usr/lib/systemd/system/power-profiles-daemon.service`,
`/usr/lib/udev/rules.d/99-asusd.rules`,
`/usr/share/dbus-1/system.d/asusd.conf`,
`/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf`,
`/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`,
`/usr/share/polkit-1/actions/power-profiles-daemon.policy`,
`/usr/share/polkit-1/rules.d/50-default.rules`,
`/usr/include/linux/hidraw.h`,
`/usr/share/pacman/PKGBUILD.proto`, `/etc/makepkg.conf`,
`/etc/makepkg.conf.d/rust.conf`,
`pacman -Q`, `pacman -Ql asusctl|power-profiles-daemon|supergfxctl`,
`pkaction --verbose`, `busctl --user list`, `busctl --system introspect`,
`ls -l /dev/hidraw*`, `/sys/class/hidraw/*/device/uevent`,
Python `select.poll` deneyi (`/tmp/.../polltest2.py`).
