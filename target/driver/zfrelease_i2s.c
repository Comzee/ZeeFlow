// SPDX-License-Identifier: GPL-2.0-only
/*
 * zfrelease, the I2S back-end: timed-release output through the I2S port of a Pi 4 or CM4 (design: DESIGN.md
 * "The I2S back-end"; the feed contract, the same as USB's: CONTRACT.md).
 *
 * The same module towards the producer as the USB one (zfrelease_drv.c): /dev/zfrelease, the control page and the ring mapped into the
 * producer, the states, the indices and the counters. Underneath, the BCM2711's PCM block is the I2S master (bit and frame
 * clock, 64 bit clocks a frame, 32-bit slots, MSB one bit clock after the frame edge, left while the frame clock is low: the
 * stock bcm2835-i2s with i-sabre-q2m's format) and one legacy DMA channel feeds its FIFO from the ring, through a ring of
 * control blocks the module writes itself (i2score.c). The DMA raises no interrupt and the module requests none: the only
 * CPU-timed step is the refill, a kthread bound to refill_cpu on an absolute pinned hrtimer, which reads where the DMA is and
 * writes the slots ahead of it.
 *
 * It is made for a kernel with no DMA engine, no ALSA SoC and no overlays (DESIGN.md "The I2S back-end"): the node /soc/i2s@7e203000 is
 * enabled by `dtparam=i2s=on` and this module's platform driver, `zfrelease`, binds it (nothing else does). Nothing binds the DMA
 * controller, so the node is marked best effort before the driver registers: fw_devlink then does not hold the bind back for
 * a DMA supplier that never gets a driver (it would until the deferred-probe timeout). The driver maps the PCM block's
 * registers and its one DMA channel's, takes the PCM clock through the clock framework, and gets the node's pinmux (GPIO18-21,
 * ALT0, applied by the driver core at bind) and its DMA memory through the node's own device (the /soc bus's dma-ranges).
 * Which of the ten rates it offers is decided at bind from what the clock framework answers (clk_round_rate).
 *
 * What it never does: no ALSA card or control, no volume or mixer, no conversion (the ring's S32_LE frames go out bit for bit),
 * no interrupt, no watchdog, no GPIO outside the node's pinmux, nothing of the firmware or the bootloader.
 */
#include <linux/module.h>
#include <linux/kernel.h>
#include <linux/kthread.h>
#include <linux/hrtimer.h>
#include <linux/miscdevice.h>
#include <linux/fs.h>
#include <linux/mm.h>
#include <linux/slab.h>
#include <linux/sched.h>
#include <linux/delay.h>
#include <linux/io.h>
#include <linux/uaccess.h>
#include <linux/atomic.h>
#include <linux/mutex.h>
#include <linux/dma-mapping.h>
#include <linux/of.h>
#include <linux/of_address.h>
#include <linux/of_device.h>
#include <linux/of_platform.h>
#include <linux/platform_device.h>
#include <linux/clk.h>
#include <linux/clk-provider.h>
#include <dt-bindings/clock/bcm2835.h>
#include "zfrelease.h"
#include "trcore.h"
#include "i2score.h"
#include "i2sclk.h"

/* the PCM block (sound/soc/bcm/bcm2835-i2s.c) */
#define PCM_CS 0x00
#define PCM_FIFO 0x04
#define PCM_MODE 0x08
#define PCM_RXC 0x0c
#define PCM_TXC 0x10
#define PCM_DREQ 0x14
#define PCM_INTEN 0x18
#define PCM_CS_STBY BIT(25)
#define PCM_CS_SYNC BIT(24)
#define PCM_CS_TXE BIT(21)
#define PCM_CS_TXERR BIT(15)
#define PCM_CS_RXERR BIT(16)
#define PCM_CS_DMAEN BIT(9)
#define PCM_CS_RXTHR(v) ((v) << 7)
#define PCM_CS_TXTHR(v) ((v) << 5)
#define PCM_CS_RXCLR BIT(4)
#define PCM_CS_TXCLR BIT(3)
#define PCM_CS_TXON BIT(2)
#define PCM_CS_RXON BIT(1)
#define PCM_CS_EN BIT(0)
#define PCM_MODE_CLKI BIT(22)
#define PCM_MODE_FSI BIT(20)
#define PCM_MODE_FLEN(v) ((v) << 10)
#define PCM_MODE_FSLEN(v) (v)
#define PCM_CH_WEX BIT(15)
#define PCM_CH_EN BIT(14)
#define PCM_CH_POS(v) ((v) << 4)
#define PCM_CH_WID(v) (v)
#define PCM_CH1(v) ((v) << 16)
#define PCM_CH2(v) (v)
#define PCM_DREQ_VAL ((0x10u << 24) | (0x30u << 16) | (0x30u << 8) | 0x20u) /* the stock TX_PANIC, RX_PANIC, TX, RX levels */

/* one legacy DMA channel (drivers/dma/bcm2835-dma.c) */
#define DMA_CS 0x00
#define DMA_ADDR 0x04
#define DMA_SOURCE_AD 0x0c
#define DMA_NEXTCB 0x1c
#define DMA_DEBUG 0x20
#define DMA_CHAN_SIZE 0x100
#define DMA_CS_ACTIVE BIT(0)
#define DMA_CS_ERR BIT(8)
#define DMA_CS_ABORT BIT(30)
#define DMA_CS_RESET BIT(31)
#define DMA_DEBUG_LITE BIT(28)
#define DMA_FULL_CHANS 0x7fu /* channels 0-6 are the full kind; 7-10 lite; 11-14 the 40-bit kind, which this module does not drive */

#define ZFR_DRAIN_POLL_MS 5
#define ZFR_DRAIN_START_NS (100 * NSEC_PER_MSEC) /* a drain from ARMED: the next refill starts it; past a period and this, ETIMEDOUT */

static unsigned int period_us = 100000;
module_param(period_us, uint, 0444);
MODULE_PARM_DESC(period_us, "refill period (100 ms, as the USB back-end)");
static unsigned int nper = 3;
module_param(nper, uint, 0444);
MODULE_PARM_DESC(nper, "refill periods the slots reach ahead of the DMA after each refill (the queue)");
static unsigned int min_ahead_us = 150000;
module_param(min_ahead_us, uint, 0444);
MODULE_PARM_DESC(min_ahead_us, "a short ring is an underrun (silence written) only when the slots reach less than this ahead; else the refill waits");
static unsigned int refill_cpu = 1;
module_param(refill_cpu, uint, 0444);
MODULE_PARM_DESC(refill_cpu, "the CPU the refill kthread is bound to (the audio core)");
static unsigned int ring_kb = 4096;
module_param(ring_kb, uint, 0444);
MODULE_PARM_DESC(ring_kb, "the one coherent DMA buffer (ring + one page for guard and silence); 4096 = the order-10 maximum");
static unsigned int phase_pct = 50;
module_param(phase_pct, uint, 0444);
MODULE_PARM_DESC(phase_pct, "the first refill runs this % of a period after START");
static int dma_chan = -1;
module_param(dma_chan, int, 0444);
MODULE_PARM_DESC(dma_chan, "the legacy DMA channel (-1: the highest full channel of the controller's brcm,dma-channel-mask)");
static unsigned int max_rate = 768000;
module_param(max_rate, uint, 0444);
MODULE_PARM_DESC(max_rate, "the highest rate offered (768000; 384000 keeps the bit clock within the documented 25 MHz)");
static unsigned int max_err_ppb = 5000;
module_param(max_err_ppb, uint, 0444);
MODULE_PARM_DESC(max_err_ppb, "a rate is offered only if the PCM clock makes its bit clock within this of rate x 64 (5 ppm); under exact_clock=1 a rate is offered if it can be steered, whatever its stock error");
static bool exact_clock;
module_param(exact_clock, bool, 0444);
MODULE_PARM_DESC(exact_clock, "1: the bit clock averages exactly 64 x the rate against the 54 MHz reference, the PCM divider steered between the clock driver's and the next (DESIGN.md \"The exact bit clock\"); 0: the clock driver's divider alone");

/* the rates of the I2S output, 44.1 to 768 kHz; offered at bind
 * only where the PCM clock can make them (zfr_rates_probe) */
static const u32 zfr_rates[] = { 44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000 };
#define ZFR_NRATES ARRAY_SIZE(zfr_rates)
static int clk_test_steps;
module_param(clk_test_steps, int, 0444);
MODULE_PARM_DESC(clk_test_steps, "a listening test only (DESIGN.md \"The deliberate offset\"): N != 0 runs the bit clock at the clock driver's PCM divider + N fraction steps, fixed (positive: slower), a rate further off than 2000 ppm refused; exact_clock is then ignored; 0: off");

static bool idle_clocks;
module_param(idle_clocks, bool, 0444);
MODULE_PARM_DESC(idle_clocks, "1: after a STOP the bit clock, LRCK and the DMA ring run on at the last rate, all silence, and a START at that rate joins them without stopping the clocks (DESIGN.md \"The clocks between streams\"); 0: the clocks stop at every STOP (the default, as before)");

/* exact_clock's steering, unless the deliberate offset is on (it wins, and says so at load) */
static inline bool zfr_exact_mode(void)
{
	return exact_clock && !clk_test_steps;
}

#define ZFR_RATE_EXACT 100 /* a rate's refusal: exact_clock=1 cannot steer the PCM clock the driver offers for it */
#define ZFR_RATE_TEST 101  /* a rate's refusal: clk_test_steps gives no divider, or one further off than 2000 ppm */
static const char *const zfr_states[] = { "idle", "armed", "running", "stopping", "failed" };

struct zfr {
	struct mutex lock; /* START, STOP, close; never taken by the kthread */
	bool open;
	struct device_node *np, *dma_np;
	struct platform_device *pdev; /* the I2S node's device, bound to this driver: its pinmux and its DMA memory */
	struct clk *clk;
	/* the rates offered (at bind, from the clock framework), and the ones refused with the bit clock the clock offered */
	u32 rates[ZFR_NRATES], nrates;
	u32 refused[ZFR_NRATES], nrefused;
	u64 refused_hz[ZFR_NRATES];
	int refused_why[ZFR_NRATES];
	/* each rate offered: the clock framework's own answer at bind, set on the disabled clock as START sets it: its bit clock, the
	 * parent it chose and that parent's rate, the divider (0: not the 12.12 divider's rate) and the error */
	struct zfr_rate_clk {
		u64 bclk_hz, parent_hz;
		const char *parent_name;
		u32 div;
		s64 err_ppb;
	} rate_clk[ZFR_NRATES];
	/* clk_test_steps: each rate offered, its test divider and offset (as rates[]); at START the one written */
	u32 test_div[ZFR_NRATES], test_div_now;
	s64 test_ppb[ZFR_NRATES], test_ppb_now;
	void __iomem *pcm, *dma;
	struct resource *pcm_res, *dma_res;
	u32 chan, chan_mask, dreq;
	bool lite;
	/* the buffer: ring, then one page for the guard and the silence (trc_geom) */
	void *buf;
	dma_addr_t buf_dma;
	u32 alloc_bytes, ring_map_bytes;
	/* the control blocks: I2C_NSLOTS x 3, then the word X copies (the silence area's bus address) */
	struct i2c_cb *cbs;
	dma_addr_t cbs_dma;
	u32 cbs_bytes;
	u32 *konst;
	struct i2c_map map;
	struct i2c_slot *slots;
	struct page *ctl_page;
	struct zfrelease_ctl *ctl;
	struct miscdevice misc;
	bool misc_on;
	/* the stream */
	struct task_struct *thr;
	u32 state, rate, generation;
	struct i2c_stream st;
	u64 start_frames, start_at_ns;
	bool data_started, data_seen;
	ktime_t t_start;
	atomic_t failed;
	int fail_why;
	bool drain, drain_done;
	u64 drain_wr;
	u64 rd, rd_seq;
	struct i2c_obs obs; /* the last look at the DMA */
	/* the clock, as set at START */
	u64 parent_hz, bclk_hz;
	u32 div, fb;
	s64 err_ppb;
	const char *parent_name;
	/* the exact bit clock (exact_clock=1): cprman's registers, the K blocks (one a slot: a 4-byte copy of the next divider
	 * into CM_PCMDIV, linked after the slot's X only where the divider changes), the plan, the steering of the stream */
	void __iomem *cm;
	u32 cm_div_bus;       /* CM_PCMDIV's bus address, the K blocks' destination */
	struct i2c_cb *kcbs;  /* I2C_NSLOTS K blocks, after the konst word */
	u32 *kwords;          /* I2C_NSLOTS dividers (with the password), the K blocks' sources */
	u32 kcbs_bus, kwords_bus;
	u32 *kdiv;            /* the plan as the memory holds it: slot j's K block writes kdiv[j], 0: not linked */
	struct i2k ks;
	struct i2k_parent kp;
	bool steer;           /* steering this stream (until it stops, or is lost) */
	bool steer_cleanup;   /* lost: the links are being taken out */
	bool steer_put_back;  /* lost by our own fault (account, plan, raced): once no link is left, D0 goes back from the CPU */
	u32 d_fw;             /* the divider the clock driver wrote at START */
	u32 pll_regs[3];      /* PLLD's A2W control, fraction and PER registers at START (0s: the parent is xosc) */
	const char *steer_lost; /* why the steering stopped before the stream did (NULL: it did not) */
	/* idle_clocks: the ring parked between streams (the clocks, the PCM block and the DMA on, all silence), and the module's
	 * own counts of how STARTs found the clocks (the module's life, never reset) */
	struct i2c_life life; /* what runs (the clock, the DMA, the thread), parked or not, the counts, the divider to put back */
	bool closing;         /* unload or shutdown began: no START, and a STOP tears everything down */
	u64 steer_ga0;        /* the slot the steering's account began at (0, or the joined slot) */
	/* the stream's counters */
	u64 refills, late_max_ns, contract_errors, races, stalls, dma_errors, pos_errors, fifo_errors;
	u64 q_min, q_max;
	u32 cpus_seen;
};

