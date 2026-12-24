/* SPDX-License-Identifier: MIT */
/* alloc_count.c: the counting allocator of alloc_count.h. C11. */
#include "alloc_count.h"

#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stddef.h>
#include <unistd.h>

extern void *__libc_malloc(size_t);
extern void *__libc_calloc(size_t, size_t);
extern void *__libc_realloc(void *, size_t);
extern void *__libc_memalign(size_t, size_t);
extern void __libc_free(void *);

void *malloc(size_t n);
void *calloc(size_t a, size_t b);
void *realloc(void *p, size_t n);
void *reallocarray(void *p, size_t a, size_t b);
void free(void *p);
void *aligned_alloc(size_t align, size_t n);
int posix_memalign(void **out, size_t align, size_t n);
void *memalign(size_t align, size_t n);
void *valloc(size_t n);
void *pvalloc(size_t n);

/* glibc's own pthread_mutex_lock, by its versioned name: the version is the first glibc of the architecture */
extern int zf_real_mutex_lock(pthread_mutex_t *);
#if defined(__x86_64__)
__asm__(".symver zf_real_mutex_lock,__pthread_mutex_lock@GLIBC_2.2.5");
#elif defined(__aarch64__)
__asm__(".symver zf_real_mutex_lock,__pthread_mutex_lock@GLIBC_2.17");
#else
#error "add glibc's first symbol version for this architecture"
#endif

static atomic_uint_fast64_t g_allocs, g_frees, g_rt_allocs, g_rt_frees, g_rt_locks;
static _Thread_local int tl_rt;

static void count_alloc(void) {
    atomic_fetch_add_explicit(&g_allocs, 1, memory_order_relaxed);
    if (tl_rt) atomic_fetch_add_explicit(&g_rt_allocs, 1, memory_order_relaxed);
}

static void count_free(void) {
    atomic_fetch_add_explicit(&g_frees, 1, memory_order_relaxed);
    if (tl_rt) atomic_fetch_add_explicit(&g_rt_frees, 1, memory_order_relaxed);
}

void *malloc(size_t n) {
    count_alloc();
    return __libc_malloc(n);
}

void *calloc(size_t a, size_t b) {
    count_alloc();
    return __libc_calloc(a, b);
}

void *realloc(void *p, size_t n) {
    count_alloc();
    return __libc_realloc(p, n);
}

void *reallocarray(void *p, size_t a, size_t b) {
    if (b != 0 && a > (size_t)-1 / b) {
        errno = ENOMEM;
        return NULL;
    }
    return realloc(p, a * b);
}

void free(void *p) {
    if (p == NULL) return;
    count_free();
    __libc_free(p);
}

void *memalign(size_t align, size_t n) {
    count_alloc();
    return __libc_memalign(align, n);
}

void *aligned_alloc(size_t align, size_t n) { return memalign(align, n); }

int posix_memalign(void **out, size_t align, size_t n) {
    void *p;
    if (align < sizeof(void *) || (align & (align - 1)) != 0) return EINVAL;
    p = memalign(align, n);
    if (p == NULL) return ENOMEM;
    *out = p;
    return 0;
}

void *valloc(size_t n) { return memalign((size_t)sysconf(_SC_PAGESIZE), n); }

void *pvalloc(size_t n) {
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    return memalign(page, (n + page - 1) / page * page);
}

int pthread_mutex_lock(pthread_mutex_t *m) {
    if (tl_rt) atomic_fetch_add_explicit(&g_rt_locks, 1, memory_order_relaxed);
    return zf_real_mutex_lock(m);
}

void zf_alloc_count_get(zf_alloc_counts *out) {
    out->rt_locks = atomic_load(&g_rt_locks);
    out->allocs = atomic_load(&g_allocs);
    out->frees = atomic_load(&g_frees);
    out->rt_allocs = atomic_load(&g_rt_allocs);
    out->rt_frees = atomic_load(&g_rt_frees);
}

void zf_alloc_count_rt_thread(int on) { tl_rt = on != 0; }
