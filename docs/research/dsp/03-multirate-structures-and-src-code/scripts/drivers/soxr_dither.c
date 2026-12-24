/* SPDX-License-Identifier: MIT */
/* libsoxr's own rint-clip.h (16-bit output with dither), included unmodified, with `unsigned long` as the compiler has it or,
 * with -DLONG32, 32 bits wide as on Windows and 32-bit Linux. Reads float64 (in 16-bit steps) from stdin, writes int16. */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <limits.h>
#define soxr_std_types_included
#include "rint.h"
#ifdef LONG32
#define long int
#endif
#define FLOATX double
#define LSX_RINT_CLIP_2 clip2
#define LSX_RINT_CLIP clip1
#define RINT_CLIP clip0
#define RINT rint16D
#if defined FPU_RINT16 && !defined PORTABLE   /* -DPORTABLE: the branch for other compilers and CPUs */
#define FPU_RINT
#endif
#define RINT_T int16_t
#define RINT_MAX 32767
#define DITHER
#include "rint-clip.h"
int main(void) {
  static double x[1 << 20]; static int16_t y[1 << 20]; size_t n = fread(x, 8, 1 << 20, stdin), k; void *d;
  unsigned long seed = 12345; (void)clip2;
  fprintf(stderr, "seed type %d bits\n", (int)sizeof(seed) * 8);
  for (k = 0; k < n; k += 4096) { d = y + k; clip1(&d, x + k, n - k < 4096 ? n - k : 4096, &seed); }
  return fwrite(y, 2, n, stdout) != n;
}
