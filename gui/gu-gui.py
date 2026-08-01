#!/usr/bin/env python3
"""gu — GU606AX kontrol arayüzü (Faz 5).

Tasarım kuralı: **bu dosya donanıma dokunmaz.** Tüm okuma `gu json`'dan,
tüm yazma `gu <komut>` çağrısından geçer. Faz 4'te `gud` gelip CLI D-Bus
istemcisine dönüştüğünde buradaki hiçbir satır değişmez.

İkinci kural: **ekranda görünen her sayı geri okunmuştur.** Bir eylemden sonra
widget'ı iyimser güncellemek yok; komut çalışır, sonra durum yeniden okunur.
"""

import json
import shutil
import subprocess
import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk  # noqa: E402

APP_ID = "dev.gu606ax.Gu"
YENILEME_MS = 2000

PROFIL_ADLARI = {"quiet": "Sessiz", "balanced": "Dengeli", "performance": "Performans"}
KAYNAK_ADLARI = {
    "ac_guclu": "Adaptör (güçlü)",
    "ac_zayif": "USB-C (zayıf)",
    "pil": "Pil",
}
PROFIL_SECENEK = ["hatirla", "dokunma", "quiet", "balanced", "performance"]
PROFIL_SECENEK_ETIKET = [
    "Hatırla — o kaynakta en son seçtiğim",
    "Dokunma — profili değiştirme",
    "Her zaman Sessiz",
    "Her zaman Dengeli",
    "Her zaman Performans",
]


KUME_SIRA = ["quiet", "balanced", "performance", "manuel"]


def gu_root(*args):
    """Root gerektiren `gu` çağrısı — pkexec ile. Kullanıcı parola sorulur."""
    yol = shutil.which("gu") or "gu"
    try:
        p = subprocess.run(["pkexec", yol, *args], capture_output=True, text=True, timeout=90)
    except (OSError, subprocess.TimeoutExpired) as e:
        return False, str(e)
    if p.returncode == 126:
        return False, "yetkilendirme iptal edildi"
    return p.returncode == 0, (p.stdout.strip() or p.stderr.strip())


def gu(*args, json_cikti=False):
    """`gu` çağır. Hata fırlatmaz; (basarili, cikti) döner."""
    try:
        p = subprocess.run(
            ["gu", *args], capture_output=True, text=True, timeout=15
        )
    except (OSError, subprocess.TimeoutExpired) as e:
        return False, str(e)
    cikti = p.stdout.strip()
    if json_cikti:
        if p.returncode != 0:
            return False, p.stderr.strip()
        try:
            return True, json.loads(cikti)
        except json.JSONDecodeError as e:
            return False, f"JSON çözülemedi: {e}"
    return p.returncode == 0, cikti or p.stderr.strip()



