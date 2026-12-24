// SPDX-License-Identifier: GPL-2.0-only
/*
 * test_trcore.c: the host unit tests of the timed-release module's logic (trcore.h says what each function is).
 * Each function has its own proof, and a simulated stream runs the refill exactly as the module does (trc_refill with the
 * module's slot rules) against a model of the device that plays one packet per microframe and reads the packets' bytes from
 * the simulated buffer when their transfer completes: every frame the producer wrote must come out once, in order, with
 * silence only where an underrun was counted. test.sh runs this, then each planted error of trcore.c, which must fail it.
 * Exit 0: every check passed; 1: a check failed (its line says which).
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>
#include "../trcore.h"
#include "../include/zfrelease.h"

/* the contract's layout, as the module and the receiver compile it (the header asserts it only for C++ and the kernel) */
_Static_assert(sizeof(struct zfrelease_ctl) == ZFRELEASE_CTL_BYTES, "zfrelease_ctl is one page");
_Static_assert(offsetof(struct zfrelease_ctl, wr) == 2048, "the producer's half starts at 2048");
_Static_assert(offsetof(struct zfrelease_ctl, fb_errors) == 144 && offsetof(struct zfrelease_ctl, rd_seq) == 152,
	       "rd_seq follows the counters");
_Static_assert(offsetof(struct zfrelease_ctl, queued) % 8 == 0 && offsetof(struct zfrelease_ctl, rd) % 8 == 0 &&
		       offsetof(struct zfrelease_ctl, rd_ns) % 8 == 0 && offsetof(struct zfrelease_ctl, fb_ns) % 8 == 0,
	       "64-bit fields at natural alignment");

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

static const u32 rates[] = { 44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000 };
#define NRATES (sizeof(rates) / sizeof(rates[0]))
#define TOL 10000u /* the module's feedback tolerance: 1 % */
#define MB4 (4u << 20)

/* ---------- per-function proofs ---------- */

static void test_nominal(void)
{
	unsigned i;

	for (i = 0; i < NRATES; i++) {
		u64 q = trc_nominal_q16(rates[i]);

		/* the largest 16.16 value not above rate / 8000 */
		CHECK(q * 8000 <= (u64)rates[i] << 16 && (q + 1) * 8000 > (u64)rates[i] << 16, "nominal of %u: 0x%llx", rates[i],
		      (unsigned long long)q);
	}
	CHECK(trc_nominal_q16(768000) == 0x600000, "768k is exactly 96 frames a microframe: 0x%x", trc_nominal_q16(768000));
	CHECK(trc_nominal_q16(705600) == 5780275, "705.6k: 88.2 x 65536 rounded down: %u", trc_nominal_q16(705600));
	CHECK(trc_nominal_q16(44100) == 361267, "44.1k: 5.5125 x 65536 rounded down: %u", trc_nominal_q16(44100));
}

static void test_fb_valid(void)
{
	unsigned i;

	for (i = 0; i < NRATES; i++) {
		u32 nom = trc_nominal_q16(rates[i]);
		u32 d = (u32)((u64)nom * TOL / 1000000);

		CHECK(trc_fb_valid(nom, nom, TOL), "the nominal value of %u", rates[i]);
		CHECK(trc_fb_valid(nom, nom - d, TOL) && trc_fb_valid(nom, nom + d, TOL), "the edges (+-%u) of %u", d, rates[i]);
		CHECK(!trc_fb_valid(nom, nom - d - 1, TOL) && !trc_fb_valid(nom, nom + d + 1, TOL), "just outside (+-%u) of %u",
		      d + 1, rates[i]);
		CHECK(!trc_fb_valid(nom, 0, TOL), "zero (a packet the device has not written) at %u", rates[i]);
		CHECK(!trc_fb_valid(nom, 0xffffffffu, TOL), "all ones at %u", rates[i]);
	}
	/* a real DAC's reading at 768k during a play: 0x5fff90, -18 ppm */
	CHECK(trc_fb_valid(0x600000, 0x5fff90, TOL), "a DAC's measured 768k reading");
	CHECK(!trc_fb_valid(0x600000, 0x5fff90, 10), "a 10 ppm window refuses -18 ppm");
}

/* a feedback transfer's packets as its completion left them; each test starts from n good packets */
#define FBN 10
static void fb_fill(struct trc_fb_pkt *p, u32 nom)
{
	u32 i;

	for (i = 0; i < FBN; i++) {
		p[i].status = 0;
		p[i].actual = 4;
		p[i].v = nom + i; /* each a different plausible value: the index taken is visible */
	}
}

/* the packets from k on never ran: usbcore's initial status, no bytes, nothing written */
static void fb_unrun(struct trc_fb_pkt *p, u32 k)
{
	for (; k < FBN; k++) {
		p[k].status = -EXDEV;
		p[k].actual = 0;
		p[k].v = 0;
	}
}

static void test_fb_harvest(void)
{
	static const int cancels[] = { -ENOENT, -ECONNRESET, -ESHUTDOWN };
	static const int others[] = { 0, -EXDEV, -EPROTO, -EPIPE, -EOVERFLOW, -ECOMM, -EINVAL };
	u32 nom = trc_nominal_q16(768000), e;
	struct trc_fb_pkt p[FBN];
	unsigned c;
	int k;

	for (c = 0; c < 3; c++)
		CHECK(trc_cancel_status(cancels[c]), "%d is a cancel's status", cancels[c]);
	for (c = 0; c < sizeof(others) / sizeof(others[0]); c++)
		CHECK(!trc_cancel_status(others[c]), "%d is not a cancel's status", others[c]);

	/* a transfer that completed: every packet good, the newest taken */
	fb_fill(p, nom);
	k = trc_fb_harvest(p, FBN, 0, nom, TOL, &e);
	CHECK(k == FBN - 1 && e == 0, "all good: the last packet, no error (got %d, %u)", k, e);
	e = 99;
	k = trc_fb_harvest(p, 0, 0, nom, TOL, &e);
	CHECK(k == -1 && e == 0, "no packets: nothing taken, nothing counted (got %d, %u)", k, e);

	/* each kind of bad packet counts once, and the newest good one is still taken */
	fb_fill(p, nom);
	p[2].status = -EPROTO;        /* an error status with a good value in it */
	p[4].actual = 2;              /* too short */
	p[6].v = nom + nom / 50;      /* 2 %: implausible */
	p[9].v = 0;                   /* not written */
	k = trc_fb_harvest(p, FBN, 0, nom, TOL, &e);
	CHECK(k == 8 && e == 4, "four bad packets counted, the newest good one (8) taken (got %d, %u)", k, e);

	/* a transfer that completed (status 0) with missed intervals at its end: every one of them counts */
	fb_fill(p, nom);
	fb_unrun(p, 6);
	k = trc_fb_harvest(p, FBN, 0, nom, TOL, &e);
	CHECK(k == 5 && e == 4, "status 0: the -EXDEV tail is four missed intervals (got %d, %u)", k, e);

	/* killed (STOP, or after a failure) or flushed: the tail that never ran is not a failure */
	for (c = 0; c < 3; c++) {
		fb_fill(p, nom);
		fb_unrun(p, 6);
		k = trc_fb_harvest(p, FBN, cancels[c], nom, TOL, &e);
		CHECK(k == 5 && e == 0, "cancelled (%d): the unrun tail is not counted, packet 5 taken (got %d, %u)", cancels[c], k, e);
		fb_unrun(p, 0);
		k = trc_fb_harvest(p, FBN, cancels[c], nom, TOL, &e);
		CHECK(k == -1 && e == 0, "cancelled (%d) before any packet ran: nothing (got %d, %u)", cancels[c], k, e);
	}
	/* in a cancelled transfer every packet up to the last one that ran counts as it would have */
	fb_fill(p, nom);
	fb_unrun(p, 6);
	p[2].status = -EXDEV; /* a missed interval before packets that ran */
	p[2].actual = 0;
	p[2].v = 0;
	p[4].status = -EPROTO;
	k = trc_fb_harvest(p, FBN, -ENOENT, nom, TOL, &e);
	CHECK(k == 5 && e == 2, "killed: the missed interval and the error before the tail count (got %d, %u)", k, e);
	/* the tail ends at the last packet the controller touched: an error status with bytes, or status 0 with none */
	fb_fill(p, nom);
	fb_unrun(p, 6);
	p[7].actual = 4; /* -EXDEV with bytes: it ran */
	k = trc_fb_harvest(p, FBN, -ENOENT, nom, TOL, &e);
	CHECK(k == 5 && e == 2, "killed: -EXDEV with bytes ran; it and the missed one before it count (got %d, %u)", k, e);
	fb_fill(p, nom);
	fb_unrun(p, 6);
	p[8].status = 0; /* status 0, no bytes: it ran, short */
	k = trc_fb_harvest(p, FBN, -ECONNRESET, nom, TOL, &e);
	CHECK(k == 5 && e == 3, "killed: status 0 without bytes ran; it and the two before it count (got %d, %u)", k, e);

	/* a transfer that failed (a status that is not a cancel's): never nothing, and its unrun tail counts */
	fb_fill(p, nom);
	k = trc_fb_harvest(p, FBN, -EPROTO, nom, TOL, &e);
	CHECK(k == FBN - 1 && e == 1, "failed, every packet good: one counted, the reading still taken (got %d, %u)", k, e);
	fb_fill(p, nom);
	p[1].status = -EPROTO;
	p[3].status = -EPROTO;
	k = trc_fb_harvest(p, FBN, -EPIPE, nom, TOL, &e);
	CHECK(k == FBN - 1 && e == 2, "failed with two bad packets: two, not three (got %d, %u)", k, e);
	fb_fill(p, nom);
	fb_unrun(p, 6);
	k = trc_fb_harvest(p, FBN, -EXDEV, nom, TOL, &e);
	CHECK(k == 5 && e == 4, "failed (-EXDEV, not a cancel): the -EXDEV tail counts (got %d, %u)", k, e);
}

/* the floor of (acc0 + npk x fb) / 65536: what npk packets must carry in total when no packet is capped */
static u64 exact_total(u32 acc0, u32 fb, u32 npk)
{
	return ((u64)acc0 + (u64)npk * fb) >> 16;
}

static void test_schedule(void)
{
	static u16 n[8000], m[8000];
	unsigned i, r, j;
	u32 acc, acc2;
	u64 s;

	for (r = 0; r < NRATES; r++) {
		u32 fbs[3] = { trc_nominal_q16(rates[r]), trc_nominal_q16(rates[r]) * 101 / 100, trc_nominal_q16(rates[r]) * 99 / 100 };

		for (j = 0; j < 3; j++) {
			u32 fb = fbs[j], lo = fb >> 16;

			if (lo + 1 > 97)
				continue; /* above the cap: test_schedule_cap */
			acc = 0x1234;
			s = trc_schedule(&acc, fb, 97, 8000, n);
			CHECK(s == exact_total(0x1234, fb, 8000), "rate %u fb 0x%x: 8000 packets carry %llu, want %llu", rates[r], fb,
			      (unsigned long long)s, (unsigned long long)exact_total(0x1234, fb, 8000));
			CHECK(acc == (u32)((0x1234 + (u64)8000 * fb) & 0xffff), "rate %u: the fraction left over", rates[r]);
			for (i = 0; i < 8000; i++)
				if (n[i] != lo && n[i] != lo + 1)
					break;
			CHECK(i == 8000, "rate %u: packet %u carries %u, not %u or %u", rates[r], i, i < 8000 ? n[i] : 0, lo, lo + 1);
			/* the accumulator carries across transfers: ten calls of 800 give the same sizes as one of 8000 */
			acc2 = 0x1234;
			for (i = 0; i < 10; i++)
				trc_schedule(&acc2, fb, 97, 800, m + 800 * i);
			CHECK(acc2 == acc && !memcmp(n, m, sizeof(n)), "rate %u: ten transfers of 800 differ from one of 8000", rates[r]);
		}
	}
	/* 768k nominal: 96 every packet; 705.6k nominal: 88.2 a packet, 1 s carries 705599 or 705600 frames */
	acc = 0;
	s = trc_schedule(&acc, 0x600000, 97, 800, n);
	for (i = 0; i < 800 && n[i] == 96; i++)
		;
	CHECK(i == 800 && s == 76800 && acc == 0, "768k: every packet 96 frames, a transfer 76800 (got %llu)", (unsigned long long)s);
	acc = 0;
	s = trc_schedule(&acc, trc_nominal_q16(705600), 97, 8000, n);
	CHECK(s == 705599, "705.6k nominal: 8000 packets carry %llu, want 705599 (the 16.16 value is rounded down)",
	      (unsigned long long)s);
	acc = 0xffff;
	s = trc_schedule(&acc, 0, 97, 10, n);
	CHECK(s == 0 && acc == 0xffff, "feedback 0 sends nothing and keeps the fraction");
}

static void test_schedule_cap(void)
{
	static u16 n[800];
	u32 acc = 0, i;
	u64 s = trc_schedule(&acc, (97u + 5) << 16, 97, 800, n);

	for (i = 0; i < 800 && n[i] == 97; i++)
		;
	CHECK(i == 800 && s == 97u * 800, "a value above the cap gives the cap, 97 frames a packet (packet %u: %u)", i,
	      i < 800 ? n[i] : 0);
	acc = 0;
	s = trc_schedule(&acc, (97u << 16) + 0xffff, 97, 800, n);
	for (i = 0; i < 800 && n[i] <= 97; i++)
		;
	CHECK(i == 800, "never above the cap (packet %u)", i);
	acc = 0;
	s = trc_schedule(&acc, 97u << 16, 97, 800, n);
	CHECK(s == 97u * 800, "exactly the cap is not cut: %llu", (unsigned long long)s);
}

