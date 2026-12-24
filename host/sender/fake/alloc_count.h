/* SPDX-License-Identifier: MIT */
/*
 * alloc_count.h: a counting allocator for the tests that hold a callback to "no heap, no lock".
 *
 * alloc_count.c DEFINES malloc and its family for the whole process (each counts and calls glibc's own __libc_ function), so it sees every
 * heap call of the program, C, C++ or Rust. It also defines pthread_mutex_lock: every lock of C and C++ code (Rust's std locks are futexes of
 * its own and are not seen). Linked only into a test program that asks for it, never into the fake's library or a product. Dynamic glibc
 * only: in a static link libc's own malloc would be a second definition.
 *
 * What a thread does between zf_alloc_count_rt_thread(1) and (0) is counted apart, in the rt_ fields: the recording fake marks every call of
 * the engine's callbacks so (through a weak reference: without this file linked the mark does nothing).
 */
#ifndef ZF_ALLOC_COUNT_H
#define ZF_ALLOC_COUNT_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct zf_alloc_counts {
    uint64_t allocs;    /* every allocating call of the process so far (malloc, calloc, realloc, the aligned ones) */
    uint64_t frees;     /* every free of a non-null pointer */
    uint64_t rt_allocs; /* the same, between the marks */
    uint64_t rt_frees;
    uint64_t rt_locks;  /* pthread_mutex_lock, between the marks */
} zf_alloc_counts;

void zf_alloc_count_get(zf_alloc_counts *out);
void zf_alloc_count_rt_thread(int on);

#ifdef __cplusplus
}
#endif

#endif /* ZF_ALLOC_COUNT_H */