static struct zfr *g_zfr;

#define PUB(field, v) WRITE_ONCE(zfr->ctl->field, (v))

static u32 pcm_r(struct zfr *zfr, u32 reg)
{
	return readl(zfr->pcm + reg);
}

static void pcm_w(struct zfr *zfr, u32 reg, u32 v)
{
	writel(v, zfr->pcm + reg);
}

static void zfr_set_state(struct zfr *zfr, u32 s)
{
	WRITE_ONCE(zfr->state, s);
	smp_store_release(&zfr->ctl->state, s);
}

/* ---------- the DMA channel and the PCM block ---------- */

/* the channel stopped and reset, as the stock driver's bcm2835_dma_abort does it (MMIO only: callable from the kthread). A
 * channel not mapped (a bind refused before or at the channel, the channel in use by somebody else) is never touched. */
static void zfr_dma_stop(struct zfr *zfr)
{
	long timeout = 100;

	if (!zfr->dma)
		return;
	if (!readl(zfr->dma + DMA_ADDR)) {
		writel(DMA_CS_RESET, zfr->dma + DMA_CS);
		return;
	}
	writel(0, zfr->dma + DMA_NEXTCB);
	writel(readl(zfr->dma + DMA_CS) | DMA_CS_ABORT | DMA_CS_ACTIVE, zfr->dma + DMA_CS);
	while ((readl(zfr->dma + DMA_CS) & DMA_CS_ABORT) && --timeout)
		cpu_relax();
	writel(readl(zfr->dma + DMA_CS) & ~DMA_CS_ACTIVE, zfr->dma + DMA_CS);
	writel(DMA_CS_RESET, zfr->dma + DMA_CS);
}

/* the FIFOs cleared as the stock driver does (bcm2835_i2s_clear_fifos): transmit off, clear, two PCM clocks (the SYNC bit's
 * echo), the transmitter as it was */
static void zfr_pcm_clear(struct zfr *zfr)
{
	u32 cs = pcm_r(zfr, PCM_CS), on = cs & (PCM_CS_TXON | PCM_CS_RXON), sync;
	int timeout = 1000;

	pcm_w(zfr, PCM_CS, cs & ~(PCM_CS_TXON | PCM_CS_RXON | PCM_CS_TXERR | PCM_CS_RXERR));
	pcm_w(zfr, PCM_CS, (pcm_r(zfr, PCM_CS) & ~(PCM_CS_TXERR | PCM_CS_RXERR)) | PCM_CS_TXCLR | PCM_CS_RXCLR);
	sync = pcm_r(zfr, PCM_CS) & PCM_CS_SYNC;
	pcm_w(zfr, PCM_CS, (pcm_r(zfr, PCM_CS) & ~(PCM_CS_SYNC | PCM_CS_TXERR | PCM_CS_RXERR)) | (sync ^ PCM_CS_SYNC));
	while (--timeout && (pcm_r(zfr, PCM_CS) & PCM_CS_SYNC) == sync)
		cpu_relax();
	if (!timeout)
		pr_warn("zfrelease: the PCM block's SYNC did not echo (is its clock running?)\n");
	pcm_w(zfr, PCM_CS, (pcm_r(zfr, PCM_CS) & ~(PCM_CS_TXERR | PCM_CS_RXERR)) | on);
}

/* nothing more goes out: the DMA stopped, the transmitter off (MMIO only: callable from the kthread) */
static void zfr_quiet(struct zfr *zfr)
{
	zfr_dma_stop(zfr);
	pcm_w(zfr, PCM_CS, pcm_r(zfr, PCM_CS) & ~(PCM_CS_TXON | PCM_CS_TXERR | PCM_CS_RXERR));
}

/* the block off and its clock released: the clocks and the data line are quiet */
static void zfr_pcm_off(struct zfr *zfr)
{
	bool on = zfr->life.clk_on;
	u32 d;

	zfr_quiet(zfr);
	if (on) {
		zfr_pcm_clear(zfr);
		pcm_w(zfr, PCM_CS, 0); /* EN, STBY and DMAEN off */
		clk_disable_unprepare(zfr->clk);
		zfr->steer = false;
	} else {
		pcm_w(zfr, PCM_CS, 0);
	}
	d = i2c_life_off(&zfr->life); /* nothing runs, nothing parked; the divider to put back (exact_clock, clk_test_steps) */
	if (d) { /* the clock is off: the clock driver's own divider back, as it set it */
		if (readl(zfr->cm + I2K_CM_PCMCTL) & (I2K_CM_ENAB | I2K_CM_BUSY))
			pr_warn("zfrelease: the PCM clock is still busy after its stop: divider 0x%06x left\n",
				readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK);
		else
			writel(I2K_CM_PASSWORD | d, zfr->cm + I2K_CM_PCMDIV);
	}
}

/* slot j's control blocks into the ring (the refill writes only slots the DMA is margin_slots or more away from) */
static void zfr_write_slot(struct zfr *zfr, u32 j, u32 a, u32 off)
{
	struct i2c_cb cb[I2C_CB_PER_SLOT];
	struct i2c_cb *d = &zfr->cbs[j * I2C_CB_PER_SLOT];
	unsigned int i;

	i2c_slot_cbs(&zfr->map, j, a, off, cb);
	if (zfr->kdiv && zfr->kdiv[j]) /* exact_clock: the slot's K block stays linked (the plan's, i2k_plan) */
		cb[I2C_CB_X].next = zfr->kcbs_bus + j * I2C_CB_BYTES;
	for (i = 0; i < I2C_CB_PER_SLOT; i++) {
		WRITE_ONCE(d[i].ti, cb[i].ti);
		WRITE_ONCE(d[i].dst, cb[i].dst);
		WRITE_ONCE(d[i].len, cb[i].len);
		WRITE_ONCE(d[i].stride, cb[i].stride);
		WRITE_ONCE(d[i].next, cb[i].next);
		WRITE_ONCE(d[i].rsv[0], 0);
		WRITE_ONCE(d[i].rsv[1], 0);
		WRITE_ONCE(d[i].src, cb[i].src);
	}
}

static void zfr_emit(void *ctx, u32 j, u32 a, u32 off, u32 guard_len)
{
	struct zfr *zfr = ctx;

	if (guard_len) /* the slot that runs past the ring's end reads its tail from the guard: the ring's head, frames below wr */
		memcpy((u8 *)zfr->buf + zfr->st.g.guard_off, (u8 *)zfr->buf + zfr->st.g.ring_off, guard_len);
	zfr_write_slot(zfr, j, a, off);
}

/* where the DMA is: its control block's address (read twice around its source register, so the two belong together) */
static int zfr_where(struct zfr *zfr, u32 *conblk, u32 *src)
{
	u32 a1, a2, s;
	int i;

	for (i = 0; i < 4; i++) {
		a1 = readl(zfr->dma + DMA_ADDR);
		s = readl(zfr->dma + DMA_SOURCE_AD);
		a2 = readl(zfr->dma + DMA_ADDR);
		if (a1 == a2) {
			/* exact_clock: a K block (run after slot j's X, before slot j + 1's D) is read as slot j's X, the slot's end */
			if (zfr->kcbs && a1 >= zfr->kcbs_bus && a1 - zfr->kcbs_bus < I2C_NSLOTS * I2C_CB_BYTES &&
			    !((a1 - zfr->kcbs_bus) % I2C_CB_BYTES))
				a1 = zfr->map.cb_bus + ((a1 - zfr->kcbs_bus) / I2C_CB_BYTES) * I2C_CB_PER_SLOT * I2C_CB_BYTES +
				     I2C_CB_X * I2C_CB_BYTES;
			*conblk = a1;
			*src = s;
			return 0;
		}
	}
	return -EAGAIN;
}

/* ---------- the exact bit clock (exact_clock=1; DESIGN.md "The exact bit clock") ---------- */

/* the steering's constants for the rate, once clk_set_rate has run and before the clock is enabled: the parent's exact rate from
 * its own registers, the two dividers, the clock driver's divider read back. A rate that cannot be steered is refused. */
static int zfr_exact_prepare(struct zfr *zfr, u32 rate)
{
	u32 d, ctl;

	zfr->steer = false;
	zfr->steer_cleanup = false;
	zfr->steer_put_back = false;
	zfr->steer_lost = NULL;
	memset(zfr->pll_regs, 0, sizeof(zfr->pll_regs));
	memset(zfr->kdiv, 0, I2C_NSLOTS * sizeof(*zfr->kdiv));
	if (zfr->parent_name && !strcmp(zfr->parent_name, "plld_per")) {
		zfr->pll_regs[0] = readl(zfr->cm + I2K_A2W_PLLD_CTRL);
		zfr->pll_regs[1] = readl(zfr->cm + I2K_A2W_PLLD_FRAC);
		zfr->pll_regs[2] = readl(zfr->cm + I2K_A2W_PLLD_PER);
		if (i2k_parent_pll(zfr->pll_regs[0], zfr->pll_regs[1], zfr->pll_regs[2], &zfr->kp)) {
			pr_warn("zfrelease: exact_clock: PLLD's registers give no rate (A2W 0x%08x, FRAC 0x%08x, PER 0x%08x): %u Hz refused\n",
				zfr->pll_regs[0], zfr->pll_regs[1], zfr->pll_regs[2], rate);
			return -EIO;
		}
	} else if (zfr->parent_name && !strcmp(zfr->parent_name, "xosc")) {
		i2k_parent_xosc(&zfr->kp);
	} else {
		pr_warn("zfrelease: exact_clock: the PCM clock's parent is %s, neither plld_per nor xosc: %u Hz refused\n",
			zfr->parent_name ? zfr->parent_name : "?", rate);
		return -EINVAL;
	}
	if (i2k_init(&zfr->ks, &zfr->kp, rate, I2C_SLOT_FRAMES)) {
		pr_warn("zfrelease: exact_clock: %u Hz cannot be steered from %s (54 MHz x %llu / %llu)\n", rate, zfr->parent_name,
			zfr->kp.num, zfr->kp.den);
		return -EINVAL;
	}
	d = readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK;
	ctl = readl(zfr->cm + I2K_CM_PCMCTL);
	if (d != zfr->ks.d0 && d != zfr->ks.d0 + 1) {
		pr_warn("zfrelease: exact_clock: the clock driver wrote divider 0x%06x for %u Hz, not 0x%06x or the next: refused\n", d,
			rate, zfr->ks.d0);
		return -EIO;
	}
	if (!i2k_exact(&zfr->ks) && !(ctl & I2K_CM_FRAC)) {
		pr_warn("zfrelease: exact_clock: the PCM clock's MASH is off (CTL 0x%08x): %u Hz refused\n", ctl, rate);
		return -EIO;
	}
	zfr->d_fw = zfr->ks.d0; /* the clock driver's own (floor): put back at STOP whatever the register holds */
	i2k_start(&zfr->ks, d); /* the plan starts from the divider the register holds now */
	zfr->steer = true;
	zfr->fb = i2k_fb_q16(rate);
	return 0;
}

/* clk_test_steps: the parent's exact ratio for the parent the clock driver chose (plld_per from PLLD's registers, or xosc) */
static int zfr_parent_ratio(struct zfr *zfr, const char *name, struct i2k_parent *p)
{
	if (name && !strcmp(name, "plld_per"))
		return i2k_parent_pll(readl(zfr->cm + I2K_A2W_PLLD_CTRL), readl(zfr->cm + I2K_A2W_PLLD_FRAC),
				      readl(zfr->cm + I2K_A2W_PLLD_PER), p) ? -EIO : 0;
	if (name && !strcmp(name, "xosc")) {
		i2k_parent_xosc(p);
		return 0;
	}
	return -EINVAL;
}

/* clk_test_steps: rate's test divider and offset from the parent the driver chose, whose own divider must be D0 (i2k_test's);
 * 0, or -ERANGE (logged with the reason) */
static int zfr_test_rate(struct zfr *zfr, u32 rate, const char *parent, u32 driver_div, u32 *div, s64 *ppb)
{
	struct i2k_parent p;
	int r;

	if (zfr_parent_ratio(zfr, parent, &p)) {
		pr_info("zfrelease: clk_test_steps: %u Hz refused: its parent %s is neither plld_per nor xosc\n", rate, parent ? parent : "?");
		return -ERANGE;
	}
	r = i2k_test(&p, rate, clk_test_steps, div, ppb);
	if (r == I2K_TEST_RANGE) {
		pr_info("zfrelease: clk_test_steps: %u Hz refused: %d steps from the clock driver's divider is no divider (2.0 .. 4095.0)\n",
			rate, clk_test_steps);
		return -ERANGE;
	}
	if ((u32)((s64)*div - clk_test_steps) != driver_div) {
		pr_info("zfrelease: clk_test_steps: %u Hz refused: the clock driver's divider 0x%06x is not 0x%06llx\n", rate, driver_div,
			(s64)*div - clk_test_steps);
		return -ERANGE;
	}
	if (r == I2K_TEST_PPM) {
		pr_info("zfrelease: clk_test_steps: %u Hz refused: %d steps (divider 0x%06x) is %lld ppb off, more than +-%d ppb\n", rate,
			clk_test_steps, *div, *ppb, I2K_TEST_MAX_PPB);
		return -ERANGE;
	}
	return 0;
}

