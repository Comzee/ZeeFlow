/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * i2sclk.h: the exact bit clock of the I2S back-end, its kernel-free part. The module (zfrelease_i2s.c, load
 * parameter exact_clock=1) and the host unit tests (test/test_i2sclk.c) compile the same i2sclk.c; nothing here sleeps, locks,
 * reads a clock or touches a register. The design: DESIGN.md "The exact bit clock".
 *
 * The PCM clock is a MASH-1 divider with a 12-bit fraction from xosc (54 MHz) or plld_per (54 MHz x a 20-bit fraction / 4), so
 * no divider gives 64 x 44100 exactly (its ratio needs a factor 49) and the stock clock runs a constant offset fast. The parent's
 * rate is an exact rational of the 54 MHz reference, so the ideal divider R = 4096 x parent / (64 x rate) is one too. The stream
 * uses the clock driver's divider D0 = floor(R) and D0 + 1 (one fraction LSB apart). The DMA itself switches between them: each
 * slot of the control-block ring (I2C_SLOT_FRAMES frames on the wire) may be followed by a K block, a 4-byte copy of the next
 * divider into CM_PCMDIV, linked in only where the divider changes. The refill plans the K blocks ahead of the DMA (an entry per
 * ring slot: 0, none; else the divider K writes) and counts the slots the DMA has played at the divider each was played at:
 *   E += slot_frames x rate x den x (D - R), an exact 64-bit integer, the time the bit clock has taken less the time it should
 *   have, in units where K = 64 x 54 MHz x num is one frame.
 * The plan keeps E inside a band of +-K/20 (a twentieth of a frame) with hysteresis: above the band D0 (fast), below it D0 + 1
 * (slow), inside it the divider stays. So the peak phase error is the band plus one slot's step at every rate, the long-term
 * rate is exactly 64 x rate against the reference, and the divider changes only when E crosses the band (well under one a second
 * at most rates). No CPU wakeup is added: the refill's own period plans ahead, the DMA does the writes.
 */
#ifndef I2SCLK_H
#define I2SCLK_H

#include "i2score.h"

#define I2K_XOSC_HZ 54000000ull
#define I2K_FRAC_BITS 12u
#define I2K_DIV_MASK 0x00ffffffu  /* DIVI 12 bits . DIVF 12 bits */
#define I2K_CM_PASSWORD 0x5a000000u
/* cprman (drivers/clk/bcm/clk-bcm2835.c): the PCM clock's two registers and PLLD's, from the block's base */
#define I2K_CM_PCMCTL 0x098u
#define I2K_CM_PCMDIV 0x09cu
#define I2K_CM_FRAC (1u << 9)     /* MASH 1: the fraction is used */
#define I2K_CM_ENAB (1u << 4)
#define I2K_CM_BUSY (1u << 7)
#define I2K_A2W_PLLD_CTRL 0x1140u
#define I2K_A2W_PLLD_FRAC 0x1240u
#define I2K_A2W_PLLD_PER 0x1540u
#define I2K_BAND_DIV 20u          /* the band: E within +-K / 20, a twentieth of a frame */
#define I2K_MAX_LAPS 64u          /* an account over more laps of the ring than this is a fault */

/* a parent's exact rate: 54 MHz x num / den, in lowest terms */
struct i2k_parent {
	u64 num, den;
};
/* xosc: 54 MHz, 1/1 */
void i2k_parent_xosc(struct i2k_parent *p);
/*
 * plld_per from PLLD's A2W control register (NDIV bits 0-9, PDIV bits 12-14, PWRDN bit 16), its fraction register (20 bits) and
 * its PER channel's register (divider bits 0-7, 0 = 256; DISABLE bit 8): 54 MHz x (NDIV x 2^20 + FRAC) / (PDIV x 2^20 x div),
 * as bcm2835_pll_get_rate and the channel divider compute it (no pre-divider on the BCM2711). 0, or -1: no rate (PDIV 0,
 * NDIV and FRAC 0, powered down, the channel disabled).
 */
int i2k_parent_pll(u32 a2w_ctrl, u32 a2w_frac, u32 a2w_chan, struct i2k_parent *p);
/* the clock driver's own integer rate of that plld_per: the PLL rounded down to hertz, divided rounding up (0: no rate) */
u64 i2k_pll_driver_hz(u32 a2w_ctrl, u32 a2w_frac, u32 a2w_chan);

