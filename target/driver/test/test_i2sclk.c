// SPDX-License-Identifier: GPL-2.0-only
/*
 * test_i2sclk.c: the host unit tests of the exact bit clock (i2sclk.h says what each function is). The parent's
 * exact rate from the board's own PLLD registers; for the ten rates of the run (44.1k to 768k) and both parents the dividers
 * against an independent 128-bit computation of R and against the clock driver's own choice; then the steering run over an hour
 * of refills with jittered and late periods at every rate, where the phase must stay inside its bound at every step and the
 * error at the end must be the same bound whatever the length (the long-term error is exactly 0), checked against an
 * independent 128-bit sum of the time the frames took. test.sh runs this, then each planted error of i2sclk.c, which must fail
 * it. Exit 0: every check passed; 1: a check failed (its line says which).
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "../i2sclk.h"

static int failures, checks;

#define CHECK(cond, ...)                                                                                                       \
	do {                                                                                                                   \
		checks++;                                                                                                      \
		if (!(cond)) {                                                                                                 \
			failures++;                                                                                            \
			printf("FAIL %s:%d: ", __func__, __LINE__);                                                            \
			printf(__VA_ARGS__);                                                                                   \
			printf("\n");                                                                                          \
		}                                                                                                              \
	} while (0)

__extension__ typedef unsigned __int128 u128;
__extension__ typedef __int128 s128;

/* the ten rates */
static const u32 rates[] = { 44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000 };
#define NRATES (sizeof(rates) / sizeof(rates[0]))

/* PLLD's registers as read on a CM4: a2w_ctrl, frac, plld_per's a2w */
#define BOARD_PLLD_CTRL 0x00021037u
#define BOARD_PLLD_FRAC 0x0008e390u
#define BOARD_PLLD_PER 0x00000004u
/* the clock driver's integer rate of that plld_per (clk_summary: 750000023) */
#define BOARD_PLLD_PER_HZ 750000023ull

static u32 rng_state = 12345;
static u32 rng(void)
{
	rng_state = rng_state * 1103515245u + 12345u;
	return rng_state >> 8;
}

static void parent_board(struct i2k_parent *p)
{
	if (i2k_parent_pll(BOARD_PLLD_CTRL, BOARD_PLLD_FRAC, BOARD_PLLD_PER, p))
		p->num = p->den = 0;
}

/* ---------- the parent ---------- */