class EgriGrafigi(Gtk.DrawingArea):
    """Sürüklenebilir sekiz noktalı fan eğrisi.

    Kısıtlar çizim sırasında değil **sürükleme sırasında** uygulanır:
    sıcaklık komşularını geçemez, duty azalamaz. Yani geçersiz bir eğri
    hiç oluşmaz — `dogrula()` çağrılmadan da tutarlı kalır.

    Taralı bölge güvenlik kuralı: 70 °C üstünde (T−70)×1,2 asgari duty.
    Oraya sürüklenen nokta bırakıldığında yukarı çekilir; kural yazma
    yolunda zaten zorlanıyor, grafik sadece bunu **görünür** kılıyor.
    """

    KENAR = (44, 12, 12, 28)   # sol, üst, sağ, alt
    TUTMA_YARICAP = 22

    def __init__(self, degisti):
        super().__init__()
        self.degisti = degisti
        self.noktalar = [[0, 0] for _ in range(8)]
        self._surukle = None
        # Kullanıcı elledi mi. True ise periyodik yenileme ÜSTÜNE YAZMAZ —
        # yoksa sürüklenen nokta 2 sn sonra eski yerine dönüyordu.
        self.kirli = False
        self.set_content_height(230)
        self.set_hexpand(True)
        self.set_draw_func(self._ciz)
        j = Gtk.GestureDrag()
        j.connect("drag-begin", self._basla)
        j.connect("drag-update", self._guncelle)
        j.connect("drag-end", lambda *_: self._bitir())
        self.add_controller(j)
        self.set_cursor(Gdk.Cursor.new_from_name("crosshair", None))

    # --- koordinat dönüşümü ---
    def _alan(self, w, h):
        sol, ust, sag, alt = self.KENAR
        return sol, ust, w - sol - sag, h - ust - alt

    def _xy(self, t, y, w, h):
        sol, ust, gen, yuk = self._alan(w, h)
        return sol + gen * min(t, 100) / 100.0, ust + yuk * (1 - min(y, 100) / 100.0)

    def _ty(self, px, py, w, h):
        sol, ust, gen, yuk = self._alan(w, h)
        t = max(0.0, min(100.0, (px - sol) / gen * 100.0))
        y = max(0.0, min(100.0, (1 - (py - ust) / yuk) * 100.0))
        return t, y

    # --- çizim ---
    def _ciz(self, _alan, cr, w, h, *_):
        fg = self.get_color()
        vurgu = Adw.StyleManager.get_default().get_accent_color_rgba()
        sol, ust, gen, yuk = self._alan(w, h)

        cr.select_font_face("sans")
        cr.set_font_size(10)

        # ızgara + eksen etiketleri
        for i in range(0, 101, 20):
            x, _ = self._xy(i, 0, w, h)
            _, y = self._xy(0, i, w, h)
            cr.set_source_rgba(fg.red, fg.green, fg.blue, 0.10)
            cr.set_line_width(1)
            cr.move_to(x, ust); cr.line_to(x, ust + yuk)
            cr.move_to(sol, y); cr.line_to(sol + gen, y)
            cr.stroke()
            cr.set_source_rgba(fg.red, fg.green, fg.blue, 0.55)
            cr.move_to(x - 8, ust + yuk + 16); cr.show_text(f"{i}°")
            cr.move_to(4, y + 4); cr.show_text(f"{i}%")

        # güvenlik bölgesi: 70 °C üstünde (T−70)×1,2 altı yasak
        cr.set_source_rgba(0.9, 0.3, 0.2, 0.13)
        x70, _ = self._xy(70, 0, w, h)
        cr.move_to(x70, ust + yuk)
        for t in range(70, 101, 2):
            cr.line_to(*self._xy(t, min(100, (t - 70) * 1.2), w, h))
        cr.line_to(sol + gen, ust + yuk)
        cr.close_path(); cr.fill()

        # eğri
        cr.set_source_rgba(vurgu.red, vurgu.green, vurgu.blue, 0.95)
        cr.set_line_width(2.5)
        for i, (t, y) in enumerate(self.noktalar):
            px, py = self._xy(t, y, w, h)
            cr.line_to(px, py) if i else cr.move_to(px, py)
        cr.stroke()

        # noktalar
        for i, (t, y) in enumerate(self.noktalar):
            px, py = self._xy(t, y, w, h)
            r = 7 if self._surukle == i else 5
            cr.set_source_rgba(vurgu.red, vurgu.green, vurgu.blue, 1)
            cr.arc(px, py, r, 0, 6.2832); cr.fill()
            cr.set_source_rgba(fg.red, fg.green, fg.blue, 0.9)
            if self._surukle == i:
                cr.move_to(px + 10, py - 8)
                cr.show_text(f"{int(t)}°C  %{int(y)}")

    # --- sürükleme ---
    def _basla(self, jest, x, y):
        w, h = self.get_width(), self.get_height()
        en_yakin, en_iyi = None, self.TUTMA_YARICAP ** 2
        for i, (t, yy) in enumerate(self.noktalar):
            px, py = self._xy(t, yy, w, h)
            d = (px - x) ** 2 + (py - y) ** 2
            if d < en_iyi:
                en_yakin, en_iyi = i, d
        self._surukle = en_yakin
        self._baslangic = (x, y)
        if en_yakin is not None:
            self._tasi(x, y)

    def _guncelle(self, jest, dx, dy):
        if self._surukle is None:
            return
        self._tasi(self._baslangic[0] + dx, self._baslangic[1] + dy)

    def _tasi(self, px, py):
        i = self._surukle
        t, y = self._ty(px, py, self.get_width(), self.get_height())
        # Komşu kısıtları: sıcaklık artan, duty azalmayan.
        alt_t = self.noktalar[i - 1][0] if i > 0 else 0
        ust_t = self.noktalar[i + 1][0] if i < 7 else 100
        alt_y = self.noktalar[i - 1][1] if i > 0 else 0
        ust_y = self.noktalar[i + 1][1] if i < 7 else 100
        self.noktalar[i] = [
            int(max(alt_t, min(ust_t, round(t)))),
            int(max(alt_y, min(ust_y, round(y)))),
        ]
        self.queue_draw()

    def _bitir(self):
        # Güvenlik kuralını görünür kıl — yazma yolunda zaten zorlanıyor.
        for i, (t, y) in enumerate(self.noktalar):
            if t > 70:
                asgari = min(100, -(-int((t - 70) * 1.2)))
                if y < asgari:
                    self.noktalar[i][1] = asgari
        for i in range(1, 8):   # zorlama sonrası monotonluğu koru
            if self.noktalar[i][1] < self.noktalar[i - 1][1]:
                self.noktalar[i][1] = self.noktalar[i - 1][1]
        self._surukle = None
        self.kirli = True
        self.queue_draw()
        if self.degisti:
            self.degisti()

    def ayarla(self, temp, yuzde, zorla=False):
        """Dışarıdan değer yükle. `kirli` ise **yazmaz** — kaydedilmemiş
        düzenlemeyi periyodik yenilemenin ezmesini engeller."""
        if self.kirli and not zorla:
            return
        if len(temp) == 8 and len(yuzde) == 8:
            self.noktalar = [[int(a), int(b)] for a, b in zip(temp, yuzde)]
            self.kirli = False
            self.queue_draw()

    def temp_dizesi(self):
        return ",".join(str(t) for t, _ in self.noktalar)

    def yuzde_dizesi(self):
        return ",".join(str(y) for _, y in self.noktalar)