static void test_need_max(void)
{
	static u16 n[800];
	unsigned r;

	for (r = 0; r < NRATES; r++) {
		u32 nom = trc_nominal_q16(rates[r]);
		u32 fbmax = nom + (u32)((u64)nom * TOL / 1000000);
		u64 nm = trc_need_max(800, nom, TOL, 97), worst = 0;
		u32 a0[3] = { 0, 0x8000, 0xffff }, k;

		for (k = 0; k < 3; k++) {
			u32 acc = a0[k];
			u64 s = trc_schedule(&acc, fbmax, 97, 800, n);

			if (s > worst)
				worst = s;
		}
		CHECK(worst <= nm, "rate %u: a transfer may need %llu, need_max says %llu", rates[r], (unsigned long long)worst,
		      (unsigned long long)nm);
		CHECK(nm - worst <= 1, "rate %u: need_max %llu is more than one frame above the worst case %llu", rates[r],
		      (unsigned long long)nm, (unsigned long long)worst);
	}
	CHECK(trc_need_max(800, (120u << 16), TOL, 97) == 800u * 97, "need_max never above the cap");
}

static void test_geom(void)
{
	struct trc_geom g;

	CHECK(trc_geom_init(&g, MB4, 4096, 8, 776, 3 * 800 * 97) == 0, "the Holo Red at S32: 4 MB, 776-byte packets");
	CHECK(g.max_frames == 97 && g.frame_bytes == 8, "S32: 97 frames of 8 bytes");
	CHECK(g.ring_bytes == MB4 - 4096 && g.guard_off == g.ring_bytes, "S32: the ring is all but the last page (%u)", g.ring_bytes);
	CHECK(g.zero_off == MB4 - 776 && g.guard_off + 776 <= g.zero_off, "S32: guard then silence in the last page (zero at %u)",
	      g.zero_off);
	CHECK(trc_ring_frames(&g) == 523776, "S32: 523776 frames (742 ms at 705.6k)");
	CHECK(trc_geom_init(&g, MB4, 4096, 4, 388, 3 * 800 * 97) == 0 && g.max_frames == 97 && g.ring_bytes == MB4 - 4096 &&
		      g.zero_off == MB4 - 388,
	      "the Holo Red at S16: 388-byte packets");
	CHECK(trc_geom_init(&g, 7 * 4096, 4096, 8, 776, 0) == 0 && g.ring_bytes == 6 * 4096, "a small ring");
	CHECK(trc_geom_init(&g, MB4, 4096, 8, 776, 523776 / 2 + 1) != 0, "refused: what is in flight could span half a lap");
	CHECK(trc_geom_init(&g, MB4, 4096, 8, 776, 523776 / 2) == 0, "accepted: exactly half a lap");
	CHECK(trc_geom_init(&g, MB4, 1024, 8, 776, 0) != 0, "refused: guard and silence do not fit the last page");
	CHECK(trc_geom_init(&g, MB4 + 8, 4096, 8, 776, 0) != 0, "refused: not a page multiple");
	CHECK(trc_geom_init(&g, 4096, 4096, 8, 776, 0) != 0, "refused: no ring");
	CHECK(trc_geom_init(&g, MB4, 4096, 0, 776, 0) != 0, "refused: no frame size");
	CHECK(trc_geom_init(&g, MB4, 4096, 8, 4, 0) != 0, "refused: a packet smaller than a frame");
	CHECK(trc_geom_init(&g, 3 * 4096, 4096, 24, 776, 0) == 0 && g.ring_bytes % 24 == 0 && g.ring_bytes == 8184,
	      "a frame size that does not divide the page: the ring is cut to whole frames (%u)", g.ring_bytes);
	CHECK(trc_geom_init(&g, MB4, 4096, 8, 776, 0) == 0 && g.ring_off == 0, "xHCI: the ring from the buffer's start");
	/* dwc_otg: one page of lead areas below the ring */
	CHECK(trc_geom_init_at(&g, 4096, MB4, 4096, 8, 776, 3 * 800 * 97) == 0 && g.ring_off == 4096 && g.ring_bytes == MB4 - 2 * 4096 &&
		      g.guard_off == 4096 + g.ring_bytes && g.zero_off == MB4 - 776 && g.guard_off + 776 <= g.zero_off,
	      "dwc_otg: the ring from page 1 (%u bytes), guard and silence in the last page", g.ring_bytes);
	CHECK(trc_frame_off(&g, 0) == 4096 && trc_frame_off(&g, trc_ring_frames(&g)) == 4096 && trc_frame_off(&g, 3) == 4096 + 24,
	      "dwc_otg: frame 0 at the ring's start, a lap later too");
	CHECK(trc_geom_init_at(&g, 100, MB4, 4096, 8, 776, 0) != 0, "refused: a ring that does not start on a page");
	CHECK(trc_geom_init_at(&g, MB4 - 4096, MB4, 4096, 8, 776, 0) != 0, "refused: no room for a ring after the lead areas");
}

static void test_frame_off(void)
{
	struct trc_geom g;
	u32 rf;

	trc_geom_init(&g, MB4, 4096, 8, 776, 0);
	rf = trc_ring_frames(&g);
	CHECK(trc_frame_off(&g, 0) == 0 && trc_frame_off(&g, 1) == 8, "frames 0 and 1");
	CHECK(trc_frame_off(&g, rf - 1) == g.ring_bytes - 8, "the last frame of the ring");
	CHECK(trc_frame_off(&g, rf) == 0 && trc_frame_off(&g, rf + 3) == 24, "a lap later");
	CHECK(trc_frame_off(&g, (u64)rf * 1000003 + 77) == 77 * 8, "a million laps later (u64 indices never wrap)");
	CHECK(trc_frame_off(&g, (1ull << 40) + 5) == (u32)(((1ull << 40) + 5) % rf) * 8, "2^40 + 5");
}

static void test_wr_eff(void)
{
	bool bad;

	CHECK(trc_wr_eff(500, 400, 300, 1000, &bad) == 500 && !bad, "inside");
	CHECK(trc_wr_eff(400, 400, 300, 1000, &bad) == 400 && !bad, "equal to queued");
	CHECK(trc_wr_eff(1300, 400, 300, 1000, &bad) == 1300 && !bad, "exactly a ring ahead of rd");
	CHECK(trc_wr_eff(1301, 400, 300, 1000, &bad) == 1300 && bad, "past rd + ring: clamped and counted");
	CHECK(trc_wr_eff(399, 400, 300, 1000, &bad) == 400 && bad, "below queued (moved back): clamped and counted");
	CHECK(trc_wr_eff(~0ull, 400, 300, 1000, &bad) == 1300 && bad, "garbage");
}

static void test_start_ok(void)
{
	CHECK(trc_start_ok(true, 100, 100, 5, 0), "enough frames, no time set");
	CHECK(!trc_start_ok(true, 99, 100, 5, 0), "one frame short");
	CHECK(!trc_start_ok(true, 100, 100, 5, 6), "frames, too early");
	CHECK(trc_start_ok(true, 100, 100, 6, 6), "frames, on time");
	CHECK(!trc_start_ok(true, 0, 100, 10, 6), "on time, no frames");
	CHECK(!trc_start_ok(false, 1000, 100, 10, 0), "everything but a feedback reading: no data at the nominal rate");
}

static void test_decide(void)
{
	CHECK(trc_decide(100, 100, 0, 2, false) == TRC_FULL, "enough: full");
	CHECK(trc_decide(1000, 100, 2, 2, false) == TRC_FULL, "enough with the queue full: full");
	CHECK(trc_decide(99, 100, 2, 2, false) == TRC_DEFER, "short, the queue reaches the next refill: wait");
	CHECK(trc_decide(99, 100, 1, 2, false) == TRC_UNDERRUN, "short, the queue would run out: send with silence");
	CHECK(trc_decide(0, 100, 0, 2, false) == TRC_UNDERRUN, "nothing, the queue empty: silence");
	CHECK(trc_decide(0, 100, 0, 2, true) == TRC_DONE, "draining, nothing left: done");
	CHECK(trc_decide(50, 100, 0, 2, true) == TRC_DRAIN, "draining, a partial transfer");
	CHECK(trc_decide(100, 100, 2, 2, true) == TRC_FULL, "draining, a full transfer");
}

/* trc_build's packets for a given state, checked one by one */
static void test_build(void)
{
	static u16 n[800];
	static struct trc_pkt pk[800];
	struct trc_stream st;
	struct trc_plan p;
	u32 i, sum = 0, rf;

	memset(&st, 0, sizeof(st));
	trc_geom_init(&st.g, MB4, 4096, 8, 776, 3 * 800 * 97);
	rf = trc_ring_frames(&st.g);
	st.npk = 800;
	st.min_inflight = 2;
	/* a full transfer at 768k from frame 1000: 800 packets of 96 frames, back to back in the ring */
	st.queued = 1000;
	trc_build(&st, 1000 + 76800, 2, false, 0x600000, n, pk, &p);
	CHECK(p.act == TRC_FULL && p.npk == 800 && p.real_frames == 76800 && p.short_frames == 0 && p.guard_len == 0 && p.need == 76800,
	      "a full transfer: act %d npk %u real %u", p.act, p.npk, p.real_frames);
	for (i = 0; i < 800; i++)
		if (pk[i].offset != (1000 + 96 * i) * 8 || pk[i].length != 96 * 8)
			break;
	CHECK(i == 800, "packet %u of a full transfer is at %u", i, i < 800 ? pk[i].offset : 0);
	CHECK(st.queued == 1000 && st.acc == 0, "build changes nothing");
	trc_commit(&st, &p);
	CHECK(st.queued == 1000 + 76800 && st.underrun_events == 0, "commit moves queued");

	/* the fraction carries from transfer to transfer: two transfers at 705.6k equal one schedule of 1600 packets */
	{
		static u16 n2[1600];
		u32 acc = 0, fb = trc_nominal_q16(705600);
		u64 want = trc_schedule(&acc, fb, 97, 1600, n2), got;

		st.queued = 0;
		st.acc = 0;
		trc_build(&st, 1000000, 0, false, fb, n, pk, &p);
		got = p.need;
		trc_commit(&st, &p);
		CHECK(st.acc == p.acc_after && st.acc != 0, "commit keeps the fraction (0x%x)", st.acc);
		trc_build(&st, 1000000, 1, false, fb, n, pk, &p);
		got += p.need;
		trc_commit(&st, &p);
		CHECK(got == want && st.acc == acc && st.queued == want, "two transfers carry %llu, one schedule %llu",
		      (unsigned long long)got, (unsigned long long)want);
	}
	/* across the ring's end: the packet that straddles keeps its offset and runs into the guard */
	st.queued = rf - 100;
	st.acc = 0;
	trc_build(&st, st.queued + 76800, 0, false, 0x600000, n, pk, &p);
	CHECK(p.act == TRC_FULL && pk[1].offset == (rf - 4) * 8 && pk[1].length == 96 * 8, "the straddling packet at %u",
	      pk[1].offset);
	CHECK(p.guard_len == 92 * 8, "its 92 frames past the end are the guard's: %u bytes", p.guard_len);
	CHECK(pk[2].offset == 92 * 8, "the next packet starts after them, at %u", pk[2].offset);
	/* a packet that ends exactly at the ring's end needs no guard */
	st.queued = rf - 96;
	trc_build(&st, st.queued + 76800, 0, false, 0x600000, n, pk, &p);
	CHECK(p.guard_len == 0 && pk[1].offset == 0, "a packet ending at the ring's end: no guard (%u)", p.guard_len);

	/* an underrun: 1000 frames there, the queue about to run out: 10 packets of 96, one cut to 40, silence after */
	st.queued = 5000;
	st.acc = 0;
	trc_build(&st, 6000, 1, false, 0x600000, n, pk, &p);
	CHECK(p.act == TRC_UNDERRUN && p.npk == 800 && p.real_frames == 1000 && p.short_frames == 76800 - 1000,
	      "underrun: act %d real %u short %u", p.act, p.real_frames, p.short_frames);
	CHECK(pk[10].offset == 5960 * 8 && pk[10].length == 40 * 8, "the cut packet: 40 frames at %u (%u bytes)", pk[10].offset,
	      pk[10].length);
	for (i = 11; i < 800; i++)
		if (pk[i].offset != st.g.zero_off || pk[i].length != 96 * 8)
			break;
	CHECK(i == 800, "silence at the schedule's size from packet 11 on (packet %u)", i);
	trc_commit(&st, &p);
	CHECK(st.queued == 6000 && st.underrun_events == 1 && st.underrun_frames == 75800, "an underrun is counted");

	/* the same short ring with the queue holding: wait */
	trc_build(&st, 6500, 2, false, 0x600000, n, pk, &p);
	CHECK(p.act == TRC_DEFER && p.npk == 0, "short with two in flight: deferred");
	trc_commit(&st, &p);
	CHECK(st.queued == 6000 && st.underrun_events == 1, "a deferral changes nothing");

	/* draining: the 500 frames left in 6 packets, the last cut, then silence to the transfer's end (CONTRACT.md "Stopping") */
	trc_build(&st, 6500, 2, true, 0x600000, n, pk, &p);
	for (i = 0; i < 6; i++)
		sum += pk[i].length / 8;
	for (i = 6; i < p.npk && pk[i].offset == st.g.zero_off; i++)
		;
	CHECK(p.act == TRC_DRAIN && p.npk == 800 && p.real_frames == 500 && sum == 500 && pk[5].length == 20 * 8 && i == 800,
	      "drain: act %d npk %u real %u sum %u, silence from packet 6 to %u", p.act, p.npk, p.real_frames, sum, i);
	trc_commit(&st, &p);
	CHECK(st.queued == 6500 && st.underrun_events == 1, "draining is not an underrun");
	trc_build(&st, 6500, 1, true, 0x600000, n, pk, &p);
	CHECK(p.act == TRC_DONE && p.npk == 0, "drained: done");
	/* draining with the ring ending on a packet boundary: three ring packets, then silence; and no deferral while draining */
	st.queued = 7000;
	trc_build(&st, 7000 + 96 * 3, 2, true, 0x600000, n, pk, &p);
	CHECK(p.act == TRC_DRAIN && p.npk == 800 && p.real_frames == 288 && pk[2].offset != st.g.zero_off && pk[3].offset == st.g.zero_off,
	      "drain on a packet boundary: act %d real %u", p.act, p.real_frames);
}

