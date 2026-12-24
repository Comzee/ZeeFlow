// SPDX-License-Identifier: GPL-2.0-only
/*
 * i2sclk.c: the exact bit clock's kernel-free part; i2sclk.h says what each function is and why.
 */
#include "i2sclk.h"

#define I2K_S64_MAX ((s64)(~0ull >> 1))

static u64 i2k_gcd(u64 a, u64 b)
{
	while (b) {
		u64 t = a % b;

		a = b;
		b = t;
	}
	return a;
}

void i2k_parent_xosc(struct i2k_parent *p)
{
	p->num = 1;
	p->den = 1;
}

int i2k_parent_pll(u32 a2w_ctrl, u32 a2w_frac, u32 a2w_chan, struct i2k_parent *p)
{
	u64 ndiv = a2w_ctrl & 0x3ffu, pdiv = (a2w_ctrl >> 12) & 7u, div = a2w_chan & 0xffu, n, d, g;

	if ((a2w_ctrl & (1u << 16)) || (a2w_chan & (1u << 8)) || !pdiv)
		return -1;
	n = (ndiv << 20) + (a2w_frac & 0xfffffu);
	if (!n)
		return -1;
	if (!div)
		div = 256;
	d = (pdiv * div) << 20;
	g = i2k_gcd(n, d);
	p->num = n / g;
	p->den = d / g;
	return 0;
}

u64 i2k_pll_driver_hz(u32 a2w_ctrl, u32 a2w_frac, u32 a2w_chan)
{
	u64 ndiv = a2w_ctrl & 0x3ffu, pdiv = (a2w_ctrl >> 12) & 7u, div = a2w_chan & 0xffu, pll;

	if ((a2w_ctrl & (1u << 16)) || (a2w_chan & (1u << 8)) || !pdiv)
		return 0;
	if (!div)
		div = 256;
	/* bcm2835_pll_rate_from_divisors: parent x (ndiv << 20 + fdiv) / pdiv >> 20; the channel: DIV_ROUND_UP */
	pll = (I2K_XOSC_HZ * ((ndiv << 20) + (a2w_frac & 0xfffffu)) / pdiv) >> 20;
	return (pll + div - 1) / div;
}

int i2k_init(struct i2k *k, const struct i2k_parent *p, u32 rate, u32 slot_frames)
{
	u64 kk, fd, d0, rem;
	s64 s0, s1;

	if (!rate || !slot_frames || !p->num || !p->den)
		return -1;
	if (__builtin_mul_overflow(64ull * I2K_XOSC_HZ, p->num, &kk) || __builtin_mul_overflow((u64)rate, p->den, &fd) ||
	    fd > (u64)I2K_S64_MAX || kk > (u64)I2K_S64_MAX)
		return -1;
	/* R = 4096 x parent / (64 x rate) = 64 x 54 MHz x num / (rate x den) = kk / fd, in 12.12 units */
	d0 = kk / fd;
	rem = kk % fd;
	if (d0 < (2ull << I2K_FRAC_BITS) || d0 + 1 > (4095ull << I2K_FRAC_BITS))
		return -1;
	if (rem && !(d0 & ((1u << I2K_FRAC_BITS) - 1)))
		return -1;
	if (__builtin_mul_overflow((s64)slot_frames, -(s64)rem, &s0) || __builtin_mul_overflow((s64)slot_frames, (s64)(fd - rem), &s1))
		return -1;
	k->rate = rate;
	k->d0 = (u32)d0;
	k->slot_frames = slot_frames;
	k->w[0] = -(s64)rem;
	k->w[1] = (s64)(fd - rem);
	k->step[0] = s0;
	k->step[1] = s1;
	k->k = kk;
	k->band = (s64)(kk / I2K_BAND_DIV);
	i2k_start(k, k->d0);
	return 0;
}

bool i2k_exact(const struct i2k *k)
{
	return k->w[0] == 0;
}

u32 i2k_share_ppm(const struct i2k *k)
{
	u64 rem, fd;

	if (k->w[0] > 0 || k->w[1] <= k->w[0])
		return 0;
	rem = (u64)-k->w[0];
	fd = (u64)(k->w[1] - k->w[0]);
	if (rem > ~0ull / 1000000 && fd >= 1000000)
		return (u32)(rem / (fd / 1000000));
	return (u32)(rem * 1000000 / fd);
}

int i2k_offer(const struct i2k_parent *p, u64 parent_hz, u32 rate, u64 offered_hz)
{
	struct i2k k;

	if (i2k_init(&k, p, rate, 1) || !parent_hz || parent_hz > (~0ull >> I2K_FRAC_BITS))
		return -1;
	return (parent_hz << I2K_FRAC_BITS) / k.d0 == offered_hz ? 0 : -1;
}

void i2k_start(struct i2k *k, u32 div)
{
	k->ga = 0;
	k->da = div;
	k->e = k->e_min = k->e_max = 0;
	k->frames = k->hi_frames = k->writes = k->links = 0;
	k->fault = div != k->d0 && div != k->d0 + 1;
}

/* one slot at the divider on the wire into E */
static int i2k_slot(struct i2k *k)
{
	u32 hi = k->da - k->d0;

	if (hi > 1 || __builtin_add_overflow(k->e, k->step[hi], &k->e)) {
		k->fault = true;
		return -1;
	}
	k->frames += k->slot_frames;
	if (hi)
		k->hi_frames += k->slot_frames;
	if (k->e < k->e_min)
		k->e_min = k->e;
	if (k->e > k->e_max)
		k->e_max = k->e;
	return 0;
}