/* clk_test_steps at START, after clk_set_rate and before the clock is enabled: the test divider written into the stopped clock (the
 * driver's enable sets ENAB alone and leaves the divider), read back; the driver's goes back at STOP (zfr_pcm_off) */
static int zfr_test_prepare(struct zfr *zfr, u32 rate)
{
	u32 div, d, ctl;
	s64 ppb;
	int ret;

	ret = zfr_test_rate(zfr, rate, zfr->parent_name, zfr->div, &div, &ppb);
	if (ret)
		return ret;
	d = readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK;
	ctl = readl(zfr->cm + I2K_CM_PCMCTL);
	if (d != zfr->div || (ctl & (I2K_CM_ENAB | I2K_CM_BUSY))) {
		pr_warn("zfrelease: clk_test_steps: the PCM clock reads divider 0x%06x (CTL 0x%08x), not the driver's 0x%06x stopped: %u Hz refused\n",
			d, ctl, zfr->div, rate);
		return -EIO;
	}
	zfr->d_fw = zfr->div;
	zfr->life.restore = true;
	zfr->life.div_fw = zfr->d_fw;
	writel(I2K_CM_PASSWORD | div, zfr->cm + I2K_CM_PCMDIV);
	d = readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK;
	if (d != div) {
		writel(I2K_CM_PASSWORD | zfr->d_fw, zfr->cm + I2K_CM_PCMDIV);
		zfr->life.restore = false;
		pr_warn("zfrelease: clk_test_steps: divider 0x%06x written, 0x%06x read back: %u Hz refused\n", div, d, rate);
		return -EIO;
	}
	pr_warn("zfrelease: clk_test_steps=%d: %u Hz at divider 0x%06x (the driver's 0x%06x), %lld ppb off: a listening test, not a stream to keep\n",
		clk_test_steps, rate, div, zfr->d_fw, ppb);
	zfr->div = div;
	zfr->err_ppb = ppb;
	zfr->fb = i2c_fb_q16(zfr->parent_hz, div);
	WRITE_ONCE(zfr->test_div_now, div);
	WRITE_ONCE(zfr->test_ppb_now, ppb);
	return 0;
}

/* a plan entry that changed: slot j's K block writes div after the slot (its source word first), or X goes straight on */
static void zfr_link(void *ctx, u32 j, u32 div)
{
	struct zfr *zfr = ctx;
	struct i2c_cb *x = &zfr->cbs[j * I2C_CB_PER_SLOT + I2C_CB_X];

	if (div) {
		WRITE_ONCE(zfr->kwords[j], I2K_CM_PASSWORD | div);
		wmb(); /* the divider before the link to it */
		WRITE_ONCE(x->next, zfr->kcbs_bus + j * I2C_CB_BYTES);
	} else {
		WRITE_ONCE(x->next, zfr->map.cb_bus + ((j + 1) % I2C_NSLOTS) * I2C_CB_PER_SLOT * I2C_CB_BYTES);
	}
}

/* START, after the slots are silent and before the DMA runs: the K blocks (each a 4-byte copy of its word into CM_PCMDIV, then the
 * next slot's D) and the plan from slot 0 to the target, linked straight away */
static void zfr_steer_arm(struct zfr *zfr)
{
	u64 first;
	u32 j;

	if (!zfr->steer)
		return;
	for (j = 0; j < I2C_NSLOTS; j++) {
		struct i2c_cb *k = &zfr->kcbs[j];

		k->ti = I2C_TI_CLEAR;
		k->src = zfr->kwords_bus + j * 4;
		k->dst = zfr->cm_div_bus;
		k->len = 4;
		k->stride = 0;
		k->next = zfr->map.cb_bus + ((j + 1) % I2C_NSLOTS) * I2C_CB_PER_SLOT * I2C_CB_BYTES;
		k->rsv[0] = k->rsv[1] = 0;
		zfr->kwords[j] = I2K_CM_PASSWORD | zfr->d_fw;
	}
	i2k_plan(&zfr->ks, zfr->kdiv, I2C_NSLOTS, 0, zfr->st.c.target_slots, zfr_link, zfr, &first);
	zfr->life.restore = true;
	zfr->life.div_fw = zfr->d_fw;
	wmb();
}

/* the steering stopped: the links outside the DMA's reach go at once, those within it at the next refill (every K word holds
 * the clock driver's divider first, so any K block that still runs writes that). put_back (our own fault: account, plan, raced):
 * once no link is left, the clock driver's divider is written from the CPU if the register still holds D0 + 1 (the last K block run
 * may have written it, and no K block may be left to undo it); never after pll-changed or divider-moved, where someone else changed
 * the clock and it is left as it is */
static void zfr_steer_lost(struct zfr *zfr, const char *why, bool put_back)
{
	u32 j;

	zfr->steer = false;
	zfr->steer_cleanup = true;
	zfr->steer_put_back = put_back;
	WRITE_ONCE(zfr->steer_lost, why);
	for (j = 0; j < I2C_NSLOTS; j++)
		WRITE_ONCE(zfr->kwords[j], I2K_CM_PASSWORD | zfr->d_fw);
	wmb();
	pr_warn("zfrelease: exact_clock: steering stopped: %s (divider 0x%06x; %s)\n", why, readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK,
		put_back ? "the clock driver's goes back once no link is left" : "the clock is left as it is");
}

/* take out every link the DMA cannot reach before this refill ends (outside gnow .. gnow + margin); done when none is left */
static void zfr_steer_unlink(struct zfr *zfr, u64 gnow)
{
	u32 j, left = 0;
	u64 g;

	for (g = gnow; g < gnow + I2C_NSLOTS; g++) {
		j = (u32)(g % I2C_NSLOTS);
		if (!zfr->kdiv[j])
			continue;
		if (g < gnow + zfr->st.c.margin_slots) {
			left++;
			continue;
		}
		zfr->kdiv[j] = 0;
		zfr_link(zfr, j, 0);
	}
	wmb();
	if (left)
		return;
	zfr->steer_cleanup = false;
	if (zfr->steer_put_back) { /* no K block can run any more (and every K word says d_fw): no race with the DMA */
		u32 d = readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK;

		zfr->steer_put_back = false;
		if (d != zfr->d_fw && d == zfr->ks.d0 + 1) {
			writel(I2K_CM_PASSWORD | zfr->d_fw, zfr->cm + I2K_CM_PCMDIV);
			pr_warn("zfrelease: exact_clock: the last links are out: divider 0x%06x back to the clock driver's 0x%06x (now 0x%06x)\n", d,
				zfr->d_fw, readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK);
		}
	}
}

/* one refill's steering, right after its look at the DMA (in slot gnow): the slots the DMA has played counted at the divider each
 * ran at, then the plan from the margin to the target; the PLL and the divider must still be what the steering assumes, and the
 * DMA must not have reached the first slot the plan changed, else it stops */
static void zfr_steer(struct zfr *zfr, u64 gnow)
{
	u32 d, conblk = 0, src;
	u64 first = 0;

	if (zfr->steer_cleanup)
		zfr_steer_unlink(zfr, gnow);
	if (!zfr->steer)
		return;
	if (zfr->pll_regs[0] && (readl(zfr->cm + I2K_A2W_PLLD_CTRL) != zfr->pll_regs[0] ||
				readl(zfr->cm + I2K_A2W_PLLD_FRAC) != zfr->pll_regs[1] ||
				readl(zfr->cm + I2K_A2W_PLLD_PER) != zfr->pll_regs[2])) {
		zfr_steer_lost(zfr, "pll-changed", false);
		zfr_steer_unlink(zfr, gnow);
		return;
	}
	d = readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK;
	if (d != zfr->ks.d0 && d != zfr->ks.d0 + 1) {
		zfr_steer_lost(zfr, "divider-moved", false);
		zfr_steer_unlink(zfr, gnow);
		return;
	}
	if (i2k_account(&zfr->ks, zfr->kdiv, I2C_NSLOTS, gnow)) {
		zfr_steer_lost(zfr, "account", true);
		zfr_steer_unlink(zfr, gnow);
		return;
	}
	if (!i2k_plan(&zfr->ks, zfr->kdiv, I2C_NSLOTS, gnow + zfr->st.c.margin_slots, gnow + zfr->st.c.target_slots, zfr_link, zfr,
		      &first)) {
		if (zfr->ks.fault) {
			zfr_steer_lost(zfr, "plan", true);
			zfr_steer_unlink(zfr, gnow);
		}
		return;
	}
	wmb(); /* the plan's blocks are in memory before the check */
	if (zfr_where(zfr, &conblk, &src) || i2c_raced(&zfr->map, &zfr->obs, conblk, ktime_get_ns(), first, zfr->rate)) {
		zfr_steer_lost(zfr, "raced", true);
		zfr_steer_unlink(zfr, gnow);
	}
}

/* the cprman block the PCM clock comes from (the node's `clocks` phandle: cprman, BCM2835_CLOCK_PCM), mapped for exact_clock */
static int zfr_map_cm(struct zfr *zfr)
{
	struct of_phandle_args args;
	struct resource r;
	const __be32 *reg;
	u64 bus;
	int ret;

	ret = of_parse_phandle_with_args(zfr->np, "clocks", "#clock-cells", 0, &args);
	if (ret)
		return ret;
	if (args.args_count != 1 || args.args[0] != BCM2835_CLOCK_PCM) {
		pr_err("zfrelease: exact_clock: %pOF's clock is not cprman's pcm (%pOF, %u cells, %u)\n", zfr->np, args.np,
		       args.args_count, args.args_count ? args.args[0] : 0);
		of_node_put(args.np);
		return -ENODEV;
	}
	ret = of_address_to_resource(args.np, 0, &r);
	reg = of_get_address(args.np, 0, NULL, NULL); /* untranslated: the DMA's view, 0x7e101000 */
	bus = reg ? of_read_number(reg, of_n_addr_cells(args.np)) + I2K_CM_PCMDIV : 0;
	of_node_put(args.np);
	if (ret)
		return ret;
	if (!reg || bus > U32_MAX || resource_size(&r) < I2K_A2W_PLLD_PER + 4)
		return -EINVAL;
	zfr->cm_div_bus = (u32)bus;
	zfr->cm = ioremap(r.start, resource_size(&r));
	return zfr->cm ? 0 : -ENOMEM;
}

/* ---------- the refill (the kthread on refill_cpu) ---------- */

static void zfr_publish(struct zfr *zfr)
{
	PUB(refills, zfr->refills);
	PUB(refill_late_max_ns, zfr->late_max_ns);
	PUB(underrun_events, zfr->st.underrun_events);
	PUB(underrun_frames, zfr->st.underrun_frames);
	PUB(queue_empty, zfr->st.queue_empty);
	PUB(fb_q16, zfr->fb);
}

/* rd and rd_ns as one pair under rd_seq (CONTRACT.md "The rd/rd_ns pair") */
static void zfr_set_rd(struct zfr *zfr, u64 rd, u64 ns)
{
	WRITE_ONCE(zfr->ctl->rd_seq, ++zfr->rd_seq); /* odd */
	smp_wmb();
	smp_store_release(&zfr->ctl->rd_ns, ns);
	smp_store_release(&zfr->ctl->rd, rd);
	smp_store_release(&zfr->ctl->rd_seq, ++zfr->rd_seq); /* even */
	smp_store_release(&zfr->rd, rd);
}

static u64 zfr_wr(struct zfr *zfr)
{
	if (smp_load_acquire(&zfr->ctl->generation_seen) != zfr->generation)
		return 0;
	return smp_load_acquire(&zfr->ctl->wr);
}

/* the DMA's place: 0 and *gnow, or the stream fails (an error bit, a block not ours, a DMA that did not move in a period) */
static int zfr_look(struct zfr *zfr, u64 now, u64 *gnow, bool check_stall)
{
	u32 conblk = 0, src = 0, cs;
	u64 rd = zfr->st.rd;
	int r;

	cs = readl(zfr->dma + DMA_CS);
	if (cs & DMA_CS_ERR) {
		zfr->dma_errors++;
		pr_warn("zfrelease: the DMA channel reports an error (CS 0x%08x, DEBUG 0x%08x)\n", cs, readl(zfr->dma + DMA_DEBUG));
		return -EIO;
	}
	r = zfr_where(zfr, &conblk, &src);
	if (!r)
		r = i2c_observe(&zfr->st, &zfr->map, &zfr->obs, conblk, src, now, check_stall, gnow);
	if (r == -2) {
		zfr->stalls++;
		pr_warn("zfrelease: the DMA has not moved in a refill period (CONBLK_AD 0x%08x)\n", conblk);
		return -EIO;
	}
	if (r) {
		zfr->pos_errors++;
		pr_warn("zfrelease: the DMA is at no control block of ours (%d, CONBLK_AD 0x%08x)\n", r, conblk);
		return -EIO;
	}
	if (zfr->st.rd != rd)
		zfr_set_rd(zfr, zfr->st.rd, now);
	return 0;
}

