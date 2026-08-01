# 06 — Rust stack: zbus, polkit, systemd, sysfs, hidraw, GTK4, packaging, testing

Research date: **2026-07-31**. Goal: current 2026 best practices for the
`gu-core` + `gu` (CLI) + `gud` (system daemon, Rust) + Python/GTK4 GUI stack.

This document is an **archive**. Raw data (version tables, ioctl numbers, kernel
source fragments, verbatim unit files) is kept inside unabridged.

Basis: the measurements under `~/Masaüstü/GU606AX/GU606AX-UYGULAMA/` plus
`~/Projeler/gu606ax/00-STRATEGY.md`. **New measurements** made in this document
are marked `[MEASUREMENT 2026-07-31]`. Unverified inferences are marked `INFERENCE`.

---

## Summary

**The decision in ten points:**

1. **zbus 5.18.0** (2026-07-17) is current. `zbus_polkit` 5.0.0 is compatible
   with it (the `zbus ^5.0.0` dependency was verified). Enable the `tokio`
   feature and turn off the `async-io` default — otherwise zbus spins up its own
   thread.
2. **Do not use writable D-Bus properties.** Anything that requires authorization
   must be a **method**. Reason: an interactive polkit dialog can exceed D-Bus's
   25 s default timeout, and the `Properties.Set` error path is poor on the
   client side.
3. **The polkit subject must be `system-bus-name`** —
   `Subject::new_for_message_header(&hdr)`. `unix-process` (pid) is open to TOCTOU.
4. **`allow_active = yes` for fan/profile/EPP** (just as ppd does — measured),
   **`auth_admin_keep` for GPU mode / MUX / charge limit**. Rationale in §3.4.
5. **`Type=dbus`** is the right choice; `BusName=` is mandatory, a **D-Bus
   activation file is not** — asusd is installed exactly this way on this machine
   (no activation file, measured). `sd-notify` is only needed if you switch to
   `Type=notify`.
6. **The root cause of the `After=power-profiles-daemon.service` prohibition has
   been found:** ppd's own unit contains `After=multi-user.target` (measured) and,
   per systemd.target(5), `multi-user.target` gains an implicit `After=` for its
   own `Wants=`. That is exactly where the triangle closes.
7. **The critical sysfs-watching pitfall was measured:** if you call `poll()` on a
   fresh fd **without reading first**, `POLLPRI|POLLERR` returns **immediately and
   forever** → a 100% CPU busy loop. Read to EOF first, then poll. On every
   wake-up, `lseek(0)` + read.
8. **Which node to watch was derived from the kernel source:**
   `/sys/firmware/acpi/platform_profile` gets notified on **all three of the three
   write paths**; the class node (`platform-profile-N/profile`) only on two.
   **The watch point must be the aggregate node** — even if you cannot write Quiet
   to it.
9. **For hidraw, use `nix` + direct ioctl instead of `hidapi`**: the ITE 8910
   needs feature reports, and the `HIDIOCSFEATURE` numbers were taken verbatim
   from `/usr/include/linux/hidraw.h` (§6). hidapi adds an extra C dependency and
   still leaves you to find the `hidraw` device by VID:PID rather than by index.
10. **GUI:** PyGObject 3.56.3 + GTK 4.22.4 + libadwaita 1.9.2 are installed.
    **PyGObject 3.50+ ships `gi.events.GLibEventLoopPolicy`** → `await
    proxy.call(...)` works directly, no `gbulb`/`dbus-python` needed. The tray
    icon **does work** under Wayland because `org.kde.StatusNotifierWatcher` is
    owned by gnome-shell in this session (measured) — but that is a
    **dependency on an extension**.

**The three findings of this research that change the strategy document** are in §11.

---

## 1. The measured environment — versions installed on this machine

`[MEASUREMENT 2026-07-31]` — `pacman -Q`, `rustc --version`, `pkg-config`:

| component | version |
|---|---|
| rustc / cargo | **1.97.1** (8bab26f4f 2026-07-14), Arch `rust 1:1.97.1-1.1` |
| python | **3.14.6** |
| python-gobject | **3.56.3** |
| gtk4 | **1:4.22.4-1.1** (pkg-config: 4.22.4) |
| libadwaita | **1:1.9.2-1.1** (pkg-config: 1.9.2) |
| python-dbus | 1.4.0-2 (installed — but do not use it, §7) |
| python-dbus-next | **not installed** |
| dbus | 1.16.2-1.1 |
| **dbus-broker** | **37-3.1, active** (the bus implementation is not dbus-daemon) |
| polkit | **127-3.1** |
| systemd | **261** (261.2-1-arch) |
| gnome-shell / mutter | **50.3** |
| hidapi (C library) | 0.15.0-1.1 (there is no separate `libhidapi` package) |
| session | `XDG_SESSION_TYPE=wayland` |

### Crate versions (crates.io, 2026-07-31)

| crate | latest | date | note |
|---|---|---|---|
| **zbus** | **5.18.0** | 2026-07-17 | 5.17.0 (07-07), 5.16.0 (05-29), 5.15.0 (04-26), 5.14.0 (02-22), 5.13.2 (01-19) |
| **zbus_polkit** | **5.0.0** | 2024-10-21 | old, but depends on zbus ^5.0.0 → compatible with 5.18 |
| **tokio** | 1.53.1 | 2026-07-20 | |
| **sd-notify** | **0.5.0** | 2026-03-09 | MSRV 1.82, `fdstore` feature |
| **nix** | **0.31.3** | 2026-05-11 | 0.31.0 2026-01-22 (the API break is here) |
| **rustix** | 1.1.4 | 2026-02-22 | nix alternative, the no_std/no-libc route |
| **udev** | 0.9.3 | 2025-01-23 | libudev FFI |
| **tokio-udev** | 0.10.0 | 2025-10-08 | udev + tokio AsyncFd |
| **hidapi** | 2.6.6 | 2026-05-15 | the `linux-native` feature removes the C dependency |
| **tempfile** | 3.27.0 | 2026-03-11 | for the fake sysfs tree |

Sources: `https://crates.io/api/v1/crates/<name>` (zbus, zbus_polkit, tokio,
sd-notify, nix, rustix, udev, tokio-udev, hidapi, tempfile).

### `[MEASUREMENT 2026-07-31]` Index drift — confirmed once more

`04-sysfs-haritasi.md` (2026-07-30) said this:

```
platform-profile-0  name = SoC Power Slider
platform-profile-1  name = asus-wmi
```

Today (2026-07-31, same kernel, with a reboot in between):

```
platform-profile-0  name = asus-wmi          profile = quiet
platform-profile-1  name = SoC Power Slider  profile = balanced
```

**They have swapped places.** Pitfall 1 is live. There will never be a
`platform-profile-0` constant in the code. The same rule applies to `hwmonN` and
— as will be shown in §6 — to **`hidrawN`** as well.

---

## 2. zbus 5.18 — the server (interface-serving) skeleton

### 2.1 Cargo.toml

```toml
[workspace]
resolver = "3"
members = ["crates/gu-core", "crates/gu-cli", "crates/gud"]

[workspace.dependencies]
# with tokio: turn OFF the async-io default, otherwise zbus starts its own executor thread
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

> The zbus documentation: "By default zbus uses `async-io` … which launches its own
> internal thread to run an executor. Additionally zbus spawns a thread per
> connection for internal tasks." The tokio feature removes this.
> — https://docs.rs/zbus/latest/zbus/#compatibility-with-async-runtimes

The `blocking-api` feature can be turned off as of zbus 5.0; if `gud` is going to
be fully async, turning it off shortens build time.

### 2.2 The full contract of the `#[interface]` macro

From docs.rs/zbus/5.18.0/zbus/attr.interface.html (verbatim list):

**Macro-level attributes:**

| attribute | meaning |
|---|---|
| `name` | D-Bus interface name |
| `spawn` | task spawning for method calls (default `true`). `false` → handled sequentially |
| `proxy` | also generates the matching proxy type (for the client) |
| `introspection_docs` | embeds rustdoc into introspection (default `true`) |
| `crate` | the path, if zbus has been renamed |

**Method level:**

| attribute | meaning |
|---|---|
| `name` | overrides the D-Bus method/property name |
| `property` | turns the method into a property (a `set_` prefix makes it the setter) |
| `signal` | bodyless signal declaration |
| `out_args` | argument names for multiple return values |
| `emits_changed_signal` | `"true"` (default) / `"invalidates"` / `"const"` / `"false"` |

**Parameter level:**

| attribute | what gets injected |
|---|---|
| `object_server` | `&ObjectServer` |
| `connection` | `&Connection` |
| `header` | `Header<'_>` — **this is mandatory for polkit** |
| `signal_emitter` | `SignalEmitter<'_>` |

The official example (verbatim):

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

> **zbus 5 naming change:** `SignalContext` → **`SignalEmitter`**,
> `#[zbus(signal_context)]` → `#[zbus(signal_emitter)]`,
> `InterfaceRef::signal_context()` → `signal_emitter()` (the old one is deprecated).
> `zbus::ConnectionBuilder` → **`zbus::connection::Builder`**.
> That is why the zbus 3/4 examples you will find on the internet do not compile.

### 2.3 Signalling on property change — the official pattern

From the docs.rs `InterfaceRef` page (verbatim):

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

The `get_mut()` warning (verbatim): *"Since the `ObjectServer` will not be able to
access the interface in question until the return value of this method is
dropped, it is highly recommended that the scope of the interface returned is
restricted."*

→ **The rule in `gud`:** **never** hold the result of `get_mut()` across an
`await` point. In the skeleton below the scope is narrowed with a `{ }` block.

### 2.4 The `gud` skeleton — a complete, compilable draft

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

/// The four-outcome write contract coming from gu-core (00-STRATEGY.md §4).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, zbus::zvariant::Type)]
pub enum Sonuc {
    Uygulandi,
    YazildiEtkiYok,
    Reddedildi(i32),
    GeriAlindi { fail: String },
}

pub struct Platform {
    /// Every value is READ BACK. Intent is not held here.
    profile: String,
    epp: String,
    effective_profile: String,   // confirmed from throttle_thermal_policy
    ac_online: bool,
    sahiplik: HashMap<String, String>,
    authority: AuthorityProxy<'static>,
    core: Arc<Mutex<gu_core::Cekirdek>>,
}

#[interface(name = "org.gu606ax.Platform")]
impl Platform {
    // ---- read-only properties -------------------------------------------
    // emits_changed_signal defaults to "true": when xxx_changed() is called, zbus
    // emits org.freedesktop.DBus.Properties.PropertiesChanged.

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

    /// The version never changes → emit no signal, write it as const into introspection.
    #[zbus(property(emits_changed_signal = "const"))]
    async fn version(&self) -> &str { env!("CARGO_PKG_VERSION") }

    // ---- METHODS that require authorization -----------------------------
    // NOT writable properties. Rationale in §2.5.