/* ---------- the two DACs' descriptors (the module reads them at bind) ---------- */

/* a real DAC, the Holo Audio Red (152a:87c0): its first configuration, with its device descriptor, as sysfs gives them */
static const char red_hex[] =
	"12010002ef0201402a15c08720300103000209021c01030100c000080b00020100200009040000000101200309240100020848000008240a"
	"290307000908240b2801290308112402020101002802000000000b0000061224060a020f0000000f0000000f000000000c2403140103000a"
	"280000000904010000010220040904010102010220041024010200010100000002000000000b062402010418070501050803010825010000"
	"020800070581110400040904010202010220041024010200010100000002000000000b062402010210070501058401010825010000020800"
	"070581110400040904010302010220041024010200010000008002000000000b062402010420070501050803010825010000020800070581"
	"110400040904020000fe01010a092107fa0040001001";
/* a USB converter (a "DDC") with an XMOS chip (20b1:3033), behind a Pi 3's dwc_otg; the dump ends 9
 * bytes short of wTotalLength, inside interface 3 (HID), which the walk below stops at */
static const char ddc_hex[] =
	"12010002ef020140b1203330110c0103020209023501040100c000080b00020100200009040000000101200309240100020848000008240a"
	"290307000908240b2801290308112402020101002802000000000b0000061224060a020f0000000000000000000000000c2403140103000a"
	"280000000904010000010220040904010102010220041024010200010100000002000000000b062402010420070501050803010825010000"
	"020800070581110400040904010202010220041024010200010100000002000000000b062402010418070501050803010825010000020800"
	"070581110400040904010302010220041024010200010000008002000000000b062402010420070501050803010825010000020800070581"
	"110400040904020000fe01010a092107fa004000100109040300010300000e09211001000122";

static u32 unhex(const char *h, u8 *b)
{
	u32 n = 0;
	unsigned v;

	while (h[0] && h[1] && sscanf(h, "%2x", &v) == 1) {
		b[n++] = (u8)v;
		h += 2;
	}
	return n;
}

/* what usbcore and the module's bind do with a configuration: each altsetting of interface ifn, its class-specific descriptors
 * (`extra`: those between the interface descriptor and its first endpoint) parsed by trc_alt_parse_cs, its isochronous
 * endpoints as zfr_find_alts reads them. Returns the altsettings found; *cs_bad counts those trc_alt_parse_cs refused. */
static u32 cfg_alts(const u8 *b, u32 len, u8 ifn, struct trc_alt *a, u32 max, u32 *cs_bad)
{
	u32 n = 0, o = 0, ext = 0, extlen = 0;
	int cur = -1;

	*cs_bad = 0;
	while (o + 2 <= len && b[o] >= 2 && o + b[o] <= len) {
		const u8 *d = b + o;

		if (d[1] == 4 || d[1] == 5 || d[1] == 2) { /* an interface, endpoint or configuration ends the altsetting's extra */
			if (cur >= 0 && ext && a[cur].num != 0xff) {
				if (trc_alt_parse_cs(b + ext, extlen, &a[cur]))
					(*cs_bad)++;
				ext = 0;
			}
		}
		if (d[1] == 4) {
			cur = -1;
			if (d[2] == ifn && n < max) {
				cur = (int)n++;
				memset(&a[cur], 0, sizeof(a[cur]));
				a[cur].num = d[3];
				ext = o + d[0];
				extlen = 0;
			}
		} else if (d[1] == 5 && cur >= 0 && (d[3] & 3) == 1) {
			u16 mp = (u16)((d[4] | d[5] << 8) & 0x7ff);
			u16 iv = (u16)(1u << ((d[6] < 1 ? 1 : d[6] > 16 ? 16 : d[6]) - 1));

			if (d[2] & 0x80) {
				a[cur].fep = d[2] & 0x0f;
				a[cur].fmax = mp;
				a[cur].finterval = iv;
			} else {
				a[cur].dep = d[2] & 0x0f;
				a[cur].dmax = mp;
				a[cur].dinterval = iv;
			}
		} else if (cur >= 0 && ext) {
			extlen += d[0];
		}
		o += d[0];
	}
	if (cur >= 0 && ext && trc_alt_parse_cs(b + ext, extlen, &a[cur]))
		(*cs_bad)++;
	return n;
}

static void test_alts(void)
{
	static u8 b[1024];
	struct trc_alt a[8], x;
	u32 len, n, bad, sub;
	int i32, i16;

	/* the Holo Red: alt 1 S32 (24 bits in 4 bytes, 776-byte packets), alt 2 S16 (388), alt 3 raw data */
	len = unhex(red_hex, b);
	n = cfg_alts(b, len, 1, a, 8, &bad);
	CHECK(len == 302 && n == 4 && bad == 1, "the Holo Red: %u bytes, %u altsettings of interface 1, %u without a format (alt 0)", len, n, bad);
	i32 = trc_alt_pick(a, n, 4, 4096, 0);
	i16 = trc_alt_pick(a, n, 2, 4096, 0);
	CHECK(i32 >= 0 && a[i32].num == 1 && a[i32].bits == 24 && a[i32].dmax == 776 && a[i32].dep == 1 && a[i32].fep == 1,
	      "the Holo Red's S32 altsetting is 1 (got %d)", i32 >= 0 ? a[i32].num : -1);
	CHECK(i16 >= 0 && a[i16].num == 2 && a[i16].bits == 16 && a[i16].dmax == 388, "the Holo Red's S16 altsetting is 2 (got %d)",
	      i16 >= 0 ? a[i16].num : -1);
	CHECK(i32 >= 0 && a[i32].finterval == 8 && a[i32].fmax == 4 && a[i32].dinterval == 1, "the Holo Red: feedback every 8 microframes, data every one");
	CHECK(a[3].num == 3 && !a[3].pcm && a[3].subslot == 4, "the Holo Red's alt 3 is raw data (DSD), not PCM");

	/* the DDC: alt 1 is 32 bits in 4 bytes, alt 2 24 bits in 4 bytes (the Holo Red's S16 slot), alt 3 raw data; only alt 1 is ever taken */
	len = unhex(ddc_hex, b);
	n = cfg_alts(b, len, 1, a, 8, &bad);
	CHECK(len == 318 && n == 4 && bad == 1, "the DDC: %u bytes, %u altsettings of interface 1", len, n);
	CHECK(a[1].num == 1 && a[1].pcm && a[1].subslot == 4 && a[1].bits == 32 && a[2].num == 2 && a[2].pcm && a[2].subslot == 4 &&
		      a[2].bits == 24 && a[3].num == 3 && !a[3].pcm,
	      "the DDC's formats: alt 1 %u/%u, alt 2 %u/%u, alt 3 pcm %u", a[1].subslot, a[1].bits, a[2].subslot, a[2].bits, a[3].pcm);
	i32 = trc_alt_pick(a, n, 4, 4096, 1); /* the module's rule for the DDC: altsetting 1 and no other */
	CHECK(i32 >= 0 && a[i32].num == 1 && a[i32].dmax == 776 && a[i32].fmax == 4 && a[i32].finterval == 8 && a[i32].dinterval == 1 &&
		      a[i32].dep == 1 && a[i32].fep == 1,
	      "the DDC's S32 altsetting is 1: 776-byte packets every microframe, 4-byte feedback every 8 (got %d)", i32 >= 0 ? a[i32].num : -1);
	CHECK(trc_alt_pick(a, n, 2, 4096, 1) < 0 && trc_alt_pick(a, n, 2, 4096, 0) < 0,
	      "the DDC has no 16-bit altsetting: S16 is not offered (alt 2 is never taken for it)");
	CHECK(trc_alt_pick(a, n, 4, 4096, 0) == i32, "without the rule the descriptors give the same altsetting 1");
	for (sub = 0; sub <= 8; sub++) {
		int k = trc_alt_pick(a, n, sub, 4096, 1);

		CHECK(k < 0 || a[k].num == 1, "the DDC, a %u-byte subslot: altsetting %u, which is not 1", sub, a[k].num);
	}
	/* altsetting 1 not usable: the DDC streams nothing (refused), never altsetting 2 (24 bits in 4 bytes); the Holo Red's rule (any)
	 * would take 2 */
	x = a[1];
	a[1].pcm = 0;
	CHECK(trc_alt_pick(a, n, 4, 4096, 1) < 0, "the DDC with altsetting 1 not PCM: refused (got %d)", trc_alt_pick(a, n, 4, 4096, 1));
	i32 = trc_alt_pick(a, n, 4, 4096, 0);
	CHECK(i32 >= 0 && a[i32].num == 2, "the any-altsetting rule would take 2 there (got %d)", i32 >= 0 ? a[i32].num : -1);
	a[1] = x;
	a[1].fmax = 3;
	CHECK(trc_alt_pick(a, n, 4, 4096, 1) < 0, "the DDC with altsetting 1 refused by a rule: refused");
	a[1] = x;
	n = 3; /* altsetting 3 gone: still 1 */
	CHECK(trc_alt_pick(a, n, 4, 4096, 1) == 1, "the DDC without altsetting 3");
	n = cfg_alts(b, len, 1, a, 8, &bad);
	a[1].num = 9; /* no altsetting numbered 1 at all */
	CHECK(trc_alt_pick(a, n, 4, 4096, 1) < 0, "the DDC with no altsetting 1: refused");
	a[1].num = 1;

	/* what an altsetting must have to be taken */
	memset(&x, 0, sizeof(x));
	x.num = 1, x.pcm = 1, x.channels = 2, x.subslot = 4, x.bits = 24, x.dep = 1, x.fep = 1, x.dinterval = 1, x.finterval = 8;
	x.dmax = 776, x.fmax = 4;
	CHECK(trc_alt_pick(&x, 1, 4, 4096, 0) == 0, "a good altsetting is taken");
	a[0] = x, a[0].channels = 1;
	CHECK(trc_alt_pick(a, 1, 4, 4096, 0) < 0, "refused: mono");
	a[0] = x, a[0].bits = 16;
	CHECK(trc_alt_pick(a, 1, 4, 4096, 0) < 0, "refused: 16 valid bits in a 4-byte subslot (not the contract's S32)");
	a[0] = x, a[0].bits = 33;
	CHECK(trc_alt_pick(a, 1, 4, 4096, 0) < 0, "refused: more bits than the subslot");
	a[0] = x, a[0].fmax = 3;
	CHECK(trc_alt_pick(a, 1, 4, 4096, 0) < 0, "refused: 3-byte feedback (full speed's 10.14)");
	a[0] = x, a[0].fep = 0;
	CHECK(trc_alt_pick(a, 1, 4, 4096, 0) < 0, "refused: no explicit feedback");
	a[0] = x, a[0].dinterval = 2;
	CHECK(trc_alt_pick(a, 1, 4, 4096, 0) < 0, "refused: a data packet every other microframe");
	a[0] = x, a[0].dmax = 780;
	CHECK(trc_alt_pick(a, 1, 4, 4096, 0) < 0, "refused: a packet that is not whole frames");
	a[0] = x, a[0].dmax = 2048 + 8;
	CHECK(trc_alt_pick(a, 1, 4, 4096, 0) < 0, "refused: a packet larger than half a page (the guard)");
	a[0] = x, a[1] = x, a[1].num = 2, a[1].bits = 32, a[2] = x, a[2].num = 3, a[2].bits = 32;
	CHECK(trc_alt_pick(a, 3, 4, 4096, 0) == 1, "the most valid bits, then the lowest number");
	/* malformed class descriptors */
	{
		static const u8 gen[] = { 0x10, 0x24, 0x01, 0x02, 0x00, 0x01, 0x01, 0, 0, 0, 0x02, 0, 0, 0, 0, 0x0b };
		static const u8 fmt[] = { 0x06, 0x24, 0x02, 0x01, 0x04, 0x18 };
		u8 c[32];

		memset(&x, 0, sizeof(x));
		memcpy(c, gen, 16);
		memcpy(c + 16, fmt, 6);
		CHECK(trc_alt_parse_cs(c, 22, &x) == 0 && x.pcm && x.channels == 2 && x.subslot == 4 && x.bits == 24, "AS_GENERAL then FORMAT_TYPE");
		CHECK(trc_alt_parse_cs(c, 21, &x) != 0, "refused: FORMAT_TYPE cut short");
		CHECK(trc_alt_parse_cs(c + 16, 6, &x) != 0, "refused: no AS_GENERAL");
		c[0] = 0;
		CHECK(trc_alt_parse_cs(c, 22, &x) != 0, "refused: a zero bLength ends the walk");
		c[0] = 0x10, c[5] = 0x02;
		memset(&x, 0, sizeof(x));
		CHECK(trc_alt_parse_cs(c, 22, &x) == 0 && !x.pcm, "a format type other than I is not PCM");
	}
}

/* ---------- dwc_otg: the transfer's layout, the armed packet, the slip count ---------- */

static void test_layout(void)
{
	struct trc_pkt pk[4] = { { 3 * 4096 + 800, 48 }, { 3 * 4096 + 848, 48 }, { 4096 * 10 - 776, 48 }, { 2 * 4096, 40 } }, out[4];
	u32 from = 0;

	/* slot 2's lead area at 2 x 776; the ring from page 2 */
	CHECK(trc_dwc_layout(pk, 4, 2 * 776, out, &from) == 0, "a transfer whose first packet is away from the ring's start");
	CHECK(out[0].offset == 0 && out[0].length == 48 && from == 3 * 4096 + 800, "the first packet at the URB's base, copied from %u", from);
	CHECK(out[1].offset == 3 * 4096 + 848 - 2 * 776 && out[2].offset == 4096 * 10 - 776 - 2 * 776 && out[3].offset == 2 * 4096 - 2 * 776 &&
		      out[3].length == 40,
	      "the others from the lead area: %u %u %u", out[1].offset, out[2].offset, out[3].offset);
	/* what the controller reads: packet 0 at the URB's base (whatever its offset says), the others at base + offset */
	CHECK(2 * 776 + out[1].offset == pk[1].offset && 2 * 776 + out[3].offset == pk[3].offset, "base + offset is each packet's place");
	pk[3].offset = 2 * 776 + 8; /* inside its own lead area: refused */
	CHECK(trc_dwc_layout(pk, 4, 2 * 776, out, &from) != 0, "a packet inside the lead area: refused");
	pk[3].offset = 100;
	CHECK(trc_dwc_layout(pk, 4, 2 * 776, out, &from) != 0, "a packet below the lead area: refused");
	CHECK(trc_dwc_layout(pk, 0, 0, out, &from) != 0, "no packet: refused");
}

