#!/usr/bin/env python3
"""gu — the GU606AX control interface (Phase 5).

Design rule: **this file does not touch the hardware.** Every read comes from
`gu json`, every write goes through `gu <command>`. When `gud` arrives in Phase
4 and the CLI turns into a D-Bus client, not a line here changes.

Second rule: **every number on the screen has been read back.** No optimistic
widget updates after an action; the command runs, then the state is read again.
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
REFRESH_MS = 2000

PROFILE_LABELS = {"quiet": "Quiet", "balanced": "Balanced", "performance": "Performance"}
SOURCE_LABELS = {
    "ac_strong": "Adapter (strong)",
    "ac_weak": "USB-C (weak)",
    "battery": "Battery",
}
PROFILE_OPTIONS = ["remember", "leave", "quiet", "balanced", "performance"]
PROFILE_OPTION_LABELS = [
    "Remember — whatever I last chose on that source",
    "Leave — do not change the profile",
    "Always Quiet",
    "Always Balanced",
    "Always Performance",
]


SET_ORDER = ["quiet", "balanced", "performance", "manual"]


def gu(*args, json_output=False):
    """Call `gu`. Never raises; returns (ok, output)."""
    try:
        p = subprocess.run(
            ["gu", *args], capture_output=True, text=True, timeout=15
        )
    except (OSError, subprocess.TimeoutExpired) as e:
        return False, str(e)
    output = p.stdout.strip()
    if json_output:
        if p.returncode != 0:
            return False, p.stderr.strip()
        try:
            return True, json.loads(output)
        except json.JSONDecodeError as e:
            return False, f"could not parse JSON: {e}"
    return p.returncode == 0, output or p.stderr.strip()



class CurveGraph(Gtk.DrawingArea):
    """A draggable eight-point fan curve.

    The constraints are enforced **while dragging**, not while drawing:
    temperature cannot pass its neighbours, duty cannot decrease. So an invalid
    curve never comes into being — it stays consistent without `validate()`.

    The shaded region is the safety rule: above 70 °C the minimum duty is
    (T−70)×1.2. A point dropped in there is pulled up when released; the rule
    is already enforced on the write path, the graph only makes it **visible**.
    """

    MARGIN = (44, 12, 12, 28)   # left, top, right, bottom
    GRAB_RADIUS = 22

    def __init__(self, changed):
        super().__init__()
        self.changed = changed
        self.points = [[0, 0] for _ in range(8)]
        self._drag = None
        # Has the user touched it. If True the periodic refresh DOES NOT
        # OVERWRITE — otherwise a dragged point snapped back after 2 s.
        self.dirty = False
        self.set_content_height(230)
        self.set_hexpand(True)
        self.set_draw_func(self._draw)
        g = Gtk.GestureDrag()
        g.connect("drag-begin", self._begin)
        g.connect("drag-update", self._update)
        g.connect("drag-end", lambda *_: self._finish())
        self.add_controller(g)
        self.set_cursor(Gdk.Cursor.new_from_name("crosshair", None))

    # --- coordinate transform ---
    def _area(self, w, h):
        left, top, right, bottom = self.MARGIN
        return left, top, w - left - right, h - top - bottom

    def _xy(self, t, y, w, h):
        left, top, aw, ah = self._area(w, h)
        return left + aw * min(t, 100) / 100.0, top + ah * (1 - min(y, 100) / 100.0)

    def _ty(self, px, py, w, h):
        left, top, aw, ah = self._area(w, h)
        t = max(0.0, min(100.0, (px - left) / aw * 100.0))
        y = max(0.0, min(100.0, (1 - (py - top) / ah) * 100.0))
        return t, y

    # --- drawing ---
    def _draw(self, _area, cr, w, h, *_):
        fg = self.get_color()
        accent = Adw.StyleManager.get_default().get_accent_color_rgba()
        left, top, aw, ah = self._area(w, h)

        cr.select_font_face("sans")
        cr.set_font_size(10)

        # grid + axis labels
        for i in range(0, 101, 20):
            x, _ = self._xy(i, 0, w, h)
            _, y = self._xy(0, i, w, h)
            cr.set_source_rgba(fg.red, fg.green, fg.blue, 0.10)
            cr.set_line_width(1)
            cr.move_to(x, top); cr.line_to(x, top + ah)
            cr.move_to(left, y); cr.line_to(left + aw, y)
            cr.stroke()
            cr.set_source_rgba(fg.red, fg.green, fg.blue, 0.55)
            cr.move_to(x - 8, top + ah + 16); cr.show_text(f"{i}°")
            cr.move_to(4, y + 4); cr.show_text(f"{i}%")

        # safety zone: above 70 °C anything below (T−70)×1.2 is forbidden
        cr.set_source_rgba(0.9, 0.3, 0.2, 0.13)
        x70, _ = self._xy(70, 0, w, h)
        cr.move_to(x70, top + ah)
        for t in range(70, 101, 2):
            cr.line_to(*self._xy(t, min(100, (t - 70) * 1.2), w, h))
        cr.line_to(left + aw, top + ah)
        cr.close_path(); cr.fill()

        # curve
        cr.set_source_rgba(accent.red, accent.green, accent.blue, 0.95)
        cr.set_line_width(2.5)
        for i, (t, y) in enumerate(self.points):
            px, py = self._xy(t, y, w, h)
            cr.line_to(px, py) if i else cr.move_to(px, py)
        cr.stroke()

        # points
        for i, (t, y) in enumerate(self.points):
            px, py = self._xy(t, y, w, h)
            r = 7 if self._drag == i else 5
            cr.set_source_rgba(accent.red, accent.green, accent.blue, 1)
            cr.arc(px, py, r, 0, 6.2832); cr.fill()
            cr.set_source_rgba(fg.red, fg.green, fg.blue, 0.9)
            if self._drag == i:
                cr.move_to(px + 10, py - 8)
                cr.show_text(f"{int(t)}°C  {int(y)}%")

    # --- dragging ---
    def _begin(self, gesture, x, y):
        w, h = self.get_width(), self.get_height()
        nearest, best = None, self.GRAB_RADIUS ** 2
        for i, (t, yy) in enumerate(self.points):
            px, py = self._xy(t, yy, w, h)
            d = (px - x) ** 2 + (py - y) ** 2
            if d < best:
                nearest, best = i, d
        self._drag = nearest
        self._start = (x, y)
        if nearest is not None:
            self._move(x, y)

    def _update(self, gesture, dx, dy):
        if self._drag is None:
            return
        self._move(self._start[0] + dx, self._start[1] + dy)

    def _move(self, px, py):
        i = self._drag
        t, y = self._ty(px, py, self.get_width(), self.get_height())
        # Neighbour constraints: temperature rising, duty non-decreasing.
        min_t = self.points[i - 1][0] if i > 0 else 0
        max_t = self.points[i + 1][0] if i < 7 else 100
        min_y = self.points[i - 1][1] if i > 0 else 0
        max_y = self.points[i + 1][1] if i < 7 else 100
        self.points[i] = [
            int(max(min_t, min(max_t, round(t)))),
            int(max(min_y, min(max_y, round(y)))),
        ]
        self.queue_draw()

    def _finish(self):
        # Make the safety rule visible — it is already enforced on the write path.
        for i, (t, y) in enumerate(self.points):
            if t > 70:
                minimum = min(100, -(-int((t - 70) * 1.2)))
                if y < minimum:
                    self.points[i][1] = minimum
        for i in range(1, 8):   # keep monotonicity after the clamp
            if self.points[i][1] < self.points[i - 1][1]:
                self.points[i][1] = self.points[i - 1][1]
        self._drag = None
        self.dirty = True
        self.queue_draw()
        if self.changed:
            self.changed()

    def set_points(self, temp, percent, force=False):
        """Load values from outside. If `dirty` it **does not write** — this
        keeps the periodic refresh from overwriting an unsaved edit."""
        if self.dirty and not force:
            return
        if len(temp) == 8 and len(percent) == 8:
            self.points = [[int(a), int(b)] for a, b in zip(temp, percent)]
            self.dirty = False
            self.queue_draw()

    def temp_string(self):
        return ",".join(str(t) for t, _ in self.points)

    def percent_string(self):
        return ",".join(str(y) for _, y in self.points)


class Window(Adw.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app, title="gu")
        self.set_default_size(560, 780)
        self.data = {}
        self._updating = False   # swallow signals during a programmatic set
        self._running = False    # re-entrancy guard

        self.toast = Adw.ToastOverlay()
        page = Adw.PreferencesPage()
        self.toast.set_child(page)

        toolbar = Adw.ToolbarView()
        header = Adw.HeaderBar()
        refresh_button = Gtk.Button(icon_name="view-refresh-symbolic")
        refresh_button.set_tooltip_text("Refresh")
        refresh_button.connect("clicked", lambda *_: self.refresh())
        header.pack_end(refresh_button)
        toolbar.add_top_bar(header)
        toolbar.set_content(self.toast)
        self.set_content(toolbar)

        page.add(self._group_status())
        page.add(self._group_profile())
        page.add(self._group_display())
        page.add(self._group_gpu())
        page.add(self._group_aura())
        page.add(self._group_fan())
        page.add(self._group_rules())
        page.add(self._group_shortcut())

        self.refresh()
        GLib.timeout_add(REFRESH_MS, self._tick)

    # ------------------------------------------------------------ sections
    def _group_status(self):
        g = Adw.PreferencesGroup(title="Status")
        self.r_source = Adw.ActionRow(title="Power source", subtitle="…")
        self.r_battery = Adw.ActionRow(title="Battery", subtitle="…")
        self.r_thermal = Adw.ActionRow(title="Temperature and fans", subtitle="…")
        self.r_gpu = Adw.ActionRow(title="dGPU", subtitle="…")
        self.r_gpu.set_tooltip_text(
            "No temperature is shown: hwmon has no nvidia sensor, "
            "and an NVML read wakes the card from sleep."
        )
        for r in (self.r_source, self.r_battery, self.r_thermal, self.r_gpu):
            g.add(r)
        return g

    def _group_profile(self):
        g = Adw.PreferencesGroup(
            title="Power profile",
            description="After the write the effect is confirmed with throttle_thermal_policy.",
        )
        self.c_profile = Adw.ComboRow(title="Profile")
        self.c_profile.set_model(
            Gtk.StringList.new([PROFILE_LABELS[p] for p in ("quiet", "balanced", "performance")])
        )
        self.c_profile.connect("notify::selected", self._profile_selected)
        g.add(self.c_profile)
        self.r_profile_detail = Adw.ActionRow(title="Underlying layer", subtitle="…")
        g.add(self.r_profile_detail)
        return g

    def _group_display(self):
        g = Adw.PreferencesGroup(title="Display")
        self.c_hz = Adw.ComboRow(title="Refresh rate")
        self.c_hz.connect("notify::selected", self._hz_selected)
        g.add(self.c_hz)
        self.r_display_detail = Adw.ActionRow(title="Backend", subtitle="…")
        g.add(self.r_display_detail)
        return g

    def _group_gpu(self):
        g = Adw.PreferencesGroup(
            title="Graphics card",
            description="The mode change goes through supergfxd; a log out or a reboot may be required.",
        )
        self.c_gpu = Adw.ComboRow(title="Mode")
        self.c_gpu.connect("notify::selected", self._gpu_selected)
        g.add(self.c_gpu)
        self.r_gpu_detail = Adw.ActionRow(title="Status", subtitle="…")
        g.add(self.r_gpu_detail)
        return g

    def _group_aura(self):
        g = Adw.PreferencesGroup(title="Keyboard backlight")
        self.c_aura = Adw.ComboRow(title="Effect")
        self.c_aura.connect("notify::selected", self._aura_selected)
        g.add(self.c_aura)

        self.r_color1, self.b_color1 = self._color_row("Color", self._color1_selected)
        self.r_color2, self.b_color2 = self._color_row(
            "Second color", self._color2_selected, "Only used by the Breathe and Star effects"
        )
        g.add(self.r_color1)
        g.add(self.r_color2)

        self.c_speed = Adw.ComboRow(title="Speed")
        self.c_speed.set_model(Gtk.StringList.new(["Slow", "Medium", "Fast"]))
        self.c_speed.connect("notify::selected", self._speed_selected)
        g.add(self.c_speed)

        self.c_brightness = Adw.ComboRow(title="Brightness")
        self.c_brightness.set_model(Gtk.StringList.new(["Off", "Low", "Medium", "High"]))
        self.c_brightness.connect("notify::selected", self._brightness_selected)
        g.add(self.c_brightness)
        return g

    def _color_row(self, title, callback, subtitle=None):
        row = Adw.ActionRow(title=title)
        if subtitle:
            row.set_subtitle(subtitle)
        button = Gtk.ColorDialogButton(valign=Gtk.Align.CENTER)
        button.set_dialog(Gtk.ColorDialog(with_alpha=False))
        button.connect("notify::rgba", callback)
        row.add_suffix(button)
        row.set_activatable_widget(button)
        return row, button

    def _group_fan(self):
        g = Adw.PreferencesGroup(
            title="Fan curves",
            description=(
                "Eight points, temperature and duty. Above 70 °C the (T−70)×1.2 "
                "minimum-duty rule is enforced on the write path — even if you "
                "enter a lower value it is pulled to the safe side."
            ),
        )
        self.c_fan_mode = Adw.ComboRow(title="Mode")
        self.c_fan_mode.set_model(
            Gtk.StringList.new(["Automatic — follows the profile", "Manual — independent of the profile"])
        )
        self.c_fan_mode.connect("notify::selected", self._fan_mode_selected)
        g.add(self.c_fan_mode)

        self.r_fan_status = Adw.ActionRow(title="Status", subtitle="…")
        g.add(self.r_fan_status)

        self.fan_widget = {}
        for curve_set in SET_ORDER:
            expander = Adw.ExpanderRow(title=curve_set)
            c_fan = Adw.ComboRow(title="Fan")
            c_fan.set_model(Gtk.StringList.new(["CPU", "GPU"]))
            c_fan.connect("notify::selected", self._fan_selected, curve_set)
            expander.add_row(c_fan)

            graph = CurveGraph(self._fan_graph_changed)
            graph_row = Adw.PreferencesRow(activatable=False, selectable=False)
            graph_box = Gtk.Box(margin_start=6, margin_end=6, margin_top=6, margin_bottom=6)
            graph_box.append(graph)
            graph_row.set_child(graph_box)
            expander.add_row(graph_row)

            hint = Adw.ActionRow(
                title="Drag the points to change them",
                subtitle="The red zone is the safety rule — a point dropped there is pulled up",
            )
            expander.add_row(hint)

            box = Gtk.Box(spacing=8, margin_top=8, margin_bottom=8, halign=Gtk.Align.END)
            b_reset = Gtk.Button(label="Restore default")
            b_reset.connect("clicked", self._fan_reset, curve_set)
            b_save = Gtk.Button(label="Save and apply")
            b_save.add_css_class("suggested-action")
            b_save.connect("clicked", self._fan_save, curve_set)
            box.append(b_reset)
            box.append(b_save)
            button_row = Adw.PreferencesRow(activatable=False, selectable=False)
            button_row.set_child(box)
            expander.add_row(button_row)

            g.add(expander)
            self.fan_widget[curve_set] = {
                "row": expander,
                "fan": c_fan,
                "graph": graph,
            }
        return g

    def _group_rules(self):
        g = Adw.PreferencesGroup(
            title="Automation rules",
            description=(
                "What to do when the power source changes. "
                "The “In Quiet” row applies only while the Quiet profile is active."
            ),
        )
        self.rule_widget = {}
        for source, name in SOURCE_LABELS.items():
            expander = Adw.ExpanderRow(title=name)
            c_hz = Adw.ComboRow(title="Refresh rate")
            c_hz_quiet = Adw.ComboRow(title="Refresh rate in Quiet")
            c_prof = Adw.ComboRow(title="Profile")
            c_prof.set_model(Gtk.StringList.new(PROFILE_OPTION_LABELS))
            c_hz.connect("notify::selected", self._rule_hz_selected, source, "hz")
            c_hz_quiet.connect("notify::selected", self._rule_hz_selected, source, "hz_quiet")
            c_prof.connect("notify::selected", self._rule_profile_selected, source)
            for r in (c_hz, c_hz_quiet, c_prof):
                expander.add_row(r)
            g.add(expander)
            self.rule_widget[source] = {
                "row": expander,
                "hz": c_hz,
                "hz_quiet": c_hz_quiet,
                "profile": c_prof,
                "hz_values": [],
                "hz_quiet_values": [],
            }

        box = Gtk.Box(spacing=8, margin_top=8, halign=Gtk.Align.END)
        b_reset = Gtk.Button(label="Restore defaults")
        b_reset.connect("clicked", self._rule_reset)
        b_forget = Gtk.Button(label="Forget remembered")
        b_forget.set_tooltip_text(
            "Deletes the learned profile preference for every source. "
            "If it learned the wrong thing, clear it here."
        )
        b_forget.connect("clicked", self._forget_remembered)
        box.append(b_forget)
        box.append(b_reset)
        row = Adw.PreferencesRow(activatable=False, selectable=False)
        row.set_child(box)
        g.add(row)
        return g

    def _group_shortcut(self):
        g = Adw.PreferencesGroup(title="Hardware keys")
        self.r_rog = Adw.ActionRow(title="ROG key", subtitle="…")
        self.r_fnf4 = Adw.ActionRow(title="Fn+F4", subtitle="…")
        b = Gtk.Button(label="Install", valign=Gtk.Align.CENTER)
        b.connect("clicked", self._shortcut_install)
        self.b_shortcut = b
        self.r_rog.add_suffix(b)
        g.add(self.r_rog)
        g.add(self.r_fnf4)
        return g

    @staticmethod
    def _set_model(combo, labels):
        """Rebuild the model **only if the contents changed**.

        Calling `set_model` on every refresh dropped the selection to 0 and
        fired `notify::selected` *after* the guard flag was released — which
        produced an endless command → refresh → reset → command loop (the app
        locked up when switching from Static to Breathe).
        """
        m = combo.get_model()
        existing = [m.get_string(i) for i in range(m.get_n_items())] if m else []
        if existing != list(labels):
            combo.set_model(Gtk.StringList.new(list(labels)))
            return True
        return False

    # ------------------------------------------------------------ refresh
    def _tick(self):
        self.refresh()
        return GLib.SOURCE_CONTINUE

    def refresh(self):
        ok, d = gu("json", json_output=True)
        if not ok:
            self.r_source.set_subtitle(f"could not run gu: {d}")
            return
        self.data = d
        self._updating = True
        try:
            self._refresh_status(d)
            self._refresh_profile(d)
            self._refresh_display(d)
            self._refresh_gpu(d)
            self._refresh_aura(d)
            self._refresh_fan(d)
            self._refresh_rules(d)
            self._refresh_shortcut(d)
        finally:
            self._updating = False

    def _refresh_status(self, d):
        g = d["power"]
        watt = g.get("watt")
        extra = "" if g["turbo_allowed"] else "  ·  turbo is meaningless on this source"
        self.r_source.set_subtitle(g["source_label"] + extra)

        p = g["battery"]
        parts = []
        if p.get("percent") is not None:
            parts.append(f"{p['percent']}%")
        if p.get("watt") is not None:
            direction = "supply" if g["ac"] else "discharge"
            parts.append(f"{p['watt']:.1f} W {direction}")
        if p.get("health") is not None:
            parts.append(f"health {p['health']:.0f}%")
        if p.get("charge_limit") is not None:
            parts.append(f"charge limit {p['charge_limit']}%")
        self.r_battery.set_subtitle(" · ".join(parts) or "could not be read")

        t = d["thermal"]
        tp = []
        if t.get("pkg_temp") is not None:
            tp.append(f"{t['pkg_temp']:.0f} °C")
        if t.get("cpu_fan") is not None:
            tp.append(f"CPU {t['cpu_fan']} rpm")
        if t.get("gpu_fan") is not None:
            tp.append(f"GPU {t['gpu_fan']} rpm")
        curve = t.get("custom_curve")
        tp.append(
            "custom curve on" if curve else ("firmware curve" if curve is False else "curve could not be read")
        )
        self.r_thermal.set_subtitle(" · ".join(tp))

        self.r_gpu.set_subtitle(
            f"{d['gpu'].get('dgpu_status') or 'not found'} · no temperature shown"
        )
        _ = watt

    def _refresh_profile(self, d):
        p = d["profile"]
        ordered = ["quiet", "balanced", "performance"]
        if p["active"] in ordered:
            self.c_profile.set_selected(ordered.index(p["active"]))
        parts = [f"ttp={p['ttp']}", f"EPP {p.get('epp') or '-'}", f"ppd {p.get('ppd') or '-'}"]
        if p.get("sysfs") and p.get("sysfs") != p.get("active"):
            parts.append("⚠ asus-wmi drift")
        self.r_profile_detail.set_subtitle(" · ".join(parts))

    def _refresh_display(self, d):
        e = d["display"]
        if not e.get("present"):
            self.c_hz.set_sensitive(False)
            self.r_display_detail.set_subtitle("no backend found")
            return
        modes = e.get("modes") or []
        self.hz_values = [k["mhz"] for k in modes]
        self._set_model(self.c_hz, [f"{k['hz']:.3f} Hz" for k in modes])
        current = e.get("current_mhz")
        if current in self.hz_values:
            self.c_hz.set_selected(self.hz_values.index(current))
        verified = "verified" if e.get("verified") else "BLIND — not live-tested"
        vrr = "  ·  VRR on" if e.get("vrr") else ""
        self.r_display_detail.set_subtitle(f"{e.get('backend')} ({verified}){vrr}")

    def _refresh_gpu(self, d):
        g = d.get("gpu") or {}
        if not g.get("supergfxd"):
            self.c_gpu.set_sensitive(False)
            self.r_gpu_detail.set_subtitle("supergfxd is not running — the mode cannot be changed")
            return
        self.gpu_values = [m["name"] for m in (g.get("supported") or [])]
        labels = [
            m["label"] + ("  ⚠" if m.get("risky") else "")
            for m in (g.get("supported") or [])
        ]
        self._set_model(self.c_gpu, labels)
        if g.get("mode") in self.gpu_values:
            self.c_gpu.set_selected(self.gpu_values.index(g["mode"]))
        self.c_gpu.set_subtitle(g.get("description") or "")

        parts = [f"dGPU {g.get('dgpu_status') or '?'}"]
        if g.get("pending"):
            parts.append(f"⏳ pending: {g['pending']} — {g.get('pending_action') or ''}")
        if g.get("version"):
            parts.append(f"supergfxd {g['version']}")
        self.r_gpu_detail.set_subtitle(" · ".join(parts))

    def _gpu_selected(self, row, _p):
        if self._updating:
            return
        i = row.get_selected()
        values = getattr(self, "gpu_values", [])
        if not (0 <= i < len(values)):
            return
        new_mode = values[i]
        if new_mode == (self.data.get("gpu") or {}).get("mode"):
            return
        risky = next(
            (m.get("risky") for m in ((self.data.get("gpu") or {}).get("supported") or [])
             if m["name"] == new_mode), False
        )
        if risky:
            self._gpu_confirm(new_mode, ["--confirm"])
            return
        if new_mode == "integrated":
            # supergfxd waits 30 s for a log out when switching to Integrated;
            # if the user does not know that, the app looks "frozen" (measured).
            self._gpu_confirm(
                new_mode, [],
                title="Switch to Integrated mode?",
                body=(
                    "The dGPU will be shut down completely. supergfxd waits 30 "
                    "seconds for you to log out; if you do not, it reverts the change.\n\n"
                    "After you confirm, log out and back in."
                ),
                button="Switch and log out",
                destructive=False,
            )
            return
        self._run("gpu", new_mode)

    def _gpu_confirm(self, mode, extra, title=None, body=None, button=None, destructive=True):
        d = Adw.AlertDialog(
            heading=title or "Switch to MUX mode?",
            body=body or (
                "MUX was tried on this machine and the screen stayed dark. Recovery "
                "may be hard because it needs a screen. A reboot is required."
            ),
        )
        d.add_response("cancel", "Cancel")
        d.add_response("continue", button or "Switch anyway")
        if destructive:
            d.set_response_appearance("continue", Adw.ResponseAppearance.DESTRUCTIVE)
        d.set_default_response("cancel")
        d.connect(
            "response",
            lambda _d, r: self._run("gpu", mode, *extra) if r == "continue" else self.refresh(),
        )
        d.present(self)

    def _refresh_aura(self, d):
        a = d["aura"]
        if not a.get("present"):
            self.c_aura.set_sensitive(False)
            self.c_aura.set_subtitle("no asusd Aura object")
            return
        modes = a.get("modes") or []
        self.aura_values = [m["num"] for m in modes]
        self._set_model(self.c_aura, [m["name"] for m in modes])
        if a.get("mode") in self.aura_values:
            self.c_aura.set_selected(self.aura_values.index(a["mode"]))

        for button, key in ((self.b_color1, "color1"), (self.b_color2, "color2")):
            h = a.get(key)
            if h:
                rgba = Gdk.RGBA()
                if rgba.parse("#" + h):
                    button.set_rgba(rgba)

        # Disable controls that are irrelevant for the effect — grey them out
        # instead of hiding them so the user can see why they are unavailable.
        two_color = bool(a.get("two_color"))
        self.r_color2.set_sensitive(two_color)
        self.r_color2.set_subtitle(
            "" if two_color else "This effect is single-color — unused"
        )
        uses_speed = bool(a.get("uses_speed"))
        self.c_speed.set_sensitive(uses_speed)
        speeds = a.get("speeds") or ["Low", "Med", "High"]
        if a.get("speed") in speeds:
            self.c_speed.set_selected(speeds.index(a["speed"]))
        self.aura_speeds = speeds

        p = a.get("brightness")
        if p is not None and 0 <= p <= 3:
            self.c_brightness.set_selected(p)

    def _hz_options(self, allow_none=False):
        """Hz choices for the rule drop-downs: (label, value) pairs."""
        options = [("Max (do not change)", "max"), ("Leave", "leave")]
        if allow_none:
            options.insert(1, ("None — use the normal rate", "none"))
        for k in (self.data.get("display", {}).get("modes") or []):
            options.append((f"{k['hz']:.0f} Hz", str(k["mhz"])))
        return options

    def _refresh_fan(self, d):
        f = d.get("fan") or {}
        self.c_fan_mode.set_selected(1 if f.get("manual") else 0)

        if not f.get("gud_enabled"):
            self.r_fan_status.set_subtitle(
                "gud fan management is OFF — sudo touch /etc/gu/fan-curve"
            )
        else:
            enabled = f.get("cpu_enabled")
            self.r_fan_status.set_subtitle(
                "active set: %s · custom curve %s"
                % (
                    (f.get("sets", {}).get(f.get("active_set"), {}) or {}).get("name", "?"),
                    "on" if enabled else ("off" if enabled is False else "?"),
                )
            )

        for curve_set, w in self.fan_widget.items():
            k = (f.get("sets") or {}).get(curve_set) or {}
            w["row"].set_title(k.get("name", curve_set))
            active = curve_set == f.get("active_set")
            subtitle = "◀ applied right now" if active else ""
            if w["graph"].dirty:
                subtitle = ("● unsaved" + ("  ·  " + subtitle if subtitle else ""))
            w["row"].set_subtitle(subtitle)
            fan_name = "cpu" if w["fan"].get_selected() == 0 else "gpu"
            e = (k.get("fans") or {}).get(fan_name) or {}
            # Do not overwrite during a drag OR while there is an unsaved change.
            w["graph"].set_points(e.get("temp") or [], e.get("percent") or [])

    def _fan_mode_selected(self, row, _p):
        if self._updating:
            return
        wanted = row.get_selected() == 1
        if wanted == ((self.data.get("fan") or {}).get("manual")):
            return
        self._run("fan", "mode", "manual" if wanted else "auto", root=True)

    def _fan_selected(self, _row, _p, curve_set):
        if self._updating:
            return
        # Another fan's curve is about to load — the unsaved edit ends here.
        self.fan_widget[curve_set]["graph"].dirty = False
        self.refresh()

    def _fan_graph_changed(self):
        """The drag ended — refresh the subtitle right away so '● unsaved' shows."""
        for curve_set, w in self.fan_widget.items():
            if w["graph"].dirty and "unsaved" not in (w["row"].get_subtitle() or ""):
                existing = w["row"].get_subtitle() or ""
                w["row"].set_subtitle("● unsaved" + ("  ·  " + existing if existing else ""))

    def _fan_save(self, _b, curve_set):
        w = self.fan_widget[curve_set]
        fan_name = "cpu" if w["fan"].get_selected() == 0 else "gpu"
        temp = w["graph"].temp_string()
        percent = w["graph"].percent_string()
        def done(ok):
            if ok:
                w["graph"].dirty = False   # saved, the file may win again
        self._run("fan", curve_set, fan_name, temp, percent, root=True, on_done=done)

    def _fan_reset(self, _b, curve_set):
        w = self.fan_widget[curve_set]
        fan_name = "cpu" if w["fan"].get_selected() == 0 else "gpu"
        w["graph"].dirty = False
        self._run("fan", "reset", curve_set, fan_name, root=True)

    def _refresh_rules(self, d):
        rules = d["rules"]["sources"]
        for source, w in self.rule_widget.items():
            r = rules.get(source)
            if not r:
                continue

            for field, allow_none in (("hz", False), ("hz_quiet", True)):
                options = self._hz_options(allow_none)
                w[f"{field}_values"] = [v for _, v in options]
                self._set_model(w[field], [e for e, _ in options])
                value = r.get(field) or ("none" if allow_none else "max")
                if value in w[f"{field}_values"]:
                    w[field].set_selected(w[f"{field}_values"].index(value))

            if r["profile"] in PROFILE_OPTIONS:
                w["profile"].set_selected(PROFILE_OPTIONS.index(r["profile"]))

            summary = [r["hz_label"]]
            if r.get("hz_quiet_label"):
                summary.append(f"in quiet {r['hz_quiet_label']}")
            if r["profile"] == "remember":
                h = r.get("remembered")
                summary.append(f"remember ({PROFILE_LABELS.get(h, 'none yet')})")
            elif r["profile"] != "leave":
                summary.append(PROFILE_LABELS.get(r["profile"], r["profile"]))
            current = " ◀ now" if source == d["power"]["source"] else ""
            w["row"].set_subtitle(" · ".join(summary) + current)

    def _refresh_shortcut(self, d):
        k = d["shortcut"]
        if not k.get("present"):
            self.r_rog.set_subtitle("no backend found")
            self.b_shortcut.set_sensitive(False)
            return

        def text(x):
            return {
                "ours": "bound",
                "foreign": f"held by: {x.get('name', '?')}",
                "unbound": "not bound",
            }.get(x.get("status"), "?")

        self.r_rog.set_subtitle(f"profile cycle — {text(k['rog'])}")
        self.r_fnf4.set_subtitle(f"Aura cycle — {text(k['fnf4'])}")
        all_ours = k["rog"].get("status") == "ours" and k["fnf4"].get("status") == "ours"
        self.b_shortcut.set_label("Uninstall" if all_ours else "Install")

    # ------------------------------------------------------------ actions
    def _toast(self, text):
        self.toast.add_toast(Adw.Toast(title=text, timeout=3))

    def _run(self, *args, root=False, on_done=None):
        """Run the command **asynchronously** — the GTK main thread is never blocked.

        The first version was a synchronous `subprocess.run` and the app froze on
        `gu gpu integrated`: supergfxd waits **30 seconds** for the user to log
        out before switching to Integrated. The window stayed dead that whole time.
        """
        if getattr(self, "_running", False):
            return
        self._running = True
        path = shutil.which("gu") or "gu"
        argv = (["pkexec", path] if root else [path]) + [str(a) for a in args]
        try:
            process = Gio.Subprocess.new(
                argv, Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_PIPE
            )
        except GLib.Error as e:
            self._running = False
            self._toast(str(e))
            return
        self._busy(True)
        process.communicate_utf8_async(None, None, self._run_finished, on_done)

    def _run_finished(self, process, result, on_done):
        self._running = False
        self._busy(False)
        try:
            _ok, output, error = process.communicate_utf8_finish(result)
            ok = process.get_successful()
            text = (output or "").strip() or (error or "").strip()
        except GLib.Error as e:
            ok, text = False, str(e)
        self._toast(
            text.splitlines()[0] if text else ("OK" if ok else "Failed")
        )
        if on_done:
            on_done(ok)
        self.refresh()

    def _busy(self, on):
        """Change the cursor during a long command — so the window is not taken for frozen."""
        self.set_cursor(Gdk.Cursor.new_from_name("progress" if on else "default", None))

    def _profile_selected(self, row, _p):
        if self._updating:
            return
        new_profile = ["quiet", "balanced", "performance"][row.get_selected()]
        if new_profile == (self.data.get("profile", {}) or {}).get("active"):
            return          # already there — do not emit a command
        self._run("profile", new_profile)

    def _hz_selected(self, row, _p):
        if self._updating:
            return
        i = row.get_selected()
        if 0 <= i < len(getattr(self, "hz_values", [])):
            new_value = self.hz_values[i]
            if new_value == (self.data.get("display", {}) or {}).get("current_mhz"):
                return      # already at that rate
            self._run("display", str(new_value / 1000.0))

    def _aura_selected(self, row, _p):
        if self._updating:
            return
        i = row.get_selected()
        if 0 <= i < len(getattr(self, "aura_values", [])):
            new_value = self.aura_values[i]
            if new_value == (self.data.get("aura", {}) or {}).get("mode"):
                return      # already on that effect
            self._run("aura", str(new_value))

    @staticmethod
    def _rgba_hex(rgba):
        return "%02x%02x%02x" % (
            round(rgba.red * 255), round(rgba.green * 255), round(rgba.blue * 255)
        )

    def _color1_selected(self, button, _p):
        if self._updating:
            return
        new_value = self._rgba_hex(button.get_rgba())
        if new_value == (self.data.get("aura", {}) or {}).get("color1"):
            return
        self._run("aura", "color", new_value)

    def _color2_selected(self, button, _p):
        if self._updating:
            return
        new_value = self._rgba_hex(button.get_rgba())
        if new_value == (self.data.get("aura", {}) or {}).get("color2"):
            return
        current = (self.data.get("aura", {}) or {}).get("color1") or "000000"
        self._run("aura", "color", current, new_value)

    def _speed_selected(self, row, _p):
        if self._updating:
            return
        speeds = getattr(self, "aura_speeds", ["Low", "Med", "High"])
        i = row.get_selected()
        if 0 <= i < len(speeds) and speeds[i] != (self.data.get("aura", {}) or {}).get("speed"):
            self._run("aura", "speed", speeds[i])

    def _brightness_selected(self, row, _p):
        if self._updating:
            return
        if row.get_selected() == (self.data.get("aura", {}) or {}).get("brightness"):
            return
        self._run("aura", "brightness", str(row.get_selected()))

    def _rule_hz_selected(self, row, _p, source, field):
        if self._updating:
            return
        w = self.rule_widget[source]
        values = w[f"{field}_values"]
        i = row.get_selected()
        if not (0 <= i < len(values)):
            return
        existing = ((self.data.get("rules", {}) or {}).get("sources", {}) or {}).get(source, {})
        if values[i] == (existing.get(field) or ("none" if field == "hz_quiet" else None)):
            return
        self._run("rule", f"{source}.{field}={values[i]}")

    def _rule_profile_selected(self, row, _p, source):
        if self._updating:
            return
        i = row.get_selected()
        if not (0 <= i < len(PROFILE_OPTIONS)):
            return
        existing = ((self.data.get("rules", {}) or {}).get("sources", {}) or {}).get(source, {})
        if PROFILE_OPTIONS[i] == existing.get("profile"):
            return
        self._run("rule", f"{source}.profile={PROFILE_OPTIONS[i]}")

    def _rule_reset(self, _b):
        self._run("rule", "--reset")

    def _forget_remembered(self, _b):
        path = GLib.build_filenamev([GLib.get_user_config_dir(), "gu", "remembered"])
        try:
            Gio.File.new_for_path(path).delete(None)
            self._toast("Remembered profiles deleted")
        except GLib.Error as e:
            self._toast("Could not delete" if "No such file" not in e.message else "Already empty")
        self.refresh()

    def _shortcut_install(self, _b):
        self._run("shortcut", "uninstall" if self.b_shortcut.get_label() == "Uninstall" else "install")


class Application(Adw.Application):
    def __init__(self):
        super().__init__(application_id=APP_ID, flags=Gio.ApplicationFlags.DEFAULT_FLAGS)

    def do_activate(self):
        (self.props.active_window or Window(self)).present()


if __name__ == "__main__":
    sys.exit(Application().run(sys.argv))