    async fn uygula_profil(
        &mut self,
        profil: &str,
        #[zbus(header)] hdr: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<Sonuc> {
        self.yetki_iste(&hdr, "org.gu606ax.gud.set-profile").await?;

        let mut core = self.core.lock().await;
        let sonuc = core.profil_yaz(profil).map_err(to_fdo)?;

        // Write the read-back values into the properties + emit PropertiesChanged.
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

    // ---- signals ---------------------------------------------------------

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
    /// The polkit check — the subject is ALWAYS system-bus-name.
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

    // 1) The polkit Authority proxy — SYSTEM bus.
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
            ("gpu".into(), "supergfxd".into()),   // not taken over yet
            ("aura".into(), "asusd".into()),
        ]),
        authority,
        core: core.clone(),
    };

    // 2) Take the name and serve the object. name() performs RequestName during build().
    let conn = connection::Builder::system()?
        .name(BUS_NAME)?
        .serve_at(OBJ_PATH, iface)?
        // Takeover scenario: if an old gud exists, take its place, but let
        // someone else replace us too (a clean transition when a new version
        // is installed).
        .replace_existing_names(true)
        .allow_name_replacements(true)
        .build()
        .await?;

    // 3) The sysfs watcher (see §5) — watches the aggregate node with POLLPRI.
    tokio::spawn(sysfs_nobetci(conn.clone(), core.clone()));

    // 4) The ppd watcher + HoldProfile (the handle lives as long as the connection stays open).
    tokio::spawn(ppd_nobetci(conn.clone(), core.clone()));

    // 5) Periodic re-imposition (pitfall 3b).
    tokio::spawn(yeniden_dayat(conn.clone(), core.clone(), Duration::from_secs(30)));

    pending::<()>().await;
    Ok(())
}
```

`connection::Builder` methods (from docs.rs, full list):
`session()`, `system()`, `ibus()`, `address()`, `unix_stream()`, `tcp_stream()`,
`socket()`, `authenticated_socket()`, `auth_mechanism()`, `user_id()`, `p2p()`,
`server()`, **`serve_at(path, iface)`**, **`name(well_known_name)`**,
**`allow_name_replacements(bool)`**, **`replace_existing_names(bool)`**,
`max_queued()`, **`internal_executor(bool)`**, **`method_timeout()`**,
`unique_name()`, `build()`, `build_message_stream()`.

### 2.5 Why a method instead of a writable property — three reasons

1. **Timeout.** With `AllowUserInteraction`, polkit opens a dialog; if the user
   takes 40 s to type the password, the method call is still open. D-Bus's
   default method timeout is 25 s. This can be managed with `method_timeout()`
   on the method side, or by passing a long timeout to `call()` on the client
   side; setting the client timeout on the `Properties.Set` path is far more
   awkward.
2. **Return value.** The four states of the `Sonuc` enum (`Uygulandi` /
   `YazildiEtkiYok` / `Reddedildi(errno)` / `GeriAlindi`) are this project's
   distinguishing piece. `Properties.Set` **returns nothing** — either silent
   success or an error. There is no way to express the `YazildiEtkiYok` state
   through a property setter.
3. **Header access.** The zbus documentation does not explicitly state that the
   `#[zbus(header)]` injection works in property **setters** (parameter
   attributes are listed under the "method parameter attributes" heading).
   `INFERENCE:` it probably works, but betting polkit's only input — the
   caller's identity — on undocumented behaviour is a bad bet.

**Keep the properties read-only.** The read side already works perfectly with
`emits-change` and is ideal for the GUI (just as ppd does — in the
`busctl introspect` output **all** of ppd's properties are `emits-change`).

### 2.6 The client side (the Rust counterpart of the `gu` CLI and the GUI)

`#[interface(proxy)]` generates the proxy from the same `impl`; there is no need
to declare a separate `#[proxy]`:

```rust
#[interface(name = "org.gu606ax.Platform", proxy(
    default_service = "org.gu606ax.Gud",
    default_path    = "/org/gu606ax/Gud",
    gen_blocking    = false,
))]
impl Platform { /* ... */ }
```

### 2.7 The D-Bus side of the gradual takeover: who is up?

Watch other daemons coming and going with `zbus::fdo::DBusProxy`:

```rust
use zbus::fdo::DBusProxy;
use futures_util::StreamExt;

let dbus = DBusProxy::new(&sys).await?;

// Instantaneous: is asusd/ppd/supergfxd up?
let asusd_var = dbus.name_has_owner("xyz.ljones.Asusd".try_into()?).await?;

// Continuous: listen for ownership changes
let mut akis = dbus.receive_name_owner_changed().await?;
while let Some(sig) = akis.next().await {
    let a = sig.args()?;
    // a.name, a.old_owner, a.new_owner
    // if asusd went down, take ownership of the "profile" field for gud;
    // if it came back, update the Sahiplik property and notify the GUI.
}
```

`DBusProxy` methods: `get_name_owner`, `name_has_owner`, `list_names`,
`get_connection_unix_process_id`, `get_connection_credentials`, `request_name`,
`release_name`, `receive_name_owner_changed()`.

`get_connection_credentials` also offers a **lightweight alternative to polkit**
(uid/pid/SELinux context) — but it is no substitute for polkit, because it does
not answer the "is this an active session" question.

### Sources — §2
- https://crates.io/api/v1/crates/zbus (5.18.0, 2026-07-17)
- https://docs.rs/zbus/5.18.0/zbus/attr.interface.html
- https://docs.rs/zbus/latest/zbus/connection/struct.Builder.html
- https://docs.rs/zbus/latest/zbus/object_server/struct.ObjectServer.html
- https://docs.rs/zbus/latest/zbus/object_server/struct.InterfaceRef.html
- https://docs.rs/zbus/5.18.0/zbus/index.html
- https://docs.rs/zbus/latest/zbus/fdo/struct.DBusProxy.html

---

## 3. polkit integration

### 3.1 The `zbus_polkit` API — full signatures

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

Types (source: docs.rs source view, verbatim):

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

### 3.2 Choosing the subject: `system-bus-name` — and why

There are three subject kinds: `unix-process` (pid + start_time), `unix-session`,
and `system-bus-name` (the unique D-Bus name, like `:1.117`).

**Use `system-bus-name`.** Rationale:

- `unix-process` is a classic **TOCTOU** hole: a `pid` can be reused.
  `new_for_owner` softens this by reading `start_time` from `/proc` and adding
  it, but the race is still possible (the calling process dies, the pid is
  reused, polkitd queries the wrong process).
- With `system-bus-name`, polkitd resolves the identity **over the bus**; a bus
  name is unique and not reused until the connection closes.
- `Subject::new_for_message_header(&hdr)` sets up exactly this already.

`INFERENCE:` polkit's own documentation marks `unix-process` as "open to a race
condition"; I could not verify that sentence verbatim in this session
(freedesktop.org returns 403 to WebFetch). The mechanism is self-evident anyway.

### 3.3 The `.policy` file — a draft for `gud`

File: `paket/org.gu606ax.gud.policy` → installation location
**`/usr/share/polkit-1/actions/org.gu606ax.gud.policy`** (the measured location, §8).

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE policyconfig PUBLIC
 "-//freedesktop//DTD PolicyKit Policy Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/PolicyKit/1.0/policyconfig.dtd">

<policyconfig>

  <vendor>gu606ax</vendor>
  <vendor_url>https://github.com/&lt;kullanici&gt;/gu606ax</vendor_url>

  <!-- Everyday use: profile, EPP, fan curve, keyboard brightness.
       Same level as ppd: an active local session can do it without being asked. -->
  <action id="org.gu606ax.gud.set-profile">
    <description>Change the power profile</description>
    <description xml:lang="en">Change the power profile</description>
    <message>Authentication is required to change the power profile.</message>
    <message xml:lang="en">Authentication is required to change the power profile.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <action id="org.gu606ax.gud.set-fan-curve">
    <description>Change the fan curve</description>
    <message>Authentication is required to change the fan curve.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <action id="org.gu606ax.gud.set-aura">
    <description>Change the keyboard backlight</description>
    <message>Authentication is required to change the keyboard backlight.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <!-- Persistent / hardware-risking: RAPL, charge limit (stored in the EC),
       GPU mode (requires a reboot / log-out). Administrator password. -->
  <action id="org.gu606ax.gud.set-power-limits">
    <description>Change the CPU power limits (RAPL)</description>
    <message>Administrator authentication is required to change the CPU power limits.</message>
    <defaults>
      <allow_any>auth_admin</allow_any>
      <allow_inactive>auth_admin</allow_inactive>
      <allow_active>auth_admin_keep</allow_active>
    </defaults>
  </action>

  <action id="org.gu606ax.gud.set-charge-threshold">
    <description>Change the battery charge threshold</description>
    <message>Administrator authentication is required to change the battery charge threshold.</message>
    <defaults>
      <allow_any>auth_admin</allow_any>
      <allow_inactive>auth_admin</allow_inactive>
      <allow_active>auth_admin_keep</allow_active>
    </defaults>
  </action>

  <action id="org.gu606ax.gud.set-gpu-mode">
    <description>Change the GPU mode (Eco / Hybrid / MUX)</description>
    <message>Administrator authentication is required to change the GPU mode.</message>
    <defaults>
      <allow_any>auth_admin</allow_any>
      <allow_inactive>auth_admin</allow_inactive>
      <allow_active>auth_admin_keep</allow_active>
    </defaults>
    <!-- A GPU mode change may also require a profile change: meta-authorization -->
    <annotate key="org.freedesktop.policykit.imply">org.gu606ax.gud.set-profile</annotate>
  </action>

  <!-- Takeover: pulling another daemon's domain into gud. Dangerous. -->
  <action id="org.gu606ax.gud.takeover">
    <description>Take over ownership of a hardware domain</description>
    <message>Administrator authentication is required to take over a domain from asusd/supergfxd.</message>
    <defaults>
      <allow_any>auth_admin</allow_any>
      <allow_inactive>auth_admin</allow_inactive>
      <allow_active>auth_admin</allow_active>
    </defaults>
  </action>

</policyconfig>
```

**A note on the DOCTYPE:** two variants are in circulation —
`http://www.freedesktop.org/standards/PolicyKit/1.0/policyconfig.dtd` and
`http://www.freedesktop.org/software/polkit/policyconfig-1.dtd`. `[MEASUREMENT]`
ppd's file on this machine (`/usr/share/polkit-1/actions/power-profiles-daemon.policy`)
uses **the first one**. polkit does not fetch the DTD over the network, so both
work; follow the local example.

### 3.4 `yes` or `auth_admin_keep` — the decision table

Six valid values (manpages.debian.org/experimental/policykit-1/polkit.8.en.html):

| value | meaning |
|---|---|
| `no` | not authorized, does not ask |
| `yes` | authorized without asking |
| `auth_self` | the session owner's own password |
| `auth_admin` | the administrator password |
| `auth_self_keep` | `auth_self` + retained briefly (~5 min) |
| `auth_admin_keep` | `auth_admin` + retained briefly (~5 min) |

`[MEASUREMENT 2026-07-31]` Who the administrator is on this machine:
`/usr/share/polkit-1/rules.d/50-default.rules` (verbatim):

```javascript
polkit.addAdminRule(function(action, subject) {
    return ["unix-group:wheel"];
});
```

→ `auth_admin*` = **the password of a user in the wheel group**.

`[MEASUREMENT]` ppd's actual policy (`pkaction --verbose` output):

```
org.freedesktop.UPower.PowerProfiles.switch-profile:
  description:       Switch Power Profile
  message:           Privileges are required to switch power profiles.
  vendor:            power-profiles-daemon
  implicit any:      no
  implicit inactive: no
  implicit active:   yes
```

**The decision rule — three questions:**

1. *Is the effect reversible and immediate?* If yes → `yes`.
   (Profile, EPP, fan curve, keyboard colour: the next click undoes it.)
2. *Does it write a persistent hardware state?* If yes → `auth_admin_keep`.
   (The charge limit is **stored in the EC** — `04-sysfs-haritasi.md`; the RAPL
   limit; `charge_mode`.)
3. *Can it break the session/display?* If yes → `auth_admin`, with **no** `_keep`.
   (GPU MUX, dgpu_disable, ownership takeover. The user should not flip the MUX
   a second time within 5 minutes.)

The pitfall of `_keep`: the temporary authorization is tied to the **subject**.
If you use a `system-bus-name` subject, the temporary authorization is bound to
that bus name too → **it asks again when the GUI is closed and reopened**. Had
you used `unix-session`, it would have been retained for the whole session.
`INFERENCE:` unverified; it should be measured with `pkcheck` in Phase 1. If the
user experience turns out bad, the fix is not to change the subject but to move
that action to `yes`.

### 3.5 The D-Bus bus policy — SEPARATE from polkit, both are needed

polkit says "can this user perform this action". The **D-Bus bus policy** says
"can this process send a message to this bus name". Without the second one, the
call never reaches `gud` at all.

File: `/usr/share/dbus-1/system.d/org.gu606ax.Gud.conf`

`[MEASUREMENT]` Two different approaches are installed on this machine. asusd's
(verbatim, `/usr/share/dbus-1/system.d/asusd.conf`):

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

ppd's (verbatim, `/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf`):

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

**ppd's pattern is the correct one.** asusd fusses with a group list (fragile: if
the user is not in the `users` group they cannot talk to it); ppd opens it to
everyone and leaves the real decision to polkit. For `gud`, copy ppd's pattern:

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