#ifdef ZFRELEASE_DIAG
static void test_map(void)
{
	static struct trc_pkt a[10], b[10];
	struct trc_xfer x[2];
	u32 i, off = 4096 * 10 - 28 * 8; /* the first transfer straddles the end of a 10-page ring into the guard */
	u64 p = 0;

	for (i = 0; i < 10; i++) {
		a[i].offset = off;
		a[i].length = 6 * 8;
		off += 6 * 8;
		if (off >= 4096 * 10)
			off -= 4096 * 10;
	}
	for (i = 0; i < 10; i++) {
		b[i].offset = a[9].offset + a[9].length + i * 5 * 8;
		b[i].length = 5 * 8;
	}
	b[7].offset = 4096 * 11 - 776; /* a silence packet (zero_off) */
	x[0] = (struct trc_xfer){ 1000, 10, a };
	x[1] = (struct trc_xfer){ 1010, 10, b };
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, a[0].offset, &p) == 0 && p == 1000, "the first packet armed: %llu", (unsigned long long)p);
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, a[0].offset + 16, &p) == 0 && p == 1000, "inside the first packet: %llu",
	      (unsigned long long)p);
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, a[0].offset + 48, &p) == 0 && p == 1001, "the next packet's start: %llu", (unsigned long long)p);
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, a[4].offset + 40, &p) == 0 && p == 1004, "the straddling packet, in the guard: %llu",
	      (unsigned long long)p);
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, a[4].offset + 48, &p) != 0, "the straddling packet's end holds no packet");
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, b[0].offset, &p) == 0 && p == 1010, "across the transfers: %llu", (unsigned long long)p);
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, b[9].offset + 39, &p) == 0 && p == 1019, "the last byte of the last packet: %llu",
	      (unsigned long long)p);
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, b[9].offset + 40, &p) != 0, "past every packet: no answer");
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, 4096 * 11 - 776 + 8, &p) != 0, "in the silence: nothing can be said");
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, 4, &p) != 0, "an address no packet holds");
	CHECK(trc_plan_dword_ok(a, 10) && trc_plan_dword_ok(b, 10), "packets of whole 8-byte frames are DWORD aligned");
	a[6].offset += 2;
	CHECK(!trc_plan_dword_ok(a, 10), "a packet at an offset of 2 mod 4 is not (dwc_otg would take the slow path)");
	a[6].offset -= 2;
	b[3].offset = a[2].offset; /* two packets at one address (cannot happen within half a lap): refused */
	CHECK(trc_map_addr(x, 2, 4096 * 11 - 776, a[2].offset + 8, &p) != 0, "two packets at one address: refused");
}
#endif /* ZFRELEASE_DIAG */

#ifdef ZFRELEASE_DIAG
/* HCCHAR of our channel: endpoint 1 OUT isochronous, device 5, mps 776, oddfrm and chen as given */
static u32 hcchar(u32 ep, u32 dev, u32 odd, u32 en)
{
	return 776u | ep << 11 | 0u << 15 | 1u << 18 | 1u << 20 | dev << 22 | odd << 29 | en << 31;
}
#endif

#ifdef ZFRELEASE_DIAG
static void test_dwc_sample(void)
{
	static struct trc_pkt a[4] = { { 4096 + 0, 48 }, { 4096 + 48, 48 }, { 4096 + 96, 48 }, { 4096 + 144, 48 } };
	struct trc_xfer x[1] = { { 500, 4, a } };
	struct trc_dwc_ch ch[3], ch2[3];
	u32 base = 0x3a000000u, t = 0;
	u64 p = 0;

	CHECK(trc_uf_target(100, 0) == 100 && trc_uf_target(100, 1) == 101 && trc_uf_target(101, 1) == 101 && trc_uf_target(101, 0) == 102 &&
		      trc_uf_target(0x3fff, 0) == 0,
	      "the armed microframe from oddfrm: this one or the next, across the wrap");
	/* channel 1 holds our packet 2, armed for the next (odd) microframe; channel 0 another device's, channel 2 the feedback IN */
	ch[0] = (struct trc_dwc_ch){ hcchar(1, 6, 0, 1), 1u << 19 | 48, base + 4096 };
	ch[1] = (struct trc_dwc_ch){ hcchar(1, 5, 1, 1), 1u << 19 | 48, base + 4096 + 96 };
	ch[2] = (struct trc_dwc_ch){ hcchar(1, 5, 0, 1) | 1u << 15, 1u << 19 | 4, base + 4096 };
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) == 0 && p == 502 && t == 201,
	      "the armed packet 502 for microframe 201: %llu, %u", (unsigned long long)p, t);
	ch[1].hcdma = base + 4096 + 96 + 20; /* its DMA under way: the same packet, this microframe */
	ch[1].hcchar = hcchar(1, 5, 0, 1);
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) == 0 && p == 502 && t == 200, "under way: %llu, %u",
	      (unsigned long long)p, t);
	ch[1].hctsiz = 0u << 19; /* sent, not re-armed yet: no sample */
	ch[1].hcdma = base + 4096 + 144;
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "pktcnt 0: no sample");
	ch[1].hctsiz = 1u << 19 | 48;
	ch[1].hcchar = hcchar(1, 5, 1, 0);
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "chen 0 (at rest, or between the two writes of a re-arm): no sample");
	ch[1].hcchar = hcchar(1, 5, 1, 1);
	ch[0].hcchar = hcchar(1, 5, 0, 1); /* two armed channels on our endpoint: refused */
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "two armed channels: no sample");
	ch[0].hcchar = hcchar(1, 5, 0, 0); /* a stale one at rest is ignored */
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) == 0 && p == 503, "a stale channel at rest: ignored");
	ch[1].hcdma = base + 4096 + 192; /* past the last packet */
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "an address of no packet: no sample");
	ch[1].hcdma = base + 4096;
	ch[1].hcchar = hcchar(2, 5, 1, 1);
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "another endpoint: no sample");
	ch[1].hcchar = hcchar(1, 5, 1, 1) & ~(3u << 18);
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "a control channel: no sample");
	/* a re-arm between the two reads, HFNUM 200 on both sides: the first read pairs packet 502's oddfrm (armed for 200) with
	 * packet 503's HCTSIZ and HCDMA (armed for 201); taken, it would say 503 for 200 (a packet ahead, or a false slip later) */
	ch[0].hcchar = hcchar(1, 6, 0, 1);
	ch[1] = (struct trc_dwc_ch){ hcchar(1, 5, 0, 1), 1u << 19 | 48, base + 4096 + 144 };
	ch2[0] = ch[0];
	ch2[2] = ch[2];
	ch2[1] = (struct trc_dwc_ch){ hcchar(1, 5, 1, 1), 1u << 19 | 48, base + 4096 + 144 };
	CHECK(trc_dwc_sample(ch, ch, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) == 0 && p == 503 && t == 200,
	      "the mixed read alone would say packet 503 for microframe 200 (%llu, %u)", (unsigned long long)p, t);
	CHECK(trc_dwc_sample(ch, ch2, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "the two reads differ (oddfrm): no sample");
	ch[1].hcchar = ch2[1].hcchar;
	ch[1].hcdma = base + 4096 + 96;
	CHECK(trc_dwc_sample(ch, ch2, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "the two reads differ (HCDMA): no sample");
	ch[1].hcdma = ch2[1].hcdma;
	ch[1].hctsiz = 0;
	CHECK(trc_dwc_sample(ch, ch2, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "the two reads differ (HCTSIZ): no sample");
	ch[1].hctsiz = ch2[1].hctsiz;
	ch2[0].hcchar ^= 1u << 31;
	CHECK(trc_dwc_sample(ch, ch2, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) != 0, "another channel of ours changed: no sample");
	ch2[0].hcchar ^= 1u << 31;
	CHECK(trc_dwc_sample(ch, ch2, 3, 1, 5, base, x, 1, 0x3ff000, 200, &t, &p) == 0 && p == 503 && t == 201,
	      "two equal reads: packet 503 for 201 (%llu, %u)", (unsigned long long)p, t);
}
#endif /* ZFRELEASE_DIAG */

/*
 * The gate (trc_gate_*), driven through this interleaving: a refill has passed its first check, then an
 * unplug's cancel completes a transfer that is out, then the refill claims slots and writes their memory (the feedback buffer's
 * zeroing, the data slot's lead area and URB). The cancel is tried before every step of the refill; a write to a slot whose
 * DMA may still run (a cancelled one), or any claim after the cancel on dwc_otg, is a failure.
 */
struct gmodel {
	struct trc_gate g;
	enum trc_slot_state d[3], f[2];
	bool live_d[3], live_f[2]; /* a cancelled transfer's DMA may still run */
	u32 bad, claims_after, writes;
	bool cancelled_seen;
};

static void gm_cancel(struct gmodel *m, int fb)
{
	/* the unplug: usbcore's flush completes every transfer that is out with a cancel status */
	u32 i;

	for (i = 0; i < 3; i++)
		if (m->d[i] == TRC_SLOT_OUT) {
			m->d[i] = trc_gate_complete(&m->g, m->d[i], true, false);
			m->live_d[i] = m->g.dwc;
		}
	for (i = 0; fb && i < 2; i++)
		if (m->f[i] == TRC_SLOT_OUT) {
			m->f[i] = trc_gate_complete(&m->g, m->f[i], true, true);
			m->live_f[i] = m->g.dwc;
		}
	m->cancelled_seen = true;
}

static void gm_write(struct gmodel *m, bool fb, u32 i)
{
	m->writes++;
	if (fb ? m->live_f[i] : m->live_d[i])
		m->bad++;
}

/* one refill: feedback slots DONE are claimed, harvested, zeroed and submitted; data slots FREE are claimed, their lead area
 * and URB written and submitted. cancel_at: the step before which the cancel arrives (-1: none) */
static struct gmodel gm_run(bool dwc, int cancel_at, int fb_cancel)
{
	struct gmodel m;
	int step = 0;
	u32 i;

	memset(&m, 0, sizeof(m));
	m.g.dwc = dwc;
	m.d[0] = TRC_SLOT_OUT; /* in flight */
	m.d[1] = TRC_SLOT_OUT;
	m.d[2] = TRC_SLOT_FREE;
	m.f[0] = TRC_SLOT_OUT;
	m.f[1] = TRC_SLOT_DONE;
	/* a normal completion before the refill: slot 1 back */
	m.d[1] = trc_gate_complete(&m.g, m.d[1], false, false);
#define GM_STEP()                                    \
	do {                                         \
		if (step++ == cancel_at)             \
			gm_cancel(&m, fb_cancel);    \
	} while (0)
	GM_STEP(); /* the refill's first check has passed */
	for (i = 0; i < 2; i++) {
		bool ok;

		GM_STEP();
		ok = trc_gate_claim(&m.g, m.f[i], true);
		if (!ok)
			continue;
		if (m.cancelled_seen && dwc)
			m.claims_after++;
		GM_STEP();
		gm_write(&m, true, i); /* harvest, then zero the buffer */
		GM_STEP();
		gm_write(&m, true, i); /* the URB */
		m.f[i] = TRC_SLOT_OUT;
	}
	for (i = 0; i < 3; i++) {
		GM_STEP();
		if (!trc_gate_claim(&m.g, m.d[i], false))
			continue;
		if (m.cancelled_seen && dwc)
			m.claims_after++;
		GM_STEP();
		gm_write(&m, false, i); /* the lead area */
		GM_STEP();
		gm_write(&m, false, i); /* the URB */
		m.d[i] = TRC_SLOT_OUT;
	}
	GM_STEP();
#undef GM_STEP
	return m;
}

static void test_gate(void)
{
	struct trc_gate g = { true, false }, x = { false, false };
	struct gmodel m;
	int at, fbc;
	u32 i;

	CHECK(trc_gate_complete(&g, TRC_SLOT_OUT, false, false) == TRC_SLOT_FREE && trc_gate_complete(&g, TRC_SLOT_OUT, false, true) == TRC_SLOT_DONE &&
		      !g.cancelled,
	      "dwc_otg, a transfer that completes: free (data) or done (feedback)");
	CHECK(trc_gate_claim(&g, TRC_SLOT_FREE, false) && !trc_gate_claim(&g, TRC_SLOT_DONE, false) && trc_gate_claim(&g, TRC_SLOT_DONE, true) &&
		      !trc_gate_claim(&g, TRC_SLOT_OUT, true),
	      "claims: data from free, feedback from free or done, nothing that is out");
	CHECK(trc_gate_complete(&g, TRC_SLOT_OUT, true, false) == TRC_SLOT_QUAR && g.cancelled, "dwc_otg, a cancel: quarantined, the stream cancelled");
	CHECK(!trc_gate_claim(&g, TRC_SLOT_FREE, false) && !trc_gate_claim(&g, TRC_SLOT_DONE, true) && !trc_gate_claim(&g, TRC_SLOT_QUAR, true),
	      "dwc_otg, cancelled: no slot is claimed, a free one neither");
	g.cancelled = false; /* a quarantined slot on its own, whatever the stream's flag says */
	CHECK(!trc_gate_claim(&g, TRC_SLOT_QUAR, false) && !trc_gate_claim(&g, TRC_SLOT_QUAR, true), "a quarantined slot is never claimed");
	g.cancelled = true;
	CHECK(!trc_gate_wait(TRC_SLOT_QUAR) && trc_gate_wait(TRC_SLOT_OUT) && !trc_gate_wait(TRC_SLOT_FREE) && !trc_gate_wait(TRC_SLOT_DONE),
	      "a stop waits for what is out, not for a quarantined slot (it never completes again)");
	CHECK(trc_gate_complete(&x, TRC_SLOT_OUT, true, false) == TRC_SLOT_FREE && trc_gate_complete(&x, TRC_SLOT_OUT, true, true) == TRC_SLOT_DONE &&
		      !x.cancelled && trc_gate_claim(&x, TRC_SLOT_FREE, false),
	      "xHCI: a cancel (our usb_kill_urb at STOP) frees the slot as before");
	/* the interleaving above: the cancel before every step of a refill, on data and feedback */
	for (fbc = 0; fbc <= 1; fbc++)
		for (at = -1; at < 20; at++) {
			m = gm_run(true, at, fbc);
			CHECK(m.bad == 0 && m.claims_after == 0, "dwc_otg, the cancel before step %d (feedback %d): %u writes to a cancelled slot, %u claims after it",
			      at, fbc, m.bad, m.claims_after);
			for (i = 0; i < 3; i++)
				CHECK(!m.live_d[i] || m.d[i] == TRC_SLOT_QUAR, "dwc_otg, cancel at %d: data slot %u cancelled but state %d", at, i, m.d[i]);
			for (i = 0; i < 2; i++)
				CHECK(!m.live_f[i] || m.f[i] == TRC_SLOT_QUAR, "dwc_otg, cancel at %d: feedback slot %u cancelled but state %d", at, i, m.f[i]);
			if (at == 1)
				CHECK(m.writes == 0, "dwc_otg, the cancel right after the first check: nothing written (%u)", m.writes);
			m = gm_run(false, at, fbc);
			CHECK(m.bad == 0 && (at < 0 || at > 1 || m.writes > 0), "xHCI, the cancel before step %d: the refill carries on (%u writes)", at,
			      m.writes);
		}
	m = gm_run(true, -1, 0);
	CHECK(m.writes == 6 && m.d[1] == TRC_SLOT_OUT && m.d[2] == TRC_SLOT_OUT && m.f[1] == TRC_SLOT_OUT,
	      "dwc_otg, no cancel: the refill claims and fills the free slots (%u writes)", m.writes);
}

static void test_teardown(void)
{
	struct trc_leak l = { 0, 0 };

	CHECK(!trc_dwc_must_leak(false, true, 3) && !trc_teardown_leak(&l, false, true, 3, 4u << 20) && l.streams == 0,
	      "xHCI: always freed (usb_kill_urb returns with the transfer stopped)");
	CHECK(!trc_dwc_must_leak(true, false, 0) && !trc_teardown_leak(&l, true, false, 0, 4u << 20) && l.streams == 0 && l.bytes == 0,
	      "dwc_otg, every transfer completed, none cancelled: freed");
	CHECK(trc_dwc_must_leak(true, true, 0) && trc_teardown_leak(&l, true, true, 0, 4u << 20) && l.streams == 1 && l.bytes == 4u << 20,
	      "dwc_otg, usbcore cancelled transfers (an unplug during play): leaked and counted");
	CHECK(trc_dwc_must_leak(true, false, 2) && trc_teardown_leak(&l, true, false, 2, 12288) && l.streams == 2 &&
		      l.bytes == (4u << 20) + 12288,
	      "dwc_otg, a transfer still out: leaked and counted (%llu bytes)", (unsigned long long)l.bytes);
}

#ifdef ZFRELEASE_DIAG
static void test_slip(void)
{
	struct trc_slip s;
	u64 p = 5000, ns = 0;
	u32 uf = 16000, k, got = 0;

	memset(&s, 0, sizeof(s));
	trc_slip_reset(&s);
	/* no slip: target - packet constant, every 100 ms for 5 s across the 14-bit wrap */
	for (k = 0; k < 50; k++) {
		got += trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns);
		uf += 800, p += 800, ns += 100000000;
	}
	CHECK(got == 0 && s.slips == 0 && s.back == 0 && s.runs == 1, "no slip in 5 s: %llu slips, %llu runs", (unsigned long long)s.slips,
	      (unsigned long long)s.runs);
	/* two slips between two samples: both counted at the next sample */
	uf += 2;
	got = trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns);
	CHECK(got == 2 && s.slips == 2, "two slips: %u", got);
	for (k = 0; k < 5; k++) {
		uf += 800, p += 800, ns += 100000000;
		got = trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns);
	}
	CHECK(got == 0 && s.slips == 2, "then none: %llu", (unsigned long long)s.slips);
	uf += 801, p += 800, ns += 100000000;
	CHECK(trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns) == 1 && s.slips == 3, "a third");
	/* packets ahead of their microframes: counted in back, never as slips */
	uf += 795, p += 800, ns += 100000000;
	CHECK(trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns) == 0 && s.back == 1 && s.slips == 3, "packets ahead: back %llu",
	      (unsigned long long)s.back);
	/* a new run (the queue ran empty): its gap is not a slip */
	trc_slip_reset(&s);
	uf += 7777, p += 800, ns += 100000000;
	trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns);
	uf += 800, p += 800, ns += 100000000;
	trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns);
	CHECK(s.slips == 3 && s.runs == 2, "a new run starts clean: %llu slips, %llu runs", (unsigned long long)s.slips, (unsigned long long)s.runs);
	/* 2.5 s with no accepted sample (silence: no address maps): the microframe wrapped once in between, so the next accepted
	 * sample starts a new run instead of being read 16384 microframes off */
	uf += 20000, p += 20000, ns += 2500000000ull;
	CHECK(trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns) == 0 && s.runs == 3 && s.back == 1 && s.slips == 3,
	      "after 2.5 s unsampled: a new run (runs %llu, back %llu, slips %llu)", (unsigned long long)s.runs, (unsigned long long)s.back,
	      (unsigned long long)s.slips);
	uf += 801, p += 800, ns += 100000000;
	CHECK(trc_slip_sample(&s, uf & TRC_UF_MASK, p, ns) == 1 && s.slips == 4, "and slips are counted in it: %llu", (unsigned long long)s.slips);
}
#endif /* ZFRELEASE_DIAG */