struct i2k {
	/* the rate's constants (i2k_init) */
	u32 rate;
	u32 d0;          /* floor(R), 12.12: the divider bcm2835_clock_choose_div writes */
	u32 slot_frames; /* the frames of a slot on the wire */
	s64 w[2];        /* a frame at d0 (<= 0) and at d0 + 1 (> 0): rate x den x (D - R) */
	s64 step[2];     /* a slot at d0 and at d0 + 1: slot_frames x w */
	u64 k;           /* 64 x 54 MHz x num: E / k is the phase in frames */
	s64 band;        /* k / I2K_BAND_DIV */
	/* the stream (i2k_start, i2k_account) */
	u64 ga;          /* the next slot sequence to account */
	u32 da;          /* the divider on the wire at the start of slot ga */
	s64 e, e_min, e_max; /* E at slot ga's start; its extremes at the slot boundaries */
	u64 frames, hi_frames, writes; /* frames counted, those at d0 + 1, K blocks the DMA ran (register writes) */
	u64 links;       /* plan entries changed (control-block writes by the refill) */
	bool fault;      /* an overflow, a divider not d0 or d0 + 1 in the plan, too many laps: nothing more is counted */
};

/*
 * The constants for `rate` from parent p, slots of slot_frames frames. 0, or -1: the rate cannot be steered (a divider outside the
 * MASH clock's 2.0 .. 4095.0, a product that does not fit 64 bits, D0's fraction 0 while R is not an integer: the clock driver
 * would have MASH off, and the module writes no CTL).
 */
int i2k_init(struct i2k *k, const struct i2k_parent *p, u32 rate, u32 slot_frames);
/* R is D0 exactly: no steering is needed (the plan never links a K block) */
bool i2k_exact(const struct i2k *k);
/* the share of the frames R asks at d0 + 1, in millionths (rounded down) */
u32 i2k_share_ppm(const struct i2k *k);
/*
 * The rate is one the module can steer when the clock driver offers offered_hz for its bit clock from a parent whose exact rate
 * is p and whose own integer rate is parent_hz: i2k_init succeeds and offered_hz is the driver's rate of D0 (parent_hz x 4096 / D0,
 * rounded down). 0, or -1.
 */
int i2k_offer(const struct i2k_parent *p, u64 parent_hz, u32 rate, u64 offered_hz);
/* the stream starts at slot 0 with divider div on the wire */
void i2k_start(struct i2k *k, u32 div);
/*
 * The DMA is in slot gnow: every slot from ga up to gnow - 1 has played whole at the divider on the wire, then its K entry
 * (kdiv[g % n]; 0: none) took effect. E, the extremes and the counts move; ga = gnow. 0, or -1 (fault: an entry that is neither
 * d0 nor d0 + 1, an overflow, more than I2K_MAX_LAPS laps).
 */
int i2k_account(struct i2k *k, const u32 *kdiv, u32 n, u64 gnow);

/* a plan entry that changes: ring slot j's K block now writes div (0: unlinked) */
typedef void (*i2k_link_fn)(void *ctx, u32 j, u32 div);
/*
 * The plan for slots from .. to - 1 (ga <= from <= to <= ga + n): E and the divider are carried from slot ga through the slots
 * below `from` as their entries stand (the DMA may reach them before any change could), then each slot's entry is chosen: after
 * the slot E is above the band, D0 next; below it, D0 + 1; inside it, the same. kdiv[j] and link() only for an entry that changes
 * (*first: the first such slot sequence). Returns the entries changed (0 at a fault).
 */
u32 i2k_plan(struct i2k *k, u32 *kdiv, u32 n, u64 from, u64 to, i2k_link_fn link, void *ctx, u64 *first);

/* E in millionths of a frame (positive: the bit clock is behind the reference's frames) */
s64 i2k_uframes(const struct i2k *k, s64 e);
/* the rate's long-term error so far in parts per trillion (positive: fast), from E and the frames counted */
s64 i2k_err_ppt(const struct i2k *k);
/* fb_q16 of the exact rate: rate / 8000 frames per 125 us, 16.16, rounded down */
u32 i2k_fb_q16(u32 rate);

/*
 * The deliberate offset (clk_test_steps=N, a listening test of the carrier, never a stream to keep): the clock driver's divider
 * D0 shifted by `steps` fraction steps, fixed, no steering. *div is D0 + steps, *ppb the bit clock's offset from 64 x rate (exact, from
 * the parent's ratio; positive: fast, so a positive step is slower). I2K_TEST_OK, I2K_TEST_RANGE (no such divider: below 2.0 or
 * above 4095.0, or the numbers overflow) or I2K_TEST_PPM (further off than I2K_TEST_MAX_PPB; *div and *ppb still say what it would be).
 */
#define I2K_TEST_MAX_PPB 2000000 /* +-2000 ppm */
enum { I2K_TEST_OK = 0, I2K_TEST_RANGE = 1, I2K_TEST_PPM = 2 };
int i2k_test(const struct i2k_parent *p, u32 rate, s32 steps, u32 *div, s64 *ppb);

#endif /* I2SCLK_H */