`[MEASUREMENT]` The bus implementation on this machine is **dbus-broker 37** (not
dbus-daemon). dbus-broker reads the same `system.d/*.conf` files; there is no
difference.

> **`[MEASUREMENT]` asusctl installs NO polkit policy at all.**
> `pacman -Ql asusctl | grep polkit` → empty. So asusd has left authorization
> entirely to the D-Bus group policy. `gud` **must not** repeat this.

### Sources — §3
- https://docs.rs/zbus_polkit/5.0.0/zbus_polkit/policykit1/struct.AuthorityProxy.html
- https://docs.rs/zbus_polkit/5.0.0/zbus_polkit/policykit1/struct.Subject.html
- https://docs.rs/zbus_polkit/5.0.0/src/zbus_polkit/policykit1.rs.html
- https://crates.io/api/v1/crates/zbus_polkit/5.0.0/dependencies
- https://manpages.debian.org/experimental/policykit-1/polkit.8.en.html
- Local: `/usr/share/polkit-1/actions/power-profiles-daemon.policy`,
  `/usr/share/polkit-1/rules.d/50-default.rules`,
  `/usr/share/dbus-1/system.d/asusd.conf`,
  `/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf`

---

## 4. systemd

### 4.1 `Type=dbus` vs `Type=notify` — measured facts

From systemd.service(5) (verbatim):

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

`[MEASUREMENT 2026-07-31]` Both reference daemons on this machine are **`Type=dbus`**:

```ini
# /usr/lib/systemd/system/asusd.service  (abridged, the full file is in §4.5)
Type=dbus
BusName=xyz.ljones.Asusd
```

```ini
# /usr/lib/systemd/system/power-profiles-daemon.service
Type=dbus
BusName=org.freedesktop.UPower.PowerProfiles
```

**Decision: `Type=dbus` for `gud`.**

Rationale: the definition of "ready" is already "I have acquired the bus name" —
which is exactly what the client (GUI, CLI) will wait for. With `Type=notify` you
would have to send `READY=1` after acquiring the bus name; that is doing by hand
what `Type=dbus` does for free.

The only scenario in which you would need to switch to `Type=notify`: if you do a
long hardware scan before acquiring the bus name and you want that scan to count
as part of "ready". In `gud` the scan is fast (§5), so it is not needed.

**But `sd-notify` is still useful** — even with `Type=dbus`, if you grant
`NotifyAccess=all` you can send `STATUS=` and `WATCHDOG=1`:

```rust
use sd_notify::NotifyState;

// Status line: appears in the output of `systemctl status gud`.
let _ = sd_notify::notify(false, &[
    NotifyState::Status("profil=quiet epp=power sahiplik=profile,fan"),
]);

// Watchdog: a periodic ping if WatchdogSec= is set.
if let Ok(Some(usec)) = sd_notify::watchdog_enabled(false) {
    let period = Duration::from_micros(usec / 2);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(period).await;
            let _ = sd_notify::notify(false, &[NotifyState::Watchdog]);
        }
    });
}

// On shutdown
let _ = sd_notify::notify(false, &[NotifyState::Stopping]);
```

The `sd-notify` 0.5.0 API: `notify()`, `watchdog_enabled()`, `booted()`,
`listen_fds()`, `listen_fds_with_names()` plus an `_and_unset_env` variant of each.
`NotifyState` variants: `Ready`, `Reloading`, `MonotonicUsecNow`, `Status`,
`Watchdog`, `Stopping`, `MainPid`, `FdStore`, `Errno`, `BusError` + custom.
It has no dependencies (libc + optional sendfd).

### 4.2 D-Bus activation — `[MEASUREMENT]` not required

With `Type=dbus`, `BusName=` works **without an activation file**.

`[MEASUREMENT 2026-07-31]` Proof: the `asusctl` package installs **nothing** under
`/usr/share/dbus-1/system-services/`
(`pacman -Ql asusctl | grep dbus` → only `system.d/asusd.conf`), and yet
`asusd.service` runs fine with `Type=dbus` + `BusName=xyz.ljones.Asusd`.
asusd is started by udev (`/usr/lib/udev/rules.d/99-asusd.rules`,
`ENV{SYSTEMD_WANTS}+="asusd.service"`).