static int count_calls, count_fail_at;

static int count_submit(void *ctx, const struct trc_plan *p, const u16 *n, const struct trc_pkt *pk)
{
	(void)ctx;
	(void)p;
	(void)n;
	(void)pk;
	return ++count_calls == count_fail_at ? -19 : 0;
}

/* trc_refill: every free slot that has its frames, in one refill; stops at a deferral, at done and at a submit error */
static void test_refill(void)
{
	static u16 n[800];
	static struct trc_pkt pk[800];
	struct trc_stream st;
	enum trc_act last;
	int err;
	u32 sent;

	memset(&st, 0, sizeof(st));
	trc_geom_init(&st.g, MB4, 4096, 8, 776, 3 * 800 * 97);
	st.npk = 800;
	st.min_inflight = 2;
	count_calls = 0;
	count_fail_at = 0;
	sent = trc_refill(&st, 3 * 76800, 0, 3, false, 0x600000, n, pk, count_submit, NULL, &err, &last);
	CHECK(sent == 3 && count_calls == 3 && st.queued == 3 * 76800 && !err, "three free slots, three transfers' frames: %u sent", sent);
	st.queued = 0;
	count_calls = 0;
	sent = trc_refill(&st, 2 * 76800 + 5, 0, 3, false, 0x600000, n, pk, count_submit, NULL, &err, &last);
	CHECK(sent == 2 && last == TRC_DEFER && st.queued == 2 * 76800, "two transfers' frames: two sent, the third waits (%u, %d)", sent,
	      last);
	st.queued = 0;
	count_calls = 0;
	sent = trc_refill(&st, 76800 + 5, 0, 3, false, 0x600000, n, pk, count_submit, NULL, &err, &last);
	CHECK(sent == 2 && st.underrun_events == 1 && st.queued == 76805,
	      "one transfer's frames, the queue empty: the second goes short so the queue reaches the next refill (%u)", sent);
	memset(&st.queued, 0, sizeof(st) - offsetof(struct trc_stream, queued));
	count_calls = 0;
	count_fail_at = 2;
	sent = trc_refill(&st, 3 * 76800, 0, 3, false, 0x600000, n, pk, count_submit, NULL, &err, &last);
	CHECK(sent == 1 && err == -19 && st.queued == 76800, "a refused submit stops the refill and is not committed (%u, %d)", sent,
	      err);
	count_fail_at = 0;
	sent = trc_refill(&st, 76800, 0, 3, true, 0x600000, n, pk, count_submit, NULL, &err, &last);
	CHECK(sent == 0 && last == TRC_DONE, "drained: nothing sent, done");
	sent = trc_refill(&st, 3 * 76800, 1, 0, false, 0x600000, n, pk, count_submit, NULL, &err, &last);
	CHECK(sent == 0 && st.queued == 76800, "no free slot: nothing sent");
}

/* ---------- the simulated stream ---------- */

#define SIM_MAXN 800
#define SIM_MAXURB 8
#define SIM_RING_MAX (8u << 20)

struct sim_xfer {
	struct trc_pkt pk[SIM_MAXN];  /* where the controller reads each packet, from the buffer's start (dwc: the first in the lead) */
	struct trc_pkt upk[SIM_MAXN]; /* the packets as the URB carries them, from its base */
	u32 base;                     /* the URB's base: 0, or on dwc_otg the slot's lead area */
	u32 npk, real, shortf;
	u64 need, first, end; /* frames [first, end) of the ring */
	enum trc_act act;
	u64 start_uf, end_uf;
	u64 pkt_base; /* the stream's index of its first packet */
	int slip_at;  /* -1, or the packet before which a microframe passes with no packet of ours (a slip) */
};

struct sim {
	/* configuration */
	const char *name;
	u32 rate, frame_bytes, max_packet, alloc, npk, nurbs, min_inflight, refills;
	int producer; /* 0 steady, 1 stalls, 2 exactly start_frames at first, 3 bursts of one period */
	int fb_wobble;
	int jitter_uf;
	int drift_ppm; /* the refill's timer against the USB frame clock: each refill period is npk x (1 + drift_ppm / 1e6) microframes */
	u32 slip_every, slip_until; /* a slip in every slip_every-th transfer submitted before refill slip_until (0: none) */
	int dwc;                    /* dwc_otg: lead areas below the ring, and a controller that reads every transfer's first packet
				     * at the URB's base (the driver of Linux 6.12); else xHCI, which reads every packet at its offset */
	int sample;                 /* sample the channel's registers at each refill as the module does on dwc_otg */
	/* state */
	unsigned char *buf;
	struct trc_stream st;
	struct sim_xfer x[SIM_MAXURB];
	u32 head, count;
	u64 now_uf, last_end_uf, wr, rd, expect, silence, drain_silence, guard_copies, queue_empty, max_ahead, cut;
	int started;
	u32 rng;
	/* the refills of the running stream: those that found no transfer completed since the one before, those that found two or
	 * more (the timer and the frame clock drifting against each other, or a late refill), the deferrals, and the fewest
	 * transfers in flight a refill found */
	u64 done0, done2, defers, drain_cut;
	u32 min_inflight_seen, kstart;
	s64 drift_acc;
	/* dwc_otg: slips, the samples, the device's view */
	u32 k, nsub;
	u64 pkts, slips_injected, gaps, wire_frames, first_uf, last_uf, sampled, unsampled, straddled;
#ifdef ZFRELEASE_DIAG
	struct trc_slip slip;
#endif
};

static u32 sim_rand(struct sim *s)
{
	s->rng = s->rng * 1103515245u + 12345u;
	return s->rng >> 8;
}

static void sim_put_frame(struct sim *s, u64 f)
{
	u32 off = trc_frame_off(&s->st.g, f);

	if (s->frame_bytes == 8) {
		u64 v = f + 1;

		memcpy(s->buf + off, &v, 8);
	} else {
		u32 v = (u32)(f + 1);

		memcpy(s->buf + off, &v, 4);
	}
}

static int sim_submit(void *ctx, const struct trc_plan *p, const u16 *n, const struct trc_pkt *pk)
{
	struct sim *s = ctx;
	struct sim_xfer *x;
	u32 i;

	(void)n;
	if (s->count >= s->nurbs) {
		printf("FAIL sim %s: a transfer submitted with every slot busy\n", s->name);
		failures++;
		return -1;
	}
	if (p->guard_len > s->st.g.max_frames * s->frame_bytes || s->st.g.guard_off + p->guard_len > s->st.g.zero_off) {
		printf("FAIL sim %s: a guard copy of %u bytes at %u does not fit before the silence at %u\n", s->name, p->guard_len,
		       s->st.g.guard_off, s->st.g.zero_off);
		failures++;
		return -1;
	}
	if (p->guard_len) { /* what the module's submit does: the ring's head into the guard */
		memcpy(s->buf + s->st.g.guard_off, s->buf + s->st.g.ring_off, p->guard_len);
		s->guard_copies++;
	}
	x = &s->x[(s->head + s->count) % SIM_MAXURB];
	for (i = 0; i < p->npk; i++) {
		x->pk[i] = x->upk[i] = pk[i];
		if (pk[i].offset + pk[i].length > s->alloc) {
			printf("FAIL sim %s: packet %u runs past the buffer (%u + %u)\n", s->name, i, pk[i].offset, pk[i].length);
			failures++;
			return -1;
		}
	}
	x->base = 0;
	if (s->dwc) { /* what the module's submit does on dwc_otg: the slot's lead area is the URB's base */
		u32 lead = (u32)((x - s->x) * s->max_packet), from = 0;

		checks++;
		if (trc_dwc_layout(pk, p->npk, lead, x->upk, &from)) {
			printf("FAIL sim %s: the dwc_otg layout refused a transfer\n", s->name);
			failures++;
			return -1;
		}
		memcpy(s->buf + lead, s->buf + from, pk[0].length);
		x->base = lead;
		x->pk[0].offset = lead;
		checks++;
		if (lead % 4 || !trc_plan_dword_ok(x->upk, p->npk) || lead + pk[0].length > s->st.g.ring_off) {
			printf("FAIL sim %s: the lead area at %u is not aligned or runs into the ring\n", s->name, lead);
			failures++;
		}
	}
	x->npk = p->npk;
	x->real = p->real_frames;
	x->shortf = p->short_frames;
	x->need = p->need;
	x->act = p->act;
	x->first = s->st.queued;
	x->end = s->st.queued + p->real_frames;
	checks++;
	if (!trc_plan_dword_ok(pk, p->npk)) { /* dwc_otg takes the transfer into its state machine only then */
		printf("FAIL sim %s: a packet not at a multiple of 4 bytes\n", s->name);
		failures++;
	}
	/* URB_ISO_ASAP: right after the transfer before it, or a microframe after the submit when the queue had run out */
	x->start_uf = s->last_end_uf > s->now_uf ? s->last_end_uf : s->now_uf + 1;
	if (s->last_end_uf && x->start_uf > s->last_end_uf)
		s->gaps += x->start_uf - s->last_end_uf;
	x->slip_at = -1;
	if (s->slip_every && s->nsub % s->slip_every == s->slip_every - 1 && s->k < s->slip_until) {
		x->slip_at = (int)(sim_rand(s) % p->npk); /* a late re-arm before that packet, or at the boundary (packet 0) */
		s->slips_injected++;
	}
	s->nsub++;
	x->end_uf = x->start_uf + p->npk + (x->slip_at >= 0);
	x->pkt_base = s->pkts;
	s->pkts += p->npk;
	for (i = 0; i < p->npk; i++)
		s->wire_frames += pk[i].length / s->frame_bytes;
	if (!s->first_uf)
		s->first_uf = x->start_uf;
	s->last_uf = x->end_uf - 1;
	s->last_end_uf = x->end_uf;
	s->count++;
	return 0;
}

