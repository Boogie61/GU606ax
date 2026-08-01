#!/usr/bin/env python3
# gu-harness.py — GU606AX guc/termal kolu ETKI olcum motoru
# Bagimlilik: yalnizca Python stdlib.
# Kullanim ornekleri en altta (--help).
import argparse, glob, json, os, statistics as st, subprocess, sys, time, signal

# ---------------------------------------------------------------- dugum cozme
def hwmon(name):
    """hwmon dugumunu ADIYLA coz. Indeks ASLA onbellege alinmaz."""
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
    """constraint indeksini ADIYLA coz — 0/1/2 ASLA sabitlenmez."""
    for i in range(8):
        p = '%s/constraint_%d_name' % (zone, i)
        try:
            if open(p).read().strip() == cname:
                return i
        except OSError:
            continue
    return None

# ---------------------------------------------------------------- okuyucular
class Sinyal:
    def __init__(self, ad, yol, olcek=1.0, birim=''):
        self.ad, self.yol, self.olcek, self.birim = ad, yol, olcek, birim
        self.fd = None
        try:
            self.fd = os.open(yol, os.O_RDONLY)
        except OSError as e:
            print('  ! acilamadi %-16s %s (%s)' % (ad, yol, e), file=sys.stderr)
    def oku(self):
        if self.fd is None:
            return None
        try:
            os.lseek(self.fd, 0, 0)
            return int(os.read(self.fd, 64).decode().split()[0]) * self.olcek
        except Exception:
            return None

def sinyal_seti(istek):
    """istek: set of anahtar. Var olmayanlari sessizce atlar."""
    A, F, C = hwmon('asus'), hwmon('acpi_fan'), hwmon('coretemp')
    tz5, tz7 = thermal_zone('TCPU'), thermal_zone('x86_pkg_temp')
    hepsi = {}
    if F: hepsi['acpi_fan1']  = Sinyal('acpi_fan1', F + '/fan1_input', 1, 'RPM')
    if A: hepsi['asus_fan1']  = Sinyal('asus_fan1', A + '/fan1_input', 1, 'RPM')
    if A: hepsi['asus_fan2']  = Sinyal('asus_fan2', A + '/fan2_input', 1, 'RPM')
    if C: hepsi['pkg_temp']   = Sinyal('pkg_temp',  C + '/temp1_input', 1e-3, 'C')
    if tz5: hepsi['tcpu']     = Sinyal('tcpu', tz5 + '/temp', 1e-3, 'C')
    if tz7: hepsi['x86pkg']   = Sinyal('x86pkg', tz7 + '/temp', 1e-3, 'C')
    hepsi['bat_cur']  = Sinyal('bat_cur',  '/sys/class/power_supply/BAT1/current_now', 1e-6, 'A')
    hepsi['bat_volt'] = Sinyal('bat_volt', '/sys/class/power_supply/BAT1/voltage_now', 1e-6, 'V')
    for i in range(os.cpu_count()):
        p = '/sys/devices/system/cpu/cpufreq/policy%d/scaling_cur_freq' % i
        if os.path.exists(p):
            hepsi['f%d' % i] = Sinyal('f%d' % i, p, 1e-3, 'MHz')
    thr = '/sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_count'
    if os.path.exists(thr):
        hepsi['throttle_cnt'] = Sinyal('throttle_cnt', thr, 1, 'adet')
    return {k: v for k, v in hepsi.items() if (not istek or k in istek or k.startswith('f'))}

def ort_mhz(rec, n):
    v = [rec['f%d' % i] for i in range(n) if rec.get('f%d' % i) is not None]
    return st.mean(v) if v else None

# ---------------------------------------------------------------- guvenlik
class Iptal(Exception):
    pass

def guvenlik_kontrol(rec, tavan_c):
    t = rec.get('pkg_temp')
    if t is not None and t > tavan_c:
        raise Iptal('paket sicakligi %.1f C > %.1f C' % (t, tavan_c))

# ---------------------------------------------------------------- yuk
class Yuk:
    def __init__(self, exe, nthread, sure, pin=None):
        self.exe, self.nthread, self.sure, self.pin = exe, nthread, sure, pin
        self.p = None
    def basla(self):
        if not self.exe:
            return
        argv = [self.exe, str(self.nthread), str(int(self.sure) + 10)]
        if self.pin is not None:
            argv.append(str(self.pin))
        self.p = subprocess.Popen(argv, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL, start_new_session=True)
    def dur(self):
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

