/* SPDX-License-Identifier: MIT */
/* guestcheck: the in-guest probes of check.sh. Static, no dependencies beyond libc.
 * Each mode prints one line `name=value ...` and exits 0, or prints `name=FAIL reason` and exits 1;
 * the name is the same either way, so the host side can require it.
 *   clockres            clock_getres(CLOCK_MONOTONIC) in ns (1 = high-resolution timers active)
 *   clockcost           mean cost of one clock_gettime(CLOCK_MONOTONIC), ns (vDSO: tens of ns)
 *   tick <cpu>          timer interrupts on <cpu> while this task spins there for 1 s
 *   kvmfeat             the KVM paravirtual features the host offers this guest (CPUID 0x40000001)
 *   pace <cpu>          SCHED_FIFO, pinned, memory locked: 4000 absolute 250 us sleeps; lateness statistics
 *                       (any setup or sleep error is pace=FAIL)
 */
#define _GNU_SOURCE
#include <errno.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

static int64_t now_ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000000000LL + t.tv_nsec;
}

static int fail(const char *name, const char *what) {
    printf("%s=FAIL %s: %s\n", name, what, strerror(errno));
    return 1;
}

static int pin(int cpu) {
    cpu_set_t s;
    CPU_ZERO(&s);
    CPU_SET(cpu, &s);
    return sched_setaffinity(0, sizeof s, &s);
}

static int do_clockres(void) {
    struct timespec r;
    if (clock_getres(CLOCK_MONOTONIC, &r) < 0) return fail("clockres", "clock_getres");
    printf("clockres=%lld\n", (long long)r.tv_sec * 1000000000LL + r.tv_nsec);
    return 0;
}

static int do_clockcost(void) {
    enum { N = 2000000 };
    volatile int64_t sink = 0;
    int64_t a = now_ns();
    for (int i = 0; i < N; i++) sink += now_ns();
    int64_t b = now_ns();
    printf("clockcost=%lld\n", (long long)((b - a) / N));
    return 0;
}

/* Local timer interrupts ("LOC:" in /proc/interrupts) counted for one CPU. */
static long loc_count(int cpu) {
    FILE *f = fopen("/proc/interrupts", "r");
    if (!f) return -1;
    char line[4096];
    long v = -1;
    while (fgets(line, sizeof line, f)) {
        char *p = strstr(line, "LOC:");
        if (!p) continue;
        p += 4;
        for (int i = 0; i <= cpu; i++) v = strtol(p, &p, 10);
        break;
    }
    fclose(f);
    return v;
}

static int do_tick(int cpu) {
    char name[32];
    snprintf(name, sizeof name, "tick_cpu%d", cpu);
    if (pin(cpu) < 0) return fail(name, "sched_setaffinity");
    /* Let the tick settle after the migration, then count over one second of spinning. */
    int64_t t = now_ns();
    while (now_ns() - t < 200000000LL) ;
    long a = loc_count(cpu);
    t = now_ns();
    while (now_ns() - t < 1000000000LL) ;
    long b = loc_count(cpu);
    if (a < 0 || b < 0) { printf("%s=FAIL no LOC line in /proc/interrupts\n", name); return 1; }
    printf("tick_cpu%d=%ld\n", cpu, b - a);
    return 0;
}

static int cmp64(const void *a, const void *b) {
    int64_t x = *(const int64_t *)a, y = *(const int64_t *)b;
    return (x > y) - (x < y);
}

static int do_pace(int cpu) {
    enum { N = 4000, PERIOD = 250000 };
    static int64_t late[N];
    if (pin(cpu) < 0) return fail("pace", "sched_setaffinity");
    struct sched_param sp = {.sched_priority = sched_get_priority_min(SCHED_FIFO) + 2};
    if (sched_setscheduler(0, SCHED_FIFO, &sp) < 0) return fail("pace", "sched_setscheduler");
    if (mlockall(MCL_CURRENT | MCL_FUTURE) < 0) return fail("pace", "mlockall");
    memset(late, 0, sizeof late);
    int64_t next = now_ns() + 1000000;
    int missed = 0;
    for (int i = 0; i < N; i++) {
        struct timespec ts = {.tv_sec = next / 1000000000LL, .tv_nsec = next % 1000000000LL};
        int e;
        while ((e = clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &ts, NULL)) == EINTR) ;
        if (e) { errno = e; return fail("pace", "clock_nanosleep"); }
        late[i] = now_ns() - next;
        if (late[i] > PERIOD) missed++;
        next += PERIOD;
    }
    int64_t sum = 0;
    for (int i = 0; i < N; i++) sum += late[i];
    qsort(late, N, sizeof late[0], cmp64);
    printf("pace=ok cpu=%d policy=%s n=%d period_us=250 late_ns_mean=%lld p50=%lld p99=%lld max=%lld missed=%d\n", cpu,
           sched_getscheduler(0) == SCHED_FIFO ? "SCHED_FIFO" : "other", N,
           (long long)(sum / N), (long long)late[N / 2], (long long)late[N * 99 / 100], (long long)late[N - 1], missed);
    return 0;
}

static void cpuid(uint32_t leaf, uint32_t r[4]) {
    __asm__ volatile("cpuid" : "=a"(r[0]), "=b"(r[1]), "=c"(r[2]), "=d"(r[3]) : "a"(leaf), "c"(0));
}

static int do_kvmfeat(void) {
    uint32_t r[4];
    char sig[13] = {0};
    cpuid(0x40000000, r);
    memcpy(sig, &r[1], 4); memcpy(sig + 4, &r[2], 4); memcpy(sig + 8, &r[3], 4);
    if (strcmp(sig, "KVMKVMKVM")) { printf("kvmfeat=FAIL hypervisor signature '%s'\n", sig); return 1; }
    cpuid(0x40000001, r);
    static const struct { int bit; const char *name; } f[] = {
        {3, "clocksource2"}, {4, "async-pf"}, {5, "steal-time"}, {6, "pv-eoi"}, {7, "pv-unhalt"},
        {9, "pv-tlb-flush"}, {11, "pv-send-ipi"}, {12, "poll-control"}, {13, "pv-sched-yield"},
        {24, "clocksource-stable"},
    };
    printf("kvmfeat=");
    for (unsigned i = 0; i < sizeof f / sizeof f[0]; i++)
        if (r[0] & (1u << f[i].bit)) printf("%s ", f[i].name);
    printf("hint-dedicated=%s\n", (r[3] & 1) ? "on" : "off");
    return 0;
}

int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IOLBF, 0);
    if (argc >= 2 && !strcmp(argv[1], "clockres")) return do_clockres();
    if (argc >= 2 && !strcmp(argv[1], "clockcost")) return do_clockcost();
    if (argc >= 2 && !strcmp(argv[1], "kvmfeat")) return do_kvmfeat();
    if (argc >= 3 && !strcmp(argv[1], "tick")) return do_tick(atoi(argv[2]));
    if (argc >= 3 && !strcmp(argv[1], "pace")) return do_pace(atoi(argv[2]));
    fprintf(stderr, "usage: guestcheck clockres | clockcost | kvmfeat | tick <cpu> | pace <cpu>\n");
    return 2;
}