/* where the controller reads packet i of a transfer: xHCI at the URB's base + its offset; dwc_otg the first packet at
 * the URB's base whatever its offset (HCDMA = the URB's DMA address), the others at base + offset */
static u32 sim_addr(const struct sim *s, const struct sim_xfer *x, u32 i)
{
	return x->base + (s->dwc && i == 0 ? 0 : x->upk[i].offset);
}

/* the device: a transfer completes when its last packet's microframe has passed; its packets are read then */
static u32 sim_complete(struct sim *s)
{
	u32 done = 0;

	while (s->count && s->x[s->head].end_uf <= s->now_uf) {
		struct sim_xfer *x = &s->x[s->head];
		u32 i, b, real = 0, zero = 0;

		for (i = 0; i < x->npk; i++) {
			for (b = 0; b < x->pk[i].length; b += s->frame_bytes) {
				u64 v = 0;

				memcpy(&v, s->buf + sim_addr(s, x, i) + b, s->frame_bytes);
				if (!v) {
					zero++;
					continue;
				}
				if (v != s->expect + 1) {
					if (failures < 50)
						printf("FAIL sim %s: frame %llu came out where %llu was due (transfer [%llu,%llu) packet %u)\n",
						       s->name, (unsigned long long)v - 1, (unsigned long long)s->expect,
						       (unsigned long long)x->first, (unsigned long long)x->end, i);
					failures++;
					s->expect = v; /* resynchronise, to report once */
					continue;
				}
				s->expect++;
				real++;
			}
		}
		checks++;
		if (real != x->real) {
			printf("FAIL sim %s: a transfer carried %u ring frames, its plan %u\n", s->name, real, x->real);
			failures++;
		}
		if (x->act != TRC_UNDERRUN && x->act != TRC_DRAIN && zero) {
			printf("FAIL sim %s: %u frames of silence in a transfer that was not an underrun (act %d)\n", s->name, zero, x->act);
			failures++;
		}
		if (x->act == TRC_UNDERRUN && (real + zero > x->need || real + zero + 97 < x->need || zero > x->shortf)) {
			printf("FAIL sim %s: an underrun transfer of %llu frames carried %u + %u silence (short %u)\n", s->name,
			       (unsigned long long)x->need, real, zero, x->shortf);
			failures++;
		}
		if (x->act == TRC_DRAIN && (zero > x->shortf || real + zero > x->need || real + zero + 97 < x->need)) {
			printf("FAIL sim %s: a drain transfer of %llu frames carried %u + %u silence\n", s->name, (unsigned long long)x->need, real,
			       zero);
			failures++;
		}
		s->cut += x->act == TRC_UNDERRUN ? x->shortf - zero : 0;
		s->drain_cut += x->act == TRC_DRAIN ? x->need - real - zero : 0; /* the packet the drain's frames end in is cut short */
		if (x->act == TRC_UNDERRUN)
			s->silence += zero;
		else
			s->drain_silence += zero;
		/* rd: the completion's store */
		if (x->end < s->rd) {
			printf("FAIL sim %s: rd moved back\n", s->name);
			failures++;
		}
		s->rd = x->end;
		s->head = (s->head + 1) % SIM_MAXURB;
		s->count--;
		done++;
	}
	return done;
}

#define SIM_DMA 0x3a000000u /* the buffer's DMA address in the register model */

#ifdef ZFRELEASE_DIAG
/* the microframe packet i of a transfer goes out in */
static u64 sim_uf(const struct sim_xfer *x, u32 i)
{
	return x->start_uf + i + (x->slip_at >= 0 && (int)i >= x->slip_at);
}
#endif

#ifdef ZFRELEASE_DIAG
/*
 * dwc_otg's registers at a refill, as the module reads them: HFNUM (microframe f = now), and the host channels: ours (device 5,
 * endpoint 1 OUT isochronous), the feedback IN's and a stale one of ours at rest. In microframe f the next packet j (the first
 * whose microframe is f or later) is, by chance, still armed or under way (if its microframe is f), or already sent and the one
 * after it armed for f + 1; a packet whose microframe is later than f + 1 (a slip in progress) is not armed yet (chen 0). The
 * module's trc_dwc_sample must give the model's own packet and microframe; then trc_slip_sample counts.
 */
static void sim_sample(struct sim *s)
{
	struct trc_xfer xf[SIM_MAXURB];
	struct trc_dwc_ch ch[3], ch2[3];
	const struct sim_xfer *xa = NULL;
	u32 j, i, ia = 0, target = 0;
	u64 p = 0, uf = 0;
	int armed = 0, rearmed = 0, straddle = 0;

	for (j = 0; j < s->count && !xa; j++) {
		const struct sim_xfer *x = &s->x[(s->head + j) % SIM_MAXURB];

		for (i = 0; i < x->npk; i++)
			if (sim_uf(x, i) >= s->now_uf) {
				xa = x;
				ia = i;
				break;
			}
	}
	if (xa && sim_uf(xa, ia) == s->now_uf && (sim_rand(s) & 1)) { /* sent: the next one */
		rearmed = 1;
		if (ia + 1 < xa->npk)
			ia++;
		else if (j < s->count)
			xa = &s->x[(s->head + j) % SIM_MAXURB], ia = 0;
		else
			xa = NULL;
		if (xa && sim_uf(xa, ia) == s->now_uf)
			xa = NULL; /* cannot happen: one packet per microframe */
	}
	if (xa && sim_uf(xa, ia) <= s->now_uf + 1) {
		armed = 1;
		uf = sim_uf(xa, ia);
	}
	ch[0] = (struct trc_dwc_ch){ hcchar(1, 5, (u32)(uf & 1), (u32)armed), 1u << 19 | (xa ? xa->pk[ia].length : 0),
				     SIM_DMA + (xa ? xa->pk[ia].offset + (sim_rand(s) % 2) * 8 : 0) };
	ch[1] = (struct trc_dwc_ch){ hcchar(1, 5, 0, 1) | 1u << 15, 1u << 19 | 4, SIM_DMA };
	ch[2] = (struct trc_dwc_ch){ hcchar(1, 5, 1, 0), 0, SIM_DMA + s->st.g.ring_off };
	memcpy(ch2, ch, sizeof(ch));
	if (rearmed && armed && sim_rand(s) % 3 == 0) {
		/* the FIQ re-armed the channel during the first read: HCCHAR still the sent packet's (oddfrm of this microframe), HCTSIZ
		 * and HCDMA already the next one's; the second read sees the next one whole */
		ch[0].hcchar = hcchar(1, 5, (u32)(s->now_uf & 1), 1);
		straddle = 1;
		s->straddled++;
	}
	for (j = 0; j < s->count; j++) {
		const struct sim_xfer *x = &s->x[(s->head + j) % SIM_MAXURB];

		xf[j] = (struct trc_xfer){ x->pkt_base, x->npk, x->pk };
	}
	if (trc_dwc_sample(ch, ch2, 3, 1, 5, SIM_DMA, xf, s->count, s->st.g.zero_off, (u32)(s->now_uf & TRC_UF_MASK), &target, &p)) {
		s->unsampled++;
		checks++;
		if (armed && !straddle && xa->pk[ia].offset != s->st.g.zero_off) {
			printf("FAIL sim %s: an armed packet gave no sample\n", s->name);
			failures++;
		}
		return;
	}
	checks++;
	if (!armed || p != xa->pkt_base + ia || target != (u32)(uf & TRC_UF_MASK)) {
		if (failures < 50)
			printf("FAIL sim %s: the sample says packet %llu for microframe %u, the model %llu for %llu (armed %d)\n", s->name,
			       (unsigned long long)p, target, (unsigned long long)(xa ? xa->pkt_base + ia : 0), (unsigned long long)uf, armed);
		failures++;
		return;
	}
	s->sampled++;
	trc_slip_sample(&s->slip, target, p, s->now_uf * 125000);
}
#endif /* ZFRELEASE_DIAG */

/* the producer writes frames up to its target, never past rd + ring_frames (the contract) */
static void sim_produce(struct sim *s, u32 k, u64 period, u64 start_frames)
{
	u64 target, limit = s->rd + trc_ring_frames(&s->st.g);

	switch (s->producer) {
	case 1: /* stalls three periods out of every 37 refills: underruns */
		target = (k % 37 >= 20 && k % 37 < 23) ? s->wr : s->rd + 4 * period;
		break;
	case 2: /* exactly start_frames until data starts, then steady */
		target = s->started ? s->rd + 4 * period : start_frames;
		break;
	case 3: /* the recommended producer: tops up only when there is room for a whole period */
		target = s->wr;
		while (target + period <= s->rd + 4 * period)
			target += period;
		break;
	default:
		target = s->rd + 4 * period;
	}
	if (target > limit)
		target = limit;
	while (s->wr < target)
		sim_put_frame(s, s->wr++);
}