static void test_parent(void)
{
	struct i2k_parent p;
	u128 hz_floor;

	/* 54 MHz x (55 x 2^20 + 0x8e390) / (1 x 2^20 x 4) = 54 MHz x 3640889 / 262144 */
	CHECK(!i2k_parent_pll(BOARD_PLLD_CTRL, BOARD_PLLD_FRAC, BOARD_PLLD_PER, &p), "the board's PLLD gives a rate");
	CHECK(p.num == 3640889 && p.den == 262144, "plld_per = 54 MHz x %llu / %llu, not 3640889 / 262144",
	      (unsigned long long)p.num, (unsigned long long)p.den);
	hz_floor = (u128)I2K_XOSC_HZ * p.num / p.den;
	CHECK(hz_floor == 750000022u, "plld_per rounds down to %llu Hz", (unsigned long long)hz_floor);
	/* the clock driver's own figure is the PLL's rate rounded down to hertz, then divided rounding up: 750000023 */
	CHECK(((u128)I2K_XOSC_HZ * (55u * 1048576u + BOARD_PLLD_FRAC) / 1048576u + 3) / 4 == BOARD_PLLD_PER_HZ, "the driver's figure");
	CHECK(i2k_pll_driver_hz(BOARD_PLLD_CTRL, BOARD_PLLD_FRAC, BOARD_PLLD_PER) == BOARD_PLLD_PER_HZ, "i2k_pll_driver_hz: %llu",
	      (unsigned long long)i2k_pll_driver_hz(BOARD_PLLD_CTRL, BOARD_PLLD_FRAC, BOARD_PLLD_PER));
	CHECK(i2k_pll_driver_hz(0x00021030u, 0, 4) == 648000000 && i2k_pll_driver_hz(0x00021030u, 0, 0) == 10125000,
	      "PLLC-like: /4 648 MHz, /256 10.125 MHz");
	CHECK(!i2k_pll_driver_hz(BOARD_PLLD_CTRL | (1u << 16), BOARD_PLLD_FRAC, 4) && !i2k_pll_driver_hz(BOARD_PLLD_CTRL, BOARD_PLLD_FRAC, 0x104),
	      "no rate: 0");
	/* a channel divider of 0 is 256; PDIV 2 halves the rate */
	CHECK(!i2k_parent_pll(BOARD_PLLD_CTRL, BOARD_PLLD_FRAC, 0, &p) && p.num == 3640889 && p.den == 262144ull * 64,
	      "divider 0 is 256: %llu / %llu", (unsigned long long)p.num, (unsigned long long)p.den);
	CHECK(!i2k_parent_pll((BOARD_PLLD_CTRL & ~0x7000u) | 0x2000u, BOARD_PLLD_FRAC, 4, &p) && p.num == 3640889 && p.den == 524288,
	      "PDIV 2: %llu / %llu", (unsigned long long)p.num, (unsigned long long)p.den);
	/* the PLL integer: in lowest terms (2592 MHz /4 = 54 MHz x 12) */
	CHECK(!i2k_parent_pll(0x00021030u, 0, 4, &p) && p.num == 12 && p.den == 1, "PLLC-like 48 x 54 MHz / 4 is 12/1: %llu/%llu",
	      (unsigned long long)p.num, (unsigned long long)p.den);
	/* no rate: powered down, the channel disabled, PDIV 0, NDIV and FRAC 0 */
	CHECK(i2k_parent_pll(BOARD_PLLD_CTRL | (1u << 16), BOARD_PLLD_FRAC, 4, &p) == -1, "PWRDN");
	CHECK(i2k_parent_pll(BOARD_PLLD_CTRL, BOARD_PLLD_FRAC, 4 | (1u << 8), &p) == -1, "channel disabled");
	CHECK(i2k_parent_pll(BOARD_PLLD_CTRL & ~0x7000u, BOARD_PLLD_FRAC, 4, &p) == -1, "PDIV 0");
	CHECK(i2k_parent_pll(0x00021000u, 0, 4, &p) == -1, "NDIV 0, FRAC 0");
	i2k_parent_xosc(&p);
	CHECK(p.num == 1 && p.den == 1, "xosc is 54 MHz x 1/1");
}

/* ---------- the table: the dividers of every rate, against R computed here in 128 bits ---------- */

static void test_table(void)
{
	struct i2k_parent par[2];
	const char *pname[2] = { "plld_per", "xosc" };
	u64 parent_hz[2] = { BOARD_PLLD_PER_HZ, I2K_XOSC_HZ };
	unsigned int i, j;

	parent_board(&par[0]);
	i2k_parent_xosc(&par[1]);
	for (j = 0; j < 2; j++) {
		for (i = 0; i < NRATES; i++) {
			struct i2k k;
			u32 fs = rates[i];
			u128 kk = (u128)64 * I2K_XOSC_HZ * par[j].num, fd = (u128)fs * par[j].den;
			u128 r_num = kk - (kk / fd) * fd; /* R - floor(R), over fd */
			s128 stock_ppt;
			bool fam44 = fs % 44100 == 0;

			if (j == 1 && fs > 384000) { /* xosc: 54 MHz / 49.152 MHz is below the MASH clock's minimum divider 2 */
				CHECK(i2k_init(&k, &par[j], fs, I2C_SLOT_FRAMES) == -1, "xosc at %u: refused (divider below 2)", fs);
				continue;
			}
			CHECK(!i2k_init(&k, &par[j], fs, I2C_SLOT_FRAMES), "%s at %u: constants", pname[j], fs);
			CHECK(k.d0 == kk / fd, "%s at %u: d0 0x%06x is not floor(R)", pname[j], fs, k.d0);
			/* the clock driver writes d0 (its integer parent rate rounds the same way at every rate) */
			CHECK(k.d0 == i2c_cm_div(parent_hz[j], 64ull * fs), "%s at %u: d0 0x%06x, the driver writes 0x%06x", pname[j], fs,
			      k.d0, i2c_cm_div(parent_hz[j], 64ull * fs));
			CHECK(k.d0 & 0xfffu, "%s at %u: d0's fraction is not 0 (the driver has MASH on)", pname[j], fs);
			/* w: a frame at d0 is -(R - d0) x fd, at d0 + 1 (1 - (R - d0)) x fd; the share at d0 + 1 is R - d0 */
			CHECK((u128)-k.w[0] == r_num && (u128)k.w[1] == fd - r_num, "%s at %u: w %lld %lld", pname[j], fs,
			      (long long)k.w[0], (long long)k.w[1]);
			CHECK(k.k == kk, "%s at %u: k", pname[j], fs);
			/* exactly R on average: (1 - share) x d0 + share x (d0 + 1) = R, i.e. d0 x fd + rem = kk */
			CHECK((u128)k.d0 * fd + (u128)-k.w[0] == kk, "%s at %u: the share's average is not R", pname[j], fs);
			/* which rates the stock divider already makes exactly: only the 48 kHz family from xosc */
			CHECK(i2k_exact(&k) == (j == 1 && !fam44), "%s at %u: exact %d", pname[j], fs, i2k_exact(&k));
			/* the stock error (d0 alone), parts per trillion, from the exact rational: R / d0 - 1 */
			stock_ppt = (s128)((u128)r_num * 1000000000000ull / ((u128)k.d0 * fd));
			if (j == 0 && fam44 && fs >= 176400)
				CHECK(stock_ppt > 3130000 && stock_ppt < 3131000, "plld_per at %u: stock %+lld ppt, not +3.1305 ppm", fs,
				      (long long)stock_ppt);
			if (j == 0 && !fam44)
				CHECK(stock_ppt > 30500 && stock_ppt < 30600, "plld_per at %u: stock %+lld ppt, not +0.0305 ppm", fs,
				      (long long)stock_ppt);
			if (j == 0 && fs == 44100)
				CHECK(stock_ppt > 374000 && stock_ppt < 374500 && i2k_share_ppm(&k) == 407366,
				      "44100: stock %+lld ppt, share %u", (long long)stock_ppt, i2k_share_ppm(&k));
			printf("table %-8s %6u Hz: d0 %4u + %4u/4096 (0x%06x), d0+1 0x%06x, share at d0+1 %7.4f%%, stock %+.4f ppm, "
			       "one LSB %.3f ppm\n", pname[j], fs, k.d0 >> 12, k.d0 & 0xfff, k.d0, k.d0 + 1, i2k_share_ppm(&k) / 1e4,
			       (double)stock_ppt / 1e6, 1e6 / k.d0);
		}
	}
}