/* one refill: 0 go on, -1 the stream failed */
static int zfr_refill(struct zfr *zfr, ktime_t due)
{
	u64 now = ktime_get_ns(), wr, rd, wr_eff, gnow;
	s64 late = (s64)(now - ktime_to_ns(due));
	struct i2c_out o;
	u32 cs, conblk = 0, src;
	bool drain, bad;
	int r;

	zfr->refills++;
	i2c_life_refill(&zfr->life); /* counted if it ever ran parked (never: the thread is gone first) */
	if (late > 0 && (u64)late > zfr->late_max_ns)
		zfr->late_max_ns = late;
	zfr->cpus_seen |= BIT(raw_smp_processor_id() & 31);
	PUB(refill_ns, now);
	if (atomic_read(&zfr->failed))
		return -1;
	cs = pcm_r(zfr, PCM_CS);
	if (cs & PCM_CS_TXERR) { /* the FIFO ran empty on the wire (it never should: the DMA keeps it filled); counted, cleared */
		zfr->fifo_errors++;
		pcm_w(zfr, PCM_CS, (cs & ~PCM_CS_RXERR) | PCM_CS_TXERR);
	}
	r = zfr_look(zfr, now, &gnow, true);
	if (r) {
		zfr->fail_why = r;
		return -1;
	}
	zfr_steer(zfr, gnow);

	drain = READ_ONCE(zfr->drain);
	smp_rmb(); /* drain before drain_wr (zfr_stop writes drain_wr, then drain) */
	wr = zfr_wr(zfr);
	if (drain && wr > zfr->drain_wr)
		wr = zfr->drain_wr;
	rd = zfr->st.rd;
	if (!zfr->data_started && trc_start_ok(true, wr, drain ? 0 : zfr->start_frames, now, drain ? 0 : zfr->start_at_ns)) {
		WRITE_ONCE(zfr->data_started, true);
		if (!drain)
			zfr_set_state(zfr, ZFRELEASE_RUNNING);
	}
	if (drain && zfr->state != ZFRELEASE_STOPPING)
		zfr_set_state(zfr, ZFRELEASE_STOPPING);
	if (!zfr->data_started) {
		zfr_publish(zfr);
		return 0;
	}
	if (zfr->data_seen && !drain) { /* the queue depth a refill finds, from the second data refill on */
		if (zfr->st.queued - rd < zfr->q_min)
			zfr->q_min = zfr->st.queued - rd;
		if (zfr->st.queued - rd > zfr->q_max)
			zfr->q_max = zfr->st.queued - rd;
	}
	wr_eff = trc_wr_eff(wr, zfr->st.queued, rd, trc_ring_frames(&zfr->st.g), &bad);
	if (bad)
		zfr->contract_errors++;
	i2c_refill(&zfr->st, gnow, wr_eff, drain, zfr_emit, zfr, &o);
	wmb(); /* the slots' blocks are in memory before the DMA can reach them, and before the check below */
	if (o.written) {
		/* the DMA must not have reached the first slot written: it could have loaded a block half written */
		if (zfr_where(zfr, &conblk, &src)) {
			zfr->pos_errors++;
			zfr->fail_why = -EIO;
			return -1;
		}
		if (i2c_raced(&zfr->map, &zfr->obs, conblk, ktime_get_ns(), o.first_g, zfr->rate)) {
			zfr->races++;
			pr_warn("zfrelease: the DMA reached slot %llu while the refill wrote it (CONBLK_AD 0x%08x; it was at slot %llu)\n",
				o.first_g, conblk, gnow);
			zfr->fail_why = -EIO;
			return -1;
		}
	}
	zfr->data_seen = true;
	smp_store_release(&zfr->ctl->queued, zfr->st.queued);
	if (drain && i2c_drained(&zfr->st, gnow, zfr->drain_wr))
		smp_store_release(&zfr->drain_done, true);
	zfr_publish(zfr);
	return 0;
}

static bool zfr_sleep_until(ktime_t when)
{
	set_current_state(TASK_INTERRUPTIBLE);
	if (kthread_should_stop()) {
		__set_current_state(TASK_RUNNING);
		return false;
	}
	schedule_hrtimeout_range(&when, 0, HRTIMER_MODE_ABS_PINNED);
	return !kthread_should_stop();
}

static int zfr_thread(void *arg)
{
	struct zfr *zfr = arg;
	ktime_t period = ns_to_ktime((u64)period_us * NSEC_PER_USEC);
	ktime_t next = ktime_add(zfr->t_start, ns_to_ktime((u64)period_us * NSEC_PER_USEC * phase_pct / 100));

	PUB(next_refill_ns, ktime_to_ns(next));
	while (zfr_sleep_until(next)) {
		if (zfr_refill(zfr, next) < 0) {
			/* nothing more goes out; STOP (or close) turns the block and its clock off and returns to IDLE */
			zfr_quiet(zfr);
			atomic_set(&zfr->failed, 1);
			zfr_set_state(zfr, ZFRELEASE_FAILED);
			zfr_publish(zfr);
			pr_warn("zfrelease: the stream failed (%d): nothing more is sent\n", zfr->fail_why);
			break;
		}
		next = ktime_add(next, period);
		while (ktime_before(next, ktime_get())) /* a refill later than a whole period: back on the grid */
			next = ktime_add(next, period);
		PUB(next_refill_ns, ktime_to_ns(next));
	}
	while (!kthread_should_stop()) { /* stay until kthread_stop(): STOP needs the task */
		set_current_state(TASK_INTERRUPTIBLE);
		if (!kthread_should_stop())
			schedule();
		__set_current_state(TASK_RUNNING);
	}
	return 0;
}

/* ---------- start and stop (process context, zfr->lock held) ---------- */

/* idle_clocks, exact_clock: the steering parked for the idle silence: every K word the clock driver's divider, then every link
 * out (a K block the DMA has already loaded writes D0 too, or ran before the words changed: zfr_park waits for the DMA to leave
 * its slot, then puts D0 back from the CPU) */
static void zfr_steer_park(struct zfr *zfr)
{
	u32 j;

	if (!zfr->kdiv)
		return;
	zfr->steer = false;
	zfr->steer_cleanup = false;
	zfr->steer_put_back = false;
	for (j = 0; j < I2C_NSLOTS; j++)
		WRITE_ONCE(zfr->kwords[j], I2K_CM_PASSWORD | zfr->d_fw);
	wmb();
	for (j = 0; j < I2C_NSLOTS; j++) {
		if (zfr->kdiv[j]) {
			zfr->kdiv[j] = 0;
			zfr_link(zfr, j, 0);
		}
	}
	wmb();
}

/*
 * STOP with idle_clocks=1 (DESIGN.md "The clocks between streams"): the refill thread is already gone; every slot's D to the
 * silence (i2c_park), the steering parked, then the DMA must leave the slot it is in (at most one slot, 5.8 ms at 44.1 kHz: after
 * that nothing reads the ring, which the producer may write at once, and no K block can run). The clock, the PCM block and the
 * DMA stay on: the DAC keeps BCLK and LRCK, all silence. 0 parked; -EIO the DMA did not move (the caller tears down).
 */
static int zfr_park(struct zfr *zfr)
{
	u32 conblk = 0, src = 0, slot_a, slot_b, slot, cb, cs, pcs, want = PCM_CS_EN | PCM_CS_TXON | PCM_CS_DMAEN;
	u64 now, g_a, g_end, deadline;
	int r, why = I2C_PARK_DMA;

	zfr_steer_park(zfr);
	/* the DMA's slot, then every D to silence from the next slot on, then the DMA again: preemption off, so the next slot's store
	 * lands within a microsecond of the first look and the last data slot is known (i2c_park_end) */
	preempt_disable();
	r = zfr_where(zfr, &conblk, &src) || i2c_locate(&zfr->map, conblk, &slot_a, &cb);
	if (!r) {
		i2c_park(zfr->cbs, &zfr->map, slot_a + 1);
		wmb();
		r = zfr_where(zfr, &conblk, &src);
	}
	preempt_enable();
	if (r || i2c_locate(&zfr->map, conblk, &slot_b, &cb))
		goto out;
	now = ktime_get_ns();
	g_a = i2c_track(zfr->obs.g, slot_a, I2C_NSLOTS, i2c_est_slots(now > zfr->obs.t_ns ? now - zfr->obs.t_ns : 0, zfr->rate));
	g_end = i2c_park_end(&zfr->map, g_a, slot_b, cb, src);
	/* the DMA leaves the last data slot and the slot of the second look (at most one slot: 5.8 ms at 44.1 kHz): after that
	 * nothing reads the ring, which the producer may write at once, and no K block can run */
	deadline = now + 2ull * I2C_SLOT_FRAMES * NSEC_PER_SEC / zfr->rate + 2 * NSEC_PER_MSEC;
	slot = slot_b;
	while ((slot == slot_b || slot == (u32)(g_end % I2C_NSLOTS)) && ktime_get_ns() < deadline) {
		usleep_range(200, 400);
		if (zfr_where(zfr, &conblk, &src) || i2c_locate(&zfr->map, conblk, &slot, &cb))
			goto out;
	}
	cs = readl(zfr->dma + DMA_CS);
	pcs = pcm_r(zfr, PCM_CS);
	/* a TXERR seen is counted (pcm_fifo_errors) whatever the reason, and no park */
	why = i2c_park_check(slot != slot_b && slot != (u32)(g_end % I2C_NSLOTS), (cs & DMA_CS_ACTIVE) && (pcs & want) == want,
			     cs & DMA_CS_ERR, pcs & PCM_CS_TXERR, &zfr->fifo_errors);
	if (why == I2C_PARK_OK) {
		/* the stream's last frames: every data slot up to g_end played, none of the slots redirected to silence; rd and its
		 * time are published only if they moved (an ARMED stream's STOP, a drained one's: as they were) */
		if (i2c_park_rd(&zfr->st, g_end))
			zfr_set_rd(zfr, zfr->st.rd, ktime_get_ns());
		if (zfr->kdiv && zfr->cm) { /* exact_clock: the idle silence runs on the clock driver's divider */
			u32 d = readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK;

			if (d != zfr->d_fw && d == zfr->ks.d0 + 1)
				writel(I2K_CM_PASSWORD | zfr->d_fw, zfr->cm + I2K_CM_PCMDIV);
		}
	}
out:
	i2c_life_park_done(&zfr->life, why, zfr->rate, zfr->map.zero_off);
	if (why != I2C_PARK_OK)
		pr_warn("zfrelease: idle_clocks: no park after the STOP (%s; CONBLK_AD 0x%08x): everything stops\n", i2c_park_name(why), conblk);
	return why == I2C_PARK_OK ? 0 : -EIO;
}

/* the look a START takes at parked clocks: the DMA (two looks up to 2 ms apart: it must move), the PCM block, the divider */
static int zfr_join_look(struct zfr *zfr, u32 rate)
{
	struct i2c_join_look l;
	u32 cs1 = readl(zfr->dma + DMA_CS), pcs1 = pcm_r(zfr, PCM_CS), cs2, pcs2, want = PCM_CS_EN | PCM_CS_TXON | PCM_CS_DMAEN;
	int i;

	memset(&l, 0, sizeof(l));
	/* the divider the mode holds: the clock driver's (stock, and exact's parked D0) or the test's (zfr->div: zfr_test_prepare's) */
	l.div_ok = !zfr->cm || (readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK) == zfr->div;
	if (!zfr_where(zfr, &l.conblk1, &l.src1)) {
		for (i = 0; i < 20; i++) {
			usleep_range(100, 150);
			if (zfr_where(zfr, &l.conblk2, &l.src2) || l.conblk2 != l.conblk1 || l.src2 != l.src1)
				break;
		}
	}
	/* the flags again after the movement: a fault in between refuses the join too */
	cs2 = readl(zfr->dma + DMA_CS);
	pcs2 = pcm_r(zfr, PCM_CS);
	l.active = (cs1 & DMA_CS_ACTIVE) && (cs2 & DMA_CS_ACTIVE) && (pcs1 & want) == want && (pcs2 & want) == want && zfr->life.clk_on;
	l.dma_err = !!((cs1 | cs2) & DMA_CS_ERR);
	l.txerr = !!((pcs1 | pcs2) & PCM_CS_TXERR);
	return i2c_join_check(&zfr->life.idle, &zfr->map, rate, zfr->map.zero_off, &l);
}

/* START joins the parked ring: the stream's slot sequence from the DMA's own place (i2c_obs_join), so its first data slot is the
 * first one the refill writes, margin_slots on, on a slot boundary of the running timeline; exact_clock re-armed from there */