# ---------------------------------------------------------------- faz kosucu
def faz_kos(ad, sure, sig, hz, tavan_c, yuk=None, at_bas=0.0):
    """Tek faz. at_bas saniyesi ISINMA olarak atilir (istatistige girmez)."""
    if yuk: yuk.basla()
    rows, t0, n = [], time.monotonic(), 0
    try:
        while time.monotonic() - t0 < sure:
            t = time.monotonic() - t0
            rec = {'t': round(t, 3), 'faz': ad, 'isinma': t < at_bas}
            for k, s in sig.items():
                rec[k] = s.oku()
            guvenlik_kontrol(rec, tavan_c)
            rows.append(rec)
            n += 1
            uyku = t0 + n / hz - time.monotonic()
            if uyku > 0: time.sleep(uyku)
    finally:
        if yuk: yuk.dur()
    return rows

# ---------------------------------------------------------------- istatistik
def metrik(rows, faz, key, ncpu):
    v = []
    for r in rows:
        if r['faz'] != faz or r['isinma']:
            continue
        if key == 'ort_mhz':
            x = ort_mhz(r, ncpu)
        elif key == 'bat_w':
            c, u = r.get('bat_cur'), r.get('bat_volt')
            x = c * u if (c is not None and u is not None) else None
        else:
            x = r.get(key)
        if x is not None:
            v.append(x)
    return v

def karar(rows, key, esik, ncpu):
    """A/B/A: A_ref = (A1+A2)/2, fark = B - A_ref."""
    a1 = metrik(rows, 'A1', key, ncpu)
    b  = metrik(rows, 'B',  key, ncpu)
    a2 = metrik(rows, 'A2', key, ncpu)
    if not (a1 and b and a2):
        return None
    A = (st.mean(a1) + st.mean(a2)) / 2.0
    B = st.mean(b)
    fark = B - A
    return {
        'metrik': key, 'A1': st.mean(a1), 'A2': st.mean(a2), 'A_ref': A, 'B': B,
        'fark': fark, 'esik': esik,
        'A1_sd': st.pstdev(a1) if len(a1) > 1 else 0.0,
        'A2_sd': st.pstdev(a2) if len(a2) > 1 else 0.0,
        'B_sd':  st.pstdev(b)  if len(b)  > 1 else 0.0,
        'n': (len(a1), len(b), len(a2)),
        'sonuc': 'Uygulandi' if abs(fark) > esik else 'YazildiEtkiYok',
    }

# ---------------------------------------------------------------- on kosullar
def on_kosullar():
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
    # USB-C PD kaynagi -> adaptor tavani
    d['adaptor_w'] = None
    for p in glob.glob('/sys/class/power_supply/ucsi-source-psy-*'):
        try:
            if int(open(p + '/online').read()) == 1:
                v = int(open(p + '/voltage_now').read()) / 1e6
                i = int(open(p + '/current_max').read()) / 1e6
                d['adaptor_w'] = round(v * i, 1)
        except OSError:
            pass
    # dGPU uyanik mi (UYANDIRMADAN)
    d['dgpu'] = None
    for p in glob.glob('/sys/bus/pci/devices/*'):
        try:
            if open(p + '/vendor').read().strip() == '0x10de' and \
               open(p + '/class').read().strip().startswith('0x0300'):
                d['dgpu'] = open(p + '/power/runtime_status').read().strip()
                d['dgpu_pci'] = os.path.basename(p)
        except OSError:
            pass
    d['profil'] = None
    n = platform_profile_node('asus-wmi')
    if n:
        try: d['profil'] = open(n + '/profile').read().strip()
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