static void sim_run(struct sim *s)
{
	static u16 n[SIM_MAXN];
	static struct trc_pkt pk[SIM_MAXN];
	u32 nom = trc_nominal_q16(s->rate), k, rf;
	int f0 = failures;
	u64 period = ((u64)s->npk * s->rate) / 8000, start_frames, next_uf, phase = s->npk / 2;
	int err, drain = 0;
	enum trc_act last;
	u32 i;

	memset(&s->st, 0, sizeof(s->st));
#ifdef ZFRELEASE_DIAG
	trc_slip_reset(&s->slip);
#endif
	s->min_inflight_seen = ~0u;
	s->buf = calloc(1, s->alloc);
	if (!s->buf || trc_geom_init_at(&s->st.g, s->dwc ? (SIM_MAXURB * s->max_packet + 4095) / 4096 * 4096 : 0, s->alloc, 4096,
					s->frame_bytes, s->max_packet, (u64)s->nurbs * s->npk * 97)) {
		printf("FAIL sim %s: no geometry\n", s->name);
		failures++;
		free(s->buf);
		return;
	}
	rf = trc_ring_frames(&s->st.g);
	s->st.npk = s->npk;
	s->st.min_inflight = s->min_inflight;
	s->rng = 12345;
	start_frames = 2 * trc_need_max(s->npk, nom, TOL, s->st.g.max_frames);
	next_uf = phase; /* ARMED: refills on the feedback's grid */
	for (k = 0; k < s->refills || s->count || !drain; k++) {
		u32 fb = nom, nfree, inflight;
		bool bad;
		u64 wr_eff;

		if (k >= s->refills)
			drain = 1;
		if (k > s->refills + 50) {
			printf("FAIL sim %s: the drain did not end\n", s->name);
			failures++;
			break;
		}
		u32 done;

		s->now_uf = next_uf + (s->jitter_uf ? sim_rand(s) % (u32)s->jitter_uf : 0);
		done = sim_complete(s);
		if (s->started && !drain && k >= s->kstart + 2) { /* from the second refill after the start's on */
			s->done0 += done == 0;
			s->done2 += done >= 2;
		}
		if (!drain)
			sim_produce(s, k, period, start_frames);
		if (s->fb_wobble) /* the feedback moves within +-0.9 % */
			fb = nom + (u32)(((u64)nom * 9 / 1000) * ((k % 20) < 10 ? (k % 10) : 10 - (k % 10)) / 10) - (u32)((u64)nom * 9 / 2000);
		inflight = s->count;
		nfree = s->nurbs - inflight;
		if (!s->started && trc_start_ok(true, s->wr, start_frames, s->now_uf, 0) && !drain) {
			s->started = 1;
			s->kstart = k;
			next_uf = s->now_uf + phase; /* the half-period phase from the first data transfer */
		} else {
			s64 adj;

			s->drift_acc += (s64)s->npk * s->drift_ppm;
			adj = s->drift_acc / 1000000;
			s->drift_acc -= adj * 1000000;
			next_uf += (u64)((s64)s->npk + adj);
		}
		if (!s->started)
			continue;
		if (inflight == 0 && !drain && k > 0)
			s->queue_empty++;
		if (!drain && k >= s->kstart + 2 && inflight < s->min_inflight_seen)
			s->min_inflight_seen = inflight;
		if (s->st.queued - s->rd > s->max_ahead)
			s->max_ahead = s->st.queued - s->rd;
#ifdef ZFRELEASE_DIAG
		if (s->sample) {
			if (!inflight)
				trc_slip_reset(&s->slip); /* the queue ran empty: a new run */
			else
				sim_sample(s);
		}
#endif
		s->k = k;
		wr_eff = trc_wr_eff(s->wr, s->st.queued, s->rd, rf, &bad);
		checks++;
		if (bad) {
			printf("FAIL sim %s: the producer broke the contract (wr %llu queued %llu rd %llu)\n", s->name,
			       (unsigned long long)s->wr, (unsigned long long)s->st.queued, (unsigned long long)s->rd);
			failures++;
		}
		trc_refill(&s->st, wr_eff, inflight, nfree, drain, fb, n, pk, sim_submit, s, &err, &last);
		if (err)
			break;
		if (!drain && k >= s->kstart + 2 && last == TRC_DEFER)
			s->defers++;
		if (!(s->rd <= s->st.queued && s->st.queued <= s->wr)) {
			printf("FAIL sim %s: rd %llu <= queued %llu <= wr %llu broken\n", s->name, (unsigned long long)s->rd,
			       (unsigned long long)s->st.queued, (unsigned long long)s->wr);
			failures++;
			break;
		}
		if (drain && last == TRC_DONE && !s->count)
			break;
	}
	/* every frame written came out, once, in order */
	checks++;
	if (s->expect != s->wr || s->rd != s->wr || s->st.queued != s->wr) {
		printf("FAIL sim %s: wrote %llu, played %llu, rd %llu, queued %llu\n", s->name, (unsigned long long)s->wr,
		       (unsigned long long)s->expect, (unsigned long long)s->rd, (unsigned long long)s->st.queued);
		failures++;
	}
	checks++;
	if (s->silence + s->cut != s->st.underrun_frames) {
		printf("FAIL sim %s: %llu frames of silence and %llu cut, the count says %llu\n", s->name,
		       (unsigned long long)s->silence, (unsigned long long)s->cut, (unsigned long long)s->st.underrun_frames);
		failures++;
	}
	for (i = 0; i < s->st.g.max_frames * s->frame_bytes; i++)
		if (s->buf[s->st.g.zero_off + i])
			break;
	CHECK(i == s->st.g.max_frames * s->frame_bytes, "sim %s: the silence area was written (byte %u)", s->name, i);
	CHECK((u64)s->max_ahead <= (u64)s->nurbs * s->npk * s->st.g.max_frames, "sim %s: the queue reached %llu frames", s->name,
	      (unsigned long long)s->max_ahead);
#ifdef ZFRELEASE_DIAG
	if (s->sample) {
		/* the device's buffer: frames received against frames its clock took over every microframe from the first packet to the
		 * last (the feedback is the nominal in these runs): each slip leaves it a packet short for good (the module counts it;
		 * the feedback steers the rate, and nothing is added for it) */
		double fpu = (double)nom / 65536.0;
		double level = (double)s->wire_frames + (double)s->drain_cut - (double)(s->last_uf - s->first_uf + 1) * fpu;
		double lost = (double)s->slips_injected * fpu;

		CHECK(s->slip.slips == s->slips_injected && s->slip.back == 0 && s->slip.runs == 1,
		      "sim %s: %llu slips made, %llu counted in %llu runs (back %llu)", s->name, (unsigned long long)s->slips_injected,
		      (unsigned long long)s->slip.slips, (unsigned long long)s->slip.runs, (unsigned long long)s->slip.back);
		CHECK(s->gaps == 0, "sim %s: the queue ran dry for %llu microframes (the level below assumes none)", s->name,
		      (unsigned long long)s->gaps);
		CHECK(s->sampled > s->refills / 4, "sim %s: %llu samples in %u refills", s->name, (unsigned long long)s->sampled, s->refills);
		CHECK(level + lost > -1.6 && level + lost < 1.6, "sim %s: the device ends %.2f frames off, the slips took %.2f", s->name, level,
		      lost);
		printf("%s sim %-24s %llu slips made, %llu counted (%llu runs), %llu samples, %llu not usable, device off by %.2f frames\n",
		       failures == f0 ? "ok  " : "FAIL", s->name, (unsigned long long)s->slips_injected, (unsigned long long)s->slip.slips,
		       (unsigned long long)s->slip.runs, (unsigned long long)s->sampled, (unsigned long long)s->unsampled, level);
	}
#endif
	printf("%s sim %-24s rate %6u fb %u: %7llu frames, %3llu guard copies, underruns %llu (%llu frames, %llu cut), queue empty %llu, "
	       "deferred %llu, fewest in flight %u, refills after 0 / 2+ completions %llu / %llu\n",
	       failures == f0 ? "ok  " : "FAIL", s->name, s->rate, s->frame_bytes, (unsigned long long)s->wr,
	       (unsigned long long)s->guard_copies, (unsigned long long)s->st.underrun_events,
	       (unsigned long long)s->st.underrun_frames, (unsigned long long)s->cut, (unsigned long long)s->queue_empty,
	       (unsigned long long)s->defers, s->min_inflight_seen == ~0u ? 0 : s->min_inflight_seen, (unsigned long long)s->done0,
	       (unsigned long long)s->done2);
	free(s->buf);
}

static struct sim *sim_new(const char *name, u32 rate, u32 fbytes, u32 alloc, u32 npk, u32 refills, int producer)
{
	static struct sim s;

	memset(&s, 0, sizeof(s));
	s.name = name;
	s.rate = rate;
	s.frame_bytes = fbytes;
	s.max_packet = 97 * fbytes;
	s.alloc = alloc;
	s.npk = npk;
	s.nurbs = 3;
	s.min_inflight = 2;
	s.refills = refills;
	s.producer = producer;
	return &s;
}

static void test_sim(void)
{
	struct sim *s;
	unsigned r;

	/* the design at every rate, steady producer: no underrun, the queue never empty, every frame once, in order */
	for (r = 0; r < NRATES; r++) {
		char name[32];

		snprintf(name, sizeof(name), "steady-%u", rates[r]);
		s = sim_new(name, rates[r], 8, MB4, 800, 30, 0);
		s->fb_wobble = 1;
		sim_run(s);
		CHECK(s->st.underrun_events == 0 && s->queue_empty == 0, "%s: underruns %llu, queue empty %llu", name,
		      (unsigned long long)s->st.underrun_events, (unsigned long long)s->queue_empty);
		CHECK(rates[r] < 352800 || s->guard_copies > 0, "%s: 3 s of a high rate laps the 4 MB ring (guard copies %llu)", name,
		      (unsigned long long)s->guard_copies);
	}
	/* a small ring (with 200-packet transfers, so that it still holds twice what is in flight) lapped many times: the guard */
	s = sim_new("small-ring-768k", 768000, 8, 1536u << 10, 200, 400, 0);
	sim_run(s);
	CHECK(s->guard_copies >= 20 && s->st.underrun_events == 0, "small-ring-768k: guard copies %llu", (unsigned long long)s->guard_copies);
	s = sim_new("small-ring-s16-705k", 705600, 4, 768u << 10, 200, 400, 0);
	s->fb_wobble = 1;
	sim_run(s);
	CHECK(s->guard_copies >= 20 && s->st.underrun_events == 0, "small-ring-s16: guard copies %llu", (unsigned long long)s->guard_copies);
	/* the producer stalls: underruns are counted, silence only there, the stream goes on */
	s = sim_new("stalls-705k", 705600, 8, 1536u << 10, 200, 400, 1);
	s->fb_wobble = 1;
	sim_run(s);
	CHECK(s->st.underrun_events >= 5 && s->silence > 0 && s->cut > 0, "stalls: %llu underruns, %llu silence, %llu cut",
	      (unsigned long long)s->st.underrun_events, (unsigned long long)s->silence, (unsigned long long)s->cut);
	s = sim_new("stalls-s16-44k", 44100, 4, 256u << 10, 80, 300, 1);
	sim_run(s);
	CHECK(s->st.underrun_events >= 5 && s->silence > 0, "stalls at 44.1k: %llu underruns, %llu silence", (unsigned long long)s->st.underrun_events,
	      (unsigned long long)s->silence);
	/* the start: exactly start_frames written when data starts: no underrun on the way in */
	s = sim_new("start-exact-768k", 768000, 8, MB4, 800, 20, 2);
	s->fb_wobble = 1;
	sim_run(s);
	CHECK(s->st.underrun_events == 0, "start with exactly start_frames: %llu underruns", (unsigned long long)s->st.underrun_events);
	/* refills late by up to 40 ms and the burst producer */
	s = sim_new("jitter-705k", 705600, 8, MB4, 800, 60, 3);
	s->jitter_uf = 320;
	s->fb_wobble = 1;
	sim_run(s);
	CHECK(s->st.underrun_events == 0 && s->queue_empty == 0, "late refills: underruns %llu, queue empty %llu",
	      (unsigned long long)s->st.underrun_events, (unsigned long long)s->queue_empty);
	/* small transfers (the spike's 8- and 80-packet cases) */
	s = sim_new("short-xfers-80", 384000, 8, MB4, 80, 300, 0);
	sim_run(s);
	CHECK(s->st.underrun_events == 0, "80-packet transfers: %llu underruns", (unsigned long long)s->st.underrun_events);
}

/* the DDC (on dwc_otg): its altsetting as the module picks it from the descriptors, the lead areas below the ring and
 * a controller that reads every transfer's first packet at the URB's base; every rate clean, then with a slip made in every
 * third transfer (at the boundary or before any packet) and counted from the registers at each refill as the module does */
static void test_sim_ddc(void)
{
	static u8 b[1024];
	struct trc_alt a[8];
	struct sim *s;
	u32 n, bad, r;
	int k;

	n = cfg_alts(b, unhex(ddc_hex, b), 1, a, 8, &bad);
	k = trc_alt_pick(a, n, 4, 4096, 1);
	CHECK(k >= 0 && a[k].dmax == 776, "the DDC's S32 altsetting");
	if (k < 0)
		return;
	for (r = 0; r < NRATES; r++) {
		char name[32];

		snprintf(name, sizeof(name), "ddc-%u", rates[r]);
		s = sim_new(name, rates[r], 8, MB4, 800, 30, 0);
		s->max_packet = a[k].dmax;
		s->dwc = 1;
		s->fb_wobble = 1;
		sim_run(s);
		CHECK(s->st.underrun_events == 0 && s->queue_empty == 0, "%s: underruns %llu", name, (unsigned long long)s->st.underrun_events);
		CHECK(rates[r] < 352800 || s->guard_copies > 0, "%s: 3 s of a high rate laps the ring (guard copies %llu)", name,
		      (unsigned long long)s->guard_copies);
		snprintf(name, sizeof(name), "ddc-slips-%u", rates[r]);
		s = sim_new(name, rates[r], 8, MB4, 800, 30, 0);
		s->max_packet = a[k].dmax;
		s->dwc = 1;
		s->sample = 1;
		s->slip_every = 3;
		s->slip_until = 20;
		sim_run(s);
		CHECK(s->slips_injected >= 5 && s->st.underrun_events == 0 && s->queue_empty == 0, "%s: %llu slips, underruns %llu", name,
		      (unsigned long long)s->slips_injected, (unsigned long long)s->st.underrun_events);
	}
	s = sim_new("ddc-clean-192k", 192000, 8, MB4, 800, 40, 0);
	s->max_packet = a[k].dmax;
	s->dwc = 1;
	s->sample = 1;
	sim_run(s);
#ifdef ZFRELEASE_DIAG
	CHECK(s->slip.slips == 0 && s->slip.back == 0 && s->straddled > 0,
	      "a clean stream: %llu slips, %llu back, with %llu samples straddling a re-arm refused", (unsigned long long)s->slip.slips,
	      (unsigned long long)s->slip.back, (unsigned long long)s->straddled);
#endif
	/* small transfers and a small ring lapped many times: slips, the guard and the lead areas together */
	s = sim_new("ddc-slips-small-ring-384k", 384000, 8, (1536u << 10) + 4096, 200, 300, 0); /* not a whole number of packets */
	s->max_packet = a[k].dmax;
	s->dwc = 1;
	s->sample = 1;
	s->slip_every = 4;
	s->slip_until = 250;
	sim_run(s);
	CHECK(s->guard_copies >= 10 && s->slips_injected >= 50, "small ring: %llu guard copies, %llu slips", (unsigned long long)s->guard_copies,
	      (unsigned long long)s->slips_injected);
	/* producer stalls on dwc_otg: underruns (silence packets, some a transfer's first) still come out right */
	s = sim_new("ddc-stalls-44k", 44100, 8, 512u << 10, 80, 300, 1);
	s->max_packet = a[k].dmax;
	s->dwc = 1;
	sim_run(s);
	CHECK(s->st.underrun_events >= 5 && s->silence > 0, "stalls on dwc_otg: %llu underruns", (unsigned long long)s->st.underrun_events);
}

/* ---------- the failed packets' records ---------- */

static void test_pkt_err_class(void)
{
	CHECK(trc_pkt_err_class(-ECOMM) == TRC_PE_COMM, "-ECOMM (a frame overrun on OUT)");
	CHECK(trc_pkt_err_class(-EPROTO) == TRC_PE_PROTO, "-EPROTO (a transaction error)");
	CHECK(trc_pkt_err_class(-EOVERFLOW) == TRC_PE_OVERFLOW, "-EOVERFLOW (babble)");
	CHECK(trc_pkt_err_class(-1) == TRC_PE_OTHER, "-1 (every other halt)");
	CHECK(trc_pkt_err_class(-ENOSR) == TRC_PE_OTHER, "-ENOSR (the IN overrun) is not -ECOMM");
	CHECK(trc_pkt_err_class(-ETIME) == TRC_PE_OTHER && trc_pkt_err_class(-ERANGE) == TRC_PE_OTHER && trc_pkt_err_class(-EILSEQ) == TRC_PE_OTHER,
	      "no other status lands in a named class");
}