class Pencere(Adw.ApplicationWindow):
    def __init__(self, uygulama):
        super().__init__(application=uygulama, title="gu")
        self.set_default_size(560, 780)
        self.veri = {}
        self._guncelleniyor = False   # programatik set'te sinyal yutulsun
        self._calisiyor = False       # yeniden giriş sigortası

        self.toast = Adw.ToastOverlay()
        sayfa = Adw.PreferencesPage()
        self.toast.set_child(sayfa)

        basliklar = Adw.ToolbarView()
        ust = Adw.HeaderBar()
        yenile_dugmesi = Gtk.Button(icon_name="view-refresh-symbolic")
        yenile_dugmesi.set_tooltip_text("Yenile")
        yenile_dugmesi.connect("clicked", lambda *_: self.yenile())
        ust.pack_end(yenile_dugmesi)
        basliklar.add_top_bar(ust)
        basliklar.set_content(self.toast)
        self.set_content(basliklar)

        sayfa.add(self._grup_durum())
        sayfa.add(self._grup_profil())
        sayfa.add(self._grup_ekran())
        sayfa.add(self._grup_aura())
        sayfa.add(self._grup_fan())
        sayfa.add(self._grup_kurallar())
        sayfa.add(self._grup_kisayol())

        self.yenile()
        GLib.timeout_add(YENILEME_MS, self._tik)

    # ------------------------------------------------------------ bölümler
    def _grup_durum(self):
        g = Adw.PreferencesGroup(title="Durum")
        self.r_kaynak = Adw.ActionRow(title="Güç kaynağı", subtitle="…")
        self.r_pil = Adw.ActionRow(title="Pil", subtitle="…")
        self.r_termal = Adw.ActionRow(title="Sıcaklık ve fanlar", subtitle="…")
        self.r_gpu = Adw.ActionRow(title="dGPU", subtitle="…")
        self.r_gpu.set_tooltip_text(
            "Sıcaklık gösterilmiyor: hwmon'da nvidia sensörü yok, "
            "NVML okuması kartı uykudan uyandırır."
        )
        for r in (self.r_kaynak, self.r_pil, self.r_termal, self.r_gpu):
            g.add(r)
        return g

    def _grup_profil(self):
        g = Adw.PreferencesGroup(
            title="Güç profili",
            description="Yazımdan sonra etki throttle_thermal_policy ile doğrulanır.",
        )
        self.c_profil = Adw.ComboRow(title="Profil")
        self.c_profil.set_model(
            Gtk.StringList.new([PROFIL_ADLARI[p] for p in ("quiet", "balanced", "performance")])
        )
        self.c_profil.connect("notify::selected", self._profil_secildi)
        g.add(self.c_profil)
        self.r_profil_detay = Adw.ActionRow(title="Alt katman", subtitle="…")
        g.add(self.r_profil_detay)
        return g

    def _grup_ekran(self):
        g = Adw.PreferencesGroup(title="Ekran")
        self.c_hz = Adw.ComboRow(title="Tazeleme hızı")
        self.c_hz.connect("notify::selected", self._hz_secildi)
        g.add(self.c_hz)
        self.r_ekran_detay = Adw.ActionRow(title="Arka uç", subtitle="…")
        g.add(self.r_ekran_detay)
        return g

    def _grup_aura(self):
        g = Adw.PreferencesGroup(title="Klavye aydınlatma")
        self.c_aura = Adw.ComboRow(title="Efekt")
        self.c_aura.connect("notify::selected", self._aura_secildi)
        g.add(self.c_aura)

        self.r_renk1, self.b_renk1 = self._renk_satiri("Renk", self._renk1_secildi)
        self.r_renk2, self.b_renk2 = self._renk_satiri(
            "İkinci renk", self._renk2_secildi, "Yalnız Nefes ve Yıldız efektlerinde kullanılır"
        )
        g.add(self.r_renk1)
        g.add(self.r_renk2)

        self.c_hiz = Adw.ComboRow(title="Hız")
        self.c_hiz.set_model(Gtk.StringList.new(["Yavaş", "Orta", "Hızlı"]))
        self.c_hiz.connect("notify::selected", self._hiz_secildi)
        g.add(self.c_hiz)

        self.c_parlaklik = Adw.ComboRow(title="Parlaklık")
        self.c_parlaklik.set_model(Gtk.StringList.new(["Kapalı", "Düşük", "Orta", "Yüksek"]))
        self.c_parlaklik.connect("notify::selected", self._parlaklik_secildi)
        g.add(self.c_parlaklik)
        return g

    def _renk_satiri(self, baslik, geri_cagirim, alt=None):
        satir = Adw.ActionRow(title=baslik)
        if alt:
            satir.set_subtitle(alt)
        dugme = Gtk.ColorDialogButton(valign=Gtk.Align.CENTER)
        dugme.set_dialog(Gtk.ColorDialog(with_alpha=False))
        dugme.connect("notify::rgba", geri_cagirim)
        satir.add_suffix(dugme)
        satir.set_activatable_widget(dugme)
        return satir, dugme

    def _grup_fan(self):
        g = Adw.PreferencesGroup(
            title="Fan eğrileri",
            description=(
                "Sekiz nokta, sıcaklık ve duty. 70 °C üstünde (T−70)×1,2 asgari "
                "duty kuralı yazma yolunda zorlanır — düşük değer girsen de "
                "güvenli tarafa çekilir."
            ),
        )
        self.c_fan_kip = Adw.ComboRow(title="Kip")
        self.c_fan_kip.set_model(
            Gtk.StringList.new(["Otomatik — profile göre", "Manuel — profilden bağımsız"])
        )
        self.c_fan_kip.connect("notify::selected", self._fan_kip_secildi)
        g.add(self.c_fan_kip)

        self.r_fan_durum = Adw.ActionRow(title="Durum", subtitle="…")
        g.add(self.r_fan_durum)

        self.fan_widget = {}
        for kume in KUME_SIRA:
            genisleyen = Adw.ExpanderRow(title=kume)
            c_fan = Adw.ComboRow(title="Fan")
            c_fan.set_model(Gtk.StringList.new(["CPU", "GPU"]))
            c_fan.connect("notify::selected", self._fan_secildi, kume)
            genisleyen.add_row(c_fan)

            grafik = EgriGrafigi(self._fan_grafik_degisti)
            grafik_satiri = Adw.PreferencesRow(activatable=False, selectable=False)
            kutu_g = Gtk.Box(margin_start=6, margin_end=6, margin_top=6, margin_bottom=6)
            kutu_g.append(grafik)
            grafik_satiri.set_child(kutu_g)
            genisleyen.add_row(grafik_satiri)

            ipucu = Adw.ActionRow(
                title="Noktaları sürükleyerek değiştir",
                subtitle="Kırmızı bölge güvenlik kuralı — oraya bırakılan nokta yukarı çekilir",
            )
            genisleyen.add_row(ipucu)

            kutu = Gtk.Box(spacing=8, margin_top=8, margin_bottom=8, halign=Gtk.Align.END)
            b_sifirla = Gtk.Button(label="Varsayılana dön")
            b_sifirla.connect("clicked", self._fan_sifirla, kume)
            b_kaydet = Gtk.Button(label="Kaydet ve uygula")
            b_kaydet.add_css_class("suggested-action")
            b_kaydet.connect("clicked", self._fan_kaydet, kume)
            kutu.append(b_sifirla)
            kutu.append(b_kaydet)
            dugme_satiri = Adw.PreferencesRow(activatable=False, selectable=False)
            dugme_satiri.set_child(kutu)
            genisleyen.add_row(dugme_satiri)

            g.add(genisleyen)
            self.fan_widget[kume] = {
                "satir": genisleyen,
                "fan": c_fan,
                "grafik": grafik,
            }
        return g

    def _grup_kurallar(self):
        g = Adw.PreferencesGroup(
            title="Otomasyon kuralları",
            description=(
                "Güç kaynağı değiştiğinde ne yapılacağı. "
                "“Sessizken” satırı yalnız Sessiz profildeyken geçerlidir."
            ),
        )
        self.kural_widget = {}
        for kaynak, ad in KAYNAK_ADLARI.items():
            genisleyen = Adw.ExpanderRow(title=ad)
            c_hz = Adw.ComboRow(title="Tazeleme hızı")
            c_hzs = Adw.ComboRow(title="Sessizken tazeleme hızı")
            c_prof = Adw.ComboRow(title="Profil")
            c_prof.set_model(Gtk.StringList.new(PROFIL_SECENEK_ETIKET))
            c_hz.connect("notify::selected", self._kural_hz_secildi, kaynak, "hz")
            c_hzs.connect("notify::selected", self._kural_hz_secildi, kaynak, "hz_sessiz")
            c_prof.connect("notify::selected", self._kural_profil_secildi, kaynak)
            for r in (c_hz, c_hzs, c_prof):
                genisleyen.add_row(r)
            g.add(genisleyen)
            self.kural_widget[kaynak] = {
                "satir": genisleyen,
                "hz": c_hz,
                "hz_sessiz": c_hzs,
                "profil": c_prof,
                "hz_degerler": [],
                "hz_sessiz_degerler": [],
            }

        kutu = Gtk.Box(spacing=8, margin_top=8, halign=Gtk.Align.END)
        b_sifirla = Gtk.Button(label="Varsayılanlara dön")
        b_sifirla.connect("clicked", self._kural_sifirla)
        b_unut = Gtk.Button(label="Hatırlananları unut")
        b_unut.set_tooltip_text(
            "Her kaynak için öğrenilmiş profil tercihini siler. "
            "Yanlış öğrenme olduysa buradan temizlenir."
        )
        b_unut.connect("clicked", self._hatirlananlari_unut)
        kutu.append(b_unut)
        kutu.append(b_sifirla)
        satir = Adw.PreferencesRow(activatable=False, selectable=False)
        satir.set_child(kutu)
        g.add(satir)
        return g

    def _grup_kisayol(self):
        g = Adw.PreferencesGroup(title="Donanım tuşları")
        self.r_rog = Adw.ActionRow(title="ROG tuşu", subtitle="…")
        self.r_fnf4 = Adw.ActionRow(title="Fn+F4", subtitle="…")
        b = Gtk.Button(label="Kur", valign=Gtk.Align.CENTER)
        b.connect("clicked", self._kisayol_kur)
        self.b_kisayol = b
        self.r_rog.add_suffix(b)
        g.add(self.r_rog)
        g.add(self.r_fnf4)
        return g

    @staticmethod
    def _model_ayarla(combo, etiketler):
        """Modeli **yalnız içerik değiştiyse** yeniden kur.

        Her yenilemede `set_model` çağırmak seçimi 0'a düşürüyor ve
        `notify::selected` sinyalini guard bayrağı bırakıldıktan *sonra*
        ateşliyor — bu da komut → yenile → sıfırla → komut sonsuz döngüsü
        üretiyordu (Sabit'ten Nefes'e geçince uygulama kilitleniyordu).
        """
        m = combo.get_model()
        mevcut = [m.get_string(i) for i in range(m.get_n_items())] if m else []
        if mevcut != list(etiketler):
            combo.set_model(Gtk.StringList.new(list(etiketler)))
            return True
        return False

    # ------------------------------------------------------------ yenileme
    def _tik(self):
        self.yenile()
        return GLib.SOURCE_CONTINUE

    def yenile(self):
        tamam, d = gu("json", json_cikti=True)
        if not tamam:
            self.r_kaynak.set_subtitle(f"gu çalıştırılamadı: {d}")
            return
        self.veri = d
        self._guncelleniyor = True
        try:
            self._yenile_durum(d)
            self._yenile_profil(d)
            self._yenile_ekran(d)
            self._yenile_aura(d)
            self._yenile_fan(d)
            self._yenile_kurallar(d)
            self._yenile_kisayol(d)
        finally:
            self._guncelleniyor = False

    def _yenile_durum(self, d):
        g = d["guc"]
        watt = g.get("watt")
        ek = "" if g["turbo_serbest"] else "  ·  turbo bu kaynakta anlamlı değil"
        self.r_kaynak.set_subtitle(g["kaynak_insan"] + ek)

        p = g["pil"]
        parcalar = []
        if p.get("yuzde") is not None:
            parcalar.append(f"%{p['yuzde']}")
        if p.get("watt") is not None:
            yon = "besleme" if g["ac"] else "deşarj"
            parcalar.append(f"{p['watt']:.1f} W {yon}")
        if p.get("saglik") is not None:
            parcalar.append(f"sağlık %{p['saglik']:.0f}")
        if p.get("sarj_siniri") is not None:
            parcalar.append(f"şarj sınırı %{p['sarj_siniri']}")
        self.r_pil.set_subtitle(" · ".join(parcalar) or "okunamadı")

        t = d["termal"]
        tp = []
        if t.get("pkg_temp") is not None:
            tp.append(f"{t['pkg_temp']:.0f} °C")
        if t.get("cpu_fan") is not None:
            tp.append(f"CPU {t['cpu_fan']} rpm")
        if t.get("gpu_fan") is not None:
            tp.append(f"GPU {t['gpu_fan']} rpm")
        egri = t.get("ozel_egri")
        tp.append(
            "özel eğri açık" if egri else ("firmware eğrisi" if egri is False else "eğri okunamadı")
        )
        self.r_termal.set_subtitle(" · ".join(tp))

        self.r_gpu.set_subtitle(
            f"{d['gpu'].get('dgpu_durum') or 'bulunamadı'} · sıcaklık gösterilmiyor"
        )
        _ = watt

    def _yenile_profil(self, d):
        p = d["profil"]
        sirali = ["quiet", "balanced", "performance"]
        if p["etkin"] in sirali:
            self.c_profil.set_selected(sirali.index(p["etkin"]))
        alt = [f"ttp={p['ttp']}", f"EPP {p.get('epp') or '-'}", f"ppd {p.get('ppd') or '-'}"]
        if p.get("sysfs") and p.get("sysfs") != p.get("etkin"):
            alt.append("⚠ asus-wmi sapması")
        self.r_profil_detay.set_subtitle(" · ".join(alt))

    def _yenile_ekran(self, d):
        e = d["ekran"]
        if not e.get("var"):
            self.c_hz.set_sensitive(False)
            self.r_ekran_detay.set_subtitle("arka uç bulunamadı")
            return
        kipler = e.get("kipler") or []
        self.hz_degerler = [k["mhz"] for k in kipler]
        self._model_ayarla(self.c_hz, [f"{k['hz']:.3f} Hz" for k in kipler])
        simdi = e.get("simdiki_mhz")
        if simdi in self.hz_degerler:
            self.c_hz.set_selected(self.hz_degerler.index(simdi))
        dogr = "doğrulanmış" if e.get("dogrulanmis") else "KÖR — canlı test edilmedi"
        vrr = "  ·  VRR açık" if e.get("vrr") else ""
        self.r_ekran_detay.set_subtitle(f"{e.get('arka_uc')} ({dogr}){vrr}")

    def _yenile_aura(self, d):
        a = d["aura"]
        if not a.get("var"):
            self.c_aura.set_sensitive(False)
            self.c_aura.set_subtitle("asusd Aura nesnesi yok")
            return
        modlar = a.get("modlar") or []
        self.aura_degerler = [m["no"] for m in modlar]
        self._model_ayarla(self.c_aura, [m["ad"] for m in modlar])
        if a.get("mod") in self.aura_degerler:
            self.c_aura.set_selected(self.aura_degerler.index(a["mod"]))

        for dugme, anahtar in ((self.b_renk1, "renk1"), (self.b_renk2, "renk2")):
            h = a.get(anahtar)
            if h:
                rgba = Gdk.RGBA()
                if rgba.parse("#" + h):
                    dugme.set_rgba(rgba)

        # Efekte göre alakasız denetimleri kapat — gizlemek yerine pasifleştir ki
        # kullanıcı neden kullanılamadığını görebilsin.
        iki = bool(a.get("iki_renkli"))
        self.r_renk2.set_sensitive(iki)
        self.r_renk2.set_subtitle(
            "" if iki else "Bu efekt tek renkli — kullanılmıyor"
        )
        hizli = bool(a.get("hizli"))
        self.c_hiz.set_sensitive(hizli)
        hizlar = a.get("hizlar") or ["Low", "Med", "High"]
        if a.get("hiz") in hizlar:
            self.c_hiz.set_selected(hizlar.index(a["hiz"]))
        self.aura_hizlar = hizlar

        p = a.get("parlaklik")
        if p is not None and 0 <= p <= 3:
            self.c_parlaklik.set_selected(p)

    def _hz_secenekleri(self, ozel_yok=False):
        """Kural açılır listeleri için Hz seçenekleri: (etiket, değer) çiftleri."""
        secenekler = [("Azami (değiştirme)", "azami"), ("Dokunma", "dokunma")]
        if ozel_yok:
            secenekler.insert(1, ("Yok — normal hızı kullan", "yok"))
        for k in (self.veri.get("ekran", {}).get("kipler") or []):
            secenekler.append((f"{k['hz']:.0f} Hz", str(k["mhz"])))
        return secenekler

    def _yenile_fan(self, d):
        f = d.get("fan") or {}
        self.c_fan_kip.set_selected(1 if f.get("manuel") else 0)

        if not f.get("gud_acik"):
            self.r_fan_durum.set_subtitle(
                "gud fan yönetimi KAPALI — sudo touch /etc/gu/fan-egrisi"
            )
        else:
            acik = f.get("cpu_acik")
            self.r_fan_durum.set_subtitle(
                "etkin küme: %s · özel eğri %s"
                % (
                    (f.get("kumeler", {}).get(f.get("etkin_kume"), {}) or {}).get("ad", "?"),
                    "açık" if acik else ("kapalı" if acik is False else "?"),
                )
            )

        for kume, w in self.fan_widget.items():
            k = (f.get("kumeler") or {}).get(kume) or {}
            w["satir"].set_title(k.get("ad", kume))
            etkin = kume == f.get("etkin_kume")
            alt = "◀ şu an uygulanıyor" if etkin else ""
            if w["grafik"].kirli:
                alt = ("● kaydedilmedi" + ("  ·  " + alt if alt else ""))
            w["satir"].set_subtitle(alt)
            fan_ad = "cpu" if w["fan"].get_selected() == 0 else "gpu"
            e = (k.get("fanlar") or {}).get(fan_ad) or {}
            # Sürükleme sırasında VE kaydedilmemiş değişiklik varken üstüne yazma.
            w["grafik"].ayarla(e.get("temp") or [], e.get("yuzde") or [])

    def _fan_kip_secildi(self, satir, _p):
        if self._guncelleniyor:
            return
        istenen = satir.get_selected() == 1
        if istenen == ((self.veri.get("fan") or {}).get("manuel")):
            return
        tamam, cikti = gu_root("fan", "mod", "manuel" if istenen else "oto")
        self._bildir(cikti or ("Tamam" if tamam else "Başarısız"))
        self.yenile()

    def _fan_secildi(self, _satir, _p, kume):
        if self._guncelleniyor:
            return
        # Başka fanın eğrisi yüklenecek — kaydedilmemiş düzenleme burada biter.
        self.fan_widget[kume]["grafik"].kirli = False
        self.yenile()

    def _fan_grafik_degisti(self):
        """Sürükleme bitti — altyazıyı hemen tazele ki '● kaydedilmedi' görünsün."""
        for kume, w in self.fan_widget.items():
            if w["grafik"].kirli and "kaydedilmedi" not in (w["satir"].get_subtitle() or ""):
                mevcut = w["satir"].get_subtitle() or ""
                w["satir"].set_subtitle("● kaydedilmedi" + ("  ·  " + mevcut if mevcut else ""))

    def _fan_kaydet(self, _b, kume):
        w = self.fan_widget[kume]
        fan_ad = "cpu" if w["fan"].get_selected() == 0 else "gpu"
        temp = w["grafik"].temp_dizesi()
        yuzde = w["grafik"].yuzde_dizesi()
        tamam, cikti = gu_root("fan", kume, fan_ad, temp, yuzde)
        self._bildir(cikti.splitlines()[0] if cikti else ("Kaydedildi" if tamam else "Başarısız"))
        if tamam:
            w["grafik"].kirli = False      # kaydedildi, artık dosya kazanabilir
        self.yenile()

    def _fan_sifirla(self, _b, kume):
        w = self.fan_widget[kume]
        fan_ad = "cpu" if w["fan"].get_selected() == 0 else "gpu"
        tamam, cikti = gu_root("fan", "sifirla", kume, fan_ad)
        self._bildir(cikti or ("Sıfırlandı" if tamam else "Başarısız"))
        w["grafik"].kirli = False
        self.yenile()

    def _yenile_kurallar(self, d):
        kurallar = d["kurallar"]["kaynaklar"]
        for kaynak, w in self.kural_widget.items():
            r = kurallar.get(kaynak)
            if not r:
                continue

            for alan, ozel_yok in (("hz", False), ("hz_sessiz", True)):
                secenekler = self._hz_secenekleri(ozel_yok)
                w[f"{alan}_degerler"] = [v for _, v in secenekler]
                self._model_ayarla(w[alan], [e for e, _ in secenekler])
                deger = r.get(alan) or ("yok" if ozel_yok else "azami")
                if deger in w[f"{alan}_degerler"]:
                    w[alan].set_selected(w[f"{alan}_degerler"].index(deger))

            if r["profil"] in PROFIL_SECENEK:
                w["profil"].set_selected(PROFIL_SECENEK.index(r["profil"]))

            ozet = [r["hz_insan"]]
            if r.get("hz_sessiz_insan"):
                ozet.append(f"sessizken {r['hz_sessiz_insan']}")
            if r["profil"] == "hatirla":
                h = r.get("hatirlanan")
                ozet.append(f"hatırla ({PROFIL_ADLARI.get(h, 'henüz yok')})")
            elif r["profil"] != "dokunma":
                ozet.append(PROFIL_ADLARI.get(r["profil"], r["profil"]))
            simdiki = " ◀ şu an" if kaynak == d["guc"]["kaynak"] else ""
            w["satir"].set_subtitle(" · ".join(ozet) + simdiki)

    def _yenile_kisayol(self, d):
        k = d["kisayol"]
        if not k.get("var"):
            self.r_rog.set_subtitle("arka uç bulunamadı")
            self.b_kisayol.set_sensitive(False)
            return

        def metin(x):
            return {
                "bizim": "bağlı",
                "baskasinin": f"başkasında: {x.get('ad', '?')}",
                "yok": "bağlı değil",
            }.get(x.get("durum"), "?")

        self.r_rog.set_subtitle(f"profil döngüsü — {metin(k['rog'])}")
        self.r_fnf4.set_subtitle(f"Aura döngüsü — {metin(k['fnf4'])}")
        hepsi_bizim = k["rog"].get("durum") == "bizim" and k["fnf4"].get("durum") == "bizim"
        self.b_kisayol.set_label("Kaldır" if hepsi_bizim else "Kur")

    # ------------------------------------------------------------ eylemler
    def _bildir(self, metin):
        self.toast.add_toast(Adw.Toast(title=metin, timeout=3))

    def _calistir(self, *args):
        # Yeniden girişe karşı sigorta: bir komut çalışırken gelen ikinci istek
        # yok sayılır. Sinyal döngüsü kaçarsa bile uygulama kilitlenmesin.
        if getattr(self, "_calisiyor", False):
            return
        self._calisiyor = True
        try:
            tamam, cikti = gu(*args)
            self._bildir(cikti if cikti else ("Tamam" if tamam else "Başarısız"))
            self.yenile()
        finally:
            self._calisiyor = False

    def _profil_secildi(self, satir, _p):
        if self._guncelleniyor:
            return
        yeni = ["quiet", "balanced", "performance"][satir.get_selected()]
        if yeni == (self.veri.get("profil", {}) or {}).get("etkin"):
            return          # zaten oradayız — komut üretme
        self._calistir("profil", yeni)

    def _hz_secildi(self, satir, _p):
        if self._guncelleniyor:
            return
        i = satir.get_selected()
        if 0 <= i < len(getattr(self, "hz_degerler", [])):
            yeni = self.hz_degerler[i]
            if yeni == (self.veri.get("ekran", {}) or {}).get("simdiki_mhz"):
                return      # zaten o hızdayız
            self._calistir("ekran", str(yeni / 1000.0))

    def _aura_secildi(self, satir, _p):
        if self._guncelleniyor:
            return
        i = satir.get_selected()
        if 0 <= i < len(getattr(self, "aura_degerler", [])):
            yeni = self.aura_degerler[i]
            if yeni == (self.veri.get("aura", {}) or {}).get("mod"):
                return      # zaten o efektteyiz
            self._calistir("aura", str(yeni))

    @staticmethod
    def _rgba_hex(rgba):
        return "%02x%02x%02x" % (
            round(rgba.red * 255), round(rgba.green * 255), round(rgba.blue * 255)
        )

    def _renk1_secildi(self, dugme, _p):
        if self._guncelleniyor:
            return
        yeni = self._rgba_hex(dugme.get_rgba())
        if yeni == (self.veri.get("aura", {}) or {}).get("renk1"):
            return
        self._calistir("aura", "renk", yeni)

    def _renk2_secildi(self, dugme, _p):
        if self._guncelleniyor:
            return
        yeni = self._rgba_hex(dugme.get_rgba())
        if yeni == (self.veri.get("aura", {}) or {}).get("renk2"):
            return
        simdiki = (self.veri.get("aura", {}) or {}).get("renk1") or "000000"
        self._calistir("aura", "renk", simdiki, yeni)

    def _hiz_secildi(self, satir, _p):
        if self._guncelleniyor:
            return
        hizlar = getattr(self, "aura_hizlar", ["Low", "Med", "High"])
        i = satir.get_selected()
        if 0 <= i < len(hizlar) and hizlar[i] != (self.veri.get("aura", {}) or {}).get("hiz"):
            self._calistir("aura", "hiz", hizlar[i])

    def _parlaklik_secildi(self, satir, _p):
        if self._guncelleniyor:
            return
        if satir.get_selected() == (self.veri.get("aura", {}) or {}).get("parlaklik"):
            return
        self._calistir("aura", "parlaklik", str(satir.get_selected()))

    def _kural_hz_secildi(self, satir, _p, kaynak, alan):
        if self._guncelleniyor:
            return
        w = self.kural_widget[kaynak]
        degerler = w[f"{alan}_degerler"]
        i = satir.get_selected()
        if not (0 <= i < len(degerler)):
            return
        mevcut = ((self.veri.get("kurallar", {}) or {}).get("kaynaklar", {}) or {}).get(kaynak, {})
        if degerler[i] == (mevcut.get(alan) or ("yok" if alan == "hz_sessiz" else None)):
            return
        self._calistir("kural", f"{kaynak}.{alan}={degerler[i]}")

    def _kural_profil_secildi(self, satir, _p, kaynak):
        if self._guncelleniyor:
            return
        i = satir.get_selected()
        if not (0 <= i < len(PROFIL_SECENEK)):
            return
        mevcut = ((self.veri.get("kurallar", {}) or {}).get("kaynaklar", {}) or {}).get(kaynak, {})
        if PROFIL_SECENEK[i] == mevcut.get("profil"):
            return
        self._calistir("kural", f"{kaynak}.profil={PROFIL_SECENEK[i]}")

    def _kural_sifirla(self, _b):
        self._calistir("kural", "--sifirla")

    def _hatirlananlari_unut(self, _b):
        yol = GLib.build_filenamev([GLib.get_user_config_dir(), "gu", "hatirlanan"])
        try:
            Gio.File.new_for_path(yol).delete(None)
            self._bildir("Hatırlanan profiller silindi")
        except GLib.Error as e:
            self._bildir("Silinemedi" if "No such file" not in e.message else "Zaten boş")
        self.yenile()

    def _kisayol_kur(self, _b):
        self._calistir("kisayol", "kaldir" if self.b_kisayol.get_label() == "Kaldır" else "kur")


class Uygulama(Adw.Application):
    def __init__(self):
        super().__init__(application_id=APP_ID, flags=Gio.ApplicationFlags.DEFAULT_FLAGS)

    def do_activate(self):
        (self.props.active_window or Pencere(self)).present()


if __name__ == "__main__":
    sys.exit(Uygulama().run(sys.argv))
