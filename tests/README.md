# `tests/` — measurement harness

There are two kinds of file here:

- **`f1`–`f5`** — the five measurements of **Phase -1**, `00-STRATEGY.md` §10. They run in
  order, and all of them append their result to `research/20-phase-minus-1-measurements.md`.
- **`p1`–`p6`, `gu-*`, `rapl-*`** — protocol scripts lifted verbatim from
  `research/08-measurement-harness.md`. They will be used in Phase 4 and Phase 6; not needed for Phase -1.

None of them needs an external dependency: `gcc`, `python3` (stdlib), `coreutils`.

---

## Phase -1 — run order

| # | script | root | duration | risk | what it settles |
|---|---|---|---|---|---|
| 1 | `f1-debugfs.sh` | yes | 10 s | **none** (read-only) | the §2 scope sentence + how big Phase 6 is |
| 2 | `f2-aura-ledmodes.sh` | yes | 1 min | low, reversible | Phase 3: two hours or two weeks |
| 5 | `f5-charge-limit.sh` | yes | 30 s | **none** (the old value is written back) | slider or three buttons in Phase 5 |
| 3 | `f3-turbostat-baseline.sh` | yes | 4 min | low (60 s of CPU load) | Phase 6's right to say `Applied` |
| 4 | `f4-fan-curve.sh` | yes | 5 min | low — the curve is **aggressive**, it increases cooling | the entire foundation of Phase 4 |

```bash
cd ~/Projeler/gu606ax/tests
sudo ./f1-debugfs.sh
```

```bash
sudo ./f2-aura-ledmodes.sh
```

```bash
sudo ./f5-charge-limit.sh
```

```bash
sudo ./f3-turbostat-baseline.sh --persistent
```

```bash
sudo ./f4-fan-curve.sh
```

Once all five have finished, `research/20-phase-minus-1-measurements.md` meets the
Phase -1 exit criterion: **all five questions dated, each one answered yes/no/unknown.**

---

## Design rules (all from `00-STRATEGY.md` §8.2)

1. **Nodes are resolved by `name`** — `find_hwmon`, `find_pp`. No script hard-codes
   an index like `hwmon7`; indexes swap places within the same session.
2. **Every measurement record carries its preconditions** — adapter power, profile, EPP,
   dGPU `runtime_status`, package temperature, load. `preconditions` does this.
   The reason: the machine can look like it is on "AC" while it is actually on a 60 W
   USB-C PD supply, and a 110 W PL test on that adapter is meaningless.
3. **Rollback is mandatory.** `f4` saves the original 16 curve values plus `pwm1_enable`
   up front and writes them back unchanged at the end; a `trap` also restores them on Ctrl-C.
   `f5` writes the old threshold back. `f2` has a `--revert` option.
4. **Abort condition.** `f4` cuts the test short and rolls back if the package temperature goes above 90 °C.
5. **Fan speed is read from `acpi_fan`**, not from `asus` — a 100× resolution difference
   (`asus = floor(acpi/100)·100`), noise floor 6.7 RPM versus ≥28.9 RPM.
6. **The duty lattice is `ceil(percent × 255 / 100)`** — on a round trip `floor` shifts
   95 of the 101 values down, and that is exactly why "the curve walks down".

## Why `f4` is thermally safe

The curve that gets written is **aggressive** (duty 30%→100%), i.e. the fan spins
earlier and faster — cooling does not go down, it goes up. No load is generated; because
the first point of the curve (`temp 0`) applies at idle as well, the difference is
visible without any load. The dangerous direction (**lowering** the curve) is never attempted.

## Known limitation

`f4` runs a single A/B/A round. Phase 4's exit criterion asks for **the median of 3
repetitions**. For Phase -1 this script fixes the **direction**; it is not Phase 4's acceptance test.