static bool i2k_valid(const struct i2k *k, u32 div)
{
	return div == k->d0 || div == k->d0 + 1;
}

int i2k_account(struct i2k *k, const u32 *kdiv, u32 n, u64 gnow)
{
	u64 g;

	if (k->fault)
		return -1;
	if (gnow <= k->ga)
		return 0;
	if (gnow - k->ga > (u64)I2K_MAX_LAPS * n) {
		k->fault = true;
		return -1;
	}
	for (g = k->ga; g < gnow; g++) {
		u32 next = kdiv[g % n];

		if (i2k_slot(k))
			return -1;
		if (next) {
			if (!i2k_valid(k, next)) {
				k->fault = true;
				return -1;
			}
			k->writes++;
			k->da = next;
		}
	}
	k->ga = gnow;
	return 0;
}

u32 i2k_plan(struct i2k *k, u32 *kdiv, u32 n, u64 from, u64 to, i2k_link_fn link, void *ctx, u64 *first)
{
	s64 e = k->e;
	u32 d = k->da, c = 0, j, want, entry;
	u64 g;

	if (k->fault || from < k->ga || to < from || to - k->ga > n)
		return 0;
	for (g = k->ga; g < to; g++) {
		j = (u32)(g % n);
		if (__builtin_add_overflow(e, k->step[d - k->d0], &e)) {
			k->fault = true;
			return 0;
		}
		if (g < from) { /* within reach of the DMA: as it stands */
			if (kdiv[j]) {
				if (!i2k_valid(k, kdiv[j])) {
					k->fault = true;
					return 0;
				}
				d = kdiv[j];
			}
			continue;
		}
		want = e > k->band ? k->d0 : e < -k->band ? k->d0 + 1 : d;
		entry = want != d ? want : 0;
		if (kdiv[j] != entry) {
			kdiv[j] = entry;
			if (!c)
				*first = g;
			c++;
			link(ctx, j, entry);
		}
		d = want;
	}
	k->links += c;
	return c;
}

s64 i2k_uframes(const struct i2k *k, s64 e)
{
	s64 kk = (s64)k->k, q, r, ku;

	if (!kk)
		return 0;
	q = e / kk;
	r = e % kk;
	ku = kk / 1000000;
	return q * 1000000 + (ku ? r / ku : 0);
}

s64 i2k_err_ppt(const struct i2k *k)
{
	s64 uf = i2k_uframes(k, k->e);

	if (!k->frames || k->frames > (u64)I2K_S64_MAX)
		return 0;
	if (uf > I2K_S64_MAX / 1000000 || uf < -(I2K_S64_MAX / 1000000))
		return uf > 0 ? -I2K_S64_MAX : I2K_S64_MAX;
	return -(uf * 1000000) / (s64)k->frames;
}

u32 i2k_fb_q16(u32 rate)
{
	/* (rate / 8000) x 65536 = rate x 8.192 */
	return (u32)((u64)rate * 8192 / 1000);
}

/* x / d in parts per billion, rounded toward zero, for |x| < d x 2^63 / 1e9 and d < U64_MAX / 10: long division a digit at a time */
static s64 i2k_ppb_of(s64 x, u64 d)
{
	u64 u = x < 0 ? -(u64)x : (u64)x, q = u / d, r = u % d;
	int i;

	for (i = 0; i < 9; i++) {
		r *= 10;
		q = q * 10 + r / d;
		r %= d;
	}
	return x < 0 ? -(s64)q : (s64)q;
}

int i2k_test(const struct i2k_parent *p, u32 rate, s32 steps, u32 *div, s64 *ppb)
{
	u64 kk, fd, d0, dt, dd, fs;
	s64 x, dts;

	*div = 0;
	*ppb = 0;
	if (!rate || !p->num || !p->den || __builtin_mul_overflow((u64)64 * I2K_XOSC_HZ, p->num, &kk) ||
	    __builtin_mul_overflow((u64)rate, p->den, &fd))
		return I2K_TEST_RANGE;
	d0 = kk / fd;
	dts = (s64)d0 + steps;
	if (d0 > I2K_DIV_MASK || dts < (2ll << I2K_FRAC_BITS) || dts > (4095ll << I2K_FRAC_BITS))
		return I2K_TEST_RANGE;
	dt = (u64)dts;
	/* the offset: kk / (fd x dt) - 1 = (kk - fd x dt) / (fd x dt), with kk - fd x dt = (kk - fd x d0) - fd x steps */
	if (__builtin_mul_overflow(fd, dt, &dd) || dd >= ~0ull / 10 ||
	    __builtin_mul_overflow(fd, (u64)(steps < 0 ? -(s64)steps : steps), &fs) || fs > (u64)1 << 62)
		return I2K_TEST_RANGE;
	x = (s64)(kk - fd * d0) - (steps < 0 ? -(s64)fs : (s64)fs);
	if ((x < 0 ? -(u64)x : (u64)x) / dd >= 1000) /* the offset would be 1000 times the rate or more: no such clock */
		return I2K_TEST_RANGE;
	*div = (u32)dt;
	*ppb = i2k_ppb_of(x, dd);
	return *ppb > I2K_TEST_MAX_PPB || *ppb < -I2K_TEST_MAX_PPB ? I2K_TEST_PPM : I2K_TEST_OK;
}