/* ---------- the steering: a model of the DMA running the slots and their K blocks, refills that plan and count ---------- */

struct model {
	u32 kmem[I2C_NSLOTS]; /* what the DMA runs after each slot: the divider its K block writes, 0: none */
	u32 nlink;            /* link() calls */
	u64 min_from;         /* the lowest slot a link() wrote, against the plan's first allowed slot */
	u64 from;
	bool early;
};

static struct model mdl;

static void model_link(void *ctx, u32 j, u32 div)
{
	struct model *m = ctx;

	m->kmem[j] = div;
	m->nlink++;
}

struct srun {
	double peak;      /* the largest |E| in frames, at every slot boundary the DMA passed */
	double bound;     /* the band and one slot's step */
	u64 writes, links, slots;
	bool exact_e;     /* i2k's E equal to the model's at every refill */
	bool early_link;  /* a link written below the plan's first slot */
	double err_ppt;
};

/*
 * A stream of `seconds` at fs from parent p: the plan for the first target slots before the DMA starts (as the module does at
 * START), then a refill every 100 ms +-5 % (one in 97 a period late; with late_every, one in late_every 400 ms late, past the
 * plan's reach), each: the DMA runs the slots up to there (each slot at the model's divider, then its K block), i2k_account,
 * the check against the model's own E (128 bits), i2k_plan from margin to target ahead.
 */
