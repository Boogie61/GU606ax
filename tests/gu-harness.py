#!/usr/bin/env python3
# gu-harness.py — GU606AX power/thermal lever EFFECT measurement engine
# Dependencies: Python stdlib only.
# Usage examples at the bottom (--help).
import argparse, glob, json, os, statistics as st, subprocess, sys, time, signal

# ------------------------------------------------------------ node resolution
def hwmon(name):
    """Resolve the hwmon node BY NAME. The index is NEVER cached."""
    for d in sorted(glob.glob('/sys/class/hwmon/hwmon*')):
        try:
            if open(d + '/name').read().strip() == name:
                return d
        except OSError:
            pass
    return None

def thermal_zone(t):
    for d in sorted(glob.glob('/sys/class/thermal/thermal_zone*')):
        try:
            if open(d + '/type').read().strip() == t:
                return d
        except OSError:
            pass
    return None

def cooling_device(t):
    for d in sorted(glob.glob('/sys/class/thermal/cooling_device*')):
        try:
            if open(d + '/type').read().strip() == t:
                return d
        except OSError:
            pass
    return None

def platform_profile_node(name):
    for d in sorted(glob.glob('/sys/class/platform-profile/platform-profile-*')):
        try:
            if open(d + '/name').read().strip() == name:
                return d
        except OSError:
            pass
    return None

def powercap_zone(ctrl, zname):
    """ctrl: 'intel-rapl' | 'intel-rapl-mmio' ; zname: 'package-0' | 'dram' ..."""
    for d in sorted(glob.glob('/sys/class/powercap/%s:*' % ctrl)):
        try:
            if open(d + '/name').read().strip() == zname:
                return d
        except OSError:
            pass
    return None

def constraint_index(zone, cname):
    """Resolve the constraint index BY NAME — 0/1/2 is NEVER hardcoded."""
    for i in range(8):
        p = '%s/constraint_%d_name' % (zone, i)
        try:
            if open(p).read().strip() == cname:
                return i
        except OSError:
            continue
    return None

# ------------------------------------------------------------------- readers
class Signal:
    def __init__(self, name, path, scale=1.0, unit=''):
        self.name, self.path, self.scale, self.unit = name, path, scale, unit
        self.fd = None
        try:
            self.fd = os.open(path, os.O_RDONLY)
        except OSError as e:
            print('  ! could not open %-16s %s (%s)' % (name, path, e), file=sys.stderr)
    def read(self):
        if self.fd is None:
            return None
        try:
            os.lseek(self.fd, 0, 0)
            return int(os.read(self.fd, 64).decode().split()[0]) * self.scale
        except Exception:
            return None

def signal_set(request):
    """request: set of keys. Silently skips the ones that do not exist."""
    A, F, C = hwmon('asus'), hwmon('acpi_fan'), hwmon('coretemp')
    tz5, tz7 = thermal_zone('TCPU'), thermal_zone('x86_pkg_temp')
    all_signals = {}
    if F: all_signals['acpi_fan1']  = Signal('acpi_fan1', F + '/fan1_input', 1, 'RPM')
    if A: all_signals['asus_fan1']  = Signal('asus_fan1', A + '/fan1_input', 1, 'RPM')
    if A: all_signals['asus_fan2']  = Signal('asus_fan2', A + '/fan2_input', 1, 'RPM')
    if C: all_signals['pkg_temp']   = Signal('pkg_temp',  C + '/temp1_input', 1e-3, 'C')
    if tz5: all_signals['tcpu']     = Signal('tcpu', tz5 + '/temp', 1e-3, 'C')
    if tz7: all_signals['x86pkg']   = Signal('x86pkg', tz7 + '/temp', 1e-3, 'C')
    all_signals['bat_cur']  = Signal('bat_cur',  '/sys/class/power_supply/BAT1/current_now', 1e-6, 'A')
    all_signals['bat_volt'] = Signal('bat_volt', '/sys/class/power_supply/BAT1/voltage_now', 1e-6, 'V')
    for i in range(os.cpu_count()):
        p = '/sys/devices/system/cpu/cpufreq/policy%d/scaling_cur_freq' % i
        if os.path.exists(p):
            all_signals['f%d' % i] = Signal('f%d' % i, p, 1e-3, 'MHz')
    thr = '/sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_count'
    if os.path.exists(thr):
        all_signals['throttle_cnt'] = Signal('throttle_cnt', thr, 1, 'count')
    return {k: v for k, v in all_signals.items() if (not request or k in request or k.startswith('f'))}

def mean_mhz(rec, n):
    v = [rec['f%d' % i] for i in range(n) if rec.get('f%d' % i) is not None]
    return st.mean(v) if v else None

# -------------------------------------------------------------------- safety
class Abort(Exception):
    pass

