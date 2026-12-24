/* SPDX-License-Identifier: MIT */
/* Every rate and word length, full-scale random input in 200 calls of random size, fixed seeds: one line each with the rate, the bits,
 * the frames made, the FNV-1a hash of the output and the clipped samples. Two builds that print the same lines give the same audio. */
#include <stdio.h>
#include "decim.h"

static decimator d;
static int32_t in[2 * 4096], out[2 * 2049];

int main(void)
{
	static const unsigned bits[4] = { 16, 18, 20, 24 };
	uint64_t x = 88172645463325252ull; /* xorshift64 */

	for (size_t f = 0; f < N_FILTERS; f++) {
		for (int b = 0; b < 4; b++) {
			uint64_t h = 1469598103934665603ull;
			size_t total = 0;

			if (decim_init(&d, FILTERS[f].in_rate, bits[b], 0, 7) != 0)
				return 1;
			for (int c = 0; c < 200; c++) {
				const size_t n = 1 + (x % 4096);
				for (size_t i = 0; i < 2 * n; i++) {
					x ^= x << 13;
					x ^= x >> 7;
					x ^= x << 17;
					in[i] = (int32_t)(x >> 32);
				}
				const size_t made = decim_process(&d, in, n, out);
				total += made;
				for (size_t i = 0; i < 2 * made; i++) {
					h ^= (uint32_t)out[i];
					h *= 1099511628211ull;
				}
			}
			printf("%u %u %zu %016llx %llu\n", FILTERS[f].in_rate, bits[b], total, (unsigned long long)h,
			       (unsigned long long)d.clipped);
		}
	}
	return 0;
}