static int zfr_join(struct zfr *zfr, u32 rate)
{
	u32 conblk, src, slot, cb;
	u64 first = 0;
	int ret;

	if (zfr_exact_mode()) {
		ret = zfr_exact_prepare(zfr, rate); /* the register holds D0 (parked): the account starts there */
		if (ret)
			return ret;
	}
	if (zfr_where(zfr, &conblk, &src) || i2c_locate(&zfr->map, conblk, &slot, &cb))
		return -EIO;
	zfr->t_start = ktime_get();
	i2c_obs_join(&zfr->obs, slot, cb, src, ktime_to_ns(zfr->t_start));
	/* the ring is the stream's (i2c_life_start took it off the parked state) */
	if (zfr->steer) {
		zfr->ks.ga = slot;
		zfr->steer_ga0 = slot;
		/* the plan from the margin on, as a refill would make it, so the band holds from the first data slot */
		if (i2k_plan(&zfr->ks, zfr->kdiv, I2C_NSLOTS, slot + zfr->st.c.margin_slots, slot + zfr->st.c.target_slots, zfr_link, zfr,
			     &first)) {
			wmb();
			if (zfr_where(zfr, &conblk, &src) || i2c_raced(&zfr->map, &zfr->obs, conblk, ktime_get_ns(), first, rate)) {
				zfr_steer_lost(zfr, "raced", true);
				zfr_steer_unlink(zfr, slot);
			}
		}
	}
	return 0;
}

/* everything of the stream stopped: the kthread, the DMA (its position read last), the block and its clock; IDLE */
static int zfr_stop_hard(struct zfr *zfr)
{
	bool failed, look_ok = false;
	u64 g;

	if (zfr->thr) {
		kthread_stop(zfr->thr);
		put_task_struct(zfr->thr);
		zfr->thr = NULL;
	}
	i2c_life_stopped(&zfr->life);
	if (zfr->state == ZFRELEASE_IDLE)
		return 0;
	failed = zfr->state == ZFRELEASE_FAILED;
	if (!failed) {
		zfr_set_state(zfr, ZFRELEASE_STOPPING);
		look_ok = zfr_look(zfr, ktime_get_ns(), &g, false) == 0; /* the frames read up to the stop reach rd; a fault here: no park */
		if (look_ok)
			smp_store_release(&zfr->ctl->queued, zfr->st.queued);
	}
	/* idle_clocks: a stream that ends well parks the ring (the clocks run on, silence; rd published through the last data
	 * slot); a failed one, a fault at the last look, unload, shutdown or a ring that will not park stop everything */
	if (i2c_life_stop_way(&zfr->life, idle_clocks, zfr->closing, failed, look_ok) != I2C_STOP_PARK || zfr_park(zfr))
		zfr_pcm_off(zfr);
	zfr_publish(zfr);
	WRITE_ONCE(zfr->drain, false);
	zfr_set_state(zfr, ZFRELEASE_IDLE);
	return 0;
}

static void zfr_slots_silent(struct zfr *zfr)
{
	u32 j;

	for (j = 0; j < I2C_NSLOTS; j++)
		zfr_write_slot(zfr, j, 0, 0);
	WRITE_ONCE(*zfr->konst, zfr->map.buf_bus + zfr->map.zero_off);
	wmb();
}

/* the clock at rate x 64 through the clock framework, as the stock driver sets it, and what it gives */
static int zfr_clock(struct zfr *zfr, u32 rate)
{
	struct clk *parent;
	u64 want = (u64)rate * 64;
	int ret;

	ret = clk_set_rate(zfr->clk, want);
	if (ret)
		return ret;
	parent = clk_get_parent(zfr->clk);
	zfr->parent_hz = parent ? clk_get_rate(parent) : 0;
	zfr->parent_name = parent ? __clk_get_name(parent) : "?";
	zfr->bclk_hz = clk_get_rate(zfr->clk);
	zfr->div = i2c_cm_div(zfr->parent_hz, want);
	if (zfr->parent_hz && zfr->bclk_hz == div_u64(zfr->parent_hz << 12, zfr->div)) {
		/* the clock driver's rate is the one its divider gives (rounded down to hertz): the exact average from the divider */
		zfr->err_ppb = i2c_cm_err_ppb(zfr->parent_hz, zfr->div, want);
		zfr->fb = i2c_fb_q16(zfr->parent_hz, zfr->div);
	} else {
		/* not the divider this module expects (DESIGN.md "The I2S back-end"): the clock driver's own rate, to the hertz */
		pr_warn("zfrelease: the PCM clock reads %llu Hz from %s %llu Hz for %llu, not divider 0x%x's rate\n", zfr->bclk_hz,
			zfr->parent_name, zfr->parent_hz, want, zfr->div);
		zfr->div = 0;
		zfr->err_ppb = div64_s64(((s64)zfr->bclk_hz - (s64)want) * 1000000000ll, (s64)want);
		zfr->fb = (u32)div_u64(zfr->bclk_hz * 16, 125);
	}
	if (clk_test_steps) { /* the deliberate offset, or refused (its bound, not max_err_ppb) */
		ret = zfr_test_prepare(zfr, rate);
		if (ret)
			return ret;
	} else if (zfr_exact_mode()) { /* steered to exact, or refused: the stock error (err_ppb, reported) is not what plays */
		ret = zfr_exact_prepare(zfr, rate);
		if (ret)
			return ret;
	} else if (zfr->err_ppb > (s64)max_err_ppb || zfr->err_ppb < -(s64)max_err_ppb) { /* not what was offered at bind */
		pr_warn("zfrelease: the PCM clock is %lld ppb off %llu Hz (more than max_err_ppb %u)\n", zfr->err_ppb, want, max_err_ppb);
		return -EIO;
	}
	ret = clk_prepare_enable(zfr->clk);
	if (ret)
		return ret;
	zfr->life.clk_on = true;
	return 0;
}

/* the PCM block as the stock driver sets it for i-sabre-q2m's format (I2S, the Pi master of both clocks, 64 bit clocks a frame,
 * 32-bit slots, 32 data bits), then the DMA from slot 0 and the transmitter on */
static int zfr_pcm_start(struct zfr *zfr)
{
	u32 fmt = PCM_CH_EN | PCM_CH_WEX | PCM_CH_WID(32 - 8 - 16);
	u32 txc = PCM_CH1(fmt) | PCM_CH2(fmt) | PCM_CH1(PCM_CH_POS(1)) | PCM_CH2(PCM_CH_POS(33));
	int i;

	pcm_w(zfr, PCM_CS, PCM_CS_EN);
	pcm_w(zfr, PCM_CS, PCM_CS_EN | PCM_CS_STBY);
	udelay(10); /* STBY: at least 4 PCM clocks */
	pcm_w(zfr, PCM_TXC, txc);
	pcm_w(zfr, PCM_RXC, txc);
	pcm_w(zfr, PCM_MODE, PCM_MODE_FLEN(64 - 1) | PCM_MODE_FSLEN(32) | PCM_MODE_CLKI | PCM_MODE_FSI);
	pcm_w(zfr, PCM_INTEN, 0); /* no interrupt source of the block */
	pcm_w(zfr, PCM_CS, PCM_CS_EN | PCM_CS_STBY | PCM_CS_TXTHR(1) | PCM_CS_RXTHR(1) | PCM_CS_DMAEN);
	pcm_w(zfr, PCM_DREQ, PCM_DREQ_VAL);
	zfr_pcm_clear(zfr);

	/* the DMA from slot 0 (all silence), then the transmitter once the FIFO holds data */
	writel(DMA_CS_RESET, zfr->dma + DMA_CS);
	writel(zfr->map.cb_bus, zfr->dma + DMA_ADDR);
	writel(DMA_CS_ACTIVE, zfr->dma + DMA_CS);
	for (i = 0; i < 1000 && (pcm_r(zfr, PCM_CS) & PCM_CS_TXE); i++)
		udelay(1);
	if (pcm_r(zfr, PCM_CS) & PCM_CS_TXE) {
		pr_warn("zfrelease: the DMA did not fill the PCM FIFO (DMA CS 0x%08x)\n", readl(zfr->dma + DMA_CS));
		return -EIO;
	}
	zfr->t_start = ktime_get();
	i2c_obs_init(&zfr->obs, ktime_to_ns(zfr->t_start));
	pcm_w(zfr, PCM_CS, (pcm_r(zfr, PCM_CS) & ~PCM_CS_RXERR) | PCM_CS_TXERR | PCM_CS_TXON);
	return 0;
}

static int zfr_start_stream(struct zfr *zfr, const struct zfrelease_start *a)
{
	struct zfrelease_ctl *c = zfr->ctl;
	bool joined, parked;
	int why;
	struct i2c_cfg cfg;
	struct trc_geom geom;
	unsigned int i;
	int ret;

	if (READ_ONCE(c->wr)) /* the producer resets wr before START (CONTRACT.md "Starting"); the module never writes it */
		return -EINVAL;
	for (i = 0; i < zfr->nrates && zfr->rates[i] != a->rate; i++)
		;
	if (i == zfr->nrates || a->channels != 2 || a->format != ZFRELEASE_FMT_S32_LE)
		return -EINVAL;
	if (!cpu_online(refill_cpu))
		return -ENODEV;
	if (i2c_cfg_init(&cfg, a->rate, I2C_NSLOTS, period_us, nper * period_us, min_ahead_us) ||
	    trc_geom_init(&geom, zfr->alloc_bytes, PAGE_SIZE, I2C_FRAME_BYTES, I2C_SLOT_BYTES, (u64)cfg.target_slots * I2C_SLOT_FRAMES) ||
	    geom.ring_bytes != zfr->ring_map_bytes || geom.max_frames != I2C_SLOT_FRAMES)
		return -EINVAL;
	i2c_stream_init(&zfr->st, &geom, &cfg, zfr->slots);
	zfr->map.zero_off = geom.zero_off;
	memset((u8 *)zfr->buf + geom.zero_off, 0, I2C_SLOT_BYTES);

	/* the stream's state and the control page's module half */
	zfr->rate = a->rate;
	zfr->start_frames = a->start_frames ? a->start_frames : 2ull * cfg.period_frames;
	zfr->start_frames = min_t(u64, zfr->start_frames, trc_ring_frames(&geom));
	zfr->start_at_ns = a->start_at_ns;
	WRITE_ONCE(zfr->data_started, false);
	zfr->data_seen = false;
	atomic_set(&zfr->failed, 0);
	zfr->fail_why = 0;
	WRITE_ONCE(zfr->drain, false);
	WRITE_ONCE(zfr->drain_done, false);
	zfr->drain_wr = 0;
	zfr->rd = 0;
	zfr->rd_seq = 0;
	zfr->refills = zfr->late_max_ns = zfr->contract_errors = zfr->races = zfr->stalls = 0;
	zfr->dma_errors = zfr->pos_errors = zfr->fifo_errors = 0;
	zfr->q_min = U64_MAX;
	zfr->q_max = 0;
	zfr->cpus_seen = 0;
	memset(c, 0, offsetof(struct zfrelease_ctl, wr));
	c->magic = ZFRELEASE_MAGIC;
	c->abi = ZFRELEASE_ABI;
	c->state = ZFRELEASE_IDLE;
	c->generation = ++zfr->generation;
	c->rate = a->rate;
	c->format = a->format;
	c->frame_bytes = I2C_FRAME_BYTES;
	c->ring_bytes = geom.ring_bytes;

	/* idle_clocks: parked clocks at this rate are joined, with no clock stopped; anything else stops them first */
	why = zfr->life.idle.on ? zfr_join_look(zfr, a->rate) : I2C_JOIN_COLD;
	if (zfr->life.idle.on && why != I2C_JOIN_OK)
		pr_info("zfrelease: idle_clocks: the clocks stop for the START at %u Hz (%s; parked at %u Hz)\n", a->rate, i2c_join_name(why),
			zfr->life.idle.rate);
	parked = zfr->life.idle.on;
	joined = i2c_life_start(&zfr->life, why); /* counted: joined, or a restart of parked clocks */
	if (!joined && parked)
		zfr_pcm_off(zfr);
	if (joined) {
		/* the clocks, the block and the DMA run on: ARMED, the parked silence on the wire until the data starts */
		ret = zfr_join(zfr, a->rate);
		if (ret)
			goto fail;
		c->fb_q16 = zfr->fb;
		c->fb_ns = ktime_get_ns();
		smp_wmb(); /* the reset fields before the state */
	} else {
		/* the clock, the control blocks (all silence), the block and the DMA: ARMED, silence on the wire until the data starts */
		ret = zfr_clock(zfr, a->rate);
		if (ret)
			goto fail;
		c->fb_q16 = zfr->fb;
		c->fb_ns = ktime_get_ns();
		smp_wmb(); /* the reset fields before the state */
		zfr_slots_silent(zfr);
		zfr_steer_arm(zfr);
		zfr->steer_ga0 = 0;
		ret = zfr_pcm_start(zfr);
		if (ret)
			goto fail;
		i2c_life_cold(&zfr->life, zfr->life.restore, zfr->life.div_fw);
	}
	zfr_set_state(zfr, ZFRELEASE_ARMED);
	zfr->thr = kthread_create_on_cpu(zfr_thread, zfr, refill_cpu, "zfrelease/%u");
	if (IS_ERR(zfr->thr)) {
		ret = PTR_ERR(zfr->thr);
		zfr->thr = NULL;
		goto fail;
	}
	get_task_struct(zfr->thr);
	sched_set_fifo(zfr->thr); /* SCHED_FIFO 50 */
	wake_up_process(zfr->thr);
	return 0;
fail:
	zfr_pcm_off(zfr);
	zfr_set_state(zfr, ZFRELEASE_IDLE);
	return ret;
}

/* START: a refused or failed one leaves every clock off, parked ones too */
static int zfr_start(struct zfr *zfr, const struct zfrelease_start *a)
{
	int ret;

	if (zfr->closing) /* unload or shutdown began: nothing starts again */
		return -ENODEV;
	if (zfr->state != ZFRELEASE_IDLE)
		return -EBUSY;
	ret = zfr_start_stream(zfr, a);
	if (ret && zfr->life.idle.on)
		zfr_pcm_off(zfr);
	return ret;
}

