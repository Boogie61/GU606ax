# GU606AX control application — strategy

**Machine:** ASUS ROG Zephyrus G16 GU606AX · CachyOS · GNOME/Wayland · fish
**Measurement base:** `~/Masaüstü/GU606AX/GU606AX-UYGULAMA/` — every hardware claim in
this document is sitting there, measured. **Do not copy the facts here; reference
them there.** If the two disagree, the measurement wins.

Decision date: 2026-07-31.

---

## 0. Goal and non-goal

**Goal:** a single owner that uses every lever the kernel opens up, correctly,
without conflicts, and verified.

**Non-goal:** G-Helper parity. The unrestricted DEVS/DSTS call available on Windows
has no Linux equivalent; 25 of G-Helper's 63 device IDs are real on this BIOS but
unreachable from userspace (`FanHysteresis`, `CORES_*`, `GPU_POWER`).
Those can only be opened up by an out-of-tree module or an upstream patch — out of scope.

---

## 1. Main thesis: ownership

Today there are five things writing to the same nodes:

```
asusd · power-profiles-daemon · supergfxd · asus-ppd-izle · asus-profil-oto(udev)
```

Most of the documented pitfalls (2, 3b, 7) are symptoms of a single root cause: **there
is no owner, the last writer wins, and who the last writer was is asynchronous.**

Three measured facts determine the architecture all by themselves:

| Measured fact | Design it forces |
|---|---|
| Quiet only from sysfs; EPP and RAPL absent from asusd; Aura only through hidraw | root privilege is required anyway → **our own privileged process** |
| ppd `HoldProfile` only lives on a long-lived D-Bus connection | a **daemon that stays in the background** is required, a one-shot CLI is not enough |
| "the write stuck, then it got corrupted" (pitfall 3b) | write-and-forget is banned → **read back + re-assert** loop |

### Figure

```
  GUI (Python/GTK4) ─┐
  gu (CLI)          ─┼─→ D-Bus + polkit ─→ gud (system daemon, root)
  automation rules  ─┘                        ├─ sysfs / hwmon   (resolve by name)
                                              ├─ hidraw          (Aura)
                                              └─ watch ppd/asusd + HoldProfile
```

Every decision, verification and watch duty lives in `gud`. The GUI is a thin client — the
profile stays correct even while it is closed. `asus-profil-oto`'s job today moves inside the daemon.

---

## 2. Stack

| layer | choice | reason |
|---|---|---|
| core + daemon | **Rust** (`gu-core`, `gud`) | hidraw/ioctl, timing, single-binary distribution; the `rog-aura` crate is a direct reference for Phase 4 |
| D-Bus | `zbus` | server on the daemon side, code generation on the client side |
| CLI | **Rust** (`gu`) | works without the daemon in Phase 0 as well |
| GUI | **Python + PyGObject** (GTK4 + libadwaita) | both already installed, fast iteration; the D-Bus boundary already separates the two languages |

Python rather than GJS: the ecosystem is wider, `dbus-python` is installed, and the
helper scripts outside the GUI stay in the same language.

---

## 3. Repository layout

```
~/Projeler/gu606ax/            (git, branch: ana)
  00-STRATEGY.md               this document
  Cargo.toml                   workspace
  crates/
    gu-core/                   node resolution, write-verify, hwmon, battery, hidraw
    gu-cli/                    `gu` — the only output of Phase 0
    gud/                       system daemon + D-Bus interface
  gui/                         Python + PyGObject            (Phase 2)
  paket/                       systemd unit, polkit policy, udev rules
  tests/                       hardware-facts regression suite
```

The documents stay under `~/Masaüstü/GU606AX/`; they are not moved here.

---

## 4. The core contract — `gu-core`

On this machine a write has four distinct outcomes. The type system must not ignore that:

```rust
enum Outcome {
    Applied,                       // written, read back, EFFECT verified
    WrittenNoEffect,               // the value stuck but there is no effect (gpu_mux_mode, RAPL)
    Rejected(i32),                 // errno — ENOTSUP 95, ENODEV 19
    Reverted { culprit: String },  // written, then somebody else overwrote it (pitfall 3b)
}
```

`Reverted` is this project's distinguishing part: after every write the node is read
again at +250 ms and at +2 s; if it changed, **who overwrote it** is reported.
`asus-profil-oto` ran wrong for months because it logged its intent, not the read-back.

Four invariants (from the documents; the code has to obey them too):

1. Resolve the node by `name` on every access — `platform-profile-N` and `hwmonN` swap
   places within the same session. **Indexes are never cached.**
2. ppd/asusd writes first, you write afterwards.
3. EPP is applied **independently** of the profile — if one blows up, the other still goes through.
4. Verify the **effect**, not the value (for the profile: `throttle_thermal_policy` 0/1/2).