static void run_stream(const struct i2k_parent *p, u32 fs, u32 seconds, u32 late_every, struct srun *r)
{
	struct i2k k;
	struct i2c_cfg c;
	u32 n = I2C_NSLOTS, dm, j;
	u64 gpos = 0, first = 0, s, nref;
	s128 e_true = 0, peak = 0, kk, fd, step[2];
	double t = 0;

	memset(r, 0, sizeof(*r));
	memset(&mdl, 0, sizeof(mdl));
	r->exact_e = true;
	if (i2k_init(&k, p, fs, I2C_SLOT_FRAMES) || i2c_cfg_init(&c, fs, n, 100000, 300000, 150000)) {
		CHECK(0, "%u: no constants", fs);
		return;
	}
	kk = (s128)64 * (s128)I2K_XOSC_HZ * (s128)p->num;
	fd = (s128)fs * (s128)p->den;
	step[0] = (s128)I2C_SLOT_FRAMES * (fd * k.d0 - kk);
	step[1] = (s128)I2C_SLOT_FRAMES * (fd * (k.d0 + 1) - kk);
	dm = k.d0;
	i2k_start(&k, dm);
	rng_state = 4242 + fs + late_every;
	/* START: the plan before the DMA runs, from slot 0 */
	i2k_plan(&k, mdl.kmem, n, 0, c.target_slots, model_link, &mdl, &first);
	nref = (u64)seconds * 10;
	for (s = 0; s < nref; s++) {
		double dt = 0.1 * (0.95 + (rng() % 1001) / 10000.0);
		u64 to, from;

		if (s == 0)
			dt = 0.05;
		else if (s % 97 == 96)
			dt += 0.1;
		if (late_every && s % late_every == late_every - 1)
			dt += 0.4;
		t += dt;
		to = (u64)(t * fs / I2C_SLOT_FRAMES);
		for (; gpos < to; gpos++) { /* the DMA: the slot at the divider on the wire, then its K block */
			s128 a;

			j = (u32)(gpos % n);
			e_true += step[dm - k.d0];
			a = e_true < 0 ? -e_true : e_true;
			if (a > peak)
				peak = a;
			if (mdl.kmem[j]) {
				dm = mdl.kmem[j];
				r->writes++;
			}
		}
		if (i2k_account(&k, mdl.kmem, n, gpos) || (s128)k.e != e_true || k.da != dm)
			r->exact_e = false;
		from = gpos + c.margin_slots;
		first = ~0ull;
		if (i2k_plan(&k, mdl.kmem, n, from, gpos + c.target_slots, model_link, &mdl, &first) && first < from)
			r->early_link = true;
	}
	r->peak = (double)peak / (double)kk;
	r->bound = (double)(k.band + (k.step[1] > -k.step[0] ? k.step[1] : -k.step[0])) / (double)kk;
	r->links = k.links;
	r->slots = gpos;
	r->err_ppt = (double)i2k_err_ppt(&k);
	CHECK(k.writes == r->writes, "%u: i2k counts %llu writes, the DMA ran %llu", fs, (unsigned long long)k.writes,
	      (unsigned long long)r->writes);
	CHECK(!k.fault, "%u: fault", fs);
}

static void test_steer(void)
{
	struct i2k_parent par[2];
	const char *pname[2] = { "plld_per", "xosc" };
	unsigned int i, j;

	parent_board(&par[0]);
	i2k_parent_xosc(&par[1]);
	for (j = 0; j < 2; j++) {
		for (i = 0; i < NRATES; i++) {
			struct i2k k;
			struct srun minute, hour, late;
			u32 fs = rates[i];

			if (i2k_init(&k, &par[j], fs, I2C_SLOT_FRAMES)) /* xosc above 384k: refused (test_table) */
				continue;
			run_stream(&par[j], fs, 60, 0, &minute);
			run_stream(&par[j], fs, 3600, 0, &hour);
			run_stream(&par[j], fs, 600, 23, &late);
			CHECK(minute.exact_e && hour.exact_e && late.exact_e, "%s at %u: E is not the model's", pname[j], fs);
			CHECK(!minute.early_link && !hour.early_link && !late.early_link, "%s at %u: a link within the DMA's reach", pname[j], fs);
			/* the peak: inside the band and one slot's step, the same for a minute and an hour, and under 0.1 frame */
			CHECK(minute.peak <= minute.bound && hour.peak <= hour.bound, "%s at %u: peak %.5f / %.5f frames over the bound %.5f",
			      pname[j], fs, minute.peak, hour.peak, hour.bound);
			CHECK(hour.peak < 0.1, "%s at %u: peak %.4f frames, not under 0.1", pname[j], fs, hour.peak);
			/* refills late past the plan's reach: stale K blocks run, E still exact and bounded (a frame) */
			CHECK(late.peak < 1.0, "%s at %u: with late refills the peak reached %.3f frames", pname[j], fs, late.peak);
			CHECK(hour.err_ppt < 1000 && hour.err_ppt > -1000, "%s at %u: %.0f ppt after an hour", pname[j], fs, hour.err_ppt);
			if (i2k_exact(&k))
				CHECK(hour.writes == 0 && hour.links == 0, "%s at %u: exact, yet %llu writes", pname[j], fs,
				      (unsigned long long)hour.writes);
			else
				CHECK(hour.writes > 0, "%s at %u: never steered", pname[j], fs);
			printf("steer %-8s %6u Hz: an hour: %6.3f register writes/s, %6.2f plan writes/s, peak %.4f frames (bound %.4f); "
			       "late refills: peak %.4f\n", pname[j], fs, (double)hour.writes / 3600, (double)hour.links / 3600, hour.peak,
			       hour.bound, late.peak);
		}
	}
}