/*
 * STOP (CONTRACT.md "Stopping"). drain = 0: at once. drain = 1: the frames below W = wr at the call are played (from ARMED too: the
 * start threshold is bypassed and the next refill starts them), then the stream stops once the DMA has left the last of them by
 * a slot of silence; the deadline is T = call + (W - rd) / rate + queue + 2 periods + 100 ms, past which it stops as drain = 0
 * does and returns ETIMEDOUT. While FAILED a drain stops at once and returns EIO.
 */
static int zfr_stop(struct zfr *zfr, bool drain)
{
	u64 call = ktime_get_ns(), w, rd0, deadline;
	int ret = 0, cleanup;

	if (zfr->state == ZFRELEASE_IDLE)
		return 0;
	if (zfr->state == ZFRELEASE_FAILED || atomic_read(&zfr->failed)) {
		ret = zfr_stop_hard(zfr);
		return ret ? ret : drain ? -EIO : 0;
	}
	if (drain && zfr->thr) {
		w = zfr_wr(zfr);
		rd0 = smp_load_acquire(&zfr->rd);
		deadline = call + div_u64((w > rd0 ? w - rd0 : 0) * NSEC_PER_SEC, zfr->rate) +
			   (u64)nper * period_us * NSEC_PER_USEC + 2ull * period_us * NSEC_PER_USEC + ZFR_DRAIN_START_NS;
		zfr->drain_wr = w;
		smp_wmb(); /* drain_wr before drain */
		WRITE_ONCE(zfr->drain, true);
		for (;;) {
			u64 now;

			if (smp_load_acquire(&zfr->drain_done))
				break;
			if (atomic_read(&zfr->failed) || READ_ONCE(zfr->state) == ZFRELEASE_FAILED) {
				ret = -EIO;
				break;
			}
			now = ktime_get_ns();
			if (now > deadline ||
			    (!READ_ONCE(zfr->data_started) && now > call + (u64)period_us * NSEC_PER_USEC + ZFR_DRAIN_START_NS)) {
				ret = -ETIMEDOUT;
				break;
			}
			if (msleep_interruptible(ZFR_DRAIN_POLL_MS)) {
				ret = -EINTR;
				break;
			}
		}
	}
	cleanup = zfr_stop_hard(zfr);
	return ret ? ret : cleanup;
}

/* ---------- the misc device: /dev/zfrelease ---------- */

static int zfr_open(struct inode *inode, struct file *file)
{
	struct zfr *zfr = g_zfr;
	int ret = 0;

	mutex_lock(&zfr->lock);
	if (zfr->open)
		ret = -EBUSY;
	else
		zfr->open = true;
	mutex_unlock(&zfr->lock);
	file->private_data = zfr;
	return ret ? ret : nonseekable_open(inode, file);
}

static int zfr_release(struct inode *inode, struct file *file)
{
	struct zfr *zfr = file->private_data;

	mutex_lock(&zfr->lock);
	zfr_stop(zfr, false); /* the producer went away: STOP without drain */
	zfr->open = false;
	mutex_unlock(&zfr->lock);
	return 0;
}

static long zfr_ioctl(struct file *file, unsigned int cmd, unsigned long arg)
{
	struct zfr *zfr = file->private_data;
	void __user *up = (void __user *)arg;
	long ret;

	mutex_lock(&zfr->lock);
	switch (cmd) {
	case ZFRELEASE_IOC_INFO: {
		struct zfrelease_info in;

		memset(&in, 0, sizeof(in));
		in.abi = ZFRELEASE_ABI;
		in.formats = 1u << ZFRELEASE_FMT_S32_LE;
		in.nrates = zfr->nrates; /* the rates the clock can make (zfr_rates_probe), ascending */
		memcpy(in.rates, zfr->rates, zfr->nrates * sizeof(zfr->rates[0]));
		in.ring_map_bytes = zfr->ring_map_bytes;
		in.period_us = period_us;
		in.queue_us = nper * period_us;
		in.max_packet_frames = I2C_SLOT_FRAMES; /* the I2S back-end: the frames of one slot */
		in.refill_cpu = refill_cpu;
		ret = copy_to_user(up, &in, sizeof(in)) ? -EFAULT : 0;
		break;
	}
	case ZFRELEASE_IOC_START: {
		struct zfrelease_start st;

		if (copy_from_user(&st, up, sizeof(st))) {
			ret = -EFAULT;
			if (zfr->state == ZFRELEASE_IDLE && zfr->life.idle.on) /* a refused START: parked clocks stop too */
				zfr_pcm_off(zfr);
			break;
		}
		ret = zfr_start(zfr, &st);
		break;
	}
	case ZFRELEASE_IOC_STOP: {
		struct zfrelease_stop sp;

		if (copy_from_user(&sp, up, sizeof(sp))) {
			ret = -EFAULT;
			break;
		}
		if (sp.drain > 1) {
			ret = -EINVAL;
			break;
		}
		ret = zfr_stop(zfr, sp.drain);
		break;
	}
	default:
		ret = -ENOTTY;
	}
	mutex_unlock(&zfr->lock);
	return ret;
}

static int zfr_mmap(struct file *file, struct vm_area_struct *vma)
{
	struct zfr *zfr = file->private_data;
	unsigned long len = vma->vm_end - vma->vm_start, pgoff = vma->vm_pgoff;
	int ret;

	if (!(vma->vm_flags & VM_SHARED))
		return -EINVAL;
	vm_flags_set(vma, VM_DONTEXPAND | VM_DONTDUMP);
	if (pgoff == 0) { /* the control page, normal memory */
		if (len != PAGE_SIZE)
			return -EINVAL;
		return vm_insert_page(vma, vma->vm_start, zfr->ctl_page);
	}
	if (pgoff != ZFRELEASE_RING_PGOFF || len > zfr->ring_map_bytes)
		return -EINVAL;
	/* the ring: the coherent buffer without its last page (the guard and the silence are the module's) */
	vma->vm_pgoff = 0;
	ret = dma_mmap_coherent(&zfr->pdev->dev, vma, zfr->buf, zfr->buf_dma, zfr->ring_map_bytes);
	vma->vm_pgoff = pgoff;
	return ret;
}

static const struct file_operations zfr_fops = {
	.owner = THIS_MODULE,
	.open = zfr_open,
	.release = zfr_release,
	.unlocked_ioctl = zfr_ioctl,
	.compat_ioctl = compat_ptr_ioctl,
	.mmap = zfr_mmap,
};

/* ---------- sysfs: /sys/class/misc/zfrelease/counters, read-only ---------- */

static ssize_t counters_show(struct device *dev, struct device_attribute *attr, char *b)
{
	struct zfr *zfr = container_of(dev_get_drvdata(dev), struct zfr, misc);
	struct zfrelease_ctl *c = zfr->ctl;
	u32 st = READ_ONCE(zfr->state);
	u64 qmin = READ_ONCE(zfr->q_min);
	struct i2k *k;
	bool kok;
	ssize_t len;
	u32 i;

	/* the USB back-end's keys first, with the same meaning (a USB-only counter reads 0), then the I2S back-end's own */
	len = sysfs_emit(b,
			 "state %s\ngeneration %u\nrate %u\nformat %u\nwr %llu\nqueued %llu\nrd %llu\n"
			 "refills %llu\nrefill_late_max_ns %llu\nunderrun_events %llu\nunderrun_frames %llu\nqueue_empty %llu\n"
			 "usb_packet_errors 0\nusb_packets_ok 0\nusb_submit_errors 0\nfb_errors 0\nfb_submit_errors 0\n"
			 "fb_q16 0x%08x\nfb_min 0x%08x\nfb_max 0x%08x\nfb_peeked 0\nnominal_used 0\n"
			 "queue_min_frames %llu\nqueue_max_frames %llu\ndeferred %llu\nguard_copies %llu\ncontract_errors %llu\n"
			 "refill_cpus 0x%x\nfail %d\n",
			 st < ARRAY_SIZE(zfr_states) ? zfr_states[st] : "?", zfr->generation, zfr->rate, c->format, READ_ONCE(c->wr),
			 READ_ONCE(zfr->st.queued), READ_ONCE(zfr->st.rd), READ_ONCE(zfr->refills), READ_ONCE(zfr->late_max_ns),
			 READ_ONCE(zfr->st.underrun_events), READ_ONCE(zfr->st.underrun_frames), READ_ONCE(zfr->st.queue_empty),
			 READ_ONCE(zfr->fb), READ_ONCE(zfr->fb), READ_ONCE(zfr->fb), qmin == U64_MAX ? 0 : qmin, READ_ONCE(zfr->q_max),
			 READ_ONCE(zfr->st.deferred), READ_ONCE(zfr->st.guard_copies), READ_ONCE(zfr->contract_errors),
			 READ_ONCE(zfr->cpus_seen), READ_ONCE(zfr->fail_why));
	len += sysfs_emit_at(b, len,
			     "backend i2s\ndma_chan %u\ndma_lite %u\ndreq %u\nclk_parent %s\nclk_parent_hz %llu\nbclk_hz %llu\n"
			     "clk_div 0x%06x\nrate_err_ppb %lld\nslots %u\nslot_frames %u\nmargin_slots %u\ntarget_slots %u\nmin_slots %u\n"
			     "slots_written %llu\ngap_frames %llu\ndma_races %llu\ndma_stalls %llu\ndma_errors %llu\ndma_pos_errors %llu\n"
			     "pcm_fifo_errors %llu\nring_bytes %u\nrates_offered ",
			     zfr->chan, zfr->lite, zfr->dreq, zfr->parent_name ? zfr->parent_name : "-", zfr->parent_hz, zfr->bclk_hz, zfr->div,
			     zfr->err_ppb, zfr->st.c.nslots, I2C_SLOT_FRAMES, zfr->st.c.margin_slots, zfr->st.c.target_slots,
			     zfr->st.c.min_slots, READ_ONCE(zfr->st.slots_written), READ_ONCE(zfr->st.gap_frames), READ_ONCE(zfr->races),
			     READ_ONCE(zfr->stalls), READ_ONCE(zfr->dma_errors), READ_ONCE(zfr->pos_errors), READ_ONCE(zfr->fifo_errors),
			     zfr->st.g.ring_bytes);
	for (i = 0; i < zfr->nrates; i++)
		len += sysfs_emit_at(b, len, "%s%u", i ? "," : "", zfr->rates[i]);
	/* each rate not offered: the rate, then the bit clock the PCM clock offered for it and why (max_rate, or clock) */
	len += sysfs_emit_at(b, len, "\nrates_refused %s", zfr->nrefused ? "" : "-");
	for (i = 0; i < zfr->nrefused; i++)
		len += sysfs_emit_at(b, len, "%s%u:%llu:%s", i ? "," : "", zfr->refused[i], zfr->refused_hz[i],
				     zfr->refused_why[i] == I2C_RATE_ABOVE_MAX ? "max_rate" :
				     zfr->refused_why[i] == ZFR_RATE_EXACT ? "exact" : zfr->refused_why[i] == ZFR_RATE_TEST ? "test" : "clock");
	/* each rate offered: rate:bit clock:parent:parent Hz:divider:ppb, the clock framework's answer at bind */
	len += sysfs_emit_at(b, len, "\nrates_clock %s", zfr->nrates ? "" : "-");
	for (i = 0; i < zfr->nrates; i++)
		len += sysfs_emit_at(b, len, "%s%u:%llu:%s:%llu:0x%06x:%lld", i ? "," : "", zfr->rates[i], zfr->rate_clk[i].bclk_hz,
				     zfr->rate_clk[i].parent_name, zfr->rate_clk[i].parent_hz, zfr->rate_clk[i].div, zfr->rate_clk[i].err_ppb);
	len += sysfs_emit_at(b, len, "\n");
	/* the exact bit clock: all 0 in the stock mode and before a START */
	k = &zfr->ks;
	kok = zfr_exact_mode() && READ_ONCE(k->k);
	len += sysfs_emit_at(b, len,
			     "clk_mode %s\nclk_exact_parent 54000000*%llu/%llu\nclk_div_lo 0x%06x\nclk_div_hi 0x%06x\nclk_div_now 0x%06x\n"
			     "clk_hi_share_ppm %u\nsteer_slots %llu\nsteer_writes %llu\nsteer_plan_writes %llu\nsteer_frames %llu\n"
			     "steer_hi_frames %llu\nsteer_band_uframes %lld\nsteer_phase_uframes %lld\nsteer_phase_min_uframes %lld\n"
			     "steer_phase_max_uframes %lld\nsteer_err_ppt %lld\nsteer_lost %s\n",
			     clk_test_steps ? "test" : zfr_exact_mode() ? "exact" : "stock", kok ? zfr->kp.num : 0, kok ? zfr->kp.den : 0, kok ? k->d0 : 0,
			     kok ? k->d0 + 1 : 0, zfr->cm ? readl(zfr->cm + I2K_CM_PCMDIV) & I2K_DIV_MASK : 0,
			     kok ? i2k_share_ppm(k) : 0, kok ? READ_ONCE(k->ga) - READ_ONCE(zfr->steer_ga0) : 0, READ_ONCE(k->writes), READ_ONCE(k->links), READ_ONCE(k->frames),
			     READ_ONCE(k->hi_frames), kok ? i2k_uframes(k, k->band) : 0, kok ? i2k_uframes(k, READ_ONCE(k->e)) : 0,
			     kok ? i2k_uframes(k, READ_ONCE(k->e_min)) : 0, kok ? i2k_uframes(k, READ_ONCE(k->e_max)) : 0,
			     kok ? i2k_err_ppt(k) : 0, READ_ONCE(zfr->steer_lost) ? READ_ONCE(zfr->steer_lost) : "-");
	/* the deliberate offset: the steps, the divider and offset at START (0 before), each offered rate's rate:divider:ppb */
	len += sysfs_emit_at(b, len, "clk_test_steps %d\nclk_test_div 0x%06x\nclk_test_ppb %lld\nclk_test_rates %s", clk_test_steps,
			     clk_test_steps ? READ_ONCE(zfr->test_div_now) : 0, clk_test_steps ? READ_ONCE(zfr->test_ppb_now) : 0,
			     clk_test_steps && zfr->nrates ? "" : "-");
	for (i = 0; clk_test_steps && i < zfr->nrates; i++)
		len += sysfs_emit_at(b, len, "%s%u:0x%06x:%lld", i ? "," : "", zfr->rates[i], zfr->test_div[i], zfr->test_ppb[i]);
	/* the clocks between streams: whether they run while idle and at what rate, how STARTs found them, the refills while
	 * parked (none: no thread), whether the refill thread exists, and the PCM clock's own control register */
	len += sysfs_emit_at(b, len,
			     "\nidle_clocks %u\nclk_idle %s\nidle_rate %u\nstarts_cold %llu\nstarts_joined %llu\nstarts_restarted %llu\n"
			     "last_restart %s\nidle_parks %llu\npark_failures %llu\nlast_park_fail %s\nidle_refills %llu\nrefill_thread %s\n"
			     "clk_ctl_now 0x%08x\n",
			     idle_clocks, READ_ONCE(zfr->life.idle.on) ? "on" : "off", READ_ONCE(zfr->life.idle.on) ? zfr->life.idle.rate : 0,
			     READ_ONCE(zfr->life.starts_cold), READ_ONCE(zfr->life.starts_joined), READ_ONCE(zfr->life.starts_restarted),
			     zfr->life.last_restart ? i2c_join_name(zfr->life.last_restart) : "-", READ_ONCE(zfr->life.idle_parks),
			     READ_ONCE(zfr->life.park_failures), zfr->life.last_park_fail ? i2c_park_name(zfr->life.last_park_fail) : "-",
			     READ_ONCE(zfr->life.idle_refills), READ_ONCE(zfr->thr) ? "on" : "off",
			     zfr->cm ? readl(zfr->cm + I2K_CM_PCMCTL) & ~I2K_CM_PASSWORD : 0);
	return len;
}
static DEVICE_ATTR_RO(counters);