# ---------------------------------------------------------------- ana
def main():
    ap = argparse.ArgumentParser(description='GU606AX etki olcum harness (A/B/A)')
    ap.add_argument('--ad', required=True, help='protokol adi (dosya adinda kullanilir)')
    ap.add_argument('--apply-cmd', required=True, help='B fazindan ONCE calisacak komut (sudo icerir)')
    ap.add_argument('--restore-cmd', required=True, help='B fazindan SONRA calisacak komut')
    ap.add_argument('--metrik', required=True, help='karar metrigi: acpi_fan1|asus_fan2|pkg_temp|ort_mhz|bat_w|throttle_cnt')
    ap.add_argument('--esik', required=True, type=float, help='karar esigi (metrik birimi)')
    ap.add_argument('--faz-sure', type=float, default=60.0)
    ap.add_argument('--isinma', type=float, default=15.0, help='her fazin atilan bas kismi (s)')
    ap.add_argument('--hz', type=float, default=5.0)
    ap.add_argument('--tavan-c', type=float, default=95.0, help='IPTAL sicakligi')
    ap.add_argument('--yuk', default='', help='./gu-load yolu; bos ise yuk yok')
    ap.add_argument('--yuk-thread', type=int, default=os.cpu_count())
    ap.add_argument('--yuk-pin', type=int, default=None)
    ap.add_argument('--yuk-fazlar', default='A1,B,A2', help='hangi fazlarda yuk olsun')
    ap.add_argument('--tekrar', type=int, default=3)
    ap.add_argument('--out', default='/tmp/gu-harness')
    a = ap.parse_args()

    os.makedirs(a.out, exist_ok=True)
    ncpu = os.cpu_count()
    sig = sinyal_seti(None)
    ok = on_kosullar()
    print('# on kosullar:', json.dumps(ok, ensure_ascii=False))
    if ok['loadavg'] and ok['loadavg'] > 0.5:
        print('!! UYARI: loadavg=%.2f > 0.5 — arka plan gurultusu esikleri gecersiz kilabilir.'
              % ok['loadavg'], file=sys.stderr)

    yuk_fazlar = set(a.yuk_fazlar.split(','))
    def mkyuk(faz):
        if a.yuk and faz in yuk_fazlar:
            return Yuk(a.yuk, a.yuk_thread, a.faz_sure, a.yuk_pin)
        return None

    tum, kararlar = [], []
    try:
        for tekrar in range(a.tekrar):
            print('== tekrar %d/%d' % (tekrar + 1, a.tekrar))
            rows = []
            rows += faz_kos('A1', a.faz_sure, sig, a.hz, a.tavan_c, mkyuk('A1'), a.isinma)
            subprocess.run(a.apply_cmd, shell=True, check=False)
            rows += faz_kos('B',  a.faz_sure, sig, a.hz, a.tavan_c, mkyuk('B'),  a.isinma)
            subprocess.run(a.restore_cmd, shell=True, check=False)
            rows += faz_kos('A2', a.faz_sure, sig, a.hz, a.tavan_c, mkyuk('A2'), a.isinma)
            k = karar(rows, a.metrik, a.esik, ncpu)
            kararlar.append(k)
            tum += [dict(r, tekrar=tekrar) for r in rows]
            print('   ', json.dumps(k, ensure_ascii=False))
    except Iptal as e:
        print('!! IPTAL: %s' % e, file=sys.stderr)
        subprocess.run(a.restore_cmd, shell=True, check=False)
    except KeyboardInterrupt:
        print('!! kullanici kesti — geri alma calistiriliyor', file=sys.stderr)
        subprocess.run(a.restore_cmd, shell=True, check=False)

    farklar = [k['fark'] for k in kararlar if k]
    ozet = {
        'protokol': a.ad, 'metrik': a.metrik, 'esik': a.esik,
        'on_kosullar': ok, 'tekrar': len(farklar),
        'farklar': farklar,
        'medyan_fark': st.median(farklar) if farklar else None,
        'sonuc': ('Uygulandi' if farklar and abs(st.median(farklar)) > a.esik
                  else ('YazildiEtkiYok' if farklar else 'YazildiEtkiOlculemedi')),
        'kararlar': kararlar,
    }
    p = os.path.join(a.out, a.ad + '.json')
    json.dump({'ozet': ozet, 'ham': tum}, open(p, 'w'), ensure_ascii=False)
    print('\n=== SONUC:', ozet['sonuc'], ' medyan fark =',
          ozet['medyan_fark'], ' esik =', a.esik)
    print('ham veri:', p)

if __name__ == '__main__':
    main()
