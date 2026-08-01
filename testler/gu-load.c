/* gu-load: harici bagimliligi olmayan, deterministik AVX2-FMA yuk ureteci.
 * Derleme:  gcc -O2 -mavx2 -mfma -pthread -o gu-load gu-load.c
 * Kullanim: ./gu-load <thread_sayisi> <saniye> [pin_baslangic_cpu]
 * Cikti   : toplam FMA islemi sayisi (is miktari) -> throughput metrigi
 */
#define _GNU_SOURCE
#include <immintrin.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <stdint.h>

static volatile int dur = 0;
static double secs = 5.0;

typedef struct { int cpu; unsigned long long iters; } arg_t;

static double now(void) {
    struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec + ts.tv_nsec * 1e-9;
}

static void *work(void *p) {
    arg_t *a = (arg_t *)p;
    if (a->cpu >= 0) {
        cpu_set_t s; CPU_ZERO(&s); CPU_SET(a->cpu, &s);
        pthread_setaffinity_np(pthread_self(), sizeof(s), &s);
    }
    __m256d x0 = _mm256_set1_pd(1.0000001), x1 = _mm256_set1_pd(1.0000002);
    __m256d x2 = _mm256_set1_pd(1.0000003), x3 = _mm256_set1_pd(1.0000004);
    __m256d x4 = _mm256_set1_pd(1.0000005), x5 = _mm256_set1_pd(1.0000006);
    __m256d k  = _mm256_set1_pd(0.9999999);
    unsigned long long n = 0;
    double t_end = now() + secs;
    while (!dur) {
        for (int i = 0; i < 4096; i++) {
            x0 = _mm256_fmadd_pd(x0, k, k); x1 = _mm256_fmadd_pd(x1, k, k);
            x2 = _mm256_fmadd_pd(x2, k, k); x3 = _mm256_fmadd_pd(x3, k, k);
            x4 = _mm256_fmadd_pd(x4, k, k); x5 = _mm256_fmadd_pd(x5, k, k);
        }
        n += 4096ULL * 6;
        if ((n & 0xFFFFF) == 0 && now() > t_end) break;
    }
    double sink[4]; _mm256_storeu_pd(sink, _mm256_add_pd(_mm256_add_pd(x0,x1),
                    _mm256_add_pd(_mm256_add_pd(x2,x3), _mm256_add_pd(x4,x5))));
    if (sink[0] == 12345.6789) printf("");
    a->iters = n;
    return NULL;
}

int main(int argc, char **argv) {
    int nt = argc > 1 ? atoi(argv[1]) : 1;
    secs   = argc > 2 ? atof(argv[2]) : 5.0;
    int pin_base = argc > 3 ? atoi(argv[3]) : -1;
    pthread_t *th = calloc(nt, sizeof(*th));
    arg_t *ar = calloc(nt, sizeof(*ar));
    for (int i = 0; i < nt; i++) {
        ar[i].cpu = pin_base >= 0 ? pin_base + i : -1;
        pthread_create(&th[i], NULL, work, &ar[i]);
    }
    unsigned long long tot = 0;
    for (int i = 0; i < nt; i++) { pthread_join(th[i], NULL); tot += ar[i].iters; }
    printf("%llu\n", tot);
    return 0;
}
