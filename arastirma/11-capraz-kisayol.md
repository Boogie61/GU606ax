# Ek 4 — Çapraz masaüstü kısayol yolu (GNOME + KDE)

**Fiziksel tuştan (`ROG` = `XF86Launch1`/`XF86Launch3`, `Fn+F4` = `XF86Launch4`) uygulamaya
ulaşan, GNOME/Wayland ve KDE Plasma 6/Wayland'de **birlikte** çalışan yolun tam çıkarımı.**

Araştırma tarihi: **2026-07-31.**
Öncül belge: `09-tuslar-kisayollar.md` (GNOME tarafı, tuş envanteri, kernel zinciri).
Bu belge onun **KDE ayağını** ekler ve ortak soyutlamayı çıkarır.

> ### ⚠️ ÖLÇÜM SINIRI — bu belgenin en önemli uyarısı
> **Bu makinede KDE Plasma KURULU DEĞİL.** `plasmashell`, `kwin_wayland`, `kglobalacceld`,
> `kwriteconfig6`, `xdg-desktop-portal-kde` yok. Bu belgedeki **hiçbir KDE iddiası
> "ölçüldü" değildir.** KDE tarafı yalnızca:
> - `invent.kde.org` / `github.com/KDE` **kaynak kodu okuması**,
> - git etiketleri arası **kod karşılaştırması** (hangi Plasma sürümünde ne var),
> - `bugs.kde.org` / `develop.kde.org` **belgeleri**
> ile kuruldu. Kod alıntıları birebirdir; davranış çıkarımları **[CIKARIM]** ile işaretlidir.
>
> **İSTİSNA — gerçekten ölçülebilen KDE-ilişkili şey:** Qt 6.11.1 bu makinede **kuruludur**
> (`PyQt6` dahil). KDE'nin kısayol ayrıştırıcısı ve `kglobalshortcutsrc` biçimi **saf Qt**
> üzerine kuruludur; bu yüzden §B.4'teki tuş dizisi dönüşümleri **[ÖLÇÜLDÜ]** etiketlidir —
> KDE değil, **Qt** ölçülmüştür ve KDE aynı Qt çağrılarını yapar (§B.3 kodu bunu gösteriyor).

---

## 0. Otuz saniyelik özet