/* ---------- account and plan, by hand ---------- */

static u32 nl;
static u32 lj[16], ld[16];
static void rec_link(void *ctx, u32 j, u32 div)
{
	(void)ctx;
	if (nl < 16) {
		lj[nl] = j;
		ld[nl] = div;
	}
	nl++;
}

static void test_rules(void)
{
	struct i2k_parent p;
	struct i2k k;
	u32 kd[8];
	u64 first = 0;
	s64 e;

	parent_board(&p);
	CHECK(!i2k_init(&k, &p, 44100, 256), "44100");
	CHECK(k.da == 0x109bb3 && k.ga == 0 && !k.fault, "the stream starts at d0, slot 0");
	CHECK(k.step[0] == 256 * k.w[0] && k.step[1] == 256 * k.w[1] && k.band == (s64)(k.k / 20), "steps and band");
	memset(kd, 0, sizeof(kd));
	/* three slots at d0, the third's K block to d0 + 1, one at d0 + 1 */
	kd[2] = k.d0 + 1;
	CHECK(!i2k_account(&k, kd, 8, 4), "account");
	CHECK(k.e == 3 * k.step[0] + k.step[1] && k.da == k.d0 + 1 && k.ga == 4 && k.writes == 1 && k.frames == 1024 &&
	      k.hi_frames == 256, "E %lld, da 0x%06x", (long long)k.e, k.da);
	CHECK(k.e_min == 3 * k.step[0] && k.e_max == 0, "extremes");
	/* behind or at ga: nothing */
	e = k.e;
	CHECK(!i2k_account(&k, kd, 8, 4) && !i2k_account(&k, kd, 8, 2) && k.e == e && k.ga == 4, "no slot twice");
	/* a lap: slot 2 again runs its K block (the entry as it stands) */
	kd[2] = 0;
	kd[3] = k.d0;
	CHECK(!i2k_account(&k, kd, 8, 12) && k.writes == 2 && k.da == k.d0, "a lap later: slot 11's entry ran");
	/* an entry that is neither divider: a fault (at the last slot counted too), and nothing after */
	kd[5] = 0x123456;
	CHECK(i2k_account(&k, kd, 8, 14) == -1 && k.fault, "a foreign divider faults");
	k.fault = false;
	k.ga = 12;
	k.da = k.d0;
	CHECK(i2k_account(&k, kd, 8, 14) == -1 && k.fault, "a foreign divider at the last slot faults");
	CHECK(i2k_account(&k, kd, 8, 20) == -1 && k.ga == 12, "nothing after a fault");
	/* too many laps */
	i2k_start(&k, k.d0);
	memset(kd, 0, sizeof(kd));
	CHECK(i2k_account(&k, kd, 8, 8ull * I2K_MAX_LAPS + 1) == -1 && k.fault, "more than I2K_MAX_LAPS laps");
	/* start at a divider that is neither: a fault */
	i2k_start(&k, k.d0 + 2);
	CHECK(k.fault, "start at a foreign divider");

	/* the plan: synthetic weights (w -1 and 3, one-frame slots, band 4): E at a slot's end decides the next slot's divider */
	i2k_start(&k, k.d0);
	k.step[0] = -1;
	k.step[1] = 3;
	k.band = 4;
	memset(kd, 0, sizeof(kd));
	nl = 0;
	/* E starts 0 at d0: -1 -2 -3 -4 -5 (below -4: d0 + 1 after slot 4) 3x: -2 1 4 7 (above 4: d0 after slot 8) ... */
	CHECK(i2k_plan(&k, kd, 8, 0, 8, rec_link, NULL, &first) == 1 && nl == 1 && lj[0] == 4 && ld[0] == k.d0 + 1 &&
	      first == 4 && kd[4] == k.d0 + 1, "the first change after slot 4: %u links, slot %u", nl, lj[0]);
	/* two changes: d0 + 1 after slot 4 (E -5), d0 after slot 8 (E 7); `first` is the earlier */
	{
		u32 kd16[16];

		memset(kd16, 0, sizeof(kd16));
		nl = 0;
		CHECK(i2k_plan(&k, kd16, 16, 0, 9, rec_link, NULL, &first) == 2 && first == 4 && lj[1] == 8 && ld[1] == k.d0,
		      "two changes: first %llu", (unsigned long long)first);
		k.links -= 2;
	}
	/* planned again, nothing changes */
	nl = 0;
	CHECK(i2k_plan(&k, kd, 8, 0, 8, rec_link, NULL, &first) == 0 && nl == 0, "a plan made again writes nothing");
	/* slot 4's link gone (memory below `from` is carried as it stands): E -6 after slot 5 at d0, -7 after 6: d0 + 1 at 6 */
	nl = 0;
	kd[4] = 0;
	CHECK(i2k_plan(&k, kd, 8, 6, 8, rec_link, NULL, &first) == 1 && nl == 1 && lj[0] == 6 && ld[0] == k.d0 + 1 && first == 6 &&
	      kd[4] == 0, "a plan from 6 over memory as it stands: %u links, slot %u", nl, lj[0]);
	k.links = 1;
	/* the plan's limits: from below ga, to past a lap: nothing */
	k.ga = 4;
	nl = 0;
	CHECK(i2k_plan(&k, kd, 8, 3, 8, rec_link, NULL, &first) == 0 && i2k_plan(&k, kd, 8, 5, 13, rec_link, NULL, &first) == 0 &&
	      nl == 0, "from below ga or a plan past a lap: refused");
	CHECK(k.links == 1, "links counted: %llu", (unsigned long long)k.links);
	/* above the band: d0 after the slot (E 3 at d0 + 1 + 3 = 6 > 4) */
	i2k_start(&k, k.d0 + 1);
	k.step[0] = -1;
	k.step[1] = 3;
	k.band = 4;
	memset(kd, 0, sizeof(kd));
	nl = 0;
	CHECK(i2k_plan(&k, kd, 8, 0, 2, rec_link, NULL, &first) == 1 && lj[0] == 1 && ld[0] == k.d0, "above the band: d0 after slot 1");
	/* an exact rate never links */
	i2k_parent_xosc(&p);
	CHECK(!i2k_init(&k, &p, 48000, 256) && i2k_exact(&k), "xosc 48000 exact");
	memset(kd, 0, sizeof(kd));
	nl = 0;
	CHECK(i2k_plan(&k, kd, 8, 0, 8, rec_link, NULL, &first) == 0 && nl == 0, "exact: no link");
	/* init refusals: a divider below 2 or above 4095, a rate of 0, slot_frames 0, an overflow */
	parent_board(&p);
	CHECK(i2k_init(&k, &p, 0, 256) == -1 && i2k_init(&k, &p, 44100, 0) == -1, "rate 0, slot_frames 0");
	CHECK(i2k_init(&k, &p, 30000000, 256) == -1, "a divider below 2");
	CHECK(i2k_init(&k, &p, 2000, 256) == -1, "a divider above 4095");
	p.num = ~0ull >> 8;
	CHECK(i2k_init(&k, &p, 44100, 256) == -1, "an overflow of 64 x 54 MHz x num");
}