def safety_check(rec, ceiling_c):
    t = rec.get('pkg_temp')
    if t is not None and t > ceiling_c:
        raise Abort('package temperature %.1f C > %.1f C' % (t, ceiling_c))

# ---------------------------------------------------------------------- load
class Load:
    def __init__(self, exe, nthread, duration, pin=None):
        self.exe, self.nthread, self.duration, self.pin = exe, nthread, duration, pin
        self.p = None
    def start(self):
        if not self.exe:
            return
        argv = [self.exe, str(self.nthread), str(int(self.duration) + 10)]
        if self.pin is not None:
            argv.append(str(self.pin))
        self.p = subprocess.Popen(argv, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL, start_new_session=True)
    def stop(self):
        if self.p:
            try:
                os.killpg(os.getpgid(self.p.pid), signal.SIGKILL)
            except Exception:
                pass
            try:
                self.p.wait(timeout=5)
            except Exception:
                pass
            self.p = None

# --------------------------------------------------------------- phase runner
def run_phase(name, duration, sig, hz, ceiling_c, load=None, warmup=0.0):
    """A single phase. The first `warmup` seconds are discarded as WARM-UP (excluded from statistics)."""
    if load: load.start()
    rows, t0, n = [], time.monotonic(), 0
    try:
        while time.monotonic() - t0 < duration:
            t = time.monotonic() - t0
            rec = {'t': round(t, 3), 'phase': name, 'warmup': t < warmup}
            for k, s in sig.items():
                rec[k] = s.read()
            safety_check(rec, ceiling_c)
            rows.append(rec)
            n += 1
            sleep_s = t0 + n / hz - time.monotonic()
            if sleep_s > 0: time.sleep(sleep_s)
    finally:
        if load: load.stop()
    return rows

# ---------------------------------------------------------------- statistics
def metric(rows, phase, key, ncpu):
    v = []
    for r in rows:
        if r['phase'] != phase or r['warmup']:
            continue
        if key == 'mean_mhz':
            x = mean_mhz(r, ncpu)
        elif key == 'bat_w':
            c, u = r.get('bat_cur'), r.get('bat_volt')
            x = c * u if (c is not None and u is not None) else None
        else:
            x = r.get(key)
        if x is not None:
            v.append(x)
    return v

def decide(rows, key, threshold, ncpu):
    """A/B/A: A_ref = (A1+A2)/2, delta = B - A_ref."""
    a1 = metric(rows, 'A1', key, ncpu)
    b  = metric(rows, 'B',  key, ncpu)
    a2 = metric(rows, 'A2', key, ncpu)
    if not (a1 and b and a2):
        return None
    A = (st.mean(a1) + st.mean(a2)) / 2.0
    B = st.mean(b)
    delta = B - A
    return {
        'metric': key, 'A1': st.mean(a1), 'A2': st.mean(a2), 'A_ref': A, 'B': B,
        'delta': delta, 'threshold': threshold,
        'A1_sd': st.pstdev(a1) if len(a1) > 1 else 0.0,
        'A2_sd': st.pstdev(a2) if len(a2) > 1 else 0.0,
        'B_sd':  st.pstdev(b)  if len(b)  > 1 else 0.0,
        'n': (len(a1), len(b), len(a2)),
        'result': 'Applied' if abs(delta) > threshold else 'WrittenNoEffect',
    }

# -------------------------------------------------------------- preconditions
def preconditions():
    d = {}
    try:
        d['loadavg'] = float(open('/proc/loadavg').read().split()[0])
    except Exception:
        d['loadavg'] = None
    d['ac_mains'] = None
    for p in glob.glob('/sys/class/power_supply/*'):
        try:
            if open(p + '/type').read().strip() == 'Mains':
                d['ac_mains'] = int(open(p + '/online').read())
        except OSError:
            pass
    # USB-C PD source -> adapter ceiling
    d['adapter_w'] = None
    for p in glob.glob('/sys/class/power_supply/ucsi-source-psy-*'):
        try:
            if int(open(p + '/online').read()) == 1:
                v = int(open(p + '/voltage_now').read()) / 1e6
                i = int(open(p + '/current_max').read()) / 1e6
                d['adapter_w'] = round(v * i, 1)
        except OSError:
            pass
    # is the dGPU awake (WITHOUT WAKING IT)
    d['dgpu'] = None
    for p in glob.glob('/sys/bus/pci/devices/*'):
        try:
            if open(p + '/vendor').read().strip() == '0x10de' and \
               open(p + '/class').read().strip().startswith('0x0300'):
                d['dgpu'] = open(p + '/power/runtime_status').read().strip()
                d['dgpu_pci'] = os.path.basename(p)
        except OSError:
            pass
    d['profile'] = None
    n = platform_profile_node('asus-wmi')
    if n:
        try: d['profile'] = open(n + '/profile').read().strip()
        except OSError: pass
    try:
        d['ttp'] = open('/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy').read().strip()
    except OSError:
        d['ttp'] = None
    try:
        d['epp0'] = open('/sys/devices/system/cpu/cpufreq/policy0/energy_performance_preference').read().strip()
    except OSError:
        d['epp0'] = None
    return d