If you **do** want an activation file (so the daemon comes up automatically when
the GUI is first opened, and does not run needlessly at boot), ppd's is an exact
template (verbatim,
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

For `gud`:

```ini
[D-BUS Service]
Name=org.gu606ax.Gud
Exec=/bin/false
User=root
SystemdService=gud.service
```

`Exec=/bin/false` is deliberate: let systemd do the activation, do not let D-Bus
start the process directly. The `SystemdService=` line ensures that.

> **Recommendation for `gud`: DO NOT ship an activation file, start it at boot
> with `WantedBy`.**
> Reason: `gud` is not a service that only runs when a client asks for it — it has
> to impose the profile on AC/DC transitions, hold a `HoldProfile` on ppd, and
> keep watch against pitfall 3b. It must run even when the GUI is closed
> (00-STRATEGY.md §1).

### 4.3 The `After=` pitfall — root cause found

The error the user measured (the note inside `ornek/asus-ppd-izle.service`, verbatim):

```
# ⚠️ DO NOT PUT `After=power-profiles-daemon.service` HERE.
# It was written on 2026-07-30 and created a systemd ordering cycle:
#   multi-user.target → asus-ppd-izle → power-profiles-daemon → multi-user.target
# To break the cycle systemd deleted THIS SERVICE's start job; the service
# never started and was silently assumed to be running. Journal signature:
#   "Found ordering cycle ... Job asus-ppd-izle.service/start deleted"
```

**The three sides of the triangle, all three now proven:**

| side | where it comes from | evidence |
|---|---|---|
| `asus-ppd-izle` → `power-profiles-daemon` | the `After=power-profiles-daemon.service` you wrote | the document |
| `power-profiles-daemon` → `multi-user.target` | **ppd's own unit**: `After=multi-user.target display-manager.target` | `[MEASUREMENT 2026-07-31]` `/usr/lib/systemd/system/power-profiles-daemon.service` |
| `multi-user.target` → `asus-ppd-izle` | `WantedBy=multi-user.target` + the implicit rule in systemd.target(5) | systemd.target(5) |

systemd.target(5), "Default Dependencies" (verbatim):

> "Target units will automatically complement all configured dependencies of type
> _Wants=_ or _Requires=_ with dependencies of type _After=_ unless
> _DefaultDependencies=no_ is set in the specified units."

So the moment you write `WantedBy=multi-user.target`, `multi-user.target` gains an
implicit `After=` for your service → the target comes **after** you. And since ppd
also comes after the target, the cycle closes as soon as you want to come after ppd.

**The correct wording:**

```ini
[Unit]
Description=GU606AX platform kontrol daemon'u
Documentation=file:///usr/share/doc/gu606ax/README.md

# ppd is D-Bus activated; ordering is not needed and MUST NOT be added.
After=dbus.service
Wants=dbus.service

# CONFLICT management with asusd/supergfxd is done NOT by ordering but at
# runtime, with the Sahiplik property (00-STRATEGY.md §5). Do not write After= here.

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

**Three additional rules (from the symptom the user measured):**

1. `After=power-profiles-daemon.service`, `After=asusd.service`,
   `After=supergfxd.service` — **all three are forbidden.** All three set up the
   same kind of cycle (asusd's unit contains
   `After=nvidia-powerd.service systemd-udevd.service`, ppd's contains
   `After=multi-user.target`).
2. After installation, verify with `systemctl is-active gud`, **and verify again
   after a reboot.** The symptom only shows up on reboot.
3. See in advance whether there is a cycle:
   `systemd-analyze verify /usr/lib/systemd/system/gud.service`

### 4.4 `Conflicts=` or `Sahiplik`

ppd's unit (measured) does this:

```ini
Conflicts=tuned.service tlp.service auto-cpufreq.service system76-power.service
```

**Do not use `Conflicts=` for `gud`.** Reason: the main thesis of the strategy
document is the **gradual takeover** — asusd will still be managing Aura in
Phase 1, and supergfxd the GPU until Phase 5. If you write
`Conflicts=asusd.service`, systemd stops asusd and the Aura + `asus_armoury`
nodes disappear.

The takeover is managed **at runtime**: the `Sahiplik` property + watching
`NameOwnerChanged` via `DBusProxy` (§2.7) + disabling the relevant automation in
`asusd.ron`.

### 4.5 Hardening — asusd's unit is the model, but three of its lines need care

`[MEASUREMENT 2026-07-31]` `/usr/lib/systemd/system/asusd.service` (verbatim, complete):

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

**The four critical lines for `gud` — get them wrong and it breaks silently:**

| line | why it is like this |
|---|---|
| `PrivateDevices=false` | **if it were `true`, `/dev/hidraw*` disappears** → Aura (Phase 4) will not work. asusd deliberately left it `false`. |
| `ProtectKernelTunables=false` | **if it were `true`, `/sys` becomes read-only** → profile/fan/RAPL cannot be written. |
| `ReadWritePaths=/sys/` | `ProtectSystem=strict` locks `/sys` too; this line punches the hole. |
| `RestrictAddressFamilies=AF_UNIX AF_NETLINK` | `AF_NETLINK` is **mandatory for udev events** (§5.5). `AF_UNIX` is for D-Bus. |

What `gud` will additionally need:

```ini
# gud's own config
ConfigurationDirectory=gu606ax          # /etc/gu606ax
StateDirectory=gu606ax                  # /var/lib/gu606ax  (last applied state)
ReadWritePaths=/sys/
# for hidraw: PrivateDevices=false is enough, can be narrowed with DeviceAllow:
DeviceAllow=char-hidraw rw
```

`INFERENCE:` the `DeviceAllow=char-hidraw rw` + `DevicePolicy=closed` combination
keeps hidraw open and closes everything else; not tested in this session.

`SystemCallFilter=~@privileged @resources` **watch out:** RAPL writing
(`intel-rapl` powercap) is a normal `write()` so it causes no trouble, and
`ioctl(HIDIOCSFEATURE)` does not count as `@privileged` — again no trouble.
`INFERENCE:` even so, enable hardening gradually in Phase 4; do not add all of it
at once.

### Sources — §4
- https://man7.org/linux/man-pages/man5/systemd.service.5.html
- https://man7.org/linux/man-pages/man5/systemd.target.5.html
- https://docs.rs/sd-notify/latest/sd_notify/
- https://crates.io/api/v1/crates/sd-notify
- Local: `/usr/lib/systemd/system/asusd.service`,
  `/usr/lib/systemd/system/power-profiles-daemon.service`,
  `/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`,
  `/usr/lib/udev/rules.d/99-asusd.rules`

---

## 5. Reading from and watching sysfs (Rust)

This section is the most valuable part of the document: **three measurements +
the kernel source** pin down `gud`'s watch architecture exactly.

### 5.1 `[MEASUREMENT 2026-07-31]` `poll()` semantics — the busy-loop pitfall

Test (`select.poll`, Python 3.14, kernel 7.1.5-1-cachyos, read-only):

```
=== A: open, poll IMMEDIATELY (no read) ===
  poll#0 -> POLLPRI|POLLERR
  poll#1 -> POLLPRI|POLLERR
  poll#2 -> POLLPRI|POLLERR

=== B: open, read to EOF, then poll ===
  read=b'quiet\n'
  poll#0 -> (nothing)
  poll#1 -> (nothing)
  poll#2 -> (nothing)

=== C: after B, lseek(0) + read + poll ===
  read=b'quiet\n'
  poll#0..2 -> (nothing)

=== D: regular file /etc/hostname (control) ===
  poll(PRI|ERR)        -> (nothing)
  poll(IN|PRI|OUT|ERR) -> POLLIN|POLLOUT
```

The same result was confirmed on **every** one of these nodes:
`/sys/class/platform-profile/platform-profile-0/profile` (asus-wmi),
`platform-profile-1/profile` (SoC Power Slider),
`/sys/class/power_supply/ACAD/online`,
`/sys/class/power_supply/BAT1/status`,
`/sys/firmware/acpi/platform_profile`,
`/sys/class/leds/asus::kbd_backlight/brightness`.

**Conclusion — two hard rules:**

1. **READ the file to EOF before `poll()`.** Otherwise `POLLPRI|POLLERR` returns
   immediately and **continuously** → an empty loop spinning at full speed, one
   core at 100%.
2. **After every wake-up, `lseek(0)` + read again.** The read updates
   `of->event`; if you do not read, the next `poll()` returns immediately again.

Also (from test D): **do not put** `POLLIN` in the `poll()`. sysfs files always
look ready under `DEFAULT_POLLMASK` (`POLLIN|POLLOUT`); if you watch `POLLIN`,
you wake up even when nothing changed. **Watch only `POLLPRI|POLLERR`.**

### 5.2 Why this is so — the kernel source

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

`of->event` (a per-fd counter) is compared against `on->event` (a per-node
counter). `of->event` is updated **during a read**
(inside `kernfs_fop_read_iter` / `kernfs_seq_show`:
`of->event = atomic_read(&of_on(of)->event);`).

`INFERENCE:` the immediate `POLLPRI` in measurement A comes from `on->event >= 1`
while a fresh `of->event = 0` (a new open_node starts with `atomic_set(..., 1)`
and the node has already received a `kernfs_notify()`). I could not confirm the
source line verbatim in this session (the raw.githubusercontent summarizer showed
an assignment in `kernfs_fop_open`, but the measurement says otherwise). **The
measurement is authoritative: read first, then poll.**

### 5.3 inotify DOES work on sysfs — but not the way you think

The common saying "inotify does not work on sysfs" is **half true.**

`fs/kernfs/file.c`'s `kernfs_fop_write_iter()` **contains no `fsnotify_*` call at
all** (verified from the source). fsnotify is only generated from inside
`kernfs_notify_workfn()`, via `fsnotify_inode(inode, FS_MODIFY)` — and that is
only triggered when the kernel calls `kernfs_notify()`.

**So:**

| event | inotify `IN_MODIFY` | `poll` `POLLPRI` |
|---|---|---|
| userspace does a `write()` to a sysfs attribute | **NO** (not by itself) | NO (not by itself) |
| the driver calls `sysfs_notify()` / `kernfs_notify()` | **YES** | **YES** |

Both are tied to the **same trigger**. So asusd watching the profile node with
inotify (`watch_platform_profile changed`, pitfall 3b in `02-yol-haritasi.md`)
works — because the `platform_profile` driver calls `sysfs_notify()` on its write
paths (§5.4).

**Preference: `poll(POLLPRI)`.** Reasons:
- inotify arrives with a delay, over a **work queue** (`schedule_work`),
  whereas `wake_up_interruptible` is immediate.
- inotify watches a directory/file name; on sysfs, if the file is recreated
  (module reload) the watch dies silently. `poll` is tied to the fd — if the fd
  becomes invalid you get `POLLERR`/`POLLHUP`, so you see the error.
- inotify has watch limits (`max_user_watches`); `poll` is subject to the fd limit.

### 5.4 `[CRITICAL FINDING]` Which node you must watch — from the kernel source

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

**The notification map — who wakes up when who writes:**

| write path | notification on `/sys/firmware/acpi/platform_profile` | notification on `platform-profile-N/profile` | udev `KOBJ_CHANGE` |
|---|---|---|---|
| **write to the class node** (`profile_store`) — the path `gud` uses for Quiet | **YES** | **NO** | NO |
| **write to the aggregate node** (`platform_profile_store`) — ppd's and asusd's path | **YES** | **YES** (`_store_and_notify` → `_notify_class_profile`) | **YES** |
| **driver-originated** (`platform_profile_notify`, e.g. an Fn key) | **YES** | **YES** | **YES** |

> ### Decision: the watcher should watch the `/sys/firmware/acpi/platform_profile` node.
>
> It is the only attribute that gets notified on **all three** of the three write
> paths.
> If you watch the class node, **you will not see your own write, nor another
> tool writing directly to the class node** — and on this machine that is exactly
> the only way to reach Quiet (`02-yol-haritasi.md`, pitfall 2).
>
> **The irony:** you are watching the node you cannot write Quiet to, in order to
> hear about changes. The write point and the watch point are **different**.
> Write this into the code as a comment, otherwise in six months someone (you)
> will delete it saying "why are we watching the aggregate node, we cannot even
> write to it".

`_aggregate_choices` was verified too — the user's measurement that "the
aggregate node is the INTERSECTION of the two providers" matches the kernel
source exactly:

```c
bitmap_or(tmp, handler->choices, handler->hidden_choices,
		PLATFORM_PROFILE_LAST);
bitmap_and(data->aggregate, tmp, data->aggregate,
		PLATFORM_PROFILE_LAST);
```

### 5.5 The sysfs watcher in Rust — working code

The `nix` 0.31 API:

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

/// Watches a single sysfs attribute with POLLPRI.
///
/// IMPORTANT (measured 2026-07-31): if you poll a fresh fd without reading,
/// POLLPRI|POLLERR returns immediately and continuously -> 100% CPU. The first
/// read is MANDATORY.
pub struct SysfsIzleyici {
    yol: PathBuf,
    dosya: std::fs::File,
    son: String,
}

impl SysfsIzleyici {
    pub fn ac(yol: impl AsRef<Path>) -> std::io::Result<Self> {
        let yol = yol.as_ref().to_path_buf();
        let mut dosya = std::fs::File::open(&yol)?;
        // 1) THE FIRST READ — brings of->event level with on->event.
        let mut son = String::new();
        dosya.read_to_string(&mut son)?;
        Ok(Self { yol, dosya, son: son.trim().to_string() })
    }

    /// Waits for a change and returns the new value.
    /// If timeout is None it waits indefinitely.
    pub fn bekle(&mut self, timeout: Option<std::time::Duration>) -> std::io::Result<Option<String>> {
        let t = match timeout {
            None => PollTimeout::NONE,
            Some(d) => PollTimeout::try_from(d).unwrap_or(PollTimeout::NONE),
        };

        loop {
            // 2) ONLY POLLPRI|POLLERR. If you add POLLIN you wake up every time.
            let mut fds = [PollFd::new(self.dosya.as_fd(), PollFlags::POLLPRI | PollFlags::POLLERR)];
            let n = match poll(&mut fds, t) {
                Ok(n) => n,
                Err(nix::errno::Errno::EINTR) => continue,   // signal: try again
                Err(e) => return Err(std::io::Error::from(e)),
            };
            if n == 0 {
                return Ok(None); // timeout
            }

            let re = fds[0].revents().unwrap_or(PollFlags::empty());
            if re.contains(PollFlags::POLLNVAL) || re.contains(PollFlags::POLLHUP) {
                // The node disappeared (module unload / device gone). Reopen it.
                self.dosya = std::fs::File::open(&self.yol)?;
                let mut s = String::new();
                self.dosya.read_to_string(&mut s)?;
                self.son = s.trim().to_string();
                continue;
            }

            // 3) lseek(0) + read — without this the next poll returns immediately.
            self.dosya.seek(SeekFrom::Start(0))?;
            let mut s = String::new();
            self.dosya.read_to_string(&mut s)?;
            let yeni = s.trim().to_string();

            if yeni != self.son {
                self.son = yeni.clone();
                return Ok(Some(yeni));
            }
            // Same value but an event arrived (someone wrote the same value) -> go back to waiting.
        }
    }
}
```

Making this non-blocking inside `gud` (tokio):

```rust
async fn sysfs_nobetci(conn: zbus::Connection, core: Arc<Mutex<Cekirdek>>) {
    // poll() is a blocking syscall -> move it onto a separate blocking thread.
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(16);

    std::thread::spawn(move || {
        // THE AGGREGATE NODE — the only attribute notified on all three write paths.
        // (We CANNOT write here, there is no quiet; it is only the WATCH point. See 06 §5.4.)
        let mut izl = SysfsIzleyici::ac("/sys/firmware/acpi/platform_profile").unwrap();
        loop {
            match izl.bekle(None) {
                Ok(Some(yeni)) => { let _ = tx.blocking_send(yeni); }
                Ok(None) => {}
                Err(e) => { tracing::error!("sysfs watcher: {e}"); std::thread::sleep(Duration::from_secs(5)); }
            }
        }
    });

    while let Some(_tetik) = rx.recv().await {
        // Who changed it? READ BACK the real profile from the asus-wmi class node.
        let mut c = core.lock().await;
        let gercek = c.profil_oku().unwrap_or_default();
        let ttp    = c.ttp_oku().unwrap_or_default();
        // ... emit PropertiesChanged, re-impose for pitfall 3b ...
    }
}
```

### 5.6 udev events — when udev instead of poll

`_notify_class_profile()` also calls
`kobject_uevent(&handler->dev.kobj, KOBJ_CHANGE)` → writes to the aggregate node
and driver-originated changes also show up as a **udev "change" event**.

**Which one when:**

| need | tool | why |
|---|---|---|
| Did the **value** of a single attribute change (profile, `ACAD/online`, `BAT1/status`) | **`poll(POLLPRI)`** | direct, no delay, tied to the fd |
| A device **arrived/left** (hidraw plugged in, dGPU came out of D3cold, `hwmonN` renumbered) | **udev / netlink** | there is no fd to poll |
| The `platform-profile-N` / `hwmonN` **index changed** | **udev** (`add`/`remove`) | the only reliable fix for pitfall 1: resolve again by `name` |
| AC plugged in/unplugged | **either** — `poll` on `ACAD/online` is simpler | udev has USB-C noise (pitfall 9) |
| Fan RPM / temperature telemetry | **neither** — periodic reading | hwmon does not call `sysfs_notify` |

Synchronous listening with the `udev` crate (0.9.3):

```rust
use udev::{MonitorBuilder, EventType};

let mon = MonitorBuilder::new()?
    .match_subsystem("platform-profile")?     // class name
    .match_subsystem("power_supply")?
    .match_subsystem("hidraw")?
    .listen()?;

for olay in mon.iter() {
    match olay.event_type() {
        EventType::Add | EventType::Remove => {
            // THROW THE INDEXES AWAY. Resolve again by name on the next access.
            cekirdek.dugum_onbellegini_temizle();
        }
        EventType::Change => {
            // The profile may have changed; read it back.
        }
        _ => {}
    }
}
```

With tokio (tokio-udev 0.10.0) — `AsyncMonitorSocket` implements `Stream`:

```rust
use tokio_udev::{MonitorBuilder, AsyncMonitorSocket};
use futures_util::StreamExt;

let mon: AsyncMonitorSocket = MonitorBuilder::new()?
    .match_subsystem("power_supply")?
    .listen()?
    .try_into()?;

tokio::pin!(mon);
while let Some(Ok(olay)) = mon.next().await {
    // Pitfall 9: filter with KERNEL=="ACAD"; USB-C sources also report online=1.
    if olay.sysname() != "ACAD" { continue; }
    // ...
}
```

> **Relation to `RestrictAddressFamilies=`:** the udev monitor opens an
> `AF_NETLINK` socket. In the hardening of §4.5, `AF_NETLINK` **must be on the
> list**, otherwise `listen()` blows up with `EAFNOSUPPORT`. That is exactly why
> asusd wrote `RestrictAddressFamilies=AF_UNIX AF_NETLINK`.

### 5.7 `[MEASUREMENT]` hwmon telemetry: no `poll`

The `asus`, `coretemp` and `asus_custom_fan_curve` hwmon drivers do not call
`sysfs_notify()` `INFERENCE` (the hwmon core only notifies on alarm/limit
attributes via `hwmon_notify_event()`; there is no notification for
`fanN_input` / `tempN_input`). For telemetry, **periodic reading** is mandatory.

Recommended interval: 1 s while the GUI is open, 10 s when it is closed, or stop
it altogether. Turn `gud`'s telemetry loop on and off according to whether the
GUI is subscribed (if there is no `org.freedesktop.DBus.Properties`
`PropertiesChanged` subscription, read but do not emit; or add an explicit
`TelemetriBasla()/Durdur()` method).

### Sources — §5
- `[MEASUREMENT 2026-07-31]` local `select.poll` experiment, kernel 7.1.5-1-cachyos
- https://raw.githubusercontent.com/torvalds/linux/master/fs/kernfs/file.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/platform_profile.c
- https://www.kernel.org/doc/html/latest/filesystems/sysfs.html
  (note: this page says **nothing** about `poll`/`sysfs_notify` —
  the source code filled the gap)
- https://docs.rs/nix/0.31.3/nix/poll/index.html
- https://crates.io/api/v1/crates/udev · https://crates.io/api/v1/crates/tokio-udev

---

## 6. hidraw (Phase 4 — Aura)

### 6.1 `[MEASUREMENT 2026-07-31]` Device table and permissions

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

> **Do not hard-code `hidraw3`.** There are three Logitech hidraw nodes on this
> machine, and when the receiver is not plugged in they all disappear → Aura's
> node shifts to `hidraw0`. Pitfall 1 (`platform-profile-N` / `hwmonN`) applies
> here too.
> **Resolve it by VID:PID (`0b05:19b6`) + DRIVER=`asus`.**

The resolution code (with the udev crate, scanning):

```rust
pub fn aura_hidraw_bul() -> anyhow::Result<PathBuf> {
    let mut num = udev::Enumerator::new()?;
    num.match_subsystem("hidraw")?;
    for dev in num.scan_devices()? {
        // hidraw -> the parent hid device; HID_ID lives there.
        let Some(hid) = dev.parent_with_subsystem_devtype("hid", None)?
            .or_else(|| dev.parent()) else { continue };
        let Some(id) = hid.property_value("HID_ID").and_then(|s| s.to_str()) else { continue };
        // Format: BUS:VVVVVVVV:PPPPPPPP  (hex, 8 digits)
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
    anyhow::bail!("Aura hidraw device (0b05:19b6) not found")
}
```

A dependency-free alternative: read the `HID_ID` line from
`/sys/class/hidraw/hidraw*/device/uevent` (the measurement above was taken
exactly this way).

### 6.2 `hidapi` or direct ioctl

| | `hidapi` 2.6.6 | `nix` + direct ioctl |
|---|---|---|
| Dependency | the C `hidapi` library (default `linux-static-hidraw`) **or** pure Rust with the `linux-native` feature | only `nix` (already present) |
| Device discovery | `HidApi::device_list()`, VID/PID filter ready-made | by hand (§6.1) — but you are doing it with udev anyway |
| Feature report | `send_feature_report()` / `get_feature_report()` | `HIDIOCSFEATURE` / `HIDIOCGFEATURE` |
| Variable-length ioctl | the library handles it | you have to **build the `_IOC(len)` macro by hand** |
| Error message | generic (`HidError`) | the raw `errno` — **more valuable in this project** (`Sonuc::Reddedildi(errno)`) |
| Package size | +1 C library or +vendored code | 0 |

**Recommendation: `nix` + direct ioctl.**

The reasons are specific to this project:
1. The `Sonuc` enum wants the raw `errno` (`ENOTSUP 95`, `ENODEV 19`). hidapi
   swallows it.
2. The Aura protocol will be reverse-engineered; **raw byte control** is
   mandatory. The `write()`-vs-`HIDIOCSFEATURE` distinction will be tested —
   hidapi separates those two as `write()` / `send_feature_report()` but applies
   its own report-number logic in between, which would muddy the experimental
   results.
3. `gud` is root anyway; hidapi's permission handling adds nothing.
4. One dependency fewer.

If you do choose hidapi, get rid of the C dependency with
`features = ["linux-native"]` (the pure-Rust hidraw backend).

### 6.3 `[MEASUREMENT]` ioctl definitions — `/usr/include/linux/hidraw.h` verbatim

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

`HIDIOCREVOKE` (0x0D) is **new and useful**: it could be used if `gud` wants to
protect its own fd while taking Aura over from asusd, or wants to hand an fd to a
child process and then revoke it. `INFERENCE:` probably not needed in this project.

`read()`/`write()` semantics (verbatim quotes from the kernel's hidraw.rst):
- `read()`: "will read a queued report received from the HID device" — on USB it
  comes from the INTERRUPT IN endpoint. With numbered reports, **the first byte
  is the report number**.
- `write()`: "will write a report to the device" — via the INTERRUPT OUT endpoint
  if there is one, otherwise via the control endpoint with SET_REPORT. **The
  first byte is the report number** (0 on a device without numbering).
- `HIDIOCSFEATURE(len)`: sends a feature report over the control endpoint; the
  first byte is the report number.

### 6.4 In Rust with `nix` — working code

`nix`'s `ioctl_*!` macros want a **fixed** size. The length of
`HIDIOCSFEATURE(len)` can vary at runtime; there are two routes.

**Route A — fixed-size reports (sufficient for Aura, recommended):**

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

// _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x06, len)  -> readwrite_buf, size at runtime
ioctl_readwrite_buf!(hidraw_setfeature, b'H', 0x06, u8);
ioctl_readwrite_buf!(hidraw_getfeature, b'H', 0x07, u8);

use std::os::fd::AsRawFd;

pub fn feature_gonder(f: &std::fs::File, paket: &mut [u8]) -> nix::Result<i32> {
    // paket[0] = report number (usually 0x5d on Aura)
    unsafe { hidraw_setfeature(f.as_raw_fd(), paket) }
}

pub fn devinfo(f: &std::fs::File) -> nix::Result<HidrawDevinfo> {
    let mut info = HidrawDevinfo::default();
    unsafe { hidraw_getrawinfo(f.as_raw_fd(), &mut info)? };
    Ok(info)
}
```

`ioctl_readwrite_buf!` produces exactly the
`_IOC(_IOC_WRITE|_IOC_READ, ty, nr, len)` encoding and takes `len` from the slice
length — that is the equivalent of the `HIDIOCSFEATURE(len)` macro.

**Route B — a plain `write()`** (if there is an INTERRUPT OUT; must be tested on
the ITE 8910):

```rust
use std::io::Write;
let mut f = std::fs::OpenOptions::new().read(true).write(true).open(&yol)?;
f.write_all(&paket)?;   // paket[0] = report number
```

**The very first experiment of Phase 4 must be exactly "A or B".** asusctl's
`rog-aura` crate, OpenRGB's ASUS ITE driver and `rogauracore` are three separate
references; all three may have picked a different route for the same device family.

### 6.5 Permissions — is a udev rule needed

If `gud` runs as root, **no**; `crw------- root root` is enough.

But it is needed in two scenarios:
1. If you want to run `gud` unprivileged with `User=gu606ax`
   (a group permission is cleaner than `ProtectSystem` + `CAP_DAC_OVERRIDE`).
2. If you want to try it without root via `cargo run` during development.

`paket/99-gu606ax.rules` → `/usr/lib/udev/rules.d/99-gu606ax.rules`:

```
# ASUS Aura keyboard controller (ITE 8910) — access for gud
# HID_ID format: BUS:VVVVVVVV:PPPPPPPP (hex)
KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", ATTRS{idProduct}=="19b6", \
    MODE="0660", GROUP="gu606ax", TAG+="uaccess"

# Note: TAG+="uaccess" grants an ACL to the ACTIVE user of the session. For the
# daemon GROUP= is enough; add uaccess only for development and remove it in
# production (if the user can write to hidraw directly, gud's ownership is pierced).
```

> **Keep `gud` as root (Phases 1-4).** Dropping privileges is tempting, but this
> project needs writing to `/sys`, RAPL, hidraw and `HoldProfile` all at once;
> splitting that up with capabilities is premature optimization. The systemd
> hardening in §4.5 already narrows the attack surface.

### Sources — §6
- `[MEASUREMENT]` `/usr/include/linux/hidraw.h`, `ls -l /dev/hidraw*`,
  `/sys/class/hidraw/*/device/uevent`
- https://www.kernel.org/doc/html/latest/hid/hidraw.html
- https://crates.io/api/v1/crates/hidapi (2.6.6, 2026-05-15)
- https://crates.io/api/v1/crates/nix (0.31.3, 2026-05-11)

---

## 7. The Python GUI side

### 7.1 `[MEASUREMENT]` Installed versions and what they mean

```
python-gobject 3.56.3    gtk4 4.22.4    libadwaita 1.9.2    python 3.14.6
gi.events.GLibEventLoopPolicy  -> PRESENT (import succeeded)
python-dbus 1.4.0        (installed)
python-dbus-next         (NOT installed)
```

`Adw-1.typelib` and `Gtk-4.0.typelib` are present under `/usr/lib/girepository-1.0/`.

### 7.2 D-Bus: `Gio.DBusProxy` — against the other two options

| | `Gio.DBusProxy` (GLib) | `dbus-python` | `dbus-next` |
|---|---|---|---|
| Installed? | **yes** (ships with PyGObject) | yes | no |
| GTK main loop | **native** — the same GMainContext | needs the `dbus.mainloop.glib` bridge | asyncio, a separate bridge |
| async/await | **directly, with PyGObject 3.50+** | no (blocks) | yes |
| Property cache + `g-properties-changed` | **ready-made** | by hand | by hand |
| Maintenance status | together with GLib | dbus-python is "not recommended for new projects" (a widespread warning, `INFERENCE`) | active but small |

**Decision: `Gio.DBusProxy`.** No extra dependency, the same loop as GTK, and the
property cache and change signal come for free.

The `Gio.DBusProxy` API (lazka.github.io/pgi-docs):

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

### 7.3 The full skeleton — Adw + asyncio + the system bus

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
    """The single point of contact with gud. Every value on screen comes FROM HERE."""

    def __init__(self):
        super().__init__()
        self.proxy: Gio.DBusProxy | None = None
        self._dinleyiciler = []

    async def baglan(self):
        # If no callback parameter is given, PyGObject returns an awaitable (3.50+).
        self.proxy = await Gio.DBusProxy.new_for_bus(
            Gio.BusType.SYSTEM,
            Gio.DBusProxyFlags.NONE,      # load the properties, connect to the signals
            None,                          # info (GDBusInterfaceInfo)
            BUS_NAME,
            OBJ_PATH,
            IFACE,
            None,                          # cancellable
        )
        self.proxy.connect("g-properties-changed", self._on_props)
        self.proxy.connect("g-signal", self._on_signal)
        # if the daemon goes down / comes back:
        self.proxy.connect("notify::g-name-owner", self._on_owner)
        return self

    # --- reading: ALWAYS from the cache, the daemon fills the cache ---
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

    # --- writing: a method call, NOT a property Set ---
    async def uygula_profil(self, profil: str) -> tuple[str, str]:
        # timeout 120 s: a polkit dialog may open (the default 25 s is not enough).
        sonuc = await self.proxy.call(
            "UygulaProfil",
            GLib.Variant("(s)", (profil,)),
            Gio.DBusCallFlags.NONE,
            120_000,
            None,
        )
        return sonuc.unpack()[0]

    # --- signals ---
    def _on_props(self, proxy, changed: GLib.Variant, invalidated):
        d = changed.unpack()
        for cb in self._dinleyiciler:
            cb(d)

    def _on_signal(self, proxy, sender, signal_name, params):
        if signal_name == "DurumDegisti":
            alan, eski, yeni, kaynak = params.unpack()
            # the "kaynak" field: who changed the value (gud/ppd/asusd/kernel)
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

        page = Adw.PreferencesPage()
        group = Adw.PreferencesGroup(title="Power profile")

        self.profile_row = Adw.ComboRow(
            title="Profile",
            model=Gtk.StringList.new(["quiet", "balanced", "performance"]),
        )
        self.profile_row.connect("notify::selected", self._profile_selected)
        group.add(self.profile_row)

        # The EFFECT row: confirmed from throttle_thermal_policy. Not the intent.
        self.effective_row = Adw.ActionRow(title="Effective (confirmed from hardware)",
                                           subtitle="—")
        group.add(self.effective_row)

        # A warning banner if the daemon is absent / another daemon owns the field.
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

    def _update(self, _changed):
        if not self.client.daemon_alive():
            self.banner.set_title("gud is not running — values cannot be read")
            self.banner.set_revealed(True)
            return
        self.banner.set_revealed(False)
        self.effective_row.set_subtitle(self.client.effective_profile() or "—")

    def _profile_selected(self, row, _pspec):
        choice = row.get_model().get_string(row.get_selected())
        # KEEP a reference to the asyncio task (asyncio only holds a weak reference).
        self._task = asyncio.ensure_future(self._apply(choice))

    async def _apply(self, profile: str):
        outcome, detail = await self.client.apply_profile(profile)
        if outcome == "Applied":
            self.toasts.add_toast(Adw.Toast(title=f"{profile} applied"))
        elif outcome == "WrittenNoEffect":
            self.toasts.add_toast(Adw.Toast(title="Written but no effect"))
        elif outcome == "Reverted":
            self.toasts.add_toast(Adw.Toast(title=f"Reverted: {detail}"))
        else:
            self.toasts.add_toast(Adw.Toast(title=f"Rejected: {detail}"))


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
    # MANDATORY: bind the GLib event loop to asyncio. DO NOT use asyncio.run().
    asyncio.set_event_loop_policy(GLibEventLoopPolicy())
    Uygulama().run(None)


if __name__ == "__main__":
    main()
```

Two verbatim warnings from the PyGObject documentation:

> "Prefer starting your application using `Gio.Application` or
> `Gtk.Application` instead of `asyncio.run()`, which is incompatible."
>
> "Keep a reference to the tasks you create, as `asyncio` only maintains weak
> references to them."

The second warning is a real source of bugs: if you do not assign the result of
`asyncio.ensure_future(...)` somewhere, the task can be garbage-collected and
**silently cancelled**. That is what `self._gorev` / `self._baglanti_gorevi` are
for in the code above.

### 7.4 Widgets available in libadwaita 1.9.2

`[MEASUREMENT]` 1.9.2 is installed → all of the following are available:

| widget | since | use in GU606AX |
|---|---|---|
| `AdwToolbarView` | 1.4 | the main layout |
| `AdwPreferencesPage/Group/Row` | 1.0 | settings pages |
| `AdwSwitchRow` | 1.4 | "automatic profile on AC" |
| `AdwSpinRow` | 1.4 | charge limit (%), RAPL (W) |
| `AdwComboRow` | 1.0 | profile and EPP selection |
| `AdwBanner` | 1.3 | "gud is not running", "asusd owns this field" |
| `AdwToast` / `AdwToastOverlay` | 1.0 | `Sonuc` feedback |
| `AdwStatusPage` | 1.0 | "no dGPU temperature sensor" |
| `AdwNavigationView` / `AdwNavigationSplitView` | 1.4 | navigating to the fan-curve editor |
| `AdwBreakpoint` / `AdwBreakpointBin` | 1.4 | narrow-window adaptation |
| `AdwSpinner` | 1.6 | while waiting for the polkit dialog |
| `AdwDialog` / `AdwAlertDialog` | 1.5 | MUX change confirmation |
| `AdwSidebar` / `AdwViewSwitcherSidebar` | **1.9** | multi-page panel |
| `AdwShortcutsDialog` | 1.8 | shortcut help |
| `AdwWrapBox` | 1.7 | telemetry cards |

### 7.5 "Run in the background" behaviour

**An important architectural note:** in this application the GUI does **not need**
to run in the background — all the watching happens in `gud` (00-STRATEGY.md §1).
The profile stays correct while the GUI is closed. This is where you part ways
with G-Helper (a single process that sits in the tray), and it is the right call.

If the GUI still wants to sit in the tray, there are three options:

1. **`Gtk.Application` + `hold()`** — do not quit the application when the window
   is closed:
   ```python
   self.hold()          # bump the reference count
   window.connect("close-request", lambda w: (w.set_visible(False), True)[1])
   ```
   The problem: the "I closed it but it did not close" surprise for the user.
   Do not do this without a tray icon.

2. **The XDG Background portal** — if it is going to run sandboxed or you want to
   ask for autostart permission:
   ```
   org.freedesktop.portal.Background.RequestBackground(
       IN  parent_window s,
       IN  options a{sv},      # reason(s), autostart(b), commandline(as),
                               # dbus-activatable(b), handle_token(s)
       OUT handle o)
   Response: background(b), autostart(b)
   ```
   Unnecessary in a native (non-Flatpak) installation — `~/.config/autostart/*.desktop`
   is enough. `[MEASUREMENT]` `xdg-desktop-portal 1.22.1` + `xdg-desktop-portal-gnome 50.0`
   are installed, so the portal route is available on this machine.

3. **Do not stay in the background at all** (recommended). The GUI is a
   "viewer/adjuster". The persistent behaviour is `gud`'s job.

### 7.6 `[MEASUREMENT]` The tray icon under Wayland — it works on this machine, but it depends on an extension

```
$ busctl --user list | grep StatusNotifier
org.kde.StatusNotifierWatcher   51278  gnome-shell  boogie  :1.117  user@1000.service
```

`org.kde.StatusNotifierWatcher` is **owned by gnome-shell** — so the
StatusNotifierItem (SNI) protocol works in this session. The reason:

```
~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com
```

is installed (`[MEASUREMENT]`). GNOME Shell 50.3, Wayland.

**But:**

- GNOME's **own** official `status-icons@gnome-shell-extensions.gcampax.github.com`
  extension is installed too — it supports **XEmbed** (the old X11 tray), it does
  **not support AppIndicator/SNI** and there is no plan to. Under Wayland there is
  no XEmbed → that extension is of no use to you.
- `libayatana-appindicator` is **not installed** (`pacman -Q` → nothing). It is in
  the repositories (`extra/libayatana-appindicator 0.6.0`, and the same in
  `cachyos-extra-v3`).

**Three options:**

| option | pro | con |
|---|---|---|
| `libayatana-appindicator` (gi: `AyatanaAppIndicator3`) | easy API, ready-made menu | GTK3-based → a **second toolkit** gets loaded into a GTK4 application, theme/scaling mismatch |
| **Publish SNI by hand** (`org.kde.StatusNotifierItem` + `com.canonical.dbusmenu`) via `Gio.DBusConnection.register_object` | no dependency, GTK4 stays pure | writing the dbusmenu protocol by hand is ~300 lines |
| **A GNOME Shell extension** (JS) + D-Bus straight to `gud` | real integration into Quick Settings, the way GNOME wants it | a separate language (GJS), a separate versioning/compatibility burden |

`INFERENCE:` **do not add a tray icon** for Phase 2. GNOME Quick Settings already
shows the power profile and `gud` is in sync with ppd (HoldProfile). If a tray
need does emerge, a GNOME Shell extension is the right route in Phase 5+ —
because what the user actually wants is "a profile button in Quick Settings",
not an icon in a tray.

### Sources — §7
- https://pygobject.gnome.org/guide/asynchronous.html
- https://pygobject.gnome.org/news/pygobject-3-56.html
- https://gitlab.gnome.org/GNOME/pygobject/-/merge_requests/189 (asyncio integration, landed in 3.50)
- https://lazka.github.io/pgi-docs/Gio-2.0/classes/DBusProxy.html
- https://gnome.pages.gitlab.gnome.org/libadwaita/doc/1.9/
- https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Background.html
- https://extensions.gnome.org/extension/615/appindicator-support/
- https://github.com/ubuntu/gnome-shell-extension-appindicator
- `[MEASUREMENT]` `busctl --user list`, `pacman -Q`, `ls ~/.local/share/gnome-shell/extensions/`

---

## 8. Arch packaging

### 8.1 `[MEASUREMENT]` File locations — derived from the installed packages

From the `pacman -Ql` output:

| content | path | evidence |
|---|---|---|
| systemd unit | `/usr/lib/systemd/system/` | asusctl: `asusd.service`; ppd: `power-profiles-daemon.service`; supergfxctl: `supergfxd.service` |
| systemd preset | `/usr/lib/systemd/system-preset/` | supergfxctl: `supergfxd.preset` |
| udev rule | `/usr/lib/udev/rules.d/` | asusctl: `99-asusd.rules`; supergfxctl: `90-supergfxd-nvidia-pm.rules` |
| D-Bus bus policy | `/usr/share/dbus-1/system.d/` | asusctl: `asusd.conf`; supergfxctl: `org.supergfxctl.Daemon.conf` |
| D-Bus activation | `/usr/share/dbus-1/system-services/` | ppd: `org.freedesktop.UPower.PowerProfiles.service` |
| polkit action | `/usr/share/polkit-1/actions/` | ppd: `power-profiles-daemon.policy` |
| polkit rule (JS) | `/usr/share/polkit-1/rules.d/` (distribution) · `/etc/polkit-1/rules.d/` (administrator) | `50-default.rules` |
| binary | `/usr/bin/` | `asusd`, `asusctl`, `supergfxd`, `powerprofilesctl` |
| config | `/etc/<name>/` | asusctl: `/etc/asusd/` |

`/etc/udev/rules.d/` is **not for packages**, it is for the administrator. A
package uses `/usr/lib/udev/rules.d/`.

### 8.2 PKGBUILD skeleton

`paket/PKGBUILD`:

```bash
# Maintainer: <ad> <eposta>
pkgname=gu606ax
pkgver=0.1.0
pkgrel=1
pkgdesc="Power/fan/Aura control daemon and GUI for the ASUS ROG Zephyrus G16 (GU606AX)"
arch=('x86_64')
url="https://github.com/<user>/gu606ax"
license=('GPL-3.0-or-later')
depends=('dbus' 'polkit' 'systemd-libs' 'gcc-libs' 'glibc')
# Make the GUI a separate split package; you must be able to install the daemon without it.
makedepends=('cargo' 'git')
optdepends=(
  'python-gobject: GTK4 interface'
  'gtk4: GTK4 interface'
  'libadwaita: GTK4 interface'
)
backup=('etc/gu606ax/gud.toml')
install="${pkgname}.install"
source=("$pkgname-$pkgver.tar.gz::$url/archive/v$pkgver.tar.gz")
sha256sums=('SKIP')

prepare() {
    cd "$pkgname-$pkgver"
    export RUSTUP_TOOLCHAIN=stable
    # Download the dependencies up front -> build() can run fully offline.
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
    # TESTS THAT TOUCH HARDWARE are separated with --ignored (see 06 §9).
    # A package build runs ONLY the fake-sysfs tests.
    cargo test --frozen --release
}

package() {
    cd "$pkgname-$pkgver"

    install -Dm0755 target/release/gud "$pkgdir/usr/bin/gud"
    install -Dm0755 target/release/gu  "$pkgdir/usr/bin/gu"

    # systemd
    install -Dm0644 paket/gud.service \
        "$pkgdir/usr/lib/systemd/system/gud.service"

    # D-Bus bus policy (MANDATORY — without it a client cannot send messages to gud)
    install -Dm0644 paket/org.gu606ax.Gud.conf \
        "$pkgdir/usr/share/dbus-1/system.d/org.gu606ax.Gud.conf"

    # polkit actions
    install -Dm0644 paket/org.gu606ax.gud.policy \
        "$pkgdir/usr/share/polkit-1/actions/org.gu606ax.gud.policy"

    # udev (Aura hidraw permission — optional if gud is root)
    install -Dm0644 paket/99-gu606ax.rules \
        "$pkgdir/usr/lib/udev/rules.d/99-gu606ax.rules"

    # default config
    install -Dm0644 paket/gud.toml "$pkgdir/etc/gu606ax/gud.toml"

    # GUI
    install -dm0755 "$pkgdir/usr/share/gu606ax"
    cp -r gui/gu606ax "$pkgdir/usr/share/gu606ax/"
    install -Dm0755 gui/gu606ax-gui "$pkgdir/usr/bin/gu606ax-gui"
    install -Dm0644 paket/org.gu606ax.Gui.desktop \
        "$pkgdir/usr/share/applications/org.gu606ax.Gui.desktop"

    install -Dm0644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
    install -Dm0644 00-STRATEGY.md "$pkgdir/usr/share/doc/$pkgname/00-STRATEGY.md"
}
```

`paket/gu606ax.install`:

```bash
post_install() {
    # udev rules: a reload is enough, initramfs is NOT required
    # (power/hidraw events happen after boot; see the note in ornek/99-asus-profil-oto.rules)
    udevadm control --reload-rules 2>/dev/null || true

    cat <<'EOF'
:: gud is installed but NOT STARTED. First remove the conflicting automation:
::   sudo systemctl disable --now asus-ppd-izle
::   sudo rm -f /etc/udev/rules.d/99-asus-profil-oto.rules
:: and in /etc/asusd/asusd.ron:
::   change_platform_profile_on_ac: false
::   change_platform_profile_on_battery: false
::   platform_profile_linked_epp: false
:: Then:   sudo systemctl enable --now gud
:: Verify: systemctl is-active gud  (AND AGAIN AFTER A REBOOT)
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

> **Do not hand-write the `systemd.install` / `dbus` reload.** Arch's `pacman`
> hooks (`/usr/share/libalpm/hooks/`) already handle `systemd-daemon-reload`,
> `dbus-reload` and `systemd-udev-reload` — they fire the moment you drop a file
> under `/usr/lib/systemd/system/` or `/usr/share/dbus-1/`. The
> `udevadm control --reload-rules` call is still a harmless safety net.

### 8.3 `[MEASUREMENT]` A pitfall on this machine: `target-cpu=native`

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

**A package built with `-C target-cpu=native` only runs on this CPU (Panther
Lake).** That is fine for your own machine; if you are going to hand the package
to someone else or put it on the AUR, override it inside the PKGBUILD:

```bash
build() {
    export RUSTUP_TOOLCHAIN=stable
    export CARGO_TARGET_DIR=target
    # For the AUR/distribution: clear the machine-specific flag
    export RUSTFLAGS="${RUSTFLAGS//-C target-cpu=native/}"
    cargo build --frozen --release
}
```

`check` is enabled in `OPTIONS` → your `check()` function **will run on every
build**. That is the concrete reason for separating hardware-touching tests with
`#[ignore]` (§9).

### 8.4 Split-package proposal

```bash
pkgbase=gu606ax
pkgname=('gu606ax' 'gu606ax-gui')
```

Rationale: `gud` + `gu` depend only on `dbus`/`polkit`/`systemd`, while the GUI
pulls in `python-gobject` + `gtk4` + `libadwaita`. In a headless/server test you
should not be forced to install the GUI dependencies. Besides, in Phase 0 the GUI
**does not exist yet** — a split layout fits the phases.

### Sources — §8
- https://wiki.archlinux.org/title/Rust_package_guidelines
  (WebFetch blocked by Anubis; the body of `prepare()`/`build()` comes from a
  WebSearch quote: `cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"`,
  `cargo build --frozen --release --all-features`,
  `export RUSTUP_TOOLCHAIN=stable`, `export CARGO_TARGET_DIR=target`)
- `[MEASUREMENT]` `/usr/share/pacman/PKGBUILD.proto`, `/etc/makepkg.conf`,
  `/etc/makepkg.conf.d/rust.conf`, `pacman -Ql asusctl|power-profiles-daemon|supergfxctl`

---

## 9. Testing

### 9.1 Root-path injection — making hardware-touching code testable

**A single rule:** there will be **no constant** inside `gu-core` that starts with
`"/sys/..."`. Every path will be built on top of a `kok: PathBuf`.

```rust
// crates/gu-core/src/lib.rs
use std::path::{Path, PathBuf};

pub struct Cekirdek {
    kok: PathBuf,   // "/" in production, a tempdir in tests
}

impl Cekirdek {
    pub fn yeni(kok: impl AsRef<Path>) -> std::io::Result<Self> {
        Ok(Self { kok: kok.as_ref().to_path_buf() })
    }

    fn yol(&self, goreli: &str) -> PathBuf {
        // goreli ALWAYS starts with "sys/..." (WITHOUT a leading /),
        // otherwise PathBuf::join replaces the root with the absolute path. A classic bug.
        debug_assert!(!relative.starts_with('/'), "expected a relative path: {relative}");
        self.kok.join(goreli)
    }

    /// ALWAYS resolve platform-profile-N by name. The index is NEVER cached.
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
            format!("platform-profile provider not found: {driver_name}"),
        ))
    }
}
```

### 9.2 The fake sysfs tree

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

    /// Reproduces the GU606AX state measured on 2026-07-30 exactly.
    pub fn gu606ax() -> Self {
        let s = Self::yeni();
        // Set the indexes up DELIBERATELY REVERSED from the document: if the
        // assumption "0 = asus-wmi" has leaked into the code, let the test blow up.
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
        // PITFALL 9: USB-C sources also report online
        s.dosya("sys/class/power_supply/ucsi-source-psy-USBC000:001/type", "USB\n");
        s.dosya("sys/class/power_supply/ucsi-source-psy-USBC000:001/online", "1\n");
        s.dosya("sys/class/power_supply/ucsi-source-psy-USBC000:002/type", "USB\n");
        s.dosya("sys/class/power_supply/ucsi-source-psy-USBC000:002/online", "0\n");

        // hwmon — the numbers in the measured order, but they must not leak into the code
        for (n, ad) in [(0,"ACAD"),(1,"acpi_fan"),(2,"acpitz_0"),(3,"BAT1"),
                        (4,"nvme"),(5,"nvme"),(6,"asus"),(7,"asus_custom_fan_curve"),
                        (8,"coretemp"),(9,"ucsi_source_psy_USBC000:001"),
                        (10,"iwlwifi_1_8"),(11,"ucsi_source_psy_USBC000:002")] {
            s.dosya(&format!("sys/class/hwmon/hwmon{n}/name"), &format!("{ad}\n"));
        }
        s.dosya("sys/class/hwmon/hwmon6/fan1_input", "2100\n");
        s.dosya("sys/class/hwmon/hwmon6/fan2_input", "1900\n");
        s.dosya("sys/class/hwmon/hwmon8/temp1_input", "52000\n");

        // asus_armoury — 5 are readable, 6 give ENODEV (we cannot test ENODEV;
        // we represent it with "file missing", the code must handle both the same way)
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
    // Even if both USB-C sources are online=1, the result must depend on ACAD
    assert!(c.ac_online().unwrap());
    std::fs::write(s.kok().join("sys/class/power_supply/ACAD/online"), "0\n").unwrap();
    assert!(!c.ac_online().unwrap(), "USB-C supplies were mistaken for AC — trap 9");
}

#[test]
fn fan_duty_kafese_oturur() {
    // The floor(percent * 255 / 100) lattice. A read-modify-write cycle must not
    // walk the curve downwards (pitfall 4).
    for yuzde in 0..=100u32 {
        let raw = (yuzde * 255 / 100) as u8;
        let geri = (raw as u32 * 100 / 255) as u32;
        let tekrar = (geri * 255 / 100) as u8;
        assert_eq!(raw, again, "percent={percent} does not stay stable in the cage");
    }
}
```

**The limits of the fake tree — be honest:**

| real sysfs behaviour | can it be faked in a tempdir |
|---|---|
| resolution by `name`, index drift | **yes** |
| reading/writing values | **yes** |
| `ENOTSUP` (errno 95) on write | **no** — the filesystem accepts it |
| `ENODEV` (errno 19) on read | partly — represent it with "file missing" |
| `poll(POLLPRI)` notification | **no** — there is no kernfs event |
| "the write stuck but there was no effect" | **no** — that is exactly what the hardware test is for |
| `charge_control_end_threshold` persisting in the EC | **no** |

That is why the `Sonuc::YazildiEtkiYok` and `Sonuc::GeriAlindi` paths can only be
verified **on the real machine**. The fake tree does not test them; an
**injectable "writeback" fake** does:

```rust
/// For setting up the "I wrote it but something else is there on read-back" scenario in tests.
pub trait Yazici {
    fn yaz(&mut self, yol: &Path, deger: &str) -> std::io::Result<()>;
    fn oku(&self, yol: &Path) -> std::io::Result<String>;
}

/// Accepts the write but reverts to the old value after 1 read (a mimic of pitfall 3b).
pub struct EzenYazici { pub ezen_deger: String, pub kalan: u32 }
```

### 9.3 Integration testing on the real machine — running it safely

```rust
// crates/gu-core/tests/donanim.rs
// Every test in this file is #[ignore]. It does not run during a package build.
// By hand:  cargo test --test donanim -- --ignored --test-threads=1

#[test]
#[ignore = "real hardware"]
fn olculmus_gercekler_hala_gecerli() {
    let c = gu_core::Cekirdek::yeni("/").unwrap();

    // 1. There is NO quiet on the ACPI aggregate node
    let toplu = std::fs::read_to_string("/sys/firmware/acpi/platform_profile_choices").unwrap();
    assert!(!toplu.split_whitespace().any(|x| x == "quiet"),
        "REGRESSION: the aggregate node now HAS quiet — the kernel changed, update docs 01/02");

    // 2. There IS quiet on the asus-wmi node
    let dugum = c.profil_dugumu("asus-wmi").unwrap();
    let secenekler = std::fs::read_to_string(dugum.with_file_name("choices")).unwrap();
    assert!(secenekler.split_whitespace().any(|x| x == "quiet"));

    // 3. ppt_pl1_spl and its siblings give ENODEV
    for attr in ["ppt_pl1_spl", "ppt_pl2_sppt", "ppt_pl3_fppt",
                 "nv_dynamic_boost", "nv_temp_target", "nv_tgp"] {
        let p = format!("/sys/class/firmware-attributes/asus-armoury/attributes/{attr}/current_value");
        let r = std::fs::read_to_string(&p);
        assert!(r.is_err(), "REGRESSION: {attr} is readable now — a new lever has opened!");
    }

    // 4. There is no dGPU temperature sensor
    assert!(c.dgpu_sicakligi().is_none(),
        "SURPRISE: a dGPU temperature sensor showed up — telemetry can be extended");

    // 5. ACAD type=Mains, not the USB-C sources
    assert_eq!(std::fs::read_to_string("/sys/class/power_supply/ACAD/type").unwrap().trim(), "Mains");
}

#[test]
#[ignore = "WRITER — changes the profile, then reverts it"]
fn profil_yazimi_etkiyi_dogruluyor() {
    let mut c = gu_core::Cekirdek::yeni("/").unwrap();

    // FIRST save the current state; restore it when the test finishes.
    let onceki = c.profil_oku().unwrap();
    let onceki_epp = c.epp_oku().unwrap();
    let _geri = scopeguard::guard((), |_| {
        let mut c = gu_core::Cekirdek::yeni("/").unwrap();
        let _ = c.profil_yaz(&onceki);
        let _ = c.epp_yaz(&onceki_epp);
    });

    let sonuc = c.profil_yaz("quiet").unwrap();
    assert!(matches!(sonuc, gu_core::Sonuc::Uygulandi));

    // EFFECT confirmation: not the value, the ttp.
    assert_eq!(c.ttp().unwrap(), "2", "profile is quiet but ttp is not 2");

    // Pitfall 3b: is it still so after 2 seconds?
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert_eq!(c.ttp().unwrap(), "2", "Reverted: something wrote over it");
}
```

**Safety rules (for real-machine tests):**

1. **Every writing test restores its own state.** With `scopeguard` or `Drop` —
   it must run even on a panic.
2. **`--test-threads=1`.** If two tests write the profile at the same time, both
   see a wrong result. Alternative: `#[serial]` from the `serial_test` crate.
3. **`#[ignore]` is mandatory.** `check` is **enabled** in the `OPTIONS` of
   `/etc/makepkg.conf` (`[MEASUREMENT]`) — without ignoring, the machine's profile
   changes while you build a package.
4. **NO test writes MUX / `gpu_mux_mode` / `dgpu_disable`.** Until Phase 5, no
   automatic test should touch these; do it by hand, watching, once.
5. **Do not run hardware tests while `gud` is running.** Both write to the same
   node, and `GeriAlindi` gives a false positive. Check `systemctl is-active gud`
   at the start of the test and reject it with an `assert!` if it is active:
   ```rust
   assert!(!std::process::Command::new("systemctl")
       .args(["is-active", "--quiet", "gud"]).status().unwrap().success(),
       "gud is running — stop it before the hardware test");
   ```

### 9.4 Testing the D-Bus interface — without touching the real bus

zbus's `p2p` feature sets up a point-to-point connection with no bus daemon;
`gud`'s interface can be brought up with a fake `Cekirdek` and called from a test
client. Alternative: open a temporary **session** bus with `dbus-run-session` and
attach `gud` to it (instead of the system bus) — make the `Connection::system()`
call injectable, just like `Cekirdek`:

```rust
pub enum BusSecimi { Sistem, Ozel(zbus::Connection) }
```

The polkit side must be disabled in tests; a `Yetkilendirici` trait:

```rust
#[async_trait::async_trait]
pub trait Yetkilendirici: Send + Sync {
    async fn izin_var_mi(&self, hdr: &Header<'_>, action: &str) -> zbus::fdo::Result<()>;
}
pub struct PolkitYetkilendirici(AuthorityProxy<'static>);
pub struct HerZamanIzinVer;    // test only
```

### Sources — §9
- https://crates.io/api/v1/crates/tempfile
- `[MEASUREMENT]` `/etc/makepkg.conf` (`OPTIONS=(... check ...)`)
- Source of the pattern: `00-STRATEGY.md` §7 (the hardware-facts regression suite)

---

## 10. Contradictions — source X says one thing, Y was measured on this machine

### 10.1 "inotify does not work on sysfs"

**The claim in the sources (common internet lore):** sysfs does not support inotify.

**The kernel source:** half true. `kernfs_notify_workfn()` calls
`fsnotify_inode(inode, FS_MODIFY)` → **inotify does work.** But
`kernfs_fop_write_iter()` **contains no fsnotify call at all** → **a plain
userspace write generates no event.**

**The correct statement:** on sysfs, inotify is tied to the **same** trigger as
`poll(POLLPRI)`: the driver's `sysfs_notify()` call. Because `platform_profile`
calls it, asusd's inotify watching (the behaviour the user measured in 02) works
correctly. Because hwmon does not call it for `fanN_input`, neither of the two is
of any use there.

### 10.2 The `platform-profile-N` numbers in `04-sysfs-haritasi.md`

**The document (2026-07-30):** `platform-profile-0 = SoC Power Slider`,
`platform-profile-1 = asus-wmi`.

**`[MEASUREMENT 2026-07-31]`:** exactly the opposite.

**Not a contradiction — the pitfall itself.** The document already says "do not
trust the numbers". What is new: **the example output in the document is now
wrong too** — anyone reading the document and copying the example would write to
the wrong node. A note should be added to `04`: "the numbers below are from
2026-07-30 and have changed since".

### 10.3 asusctl does not use polkit

**Expectation:** a system daemon authorizes via polkit.

**`[MEASUREMENT]`:** `pacman -Ql asusctl | grep polkit` → **empty.** asusd has left
authorization to the D-Bus group policy (`adm`, `sudo`, `users`, `wheel`).

**Conclusion:** do not take asusd as the reference for polkit; **take ppd** (it
has both a `.policy` file and a `context="default"` bus policy).

### 10.4 The zbus documentation vs the measurement: reading before `poll`

**The docs / the kernel-source summary:** `kernfs_fop_open` contains
`of->event = atomic_read(&of_on(of)->event);` (the line the raw.githubusercontent
summarizer gave) — if that were true, `poll` on a fresh fd should **wait**.

**`[MEASUREMENT 2026-07-31]`:** on a fresh fd, `poll` returns `POLLPRI|POLLERR`
**immediately and continuously** (three consecutive `poll`s, six different
attributes).

**Which is right:** the measurement. `INFERENCE:` either that assignment is absent
or different in this kernel (7.1.5-cachyos), or the summarizer attributed the
line from `kernfs_fop_read_iter` to `kernfs_fop_open`. **The code's behaviour must
be written according to the measurement: read before you poll.** That is the
correct behaviour in either case anyway.

### 10.5 GNOME's official tray extension does not support SNI

**Expectation:** in GNOME 49+ there is an official solution for tray icons.

**Reality:** `status-icons@gnome-shell-extensions` supports **XEmbed** (X11), and
**does not support AppIndicator/SNI, with no plan to**. Under Wayland there is no
XEmbed → the official extension provides no tray icon on Wayland.

**`[MEASUREMENT]`:** SNI works on this machine, but thanks to the **third-party**
`appindicatorsupport@rgcjonas.gmail.com` extension. That is not a distribution
guarantee — if the user removes the extension, your tray icon disappears.

---

## 11. Where this research must change the strategy document

### 11.1 `00-STRATEGY.md` §5: the writable properties must go

The current draft:

```
org.gu606ax.Platform
  property  Profile            s   quiet|balanced|performance   writable
  property  Epp                s                                writable
```

**Change it to:** `Profile` and `Epp` become **read-only**; writing happens via
the `UygulaProfil(s) → (s,s)` and `UygulaEpp(s) → (s,s)` methods. The three
reasons are in §2.5 (polkit timeout, the `Sonuc` return value, header access).

### 11.2 An open end in `00-STRATEGY.md` §8 is closed: the re-imposition period

The open question: *"`gud`'s re-imposition period: a fixed interval, or only on an
inotify event?"*

**Answer: both, but the event source is not inotify, it is `poll(POLLPRI)`, and
the node being watched is `/sys/firmware/acpi/platform_profile`** (§5.4 — the only
attribute notified on all three write paths).

- **Event-based:** `POLLPRI` on the aggregate node → read back immediately and
  re-impose if needed. It catches every change originating from ppd/asusd/GNOME.
- **A timer is still needed:** in pitfall 3b asusd changes the EPP
  *asynchronously*, and the EPP node (`cpufreq/energy_performance_preference`)
  does not call `sysfs_notify()` `INFERENCE` → an EPP change produces no event.
  **Periodic read-back is mandatory for EPP.**
- Recommended: profile = event-based (+ a 250 ms / 2 s confirmation after the
  write), EPP = periodic read-back every 10 s.

### 11.3 Do not put a "tray icon" in Phase 2

§7.6: SNI works, but it depends on a user extension, and pulling in GTK3
(`libayatana-appindicator`) loads a second toolkit into a GTK4 application.
GNOME Quick Settings already shows the power profile and `gud` is in sync with it
through `HoldProfile`. If a tray request comes up, the right solution is a
**GNOME Shell extension**, in Phase 5+.

### 11.4 Four lines are critical in the `gud.service` hardening

§4.5: `PrivateDevices=false`, `ProtectKernelTunables=false`,
`ReadWritePaths=/sys/`, `RestrictAddressFamilies=AF_UNIX AF_NETLINK`.
If these are forgotten, hidraw / sysfs writing / udev **silently** stop working.
Add to Phase 1's exit criteria: *"with unit hardening enabled, the profile-write
and udev-event tests pass."*

### 11.5 One more item for Phase 0's exit criteria

Current: *"zero wrong-node writes across 100 consecutive profile changes."*

Add: *"the `gu izle` command uses 0% CPU for 10 minutes with `poll(POLLPRI)` on
`/sys/firmware/acpi/platform_profile`."* That is the only observable proof that
the busy-loop pitfall of §5.1 was avoided.

---

## 12. Open questions — not measured, not invented

1. **Does `#[zbus(header)]` work in a property setter?** The documentation says
   "method parameter attributes". Not critical since we chose the method
   approach, but a definitive answer is one micro-test away.
2. **How long does an `auth_admin_keep` temporary authorization live with a
   `system-bus-name` subject?** Does it ask again when the GUI is closed and
   reopened? Should be measured with `pkcheck`.
3. **Does `_store_and_notify()` really call `_notify_class_profile()`?** It was
   seen being called inside `platform_profile_store()`, but the function's body
   was not read verbatim in this session. The second row of the §5.4 table rests
   on this.
4. **Do hwmon `fanN_input`/`tempN_input` call `sysfs_notify()`?** `INFERENCE` no.
   Can be measured with a `poll` experiment (while the fan spins up).
5. **Does cpufreq `energy_performance_preference` call `sysfs_notify()`?** This is
   what §11.2 rests on. `INFERENCE` no — to be verified.
6. **ITE 8910 Aura: `write()` or `HIDIOCSFEATURE`?** The first experiment of Phase 4.
7. **Does the `DeviceAllow=char-hidraw rw` + `DevicePolicy=closed` combination
   leave `/dev/hidraw3` open?** Not tested on systemd 261.
8. **Is it possible to run `gud` unprivileged with `User=`?** RAPL + sysfs +
   hidraw + `HoldProfile` are needed together; which capability set suffices has
   not been measured. Staying root is recommended for Phases 1-4.

---

## 13. All sources (deduplicated)

**crates.io API** (queried 2026-07-31):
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
- https://wiki.archlinux.org/title/Rust_package_guidelines *(blocked by WebFetch
  Anubis; the content was taken from a WebSearch quote)*
- https://gitlab.com/asus-linux/asusctl (Makefile — installation paths)

**Sources that were unreachable (in this session):**
`www.freedesktop.org` (403), `wiki.archlinux.org` (Anubis),
`gitlab.archlinux.org` (Anubis), `aur.archlinux.org/cgit` (Anubis),
`git.kernel.org` (Anubis), `elixir.bootlin.com` (index page only),
`dbus2.github.io/zbus/service.html` (404 — the book has been restructured).

**Local measurement sources** (`[MEASUREMENT 2026-07-31]`, all read-only):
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
the Python `select.poll` experiment (`/tmp/.../polltest2.py`).