/* the refusal of a fraction-0 d0 with a remainder, on numbers built for it: parent 54 MHz x num / den, R = d0 + 1/2 */
static void test_mash_off(void)
{
	struct i2k_parent p;
	struct i2k k;

	/* R = 64 x 54e6 x num / (fs x den); with fs = 3375000, den = 2048: R = num / 2; num = 24577: R = 0x3000 + 1/2 */
	p.num = 2 * 3 * 4096 + 1;
	p.den = 2048;
	CHECK(i2k_init(&k, &p, 3375000, 256) == -1, "d0 0x3000 with R = d0 + 1/2: refused");
	p.num = 2 * 3 * 4096;
	CHECK(!i2k_init(&k, &p, 3375000, 256) && i2k_exact(&k) && k.d0 == 0x3000, "R = 0x3000 exactly: taken, exact");
}

/* the rates the module offers under exact_clock=1: the clock driver's offer is D0's rate from the board's plld_per */
static void test_offer(void)
{
	struct i2k_parent p, x;
	unsigned int i;

	parent_board(&p);
	i2k_parent_xosc(&x);
	for (i = 0; i < NRATES; i++) {
		u64 want = 64ull * rates[i], off = (BOARD_PLLD_PER_HZ << 12) / i2c_cm_div(BOARD_PLLD_PER_HZ, want);

		CHECK(!i2k_offer(&p, BOARD_PLLD_PER_HZ, rates[i], off), "%u: the driver's offer %llu is steerable", rates[i],
		      (unsigned long long)off);
		CHECK(i2k_offer(&p, BOARD_PLLD_PER_HZ, rates[i], off + 1) == -1 && i2k_offer(&p, BOARD_PLLD_PER_HZ, rates[i], off - 1) == -1,
		      "%u: another offer is not D0's", rates[i]);
		if (rates[i] > 384000)
			CHECK(i2k_offer(&x, I2K_XOSC_HZ, rates[i], 27000000) == -1, "%u from xosc: refused", rates[i]);
	}
	CHECK(i2k_offer(&p, 0, 44100, 2822401) == -1, "no parent rate");
}

