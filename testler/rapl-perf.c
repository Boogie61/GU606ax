/* rapl-perf: RAPL "power" PMU'sunu perf_event_open ile okur.
 * Derleme: gcc -O2 -o rapl-perf rapl-perf.c
 * Kullanim: ./rapl-perf <saniye>
 * Ayricalik: kernel.perf_event_paranoid <= 0  ya da  CAP_PERFMON
 */
#define _GNU_SOURCE
#include <linux/perf_event.h>
#include <sys/syscall.h>
#include <sys/ioctl.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <time.h>

static long perf_open(struct perf_event_attr *a, pid_t p, int cpu, int grp, unsigned long f) {
    return syscall(__NR_perf_event_open, a, p, cpu, grp, f);
}
static double rdscale(const char *ev) {
    char path[256]; snprintf(path, sizeof path,
        "/sys/bus/event_source/devices/power/events/%s.scale", ev);
    FILE *f = fopen(path, "r"); if (!f) return 0;
    double s = 0; if (fscanf(f, "%lf", &s) != 1) s = 0; fclose(f); return s;
}
static int rdcfg(const char *ev) {
    char path[256]; snprintf(path, sizeof path,
        "/sys/bus/event_source/devices/power/events/%s", ev);
    FILE *f = fopen(path, "r"); if (!f) return -1;
    int c = -1; if (fscanf(f, "event=%x", &c) != 1) c = -1; fclose(f); return c;
}
static int rdtype(void) {
    FILE *f = fopen("/sys/bus/event_source/devices/power/type", "r");
    if (!f) return -1; int t = -1; if (fscanf(f, "%d", &t) != 1) t = -1; fclose(f); return t;
}

int main(int argc, char **argv) {
    double secs = argc > 1 ? atof(argv[1]) : 2.0;
    const char *evs[] = {"energy-pkg", "energy-cores", "energy-gpu", "energy-ram"};
    int type = rdtype();
    printf("power PMU type=%d  paranoid=", type);
    { FILE *f = fopen("/proc/sys/kernel/perf_event_paranoid","r"); int p=-99;
      if (f) { if (fscanf(f,"%d",&p)!=1) p=-99; fclose(f);} printf("%d\n", p); }

    int fd[4]; double sc[4]; unsigned long long v0[4];
    for (int i = 0; i < 4; i++) {
        struct perf_event_attr a; memset(&a, 0, sizeof a);
        a.type = type; a.size = sizeof a; a.config = rdcfg(evs[i]);
        sc[i] = rdscale(evs[i]);
        fd[i] = perf_open(&a, -1, 0, -1, 0);   /* pid=-1, cpu=0 -> sistem geneli */
        if (fd[i] < 0) {
            printf("%-13s ACILAMADI: %s (errno %d)\n", evs[i], strerror(errno), errno);
            continue;
        }
        if (read(fd[i], &v0[i], 8) != 8) { printf("%-13s ilk okuma HATA\n", evs[i]); close(fd[i]); fd[i]=-1; }
    }
    struct timespec ts = { (time_t)secs, (long)((secs - (long)secs) * 1e9) };
    nanosleep(&ts, NULL);
    for (int i = 0; i < 4; i++) {
        if (fd[i] < 0) continue;
        unsigned long long v1;
        if (read(fd[i], &v1, 8) == 8)
            printf("%-13s delta=%llu raw  -> %.3f J  -> %.3f W\n",
                   evs[i], v1 - v0[i], (v1 - v0[i]) * sc[i], (v1 - v0[i]) * sc[i] / secs);
        close(fd[i]);
    }
    return 0;
}