static void test_where(void)
{
	struct trc_geom g, x;
	u32 rel = 99;

	CHECK(trc_geom_init_at(&g, 4096, MB4, 4096, 8, 776, 3 * 800 * 97) == 0, "dwc_otg's geometry");
	CHECK(trc_where(&g, 0, 48, &rel) == TRC_WH_LEAD && rel == 0, "the first lead area (rel %u)", rel);
	CHECK(trc_where(&g, 2 * 776, 48, &rel) == TRC_WH_LEAD && rel == 2 * 776, "the third lead area (rel %u)", rel);
	CHECK(trc_where(&g, g.ring_off - 8, 8, &rel) == TRC_WH_LEAD && rel == g.ring_off - 8, "the last bytes below the ring (rel %u)", rel);
	CHECK(trc_where(&g, g.ring_off, 48, &rel) == TRC_WH_RING && rel == 0, "the ring's first byte is not a lead area (rel %u)", rel);
	CHECK(trc_where(&g, g.ring_off + 5000, 768, &rel) == TRC_WH_RING && rel == 5000, "inside the ring (rel %u)", rel);
	CHECK(trc_where(&g, g.guard_off - 768, 768, &rel) == TRC_WH_RING && rel == g.ring_bytes - 768, "ending exactly at the ring's end (rel %u)", rel);
	CHECK(trc_where(&g, g.guard_off - 760, 768, &rel) == TRC_WH_GUARD && rel == g.ring_bytes - 760, "8 bytes past the ring's end (rel %u)", rel);
	CHECK(trc_where(&g, g.guard_off, 48, &rel) == TRC_WH_GUARD && rel == g.ring_bytes, "starting in the guard (rel %u)", rel);
	CHECK(trc_where(&g, g.zero_off, 768, &rel) == TRC_WH_SILENCE && rel == 0, "the silence area (rel %u)", rel);
	CHECK(trc_where(&g, g.zero_off - 8, 8, &rel) == TRC_WH_GUARD, "the guard's last bytes are not silence");
	/* xHCI: no lead area, the ring from byte 0 */
	CHECK(trc_geom_init(&x, MB4, 4096, 8, 776, 3 * 800 * 97) == 0, "xHCI's geometry");
	CHECK(trc_where(&x, 0, 48, &rel) == TRC_WH_RING && rel == 0, "xHCI: byte 0 is the ring (rel %u)", rel);
	CHECK(trc_where(&x, x.zero_off, 8, &rel) == TRC_WH_SILENCE, "xHCI: silence");
}

/* the packets a real build lays out (trc_build, trc_dwc_layout) are classed as the build placed them */
static void test_where_plan(void)
{
	static u16 n[800];
	static struct trc_pkt pk[800], out[800];
	struct trc_stream st;
	struct trc_plan p;
	u32 i, from = 0, lead = 776, rel, nguard = 0, nsil = 0, nlead = 0, expect_sil = 0;
	u64 rf;

	memset(&st, 0, sizeof(st));
	CHECK(trc_geom_init_at(&st.g, 4096, MB4, 4096, 8, 776, 3 * 800 * 97) == 0, "geometry");
	rf = trc_ring_frames(&st.g);
	st.npk = 800;
	st.min_inflight = 2;
	/* across the ring's end: one packet straddles into the guard, the first is in the lead area (slot 1's) */
	st.queued = rf - 100;
	trc_build(&st, st.queued + 76800, 0, false, 0x600000, n, pk, &p);
	CHECK(p.guard_len > 0 && trc_dwc_layout(pk, 800, lead, out, &from) == 0, "a straddling plan");
	for (i = 0; i < 800; i++) {
		enum trc_where w = trc_where(&st.g, lead + out[i].offset, out[i].length, &rel);

		nlead += w == TRC_WH_LEAD;
		nguard += w == TRC_WH_GUARD;
		nsil += w == TRC_WH_SILENCE;
		if (i == 0)
			CHECK(w == TRC_WH_LEAD && rel == lead, "the first packet is in the lead area at %u (rel %u)", lead, rel);
		if (i == 1)
			CHECK(w == TRC_WH_GUARD && rel == (rf - 4) * 8, "the straddling packet: guard, ring offset %u (rel %u)", (u32)((rf - 4) * 8), rel);
		if (i == 2)
			CHECK(w == TRC_WH_RING && rel == 92 * 8, "the packet after it: ring, offset 736 (rel %u)", rel);
	}
	CHECK(nlead == 1 && nguard == 1 && nsil == 0, "one lead, one guard, no silence: %u %u %u", nlead, nguard, nsil);
	/* an underrun: the packets after the cut point at the silence area */
	st.queued = 5000;
	st.acc = 0;
	trc_build(&st, 6000, 1, false, 0x600000, n, pk, &p);
	CHECK(trc_dwc_layout(pk, 800, 0, out, &from) == 0, "an underrun plan");
	nsil = 0;
	for (i = 0; i < 800; i++) {
		nsil += trc_where(&st.g, out[i].offset, out[i].length, &rel) == TRC_WH_SILENCE;
		expect_sil += i > 0 && pk[i].offset == st.g.zero_off;
	}
	CHECK(nsil > 700 && nsil == expect_sil, "the silence packets: %u of %u", nsil, expect_sil);
}

static void test_ring_window(void)
{
	u64 first;
	u32 count;

	trc_ring_window(0, 32, &first, &count);
	CHECK(first == 0 && count == 0, "no record: %llu %u", (unsigned long long)first, count);
	trc_ring_window(5, 32, &first, &count);
	CHECK(first == 0 && count == 5, "5 of 32: %llu %u", (unsigned long long)first, count);
	trc_ring_window(32, 32, &first, &count);
	CHECK(first == 0 && count == 32, "exactly full: %llu %u", (unsigned long long)first, count);
	trc_ring_window(33, 32, &first, &count);
	CHECK(first == 1 && count == 32, "one overwritten: %llu %u", (unsigned long long)first, count);
	trc_ring_window(100, 32, &first, &count);
	CHECK(first == 68 && count == 32, "the last 32 of 100: %llu %u", (unsigned long long)first, count);
	CHECK(trc_rec_tag(2, 0) == (2ull << 32 | 1) && trc_rec_tag(4, 99) == (4ull << 32 | 100), "the tag: generation above, ordinal + 1 below");
	CHECK(trc_rec_ok(trc_rec_tag(2, 0), 2, 0) && trc_rec_ok(trc_rec_tag(2, 32), 2, 32) && trc_rec_ok(trc_rec_tag(4, 99), 4, 99),
	      "a record carrying its own generation and ordinal is read");
	CHECK(!trc_rec_ok(0, 2, 0), "a record being written (tag 0) is left out");
	CHECK(!trc_rec_ok(trc_rec_tag(2, 32), 2, 0) && !trc_rec_ok(trc_rec_tag(2, 64), 2, 32), "a record already overwritten by the next lap is left out");
	CHECK(!trc_rec_ok(trc_rec_tag(2, 5), 2, 3), "a record not yet written for this ordinal is left out");
	CHECK(!trc_rec_ok(trc_rec_tag(2, 7), 4, 7), "a record of the previous stream, with the ordinal a new one reuses, is left out");
}

static void test_fail_fill(void)
{
	struct trc_geom g;
	struct trc_fail_rec r;
	struct trc_fail_in in = {
		.seq = 42, .pkt0 = 33600,
#ifdef ZFRELEASE_DIAG
		.t_sub0 = 1000, .sub_ns = 1500,
#endif
		.t_done = 100000, .status = -ECOMM, .xstatus = 0, .idx = 17, .npk = 800,
		.len = 192, .actual = 0, .prev_len = 200, .next_len = 184, .off_abs = 4096 + 12800, .err_count = 3,
	};
	u32 pk_end_straddle;

	CHECK(trc_geom_init_at(&g, 4096, MB4, 4096, 8, 776, 3 * 800 * 97) == 0, "geometry");
	memset(&r, 0xaa, sizeof(r));
	trc_fail_fill(&r, &g, &in);
	CHECK(r.seq == 42 && r.pos == 33617 && r.idx == 17 && r.npk == 800, "the place: seq %llu pos %llu idx %u npk %u", (unsigned long long)r.seq,
	      (unsigned long long)r.pos, r.idx, r.npk);
	CHECK(r.status == -ECOMM && r.xstatus == 0 && r.err_count == 3, "status %d xstatus %d errors %u", r.status, r.xstatus, r.err_count);
	CHECK(r.len == 192 && r.actual == 0 && r.prev_len == 200 && r.next_len == 184, "lengths %u %u %u %u", r.len, r.actual, r.prev_len, r.next_len);
	CHECK(r.where == TRC_WH_RING && r.off == 12800, "where %u off %u", r.where, r.off);
#ifdef ZFRELEASE_DIAG
	CHECK(r.t_sub0 == 1000 && r.sub_ns == 1500, "submit times %llu %llu", (unsigned long long)r.t_sub0, (unsigned long long)r.sub_ns);
#endif
	CHECK(r.t_done == 100000, "done %llu", (unsigned long long)r.t_done);
	/* the transfer's first packet (in the lead area), a packet across the ring's end, one of silence */
	in.idx = 0;
	in.off_abs = 776;
	trc_fail_fill(&r, &g, &in);
	CHECK(r.where == TRC_WH_LEAD && r.off == 776 && r.pos == 33600, "the first packet: where %u off %u pos %llu", r.where, r.off, (unsigned long long)r.pos);
	pk_end_straddle = g.guard_off - 96;
	in.off_abs = pk_end_straddle;
	in.len = 192;
	trc_fail_fill(&r, &g, &in);
	CHECK(r.where == TRC_WH_GUARD && r.off == g.ring_bytes - 96, "across the end: where %u off %u", r.where, r.off);
	in.off_abs = g.zero_off;
	trc_fail_fill(&r, &g, &in);
	CHECK(r.where == TRC_WH_SILENCE && r.off == 0, "silence: where %u off %u", r.where, r.off);
}

#ifdef ZFRELEASE_DIAG
static void test_slip_hist(void)
{
	struct trc_slip_hist h;
	struct trc_slip_rec r;

	memset(&h, 0, sizeof(h));
	memset(&r, 0, sizeof(r));
	CHECK(!trc_slip_hist_note(&h, 0, 0, 100, 1000, 5, 6, &r), "a first sample is no rise");
	CHECK(!trc_slip_hist_note(&h, 0, 0, 105, 1005, 10, 12, &r) && h.total == 0, "a sample without a rise records nothing");
	CHECK(trc_slip_hist_note(&h, 1, 1, 0x4000 + 112, 1011, 20, 23, &r) && h.total == 1, "a rise is recorded");
	CHECK(r.slips == 1 && r.added == 1 && r.skipped == 0, "the rise: slips %llu added %u skipped %u", (unsigned long long)r.slips, r.added, r.skipped);
	CHECK(r.prev.pkt == 1005 && r.prev.uf == 105 && r.prev.ns == 10 && r.prev.ns_end == 12,
	      "the sample before: pkt %llu uf %u reads %llu..%llu", (unsigned long long)r.prev.pkt, r.prev.uf, (unsigned long long)r.prev.ns,
	      (unsigned long long)r.prev.ns_end);
	CHECK(r.cur.pkt == 1011 && r.cur.uf == 112 && r.cur.ns == 20 && r.cur.ns_end == 23,
	      "the sample that counted it: pkt %llu uf %u (14 bits) reads %llu..%llu", (unsigned long long)r.cur.pkt, r.cur.uf,
	      (unsigned long long)r.cur.ns, (unsigned long long)r.cur.ns_end);
	CHECK(r.cur.ns_end - r.prev.ns == 13, "the bracket runs from the earlier sample's first read to the later one's last: %llu",
	      (unsigned long long)(r.cur.ns_end - r.prev.ns));
	CHECK(trc_slip_hist_note(&h, 2, 3, 130, 1020, 30, 31, &r) && h.total == 2 && r.added == 2 && r.slips == 3 && r.prev.pkt == 1011 && r.prev.ns == 20,
	      "the next rise is bracketed by the sample after the last one: prev pkt %llu", (unsigned long long)r.prev.pkt);
	/* samples the module refused between two accepted ones widen the bracket by them */
	trc_slip_hist_skip(&h);
	trc_slip_hist_skip(&h);
	CHECK(!trc_slip_hist_note(&h, 0, 3, 140, 1030, 40, 41, &r), "a sample without a rise");
	CHECK(h.skipped == 0, "an accepted sample closes the count of refused ones (%u)", h.skipped);
	trc_slip_hist_skip(&h);
	trc_slip_hist_skip(&h);
	trc_slip_hist_skip(&h);
	CHECK(trc_slip_hist_note(&h, 1, 4, 150, 1050, 80, 81, &r) && r.skipped == 3 && r.prev.pkt == 1030 && r.prev.ns == 40,
	      "three refused samples between the two: skipped %u, prev pkt %llu", r.skipped, (unsigned long long)r.prev.pkt);
	trc_slip_hist_skip(&h);
	trc_slip_hist_reset(&h);
	CHECK(!trc_slip_hist_note(&h, 1, 5, 160, 1060, 90, 91, &r) && h.total == 3, "after a new run the sample before is not this run's");
	CHECK(h.skipped == 0, "a new run starts with none refused");
	CHECK(trc_slip_hist_note(&h, 1, 6, 170, 1070, 100, 101, &r) && r.prev.pkt == 1060 && r.skipped == 0,
	      "the run's own first sample brackets its first rise");
}
#endif /* ZFRELEASE_DIAG */

int main(void)
{
	setvbuf(stdout, NULL, _IOLBF, 0); /* a crash keeps the lines before it */
	test_nominal();
	test_fb_valid();
	test_fb_harvest();
	test_schedule();
	test_schedule_cap();
	test_need_max();
	test_geom();
	test_frame_off();
	test_wr_eff();
	test_start_ok();
	test_decide();
	test_build();
	test_refill();
	test_alts();
	test_layout();
#ifdef ZFRELEASE_DIAG
	test_map();
#endif
#ifdef ZFRELEASE_DIAG
	test_dwc_sample();
#endif
	test_gate();
	test_teardown();
#ifdef ZFRELEASE_DIAG
	test_slip();
#endif
	test_sim();
	test_sim_ddc();
	test_pkt_err_class();
	test_where();
	test_where_plan();
	test_ring_window();
	test_fail_fill();
#ifdef ZFRELEASE_DIAG
	test_slip_hist();
#endif
	printf("TRCORE checks=%d failures=%d\n", checks, failures);
	return failures ? 1 : 0;
}