static struct attribute *zfr_attrs[] = {
	&dev_attr_counters.attr,
	NULL,
};
ATTRIBUTE_GROUPS(zfr);

/* ---------- load and unload ---------- */

static bool zfr_params_ok(void)
{
	struct i2c_cfg cfg;
	struct trc_geom geom;

	if (period_us < 10000 || period_us > 1000000 || nper < 2 || nper > 8 || phase_pct > 100 || refill_cpu >= nr_cpu_ids ||
	    ring_kb < 64 || ring_kb > 4096 || ring_kb % (PAGE_SIZE / 1024) || dma_chan > 6 || max_rate < zfr_rates[0] ||
	    max_rate > zfr_rates[ZFR_NRATES - 1] || max_err_ppb > 1000000 || clk_test_steps > (4095 << 12) ||
	    clk_test_steps < -(4095 << 12))
		return false;
	/* the highest rate must fit the slots (the lap of the control-block ring) and the ring (one straddle at a time) */
	return !i2c_cfg_init(&cfg, max_rate, I2C_NSLOTS, period_us, nper * period_us, min_ahead_us) &&
	       !trc_geom_init(&geom, ring_kb * 1024, PAGE_SIZE, I2C_FRAME_BYTES, I2C_SLOT_BYTES,
			      (u64)cfg.target_slots * I2C_SLOT_FRAMES);
}


/* everything the bind took, given back (the pinmux and the node's device are the driver core's) */
static void zfr_unload(struct zfr *zfr)
{
	if (zfr->misc_on)
		misc_deregister(&zfr->misc);
	zfr_dma_stop(zfr); /* none when the channel is not mapped */
	if (zfr->pcm)
		zfr_pcm_off(zfr);
	if (zfr->ctl_page)
		__free_page(zfr->ctl_page);
	kfree(zfr->slots);
	kfree(zfr->kdiv);
	if (zfr->cbs)
		dma_free_coherent(&zfr->pdev->dev, zfr->cbs_bytes, zfr->cbs, zfr->cbs_dma);
	if (zfr->buf)
		dma_free_coherent(&zfr->pdev->dev, zfr->alloc_bytes, zfr->buf, zfr->buf_dma);
	if (!IS_ERR_OR_NULL(zfr->clk))
		clk_put(zfr->clk);
	if (zfr->cm)
		iounmap(zfr->cm);
	if (zfr->dma)
		iounmap(zfr->dma);
	if (zfr->dma_res)
		release_mem_region(zfr->dma_res->start, resource_size(zfr->dma_res));
	if (zfr->pcm)
		iounmap(zfr->pcm);
	if (zfr->pcm_res)
		release_mem_region(zfr->pcm_res->start, resource_size(zfr->pcm_res));
	of_node_put(zfr->dma_np);
	kfree(zfr);
}

/* the PCM block, its FIFO's bus address, its TX DMA request and the DMA channel's registers, from the I2S node */
static int zfr_find(struct zfr *zfr)
{
	struct of_phandle_args args;
	struct resource r;
	const __be32 *reg;
	u64 bus;
	int idx, ret;

	ret = of_address_to_resource(zfr->np, 0, &r);
	if (ret)
		return ret;
	zfr->pcm_res = request_mem_region(r.start, resource_size(&r), "zfrelease");
	if (!zfr->pcm_res)
		return -EBUSY;
	zfr->pcm = ioremap(r.start, resource_size(&r));
	if (!zfr->pcm)
		return -ENOMEM;
	/* the FIFO as the DMA sees it: the node's untranslated reg (0x7e203000) + 4 */
	reg = of_get_address(zfr->np, 0, NULL, NULL);
	if (!reg)
		return -EINVAL;
	bus = of_read_number(reg, of_n_addr_cells(zfr->np)) + PCM_FIFO;
	if (bus > U32_MAX)
		return -EINVAL;
	zfr->map.fifo_bus = (u32)bus;

	idx = of_property_match_string(zfr->np, "dma-names", "tx");
	if (idx < 0)
		return idx;
	ret = of_parse_phandle_with_args(zfr->np, "dmas", "#dma-cells", idx, &args);
	if (ret)
		return ret;
	zfr->dma_np = args.np;
	if (args.args_count < 1 || !of_device_is_compatible(zfr->dma_np, "brcm,bcm2835-dma")) {
		pr_err("zfrelease: %pOF's tx DMA is not a brcm,bcm2835-dma request\n", zfr->np);
		return -ENODEV;
	}
	zfr->dreq = args.args[0];
	if (of_property_read_u32(zfr->dma_np, "brcm,dma-channel-mask", &zfr->chan_mask))
		return -ENODEV;
	if (dma_chan < 0) {
		u32 full = zfr->chan_mask & DMA_FULL_CHANS;

		if (!full) {
			pr_err("zfrelease: no full DMA channel in %pOF's mask 0x%x\n", zfr->dma_np, zfr->chan_mask);
			return -ENODEV;
		}
		zfr->chan = fls(full) - 1;
	} else {
		zfr->chan = dma_chan;
	}
	if (!(zfr->chan_mask & BIT(zfr->chan))) {
		pr_err("zfrelease: DMA channel %u is not in %pOF's mask 0x%x\n", zfr->chan, zfr->dma_np, zfr->chan_mask);
		return -EINVAL;
	}
	ret = of_address_to_resource(zfr->dma_np, 0, &r);
	if (ret)
		return ret;
	if (r.start + (u64)(zfr->chan + 1) * DMA_CHAN_SIZE - 1 > r.end)
		return -EINVAL;
	zfr->dma_res = request_mem_region(r.start + zfr->chan * DMA_CHAN_SIZE, DMA_CHAN_SIZE, "zfrelease");
	if (!zfr->dma_res)
		return -EBUSY;
	zfr->dma = ioremap(zfr->dma_res->start, DMA_CHAN_SIZE);
	if (!zfr->dma)
		return -ENOMEM;
	if (readl(zfr->dma + DMA_ADDR)) { /* a control block loaded: somebody runs this channel; it is left exactly as it is */
		pr_err("zfrelease: DMA channel %u is in use (CONBLK_AD 0x%08x)\n", zfr->chan, readl(zfr->dma + DMA_ADDR));
		iounmap(zfr->dma);
		zfr->dma = NULL;
		release_mem_region(zfr->dma_res->start, DMA_CHAN_SIZE);
		zfr->dma_res = NULL;
		return -EBUSY;
	}
	zfr->lite = !!(readl(zfr->dma + DMA_DEBUG) & DMA_DEBUG_LITE);
	return 0;
}

/* the clock framework's answer for one offered rate: the rate set on the clock, which is disabled and stays so (as zfr_clock
 * sets it before START enables it; the PCM block is off and nothing is driven), then read back as zfr_clock reads it. 0, or -EIO
 * when the rate set is further off than max_err_ppb (START would refuse it: it is refused here instead) */
static int zfr_rate_clk_probe(struct zfr *zfr, u32 rate, struct zfr_rate_clk *rc)
{
	struct clk *parent;
	u64 want = (u64)rate * 64;
	int ret;

	ret = clk_set_rate(zfr->clk, want);
	if (ret)
		return ret;
	parent = clk_get_parent(zfr->clk);
	rc->parent_hz = parent ? clk_get_rate(parent) : 0;
	rc->parent_name = parent ? __clk_get_name(parent) : "?";
	rc->bclk_hz = clk_get_rate(zfr->clk);
	rc->div = i2c_cm_div(rc->parent_hz, want);
	if (rc->parent_hz && rc->bclk_hz == div_u64(rc->parent_hz << 12, rc->div)) {
		rc->err_ppb = i2c_cm_err_ppb(rc->parent_hz, rc->div, want);
	} else {
		rc->div = 0;
		rc->err_ppb = div64_s64(((s64)rc->bclk_hz - (s64)want) * 1000000000ll, (s64)want);
	}
	return rc->err_ppb > (s64)max_err_ppb || rc->err_ppb < -(s64)max_err_ppb ? -EIO : 0;
}

/* exact_clock=1: whether the bit clock the clock driver gives for rate (its D0's, from plld_per or xosc) can be steered to
 * exact. Under exact_clock this, not max_err_ppb, decides a rate: the stock error is not what plays. The parents' figures are
 * PLLD's registers read now (the same registers START reads). */
static bool zfr_exact_steerable(struct zfr *zfr, u32 rate, u64 offered_hz)
{
	u32 c = readl(zfr->cm + I2K_A2W_PLLD_CTRL), f = readl(zfr->cm + I2K_A2W_PLLD_FRAC), per = readl(zfr->cm + I2K_A2W_PLLD_PER);
	struct i2k_parent p;

	if (!offered_hz)
		return false;
	if (!i2k_parent_pll(c, f, per, &p) && !i2k_offer(&p, i2k_pll_driver_hz(c, f, per), rate, offered_hz))
		return true;
	i2k_parent_xosc(&p);
	return !i2k_offer(&p, I2K_XOSC_HZ, rate, offered_hz);
}

/* the rates offered: each of the ten whose bit clock (rate x 64) the clock framework says it can make within max_err_ppb, up
 * to max_rate (clk_round_rate), and whose rate, set on the disabled clock, reads back within it with its parent and divider
 * (zfr_rate_clk_probe: nothing is enabled here); a rate refused is logged with the bit clock offered, an offered one with the
 * clock's answer (rates_clock in the counters) */