/* ---------- the deliberate offset (clk_test_steps) ---------- */

static void test_clk_test(void)
{
	static const s32 steps[] = { -100000, -2000, -500, -200, -100, -50, -10, -1, 1, 10, 50, 100, 200, 500, 2000, 100000 };
	struct i2k_parent par[2];
	const char *pname[2] = { "plld_per", "xosc" };
	unsigned int i, j, s;
	u32 div;
	s64 ppb;

	parent_board(&par[0]);
	i2k_parent_xosc(&par[1]);
	for (j = 0; j < 2; j++) {
		for (i = 0; i < NRATES; i++) {
			u32 fs = rates[i];
			u128 kk = (u128)64 * I2K_XOSC_HZ * par[j].num, fd = (u128)fs * par[j].den;
			u64 d0 = (u64)(kk / fd);

			for (s = 0; s < sizeof(steps) / sizeof(steps[0]); s++) {
				s64 dt = (s64)d0 + steps[s];
				int r = i2k_test(&par[j], fs, steps[s], &div, &ppb);
				bool range = dt < (2 << 12) || dt > (4095ll << 12);
				/* the exact offset in 128 bits: (kk - fd dt) x 1e9 / (fd dt), toward zero */
				s128 x = (s128)kk - (s128)fd * dt, want;

				if (range) {
					CHECK(r == I2K_TEST_RANGE && !div && !ppb, "%s %u %+d: no such divider: refused (%d)", pname[j], fs, steps[s], r);
					continue;
				}
				want = x * 1000000000 / ((s128)fd * dt);
				CHECK(div == (u32)dt && ppb == (s64)want, "%s %u %+d: div 0x%06x ppb %lld, want 0x%06llx %lld", pname[j], fs, steps[s],
				      div, (long long)ppb, (unsigned long long)dt, (long long)want);
				CHECK(r == ((ppb > 2000000 || ppb < -2000000) ? I2K_TEST_PPM : I2K_TEST_OK), "%s %u %+d: %lld ppb, result %d",
				      pname[j], fs, steps[s], (long long)ppb, r);
							/* a larger divider is a slower clock: positive steps below the stock offset */
				if (steps[s] > 0) {
					u32 d2;
					s64 p0;

					if (i2k_test(&par[j], fs, 0, &d2, &p0) == I2K_TEST_RANGE) /* xosc above 384k: D0 below 2.0 */
						continue;
					CHECK(ppb < p0 && d2 == d0, "%s %u %+d: slower than stock (%lld against %lld)", pname[j], fs, steps[s],
					      (long long)ppb, (long long)p0);
				}
			}
		}
	}
	/* by hand: one step at 352.8k is about 7.35 ppm, -50 about +370 ppm, +50 about -365 ppm (plld_per) */
	CHECK(!i2k_test(&par[0], 352800, -1, &div, &ppb) && ppb > 7340 + 3130 && ppb < 7360 + 3131, "352.8k -1: %lld ppb", (long long)ppb);
	CHECK(!i2k_test(&par[0], 352800, -50, &div, &ppb) && ppb > 368000 && ppb < 372000, "352.8k -50: %lld ppb", (long long)ppb);
	CHECK(!i2k_test(&par[0], 352800, 50, &div, &ppb) && ppb < -362000 && ppb > -366000, "352.8k +50: %lld ppb", (long long)ppb);
	/* the bound: at 768k (D0 0x00f424, 62500 steps) 125 steps is exactly 2000 ppm slow-side: allowed, 126 refused */
	CHECK(i2k_test(&par[0], 768000, 125, &div, &ppb) == I2K_TEST_OK && div == 0x00f424 + 125, "768k +125: %lld ppb", (long long)ppb);
	CHECK(i2k_test(&par[0], 768000, 126, &div, &ppb) == I2K_TEST_PPM && div == 0x00f424 + 126 && ppb < -2000000, "768k +126: refused");
	CHECK(i2k_test(&par[0], 768000, -125, &div, &ppb) == I2K_TEST_PPM && ppb > 2000000, "768k -125: %lld ppb, refused", (long long)ppb);
	CHECK(i2k_test(&par[0], 768000, -124, &div, &ppb) == I2K_TEST_OK, "768k -124: %lld ppb", (long long)ppb);
	/* no divider below 2.0 (xosc 384k: D0 0x2328) or above 4095.0; no rate, no parent */
	CHECK(i2k_test(&par[1], 384000, -(0x2328 - 0x2000) - 1, &div, &ppb) == I2K_TEST_RANGE, "xosc 384k: below 2.0");
	CHECK(i2k_test(&par[1], 384000, -(0x2328 - 0x2000), &div, &ppb) == I2K_TEST_PPM && div == 0x2000, "xosc 384k: 2.0 itself");
	CHECK(i2k_test(&par[0], 0, 1, &div, &ppb) == I2K_TEST_RANGE && i2k_test(&par[0], 44100, (s32)0x7fffffff, &div, &ppb) == I2K_TEST_RANGE,
	      "rate 0, a step past 4095.0");
	{
		struct i2k_parent z = { 0, 1 };

		CHECK(i2k_test(&z, 44100, 1, &div, &ppb) == I2K_TEST_RANGE, "parent 0");
	}
	/* each rate at some steps (DESIGN.md "The deliberate offset") */
	for (i = 0; i < NRATES; i++) {
		static const s32 tab[] = { -100, -50, -10, 10, 50, 100 };
		u32 fs = rates[i];

		if (fs != 352800 && fs != 384000 && fs != 705600 && fs != 768000)
			continue;
		printf("clk_test plld_per %6u Hz:", fs);
		for (s = 0; s < sizeof(tab) / sizeof(tab[0]); s++) {
			int r = i2k_test(&par[0], fs, tab[s], &div, &ppb);

			printf(" %+d: %+.1f ppm%s", tab[s], (double)ppb / 1000, r ? " (refused)" : "");
		}
		printf("\n");
	}
}