# ---------------------------------------------------------------------- main
def main():
    ap = argparse.ArgumentParser(description='GU606AX effect measurement harness (A/B/A)')
    ap.add_argument('--name', required=True, help='protocol name (used in the file name)')
    ap.add_argument('--apply-cmd', required=True, help='command to run BEFORE the B phase (includes sudo)')
    ap.add_argument('--restore-cmd', required=True, help='command to run AFTER the B phase')
    ap.add_argument('--metric', required=True, help='decision metric: acpi_fan1|asus_fan2|pkg_temp|mean_mhz|bat_w|throttle_cnt')
    ap.add_argument('--threshold', required=True, type=float, help='decision threshold (in metric units)')
    ap.add_argument('--phase-duration', type=float, default=60.0)
    ap.add_argument('--warmup', type=float, default=15.0, help='discarded head of each phase (s)')
    ap.add_argument('--hz', type=float, default=5.0)
    ap.add_argument('--ceiling-c', type=float, default=95.0, help='ABORT temperature')
    ap.add_argument('--load', default='', help='./gu-load path; empty means no load')
    ap.add_argument('--load-threads', type=int, default=os.cpu_count())
    ap.add_argument('--load-pin', type=int, default=None)
    ap.add_argument('--load-phases', default='A1,B,A2', help='which phases get load')
    ap.add_argument('--repeat', type=int, default=3)
    ap.add_argument('--out', default='/tmp/gu-harness')
    a = ap.parse_args()

    os.makedirs(a.out, exist_ok=True)
    ncpu = os.cpu_count()
    sig = signal_set(None)
    pre = preconditions()
    print('# preconditions:', json.dumps(pre, ensure_ascii=False))
    if pre['loadavg'] and pre['loadavg'] > 0.5:
        print('!! WARNING: loadavg=%.2f > 0.5 — background noise may invalidate the thresholds.'
              % pre['loadavg'], file=sys.stderr)

    load_phases = set(a.load_phases.split(','))
    def mk_load(phase):
        if a.load and phase in load_phases:
            return Load(a.load, a.load_threads, a.phase_duration, a.load_pin)
        return None

    all_rows, decisions = [], []
    try:
        for repeat in range(a.repeat):
            print('== repeat %d/%d' % (repeat + 1, a.repeat))
            rows = []
            rows += run_phase('A1', a.phase_duration, sig, a.hz, a.ceiling_c, mk_load('A1'), a.warmup)
            subprocess.run(a.apply_cmd, shell=True, check=False)
            rows += run_phase('B',  a.phase_duration, sig, a.hz, a.ceiling_c, mk_load('B'),  a.warmup)
            subprocess.run(a.restore_cmd, shell=True, check=False)
            rows += run_phase('A2', a.phase_duration, sig, a.hz, a.ceiling_c, mk_load('A2'), a.warmup)
            k = decide(rows, a.metric, a.threshold, ncpu)
            decisions.append(k)
            all_rows += [dict(r, repeat=repeat) for r in rows]
            print('   ', json.dumps(k, ensure_ascii=False))
    except Abort as e:
        print('!! ABORT: %s' % e, file=sys.stderr)
        subprocess.run(a.restore_cmd, shell=True, check=False)
    except KeyboardInterrupt:
        print('!! interrupted by user — running restore', file=sys.stderr)
        subprocess.run(a.restore_cmd, shell=True, check=False)

    deltas = [k['delta'] for k in decisions if k]
    summary = {
        'protocol': a.name, 'metric': a.metric, 'threshold': a.threshold,
        'preconditions': pre, 'repeat': len(deltas),
        'deltas': deltas,
        'median_delta': st.median(deltas) if deltas else None,
        'result': ('Applied' if deltas and abs(st.median(deltas)) > a.threshold
                   else ('WrittenNoEffect' if deltas else 'WrittenEffectUnmeasurable')),
        'decisions': decisions,
    }
    p = os.path.join(a.out, a.name + '.json')
    json.dump({'summary': summary, 'raw': all_rows}, open(p, 'w'), ensure_ascii=False)
    print('\n=== RESULT:', summary['result'], ' median delta =',
          summary['median_delta'], ' threshold =', a.threshold)
    print('raw data:', p)

if __name__ == '__main__':
    main()