static int zfr_rates_probe(struct zfr *zfr)
{
	u32 i;

	for (i = 0; i < ZFR_NRATES; i++) {
		u32 r = zfr_rates[i];
		long hz = r <= max_rate ? clk_round_rate(zfr->clk, (unsigned long)r * 64) : 0;
		s64 err;
		int why = i2c_rate_check(r, hz > 0 ? (u64)hz : 0, max_rate, max_err_ppb, &err);

		/* exact_clock: a rate the module can steer is offered whatever its stock error, one it cannot is refused */
		if (zfr_exact_mode() && why != I2C_RATE_ABOVE_MAX)
			why = zfr_exact_steerable(zfr, r, hz > 0 ? (u64)hz : 0) ? I2C_RATE_OK : ZFR_RATE_EXACT;
		/* clk_test_steps: the test's bound decides, on the rate set and read back below */
		if (clk_test_steps && why == I2C_RATE_CLOCK && hz > 0)
			why = I2C_RATE_OK;

		if (why == I2C_RATE_OK) {
			struct zfr_rate_clk *rc = &zfr->rate_clk[zfr->nrates];
			int ret = zfr_rate_clk_probe(zfr, r, rc);

			/* exact_clock: the rate set, read back, must be one the module can steer; its stock error is not what plays */
			if (zfr_exact_mode() && (!ret || ret == -EIO))
				ret = zfr_exact_steerable(zfr, r, rc->bclk_hz) ? 0 : -EXDEV;
			/* clk_test_steps: the driver's divider + the steps, within +-2000 ppm, decides */
			if (clk_test_steps && (!ret || ret == -EIO))
				ret = zfr_test_rate(zfr, r, rc->parent_name, rc->div, &zfr->test_div[zfr->nrates], &zfr->test_ppb[zfr->nrates]);
			if (!ret) {
				pr_info("zfrelease: %u Hz offered: bit clock %llu Hz from %s %llu Hz, divider 0x%06x, %lld ppb\n", r, rc->bclk_hz,
					rc->parent_name, rc->parent_hz, rc->div, rc->err_ppb);
				zfr->rates[zfr->nrates++] = r;
				continue;
			}
			/* refused as START would refuse it: the rate set reads further off than max_err_ppb (or could not be set) */
			hz = ret == -EIO || ret == -EXDEV || ret == -ERANGE ? (long)rc->bclk_hz : 0;
			err = ret == -EIO || ret == -EXDEV || ret == -ERANGE ? rc->err_ppb : 0;
			memset(rc, 0, sizeof(*rc));
			zfr->test_div[zfr->nrates] = 0;
			zfr->test_ppb[zfr->nrates] = 0;
			why = ret == -EXDEV ? ZFR_RATE_EXACT : ret == -ERANGE ? ZFR_RATE_TEST : I2C_RATE_CLOCK;
		}
		zfr->refused[zfr->nrefused] = r;
		zfr->refused_hz[zfr->nrefused] = hz > 0 ? (u64)hz : 0;
		zfr->refused_why[zfr->nrefused++] = why;
		if (why == I2C_RATE_ABOVE_MAX)
			pr_info("zfrelease: %u Hz not offered: above max_rate %u\n", r, max_rate);
		else if (why == ZFR_RATE_TEST)
			pr_info("zfrelease: %u Hz not offered: clk_test_steps=%d (above)\n", r, clk_test_steps);
		else if (why == ZFR_RATE_EXACT)
			pr_info("zfrelease: %u Hz not offered: exact_clock cannot steer the PCM clock's %ld Hz from plld_per or xosc\n", r, hz);
		else
			pr_info("zfrelease: %u Hz not offered: the PCM clock offers %ld Hz for its bit clock of %lu Hz (%lld ppb, max_err_ppb %u)\n",
				r, hz, (unsigned long)r * 64, err, max_err_ppb);
	}
	return zfr->nrates ? 0 : -ENODEV;
}

static int zfr_probe_err; /* why the bind failed, for the module's init */

static int zfr_probe(struct platform_device *pdev)
{
	struct device *dev = &pdev->dev;
	struct zfr *zfr;
	int ret;

	if (g_zfr) /* one I2S port */
		return -EBUSY;
	zfr = kzalloc(sizeof(*zfr), GFP_KERNEL);
	if (!zfr)
		return -ENOMEM;
	mutex_init(&zfr->lock);
	zfr->state = ZFRELEASE_IDLE;
	zfr->pdev = pdev;
	zfr->np = dev->of_node;
	ret = zfr_find(zfr);
	if (ret)
		goto fail;
	zfr->clk = of_clk_get(zfr->np, 0);
	if (IS_ERR(zfr->clk)) {
		ret = PTR_ERR(zfr->clk);
		goto fail;
	}
	if (clk_test_steps)
		pr_warn("zfrelease: clk_test_steps=%d: the bit clock runs deliberately off (a listening test, DESIGN.md \"The deliberate offset\")%s\n",
			clk_test_steps, exact_clock ? "; exact_clock=1 is ignored" : "");
	if (exact_clock || clk_test_steps) {
		ret = zfr_map_cm(zfr);
		if (ret)
			goto fail;
	} else if (zfr_map_cm(zfr)) { /* read only, for clk_div_now and clk_ctl_now; none is no failure in the stock mode */
		zfr->cm = NULL;
		pr_info("zfrelease: cprman not mapped: clk_div_now and clk_ctl_now read 0\n");
	}
	pcm_w(zfr, PCM_CS, 0); /* the block off until a START */
	ret = zfr_rates_probe(zfr);
	if (ret) {
		pr_err("zfrelease: the PCM clock can make none of the rates\n");
		goto fail;
	}

	/* DMA memory through the node's device, configured by the driver core from its bus (/soc's dma-ranges: RAM at 0xc0000000) */
	zfr->alloc_bytes = ring_kb * 1024;
	zfr->ring_map_bytes = zfr->alloc_bytes - PAGE_SIZE;
	zfr->buf = dma_alloc_coherent(dev, zfr->alloc_bytes, &zfr->buf_dma, GFP_KERNEL);
	/* the slots' blocks, the konst word's block; with exact_clock the K blocks and their words after them */
	zfr->cbs_bytes = PAGE_ALIGN(I2C_NSLOTS * I2C_CB_PER_SLOT * I2C_CB_BYTES + I2C_CB_BYTES +
				   (zfr_exact_mode() ? I2C_NSLOTS * (I2C_CB_BYTES + 4) : 0));
	zfr->cbs = dma_alloc_coherent(dev, zfr->cbs_bytes, &zfr->cbs_dma, GFP_KERNEL);
	zfr->slots = kcalloc(I2C_NSLOTS, sizeof(*zfr->slots), GFP_KERNEL);
	zfr->ctl_page = alloc_page(GFP_KERNEL | __GFP_ZERO);
	if (!zfr->buf || !zfr->cbs || !zfr->slots || !zfr->ctl_page) {
		ret = -ENOMEM;
		goto fail;
	}
	if ((u64)zfr->buf_dma + zfr->alloc_bytes - 1 > U32_MAX || (u64)zfr->cbs_dma + zfr->cbs_bytes - 1 > U32_MAX) {
		pr_err("zfrelease: DMA memory at %pad is outside the legacy DMA's 32-bit bus\n", &zfr->buf_dma);
		ret = -EINVAL;
		goto fail;
	}
	zfr->ctl = page_address(zfr->ctl_page);
	zfr->ctl->magic = ZFRELEASE_MAGIC;
	zfr->ctl->abi = ZFRELEASE_ABI;
	zfr->konst = (u32 *)((u8 *)zfr->cbs + I2C_NSLOTS * I2C_CB_PER_SLOT * I2C_CB_BYTES);
	zfr->map.cb_bus = (u32)zfr->cbs_dma;
	zfr->map.nslots = I2C_NSLOTS;
	zfr->map.buf_bus = (u32)zfr->buf_dma;
	zfr->map.zero_off = zfr->alloc_bytes - I2C_SLOT_BYTES;
	zfr->map.konst_bus = (u32)zfr->cbs_dma + I2C_NSLOTS * I2C_CB_PER_SLOT * I2C_CB_BYTES;
	if (zfr_exact_mode()) {
		u32 koff = I2C_NSLOTS * I2C_CB_PER_SLOT * I2C_CB_BYTES + I2C_CB_BYTES;

		zfr->kcbs = (struct i2c_cb *)((u8 *)zfr->cbs + koff);
		zfr->kcbs_bus = (u32)zfr->cbs_dma + koff;
		zfr->kwords = (u32 *)((u8 *)zfr->cbs + koff + I2C_NSLOTS * I2C_CB_BYTES);
		zfr->kwords_bus = zfr->kcbs_bus + I2C_NSLOTS * I2C_CB_BYTES;
		zfr->kdiv = kcalloc(I2C_NSLOTS, sizeof(*zfr->kdiv), GFP_KERNEL);
		if (!zfr->kdiv) {
			ret = -ENOMEM;
			goto fail;
		}
	}
	zfr->map.dreq = zfr->dreq;

	zfr->misc.minor = MISC_DYNAMIC_MINOR;
	zfr->misc.name = "zfrelease";
	zfr->misc.fops = &zfr_fops;
	zfr->misc.groups = zfr_groups;
	zfr->misc.mode = 0600;
	g_zfr = zfr;
	ret = misc_register(&zfr->misc);
	if (ret) {
		g_zfr = NULL;
		goto fail;
	}
	zfr->misc_on = true;
	platform_set_drvdata(pdev, zfr);
	pr_info("zfrelease: I2S on %pOF: DMA channel %u%s (DREQ %u), FIFO 0x%08x, ring %u bytes at %pad, control blocks at %pad, %u of %u rates\n",
		zfr->np, zfr->chan, zfr->lite ? " (lite)" : "", zfr->dreq, zfr->map.fifo_bus, zfr->ring_map_bytes, &zfr->buf_dma, &zfr->cbs_dma,
		zfr->nrates, (u32)ZFR_NRATES);
	return 0;
fail:
	pr_err("zfrelease: the I2S back-end did not bind %pOF (%d)\n", zfr->np, ret);
	zfr_probe_err = ret;
	zfr_unload(zfr);
	return ret;
}

static void zfr_remove(struct platform_device *pdev)
{
	struct zfr *zfr = platform_get_drvdata(pdev);

	/* only at unload (no unbind through sysfs), which the open file refuses: no stream runs; stopped all the same, parked clocks
	 * too (zfr_unload) */
	mutex_lock(&zfr->lock);
	zfr->closing = true;
	zfr_stop(zfr, false);
	mutex_unlock(&zfr->lock);
	zfr_unload(zfr); /* the misc device goes first: nothing can open it or read its counters after */
	g_zfr = NULL;
}

static const struct of_device_id zfr_of_match[] = {
	{ .compatible = "brcm,bcm2835-i2s" },
	{}
};
/* no MODULE_DEVICE_TABLE: the module is loaded by hand or a boot script with its parameters, never by a uevent */

/* shutdown and reboot: the stream and parked clocks stopped, the clock driver's divider back */
static void zfr_shutdown(struct platform_device *pdev)
{
	struct zfr *zfr = platform_get_drvdata(pdev);

	if (!zfr)
		return;
	mutex_lock(&zfr->lock);
	zfr->closing = true;
	zfr_stop(zfr, false);
	if (zfr->pcm)
		zfr_pcm_off(zfr);
	mutex_unlock(&zfr->lock);
}

static struct platform_driver zfr_driver = {
	.probe = zfr_probe,
	.remove = zfr_remove,
	.shutdown = zfr_shutdown,
	.driver = {
		.name = "zfrelease",
		.of_match_table = zfr_of_match,
		.suppress_bind_attrs = true, /* no unbind under an open /dev/zfrelease: the driver goes with the module */
		.probe_type = PROBE_FORCE_SYNCHRONOUS,
	},
};

static struct device_node *zfr_np;
static bool zfr_set_best_effort;

static int __init zfr_init(void)
{
	int ret;

	BUILD_BUG_ON(sizeof(struct zfrelease_ctl) != PAGE_SIZE);
	BUILD_BUG_ON(sizeof(struct i2c_cb) != I2C_CB_BYTES);
	if (!zfr_params_ok()) {
		pr_err("zfrelease: a parameter is out of range (modinfo zfrelease.ko)\n");
		return -EINVAL;
	}
	zfr_np = of_find_compatible_node(NULL, NULL, "brcm,bcm2835-i2s");
	if (!zfr_np) {
		pr_err("zfrelease: the device tree has no brcm,bcm2835-i2s node\n");
		return -ENODEV;
	}
	if (!of_device_is_available(zfr_np)) {
		pr_err("zfrelease: %pOF is disabled (config.txt needs dtparam=i2s=on)\n", zfr_np);
		of_node_put(zfr_np);
		return -ENODEV;
	}
	/* fw_devlink: the node's DMA supplier never gets a driver (no DMA engine in such a kernel); a best-effort consumer
	 * binds without it (drivers/base/core.c device_links_check_suppliers), at once rather than at the deferred-probe timeout */
	if (!fwnode_test_flag(of_fwnode_handle(zfr_np), FWNODE_FLAG_BEST_EFFORT)) {
		fwnode_set_flag(of_fwnode_handle(zfr_np), FWNODE_FLAG_BEST_EFFORT);
		zfr_set_best_effort = true;
	}
	zfr_probe_err = 0;
	ret = platform_driver_register(&zfr_driver);
	if (ret)
		goto fail;
	if (!g_zfr) { /* the bind is synchronous: not bound now is a failure, with its reason in the log */
		platform_driver_unregister(&zfr_driver);
		ret = zfr_probe_err ? zfr_probe_err : -ENODEV;
		pr_err("zfrelease: %pOF was not bound (%d)\n", zfr_np, ret);
		goto fail;
	}
	return 0;
fail:
	if (zfr_set_best_effort)
		fwnode_clear_flag(of_fwnode_handle(zfr_np), FWNODE_FLAG_BEST_EFFORT);
	zfr_set_best_effort = false;
	of_node_put(zfr_np);
	return ret;
}

static void __exit zfr_exit(void)
{
	platform_driver_unregister(&zfr_driver);
	if (zfr_set_best_effort)
		fwnode_clear_flag(of_fwnode_handle(zfr_np), FWNODE_FLAG_BEST_EFFORT);
	of_node_put(zfr_np);
}

module_init(zfr_init);
module_exit(zfr_exit);
MODULE_DESCRIPTION("Timed-release output through the I2S port of a Pi 4 (the PCM block fed by DMA)");
MODULE_INFO(backend, "i2s");
MODULE_LICENSE("GPL");