/* ---------- the reports ---------- */

static void test_reports(void)
{
	struct i2k_parent p;
	struct i2k k;

	parent_board(&p);
	CHECK(!i2k_init(&k, &p, 352800, 256), "352800");
	CHECK(i2k_uframes(&k, (s64)k.k) == 1000000, "one frame is 10^6 uframes: %lld", (long long)i2k_uframes(&k, (s64)k.k));
	CHECK(i2k_uframes(&k, -(s64)k.k * 3) == -3000000, "three frames behind");
	CHECK(i2k_uframes(&k, (s64)k.k / 4) >= 249999 && i2k_uframes(&k, (s64)k.k / 4) <= 250000, "a quarter frame: %lld",
	      (long long)i2k_uframes(&k, (s64)k.k / 4));
	/* E of one frame behind after 10^6 frames: the clock is 1 ppm slow, -10^6 ppt */
	k.e = (s64)k.k;
	k.frames = 1000000;
	CHECK(i2k_err_ppt(&k) == -1000000, "1 ppm slow: %lld ppt", (long long)i2k_err_ppt(&k));
	k.e = -(s64)k.k;
	CHECK(i2k_err_ppt(&k) == 1000000, "1 ppm fast: %lld ppt", (long long)i2k_err_ppt(&k));
	k.frames = 0;
	CHECK(i2k_err_ppt(&k) == 0, "no frames: 0");
	CHECK(i2k_fb_q16(44100) == 361267 && i2k_fb_q16(48000) == 393216 && i2k_fb_q16(768000) == 6291456, "fb_q16 %u %u %u",
	      i2k_fb_q16(44100), i2k_fb_q16(48000), i2k_fb_q16(768000));
	CHECK(i2k_fb_q16(48000) == i2c_fb_q16(I2K_XOSC_HZ, 0x011940), "fb_q16 against i2c_fb_q16 at an exact divider");
	CHECK(i2k_share_ppm(&k) == 425920, "352800's share: %u", i2k_share_ppm(&k));
}

int main(void)
{
	test_parent();
	test_table();
	test_rules();
	test_mash_off();
	test_offer();
	test_reports();
	test_clk_test();
	test_steer();
	printf("I2SCLK checks=%d failures=%d\n", checks, failures);
	return failures ? 1 : 0;
}