In addition: the fan duty is snapped onto the `floor(percent × 255 / 100)` lattice before
writing; AC state is filtered by `type=Mains` (USB-C sources also report `online=1`);
the GPU probe does not use `nvidia-smi`, the PCI address is scanned by vendor `0x10de`.

---

## 5. D-Bus interface (Phase 1 draft)

The name is `org.gu606ax.Gud` (system bus, `/org/gu606ax/Gud`) — it changes if a domain gets registered.

```
org.gu606ax.Platform
  property  Profile            s   quiet|balanced|performance   writable
  property  Epp                s                                writable
  property  EffectiveProfile   s   confirmed from ttp, read-only
  property  AcOnline           b
  property  Ownership          a{ss}  area → owner (profile=gud, gpu=supergfxd)
  method    Apply(s profile) → (s outcome, s detail)
  signal    StateChanged(a{sv})

org.gu606ax.Telemetry     (Phase 2)   property Sensors a{sd}
org.gu606ax.FanCurve      (Phase 3)
org.gu606ax.Aura          (Phase 4)
```

The `Ownership` property is the visible face of the gradual takeover: who manages which
area can be queried at any moment. `gud` **does not write** to an area it has not taken over.

---

## 6. Phase plan

Every phase has an exit criterion. No phase begins before the previous criterion is met.

### Phase 0 — core + the `gu` CLI (no GUI, no daemon)
`gu status`, `gu profile quiet|balanced|performance`, `gu epp <value>`, `gu battery`.
The `Outcome` enum works in full — `Reverted` included.
**Exit criterion:** the output of `gu status` matches `durum.sh` exactly; `gu profile
quiet` confirmed with `ttp=2` both on battery and on AC; zero wrong-node writes across
100 consecutive profile changes (the index-confusion test).
**Retired:** `profil.fish`, `durum.sh`.

### Phase 1 — the `gud` daemon + polkit + AC/DC automation
Listens to ppd, locks against the GNOME button with `HoldProfile`, applies EPP
independently, re-asserts periodically against pitfall 3b.
`After=dbus.service` — `After=power-profiles-daemon.service` is **not** written (the
ordering cycle silently deletes the service).
**Takeover:** `asus-ppd-izle` + `asus-profil-oto` + the udev rule are removed, and
`platform_profile_linked_epp: false` is set.
**Exit criterion:** `systemctl is-active` green **after a reboot**; 10/10 on the
plug/unplug test; the GNOME power-mode button cannot break the setting.

### Phase 2 — telemetry + GUI
Temperature/RPM from hwmon, watts via `current_now × voltage_now / 1e12`, battery health
as `charge_full / charge_full_design`. Panel + tray indicator.
**Rule:** every value shown on screen must have been read back, not intended.
**Exit criterion:** the dGPU temperature is displayed as **absent** (not invented);
zero telemetry expected from asusd.

### Phase 3 — fan curve editor
The lattice + the minimum-duty safety rule above 70 °C (`(temp − 70) × 1.2` %).
**Exit criterion:** zero drift when the same curve is written and read back 10 times
(the curve-walking-down test).

### Phase 4 — Aura / hidraw
The only genuine reverse-engineering job. `/dev/hidraw3`, `0b05:19b6` (ITE 8910),
permissions root → opened up to `gud` with a udev rule. References: `rog-aura`, the
OpenRGB ASUS ITE driver, `rogauracore`. asusd's `DirectAddressingRaw` path is **dead**
(tested: it returns no error but the LEDs do not change) — hidraw is the only option.
**Takeover:** asusd's Aura side is switched off (its config overwrites ours).

### Phase 5 — GPU modes
The riskiest, therefore last. `supergfxd` is not touched until Phase 4 is finished.

---

## 7. Regression: the hardware-facts test suite

`durum.sh` is turned into assertions. Every measured fact in `01-donanim-gercekleri.md`
becomes a test:

- `quiet` is **absent** from the aggregate ACPI node and **present** on the `asus-wmi` node
- `ppt_pl1_spl` and its siblings return **ENODEV**
- there is **no** dGPU temperature sensor
- writing `gpu_mux_mode` has **no effect**
- `ACAD` is `type=Mains`, not `ucsi-source-psy-*`

When a kernel/asusctl update breaks an assumption, it is the **test** that fails, not the
application. Run on every boot and after every update.

---

## 8. Open ends

- The D-Bus namespace (`org.gu606ax` is provisional).
- The Aura HID packet format — all of Phase 4 hangs on it, its duration cannot be estimated.
- `gud`'s re-assert period: a fixed interval, or only on an inotify event?
  To be settled by measurement in Phase 1.