| Soru | Cevap | Kanıt |
|---|---|---|
| Tek bir kod yoluyla iki masaüstü kapsanır mı? | **Evet — XDG GlobalShortcuts portalı.** GNOME 48+ ve Plasma 5.27+ ikisi de uyguluyor. | §A, §B.1, §E |
| KDE'nin portal olgunluğu? | **GNOME'dan İLERİ.** `version = 2` (Plasma **6.5**+), `ConfigureShortcuts` var, çakışma tespiti var, reddedilenleri hatırlıyor. GNOME'da `version = 1` [ÖLÇÜLDÜ]. | §B.1, §B.2 |
| `XF86Launch1..4` iki tarafta da bağlanabilir mi? | **Evet.** GNOME: `xkb_keysym_from_name` ✅. KDE: `xkb_keysym_from_name` → `Qt::Key_Launch1..4` ✅ (1:1 eşleme, `"Launch (1)"` metni) [ÖLÇÜLDÜ, Qt 6.11.1]. | §B.4 |
| `XF86Fn_F5` gibi `_EVDEVK` keysym'leri? | GNOME: mutter kabul eder ama pratik değil. **KDE: SESSİZCE BOŞ kısayola dönüşür** — `QXkbCommon::keysymToQtKey` `0` döndürür, `QKeySequence(0)` boştur. | §B.4 🔴 |
| Ham keycode kaçış kapısı (`0x9c`)? | GNOME mutter: **var** (`is_keycode`). **KDE: YOK** — `xkb_keysym_from_name("0x9c")` = `NoSymbol` → parse hatası. | §B.3, §E.5 |
| `.desktop` dosyası şart mı? | **EVET, iki tarafta da, ve bu xdg-desktop-portal'ın kendisinden geliyor** (backend'den değil): `xdg-desktop-portal ≥ 1.21` `CreateSession`'da **boş `app_id`'yi reddediyor**. | §A.4 🔴 |
| Sistem servisi (`gud`, root) portalı kullanabilir mi? | **Hayır** — oturum veri yolu yok, `app_id` yok. Portal istemcisi **GUI** olmak zorunda. | §A.4, §G |
| Kullanıcı onayı? | **İki tarafta da evet, ilk `BindShortcuts`'ta.** KDE'de tuş dizisi düzenlenebilir bir diyalog; GNOME'da Ayarlar diyaloğu. KDE'de ön-yetkilendirme (`kde-authorized`) **global shortcuts için YOK**. | §B.5, §E.1 |
| Tam ekran oyunda çalışır mı? | **İkisinde de evet** — KWin'de `GlobalShortcutFilter`, `ForwardInputFilter`'dan **önce** (kod). GNOME'da `SHELL_ACTION_MODE_NORMAL`. **Ama** `keyboard-shortcuts-inhibit` etkinse KWin atlar. | §D.2, §D.3 |
| Kilit ekranında? | **İkisinde de hayır.** KDE'de `LockScreenFilter` daha önce; kaçış yolu `kglobalaccelrc` allowlist. GNOME'da `LOCK_SCREEN` biti yok. | §D.4, §C.7 |
| Masaüstü-yerel yol (portalsız)? | GNOME: `gsettings custom-keybindings`. **KDE: `khotkeys` Plasma 6'da SİLİNDİ**; yerine (a) `~/.local/share/kglobalaccel/*.desktop`, (b) **doğrudan `org.kde.KGlobalAccel` D-Bus** (`doRegister` + `setShortcutKeys`). | §C |
| Rust istemci | `ashpd 0.13.13` (2026-07-17), `global_shortcuts` özelliği. asusctl'in referansı. | §H.1 |
| Python istemci | **`libportal`'da GlobalShortcuts YOK** [ÖLÇÜLDÜ: `Xdp-1.0.gir`'de sıfır eşleşme]. `Gio.DBusProxy` ile elle yazılacak. | §H.2 |
| **ÖNERİ** | **Birincil: portal (GUI'de, `ashpd`/`Gio`).** **Yedek: masaüstü-yerel yazıcı** (GNOME `gsettings`, KDE `kglobalaccel` D-Bus). **Son çare: `gud` evdev** (yalnız oturum-dışı senaryolar). | §I |

---

## 1. Kapsam ve terimler

Bu belge üç ayrı mekanizmayı karşılaştırıyor:

| Kısaltma | Ne | Nerede çalışır |
|---|---|---|
| **P** (portal) | `org.freedesktop.portal.GlobalShortcuts` | Kullanıcı oturumundaki **GUI** süreci |
| **N** (native) | GNOME `gsettings` custom-keybinding / KDE `kglobalaccel` | Kurulum betiği veya GUI, kullanıcı oturumu |
| **E** (evdev) | `/dev/input/eventN` doğrudan okuma | `gud` (root, systemd **system** servisi) |

Hedef tuşlar (`09-tuslar-kisayollar.md` §A.9'dan):

| Fiziksel tuş | evdev `KEY_*` | X keysym | Qt `Key_*` | Qt portable metin |
|---|---|---|---|---|
| ROG (HID yolu) | `KEY_PROG1` (148) | `XF86Launch1` `0x1008ff41` | `Key_Launch1` `0x010000a3` | `Launch (1)` |
| Fn+← (prev aura) | `KEY_PROG2` (149) | `XF86Launch2` `0x1008ff42` | `Key_Launch2` `0x010000a4` | `Launch (2)` |
| ROG (WMI yolu) / Fn+→ | `KEY_PROG3` (202) | `XF86Launch3` `0x1008ff43` | `Key_Launch3` `0x010000a5` | `Launch (3)` |
| Fn+F4 (Aura) | `KEY_PROG4` (203) | `XF86Launch4` `0x1008ff44` | `Key_Launch4` `0x010000a6` | `Launch (4)` |
| Fn+F5 (fan) | *(evdev'e çıkmıyor)* | — | — | — |

> Son satır kritik: `09` §B.2/§B.3'te kanıtlandı — Fn+F5 kernel içinde `platform_profile_cycle()`'a
> gidiyor, **hiçbir kısayol mekanizması onu göremez.** Bu belge onu tekrar tartışmıyor.

---

## 2. Bu bölümün geri kalanı

Aşağıdaki bölümler sırayla:
- **§A** — portal spesifikasyonu ve `xdg-desktop-portal` ön yüzünün dayattığı kurallar (ham kod)
- **§B** — `xdg-desktop-portal-kde` uygulaması (ham kod, sürüm tarihçesi, Qt duvarı)
- **§C** — KDE yerel yolu (`kglobalshortcutsrc`, `.desktop`, D-Bus)
- **§D** — KWin tarafı: tuş nereden geliyor, ne zaman çalışmıyor
- **§E** — GNOME tarafının derinleştirilmesi (09'a eklenenler)
- **§F** — ortak soyutlama önerisi
- **§G** — karar matrisi
- **§H** — istemci kütüphaneleri (Rust `ashpd`, Python)
- **§I** — öneri ve `00-STRATEJI.md` r2 etkisi
- **§J** — açık sorular
- **Kaynaklar**

---

## A. XDG GlobalShortcuts portalı — spesifikasyon ve ön yüz kuralları

### A.1 Ön yüz D-Bus arayüzü — `org.freedesktop.portal.GlobalShortcuts`

Spesifikasyon XML'i (birebir, `09` §C.2'den; kaynak
<https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/data/org.freedesktop.portal.GlobalShortcuts.xml>).
Belge başlığı: *"This documentation describes version 2 of this interface."*

```xml
<interface name="org.freedesktop.portal.GlobalShortcuts">

  <method name="CreateSession">
    <arg type="a{sv}" name="options" direction="in"/>
    <arg type="o" name="handle" direction="out"/>
  </method>
  <!-- options: handle_token (s), session_handle_token (s)
       Response: session_handle (s)  [tip HATASI olarak 's', geriye uyumluluk icin oyle kaliyor] -->

  <method name="BindShortcuts">
    <arg type="o" name="session_handle" direction="in"/>
    <arg type="a(sa{sv})" name="shortcuts" direction="in"/>
    <arg type="s" name="parent_window" direction="in"/>
    <arg type="a{sv}" name="options" direction="in"/>
    <arg type="o" name="request_handle" direction="out"/>
  </method>
  <!-- shortcuts girdisi: (shortcut_id, { "description": s, "preferred_trigger": s })
       "An application can only attempt bind shortcuts of a session once."
       Response: shortcuts (a(sa{sv})) -> { "description": s, "trigger_description": s }
       trigger_description = KULLANICIYA GOSTERILECEK metin, makine okunur DEGIL. -->

  <method name="ListShortcuts">
    <arg type="o" name="session_handle" direction="in"/>
    <arg type="a{sv}" name="options" direction="in"/>
    <arg type="o" name="request_handle" direction="out"/>
  </method>
  <!-- "If BindShortcuts was called for session all active shortcuts for session are
       returned. Otherwise returns the shortcuts that were sucessfully bound in a
       previous session by this application." -->

  <method name="ConfigureShortcuts">
    <arg type="o" name="session_handle" direction="in"/>
    <arg type="s" name="parent_window" direction="in" />
    <arg type="a{sv}" name="options" direction="in"/>
  </method>
  <!-- options: activation_token (s).  "This method was added in version 2." -->

  <signal name="Activated">
    <arg type="o" name="session_handle" direction="out"/>
    <arg type="s" name="shortcut_id" direction="out"/>
    <arg type="t" name="timestamp" direction="out"/>
    <arg type="a{sv}" name="options" direction="out"/>
  </signal>
  <!-- timestamp: "the time of activation with millisecond granularity,
       with an undefined base."  -> MUTLAK ZAMAN DEGIL. Fark almak icin kullan.
       options: activation_token (s) -> pencere ONE GETIRMEK icin gerekli. -->

  <signal name="Deactivated">
    <arg type="o" name="session_handle" direction="out"/>
    <arg type="s" name="shortcut_id" direction="out"/>
    <arg type="t" name="timestamp" direction="out"/>
    <arg type="a{sv}" name="options" direction="out"/>
  </signal>

  <signal name="ShortcutsChanged">
    <arg type="o" name="session_handle" direction="out"/>
    <arg type="a(sa{sv})" name="shortcuts" direction="out"/>
  </signal>

  <property name="version" type="u" access="read"/>
</interface>
```

**Bu makinede canlı ölçüm [ÖLÇÜLDÜ, 2026-07-31]:**

```
$ busctl --user introspect org.freedesktop.portal.Desktop \
      /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts
NAME                TYPE     SIGNATURE        RESULT/VALUE FLAGS
.BindShortcuts      method   oa(sa{sv})sa{sv} o            -
.ConfigureShortcuts method   osa{sv}          -            -
.CreateSession      method   a{sv}            o            -
.ListShortcuts      method   oa{sv}           o            -
.version            property u                1            emits-change
.Activated          signal   osta{sv}         -            -
.Deactivated        signal   osta{sv}         -            -
.ShortcutsChanged   signal   oa(sa{sv})       -            -
```

> Ön yüz `ConfigureShortcuts`'ı **her zaman** sunar (xdg-desktop-portal'ın kendi kodu);
> gerçekten çalışıp çalışmadığı **backend'in `version`'ına** bağlıdır. Bu makinede `version = 1`
> → GNOME backend'i `ConfigureShortcuts` sunmuyor → çağrı **başarısız**.
> KDE'de `version = 2` (Plasma 6.5+) → **çalışır** (§B.1).

### A.2 Backend (impl) arayüzü — `org.freedesktop.impl.portal.GlobalShortcuts`

Backend imzaları ön yüzden **farklı**: her metoda `handle` **ve** `app_id` eklenir.

GNOME backend'i, bu makinede [ÖLÇÜLDÜ]:
```
$ busctl --user introspect org.freedesktop.impl.portal.desktop.gnome \
      /org/freedesktop/portal/desktop org.freedesktop.impl.portal.GlobalShortcuts
NAME              TYPE     SIGNATURE         RESULT/VALUE FLAGS
.BindShortcuts    method   ooa(sa{sv})sa{sv} ua{sv}       -
.CreateSession    method   oosa{sv}          ua{sv}       -
.ListShortcuts    method   oo                ua{sv}       -
.version          property u                 1            emits-change
.Activated        signal   osta{sv}          -            -
.Deactivated      signal   osta{sv}          -            -
.ShortcutsChanged signal   oa(sa{sv})        -            -
```

KDE backend'inin aynı arayüzü, **başlık dosyasından birebir**
(`xdg-desktop-portal-kde/src/globalshortcuts.h`):

```cpp
class GlobalShortcutsPortal : public QDBusAbstractAdaptor
{
    Q_OBJECT
    Q_DISABLE_COPY(GlobalShortcutsPortal)
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.impl.portal.GlobalShortcuts")
    Q_PROPERTY(uint version READ version CONSTANT)
public:
    explicit GlobalShortcutsPortal(QObject *parent);
    ~GlobalShortcutsPortal() override;

    uint version() const;

public Q_SLOTS:
    void BindShortcuts(const QDBusObjectPath &handle,
                       const QDBusObjectPath &session_handle,
                       const Shortcuts &shortcuts,
                       const QString &parent_window,
                       const QVariantMap &options,
                       const QDBusMessage &message,
                       uint &replyResponse,
                       QVariantMap &replyResults);
    uint CreateSession(const QDBusObjectPath &handle,
                       const QDBusObjectPath &session_handle,
                       const QString &app_id,
                       const QVariantMap &options,
                       QVariantMap &results);
    uint ListShortcuts(const QDBusObjectPath &handle, const QDBusObjectPath &session_handle, QVariantMap &results);
    void ConfigureShortcuts(const QDBusObjectPath &session_handle, const QString &parent_window, const QVariantMap &options);

Q_SIGNALS:
    void Activated(const QDBusObjectPath &session_handle, const QString &shortcutId, quint64 timestamp, const QVariantMap &unused = {});
    void Deactivated(const QDBusObjectPath &session_handle, const QString &shortcutId, quint64 timestamp, const QVariantMap &unused = {});
    void ShortcutsChanged(const QDBusObjectPath &session_handle, const Shortcuts &shortcuts);
};
```

> `Shortcuts` tipi `a(sa{sv})`; kurucuda `Q_ASSERT` ile doğrulanıyor:
> ```cpp
> Q_ASSERT(QLatin1String(QDBusMetaType::typeToSignature(QMetaType(qMetaTypeId<Shortcuts>()))) == QLatin1String("a(sa{sv})"));
> ```

### A.3 Tetikleyici dilbilgisi — XDG shortcuts spesifikasyonu

<https://specifications.freedesktop.org/shortcuts/latest/>

```
Dilbilgisi:     [MODIFIER+]...[MODIFIER+]KEY
Modifikatorler: CTRL, ALT, SHIFT, NUM, LOGO          (spec'te bes tane)
Tus adi:        xkbcommon keysym adi, XKB_KEY_ oneki ATILMIS
                "Identifiers only contain alphanumerical values and underscore (_)"
Ornekler:       a          CTRL+a          CTRL+SHIFT+a         CTRL+ALT+Return
Ayrisma:        "Shortcuts will be parsed until an undocumented character is found."
```

Spesifikasyonun açık sınırı, birebir: *"This document contemplates simple keyboard shortcuts
right now."*

**İki uygulama arasındaki modifier farkı (🔴 önemli):**

| Modifier | XDG spec | GNOME (`portal_trigger_to_settings`) | KDE (`XdgShortcut::parse`) |
|---|---|---|---|
| `CTRL` | ✅ | `<ctrl>` | `Qt::ControlModifier` |
| `SHIFT` | ✅ | `<shift>` | `Qt::ShiftModifier` |
| `ALT` | ✅ | `<alt>` | `Qt::AltModifier` |
| `NUM` | ✅ | `<mod2>` | `Qt::KeypadModifier` |
| `LOGO` | ✅ | `<super>` | `Qt::MetaModifier` |
| **`CAPS`** | ❌ spec'te yok | ❌ **bilinmeyen parça → aynen geçer, bozuk hızlandırıcı** | ✅ `Qt::GroupSwitchModifier` |

> KDE spec-dışı bir altıncı modifier (`CAPS`) kabul ediyor. **Kullanma** — GNOME'da bozulur.
> `gud`/`gu` yalnız spec'teki beşliyi kullansın. Bizim durumumuzda **hiç modifier yok**:
> düz `XF86Launch1`.

### A.4 🔴 `app_id` ZORUNLU — ve bu backend'den değil, ön yüzden geliyor

Bu, çapraz-masaüstü tasarımın en sert kısıtı ve **09'da eksikti.**

`xdg-desktop-portal`, `desktop-portal/global-shortcuts.c`, `handle_create_session()` — **birebir**:

```c
  REQUEST_AUTOLOCK (request);

  /* shortcuts really need to be scoped to a specific app */
  if (g_strcmp0 (xdp_app_info_get_id (request->app_info), "") == 0)
    {
      g_dbus_method_invocation_return_error (invocation,
                                             XDG_DESKTOP_PORTAL_ERROR,
                                             XDG_DESKTOP_PORTAL_ERROR_NOT_ALLOWED,
                                             "An app id is required");
      return G_DBUS_METHOD_INVOCATION_HANDLED;
    }
```

**Hangi sürümde geldi [ÖLÇÜLDÜ — git etiketleri arası grep]:**

| xdg-desktop-portal etiketi | `"An app id is required"` var mı |
|---|---|
| `1.18.4` | ❌ |
| `1.20.0` | ❌ |
| `1.20.3` | ❌ |
| **`1.21.0`** | ✅ **(burada geldi)** |
| `1.22.0` | ✅ |

Bu makinede kurulu: **`xdg-desktop-portal 1.22.1-2.1`** → **kural geçerli.**

#### `app_id` nereden geliyor — iki yol

**Yol 1 — otomatik: systemd kullanıcı birimi adından.**
`shared/xdp-app-info-host.c`, birebir:

```c
static gboolean
get_app_from_pid (pid_t      pid,
                  char     **app_id_out,
                  GAppInfo **app_info_out)
{
#if HAVE_LIBSYSTEMD
  g_autofree char *unit = NULL;
  g_autofree char *desktop_id = NULL;
  g_autofree char *app_id = NULL;
  g_autoptr(GDesktopAppInfo) desktop_app_info = NULL;
  int res;

  res = sd_pid_get_user_unit (pid, &unit);
  /*
   * The session might not be managed by systemd or there could be an error
   * fetching our own systemd units or the unit might not be started by the
   * desktop environment (e.g. it's a script run from terminal).
   */
  if (res == -ENODATA || res < 0 || !unit || !g_str_has_prefix (unit, "app-"))
    return FALSE;

  app_id = _xdp_app_info_host_parse_app_id_from_unit_name (unit);

  desktop_id = g_strconcat (app_id, ".desktop", NULL);
  desktop_app_info = g_desktop_app_info_new (desktop_id);

  if (!desktop_app_info)
    return FALSE;
  ...
```

Birim adı ayrıştırması, birebir:

```c
  /*
   * From https://systemd.io/DESKTOP_ENVIRONMENTS/ the format is one of:
   * app[-<launcher>]-<ApplicationID>-<RANDOM>.scope
   * app[-<launcher>]-<ApplicationID>-<RANDOM>.slice
   */
  regex1 = g_regex_new ("^app-(?:[[:alnum:]]+\\-)?(.+?)(?:\\-[[:alnum:]]*)(?:\\.scope|\\.slice)$", 0, 0, &error);
  /*
   * app[-<launcher>]-<ApplicationID>-autostart.service -> no longer true since systemd v248
   * app[-<launcher>]-<ApplicationID>[@<RANDOM>].service
   */
  regex2 = g_regex_new ("^app-(?:[[:alnum:]]+\\-)?(.+?)(?:@[[:alnum:]]*|\\-autostart)?\\.service$", 0, 0, &error);
```

> **Pratik sonuç:** GUI **uygulama menüsünden / .desktop üzerinden** başlatılırsa
> (GNOME Shell ve Plasma ikisi de `app-<appid>-<RANDOM>.scope` cgroup'u yaratır),
> `app_id` **otomatik** çözülür ve `Registry.Register` **gerekmez**.
> **Terminalden `./gu-gui` diye başlatılırsa `app_id = ""` → portal reddeder.**
> Geliştirme sırasında en sık karşılaşılacak hata budur.

**Yol 2 — açık kayıt: `org.freedesktop.host.portal.Registry.Register(s app_id, a{sv} options)`.**

`desktop-portal/registry.c`, birebir:

```c
static XdpAppInfo *
register_host_app_info_sync (Registry               *registry,
                             GDBusMethodInvocation  *invocation,
                             const char             *app_id,
                             GCancellable           *cancellable,
                             GError                **error)
{
  XdpAppInfoRegistry *app_info_registry = registry->app_info_registry;
  const char *sender = g_dbus_method_invocation_get_sender (invocation);
  g_autoptr(XdpAppInfo) detected_app_info = NULL;
  g_autoptr(XdpAppInfo) app_info = NULL;

  if (xdp_app_info_registry_has_sender (app_info_registry, sender))
    {
      g_set_error (error, G_IO_ERROR, G_IO_ERROR_FAILED,
                   "Connection already associated with an application ID");
      return NULL;
    }
  ...
  if (!xdp_app_info_is_host (detected_app_info))
    {
      g_set_error (error, G_IO_ERROR, G_IO_ERROR_FAILED,
                   "Can't manually register a %s application",
                   xdp_app_info_get_engine_display_name (detected_app_info));
      return NULL;
    }
  ...
}

static gboolean
handle_register (XdpDbusHostRegistry   *object,
                 GDBusMethodInvocation *invocation,
                 const char            *arg_app_id,
                 GVariant              *arg_options)
{
  ...
  if (g_strcmp0 (xdp_app_info_get_id (app_info), arg_app_id) != 0)
    {
      g_dbus_method_invocation_return_error (invocation,
                                             XDG_DESKTOP_PORTAL_ERROR,
                                             XDG_DESKTOP_PORTAL_ERROR_INVALID_ARGUMENT,
                                             "Registered too late");
      return G_DBUS_METHOD_INVOCATION_HANDLED;
    }
  ...
}
```

**`.desktop` şartı — nereden geliyor.** `Register` yolunda `XDP_APP_INFO_FLAG_REQUIRE_GAPPINFO`
bayrağı set ediliyor (`xdp_app_info_host_new_registered`), ve:

`shared/xdp-app-info.c`, birebir:

```c
static gboolean
xdp_app_info_initable_init (GInitable     *initable,
                            GCancellable  *cancellable,
                            GError       **error)
{
  XdpAppInfo *app_info = XDP_APP_INFO (initable);
  XdpAppInfoPrivate *priv = xdp_app_info_get_instance_private (app_info);

  priv->gappinfo =
    XDP_APP_INFO_GET_CLASS (app_info)->create_gappinfo (app_info);

  if ((priv->flags & XDP_APP_INFO_FLAG_REQUIRE_GAPPINFO) && !priv->gappinfo)
    {
      g_set_error (error, G_IO_ERROR, G_IO_ERROR_NOT_FOUND,
                   "App info not found for '%s'", priv->id);
      return FALSE;
    }

  return TRUE;
}

static GDesktopAppInfo *
xdp_app_info_real_create_gappinfo (XdpAppInfo *app_info)
{
  XdpAppInfoPrivate *priv = xdp_app_info_get_instance_private (app_info);
  g_autoptr(GDesktopAppInfo) gappinfo = NULL;
  g_autofree char *desktop_id = NULL;

  desktop_id = g_strconcat (priv->id, ".desktop", NULL);
  gappinfo = g_desktop_app_info_new (desktop_id);
  ...
```

**Bu makinede canlı [ÖLÇÜLDÜ]:** `Registry` **ayrı bir bus adı değil**, `portal.Desktop`
üstünde bir arayüz:

```
$ busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
      org.freedesktop.DBus GetNameOwner s "org.freedesktop.host.portal.Registry"
Call failed: The name does not have an owner        <-- AYRI BIR BUS ADI YOK

$ busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop | grep -A8 Registry
org.freedesktop.host.portal.Registry       interface -                 -            -
.Register                                  method    sa{sv}            -            -
.RegisterGame                              method    i                 i            -
.RegisterGameByPIDFd                       method    hh                i            -
.RegisterGameByPid                         method    ii                i            -
.UnregisterGame                            method    i                 i            -
.UnregisterGameByPIDFd                     method    hh                i            -
.UnregisterGameByPid                       method    ii                i            -
```

**Doğru çağrı:** bus adı `org.freedesktop.portal.Desktop`,
nesne `/org/freedesktop/portal/desktop`, arayüz `org.freedesktop.host.portal.Registry`,
metot `Register(s app_id, a{sv} options)`.

> `RegisterGame*` metotları upstream'de **yok** — CachyOS yaması. `gud` için gereksiz.

**Register kuralları özeti (koddan kesin):**
1. Bağlantı başına **en fazla bir kez** (`"Connection already associated with an application ID"`).
2. **Herhangi bir portal metodundan önce** (`"Registered too late"`).
3. `<app_id>.desktop` XDG veri dizinlerinde **bulunmalı**, yoksa `"App info not found for '<id>'"`.
4. Sandbox'lı (Flatpak/Snap) uygulamalarda **çalışmaz** ve gerekmez (`"Can't manually register a ... application"`).

### A.5 Oturum (session) nesne yolu — KDE'de bileşen adını etkiliyor

`desktop-portal/xdp-session.c`, birebir:

```c
  id = g_strdup_printf (DESKTOP_DBUS_PATH "/session/%s/%s",
                        sender_escaped, session->token);

  while (!xdp_context_claim_object_path (session->context, id))
    {
      g_autofree char *t = xdp_generate_token ();
      g_clear_pointer (&id, g_free);
      id = g_strdup_printf (DESKTOP_DBUS_PATH "/session/%s/%s/%s",
                            sender_escaped,
                            session->token,
                            t);
    }
```

Yani yol = `/org/freedesktop/portal/desktop/session/<gonderen_kacisli>/<session_handle_token>`.
`session_handle_token`'ı **uygulama seçer**. KDE bunu `app_id` boşken bileşen adı olarak
kullanıyor (§B.6) — ama §A.4 sayesinde `app_id` asla boş olamaz, dolayısıyla bu yol
pratikte ölü. Yine de bilinmeli.

---

## B. `xdg-desktop-portal-kde` — gerçek olgunluk

### B.1 Sürüm tarihçesi — hangi Plasma'da ne var

`src/globalshortcuts.cpp` commit geçmişi (GitHub aynası `KDE/xdg-desktop-portal-kde`,
API ile çekildi 2026-07-31). **Tam liste, birebir:**

```
2026-07-15 0d743a716 globalshortcuts: Do not register shortcuts on session creation
2026-04-13 3b734a473 Add a suppresion to keep a two step transform a loop
2026-03-13 66b0bc80f Do not shadow things
2026-03-13 31adc06d1 Explicit'ify constructors
2025-12-05 8c842d561 include mocs
2025-11-10 7f3cd8d7c globalshortcuts: Deduplicate requested shortcuts
2025-11-10 9eedec763 globalshortcuts: Clear old shortcuts also if we don't have any new ones
2025-11-06 11123c337 Move GlobalShortcutSession with global shortcut code
2025-11-05 43ce81144 Avoid use of QDBusVirtualObject in Session / Change contstruction
2025-10-29 f965bcf5c globalshortcuts: Remember denied shortcuts
2025-07-22 0b16eb0ba globalshortcuts: Return shortcuts when dialog is accepted
2025-06-27 13bf9d65f port to a proper qml module
2025-06-23 9bfae7494 globalshortcuts: Set main window after creating it
2025-04-24 00c3a2795 Fix the global shortcuts dialog
2025-04-24 7575abb6a Add missing return
2025-04-12 b8cb56215 Fix minor typos
2025-04-07 9bb75ee7e Introduce templated getSession overload
2025-04-01 8cc4b7812 Set the prefered keysequence as the default one
2025-03-28 0f20988e2 Introduce a enum for portal response codes
2025-03-11 a161e14b2 Implement global shortcuts portal v2
2025-01-29 c06833fa2 Fix plain literals to QString
2024-12-12 324a89d28 Use a dedicated type for transferring shortcut infos
2024-12-01 2fd2d0933 Improve the global shortcuts workflow
2024-02-25 487965429 GlobalShortcuts: mark results unused in CreateSession
2024-02-23 dda495e75 GlobalShortcuts: Load existing shortcuts at session creation
2024-02-23 a748343ee GlobalShortcuts: Set shortcuts in BindShortcuts
2023-07-04 e6e9b5874 We depend against qt6 now
2023-01-18 39a486732 Prefer to use qdbus_cast to declaration + operator>>
2022-03-25 f0e3102c9 Implementation of the GlobalShortcuts portal
```

**Etiketler arası dosya varlığı / `version()` değeri [ÖLÇÜLDÜ — her etiket ayrı çekildi]:**

| Plasma etiketi | `src/globalshortcuts.cpp` | `version()` | `ConfigureShortcuts` | `Rejected` (reddi hatırlama) |
|---|---|---|---|---|
| `v5.24.0` | ❌ HTTP 404 | — | — | — |
| `v5.25.0` | ❌ 404 | — | — | — |
| `v5.26.0` | ❌ 404 | — | — | — |
| **`v5.27.0`** | ✅ **ilk sürüm** | 1 | ❌ | ❌ |
| `v6.0.0` | ✅ | 1 | ❌ | ❌ |
| `v6.3.6` | ✅ | 1 | ❌ | 0 kez |
| `v6.4.0` | ✅ | **1** | ❌ (0 kez) | 1 kez |
| **`v6.5.0`** | ✅ | **2** | ✅ **2 kez** | 1 kez |
| `v6.6.0` | ✅ | 2 | ✅ | **2 kez** |
| `v6.7.0` | ✅ | 2 | ✅ | 2 kez |

> **Not:** `v5.25`/`v5.26` etiketlerinde dosya yok ama commit 2022-03-25 tarihli. Bu, kodun
> `master`'a girip **5.27 dalına** alındığını gösteriyor. Kesin ilk kullanıcı sürümü:
> **Plasma 5.27 (Şubat 2023).**

**🔴 Olgunluk kırılma noktaları — `gud` için doğrudan sonuçlar:**

1. **Plasma < 6.0: `BindShortcuts` gerçekten kısayol KURMUYORDU.**
   `bugs.kde.org` **#474741** (*"Binding Global Shortcuts through the Portal fails with Python"*,
   Plasma 5.27.8'de bildirildi). Geliştirici cevabı, birebir:
   > *"The protocol changed to accept shortcuts in BindShortcuts instead of CreateSession.
   > xdg-desktop-portal no longer forwards shortcuts from CreateSession so before this change,
   > no shortcuts could be created."*
   Düzeltme commit'leri: `a748343e` (master, 2024-03-06) ve `726d22c7` (Plasma/6.0 cherry-pick,
   2024-03-07). **Yani KDE'de portal kısayolu ancak Plasma 6.0'dan itibaren gerçekten çalışıyor.**
   *(Ve bu hata bir Python istemcisiyle bulundu — bizim GUI'miz de Python. Not edilmeli.)*

2. **`ConfigureShortcuts` (v2) → Plasma 6.5 (Ekim 2025).** Daha eski Plasma'da,
   kullanıcı reddederse uygulama içinden yeniden yapılandırma UI'ı açılamaz — asusctl'in
   `if gs.version() >= 2` kontrolü tam bu yüzden var.

3. **"Reddedilenleri hatırlama" → Plasma 6.6 (Şubat 2026).** Daha eskisinde her açılışta
   onay diyaloğu tekrar gelebilir.

4. **`0d743a716` (2026-07-15) "Do not register shortcuts on session creation"** — henüz
   yayınlanmamış olabilir (6.7 sonrası). `CreateSession` sırasındaki `loadActions()` davranışı
   değişiyor. **[CIKARIM]** `ListShortcuts`'ın `BindShortcuts` öncesi davranışı sürüme göre
   oynak; `gud` buna bel bağlamamalı.

**Pratik alt sınır önerisi: Plasma 6.5.** 6.0–6.4 arası "çalışır ama eksik", <6.0 "çalışmaz".

### B.2 `GlobalShortcutsPortal` — birebir kaynak (kritik kısımlar)

`xdg-desktop-portal-kde/src/globalshortcuts.cpp`, `master` (2026-07-31):

```cpp
uint GlobalShortcutsPortal::version() const
{
    return 2;
}

uint GlobalShortcutsPortal::CreateSession(const QDBusObjectPath &handle,
                                          const QDBusObjectPath &session_handle,
                                          const QString &app_id,
                                          const QVariantMap &options,
                                          QVariantMap &results)
{
    ...
    auto session = new GlobalShortcutsSession(this, app_id, session_handle.path());
    if (!session->isValid()) {
        return PortalResponse::OtherError;
    }

    session->loadActions();

    connect(session, &GlobalShortcutsSession::shortcutsChanged, this, [this, session, session_handle] {
        Q_EMIT ShortcutsChanged(session_handle, session->shortcutDescriptions());
    });

    connect(session, &GlobalShortcutsSession::shortcutActivated, this, [this, session](const QString &shortcutName, qlonglong timestamp) {
        Q_EMIT Activated(QDBusObjectPath(session->handle()), shortcutName, timestamp);
    });
    connect(session, &GlobalShortcutsSession::shortcutDeactivated, this, [this, session](const QString &shortcutName, qlonglong timestamp) {
        Q_EMIT Deactivated(QDBusObjectPath(session->handle()), shortcutName, timestamp);
    });

    Q_UNUSED(results);
    return PortalResponse::Success;
}
```

`BindShortcuts` — **yeni/eski kısayol ayrımı ve diyalog**, birebir:

```cpp
    auto previousShortcuts = session->shortcutDescriptions();
    auto currentShortcuts = shortcuts;
    std::ranges::sort(currentShortcuts, {}, &Shortcut::first);
    std::ranges::sort(previousShortcuts, {}, &Shortcut::first);

    // Some applications (like chrome) requests contain the same shortcut id multiple times
    // This makes no sense remove the duplicates to not prompt for those as if they were new
    const auto duplicates = std::ranges::unique(currentShortcuts, {}, &Shortcut::first);
    currentShortcuts.erase(duplicates.begin(), duplicates.end());

    Shortcuts newShortcuts;
    std::ranges::set_difference(currentShortcuts, previousShortcuts, std::back_inserter(newShortcuts), {}, &Shortcut::first, &Shortcut::first);
    Shortcuts returningShortcuts;
    std::ranges::set_intersection(currentShortcuts, previousShortcuts, std::back_inserter(returningShortcuts), {}, &Shortcut::first, &Shortcut::first);

    auto toShortcutInfo = [](const Shortcut &shortcut) {
        const QKeySequence preferredKeySequence = XdgShortcut::parse(shortcut.second.value(u"preferred_trigger"_s).toString()).value_or(QKeySequence());
        return ShortcutInfo{.id = shortcut.first,
                            .description = shortcut.second.value(u"description"_s).toString(),
                            .keySequence = preferredKeySequence,
                            .preferredKeySequence = preferredKeySequence};
    };
    ...
    if (newShortcutInfos.empty()) {
        replyResponse = PortalResponse::Success;
        session->setActions(returningShortcutInfos);
        replyResults = {{u"shortcuts"_s, session->shortcutDescriptionsVariant()}};
        return;                        // <-- DIYALOG YOK, sessizce basarili
    }

    auto dialog = new QuickDialog();
    Request::makeClosableDialogRequestWithSession(handle, dialog, session);
    auto model = new ShortcutsModel(newShortcutInfos, dialog);
    dialog->create(u"GlobalShortcutsDialog"_s,
                   {{u"app"_s, Utils::applicationName(session->appId())},
                    {u"returningShortcuts"_s, QVariant::fromValue(returningShortcutInfos)},
                    {u"newShortcuts"_s, QVariant::fromValue(model)},
                    {u"component"_s, session->componentName()}});
    Utils::setParentWindow(dialog->windowHandle(), parent_window);
    delayReply(message, dialog, session, [model, returningShortcutInfos, session](DialogResult result) -> QVariantList {
        // The dialog asks the user if they want to add the new bindings. If denied we still allow
        // binding the returning shortcuts if there are any.
        // We also register the denied shortcuts (with no key combinations) so we don't prompt on next
        // application start. The user can assign bindings later in systemsettings if they change their mind.
        // Still return a cancelled result if there are no active shortcuts.
        auto newShortcutInfos = model->shortcuts();
        if (result == DialogResult::Rejected) {
            for (auto &newShortcut : newShortcutInfos) {
                newShortcut.keySequence = {};
            }
        }
        QList<ShortcutInfo> currentShortcutInfos;
        currentShortcutInfos.reserve(newShortcutInfos.size() + returningShortcutInfos.size());
        std::ranges::set_union(newShortcutInfos, returningShortcutInfos, std::back_inserter(currentShortcutInfos), {}, &ShortcutInfo::id, &ShortcutInfo::id);
        session->setActions(currentShortcutInfos);
        if (result == DialogResult::Rejected && returningShortcutInfos.empty()) {
            return QVariantList{PortalResponse::Cancelled, QVariantMap{}};
        }
        return {PortalResponse::Success, QVariantMap{{u"shortcuts"_s, session->shortcutDescriptionsVariant()}}};
    });
```

> 🔴 **asusctl'in yorumu doğrulandı.** `rog-control-center/src/shortcuts.rs` başlığında:
> *"KDE may persist denied shortcuts with an empty trigger."* — Yukarıdaki kod tam bunu yapıyor:
> reddedilirse `keySequence = {}` ile **yine de kaydediliyor**. Sonuç: `ListShortcuts`
> kısayolu **var ama tetikleyicisi boş** döndürür. asusctl'in üç durumlu sınıflandırması
> (`Missing` / `Unassigned` / `Assigned`) tam bunun için:
> ```rust
> fn classify(entry: Option<(&str, &str)>) -> Assignment {
>     match entry {
>         None => Assignment::Missing,
>         Some((_, trigger)) if trigger.trim().is_empty() => Assignment::Unassigned,
>         Some(_) => Assignment::Assigned,
>     }
> }
> ```
> **`gud`'un GUI'si bu üç durumu aynen uygulamalı.**

`ConfigureShortcuts` — KDE'de **Sistem Ayarları'nı açıyor**, birebir:

```cpp
void GlobalShortcutsPortal::ConfigureShortcuts(const QDBusObjectPath &session_handle, const QString &parent_window, const QVariantMap &options)
{
    ...
    auto job = new KIO::OpenUrlJob(QUrl(u"systemsettings://kcm_keys/"_s + session->componentName()));
    job->setStartupId(options.value(u"activation_token"_s).value<QByteArray>());
    job->start();
}
```

### B.3 🔴 `XdgShortcut::parse` — KDE'nin tetikleyici ayrıştırıcısı (TAM KOD)

`xdg-desktop-portal-kde/src/xdgshortcut.cpp`, birebir:

```cpp
#include "xdgshortcut.h"
#include <QDebug>
#include <QRegularExpression>
#include <QtGui/private/qxkbcommon_p.h>

using namespace Qt::StringLiterals;

std::optional<QKeySequence> XdgShortcut::parse(const QString &shortcutString)
{
    static const QHash<QString, Qt::KeyboardModifier> allowedModifiers = {
        {u"SHIFT"_s, Qt::ShiftModifier},
        {u"CAPS"_s, Qt::GroupSwitchModifier},
        {u"CTRL"_s, Qt::ControlModifier},
        {u"ALT"_s, Qt::AltModifier},
        {u"NUM"_s, Qt::KeypadModifier},
        {u"LOGO"_s, Qt::MetaModifier},
    };

    xkb_keysym_t identifier = XKB_KEY_NoSymbol;
    Qt::KeyboardModifiers modifiers;

    QStringView remaining(shortcutString);
    while (!remaining.isEmpty()) {
        auto nextPlus = remaining.indexOf(u'+');
        if (nextPlus == 0) {
            qWarning() << "empty modifier";
            return {};
        }

        if (nextPlus < 0) {
            static QRegularExpression rx(QStringLiteral("^([\\w\\d_]+).*$"));
            Q_ASSERT(rx.isValid());
            rx.setPatternOptions(QRegularExpression::UseUnicodePropertiesOption);
            QRegularExpressionMatch match = rx.match(remaining);
            Q_ASSERT(match.isValid());

            identifier = xkb_keysym_from_name(match.capturedView(1).toUtf8().constData(),
                                               XKB_KEYSYM_CASE_INSENSITIVE);
            if (identifier == XKB_KEY_NoSymbol) {
                qWarning() << "unknown key" << match.capturedView(1);
                return false;
            }
            break;
        } else {
            auto modifier = remaining.left(nextPlus);
            auto it = allowedModifiers.find(modifier.toString());
            if (it == allowedModifiers.cend()) {
                qWarning() << "Unknown modifier" << modifier;
                return {};
            }

            modifiers |= it.value();
            remaining = remaining.mid(nextPlus + 1);
        }
    }

    int keys = QXkbCommon::keysymToQtKey(identifier, Qt::NoModifier, nullptr, XKB_KEYCODE_INVALID);
    return QKeySequence(modifiers | keys);
}
```

KDE'nin **kendi birim testleri** (`autotests/xdgshortcuttest.cpp`), birebir — kabul edilen
girdilerin resmî listesi:

```cpp
        QTest::newRow("a") << "a" << QKeySequence(Qt::Key_A);
        QTest::newRow("ctrla") << "CTRL+a" << QKeySequence(Qt::Key_A | Qt::ControlModifier);
        QTest::newRow("ctrlshifta") << "CTRL+SHIFT+a" << QKeySequence(QKeyCombination(Qt::ControlModifier | Qt::ShiftModifier | Qt::Key_A ));
        QTest::newRow("ctrlaltreturn") << "CTRL+ALT+Return" << QKeySequence(QKeyCombination(Qt::ControlModifier | Qt::AltModifier | Qt::Key_Return));
        QTest::newRow("withweirdtoken") << "CTRL+a;Banana" << QKeySequence(Qt::Key_A | Qt::ControlModifier);
        QTest::newRow("justcontrol") << "Control_L" << QKeySequence(Qt::Key_Control);
```

**Üç yapısal fark, GNOME'a karşı:**

| | GNOME (`portal_trigger_to_settings` → mutter `meta_parse_accelerator`) | KDE (`XdgShortcut::parse`) |
|---|---|---|
| Ayrıştırıcı | `xkb_keysym_from_name` | `xkb_keysym_from_name` **+ `QXkbCommon::keysymToQtKey`** |
| `XF86` öneki eksikse | mutter kendisi `"XF86"` ekleyip tekrar dener | **denemez** — `Launch1` = `NoSymbol` → hata |
| Ham keycode (`0x9c`) | ✅ `is_keycode()` ile kabul | ❌ `xkb_keysym_from_name("0x9c")` = `NoSymbol` → hata |
| Bilinmeyen keysym | mutter `FALSE` döner, gsd hata basar | `return false` (🐛 `std::optional<QKeySequence>`'a `false` → **`nullopt`**, C++ tuhaflığı ama sonuç doğru) |

### B.4 🔴🔴 KDE'nin gerçek duvarı: `QXkbCommon::keysymToQtKey`

Bu, KDE tarafının **GNOME'da olmayan ikinci bir süzgeci**. Keysym geçerli olsa bile
Qt tuş kodu yoksa kısayol **sessizce boşa düşer.**

`qtbase/src/gui/platform/unix/qxkbcommon.cpp`, birebir:

```cpp
static int keysymToQtKey_internal(xkb_keysym_t keysym, Qt::KeyboardModifiers modifiers,
                                  xkb_state *state, xkb_keycode_t code,
                                  bool superAsMeta, bool hyperAsMeta)
{
    int qtKey = 0;

    if (keysym >= XKB_KEY_F1 && keysym <= XKB_KEY_F35) {
        qtKey = Qt::Key_F1 + (keysym - XKB_KEY_F1);
    } else if (keysym >= XKB_KEY_KP_0 && keysym <= XKB_KEY_KP_9) {
        qtKey = Qt::Key_0 + (keysym - XKB_KEY_KP_0);
    } else if (QXkbCommon::isLatin1(keysym)) {
        qtKey = QXkbCommon::qxkbcommon_xkb_keysym_to_upper(keysym);
        if (!QXkbCommon::isLatin1(qtKey))
            qtKey = keysym;
    } else {
        xkb2qt_t searchKey{keysym, 0};
        auto it = std::lower_bound(KeyTbl.cbegin(), KeyTbl.cend(), searchKey);
        if (it != KeyTbl.end() && !(searchKey < *it))
            qtKey = it->qt;

        if (superAsMeta && (qtKey == Qt::Key_Super_L || qtKey == Qt::Key_Super_R))
            qtKey = Qt::Key_Meta;
        if (hyperAsMeta && (qtKey == Qt::Key_Hyper_L || qtKey == Qt::Key_Hyper_R))
            qtKey = Qt::Key_Meta;
    }

    if (qtKey)
        return qtKey;

    QString text;
    if (!state || modifiers & Qt::ControlModifier) {
        text = QXkbCommon::lookupStringNoKeysymTransformations(keysym);
    } else {
        text = QXkbCommon::lookupString(state, code);
    }
    if (!text.isEmpty()) {
         if (text.unicode()->isDigit()) {
             qtKey = Qt::Key_0 + text.unicode()->digitValue();
         } else {
             text = text.toUpper();
             QStringIterator i(text);
             qtKey = i.next(0);
         }
    }

    return qtKey;                      // <-- BULUNAMAZSA 0
}
```

`KeyTbl`'ın Launch bölümü, birebir:

```cpp
        Xkb2Qt<XKB_KEY_XF86TouchpadToggle,      Qt::Key_TouchpadToggle>,
        Xkb2Qt<XKB_KEY_XF86TouchpadOn,          Qt::Key_TouchpadOn>,
        Xkb2Qt<XKB_KEY_XF86TouchpadOff,         Qt::Key_TouchpadOff>,
        Xkb2Qt<XKB_KEY_XF86AudioMicMute,        Qt::Key_MicMute>,
        Xkb2Qt<XKB_KEY_XF86Keyboard,            Qt::Key_Keyboard>,
        Xkb2Qt<XKB_KEY_XF86Launch0,             Qt::Key_Launch0>,
        Xkb2Qt<XKB_KEY_XF86Launch1,             Qt::Key_Launch1>,
        Xkb2Qt<XKB_KEY_XF86Launch2,             Qt::Key_Launch2>,
        Xkb2Qt<XKB_KEY_XF86Launch3,             Qt::Key_Launch3>,
        Xkb2Qt<XKB_KEY_XF86Launch4,             Qt::Key_Launch4>,
        Xkb2Qt<XKB_KEY_XF86Launch5,             Qt::Key_Launch5>,
        Xkb2Qt<XKB_KEY_XF86Launch6,             Qt::Key_Launch6>,
        Xkb2Qt<XKB_KEY_XF86Launch7,             Qt::Key_Launch7>,
        Xkb2Qt<XKB_KEY_XF86Launch8,             Qt::Key_Launch8>,
        Xkb2Qt<XKB_KEY_XF86Launch9,             Qt::Key_Launch9>,
        Xkb2Qt<XKB_KEY_XF86LaunchA,             Qt::Key_LaunchA>,
        Xkb2Qt<XKB_KEY_XF86LaunchB,             Qt::Key_LaunchB>,
        Xkb2Qt<XKB_KEY_XF86LaunchC,             Qt::Key_LaunchC>,
        Xkb2Qt<XKB_KEY_XF86LaunchD,             Qt::Key_LaunchD>,
        Xkb2Qt<XKB_KEY_XF86LaunchE,             Qt::Key_LaunchE>,
        Xkb2Qt<XKB_KEY_XF86LaunchF,             Qt::Key_LaunchF>
```

> **Eşleme 1:1** (tarihsel Qt4 kaymasının aksine). Doğrulama: `Qt::Key_LaunchG` (`0x0100010e`)
> ve `Qt::Key_LaunchH` (`0x0100010f`) `qnamespace.h`'de **var** ama `KeyTbl`'da **yok** —
> eski `+2` kayması kaldırıldığında öksüz kalmışlar. Bu, kaymanın artık olmadığının
> yapısal kanıtı. **[Doğrulanmalı — §J.2]**

**Bu makinede Qt 6.11.1 ile ÖLÇÜLDÜ (PyQt6):**

```python
from PyQt6.QtGui import QKeySequence
# Qt 6.11.1
Key_Launch0  0x010000a2 count=1 portable='Launch (0)' native='Launch (0)' roundtrip_ok=True
Key_Launch1  0x010000a3 count=1 portable='Launch (1)' native='Launch (1)' roundtrip_ok=True
Key_Launch2  0x010000a4 count=1 portable='Launch (2)' native='Launch (2)' roundtrip_ok=True
Key_Launch3  0x010000a5 count=1 portable='Launch (3)' native='Launch (3)' roundtrip_ok=True
Key_Launch4  0x010000a6 count=1 portable='Launch (4)' native='Launch (4)' roundtrip_ok=True
Key_LaunchG  0x0100010e count=1 portable='Launch (G)'
Key_LaunchH  0x0100010f count=1 portable='Launch (H)'
Key_TouchpadToggle 0x01000110 portable='Touchpad Toggle'
Key_MicMute        0x01000113 portable='Microphone Mute'

--- sifir tus ---
QKeySequence(0)                 count=0  isEmpty=True   portable=''
--- modifier + sifir tus (TUZAK) ---
QKeySequence(Ctrl|0)            count=1  isEmpty=False  portable='Ctrl+'

--- D-Bus icin tamsayi degerleri ---
Key_Launch1 = 0x010000a3 = 16777379   portable='Launch (1)'
Key_Launch2 = 0x010000a4 = 16777380   portable='Launch (2)'
Key_Launch3 = 0x010000a5 = 16777381   portable='Launch (3)'
Key_Launch4 = 0x010000a6 = 16777382   portable='Launch (4)'

--- ters yon ---
fromString('Launch (1)') -> count=1 int=16777379
fromString('Launch (3)') -> count=1 int=16777381
fromString('Launch (4)') -> count=1 int=16777382
fromString('Launch (C)') -> count=1 int=16777390
```

**Bağımsız doğrulama — KDE'nin kendi test verisi.** `kglobalacceld/autotests/kglobalshortcutsrc.expected`
içinde, birebir:

```ini
[kwin]
ExposeAll=Ctrl+F10\tLaunch (C),Ctrl+F10\tLaunch (C),Fenster aller Arbeitsflächen anzeigen
```

> `Launch (C)` = `Qt::Key_LaunchC` = `XF86LaunchC`. KDE gerçekten `Launch (N)` biçimini
> kısayol dosyasına yazıyor → §B.4 ölçümü doğru. **Ayrıca uyarı:** KWin `ExposeAll`
> varsayılanı `XF86LaunchC` kullanıyor — `XF86Launch1..4` **kullanmıyor**, çakışma yok.
> Yine de portal diyaloğu çakışmayı kendi tespit ediyor (§B.5).

**🔴 `gud` için iki sert kural:**

1. **`XF86Fn_F5`, `XF86Fn_Esc`, `XF86EmojiPicker`, `XF86SelectiveScreenshot`, `XF86ALSToggle`,
   `XF86DisplayToggle`** — hepsi `_EVDEVK(...)` makro ailesinden (`0x10081000 + evdev_kod`),
   `KeyTbl`'da **yok**. KDE'de:
   `xkb_keysym_from_name` ✅ → `keysymToQtKey` **`0`** → `QKeySequence(0)` = **BOŞ** →
   `preferredKeySequence` boş → kullanıcıya boş bir tuş kutusu gösterilir, hata **yok**.
   *(GNOME'da bunlar mutter tarafından bağlanabilir ama GDK adlarını bilmez — §E.5.)*

2. **Modifier + bilinmeyen tuş = SESSİZ BOZUKLUK.** `"CTRL+XF86Fn_F5"` →
   `QKeySequence(Qt::ControlModifier | 0)` → `count=1`, `isEmpty=False`, portable **`'Ctrl+'`**.
   Yani **geçerli görünen ama anlamsız** bir kısayol `kglobalshortcutsrc`'ye yazılır.
   Asla modifier + egzotik keysym kombinasyonu gönderme.

### B.5 Kullanıcı onay akışı (KDE) — GNOME'dan **daha zengin**

`src/GlobalShortcutsDialog.qml`, birebir (baş kısım):

```qml
PortalDialog {
    id: root

    required property string app
    required property string component
    required property var newShortcuts
    required property var returningShortcuts

    iconName: "preferences-desktop-keyboard-shortcut"
    title: KI18n.i18nc("@title:window", "Global Shortcuts Requested")
    mainText: {
        const count = newShortcuts.rowCount()
        if (app === "") {
            return  KI18n.i18ncp("@info", "An unidentifiable application wants to register the following shortcut.", "An unidentifiable application wants to register the following %1 shortcuts.", count)
        }
        return KI18n.i18ncp("@info %2 is the name of the application", "%2 wants to register the following shortcut:", "%2 wants to register the following %1 shortcuts:", count, app)
    }
    subtitle: app === ""
        ? KI18n.i18ncp("@info:usagetip", "Only allow if you know which application made the request.")
        : ""
    ...
                    KQC.KeySequenceItem {
                        id: keySequenceItem
                        Layout.alignment: Qt.AlignRight
                        showCancelButton: true
                        keySequence: delegate.model.keySequence
                        onKeySequenceModified: {
                            delegate.model.keySequence = keySequence
                        }
                    }
```

> **KDE diyaloğu tuş dizisini DEĞİŞTİRİLEBİLİR yapıyor** (`KeySequenceItem`).
> Kullanıcı `XF86Launch1` yerine `Meta+G` seçebilir. `gud`'un GUI'si **`trigger_description`'ı
> göstermek zorunda**, kendi sabit metnini değil.

Çakışma tespiti — `ShortcutsModel` sınıfı, birebir:

```cpp
        for (const auto &shortcut : m_shortcuts) {
            m_standardConflicts.push_back(KStandardShortcut::find(shortcut.keySequence));
            m_globalConflicts.push_back(!KGlobalAccel::isGlobalShortcutAvailable(shortcut.keySequence));
            m_internalConflictDetector.insert(shortcut.keySequence, m_internalConflictDetector.size());
        }
```

ve kullanıcıya gösterilen metin, birebir:

```cpp
            if (m_globalConflicts.at(index.row())) {
                auto takenBy = KGlobalAccel::globalShortcutsByKey(shortcut.keySequence);
                if (takenBy.empty()) {
                    return QString();
                }
                return xi18nc("@info:tooltip",
                              "The shortcut is already assigned to the action <interface>%1</interface> of <application>%2</application>. "
                              "Re-enter it here to override that action.",
                              takenBy[0].friendlyName(),
                              takenBy[0].componentFriendlyName());
            }
```

> **GNOME'da böyle bir çakışma göstergesi yok.** KDE üç tür çakışma tespit ediyor:
> global (`KGlobalAccel`), standart (`KStandardShortcut`), ve **isteğin kendi içinde**
> (aynı tuş iki kısayola verilmişse).

**Ön yetkilendirme (onayı atlama) mümkün mü? HAYIR.**
<https://develop.kde.org/docs/administration/portal-permissions/> — Plasma 6.3 ile gelen
`kde-authorized` izin tablosu:

```
flatpak permission-set kde-authorized remote-desktop org.kde.krdpserver yes
flatpak permission-set kde-authorized remote-desktop "" yes
```

Belgede *"Currently supported permission types"* listesi **yalnızca `remote-desktop`**
içeriyor. **`global-shortcuts` yok.** → KDE'de portal kısayolu için kullanıcı onayı
**atlanamaz.** *(GNOME'da da atlanamaz.)*

### B.6 Kalıcılık — KDE `kglobalshortcutsrc`'ye yazıyor

`GlobalShortcutsSession` kurucusu, birebir — **kglobalaccel'e köprü**:

```cpp
GlobalShortcutsSession::GlobalShortcutsSession(QObject *parent, const QString &appId, const QString &path)
    : Session(parent, appId, path)
    , m_token(path.mid(path.lastIndexOf(u'/') + 1))
    , m_globalAccelInterface(
          new KGlobalAccelInterface(QStringLiteral("org.kde.kglobalaccel"), QStringLiteral("/kglobalaccel"), QDBusConnection::sessionBus(), this))
    , m_component(new KGlobalAccelComponentInterface(m_globalAccelInterface->service(),
                                                     m_globalAccelInterface->getComponent(componentName()).value().path(),
                                                     m_globalAccelInterface->connection(),
                                                     this))
```

Bileşen adı, birebir (`globalshortcuts.h`):

```cpp
    QString componentName() const
    {
        return m_appId.isEmpty() ? QLatin1String("token_") + m_token : m_appId;
    }
```

> **`componentName() == app_id`.** Yani `gud`'un GUI'si `dev.gu606ax.Gu` ile kaydolursa,
> kısayolları `~/.config/kglobalshortcutsrc` içinde **`[dev.gu606ax.Gu]`** grubunda kalıcı olur —
> Sistem Ayarları → Kısayollar'da da orada görünür.
> `token_<...>` dalı §A.4 sayesinde **erişilemez** (boş `app_id` ön yüzde reddediliyor).

Kısayolu kglobalaccel'e yazan kod, birebir:

```cpp
        std::unique_ptr<QAction> &action = m_shortcuts[shortcut.id];
        if (!action) {
            action = std::make_unique<QAction>();
        }
        const QString app = Utils::applicationName(m_appId);
        action->setProperty("componentName", componentName());
        action->setProperty("componentDisplayName", app.isEmpty() ? componentName() : app);
        action->setObjectName(shortcut.id);
        action->setText(shortcut.description);
        const auto itShortcut = shortcutInfosByName.constFind(shortcut.id);
        if (itShortcut != shortcutInfosByName.constEnd()) {
            action->setShortcuts(itShortcut->keys());
        } else {
            action->setShortcut(shortcut.keySequence);
            if (!shortcut.preferredKeySequence.isEmpty()) {
                KGlobalAccel::self()->setDefaultShortcut(action.get(), {shortcut.preferredKeySequence});
            }
        }
        // If it's a new shortcut assign keySequence otherwise the old ones will be loaded.
        KGlobalAccel::self()->setShortcut(action.get(), {shortcut.keySequence}, KGlobalAccel::Autoloading);
```

> **Kalıcılık cevabı: EVET, oturum yeniden başlasa da yaşar.** `preferred_trigger`
> **varsayılan** kısayol olur (`setDefaultShortcut`), kullanıcının seçtiği **aktif** kısayol olur.
> `Autoloading` bayrağı: daha önce kaydedilmiş kullanıcı tercihi varsa **o kazanır**.

`Activated`/`Deactivated` sinyallerinin kaynağı, birebir:

```cpp
    connect(m_component,
            &KGlobalAccelComponentInterface::globalShortcutPressed,
            this,
            [this](const QString &componentUnique, const QString &actionUnique, qlonglong timestamp) {
                if (componentUnique != componentName()) { return; }
                Q_EMIT shortcutActivated(actionUnique, timestamp);
            });
    connect(m_component,
            &KGlobalAccelComponentInterface::globalShortcutReleased,
            this,
            [this](const QString &componentUnique, const QString &actionUnique, qlonglong timestamp) {
                if (componentUnique != componentName()) { return; }
                Q_EMIT shortcutDeactivated(actionUnique, timestamp);
            });
```

> **`Activated` + `Deactivated` çifti KDE'de de var** → uzun basma süresi ölçülebilir
> (`09` §E.3'teki MUX kurtarma senaryosunun oturum-içi karşılığı).
> `globalShortcutRepeated` sinyali de var ama portal bunu **iletmiyor**.

`trigger_description` nasıl üretiliyor, birebir:

```cpp
Shortcuts GlobalShortcutsSession::shortcutDescriptions() const
{
    Shortcuts ret;
    for (const auto &[key, action] : m_shortcuts) {
        QStringList triggers;
        triggers.reserve(action->shortcuts().size());
        const auto shortcuts = action->shortcuts();
        for (const auto &shortcut : shortcuts) {
            triggers += shortcut.toString(QKeySequence::NativeText);
        }

        ret.append({key,
                    QVariantMap{
                                {QStringLiteral("description"), action->text()},
                                {QStringLiteral("trigger_description"), triggers.join(i18n(", "))},
                                }});
    }
    Q_ASSERT(ret.size() == static_cast<qsizetype>(m_shortcuts.size()));
    return ret;
}
```

> KDE'de `trigger_description` = `QKeySequence::NativeText` (**yerelleştirilmiş**), örn.
> Türkçe oturumda `Launch (1)` ya da çevrilmiş hali. **Makine okunur değil** — parse etmeye çalışma.
> GNOME'da ise GNOME'un kendi etiketleri (`Gtk.accelerator_get_label` → `"Başlat 1"`).
> **Ortak kural: bu dizeyi yalnız ekrana bas.**

---

## C. KDE'nin yerel yolu — portal olmadan

### C.1 `kglobalshortcutsrc` — tam dosya biçimi (kaynak koddan)

**Konum:** `$XDG_CONFIG_HOME/kglobalshortcutsrc` → `~/.config/kglobalshortcutsrc`
**Yanında (Plasma 6 yenisi):** `$XDG_STATE_HOME/kglobalshortcutsstaterc` → `~/.local/state/kglobalshortcutsstaterc`

`kglobalacceld/src/globalshortcutsregistry.cpp`, kurucu — birebir:

```cpp
GlobalShortcutsRegistry::GlobalShortcutsRegistry()
    : QObject()
    , _config(QStringLiteral("kglobalshortcutsrc"), KConfig::SimpleConfig,
              QStandardPaths::GenericConfigLocation)
    , _state(QStringLiteral("kglobalshortcutsstaterc"), KConfig::SimpleConfig,
             QStandardPaths::GenericStateLocation)
```

Yazma — `kglobalacceld/src/component.cpp`, birebir:

```cpp
void Component::writeSettings(KConfigGroup &configGroup, KConfigGroup &stateGroup) const
{
    configGroup.deleteGroup();
    stateGroup.deleteGroup();
    for (GlobalShortcutContext *context : std::as_const(_contexts)) {
        ...
        if (context->uniqueName() == QLatin1String("default")) {
            contextGroup.writeEntry("_k_friendly_name", friendlyName());
        } else {
            contextGroup.writeEntry("_k_friendly_name", context->friendlyName());
        }
        for (const GlobalShortcut *shortcut : std::as_const(context->_actionsMap)) {
            ...
            QStringList entry(stringFromKeys(shortcut->keys()));
            entry.append(stringFromKeys(shortcut->defaultKeys()));
            entry.append(shortcut->friendlyName());

            contextGroup.writeEntry(shortcut->uniqueName(), entry);
            stateGroup.writeEntry(shortcut->uniqueName(), shortcut->serial());
        }
    }
}
```

Okuma, birebir:

```cpp
void Component::loadSettings(const KConfigGroup &configGroup, const KConfigGroup &stateGroup)
{
    // GlobalShortcutsRegistry::loadSettings handles contexts.
    const auto listKeys = configGroup.keyList();
    for (const QString &confKey : listKeys) {
        const QStringList entry = configGroup.readEntry(confKey, QStringList());
        if (entry.size() != 3) {
            continue;
        }

        const uint64_t serial = stateGroup.readEntry<uint64_t>(confKey, 0);

        registerShortcut(confKey, entry[2], entry[0], entry[1], serial);
    }
}
```

Tuş dizisi ↔ metin dönüşümü, birebir:

```cpp
QSet<QKeySequence> Component::keysFromString(const QString &str)
{
    QSet<QKeySequence> ret;
    if (str == QLatin1String("none")) {
        return ret;
    }
    const QStringList strList = str.split(QLatin1Char('\t'));
    for (const QString &s : strList) {
        QKeySequence key = QKeySequence::fromString(s, QKeySequence::PortableText);
        ret.insert(key);
    }
    return Utils::normalizeSequences(ret);
}

QString Component::stringFromKeys(const QSet<QKeySequence> &keys)
{
    if (keys.isEmpty()) {
        return QStringLiteral("none");
    }

    QList<QKeySequence> sortedKeys(keys.begin(), keys.end());
    std::sort(sortedKeys.begin(), sortedKeys.end());

    QString ret;
    for (const QKeySequence &key : sortedKeys) {
        Q_ASSERT(!key.isEmpty());
        ret.append(key.toString(QKeySequence::PortableText));
        ret.append(QLatin1Char('\t'));
    }
    ret.chop(1);
    return ret;
}
```

**🟢 BİÇİM ÖZETİ — kesin:**

```
[<bilesen_adi>]
_k_friendly_name=<Bilesenin kullaniciya gorunen adi>
<eylem_id>=<AKTIF_TUSLAR>,<VARSAYILAN_TUSLAR>,<Eylemin kullaniciya gorunen adi>
```

- **Üç alan**, virgülle ayrılmış (`KConfigGroup::writeEntry(QStringList)`).
  Alan içindeki gerçek virgül `\,` diye kaçırılır.
- Bir alanda **birden çok tuş dizisi** varsa **TAB** (`\t`) ile ayrılır (dosyada `\t` olarak görünür).
- Boş küme = literal **`none`**.
- Tuş dizisi metni = `QKeySequence::PortableText` (**yerelleştirilmemiş**, `Launch (1)`, `Meta+L`, `Ctrl+F10`).
- `serial` (sıra numarası) **ayrı dosyaya** (`kglobalshortcutsstaterc`) yazılır — Plasma 6 yeniliği.

**KDE'nin kendi test dosyasından gerçek örnek** (`autotests/kglobalshortcutsrc`, birebir):

```ini
[KDE Keyboard Layout Switcher]
Switch to Next Keyboard Layout=Meta+Alt+K,Meta+Alt+K,Auf nächste Tastaturbelegung umschalten
_k_friendly_name=Umschaltung der Tastaturbelegung

[kaccess]
Toggle Screen Reader On and Off=Meta+S,Meta+Alt+S,Screenreader ein-/ausschalten
_k_friendly_name=Zugangshilfen

[kcm_touchpad]
Disable Touchpad=Touchpad Off,Touchpad Off,Touchpad abschalten
Enable Touchpad=Touchpad On,Touchpad On,Touchpad aktivieren
Toggle Touchpad=Meta+U,Touchpad Toggle\tMeta+Ctrl+Zenkaku Hankaku,Touchpad umschalten
_k_friendly_name=Touchpad

[kmix]
_k_friendly_name=Lautstärke
mic_mute=Microphone Mute\tMeta+Volume Mute,Microphone Mute\tMeta+Volume Mute,Mikrofon stummschalten
mute=Volume Mute,Volume Mute,Stummschalten

[ksmserver]
Halt Without Confirmation=none,,Ohne Rückfrage herunterfahren
Lock Session=Meta+L\tScreensaver,Meta+L\tScreensaver,Lock Session
Log Out=Ctrl+Alt+Del,Ctrl+Alt+Del,Abmelden
Reboot=none,none,Neu starten
_k_friendly_name=Session Management

[kwin]
Activate Window Demanding Attention=Meta+Ctrl+A,Meta+Ctrl+A,Fenster aktivieren\\, das Aufmerksamkeit erfordert
Expose=Ctrl+F9,Ctrl+F9,Fenster der aktuellen Arbeitsfläche anzeigen
ExposeAll=Ctrl+F10\tLaunch (C),Ctrl+F10\tLaunch (C),Fenster aller Arbeitsflächen anzeigen
```

> Dikkat: `Fenster aktivieren\\, das ...` — **virgül kaçırma** örneği.
> `Halt Without Confirmation=none,,...` — **boş** varsayılan alanı da mümkün.

**`gud` için hedef satır (ne yazılacağı):**

```ini
[dev.gu606ax.Gu]
_k_friendly_name=GU606AX Kontrol
toggle_ui=Launch (1)\tLaunch (3),Launch (1)\tLaunch (3),Ana pencereyi aç/kapa
aura_next=Launch (4),Launch (4),Sonraki Aura efekti
```

> **İki tetikleyiciyi tek satırda TAB ile bağlamak** — `09` §E.5 kural 2'nin
> (`XF86Launch1` VE `XF86Launch3`'ü birden bağla) KDE karşılığı. GNOME'da bu, `binding`
> anahtarının **tek** değer alması yüzünden mümkün değil; iki ayrı custom-keybinding gerekir.

### C.2 `khotkeys` Plasma 6'da SİLİNDİ — yerine ne geldi

Plasma 6 duyurusu (Nate Graham, *"What we plan to remove in Plasma 6"*, 2023-07-26):
KHotkeys kaldırıldı; gerekçe olarak fare hareketlerinin Wayland'de çalışmaması,
yapılandırma biçiminin standart-dışı ve kırılgan olması, kodun bakımsız kalması sayıldı.
**Plasma 6'da Sistem Ayarları'nda "Özel Kısayollar" (Custom Shortcuts) bölümü YOK.**

`kglobalacceld` bir **göç yordamı** taşıyor — `migrateKHotkeys()`, birebir:

```cpp
void GlobalShortcutsRegistry::migrateKHotkeys()
{
    KConfig hotkeys(QStringLiteral("khotkeysrc"));

    int dataCount = hotkeys.group(QStringLiteral("Data")).readEntry("DataCount", 0);

    for (int i = 1; i <= dataCount; ++i) {
        const QString groupName = QStringLiteral("Data_") + QString::number(i);
        KConfigGroup dataGroup(&hotkeys, groupName);
        if (dataGroup.readEntry("Type") != QLatin1String("SIMPLE_ACTION_DATA")) {
            continue;
        }
        const QString name = dataGroup.readEntry("Name");
        QString exec;
        QString uuid;
        int actionsCount = KConfigGroup(&hotkeys, groupName + QLatin1String("Actions")).readEntry("ActionsCount", 0);
        for (int i = 0; i < actionsCount; ++i) {
            KConfigGroup actionGroup = KConfigGroup(&hotkeys, groupName + QLatin1String("Actions") + QString::number(i));
            const QString type = actionGroup.readEntry("Type");
            if (type == QLatin1String("COMMAND_URL")) {
                exec = actionGroup.readEntry("CommandURL");
            } else if (type == QLatin1String("DBUS")) {
                exec = QStringLiteral(QT_STRINGIFY(QDBUS) " %1 %2 %3")
                           .arg(actionGroup.readEntry("RemoteApp"), actionGroup.readEntry("RemoteObj"), actionGroup.readEntry("Call"));
                const QString args = actionGroup.readEntry("Arguments");
                if (!args.isEmpty()) { exec += QLatin1Char(' ') + args; }
            }
        }
        if (exec.isEmpty()) { continue; }
        int triggerCount = KConfigGroup(&hotkeys, groupName + QLatin1String("Triggers")).readEntry("TriggersCount", 0);
        for (int i = 0; i < triggerCount; ++i) {
            KConfigGroup triggerGroup = KConfigGroup(&hotkeys, groupName + QLatin1String("Triggers") + QString::number(i));
            if (triggerGroup.readEntry("Type") != QLatin1String("SHORTCUT")) { continue; }
            uuid = triggerGroup.readEntry("Uuid");
        }
        const QString kglobalaccelEntry = _config.group(QStringLiteral("khotkeys")).readEntry(uuid);
        if (kglobalaccelEntry.isEmpty()) { continue; }
        const QString key = kglobalaccelEntry.split(QLatin1Char(',')).first();

        KDesktopFile file(QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QLatin1String("/kglobalaccel/") + uuid
                          + QLatin1String(".desktop"));
        file.desktopGroup().writeEntry("Type", "Application");
        file.desktopGroup().writeEntry("Name", name);
        file.desktopGroup().writeEntry("Exec", exec);
        file.desktopGroup().writeEntry("X-KDE-GlobalAccel-CommandShortcut", true);
        file.desktopGroup().writeEntry("StartupNotify", false);

        _config.group(QStringLiteral("services")).group(uuid + QLatin1String(".desktop")).writeEntry("_launch", key);
        _config.group(QStringLiteral("khotkeys")).revertToDefault(uuid);
    }
}
```

> **Bu fonksiyon, Plasma 6'da "komut çalıştıran özel kısayol"un resmî biçimini
> kendi eliyle yazıyor.** `gud`'un kurulum betiği birebir aynı deseni üretmeli (§C.3).

### C.3 Yöntem 1 — `~/.local/share/kglobalaccel/*.desktop` (khotkeys'in halefi)

`kglobalacceld/src/kserviceactioncomponent.cpp`, **tamamı ilgili kısımlar** — birebir:

```cpp
void KServiceActionComponent::loadSettings(const KConfigGroup &configGroup, const KConfigGroup &stateGroup)
{
    // Action shortcuts
    const auto actions = m_service->actions();
    for (const KServiceAction &action : actions) {
        const QString defaultShortcutString = action.property<QString>(QStringLiteral("X-KDE-Shortcuts")).replace(QLatin1Char(','), QLatin1Char('\t'));
        const QString shortcutString = configGroup.readEntry(action.name(), defaultShortcutString);
        const quint64 serial = stateGroup.readEntry<uint64_t>(action.name(), 0);

        GlobalShortcut *shortcut = registerShortcut(action.name(), action.text(), shortcutString, defaultShortcutString, serial);
        shortcut->setIsPresent(true);
    }

    const QString type = m_service->property<QString>(QStringLiteral("X-KDE-GlobalShortcutType"));

    // Type can be Application or Service
    // For applications add a lauch shortcut
    // If no type is set assume Application
    if (type.isEmpty() || type == QLatin1String("Application")) {
        const QString defaultShortcutString = m_service->property<QString>(QStringLiteral("X-KDE-Shortcuts")).replace(QLatin1Char(','), QLatin1Char('\t'));
        const QString shortcutString = configGroup.readEntry("_launch", defaultShortcutString);
        const quint64 serial = stateGroup.readEntry<uint64_t>("_launch", 0);
        GlobalShortcut *shortcut = registerShortcut(QStringLiteral("_launch"), m_service->name(), shortcutString, defaultShortcutString, serial);
        shortcut->setIsPresent(true);
    }
}
```

Tetiklendiğinde ne olur, birebir:

```cpp
void KServiceActionComponent::emitGlobalShortcutEvent(const GlobalShortcut &shortcut, ShortcutKeyState state)
{
    if (state != ShortcutKeyState::Pressed) {
        return;                                     // <-- BIRAKMA OLAYI YOK
    }

    KIO::ApplicationLauncherJob *job = nullptr;

    if (shortcut.uniqueName() == QLatin1String("_launch")) {
        job = new KIO::ApplicationLauncherJob(m_service);
    } else {
        const auto actions = m_service->actions();
        const auto it = std::find_if(actions.cbegin(), actions.cend(), [&shortcut](const KServiceAction &action) {
            return action.name() == shortcut.uniqueName();
        });
        if (it == actions.cend()) {
            qCCritical(KGLOBALACCELD, "failed to find an action matching the '%s' name", qPrintable(shortcut.uniqueName()));
            return;
        } else {
            job = new KIO::ApplicationLauncherJob(*it);
        }
    }

    auto *delegate = new KNotificationJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled);
    // ApplicationLauncherJob refuses to launch desktop files in /usr/share/kglobalaccel/ unless they are marked as executable
    // to avoid that add our own UntrustedProgramHandler that accepts the launch regardless
    new UntrustedProgramHandler(delegate);
    job->setUiDelegate(delegate);
    job->start();
}
```

Nereden taranıyor — `globalshortcutsregistry.cpp::loadSettings()`, birebir:

```cpp
    // Load the configured KServiceActions
    const QStringList desktopPaths =
        QStandardPaths::locateAll(QStandardPaths::GenericDataLocation, QStringLiteral("kglobalaccel"), QStandardPaths::LocateDirectory);

    const QStringList desktopFiles = KFileUtils::findAllUniqueFiles(desktopPaths, {QStringLiteral("*.desktop")});

    for (const QString &file : desktopFiles) {
        const QString fileName = QFileInfo(file).fileName();
        auto it = findByName(fileName);
        if (it != m_components.cend()) { continue; }

        KService::Ptr service(new KService(file));
        if (service->noDisplay()) { continue; }          // <-- NoDisplay=true ATLANIR!

        const KConfigGroup configGroup = _config.group(QStringLiteral("services")).group(fileName);
        const KConfigGroup stateGroup = _state.group(QStringLiteral("services")).group(fileName);

        auto *actionComp = createServiceActionComponent(service);
        actionComp->activateGlobalShortcutContext(QStringLiteral("default"));
        actionComp->loadSettings(configGroup, stateGroup);
    }
```

**KDE'nin kendi test `.desktop` dosyası** (`kglobalacceld/autotests/org.kde.test.desktop`), birebir:

```ini
[Desktop Entry]
Type=Application
Name=Test Service
Exec=/bin/false
X-KDE-Shortcuts=Meta+T
X-KDE-Migrate-Shortcut=kcm_touchpad,Toggle Touchpad
Actions=dotest;dotest2;

[Desktop Action dotest]
Name=Testing
Exec=/bin/false
X-KDE-Shortcuts=Meta+Shift+T
X-KDE-Migrate-Shortcut=kded5,display

[Desktop Action dotest2]
Name=Testing 2
Exec=/bin/false
X-KDE-Shortcuts=Meta+Space
X-KDE-Migrate-Shortcut=yakuake,toggle-window-state
```

**`gud` için üretilecek dosya — `~/.local/share/kglobalaccel/dev.gu606ax.Gu.desktop`:**

```ini
[Desktop Entry]
Type=Application
Name=GU606AX Kontrol
Exec=gu ui toggle
X-KDE-GlobalAccel-CommandShortcut=true
StartupNotify=false
X-KDE-Shortcuts=Launch (1),Launch (3)
Actions=aura_next;profile_cycle;

[Desktop Action aura_next]
Name=Sonraki Aura efekti
Exec=gu aura next
X-KDE-Shortcuts=Launch (4)

[Desktop Action profile_cycle]
Name=Profil döngüsü
Exec=gu profile cycle
X-KDE-Shortcuts=
```

> **`X-KDE-Shortcuts` içinde ayırıcı VİRGÜL'dür** — koddaki
> `.replace(QLatin1Char(','), QLatin1Char('\t'))` bunu TAB'a çeviriyor.
> `kglobalshortcutsrc` içindeyse ayırıcı TAB'dır. **İki dosyada iki farklı ayırıcı.**
> `NoDisplay=true` **KOYMA** — `service->noDisplay()` kontrolü dosyayı tamamen atlar.

**Sınırlar:**
- Yalnız **basma** olayı (`state != Pressed → return`) → **uzun basma ölçülemez.**
- Her tetiklemede `ApplicationLauncherJob` → **yeni bir süreç** (`gu` CLI çağrısı). Bu bizim
  Faz 1 modelimize (`gu ui toggle`) tam uyar, ama çalışan GUI'ye sinyal göndermek için
  `gu`'nun kendisi D-Bus ile GUI'ye ulaşmalı.
- 🔴 **Sıcak yeniden yükleme YOK.** `refreshServices()`, birebir:
  ```cpp
  void GlobalShortcutsRegistry::refreshServices()
  {
      // Remove shortcuts for no longer existing apps
      auto it = std::remove_if(...);
      m_components.erase(it, m_components.end());

      // Look for new apps with shortcuts
      detectAppsWithShortcuts();
  }
  ```
  ve `detectAppsWithShortcuts()`, birebir:
  ```cpp
  auto appsWithShortcuts = KApplicationTrader::query([](const KService::Ptr &service) {
      if (!service->property<QString>(QStringLiteral("X-KDE-Shortcuts")).isEmpty()) {
          return true;
      }
      const auto actions = service->actions();
      return std::any_of(actions.cbegin(), actions.cend(), [](const KServiceAction &action) {
          return !action.property<QStringList>(QStringLiteral("X-KDE-Shortcuts")).isEmpty();
      });
  });
  ```
  → `KApplicationTrader` **uygulama dizinlerini** (`~/.local/share/applications/`) tarar,
  `kglobalaccel/` dizinini **taramaz**. `kglobalaccel/` dizini yalnız **başlangıçta**
  (`loadSettings`) okunur ve `loadSettings` bir kez çalışır
  (`if (!m_components.empty()) { ...Skipped loading again...; return; }`).
  **Sonuç: `kglobalaccel/` dizinine yeni dosya koyduktan sonra kısayolun etkinleşmesi
  için oturumu yeniden başlatmak (ya da `kwin_wayland --replace`) gerekir.** [CIKARIM — koddan güçlü]
  *Alternatif:* dosyayı `~/.local/share/applications/` içine koyup `kbuildsycoca6` çalıştırmak;
  `KSycoca::databaseChanged` → `scheduleRefreshServices()` bağlantısı var, canlı yakalanır —
  ama o zaman uygulama menüsünde de görünür. **[Doğrulanmalı — §J.4]**

### C.4 Yöntem 2 (ÖNERİLEN) — doğrudan `org.kde.KGlobalAccel` D-Bus

**Bu, `xdg-desktop-portal-kde`'nin kendi içeride yaptığı şeyin ta kendisi** (§B.6) ve
GNOME `gsettings custom-keybinding`'in gerçek KDE muadili:
**onay diyaloğu yok, `.desktop` yok, oturum yeniden başlatma yok, kalıcı.**

D-Bus arayüzü — `kglobalaccel/src/org.kde.KGlobalAccel.xml`, **ilgili metotlar birebir**:

```xml
<node>
  <interface name="org.kde.KGlobalAccel">

    <method name="doRegister">
      <arg name="actionId" type="as" direction="in"/>
    </method>

    <method name="getComponent">
      <arg type="o" direction="out"/>
      <arg name="componentUnique" type="s" direction="in"/>
    </method>

    <method name="setShortcutKeys">
      <arg type="a(ai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;QKeySequence&gt;"/>
      <arg name="actionId" type="as" direction="in"/>
      <arg name="keys" type="a(ai)" direction="in"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.In1" value="QList&lt;QKeySequence&gt;"/>
      <arg name="flags" type="u" direction="in"/>
    </method>

    <method name="shortcutKeys">
      <arg type="a(ai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;QKeySequence&gt;"/>
      <arg name="actionId" type="as" direction="in"/>
    </method>

    <method name="globalShortcutAvailable">
      <arg type="b" direction="out"/>
      <arg name="key" type="(ai)" direction="in"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.In0" value="QKeySequence"/>
      <arg name="component" type="s" direction="in"/>
    </method>

    <method name="globalShortcutsByKey">
      <arg type="a(ssssssaiai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;KGlobalShortcutInfo&gt;"/>
      <arg name="key" type="(ai)" direction="in"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.In0" value="QKeySequence"/>
      <arg name="matchType" type="(i)" direction="in"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.In1" value="KGlobalAccel::MatchType"/>
    </method>

    <method name="unregister">
      <arg type="b" direction="out"/>
      <arg name="componentUnique" type="s" direction="in"/>
      <arg name="shortcutUnique" type="s" direction="in"/>
    </method>

    <method name="allComponents">
      <arg type="ao" direction="out"/>
    </method>

    <method name="setInactive">
      <arg name="actionId" type="as" direction="in"/>
    </method>

    <method name="blockGlobalShortcuts">
      <arg type="b" direction="in"/>
    </method>

    <signal name="yourShortcutsChanged">
      <arg name="actionId" type="as" direction="out"/>
      <arg name="newKeys" type="a(ai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out1" value="QList&lt;QKeySequence&gt;"/>
    </signal>
  </interface>
</node>
```

Bileşen nesnesi — `kglobalaccel/src/org.kde.kglobalaccel.Component.xml`, **tamamı birebir**:

```xml
<node>
  <interface name="org.kde.kglobalaccel.Component">
    <property name="friendlyName" type="s" access="read"/>

    <property name="uniqueName" type="s" access="read"/>

    <signal name="globalShortcutPressed">
      <arg name="componentUnique" type="s" direction="out"/>
      <arg name="actionUnique" type="s" direction="out"/>
      <arg name="timestamp" type="x" direction="out"/>
    </signal>

    <signal name="globalShortcutRepeated">
      <arg name="componentUnique" type="s" direction="out"/>
      <arg name="actionUnique" type="s" direction="out"/>
      <arg name="timestamp" type="x" direction="out"/>
    </signal>

    <signal name="globalShortcutReleased">
      <arg name="componentUnique" type="s" direction="out"/>
      <arg name="actionUnique" type="s" direction="out"/>
      <arg name="timestamp" type="x" direction="out"/>
    </signal>

    <method name="cleanUp">
      <arg type="b" direction="out"/>
    </method>

    <method name="isActive">
      <arg type="b" direction="out"/>
    </method>

    <method name="shortcutNames">
      <arg type="as" direction="out"/>
      <arg name="context" type="s" direction="in"/>
    </method>

    <method name="shortcutNames">
      <arg type="as" direction="out"/>
    </method>

    <method name="allShortcutInfos">
      <arg type="a(ssssssaiai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;KGlobalShortcutInfo&gt;"/>
      <arg name="context" type="s" direction="in"/>
    </method>

    <method name="allShortcutInfos">
      <arg type="a(ssssssaiai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;KGlobalShortcutInfo&gt;"/>
    </method>

    <method name="getShortcutContexts">
      <arg type="as" direction="out"/>
    </method>

    <method name="invokeShortcut">
      <arg name="actionName" type="s" direction="in"/>
    </method>
  </interface>
</node>
```

**`actionId` (`as`) alan sırası** — `kglobalaccel/src/kglobalaccel.h`, birebir:

```cpp
    enum actionIdFields {
        ComponentUnique = 0,      // "dev.gu606ax.Gu"
        ActionUnique = 1,         // "toggle_ui"
        ComponentFriendly = 2,    // "GU606AX Kontrol"
        ActionFriendly = 3,       // "Ana pencereyi ac/kapa"
    };
```

**`flags` değerleri** — birebir:

```cpp
    enum GlobalShortcutLoading {
        Autoloading = 0x0,
        NoAutoloading = 0x4,
    };
```

Belgedeki açıklama, birebir:
> *"If \a loadFlag is KGlobalAccel::Autoloading, assign the global shortcut this action has
> previously had if any. That way user preferences and changes made to avoid clashes will be
> conserved. If KGlobalAccel::NoAutoloading the given shortcut will be assigned without
> looking up old values."*

#### Tam komut dizisi (busctl ile) — **[CIKARIM: imzalar XML'den kesin, çalıştırılmadı]**

`Launch (1)` = `Qt::Key_Launch1` = **16777379** [ÖLÇÜLDÜ, Qt 6.11.1].
`QKeySequence` D-Bus'ta `(ai)` = *bir yapı, içinde tamsayı dizisi* (en fazla 4 kombinasyon).

```bash
# 1) Eylemi kaydet  (actionId = 4 elemanli 'as')
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    doRegister as 4 \
      "dev.gu606ax.Gu" "toggle_ui" "GU606AX Kontrol" "Ana pencereyi ac/kapa"

# 2) Cakisma var mi (opsiyonel ama onerilir)
#    key = (ai) -> 1 tamsayi;  component = kendi bilesen adin
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    globalShortcutAvailable "(ai)s" 1 16777379 "dev.gu606ax.Gu"
#    -> b true/false

# 3) Tuslari ata: iki tetikleyici birden (Launch (1) VE Launch (3))
#    keys = a(ai) -> 2 yapi, her biri 1 tamsayi
#    flags = 4  (NoAutoloading -> verileni ZORLA)
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    setShortcutKeys "asa(ai)u" \
      4 "dev.gu606ax.Gu" "toggle_ui" "GU606AX Kontrol" "Ana pencereyi ac/kapa" \
      2  1 16777379  1 16777381 \
      4

# 4) Bilesen nesne yolunu al (sinyal aboneligi icin)
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    getComponent s "dev.gu606ax.Gu"
#    -> o "/component/dev_gu606ax_Gu"   (yol bicimi kglobalacceld tarafindan uretilir)

# 5) Tetiklenmeyi dinle
busctl --user monitor --match \
  "type='signal',interface='org.kde.kglobalaccel.Component',member='globalShortcutPressed'"
```

**Kaldırma:**
```bash
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    unregister ss "dev.gu606ax.Gu" "toggle_ui"
```

**`kwriteconfig6` ile (dosyaya doğrudan yazma) — alternatif:**

```bash
# DIKKAT: kglobalacceld dosyayi baslangicta okur; canli degisiklikleri gormez.
#         Bu yol yalnizca KURULUM sirasinda / oturum acilmadan once anlamlidir.
kwriteconfig6 --file kglobalshortcutsrc --group "dev.gu606ax.Gu" \
    --key "_k_friendly_name" "GU606AX Kontrol"
kwriteconfig6 --file kglobalshortcutsrc --group "dev.gu606ax.Gu" \
    --key "toggle_ui" 'Launch (1)\tLaunch (3),Launch (1)\tLaunch (3),Ana pencereyi ac/kapa'
kwriteconfig6 --file kglobalshortcutsrc --group "dev.gu606ax.Gu" \
    --key "aura_next" 'Launch (4),Launch (4),Sonraki Aura efekti'

# Okuma / dogrulama
kreadconfig6 --file kglobalshortcutsrc --group "dev.gu606ax.Gu" --key "toggle_ui"
```

> 🔴 **Ama:** `kglobalshortcutsrc`'ye elle yazılan bir grubun **çalışması için** o bileşenin
> `doRegister` ile kaydedilmiş ve `globalShortcutPressed` sinyalini dinleyen bir istemcisi olmalı;
> aksi halde kısayol tetiklenir, sinyal yayınlanır, **kimse dinlemez**.
> `.desktop` yöntemi (§C.3) bu yüzden var: orada eylemi `kglobalacceld`'nin **kendisi** çalıştırıyor.
> **`gud` için doğru kombinasyon:** `.desktop` yöntemi (komut çalıştırır, dinleyici gerekmez)
> **veya** D-Bus yöntemi + GUI'nin sinyali dinlemesi.

### C.5 Allowlist — KDE'nin "kilit ekranında çalışsın" mekanizması

`kglobalacceld/README.md`, **birebir**:

```markdown
### Shortcut allowlist

In some scenarios (for example lock screen, login screen, or kiosk-like setups)
you may want to allow only a specific set of global shortcuts to be activated,
while preventing all other global shortcuts from triggering.

kglobalacceld supports an **allowlist** mode for this.

#### How it works

- When allowlist mode is **disabled**, all registered global shortcuts behave
  normally.
- When allowlist mode is **enabled**, **only** shortcuts explicitly listed in
  the allowlist are permitted to trigger.

The check is done using the pair:

- the shortcut's **component name** (the component owning the shortcut; for
  example `kwin`, `kaccess`, etc.)
- the shortcut's **shortcut name** (the action/shortcut identifier within that
  component)

If a shortcut is not present in the allowlist, it will be ignored and will not
emit/trigger its action.

#### Configuration file and keys

The allowlist is configured in `~/.config/kglobalaccelrc`.

- Group `[General]`
  - `useAllowList=true|false`

- Group `[AllowedShortcuts]`
  - Keys are **component names**.
  - Values are a comma-separated **list of shortcut names** for that component.

#### Example

Allow only two shortcuts owned by the `kwin` component, and the default shortcut
that launches System Settings:

```ini
[General]
useAllowList=true

[AllowedShortcuts]
kwin=ShowDesktop,Walk Through Windows
systemsettings.desktop=_launch
```
```

Yükleyen kod, birebir:

```cpp
void GlobalShortcutsRegistry::loadAllowListSettings()
{
    KConfig config(u"kglobalaccelrc"_s);
    m_useAllowList = config.group(u"General"_s).readEntry("useAllowList", false);
    m_allowedShortcuts.clear();

    const KConfigGroup allowedGroup = config.group(u"AllowedShortcuts"_s);
    const QStringList componentNames = allowedGroup.keyList();
    for (const QString &componentName : componentNames) {
        if (componentName.isEmpty()) { ... continue; }
        const QStringList shortcuts = allowedGroup.readEntry(componentName, QStringList());
        for (const QString &shortcutName : shortcuts) {
            if (shortcutName.isEmpty()) { ... continue; }
            m_allowedShortcuts << ShortcutName{componentName, shortcutName};
        }
    }
}
```

> **Bu, GNOME'un `enable-in-lockscreen` anahtarının KDE karşılığı — ama tersine çalışıyor:**
> GNOME'da her custom-keybinding için ayrı bir "kilit ekranında da çalışsın" anahtarı var;
> KDE'de **global bir kısıt modu** var ve varsayılan **kapalı**. `useAllowList=false`
> (varsayılan) iken kilit ekranı davranışı `LockScreenFilter`'a kalır (§D.4).

---

## D. KWin tarafı — tuş nereden geliyor, ne zaman çalışmıyor

### D.1 🔴 KWin, `kglobalacceld`'yi SÜREÇ İÇİNDE çalıştırıyor

`kwin/src/globalshortcuts.cpp`, birebir:

```cpp
#include <kglobalacceld.h>
...
    m_kglobalAccel = std::make_unique<KGlobalAccelD>();
    if (!m_kglobalAccel->init()) {
        qCDebug(KWIN_CORE) << "Init of kglobalaccel failed";
        m_kglobalAccel.reset();
    }
```

```cpp
bool GlobalShortcutsManager::processKey(Qt::KeyboardModifiers mods, int keyQt, KeyboardKeyState state)
{
#if KWIN_BUILD_GLOBALSHORTCUTS
    if (!m_kglobalAccel) {
        return false;
    }

    switch (state) {
    case KWin::KeyboardKeyState::Pressed:
        return m_kglobalAccel->keyEvent(int(mods) | keyQt, ShortcutKeyState::Pressed);
    case KWin::KeyboardKeyState::Repeated:
        return m_kglobalAccel->keyEvent(int(mods) | keyQt, ShortcutKeyState::Repeated);
    case KWin::KeyboardKeyState::Released:
        return m_kglobalAccel->keyEvent(int(mods) | keyQt, ShortcutKeyState::Released);
    }
#endif
    return false;
}
```

> **Üç sonuç:**
> 1. `kglobalacceld` ayrı bir servis **değil** — KWin'in içinde. Ayrıca yeniden başlatılamaz.
> 2. Tuş, kglobalaccel'e **`int(mods) | keyQt`** olarak veriliyor — yani **Qt tuş kodu**.
>    `Qt::Key` karşılığı olmayan bir tuş buraya `0` olarak gelir ve **hiçbir şeyle eşleşmez**.
> 3. `Repeated` (autorepeat) durumu **ayrı** taşınıyor — `globalShortcutRepeated` sinyali
>    bundan doğuyor. Portal bunu iletmiyor (§B.6).

Keysym → Qt dönüşümü — `kwin/src/xkb.cpp`, birebir:

```cpp
Qt::Key Xkb::toQtKey(xkb_keysym_t keySym,
                     uint32_t scanCode,
                     Qt::KeyboardModifiers modifiers) const
{
    // FIXME: passing superAsMeta doesn't have impact due to bug in the Qt function, so handle it below
    Qt::Key qtKey = Qt::Key(QXkbCommon::keysymToQtKey(keySym, modifiers, m_state, scanCode + EVDEV_OFFSET));

    // FIXME: workarounds for symbols currently wrong/not mappable via keysymToQtKey()
    if (qtKey > 0xff && keySym <= 0xff) {
        // XKB_KEY_mu, XKB_KEY_ydiaeresis go here
        qtKey = Qt::Key(keySym);
    }
    return qtKey;
}
```

> 🟢 **SİMETRİ KANITI.** KWin (tuşu alan taraf) ve `XdgShortcut::parse` (tetikleyiciyi
> ayrıştıran taraf) **aynı fonksiyonu** kullanıyor: `QXkbCommon::keysymToQtKey`.
> Bu yüzden `XF86Launch1` iki tarafta da `Qt::Key_Launch1`'e gider ve **eşleşir**.
> Ve aynı sebeple `XF86Fn_F5` iki tarafta da `0`'a gider ve **asla eşleşmez.**
> **KDE'de "tetikleyici kabul edildi ama tuş çalışmıyor" durumu oluşamaz** — ya ikisi de olur
> ya hiçbiri. (GNOME'da bu simetri yok: mutter `xkb_keysym_from_name` kullanırken
> GNOME Ayarlar'ın UI'ı GDK tablosunu kullanıyor — §E.5.)

### D.2 🟢 Tam ekran oyunda çalışır — filtre sırası kanıtı

`kwin/src/input.cpp`, `InputRedirection::setupInputFilters()` — **kurulum sırası** (satır no ile):

```
3160:        installInputEventFilter(m_virtualTerminalFilter.get());
3171:    installInputEventFilter(m_lockscreenFilter.get());          <-- KILIT EKRANI
3176:        installInputEventFilter(m_screenEdgeFilter.get());
3180:    installInputEventFilter(m_dragAndDropFilter.get());
3183:    installInputEventFilter(m_windowSelector.get());
3187:    installInputEventFilter(m_tabboxFilter.get());
3192:        installInputEventFilter(m_globalShortcutFilter.get());  <-- GLOBAL KISAYOL
3197:    installInputEventFilter(m_effectsFilter.get());
3200:    installInputEventFilter(m_interactiveMoveResizeFilter.get());
3203:    installInputEventFilter(m_popupFilter.get());
3206:    installInputEventFilter(m_decorationFilter.get());
3209:    installInputEventFilter(m_windowActionFilter.get());
3212:    installInputEventFilter(m_internalWindowFilter.get());
3215:    installInputEventFilter(m_inputKeyboardFilter.get());
3218:    installInputEventFilter(m_forwardFilter.get());             <-- ISTEMCIYE ILET (SON)
```

> **`GlobalShortcutFilter` (3192) < `ForwardInputFilter` (3218).**
> Yani tuş **odaklı istemciye ulaşmadan önce** global kısayol süzgecinden geçer.
> **Tam ekran oyun "normal" bir istemcidir → kısayol çalışır.** ✅
> (GNOME'da karşılığı `SHELL_ACTION_MODE_NORMAL` — `09` §C.4.)

### D.3 🔴 KDE'ye özgü kaçak: `keyboard-shortcuts-inhibit`

`GlobalShortcutFilter::keyboardKey`, birebir:

```cpp
    bool keyboardKey(KeyboardKeyEvent *event) override
    {
        if (event->key == Qt::Key_PowerOff) {
            const auto modifiers = event->modifiersRelevantForGlobalShortcuts;
            if (event->state == KeyboardKeyState::Pressed) {
                auto passToShortcuts = [modifiers] {
                    input()->shortcuts()->processKey(modifiers, Qt::Key_PowerDown, KeyboardKeyState::Pressed);
                };
                QObject::connect(&m_powerDown, &QTimer::timeout, input()->shortcuts(), passToShortcuts, Qt::SingleShotConnection);
                m_powerDown.start();
                return true;
            } else if (event->state == KeyboardKeyState::Released) {
                ...
            }
        } else if (event->state == KeyboardKeyState::Repeated || event->state == KeyboardKeyState::Pressed) {
            if (!waylandServer()->isKeyboardShortcutsInhibited()) {
                if (input()->shortcuts()->processKey(event->modifiersRelevantForGlobalShortcuts, event->key, event->state)) {
                    input()->keyboard()->addFilteredKey(event->nativeScanCode);
                    return true;
                }
            }
        } else if (event->state == KeyboardKeyState::Released) {
            if (!waylandServer()->isKeyboardShortcutsInhibited()) {
                return input()->shortcuts()->processKey(event->modifiersRelevantForGlobalShortcuts, event->key, event->state);
            }
        }
        return false;
    }
```

> **`isKeyboardShortcutsInhibited()`** = Wayland `keyboard_shortcuts_inhibit_unstable_v1`
> protokolü. Bir uygulama (sanal makine görüntüleyicileri — `virt-viewer`, `remmina`,
> `looking-glass`, bazı uzak masaüstü ve emülatör istemcileri) bunu etkinleştirirse
> **tüm global kısayollar (portal dahil) susar.**
> Bu **KDE'ye özgü bir hata değil**, protokolün amacı bu; mutter da bu protokolü destekliyor.
> **`gud` için sonuç:** "ROG tuşu bazı uygulamalarda çalışmıyor" şikâyetinin ilk şüphelisi budur.
> Teşhis: KDE'de `KWIN_` günlükleri; GNOME'da `Ctrl+Alt+Esc` benzeri bir kaçış yok — pencereden
> çıkmak gerekir.
>
> Ayrıca dikkat: `Qt::Key_PowerOff` için **1 saniyelik basılı tutma zamanlayıcısı** var
> (`m_powerDown.setInterval(1000)`) — KWin'in tek yerleşik "uzun basma" davranışı.
> `09` §E.3'teki 3 saniyelik MUX kurtarma için **kullanılamaz** (o tuş güç düğmesi değil).

### D.4 Kilit ekranı — çalışmaz (allowlist dışında)

`LockScreenFilter::keyboardKey`, birebir:

```cpp
    bool keyboardKey(KeyboardKeyEvent *event) override
    {
        if (!waylandServer()->isScreenLocked()) {
            return false;                       // <-- kilitli degilse yoluna devam
        }

        // FIXME: Ideally we want to move all whitelisted global shortcuts here and process it here instead of lockscreen
        if (event->key == Qt::Key_PowerOff) {
            // globalshortcuts want to use this
            return false;
        }

        ScreenLocker::KSldApp::self()->userActivity();

        // send event to KSldApp for global accel
        // if event is set to accepted it means a whitelisted shortcut was triggered
        // in that case we filter it out and don't process it further
        QKeyEvent keyEvent(event->state == KeyboardKeyState::Released ? QEvent::KeyRelease : QEvent::KeyPress,
                           event->key,
                           event->modifiers,
                           event->nativeScanCode,
                           event->nativeVirtualKey,
                           0,
                           event->text,
                           event->state == KeyboardKeyState::Repeated);
        keyEvent.setAccepted(false);
        QCoreApplication::sendEvent(ScreenLocker::KSldApp::self(), &keyEvent);
        if (keyEvent.isAccepted()) {
            return true;
        }
```

> **`LockScreenFilter` (3171) < `GlobalShortcutFilter` (3192)** → ekran kilitliyken tuş
> `GlobalShortcutFilter`'a **hiç ulaşmaz**; `KSldApp`'in kendi (beyaz listeli) işlemesine gider.
> **Portal kısayolu kilit ekranında çalışmaz.** Tek istisna `Qt::Key_PowerOff`.
> `kglobalaccelrc` allowlist'i (§C.5) tam bu senaryo için var ama kullanıcı elle kurmalı.
>
> **GNOME ile aynı sonuç** (`SHELL_ACTION_MODE_LOCK_SCREEN` biti yok, `09` §C.4).
> **Fark:** GNOME'da custom-keybinding'in `enable-in-lockscreen=true` anahtarı var ve **çalışır**;
> KDE'de eşdeğeri `kglobalaccelrc` allowlist'i, ama o **tüm diğer kısayolları kapatır**
> (beyaz liste modu). Yani KDE'de "sadece benimki kilit ekranında da çalışsın" **yapılamaz**
> — ya hepsi ya sadece listelenenler. [CIKARIM — README + koddan]

### D.5 KWin özet tablosu

| Durum | Portal kısayolu çalışır mı (KDE) | GNOME karşılığı |
|---|---|---|
| Normal pencere odaklı | ✅ | ✅ |
| **Tam ekran oyun** | ✅ (filtre sırası) | ✅ (`ACTION_MODE_NORMAL`) |
| Genel bakış / Overview (KDE: Effects) | ✅ (`EffectsFilter` **sonra**) | ❌ (`OVERVIEW` biti yok) |
| Pencere taşıma/boyutlandırma sırasında | ✅ (`MoveResizeFilter` sonra) | — |
| TabBox (Alt+Tab) açıkken | ❌ (`TabBoxInputFilter` **önce**) | ❌ |
| Kilit ekranı | ❌ (allowlist hariç) | ❌ (custom-keybinding hariç) |
| `keyboard-shortcuts-inhibit` etkin | ❌ | ❌ (mutter da destekliyor) |
| Giriş ekranı (SDDM/GDM) | ❌ | ❌ |

> 🟢 **KDE, GNOME'dan bir yerde daha iyi: Overview/Effects açıkken kısayol çalışır.**
> GNOME'da `SHELL_ACTION_MODE_OVERVIEW` biti verilmediği için Genel Bakış açıkken ROG tuşu ölü.

---

## E. GNOME tarafı — `09`'un üzerine eklenenler

`09-tuslar-kisayollar.md` §C GNOME zincirini zaten ayrıntılı veriyor. Burada **yalnızca yeni
bulgular** ve KDE karşılaştırması var.

### E.1 Zincir — kısa tekrar

```
   uygulama
     |  org.freedesktop.host.portal.Registry.Register("dev.gu606ax.Gu")     [ilk cagri]
     |  org.freedesktop.portal.GlobalShortcuts.CreateSession()
     |  .BindShortcuts(session, [("toggle_ui", {description, preferred_trigger})], "", {})
     v
   xdg-desktop-portal 1.22.1        <-- BOS app_id'yi REDDEDER (§A.4)
     |  izin depolamasi: org.freedesktop.impl.portal.PermissionStore
     v
   xdg-desktop-portal-gnome 50.0
     |  portal_trigger_to_settings():  "CTRL+a" -> "<ctrl>a";  "XF86Launch1" -> aynen
     v
   GNOME Ayarlar (gnome-control-center)  org.gnome.Settings.GlobalShortcutsProvider   [ONAY]
     |  kalicilik: gsettings /org/gnome/settings-daemon/global-shortcuts/<app_id>/
     v
   GNOME Shell / mutter  (org.gnome.Shell.GrabAccelerators  a(suu) -> au)
     |  (accelerator, SHELL_ACTION_MODE_NORMAL, META_KEY_BINDING_TRIGGER_RELEASE)
     |  meta_parse_accelerator() -> xkb_keysym_from_name()
     v
   org.gnome.Shell.AcceleratorActivated (ua{sv})
     v
   xdp-gnome -> Activated (o s t a{sv})  ->  uygulamaya geri
```

### E.2 🆕 `app_id`'yi kimin çözdüğü — 09'da eksikti

`09` §C.1 `Registry.Register`'ı biliyordu ama **systemd birim adından otomatik çözümü**
kaçırmıştı. §A.4'teki kod bunu netleştiriyor:

| GUI nasıl başlatıldı | systemd birimi | `app_id` | Portal |
|---|---|---|---|
| Uygulama menüsünden (GNOME Shell / Plasma) | `app-gnome-dev.gu606ax.Gu-1234.scope` | `dev.gu606ax.Gu` (otomatik) | ✅ çalışır |
| `systemd-run --user --scope ...` benzeri | `app-...` | otomatik | ✅ |
| **Terminalden `./gu-gui`** | yok / `app-` öneksiz | **`""`** | ❌ `"An app id is required"` |
| Terminalden + `Registry.Register()` çağrısı | — | verilen | ✅ (`.desktop` varsa) |
| `.desktop` dosyası yoksa | — | — | ❌ `"App info not found for '<id>'"` |

> **Geliştirme kuralı:** GUI'yi terminalden test ederken portal kısayolları çalışmayacak.
> `Registry.Register()` her koşulda çağrılmalı (asusctl aynen böyle yapıyor) — ama o da
> `.desktop` ister. **Bu yüzden `.desktop` dosyası Faz 1'den itibaren var olmalı**, GUI
> gelmeden bile.

### E.3 🆕 GNOME kalıcılık ayrıntısı [ÖLÇÜLDÜ]

`gnome-control-center` ikilisinden çıkarılan dizeler:

```
CcGlobalShortcutsRebind
CcGlobalShortcutsRebindProxy
/org/gnome/globalshortcuts
global-shortcuts-rebind
org.gnome.settings-daemon.global-shortcuts
/org/gnome/settings-daemon/global-shortcuts/%s/          <-- %s = app_id
org.gnome.settings-daemon.global-shortcuts.application
panels/applications/cc-global-shortcuts-rebind-generated.c
CcGlobalShortcutsRebindSkeleton
org.gnome.GlobalShortcutsRebind
```

Şema dosyası — `/usr/share/glib-2.0/schemas/org.gnome.settings-daemon.global-shortcuts.gschema.xml`,
**birebir**:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<schemalist>
  <schema gettext-domain="gnome-settings-daemon" id="org.gnome.settings-daemon.global-shortcuts" path="/org/gnome/settings-daemon/global-shortcuts/">
    <key name="applications" type="as">
      <default>[]</default>
      <summary>Applications</summary>
      <description>Applications that have defined global shortcuts</description>
    </key>
  </schema>
  <schema gettext-domain="gnome-settings-daemon" id="org.gnome.settings-daemon.global-shortcuts.application">
    <key name="shortcuts" type="a(sa{sv})">
      <default>[]</default>
      <summary>Shortcuts</summary>
      <description>Keyboard shortcut definitions</description>
    </key>
  </schema>
</schemalist>
```

Şu anki durum [ÖLÇÜLDÜ]:
```
$ gsettings list-recursively org.gnome.settings-daemon.global-shortcuts
org.gnome.settings-daemon.global-shortcuts applications @as []
```

> **GNOME'un kalıcılık anahtarı da `app_id`.** KDE'nin `[<app_id>]` grubuyla birebir simetrik.
> **Ama biçimler tamamen farklı:** GNOME `a(sa{sv})` GVariant, KDE üç alanlı INI satırı.
> `gud` **hiçbirini elle yazmamalı** — portal aracılığıyla yazsın (§F).
>
> 🆕 GNOME'un `/org/gnome/globalshortcuts` yolunda `org.gnome.GlobalShortcutsRebind`
> arayüzü var: GNOME Ayarlar, kullanıcı bir kısayolu değiştirdiğinde `xdp-gnome`'a
> `RebindShortcuts(app_id, shortcuts)` çağırıyor, o da `ShortcutsChanged` sinyalini
> uygulamaya iletiyor. (`xdg-desktop-portal-gnome/src/globalshortcuts.c`,
> `handle_rebind_shortcuts` + `match_app_id`.) **KDE'de karşılığı
> `KGlobalAccelInterface::yourShortcutsChanged` sinyali** (§B.6). İkisi de aynı portal
> sinyaline (`ShortcutsChanged`) çıkıyor → **soyutlanabilir.**

### E.4 GNOME yerel yolu — özet (ayrıntı `09` §C.6)

```bash
# Sema: org.gnome.settings-daemon.plugins.media-keys.custom-keybinding
# Anahtarlar: binding, command, name, enable-in-lockscreen
K=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings

gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings \
  "['$K/custom0/', '$K/custom1/']"

gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom0/ name    'GU606AX: pencere'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom0/ command 'gu ui toggle'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom0/ binding 'XF86Launch1'

gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom1/ name    'GU606AX: aura'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom1/ command 'gu aura next'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom1/ binding 'XF86Launch4'
```

Şu anki durum [ÖLÇÜLDÜ, `09` §A.8]: `custom-keybindings = @as []` — **boş, çakışma riski sıfır.**
`XF86Launch1/2/3/4` GNOME'un hiçbir varsayılan bağlamasında geçmiyor.

**GNOME yerel yolunun KDE yerel yoluna göre iki farkı:**
1. `binding` **tek** değer alır → `XF86Launch1` ve `XF86Launch3` için **iki ayrı** custom
   girdisi gerekir. (KDE'de tek satırda TAB ile iki tetikleyici — §C.1.)
2. `enable-in-lockscreen` **tek kısayol düzeyinde** çalışır — KDE'de eşdeğeri yok (§D.4).

### E.5 🔴 İki masaüstünün "keysym duvarı" karşılaştırması

| Tetikleyici dizesi | GNOME mutter kabul? | GNOME GDK/Ayarlar UI gösterebilir mi? | KDE `XdgShortcut::parse` | KDE gerçekten çalışır mı |
|---|---|---|---|---|
| `XF86Launch1` | ✅ `0x1008ff41` | ✅ `"Başlat 1"` | ✅ `Key_Launch1` | ✅ |
| `XF86Launch2/3/4` | ✅ | ✅ | ✅ `Key_Launch2/3/4` | ✅ |
| `XF86TouchpadToggle` | ✅ | ✅ | ✅ `Key_TouchpadToggle` | ✅ |
| `XF86AudioMicMute` | ✅ | ✅ | ✅ `Key_MicMute` | ✅ |
| **`XF86Fn_F5`** | ✅ `0x100811d6` | ❌ GDK bilmiyor | ⚠️ parse "başarılı" | ❌ **BOŞ dizi** |
| **`XF86Fn_Esc`** | ✅ | ❌ | ⚠️ | ❌ boş |
| **`XF86EmojiPicker`** | ✅ | ❌ | ⚠️ | ❌ boş |
| **`XF86SelectiveScreenshot`** | ✅ | ❌ | ⚠️ | ❌ boş |
| **`XF86ALSToggle`** | ✅ | ❌ | ⚠️ | ❌ boş |
| **`XF86DisplayToggle`** | ✅ | ❌ | ⚠️ | ❌ boş |
| `XF86Hibernate` | ✅ ad geçerli | ✅ | ✅ `Key_Hibernate` | ❌ **keymap'te tuş yok** |
| **`0x9c` (ham keycode)** | ✅ mutter `is_keycode` | ❌ | ❌ **`NoSymbol` → hata** | ❌ |
| `Launch1` (XF86'sız) | ✅ mutter öneki ekler | — | ❌ `NoSymbol` → hata | ❌ |
| `CAPS+a` | ❌ bozuk hızlandırıcı | — | ✅ `GroupSwitchModifier` | ⚠️ KDE'ye özgü |

**Kesişim kümesi = güvenli bölge:** `XF86Launch1`, `XF86Launch2`, `XF86Launch3`, `XF86Launch4`.
**Tam olarak ihtiyacımız olan dört tuş.** Bu, asusctl'in `XF86Launch3` seçiminin neden
tesadüf olmadığını da açıklıyor.

> **Kural (çapraz masaüstü):** `gud`/`gu`, portal `preferred_trigger` olarak
> **yalnız `XF86Launch1..4`** göndersin. Hiçbir `_EVDEVK` keysym'i, hiçbir ham keycode,
> hiçbir `CAPS` modifier'ı. Ham keycode kaçış kapısı (`09` §C.4 madde 3) **GNOME'a özeldir
> ve portal yolunda değil, yalnız GNOME yerel yolunda kullanılabilir.**

---

## F. Ortak soyutlama — iki masaüstünü örten arayüz

### F.1 Masaüstü tespiti — sıralı, güvenilirlikten güvenilmezliğe

**Bu makinede ölçülen sinyaller [ÖLÇÜLDÜ]:**

```
XDG_CURRENT_DESKTOP=GNOME
XDG_SESSION_DESKTOP=gnome
DESKTOP_SESSION=gnome
XDG_SESSION_TYPE=wayland

/usr/share/xdg-desktop-portal/gnome-portals.conf:
  [preferred]
  default=gnome;gtk;
  org.freedesktop.impl.portal.Secret=gnome-keyring;

/usr/share/xdg-desktop-portal/portals/ = gnome-keyring.portal  gnome.portal  gtk.portal

busctl --user GetNameOwner org.freedesktop.impl.portal.desktop.gnome -> ":1.169"   (CANLI)
busctl --user GetNameOwner org.kde.kglobalaccel                      -> "The name does not have an owner"
```

**🟢 ÖNERİLEN TESPİT SIRASI — "ne var" sor, "kim olduğunu" değil:**

```
1. YETENEK TESPITI (birincil, masaustu-agnostik):
   org.freedesktop.portal.GlobalShortcuts  .version  oku
     -> hata / arayuz yok  => portal YOK, yerel yola dus
     -> 1                  => portal var, ConfigureShortcuts YOK
     -> >=2                => portal var, ConfigureShortcuts VAR

2. YEREL YOL SECIMI (portal yoksa ya da kullanici kapattiysa):
   a) org.kde.kglobalaccel bus adinin SAHIBI var mi?     -> KDE yerel yolu
   b) org.gnome.Shell bus adinin SAHIBI var mi?          -> GNOME yerel yolu
      (ek dogrulama: `gsettings list-schemas | grep media-keys`)
   c) ikisi de yok                                        -> evdev / desteklenmiyor

3. YALNIZ TESHIS/GUNLUK ICIN (karar verme!):
   XDG_CURRENT_DESKTOP  (":" ile ayrilmis olabilir: "ubuntu:GNOME")
   XDG_SESSION_DESKTOP, DESKTOP_SESSION, XDG_SESSION_TYPE
```

> **Neden `XDG_CURRENT_DESKTOP` ile karar verilmemeli:**
> - Değer `"ubuntu:GNOME"`, `"KDE"`, `"X-Cinnamon"`, `"Hyprland"` gibi çok biçimli ve
>   `:` ile ayrılmış çoklu olabilir.
> - Kullanıcı GNOME oturumunda KDE uygulamaları çalıştırabilir (ve tersi).
> - `xdg-desktop-portal`'ın hangi backend'i seçtiği `*-portals.conf` ile **ayrıca**
>   yapılandırılabilir — ortam değişkeni ile portal backend'i **aynı şey değildir.**
> - `gud` bir **sistem** servisidir; onun ortamında `XDG_CURRENT_DESKTOP` **hiç yoktur.**
>   Tespit **GUI tarafında** yapılmalı ve sonucu `gud`'a bildirilmeli (ya da hiç bildirilmemeli).

**Bus adı sorgusu — iki masaüstünde de çalışan tek komut:**

```bash
# Portal surumu (masaustu-agnostik)
busctl --user get-property org.freedesktop.portal.Desktop \
   /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts version
# -> u 1   (GNOME 50, bu makine)   |   u 2   (Plasma 6.5+)

# KDE var mi
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
   org.freedesktop.DBus NameHasOwner s "org.kde.kglobalaccel"
# GNOME var mi
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
   org.freedesktop.DBus NameHasOwner s "org.gnome.Shell"
```

### F.2 Önerilen arayüz — `ShortcutBackend`

Tek bir soyutlama üç uygulamayı örtüyor. **Anahtar tasarım kararı: soyutlama
"tuş dizesi" düzeyinde değil, "eylem kimliği" düzeyinde olmalı.**

```rust
// gu-core/src/shortcuts/mod.rs

/// Uygulamanin sunmak istedigi mantiksal eylem. Tetikleyici BURADA sabit degil.
pub struct ShortcutRequest {
    /// Kalici kimlik. KDE'de kglobalshortcutsrc anahtari, GNOME'da a(sa{sv}) id'si olur.
    /// ASCII, bosluksuz, degismemeli.
    pub id: &'static str,                 // "toggle_ui" | "aura_next" | "profile_cycle"
    /// Kullaniciya gorunen aciklama (yerellestirilmis).
    pub description: String,
    /// Tercih edilen tetikleyiciler, ONCELIK SIRASINDA.
    /// YALNIZ §E.5'teki guvenli kumeden: XF86Launch1..4
    pub preferred: &'static [&'static str],   // ["XF86Launch1", "XF86Launch3"]
}

/// Bir kisayolun o anki durumu — asusctl'in dort durumundan turetildi.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Assignment {
    /// Backend bu id'yi hic bilmiyor -> bind denenebilir
    Missing,
    /// Backend biliyor ama tetikleyici BOS (kullanici reddetti / temizledi)
    /// -> ConfigureShortcuts (v2) ya da kullaniciyi ayarlara yonlendir
    Unassigned,
    /// Atanmis ve dinleniyor
    Assigned { trigger_description: String },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge { Pressed, Released }

pub struct ShortcutEvent {
    pub id: String,
    pub edge: Edge,
    /// Kaynak zaman damgasi. MUTLAK DEGIL — yalniz FARK almak icin.
    pub timestamp_ms: u64,
    /// Pencere one getirmek icin (yalniz portal yolunda dolu).
    pub activation_token: Option<String>,
}

#[async_trait]
pub trait ShortcutBackend: Send + Sync {
    /// Insan okur ad — gunluk ve GUI icin. "xdg-portal", "gnome-native", "kde-native", "evdev"
    fn name(&self) -> &'static str;

    /// Bu backend bu makinede kullanilabilir mi (F.1 tespiti).
    async fn is_available() -> bool where Self: Sized;

    /// Yetenekler — GUI'nin hangi dugmeleri gostereceğini belirler.
    fn caps(&self) -> BackendCaps;

    /// Kisayollari kur. Kullanici onayi GEREKEBILIR — bu cagri UI bloklayabilir.
    /// Portal: bir oturumda BIR KEZ cagrilabilir (spec kurali).
    async fn bind(&mut self, reqs: &[ShortcutRequest]) -> Result<Vec<(String, Assignment)>>;

    /// Mevcut atamalari oku. Bind ETMEDEN cagrilabilir.
    async fn list(&self) -> Result<Vec<(String, Assignment)>>;

    /// Kullaniciyi yapilandirma UI'sina goturur (varsa).
    async fn configure(&self) -> Result<()>;

    /// Olay akisi. bind()'DAN ONCE abone olunmali (asusctl kurali).
    fn events(&self) -> BoxStream<'static, ShortcutEvent>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BackendCaps {
    /// Deactivated/Released olayi uretiliyor mu -> UZUN BASMA olculebilir mi
    pub release_events: bool,
    /// configure() gercek bir UI aciyor mu
    pub can_configure: bool,
    /// Kullanici onay diyalogu cikar mi (GUI'de uyari gostermek icin)
    pub needs_consent: bool,
    /// Kilit ekraninda calisir mi
    pub works_on_lockscreen: bool,
    /// Oturum kapaliyken (TTY/GDM/SDDM) calisir mi
    pub works_without_session: bool,
    /// Bir kisayola BIRDEN COK tetikleyici baglanabilir mi
    pub multi_trigger: bool,
}
```

**Üç uygulamanın yetenek tablosu:**

| `BackendCaps` | `XdgPortalBackend` | `GnomeNativeBackend` | `KdeNativeBackend` | `EvdevBackend` |
|---|---|---|---|---|
| `release_events` | ✅ (`Deactivated`) | ❌ | ✅ (`globalShortcutReleased`) / ❌ (`.desktop` yolu) | ✅ |
| `can_configure` | KDE'de ✅ (v2), GNOME'da ❌ (v1) | ❌ | ✅ (`systemsettings kcm_keys`) | ❌ |
| `needs_consent` | ✅ | ❌ | ❌ | ❌ |
| `works_on_lockscreen` | ❌ | ✅ (`enable-in-lockscreen`) | ⚠️ yalnız allowlist modu | ✅ |
| `works_without_session` | ❌ | ❌ | ❌ | ✅ |
| `multi_trigger` | ✅ (birden çok `NewShortcut` **ya da** KDE'de tek eylemde çok dizi) | ❌ (`binding` tek) | ✅ (TAB ayırıcı) | ✅ |

**Python (GUI) tarafında aynı soyutlama — ABC:**

```python
# gu_gui/shortcuts/backend.py
from abc import ABC, abstractmethod
from dataclasses import dataclass
from enum import Enum

class Edge(Enum):
    PRESSED = "pressed"
    RELEASED = "released"

@dataclass(frozen=True)
class ShortcutRequest:
    id: str
    description: str
    preferred: tuple[str, ...]          # ("XF86Launch1", "XF86Launch3")

@dataclass(frozen=True)
class Assignment:
    state: str                          # "missing" | "unassigned" | "assigned"
    trigger_description: str = ""

class ShortcutBackend(ABC):
    name: str
    @staticmethod
    @abstractmethod
    def is_available() -> bool: ...
    @abstractmethod
    def caps(self) -> dict[str, bool]: ...
    @abstractmethod
    def bind(self, reqs: list[ShortcutRequest]) -> dict[str, Assignment]: ...
    @abstractmethod
    def list(self) -> dict[str, Assignment]: ...
    @abstractmethod
    def configure(self) -> None: ...
    # olaylar GObject sinyali olarak yayinlanir: "shortcut-activated" (id, edge, ts)
```

### F.3 Soyutlamanın **örtemediği** üç şey — bilinçli kabul

1. **Kalıcılık biçimi.** GNOME `a(sa{sv})` dconf, KDE üç alanlı INI. `gud` **hiçbirini
   elle yazmasın**; yalnız portal/native API üzerinden. Yedek alma / geri yükleme özelliği
   istenirse **iki ayrı kod yolu** kaçınılmaz.
2. **`trigger_description` metni.** KDE `QKeySequence::NativeText` (yerelleştirilmiş),
   GNOME `Gtk.accelerator_get_label` (yerelleştirilmiş, farklı sözlük).
   **Parse etme, yalnız göster.**
3. **Onay diyaloğunun görünümü/akışı.** KDE'de tuş dizisi düzenlenebilir + çakışma uyarısı;
   GNOME'da sabit. GUI, "kısayol iste" düğmesine bastıktan sonra **hangi diyalogun çıkacağını
   varsaymamalı**; yalnız sonucu (`Assignment`) işlemeli.

---

## G. KARAR MATRİSİ

| Ölçüt | **P — XDG portal** | **N-GNOME — `gsettings`** | **N-KDE — `kglobalaccel`** | **E — `gud` evdev** |
|---|---|---|---|---|
| **GNOME'da çalışır** | ✅ (GNOME 48+; bu makinede 50.3) | ✅ | ❌ | ✅ |
| **KDE'de çalışır** | ✅ (Plasma 5.27+, **pratikte 6.0+**, tam 6.5+) | ❌ | ✅ (Plasma 6) | ✅ |
| **Hyprland/wlroots** | ⚠️ `xdg-desktop-portal-hyprland` **var**; `xdg-desktop-portal-wlr` **yok** | ❌ | ❌ | ✅ |
| **Tek kod yolu mu** | ✅ **evet** | ❌ | ❌ | ✅ evet |
| **Kullanıcı onayı gerekir mi** | ✅ **evet** (atlanamaz, §B.5) | ❌ hayır | ❌ hayır | ❌ hayır |
| **`.desktop` dosyası şart mı** | ✅ **evet** (§A.4) | ❌ | ⚠️ `.desktop` yönteminde evet, D-Bus yönteminde hayır | ❌ |
| **Oturum açılışında otomatik mi** | ✅ kalıcı (app_id ile), ama **uygulama çalışıyor olmalı** | ✅ tamamen (gsd çalıştırır) | ✅ tamamen (`.desktop`) / ⚠️ dinleyici gerek (D-Bus) | ✅ (systemd system) |
| **GUI kapalıyken tetiklenir mi** | ❌ GUI süreç ölürse oturum kapanır | ✅ (`gu` CLI çalıştırılır) | ✅ (`.desktop` → `gu` CLI) | ✅ |
| **Tam ekran oyunda** | ✅ ikisinde de | ✅ | ✅ | ✅ |
| **Kilit ekranında** | ❌ | ✅ `enable-in-lockscreen=true` | ⚠️ yalnız allowlist modu | ✅ |
| **Oturum yokken (TTY/GDM/SDDM)** | ❌ | ❌ | ❌ | ✅ **tek** |
| **`keyboard-shortcuts-inhibit` etkiliyorsa** | ❌ susar | ❌ susar | ❌ susar | ✅ etkilenmez |
| **Uzun basma (3 sn) ölçülebilir** | ✅ `Activated`+`Deactivated` | ❌ | ✅ D-Bus yolu / ❌ `.desktop` yolu | ✅ |
| **Root gerekir mi** | ❌ | ❌ | ❌ | ✅ **evet** |
| **Çakışma tespiti** | KDE ✅ / GNOME ❌ | ❌ | ✅ (`globalShortcutAvailable`) | yok (çakışma kavramı yok) |
| **Bağlanabilir tuşlar** | `XF86Launch1..4` ✅ | + ham keycode `0x9c` kaçışı | `Qt::Key` karşılığı olanlar | **her `KEY_*`, hatta `MSC_SCAN`** |
| **Kod maliyeti (Rust)** | ~350–570 satır + `ashpd` | ~40 satır (`gsettings` çağrıları) | ~120 satır (D-Bus) | ~150 satır + `evdev`/`udev` |
| **Kod maliyeti (Python)** | ~200–300 satır **elle D-Bus** (libportal yok) | ~30 satır (`Gio.Settings`) | ~100 satır (`Gio.DBusProxy`) | — (GUI okuyamaz) |
| **systemd sertleştirme çelişkisi** | yok | yok | yok | 🔴 `PrivateDevices=true` sessizce kırar |
| **Güvenlik yüzeyi** | en küçük (compositor aracı) | en küçük | küçük | ⚠️ root süreç ham girdi okur |
| **`rog-control-center` ile çakışma** | ⚠️ ikisi de `XF86Launch3` isterse KDE uyarır, GNOME sessizce ikinciyi reddeder | ⚠️ aynı | ⚠️ `globalShortcutAvailable` ile önceden görülebilir | ❌ yok (çoklu okuyucu) |
| **Bakım riski** | orta (spec v2 → v3 gelebilir) | düşük | düşük | orta (kernel/udev değişimleri) |

**Matrisin okunuşu — üç satır belirleyici:**

1. **"Tek kod yolu mu"** → yalnız **P** ve **E**. N yolları iki ayrı uygulama demek.
2. **"Oturum yokken"** → yalnız **E**. `09` §E.3'teki MUX kurtarma senaryosu için başka yol yok.
3. **"GUI kapalıyken tetiklenir mi"** → **P** hariç hepsi. Portalın en büyük kısıtı:
   **portal kısayolu yalnız kayıt yapan süreç yaşarken çalışır.**
   (asusctl bunu `ShortcutStatus::keeps_alive()` ile çözüyor — pencere gizliyken bile
   süreci hayatta tutuyor:
   ```rust
   pub fn keeps_alive(self, enabled_in_config: bool) -> bool {
       match self {
           ShortcutStatus::Starting | ShortcutStatus::Listening => true,
           ShortcutStatus::Disabled => enabled_in_config,
           ShortcutStatus::Unassigned | ShortcutStatus::Unavailable => false,
       }
   }
   ```
   )

---

## H. İstemci kütüphaneleri

### H.1 Rust — `ashpd`

**Sürüm [ÖLÇÜLDÜ, crates.io API, 2026-07-31]:**

```
max_version: 0.13.13   newest: 0.13.13   updated: 2026-07-17T21:48:40Z
  0.13.13  2026-07-17
  0.13.12  2026-06-25
  0.13.11  2026-05-13
  0.13.10  2026-04-14
  0.13.9   2026-03-21
  0.13.8   2026-03-19
```

`asusctl` workspace `Cargo.toml` (birebir, `09` §D.1'den):
```toml
ashpd = { version = "^0.13.13", default-features = false, features = ["async-io", "global_shortcuts"] }
```

> `default-features = false` + `async-io` → **tokio yerine `async-io`**. `gu-core` tokio
> kullanıyorsa `features = ["tokio", "global_shortcuts"]` seç. İkisini birden açma.

**API imzaları** — `ashpd/client/src/desktop/global_shortcuts.rs`, birebir:

```rust
pub struct NewShortcut(String, NewShortcutInfo);

impl NewShortcut {
    pub fn new(id: impl Into<String>, description: impl Into<String>) -> Self { ... }
    #[must_use]
    pub fn preferred_trigger<'a>(mut self, preferred_trigger: impl Into<Option<&'a str>>) -> Self { ... }
}

pub struct Shortcut(String, ShortcutInfo);
impl Shortcut {
    pub fn id(&self) -> &str;
    pub fn description(&self) -> &str;
    pub fn trigger_description(&self) -> &str;
}

pub struct Activated(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>);
impl Activated {
    pub fn session_handle(&self) -> ObjectPath<'_>;
    pub fn shortcut_id(&self) -> &str;
    pub fn timestamp(&self) -> Duration;      // Duration::from_millis(self.2)
    pub fn options(&self) -> &HashMap<String, OwnedValue>;
}
// Deactivated aynen; ShortcutsChanged(OwnedObjectPath, Vec<Shortcut>)

impl GlobalShortcuts {
    pub async fn new() -> Result<GlobalShortcuts, Error>;
    pub async fn with_connection(connection: zbus::Connection) -> Result<GlobalShortcuts, Error>;
    pub fn version(&self) -> u32;
    pub async fn create_session(&self, options: CreateSessionOptions) -> Result<Session<Self>, Error>;
    pub async fn bind_shortcuts(
        &self,
        session: &Session<Self>,
        shortcuts: &[NewShortcut],
        identifier: Option<&WindowIdentifier>,
        options: BindShortcutsOptions,
    ) -> Result<Request<BindShortcuts>, Error>;
    // list_shortcuts, configure_shortcuts, receive_activated, receive_deactivated,
    // receive_shortcuts_changed
}
```

> ⚠️ **`Activated::timestamp()` yorumu yanıltıcı.** ashpd doküman satırı
> *"The timestamp, as seconds and microseconds since the Unix epoch."* diyor ama
> **kod `Duration::from_millis(self.2)`** ve **spec** *"with an undefined base"* diyor.
> **Spec'e güven: mutlak zaman DEĞİL, yalnız fark al.** Uzun basma ölçümü için
> `Deactivated.timestamp() - Activated.timestamp()` kullan.

`Registry` — `ashpd/client/src/registry.rs`, birebir:

```rust
pub async fn register_host_app(app_id: AppID) -> crate::Result<()> {
    if crate::is_sandboxed() {
        return Ok(());
    }
    let proxy = RegistryProxy::new().await?;
    proxy.register(app_id, Default::default()).await?;
    Ok(())
}

pub async fn register_host_app_with_connection(
    connection: zbus::Connection,
    app_id: AppID,
) -> crate::Result<()> {
    if crate::is_sandboxed() {
        return Ok(());
    }
    let proxy = RegistryProxy::with_connection(connection).await?;
    proxy.register(app_id, Default::default()).await?;
    Ok(())
}
```

**`AppID` doğrulaması** — `ashpd/client/src/app_id.rs`, birebir:

```rust
fn is_valid_app_id(string: &str) -> bool {
    let len = string.len();

    // The app id has to be between 0 < len <= 255
    if len == 0 || 255 < len {
        return false;
    }

    let elements: Vec<&str> = string.split('.').collect();
    let segments = elements.len();

    if segments < 2 {
        return false;
    }

    for (idx_segment, element) in elements.iter().enumerate() {
        // No empty segments.
        if element.is_empty() {
            return false;
        }

        for (idx_char, c) in element.chars().enumerate() {
            // First char cannot be a digit.
            if idx_char == 0 && c.is_ascii_digit() {
                return false;
            }
            if !is_valid_app_id_char(c) {
                return false;
            }
            // Only the last segment can contain `-`.
            if idx_segment < segments - 1 && c == '-' {
                return false;
            }
        }
    }

    true
}

/// Only valid chars are a-z A-Z 0-9 - _
fn is_valid_app_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
}
```

> **`gud` için app_id seçimi:** `dev.gu606ax.Gu` ✅ (üç segment, geçerli).
> `gu` ❌ (tek segment). `gu-606ax.Gu` ❌ (`-` yalnız son segmentte olabilir).
> `06ax.Gu` ❌ (segment rakamla başlayamaz).
> Ve **`dev.gu606ax.Gu.desktop`** dosyası `~/.local/share/applications/` ya da
> `/usr/share/applications/` içinde **bulunmalı** (§A.4).

**`HandleToken` üretimi** — `ashpd/client/src/desktop/handle_token.rs`, birebir:

```rust
impl Default for HandleToken {
    fn default() -> Self {
        const ALPHANUMERIC: &[u8] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

        let mut token = String::with_capacity(16); // "ashpd_" + 10 chars
        token.push_str("ashpd_");

        let mut rnd_bytes = [0u8; 10];
        getrandom::fill(&mut rnd_bytes).expect("failed to generate random bytes");

        for byte in rnd_bytes.iter() {
            let idx = (*byte as usize) % ALPHANUMERIC.len();
            token.push(ALPHANUMERIC[idx] as char);
        }

        Self(token)
    }
}
```

> `session_handle_token` her açılışta **rastgele** (`ashpd_xxxxxxxxxx`).
> Bu, KDE'nin `token_<...>` bileşen adı dalını tetikleseydi kalıcılığı bozardı —
> ama §A.4 yüzünden o dal erişilemez. **Yine de:** `app_id` sağlanamayan bir ortamda
> (eski `xdg-desktop-portal < 1.21` + KDE) bu **gerçek bir bozulma kaynağıdır.**

**Referans uygulama:** `asusctl` → `rog-control-center/src/shortcuts.rs` (576 satır).
`09` §D.1'de birebir alıntılar var. Beş kritik ders (birebir tekrar):

```rust
// Host registration must be the first portal call on this connection.
// A session permits one bind attempt; cancellation may persist an empty trigger.
// KDE requires Configure for an existing empty trigger.
// Subscribe before List/Bind to avoid missing early signals.
const PREFERRED_TRIGGER: &str = "XF86Launch3";
```

### H.2 🔴 Python — `libportal`'da GlobalShortcuts YOK

**Bu makinede ÖLÇÜLDÜ:**

```
$ pacman -Q libportal libportal-gtk4
libportal 0.10.0-1.1
libportal-gtk4 0.10.0-1.1

$ ls /usr/share/gir-1.0/ | grep -i "xdp\|portal"
Xdp-1.0.gir
XdpGtk4-1.0.gir

$ ls /usr/lib/girepository-1.0/ | grep -i "xdp\|portal"
Xdp-1.0.typelib
XdpGtk4-1.0.typelib

$ grep -o "GlobalShortcut[A-Za-z]*" /usr/share/gir-1.0/Xdp-1.0.gir | sort -u
(BOS - SIFIR ESLESME)
```

Upstream teyidi: `flatpak/xdg-desktop-portal` **issue #889** *"Global Shortcuts follow-ups"*
(GeorgesStavracas, 2022-09-22) açık maddeleri arasında **"implement in libportal"** var —
2026 ortası itibarıyla hâlâ açık.

**Sonuç: PyGObject GUI, portal istemcisini `Gio.DBusProxy` ile ELLE yazacak.**

**Seçenekler:**

| Yol | Artı | Eksi |
|---|---|---|
| **`Gi.repository.Gio` (`Gio.DBusProxy` / `Gio.DBusConnection`)** | Zaten bağımlı (PyGObject), GLib ana döngüsüyle doğal, `GVariant` tipleri tam | El yazımı ~250 satır; `a(sa{sv})` GVariant kurulumu dikkat ister |
| `dbus-next` / `sdbus-python` | Daha "pythonic" API | Ek bağımlılık; GTK4 ana döngüsüyle evlendirmek ek iş |
| `pydbus` | Kısa kod | **Bakımsız**, GLib 2.7x ile sorunlu |
| `python-dbus` (`dbus-python`) | Yaygın | Deprecated sayılıyor; `DBusGMainLoop` kurulumu gerekiyor |

**Öneri: `Gio` — ek bağımlılık yok.**

#### Python iskeleti (`Gio.DBusProxy`) — çalışacak şablon

```python
# gu_gui/shortcuts/portal.py
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

BUS   = "org.freedesktop.portal.Desktop"
PATH  = "/org/freedesktop/portal/desktop"
GS    = "org.freedesktop.portal.GlobalShortcuts"
REQ   = "org.freedesktop.portal.Request"
REG   = "org.freedesktop.host.portal.Registry"

APP_ID = "dev.gu606ax.Gu"

class PortalShortcuts:
    def __init__(self):
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        # D-Bus benzersiz adindan istek/oturum jetonu yolu turetilir:
        #   ":1.234" -> "1_234"
        self.sender = self.bus.get_unique_name()[1:].replace(".", "_")
        self.session_handle = None

    # --- 1) HOST KAYDI: BAGLANTIDAKI ILK PORTAL CAGRISI OLMALI ---------------
    def register_host(self):
        try:
            self.bus.call_sync(
                BUS, PATH, REG, "Register",
                GLib.Variant("(sa{sv})", (APP_ID, {})),
                None, Gio.DBusCallFlags.NONE, -1, None,
            )
            return True
        except GLib.Error as e:
            # "Connection already associated..." -> zaten kayitli, sorun degil
            # "App info not found for ..."       -> .desktop dosyasi YOK
            # "Registered too late"              -> baska bir portal cagrisi once yapildi
            print("Registry.Register basarisiz:", e.message)
            return False

    # --- yardimci: Request nesnesine ONCEDEN abone ol, sonra metodu cagir ----
    def _call_with_request(self, method, args_variant, token):
        req_path = f"/org/freedesktop/portal/desktop/request/{self.sender}/{token}"
        result = {}
        loop = GLib.MainLoop()

        def on_response(conn, sender, path, iface, signal, params):
            result["response"], result["results"] = params.unpack()
            loop.quit()

        sub = self.bus.signal_subscribe(
            BUS, REQ, "Response", req_path, None,
            Gio.DBusSignalFlags.NONE, on_response,
        )
        try:
            self.bus.call_sync(BUS, PATH, GS, method, args_variant,
                               None, Gio.DBusCallFlags.NONE, -1, None)
            # 60 sn emniyet zamanlayicisi (kullanici diyalogu acik kalabilir)
            GLib.timeout_add_seconds(120, lambda: (loop.quit(), False)[1])
            loop.run()
        finally:
            self.bus.signal_unsubscribe(sub)
        return result.get("response", 2), result.get("results", {})

    # --- 2) OTURUM --------------------------------------------------------
    def create_session(self):
        ht, sht = "gu_req_0", "gu_sess_0"      # SABIT jeton: KDE'de bilesen adi
                                               # icin onemli olabilir (§A.5)
        resp, res = self._call_with_request(
            "CreateSession",
            GLib.Variant("(a{sv})", ({
                "handle_token":         GLib.Variant("s", ht),
                "session_handle_token": GLib.Variant("s", sht),
            },)),
            ht,
        )
        if resp != 0:
            raise RuntimeError(f"CreateSession reddedildi: response={resp}")
        # DIKKAT: spec tip HATASI -> session_handle 'o' degil 's'
        self.session_handle = res["session_handle"]
        return self.session_handle

    # --- 3) BAGLAMA (kullanici onay diyalogu BURADA cikar) ----------------
    def bind(self, shortcuts):
        """shortcuts = [(id, description, preferred_trigger), ...]"""
        ht = "gu_req_1"
        arr = [(sid, {
                    "description":       GLib.Variant("s", desc),
                    "preferred_trigger": GLib.Variant("s", trig),
               }) for sid, desc, trig in shortcuts]
        resp, res = self._call_with_request(
            "BindShortcuts",
            GLib.Variant("(oa(sa{sv})sa{sv})", (
                self.session_handle,
                arr,
                "",                                  # parent_window: bos = pencere yok
                {"handle_token": GLib.Variant("s", ht)},
            )),
            ht,
        )
        # resp: 0=Success 1=Cancelled 2=Other
        # KDE reddedildiginde BOS tetikleyiciyle yine de kaydeder -> res bos olabilir
        return resp, res.get("shortcuts", [])

    # --- 4) OLAYLAR: bind()'DAN ONCE abone ol ------------------------------
    def subscribe(self, on_activated, on_deactivated, on_changed):
        self.bus.signal_subscribe(BUS, GS, "Activated", PATH, None,
                                  Gio.DBusSignalFlags.NONE,
                                  lambda c,s,p,i,sig,par: on_activated(*par.unpack()))
        self.bus.signal_subscribe(BUS, GS, "Deactivated", PATH, None,
                                  Gio.DBusSignalFlags.NONE,
                                  lambda c,s,p,i,sig,par: on_deactivated(*par.unpack()))
        self.bus.signal_subscribe(BUS, GS, "ShortcutsChanged", PATH, None,
                                  Gio.DBusSignalFlags.NONE,
                                  lambda c,s,p,i,sig,par: on_changed(*par.unpack()))

    # --- 5) SURUM (F.1 tespiti) --------------------------------------------
    def version(self):
        v = self.bus.call_sync(
            BUS, PATH, "org.freedesktop.DBus.Properties", "Get",
            GLib.Variant("(ss)", (GS, "version")),
            None, Gio.DBusCallFlags.NONE, -1, None)
        return v.unpack()[0]
```

**Kullanım sırası (sıra ÖNEMLİ):**

```python
p = PortalShortcuts()
p.register_host()                      # 1) HER SEYDEN ONCE
p.subscribe(on_act, on_deact, on_chg)  # 2) Bind'dan ONCE (asusctl kurali)
p.create_session()                     # 3)
resp, bound = p.bind([
    ("toggle_ui",  "Ana pencereyi aç/kapa", "XF86Launch1"),
    ("toggle_ui2", "Ana pencereyi aç/kapa", "XF86Launch3"),   # WMI yolu yedegi
    ("aura_next",  "Sonraki Aura efekti",   "XF86Launch4"),
])                                     # 4) OTURUMDA BIR KEZ
```

> 🔴 **`bugs.kde.org` #474741'i hatırla:** o hata **Python istemcisiyle** bulundu
> (Plasma 5.27.8'de `BindShortcuts` kısayolu kurmuyordu). Bizim GUI de Python.
> **Test matrisine Plasma 6.5 ve 6.7 ayrı ayrı girmeli.**

> **`parent_window` biçimi** (pencere vermek istenirse): Wayland'de
> `"wayland:<xdg_foreign_handle>"`, X11'de `"x11:<hex_xid>"`. GTK4'te
> `XdpGtk4` (`libportal-gtk4`, **kurulu**) `xdp_parent_new_gtk()` ile bunu üretebilir —
> ama `GlobalShortcuts` API'si libportal'da olmadığı için yalnız **dizeyi** almak için
> kullanılır. Boş dize (`""`) de geçerlidir; asusctl `None` geçiyor ve çalışıyor.

### H.3 Yerel (native) yollar için istemci

| Masaüstü | Rust | Python |
|---|---|---|
| GNOME | `gio` crate ya da `std::process::Command("gsettings")` | `Gio.Settings` (doğrudan, ek bağımlılık yok) |
| KDE | `zbus` (`org.kde.KGlobalAccel`) | `Gio.DBusProxy` (aynı arayüz) |

```python
# GNOME yerel yol (Python, Gio.Settings) — bagimlilik yok
from gi.repository import Gio
BASE = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/"
mk = Gio.Settings.new("org.gnome.settings-daemon.plugins.media-keys")
paths = list(mk.get_strv("custom-keybindings"))
p = BASE + "gu-toggle/"
if p not in paths:
    mk.set_strv("custom-keybindings", paths + [p])
kb = Gio.Settings.new_with_path(
    "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding", p)
kb.set_string("name",    "GU606AX: pencere")
kb.set_string("command", "gu ui toggle")
kb.set_string("binding", "XF86Launch1")
# kb.set_boolean("enable-in-lockscreen", True)   # istege bagli
```

```python
# KDE yerel yol (Python, Gio.DBusProxy)
from gi.repository import Gio, GLib
KGA_BUS, KGA_PATH, KGA_IF = "org.kde.kglobalaccel", "/kglobalaccel", "org.kde.KGlobalAccel"
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

action = ["dev.gu606ax.Gu", "toggle_ui", "GU606AX Kontrol", "Ana pencereyi aç/kapa"]
bus.call_sync(KGA_BUS, KGA_PATH, KGA_IF, "doRegister",
              GLib.Variant("(as)", (action,)),
              None, Gio.DBusCallFlags.NONE, -1, None)

KEY_LAUNCH1, KEY_LAUNCH3 = 16777379, 16777381       # [OLCULDU, Qt 6.11.1]
bus.call_sync(KGA_BUS, KGA_PATH, KGA_IF, "setShortcutKeys",
              GLib.Variant("(asa(ai)u)", (action, [([KEY_LAUNCH1],), ([KEY_LAUNCH3],)], 4)),
              None, Gio.DBusCallFlags.NONE, -1, None)   # flags 4 = NoAutoloading

comp = bus.call_sync(KGA_BUS, KGA_PATH, KGA_IF, "getComponent",
                     GLib.Variant("(s)", ("dev.gu606ax.Gu",)),
                     None, Gio.DBusCallFlags.NONE, -1, None).unpack()[0]

bus.signal_subscribe(KGA_BUS, "org.kde.kglobalaccel.Component",
                     "globalShortcutPressed", comp, None,
                     Gio.DBusSignalFlags.NONE,
                     lambda c,s,p,i,sig,par: print("basildi:", par.unpack()))
```

> **[CIKARIM]** Yukarıdaki KDE kodu çalıştırılmadı (KDE kurulu değil). İmzalar
> `org.kde.KGlobalAccel.xml` ve `org.kde.kglobalaccel.Component.xml`'den **birebir**;
> tamsayı değerleri Qt 6.11.1 ile **ölçüldü**. Risk: `QKeySequence`'ın D-Bus üzerinde
> `(ai)` olarak marshall edilme ayrıntısı (kaç eleman, sıfır dolgusu) doğrulanmadı — §J.5.

---

## I. ÖNERİ ve `00-STRATEJI.md` r2 etkisi

### I.1 Öneri — üç katmanlı, birincil + yedek

```
                    ┌─────────────────────────────────────────┐
                    │  gu-core :: ShortcutBackend (trait/ABC) │
                    └───────────────┬─────────────────────────┘
                                    │  F.1 tespiti
          ┌─────────────────────────┼──────────────────────────┐
          │                         │                          │
   ┌──────▼───────┐        ┌────────▼─────────┐      ┌─────────▼────────┐
   │ BIRINCIL     │        │ YEDEK            │      │ SON CARE         │
   │ XdgPortal    │        │ *NativeBackend   │      │ EvdevBackend     │
   │ (GUI icinde) │        │ (kurulum betigi) │      │ (gud, root)      │
   │ GNOME + KDE  │        │ GNOME | KDE ayri │      │ her yerde        │
   └──────────────┘        └──────────────────┘      └──────────────────┘
```

**Faz 1 — bugün, sıfır portal kodu.**
`gu` CLI + **masaüstü-yerel yazıcı** (`gu shortcuts install` / `gu shortcuts uninstall`).
- GNOME'da: iki `gsettings` custom-keybinding (`XF86Launch1` → `gu ui toggle`,
  `XF86Launch4` → `gu aura next`).
- KDE'de: `~/.local/share/kglobalaccel/dev.gu606ax.Gu.desktop` (§C.3) —
  `X-KDE-Shortcuts=Launch (1),Launch (3)` ve bir `[Desktop Action aura_next]`.
- Tespit: §F.1 (bus adı sorgusu).
- **Kabul kriteri:** ROG tuşuna basınca `gu` çalışıyor; onay diyaloğu yok; oturum
  açılışında otomatik.
- **Kod maliyeti:** GNOME ~40 satır + KDE ~50 satır (dosya yazma) = **~90 satır**, kütüphane yok.
- 🔴 **KDE tarafında bir kez oturum yeniden başlatma gerekir** (§C.3 sıcak yükleme yok).
  Kurulum çıktısı bunu **açıkça söylemeli.**

**Faz 1'e ek zorunlu iş: `.desktop` dosyası.**
`dev.gu606ax.Gu.desktop`'ı `~/.local/share/applications/` (ya da paket kuruluysa
`/usr/share/applications/`) içine koy. **GUI gelmeden bile.** Sebep: §A.4 —
`Registry.Register` ve otomatik `app_id` çözümü ikisi de bu dosyayı arıyor.
Bu, Faz 3'ün önkoşulu ve **maliyeti sıfır.**

**Faz 3 — GUI ile birlikte: portal istemcisi, VARSAYILAN KAPALI.**
- Python `Gio.DBusProxy` (§H.2) — libportal yok, elle.
- Sıra: `Registry.Register` → `subscribe` → `CreateSession` → `BindShortcuts` (bir kez).
- `preferred_trigger` olarak **`XF86Launch1` ve `XF86Launch3` için iki ayrı `NewShortcut`**
  (`09` §E.5 kural 2) + `XF86Launch4`.
- Üç durumlu `Assignment` makinesi (§F.2) — KDE'nin "boş tetikleyiciyle hatırlama"
  davranışı buna mecbur bırakıyor (§B.2).
- `version() >= 2` ise `ConfigureShortcuts` düğmesi göster; değilse **kullanıcıyı
  masaüstünün kısayol ayarlarına metinle yönlendir.**
- **Kabul kriteri:** GNOME'da ve Plasma 6.5+'ta GUI arka plandayken ROG tuşu pencereyi açıyor.

**Faz 4 (koşullu) — `gud` içinde evdev okuyucu.**
`09` §E.5'teki üç tetikleyici aynen geçerli, **artı bu belgeden bir dördüncüsü**:
1. Uzun basma + oturum kapalı (MUX kurtarma).
2. TTY/GDM/SDDM'de tuş gerekiyorsa.
3. GNOME/KDE dışına (wlroots, `xdg-desktop-portal-wlr`'da GlobalShortcuts **yok**).
4. 🆕 **`keyboard-shortcuts-inhibit` kullanan uygulamalarda tuşun yine de çalışması
   isteniyorsa** (§D.3) — sanal makine/uzak masaüstü ağırlıklı kullanıcılar.

**Faz 5 (belki) — tepsi ikonu.** Aşağıda ayrı başlık.

### I.2 🔴 `00-STRATEJI.md` r2'de değişmesi gerekenler

| r2 kararı | Ne olacak | Gerekçe |
|---|---|---|
| **1. Faz 1 kısayolu `gsettings ... custom-keybindings` ile** | ❌ **Tek başına yetersiz.** `gu shortcuts install` alt komutu **iki yollu** olacak: GNOME → `gsettings`, KDE → `~/.local/share/kglobalaccel/*.desktop`. Tespit §F.1 ile, **`XDG_CURRENT_DESKTOP` ile DEĞİL.** | §C.3, §E.4, §F.1 |
| **2. Faz 2'de 60 Hz geçişi `org.gnome.Mutter.DisplayConfig` ile** | ❌ **GNOME'a özel.** Bu belge kapsamı dışında (`kscreen-doctor` / `org.kde.KWin.OutputManagement` KDE karşılığı) — ama **aynı adaptör deseni** uygulanmalı: `DisplayBackend` trait'i, `MutterDisplayBackend` + `KWinDisplayBackend`. **Ayrı bir araştırma gerekiyor.** | §F (desen) |
| **3. "Tepsi ikonu YOK" kararı** | ⚠️ **Kısmen tersine dönmeli.** KDE **SNI'yi (StatusNotifierItem) yerel olarak destekliyor**; GNOME'da uzantı gerekiyor. Karar: **SNI'yi opsiyonel özellik yap**, `org.kde.StatusNotifierWatcher` bus adı varsa göster, yoksa gösterme. Bu, kısayol tespitiyle **aynı desen**. | §F.1 deseni |
| **4. ppd "köprü" kararı** | ✅ **Değişmiyor, hatta güçleniyor.** Bu belge bağımsız olarak aynı sonuca varıyor: iki farklı masaüstü istemcisini birden tutturmak yerine **var olan servisi dinle**. `gud`'un bus adı devralmaması, kısayolların da GUI'de olması aynı ilkenin iki yüzü. | §G, §A.4 |
| **5. 🆕 YENİ: `.desktop` dosyası Faz 1'e çekilmeli** | Faz planında `.desktop` Faz 3'teydi. **Faz 1'e alınmalı** — maliyeti sıfır, portalın önkoşulu, KDE `.desktop` kısayol yönteminin de temeli. | §A.4, §C.3 |
| **6. 🆕 YENİ: `gu-core` sözleşmesine beşinci kural** | `09` §E.5'teki dört kurala eklenecek: **"Portal `preferred_trigger` olarak yalnız `XF86Launch1..4` gönder. `_EVDEVK` keysym'i, ham keycode ve `CAPS` modifier'ı KDE'de sessizce bozulur."** | §B.4, §E.5 |
| **7. 🆕 YENİ: Sürüm alt sınırı** | Desteklenen alt sınır belgede yazılmalı: **GNOME 48+** (portal), **Plasma 6.5+** (portal). Plasma 6.0–6.4 "çalışır ama `ConfigureShortcuts` yok"; Plasma < 6.0 **portal kısayolu kurmuyor** (KDE bug #474741). Bu sürümlerde **yerel yola düş.** | §B.1 |

### I.3 Tepsi ikonu kararının yeniden değerlendirilmesi (kısa)

r2'deki "tepsi ikonu yok" gerekçesi GNOME'un SNI desteklememesiydi. Bu araştırma
kapsamında **ölçülen** ilgili gerçek: bu makinede `org.kde.StatusNotifierWatcher` sahibi
**yok** (GNOME oturumu, AppIndicator uzantısı kurulu değil).

**Önerilen karar:** Kısayol soyutlamasıyla **aynı deseni** kullan —
`org.kde.StatusNotifierWatcher` bus adının sahibi varsa tepsi ikonu göster, yoksa gösterme;
her iki durumda da uygulamanın işlevi **tepsiye bağımlı olmasın**. KDE'de bu "bedava" bir
kazanç, GNOME'da kullanıcı uzantı kurarsa çalışır.
**Bu belge bu konuda ayrıntılı araştırma yapmadı — ayrı bir görev.** [§J.7]

---

## J. Açık sorular — yalnız KDE kurulu bir makinede / fiziksel testle yanıtlanır

| # | Soru | Nasıl yanıtlanır | Etki |
|---|---|---|---|
| **J.1** | ROG tuşu KDE'de gerçekten `Qt::Key_Launch1`/`Launch3` üretiyor mu? | Plasma oturumunda `xkbcli interactive-wayland` ile keysym'i doğrula; sonra Sistem Ayarları → Kısayollar'da tuşu yakalatıp gösterilen metni oku (`Launch (1)` bekleniyor). | **Yüksek** — tüm KDE yolu buna dayanıyor |
| **J.2** | Qt `KeyTbl`'da `XF86Launch1 → Key_Launch1` eşlemesi gerçekten 1:1 mi? (Qt4'te `+2` kayması vardı) | Plasma'da veya yalnız Qt ile: `QXkbCommon::keysymToQtKey(0x1008ff41, ...)` çağıran küçük bir C++ testi; ya da Plasma'da tuşa basıp KCM'nin yazdığı metni oku. | **Yüksek** — kayma varsa `Launch (3)` yazmamız gerekirdi |
| **J.3** | `Registry.Register` olmadan, uygulama menüsünden başlatılan bir GUI'de `app_id` otomatik çözülüyor mu? | GNOME'da **şimdi** test edilebilir: `.desktop` kur, menüden başlat, `CreateSession` çağır, hata gelmiyorsa ✅. `systemd-cgls --user` ile birim adını doğrula. | **Yüksek** — Faz 3'ün ilk engeli |
| **J.4** | `~/.local/share/kglobalaccel/*.desktop` gerçekten oturum yeniden başlatmadan etkinleşmiyor mu? Alternatif olarak `~/.local/share/applications/` + `kbuildsycoca6` çalışıyor mu? | Plasma'da dosyayı koy, `kbuildsycoca6` çalıştır, tuşa bas; sonra oturumu kapat-aç, tekrar bas. | **Orta** — kurulum deneyimini belirler |
| **J.5** | `QKeySequence`'ın D-Bus `(ai)` marshall biçimi: kaç eleman? Tek kombinasyonda `[16777379]` mı, sıfır dolgulu `[16777379,0,0,0]` mı? | Plasma'da `busctl --user call ... shortcutKeys` ile var olan bir kısayolu **oku**, dönen yapıyı incele. | **Orta** — §H.3 KDE kodunun doğruluğu |
| **J.6** | Plasma'da `XF86Launch1..4` varsayılan olarak başka bir şeye bağlı mı? | `busctl --user call ... globalShortcutAvailable "(ai)s" 1 16777379 ""` ve `grep -n "Launch (" ~/.config/kglobalshortcutsrc` | Düşük — `ExposeAll` `Launch (C)` kullanıyor, çakışma beklenmiyor |
| **J.7** | KDE'de SNI tepsi ikonu — hangi kütüphane, PyGObject'ten nasıl? | Ayrı araştırma görevi. | Orta — r2 karar 3 |
| **J.8** | `keyboard-shortcuts-inhibit` GNOME'da (mutter) hangi koşulda etkinleşiyor; ROG tuşu hangi uygulamalarda ölür? | Her iki masaüstünde `virt-viewer`/`remmina` ile deney. | Düşük — teşhis notu |
| **J.9** | Plasma 6.7'de `0d743a716` ("Do not register shortcuts on session creation") `ListShortcuts`'ın `BindShortcuts` öncesi davranışını nasıl değiştirdi? | Plasma 6.7 kurulu makinede: `CreateSession` → `ListShortcuts` (bind etmeden) çağır, dönen listeye bak. | Orta — `Assignment::Missing` tespiti buna dayanıyor |
| **J.10** | Fiziksel ROG tuşu bu makinede HID yolundan mı (`KEY_PROG1`) WMI yolundan mı (`KEY_PROG3`) geliyor? | `09` §F.1 adım 2: `xkbcli interactive-wayland`, ROG tuşuna bas. **GNOME'da şimdi yapılabilir.** | **Yüksek** — hangi tetikleyicinin işe yaradığını belirler (ikisini de bağlamak riski sıfırlar) |

---

## Kaynaklar

**XDG portal — spesifikasyon ve ön yüz**
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/data/org.freedesktop.portal.GlobalShortcuts.xml> — arayüz XML'i (v2) — 2026-07-31
- <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html> — üretilmiş belge
- <https://specifications.freedesktop.org/shortcuts/latest/> — tetikleyici dilbilgisi
- <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.host.portal.Registry.html> — `Register()` kuralları
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/desktop-portal/global-shortcuts.c> — 🔴 `"An app id is required"` — 2026-07-31
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/desktop-portal/registry.c> — `Registry.Register` uygulaması
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/desktop-portal/xdp-session.c> — oturum nesne yolu biçimi
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/shared/xdp-app-info-host.c> — systemd birim adından `app_id` çözümü
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/shared/xdp-app-info.c> — `REQUIRE_GAPPINFO` / `.desktop` şartı
- Etiket karşılaştırması: `1.18.4`, `1.20.0`, `1.20.3`, **`1.21.0`**, `1.22.0` (`src/global-shortcuts.c`) — 2026-07-31
- <https://github.com/flatpak/xdg-desktop-portal/issues/889> — "Global Shortcuts follow-ups" (2022-09-22, hâlâ açık; **libportal desteği eksik**)
- <https://github.com/flatpak/xdg-desktop-portal/issues/579> — "Application ID is empty when a host app uses portals"
- <https://systemd.io/DESKTOP_ENVIRONMENTS/> — `app-<launcher>-<AppID>-<RANDOM>.scope` biçimi

**KDE — `xdg-desktop-portal-kde`**
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/globalshortcuts.cpp> — **ana kaynak** — 2026-07-31
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/globalshortcuts.h>
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/xdgshortcut.cpp> — 🔴 tetikleyici ayrıştırıcısı
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/xdgshortcut.h>
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/autotests/xdgshortcuttest.cpp> — kabul edilen girdilerin resmî listesi
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/GlobalShortcutsDialog.qml> — onay diyaloğu
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/utils.cpp> — `Utils::applicationName()` (`.desktop`'tan ad okuma)
- Etiket başına `version()` karşılaştırması: `v5.24.0`…`v6.7.0` — 2026-07-31
- Commit geçmişi: `f0e3102c9` (2022-03-25, ilk uygulama) … `0d743a716` (2026-07-15)
- <https://invent.kde.org/plasma/xdg-desktop-portal-kde> — üst depo (GitHub aynası `KDE/xdg-desktop-portal-kde`)
- <https://bugs.kde.org/show_bug.cgi?id=474741> — 🔴 *"Binding Global Shortcuts through the Portal fails with Python"* (5.27.8 → 6.0'da düzeltildi, `a748343e` / `726d22c7`)
- <https://develop.kde.org/docs/administration/portal-permissions/> — `kde-authorized` ön yetkilendirme (**yalnız `remote-desktop`**, global shortcuts YOK)

**KDE — `kglobalaccel` / `kglobalacceld`**
- <https://raw.githubusercontent.com/KDE/kglobalaccel/master/src/org.kde.KGlobalAccel.xml> — tam D-Bus XML
- <https://raw.githubusercontent.com/KDE/kglobalaccel/master/src/org.kde.kglobalaccel.Component.xml> — tam D-Bus XML
- <https://raw.githubusercontent.com/KDE/kglobalaccel/master/src/kglobalaccel.h> — `actionIdFields`, `GlobalShortcutLoading`
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/src/component.cpp> — `stringFromKeys`/`keysFromString`, `loadSettings`/`writeSettings`
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/src/globalshortcutsregistry.cpp> — config dosya adları, `migrateKHotkeys()`, `migrateConfig()`, `refreshServices()`, `loadAllowListSettings()`
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/src/kserviceactioncomponent.cpp> — `X-KDE-Shortcuts` / `.desktop` yöntemi
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/README.md> — allowlist belgesi (birebir alıntılandı)
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/autotests/kglobalshortcutsrc> — **gerçek config örneği**
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/autotests/kglobalshortcutsrc.expected>
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/autotests/org.kde.test.desktop> — **gerçek `.desktop` örneği**

**KDE — KWin**
- <https://raw.githubusercontent.com/KDE/kwin/master/src/globalshortcuts.cpp> — `KGlobalAccelD` gömme, `processKey`
- <https://raw.githubusercontent.com/KDE/kwin/master/src/input.cpp> — filtre sırası, `GlobalShortcutFilter`, `LockScreenFilter`
- <https://raw.githubusercontent.com/KDE/kwin/master/src/xkb.cpp> — `Xkb::toQtKey`

**Qt**
- <https://raw.githubusercontent.com/qt/qtbase/dev/src/gui/platform/unix/qxkbcommon.cpp> — `KeyTbl`, `keysymToQtKey_internal`
- `/usr/include/qt6/QtCore/qnamespace.h` [ÖLÇÜLDÜ] — `Key_Launch0..F` = `0x010000a2..b1`, `Key_LaunchG/H` = `0x0100010e/0f`
- PyQt6 / Qt 6.11.1 ölçümleri [ÖLÇÜLDÜ, bu makine] — `QKeySequence` portable metin ve tamsayı değerleri

**GNOME**
- <https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/raw/main/src/globalshortcuts.c> — `handle_create_session`, `portal_trigger_to_settings`, `handle_rebind_shortcuts`
- <https://gitlab.gnome.org/GNOME/mutter/-/raw/main/src/core/meta-accel-parse.c> — `is_keycode`, `xkb_keysym_from_name`, XF86 öneki geri dönüşü (`09` §C.4)
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/src/shell-action-modes.h> — `SHELL_ACTION_MODE_*` (`09` §C.4)
- <https://release.gnome.org/48/developers/> — GNOME 48 global shortcuts duyurusu
- `/usr/share/glib-2.0/schemas/org.gnome.settings-daemon.global-shortcuts.gschema.xml` [ÖLÇÜLDÜ]
- `strings /usr/bin/gnome-control-center` [ÖLÇÜLDÜ] — `CcGlobalShortcutsRebind`, `/org/gnome/settings-daemon/global-shortcuts/%s/`

**İstemci kütüphaneleri**
- <https://crates.io/api/v1/crates/ashpd> [ÖLÇÜLDÜ] — `0.13.13`, 2026-07-17
- <https://raw.githubusercontent.com/bilelmoussaoui/ashpd/main/client/src/desktop/global_shortcuts.rs>
- <https://raw.githubusercontent.com/bilelmoussaoui/ashpd/main/client/src/registry.rs>
- <https://raw.githubusercontent.com/bilelmoussaoui/ashpd/main/client/src/app_id.rs> — `is_valid_app_id`
- <https://raw.githubusercontent.com/bilelmoussaoui/ashpd/main/client/src/desktop/handle_token.rs> — rastgele jeton üretimi
- `/usr/share/gir-1.0/Xdp-1.0.gir` [ÖLÇÜLDÜ] — libportal 0.10.0'da **GlobalShortcuts yok**
- <https://github.com/opengamingcollective/asusctl> — `rog-control-center/src/shortcuts.rs` (576 satır) referans uygulama

**Diğer masaüstleri / çapraz platform notları**
- <https://github.com/aaddrick/claude-desktop-debian/blob/main/docs/learnings/wayland-global-shortcuts-portal.md> — GNOME 50 / xdp ≥1.21 `Registry.Register` engeli, wlroots'ta backend yokluğu
- <https://github.com/electron/electron/issues/51875> — aynı engelin Electron'daki hâli
- <https://github.com/hyprwm/xdg-desktop-portal-hyprland/issues/56> — Hyprland'de GlobalShortcuts durumu
- <https://pointieststick.com/2023/07/26/what-we-plan-to-remove-in-plasma-6/> — KHotkeys'in kaldırılma gerekçesi

**Bu makinede çalıştırılan ölçüm komutları**
```
busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts
busctl --user introspect org.freedesktop.impl.portal.desktop.gnome /org/freedesktop/portal/desktop org.freedesktop.impl.portal.GlobalShortcuts
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus GetNameOwner s "org.kde.kglobalaccel"
gsettings list-recursively org.gnome.settings-daemon.global-shortcuts
pacman -Q libportal libportal-gtk4 xdg-desktop-portal xdg-desktop-portal-gnome gnome-control-center gnome-shell mutter
grep -o "GlobalShortcut[A-Za-z]*" /usr/share/gir-1.0/Xdp-1.0.gir
sed -n '880,915p' /usr/include/qt6/QtCore/qnamespace.h
python3 -c "from PyQt6.QtGui import QKeySequence; ..."     # §B.4 tablosu
```

---

## Ek: bu belgenin külliyata getirdiği düzeltmeler

| Belge | Bölüm | Düzeltme |
|---|---|---|
| `09-tuslar-kisayollar.md` | §C.1, §C.5 | `app_id` yalnız `Registry.Register` ile gelmiyor — **systemd birim adından otomatik** de çözülüyor (§A.4). "Terminalden başlatınca portal çalışmaz" uyarısı eklenmeli |
| `09-tuslar-kisayollar.md` | §C.4 keysym duvarı | Duvar **iki masaüstünde farklı**: GNOME'da GDK/mutter ayrışması, KDE'de `QXkbCommon::keysymToQtKey`. **Ham keycode kaçış kapısı KDE'de YOK** (§E.5) |
| `09-tuslar-kisayollar.md` | §E.1 tablo satırı "KDE/Hyprland'e taşınırsa" | "⚠️ KDE'de var" → **"✅ Plasma 6.5+ tam, 6.0–6.4 kısmi, <6.0 bozuk"** (§B.1) |
| `09-tuslar-kisayollar.md` | §E.5 öneri | Faz 1 "GNOME custom-keybinding" → **"masaüstü-yerel yazıcı (GNOME + KDE)"**; `.desktop` dosyası Faz 3'ten **Faz 1'e** çekilmeli |
| `09-tuslar-kisayollar.md` | §E.5 dört kural | **Beşinci kural** eklenmeli: portal tetikleyicisi yalnız `XF86Launch1..4` |
| `00-STRATEJI.md` | Faz 1 kısayol kararı | GNOME'a özel `gsettings` → iki yollu `gu shortcuts install` (§I.2) |
| `00-STRATEJI.md` | Faz 2 60 Hz / `Mutter.DisplayConfig` | GNOME'a özel — **ayrı bir ekran adaptörü araştırması gerekiyor** (§I.2 satır 2) |
| `00-STRATEJI.md` | "Tepsi ikonu YOK" | KDE SNI'yi destekliyor → **koşullu özellik** yapılmalı; ayrı araştırma (§I.3, §J.7) |
| `00-STRATEJI.md` | ppd "köprü" kararı | ✅ **Değişmiyor** — bu araştırma bağımsız olarak aynı ilkeyi doğruluyor |
| `06-rust-yigin.md` | bağımlılıklar | `ashpd 0.13.13`; `default-features=false` + `tokio` **ya da** `async-io` (ikisi birden değil) |
| `05-ekosistem-rakipler.md` | asusctl portal notu | asusctl'in `shortcuts.rs` başlığındaki *"KDE may persist denied shortcuts with an empty trigger"* uyarısı **kaynak koddan doğrulandı** (§B.2) |
