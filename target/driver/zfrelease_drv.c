// SPDX-License-Identifier: GPL-2.0-only
/*
 * zfrelease, the USB back-end: timed-release isochronous output to a USB Audio Class 2 DAC (design: DESIGN.md; feed contract:
 * CONTRACT.md, layout: include/zfrelease.h).
 *
 * Binds the UAC2 streaming interface (interface 1) of a DAC listed in zfr_dacs[], on an xHCI (Pi 4) or dwc_otg (Pi 3) controller,
 * in place of snd-usb-audio and plays PCM that a producer
 * (the ZeeFlow receiver, a player) writes into one coherent DMA buffer mapped into its address space: the USB packets
 * point into that buffer, nothing is copied. Large isochronous transfers (urb_packets microframes each, one completion
 * interrupt each) are refilled by a kthread bound to refill_cpu that sleeps on an absolute pinned hrtimer; the refill reads
 * the explicit feedback endpoint, sizes the next transfer's packets from it (trcore.c) and submits it.
 *
 * What it never does: no ALSA card, no mixer, no volume, no Feature Unit request, nothing to the DFU or HID interface, no
 * watchdog. Its only class requests are SET_CUR and GET_CUR of the clock source's sampling frequency; its only standard ones the
 * streaming interface's alternate setting, which is always the one the descriptors say carries the stream's format (trcore.c
 * trc_alt_pick). No path waits with interrupts off or holds a spinlock across a wait.
 *
 * The host controller is read at bind (DESIGN.md "dwc_otg"): on xHCI the stream ends with usb_kill_urb; on dwc_otg a transfer is never cancelled (its FIQ state machine leaks a sleeping channel and lets an armed DMA run on):
 * the stream ends by submitting nothing more and waiting for every transfer to complete, and no buffer is reused or freed
 * before they have. dwc_otg also sends a transfer's first packet from the URB's own base (trcore.c trc_dwc_layout), so each
 * transfer slot has a lead area below the ring that is its URB's base. At each refill the module reads the armed packet and
 * the microframe it is armed for (read-only) to count microframes that passed with no packet of ours.
 */
#include <linux/module.h>
#include <linux/kernel.h>
#include <linux/usb.h>
#include <linux/usb/hcd.h>
#include <linux/usb/audio-v2.h>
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
#include <linux/kref.h>
#include <linux/mutex.h>
#include <linux/dma-mapping.h>
#include <linux/unaligned.h>
#include "zfrelease.h"
#include "trcore.h"

#define ZFR_IF_CTRL 0
#define ZFR_IF_AS 1
#define ZFR_MAX_ALT 8 /* streaming altsettings read at bind; the format's own is picked from them (trc_alt_pick) */
#define ZFR_MAX_URBS 8
#define ZFR_MAX_FB 8
#define ZFR_FB_TOL_PPM 10000 /* a feedback value further than 1 % from the nominal is not used (counted in fb_errors) */
#define ZFR_DRAIN_POLL_MS 5
#define ZFR_DRAIN_FB_NS (100 * NSEC_PER_MSEC) /* a drain from ARMED waits this long at most for a first feedback reading */
#define ZFR_CTRL_TIMEOUT_MS 1000
#define ZFR_QUIESCE_SLACK_NS (250 * NSEC_PER_MSEC) /* dwc_otg: past the queues' length, the most a STOP waits for the last completion */
#define ZFR_QUIESCE_WARN_MS 5000 /* dwc_otg, unbinding: how often the endless wait for the last completion says so in the log */

/* dwc_otg's core registers (drivers/usb/host/dwc_otg/dwc_otg_regs.h, dwc_otg_fiq_fsm.h), read only, never written */
#define ZFR_DWC_GSNPSID 0x040 /* 0x4f54xxxx: the Synopsys OTG core (a Pi 3: 0x4f54280a, release 2.80a) */
#define ZFR_DWC_GHWCFG2 0x048 /* bits 14-17: host channels - 1 */
#define ZFR_DWC_HFNUM 0x408   /* bits 0-13: the microframe number */
#define ZFR_DWC_HC(n) (0x500 + 0x20 * (n))
#define ZFR_DWC_HCCHAR 0x00   /* mps 0-10, epnum 11-14, epdir 15, eptype 18-19, devaddr 22-28, oddfrm 29, chen 31 */
#define ZFR_DWC_HCTSIZ 0x10   /* xfersize 0-18, pktcnt 19-28 */
#define ZFR_DWC_HCDMA 0x14
#define ZFR_DWC_MAX_HC 16

/*
 * The DACs this module drives. ADD YOURS HERE and in zfr_ids[] below (the two ids are what `lsusb` prints). It must have the UAC2
 * layout both of these have: control interface 0 with one clock source, streaming interface 1, a data packet every microframe,
 * 4-byte explicit feedback (README.md "Your DAC"). The altsettings are read from its descriptors.
 */
static const struct zfr_dac {
	u16 vid, pid;
	u8 only_alt; /* 0: the altsetting the descriptors give each format; else that altsetting and no other (trc_alt_pick) */
	const char *name;
} zfr_dacs[] = {
	{ 0x152a, 0x87c0, 0, "Holo Audio Red" }, /* tried on a CM4 (xHCI) */
	{ 0x20b1, 0x3033, 1, "XMOS DDC" }, /* a USB converter with an XMOS chip, tried on a CM3+ (dwc_otg): altsetting 1 only */
};

enum zfr_hcd { ZFR_HCD_OTHER, ZFR_HCD_XHCI, ZFR_HCD_DWC };
static const char *const zfr_hcd_names[] = { "other", "xhci", "dwc_otg" };

/*
 * The parameters: every constant a measurement may move is here (DESIGN.md "The numbers").
 * Read-only once loaded: a change is an unload and a load.
 */
static unsigned int period_us = 100000;
module_param(period_us, uint, 0444);
MODULE_PARM_DESC(period_us, "refill period");
static unsigned int urb_packets = 800;
module_param(urb_packets, uint, 0444);
MODULE_PARM_DESC(urb_packets, "packets (125 us microframes) of a data transfer: one refill period");
static unsigned int nurbs = 3;
module_param(nurbs, uint, 0444);
MODULE_PARM_DESC(nurbs, "data transfers kept (the queue reaches nurbs x urb_packets microframes ahead at most)");
static unsigned int min_urbs = 2;
module_param(min_urbs, uint, 0444);
MODULE_PARM_DESC(min_urbs, "a refill sends a transfer short of frames (with silence, an underrun) only when fewer than this are in flight");
static unsigned int fb_packets = 100;
module_param(fb_packets, uint, 0444);
MODULE_PARM_DESC(fb_packets, "packets of a feedback transfer (one every feedback interval, usually 1 ms)");
static unsigned int fb_urbs = 3;
module_param(fb_urbs, uint, 0444);
MODULE_PARM_DESC(fb_urbs, "feedback transfers kept (each refill resubmits the completed ones)");
static unsigned int refill_cpu = 1;
module_param(refill_cpu, uint, 0444);
MODULE_PARM_DESC(refill_cpu, "the CPU the refill kthread is bound to (the audio core)");
static unsigned int ring_kb = 4096;
module_param(ring_kb, uint, 0444);
MODULE_PARM_DESC(ring_kb, "the one coherent DMA buffer (ring + one page for guard and silence); 4096 = the order-10 maximum");
static unsigned int phase_pct = 50;
module_param(phase_pct, uint, 0444);
MODULE_PARM_DESC(phase_pct, "the first refill after the first data transfer runs this % of a period after it");
static bool fb_peek = true;
module_param(fb_peek, bool, 0444);
MODULE_PARM_DESC(fb_peek, "also read the newest value of the feedback transfer still in flight (else completed transfers only)");
static bool take = true;
module_param(take, bool, 0444);
MODULE_PARM_DESC(take, "release the DAC's interfaces from snd-usb-audio at load and give them back at unload");
/*
 * ZFRELEASE_DIAG (build.sh --diag, DESIGN.md "The diagnosis build"): the diagnosis build only, never shipped.
 * The production module (the default build) has none of: the frame-slip sampling (uf_sample, the register
 * reads, the uf_* counters, sliprec), the transfer log (xferlog) and the clock reads around each submit (usb_submit_max_ns, the
 * failure records' submit times).
 */
#ifdef ZFRELEASE_DIAG
static bool uf_sample = true;
module_param(uf_sample, bool, 0444);
MODULE_PARM_DESC(uf_sample, "dwc_otg only: at each refill read the microframe number and the audio channel's DMA address (read-only) and count slipped microframes");
#endif

/*
 * dwc_otg: streams whose DMA buffers and URBs were leaked on purpose at unbind, and their bytes (trc_teardown_leak: usbcore
 * cancelled a transfer, an unplug during play). Under zfr_glock. Once one is, the module holds a reference to itself (no
 * unload) and refuses to bind a device on dwc_otg again: a reboot is the remedy (DESIGN.md "dwc_otg").
 */
static struct trc_leak zfr_leak;
static DEFINE_MUTEX(zfr_glock); /* g_zfr, zfr_leak */

static int zfr_leak_get(char *buf, const struct kernel_param *kp)
{
	u64 v;

	mutex_lock(&zfr_glock);
	v = *(const u64 *)kp->arg;
	mutex_unlock(&zfr_glock);
	return sysfs_emit(buf, "%llu\n", v);
}

static int zfr_leak_set(const char *val, const struct kernel_param *kp)
{
	return -EPERM; /* the module's own count */
}

static const struct kernel_param_ops zfr_leak_ops = { .set = zfr_leak_set, .get = zfr_leak_get };
module_param_cb(dwc_leaked_streams, &zfr_leak_ops, &zfr_leak.streams, 0444);
MODULE_PARM_DESC(dwc_leaked_streams, "read-only: streams whose DMA memory was leaked after usbcore cancelled their transfers on dwc_otg (reboot)");
module_param_cb(dwc_leaked_bytes, &zfr_leak_ops, &zfr_leak.bytes, 0444);
MODULE_PARM_DESC(dwc_leaked_bytes, "read-only: the bytes of DMA memory those streams hold");

/* the ten rates offered. Both DACs above take them all (their clock sources' range). For a DAC that stops lower, cut the list: a START
 * at a rate its clock refuses fails with an error, it is not left out of INFO */
static const u32 zfr_rates[] = { 44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000 };

struct zfr;

struct zfr_slot { /* one data transfer */
	struct zfr *zfr;
	struct urb *urb;
	atomic_t busy; /* 1 from the refill's claim (zfr_submit) to completion; on dwc_otg 1 for good once quarantined */
	bool quar;     /* dwc_otg: completed by a cancel, its DMA may still run: never claimed again (under gate_lock) */
	u64 end;       /* rd once it completes: queued after it */
	u64 pkt_base;  /* the stream's index of the first packet (packets submitted before it since START: every transfer, both HCDs) */
#ifdef ZFRELEASE_DIAG
	/* dwc_otg's slip count only: the packets where the controller reads them (the refill's own copy; the first in the lead
	 * area), their number, and whether the transfer was submitted in this stream */
	struct trc_pkt *pk;
	u32 npk;
	bool valid;
#endif
	/* the failure record's: written by the refill before the submit, read by the completion */
	u64 seq;       /* the transfer's number in the stream */
#ifdef ZFRELEASE_DIAG
	u64 t_sub0, t_sub1; /* ktime_get_ns() before and after usb_submit_urb (t_sub1 is 0 until the call returns) */
	int sub_late; /* the completion ran before t_sub1 was in: the submitter fixes the records' sub_ns (zfr_sub_patch) */
#endif
	u32 base;      /* the URB's base in the buffer: the lead area on dwc_otg, else 0 (a packet's offset is counted from it) */
};

struct zfr_fb { /* one feedback transfer */
	struct zfr *zfr;
	struct urb *urb;
	__le32 *buf;
	dma_addr_t dma;
	atomic_t busy, done;
	bool quar; /* dwc_otg: completed by a cancel: never claimed again, busy for good (under gate_lock) */
	u64 seq; /* submission order: the newest value is in the highest */
	u64 done_ns;
	int status; /* the completion's urb->status: what its packets count (trc_fb_harvest; a killed one's unrun tail is not a failure) */
};

struct zfr {
	struct kref ref;
	struct mutex lock; /* START, STOP, close and disconnect; never taken by the kthread or a completion */
	struct usb_device *udev; /* held until the last reference */
	struct usb_interface *intf;
	struct device *dma_dev;
	bool gone, open;
	bool leaked;        /* dwc_otg: the DMA buffers and URBs are never freed (zfr_disconnect, trc_teardown_leak) */
	/* the gate on the slots' memory (trcore.c trc_gate_*): the completions quarantine, the refill and START claim, under
	 * gate_lock; a slot's buffer, lead area or URB is written only after a claim the gate allowed */
	spinlock_t gate_lock;
	struct trc_gate gate;
	struct miscdevice misc;
	bool misc_on;
	int clock_id;
	const struct zfr_dac *dac;
	struct trc_alt alt[ZFR_MAX_ALT]; /* the streaming altsettings with a format */
	u32 nalt;
	int fmt_alt[ZFRELEASE_FMT_S16_LE + 1]; /* the index in alt[] of each format's altsetting, -1: not offered */
	u32 erstsz;
	enum zfr_hcd hcd;
#ifdef ZFRELEASE_DIAG
	void __iomem *dwc_regs; /* dwc_otg's core registers when uf_sample (read only), else NULL */
#endif
	u32 hc_channels;
	u32 ring_off;    /* 0, or on dwc_otg the lead areas' pages below the ring (slot i's at i x lead_stride) */
	u32 lead_stride;
	struct trc_pkt *upk; /* dwc_otg: the transfer's packets as its URB carries them (trc_dwc_layout) */
	/* the buffer: ring, then one page for the guard and the silence */
	void *buf;
	dma_addr_t buf_dma;
	u32 alloc_bytes, ring_map_bytes;
	struct page *ctl_page;
	struct zfrelease_ctl *ctl;
	/* the stream */
	struct task_struct *thr;
	u32 state; /* the module's own copy; ctl->state is published from it */
	struct trc_stream st;
	u32 rate, format, nominal, generation;
	unsigned int alt_cur; /* the index in alt[] of the stream's altsetting */
	u64 start_frames, start_at_ns;
	bool data_started, data_seen;
	ktime_t t_start;
	atomic_t failed;
	int fail_why;
	bool drain;
	u64 drain_wr;
	u64 rd;
	u64 rd_seq; /* the completions' own copy of ctl->rd_seq (they never read the shared page back) */
	struct zfr_slot slot[ZFR_MAX_URBS];
	struct zfr_fb fb[ZFR_MAX_FB];
	u64 fb_seq;
	u16 *nbuf;
	struct trc_pkt *pkbuf;
	struct trc_fb_pkt *fbpk; /* a feedback transfer's packets as the harvest reads them (the refill's, or STOP's once it stopped) */
	u32 fb_val;
	u64 fb_val_seq, fb_ns;
	/* counters: the stream's (zeroed at START) */
	u64 refills, late_max_ns, queue_empty, submit_errors, fb_errors, fb_submit_errors, contract_errors, guard_copies, nominal_used,
		peeked, deferred;
	atomic64_t pkt_errors, pkt_ok;
	atomic64_t lost_frames; /* frames of data packets that completed with an error status (the device did not get them) */
	/* diagnostics only: the failed packets by status class, and what each failed packet and each transfer was. The
	 * completions write (one at a time, as for rd), the refill writes the submit times, sysfs reads: a record is valid when its
	 * ord is its ordinal + 1 (written last), and a reader that finds anything else leaves it out (trc_rec_ok). */
	atomic64_t err_class[TRC_PE_OTHER + 1];
	u64 xfers, t_zero_ns; /* data transfers submitted, the stream's START */
	u64 failrec_total;
#ifdef ZFRELEASE_DIAG
	u64 submit_max_ns, xferlog_total, sliprec_total; /* the longest usb_submit_urb */
#endif
	u32 hist_gen; /* the records' stream generation: odd while START clears them, even and new after (every tag carries it) */
	struct trc_fail_rec failrec[TRC_FAILREC_N];
#ifdef ZFRELEASE_DIAG
	struct trc_xfer_rec xferlog[TRC_XFERLOG_N];
	struct trc_slip_rec sliprec[TRC_SLIPREC_N];
	struct trc_slip_hist sliph;
#endif
	u32 fb_min, fb_max;
	u64 q_min, q_max;
	u32 cpus_seen;
	/* the waits for the last completion; dwc_otg's slip count (trcore.c) and the samples it could not use, in the diagnosis build */
	u64 pkts; /* data packets submitted since START */
#ifdef ZFRELEASE_DIAG
	struct trc_slip slip;
	u64 uf_skipped;
#endif
	u64 stop_wait_max_ms, stop_timeouts;
};

static struct zfr *g_zfr;
static struct usb_device *g_udev; /* the DAC, held from load to unload when `take` */
static bool g_took;

#define PUB(field, v) WRITE_ONCE(zfr->ctl->field, (v))

static void zfr_set_state(struct zfr *zfr, u32 s)
{
	WRITE_ONCE(zfr->state, s);
	PUB(state, s);
}

/* ---------- completions: atomic context (xHCI: its interrupt's CPU; dwc_otg: its giveback tasklet); they record and mark,
 * never submit or wake ---------- */

static bool zfr_killed(int status)
{
	return status == -ENOENT || status == -ECONNRESET;
}

/* a cancelled transfer: our kill (xHCI only), or usbcore's (an unplug flushes the endpoint with -ESHUTDOWN) */
static bool zfr_cancel_status(int status)
{
	return trc_cancel_status(status);
}

/* the gate's view of a slot (read under gate_lock where it decides) */
static enum trc_slot_state zfr_slot_st(struct zfr_slot *s)
{
	return s->quar ? TRC_SLOT_QUAR : atomic_read_acquire(&s->busy) ? TRC_SLOT_OUT : TRC_SLOT_FREE;
}

static enum trc_slot_state zfr_fb_st(struct zfr_fb *f)
{
	if (f->quar)
		return TRC_SLOT_QUAR;
	if (!atomic_read(&f->busy))
		return TRC_SLOT_FREE;
	return atomic_read_acquire(&f->done) ? TRC_SLOT_DONE : TRC_SLOT_OUT;
}

/*
 * dwc_otg, a completion: under gate_lock, a cancel quarantines the slot (busy stays 1, quar set: no claim can take it) and
 * cancels the stream (no claim at all from then on). True when quarantined: the caller touches nothing more. xHCI: false.
 */
static bool zfr_gate_quarantine(struct zfr *zfr, bool *quar, int status, bool fb)
{
	unsigned long fl;
	bool q;

	if (zfr->hcd != ZFR_HCD_DWC)
		return false;
	spin_lock_irqsave(&zfr->gate_lock, fl);
	q = trc_gate_complete(&zfr->gate, TRC_SLOT_OUT, zfr_cancel_status(status), fb) == TRC_SLOT_QUAR;
	if (q)
		*quar = true;
	spin_unlock_irqrestore(&zfr->gate_lock, fl);
	if (q) {
		zfr->fail_why = status;
		atomic_set(&zfr->failed, 1);
	}
	return q;
}

static bool zfr_cancelled(struct zfr *zfr)
{
	unsigned long fl;
	bool c;

	spin_lock_irqsave(&zfr->gate_lock, fl);
	c = zfr->gate.cancelled;
	spin_unlock_irqrestore(&zfr->gate_lock, fl);
	return c;
}

/* the failed packet i of a completed transfer: its record (trc_fail_fill), the oldest kept overwritten */
static void zfr_note_fail(struct zfr *zfr, struct zfr_slot *s, struct urb *urb, u32 i, u64 t_done, u64 sub_ns)
{
	struct usb_iso_packet_descriptor *d = urb->iso_frame_desc;
	u64 n = zfr->failrec_total;
	struct trc_fail_rec *r = &zfr->failrec[n % TRC_FAILREC_N];
	struct trc_fail_in in = {
		.seq = s->seq, .pkt0 = s->pkt_base, .t_done = t_done,
#ifdef ZFRELEASE_DIAG
		.t_sub0 = s->t_sub0, .sub_ns = sub_ns,
#endif
		.status = d[i].status, .xstatus = urb->status, .idx = i, .npk = (u32)urb->number_of_packets,
		.len = d[i].length, .actual = d[i].actual_length, .prev_len = i ? d[i - 1].length : 0,
		.next_len = i + 1 < (u32)urb->number_of_packets ? d[i + 1].length : 0, .off_abs = s->base + d[i].offset,
		.err_count = (u32)urb->error_count,
	};

	(void)sub_ns; /* the production module has no submit times */
	WRITE_ONCE(r->ord, 0); /* the tag is stored last: a reader takes a record only when the tag is the same either side of its copy */
	smp_wmb();
	trc_fail_fill(r, &zfr->st.g, &in);
	smp_store_release(&r->ord, trc_rec_tag(zfr->hist_gen, n));
	WRITE_ONCE(zfr->failrec_total, n + 1);
}

#ifdef ZFRELEASE_DIAG
/* a completed transfer, into the log of the last TRC_XFERLOG_N */
static void zfr_note_xfer(struct zfr *zfr, struct zfr_slot *s, u32 npk, u32 errs, u64 t_done, u64 sub_ns)
{
	u64 n = zfr->xferlog_total;
	struct trc_xfer_rec *r = &zfr->xferlog[n % TRC_XFERLOG_N];

	WRITE_ONCE(r->ord, 0);
	smp_wmb();
	r->seq = s->seq;
	r->pos = s->pkt_base;
	r->t_sub0 = s->t_sub0;
	r->t_done = t_done;
	r->sub_ns = sub_ns;
	r->npk = npk;
	r->errs = errs;
	smp_store_release(&r->ord, trc_rec_tag(zfr->hist_gen, n));
	WRITE_ONCE(zfr->xferlog_total, n + 1);
}

/*
 * The submit duration of transfer seq, once both sides have recorded their half: the submitter's t_sub1 comes after
 * usb_submit_urb returns, and the completion can run first. The completion records sub_ns from the t_sub1 it finds (0: not yet)
 * and, if there was none, raises sub_late, issues a full barrier and looks again; the submitter stores t_sub1, issues a full
 * barrier and looks at sub_late: one of the two sees the other, and whichever does fills in the records of seq whose sub_ns is
 * still 0 (the same value from both sides if both do). Nothing waits.
 */
static void zfr_sub_patch(struct zfr *zfr, u64 seq, u64 sub_ns)
{
	unsigned int i;

	for (i = 0; i < TRC_FAILREC_N; i++)
		if (READ_ONCE(zfr->failrec[i].seq) == seq && !READ_ONCE(zfr->failrec[i].sub_ns))
			WRITE_ONCE(zfr->failrec[i].sub_ns, sub_ns);
	for (i = 0; i < TRC_XFERLOG_N; i++)
		if (READ_ONCE(zfr->xferlog[i].seq) == seq && !READ_ONCE(zfr->xferlog[i].sub_ns))
			WRITE_ONCE(zfr->xferlog[i].sub_ns, sub_ns);
}
#endif /* ZFRELEASE_DIAG */

static void zfr_data_done(struct urb *urb)
{
	struct zfr_slot *s = urb->context;
	struct zfr *zfr = s->zfr;
	int i, errs = 0;
	u32 lost = 0;
	u64 t_done = 0, sub_ns = 0;
#ifdef ZFRELEASE_DIAG
	u64 t1;
#endif

	if (zfr_gate_quarantine(zfr, &s->quar, urb->status, false))
		return;
	if (zfr_killed(urb->status)) { /* our stop killed it: its unplayed packets are not USB errors */
		atomic_set_release(&s->busy, 0);
		return;
	}
#ifdef ZFRELEASE_DIAG
	t_done = ktime_get_ns();
	t1 = READ_ONCE(s->t_sub1); /* once: every record of this transfer carries the same duration */
	sub_ns = t1 > s->t_sub0 ? t1 - s->t_sub0 : 0;
#endif
	for (i = 0; i < urb->number_of_packets; i++)
		if (urb->iso_frame_desc[i].status) {
			if (!t_done)
				t_done = ktime_get_ns(); /* the failure record's own time: the production module reads the clock only for a failed packet */
			errs++;
			lost += urb->iso_frame_desc[i].length; /* dwc_otg: -ECOMM, a frame overrun: the packet never went out */
			atomic64_inc(&zfr->err_class[trc_pkt_err_class(urb->iso_frame_desc[i].status)]);
			zfr_note_fail(zfr, s, urb, (u32)i, t_done, sub_ns);
		}
#ifdef ZFRELEASE_DIAG
	zfr_note_xfer(zfr, s, (u32)urb->number_of_packets, (u32)errs, t_done, sub_ns);
	if (!t1) { /* the submitter has not recorded its return yet (see zfr_sub_patch) */
		WRITE_ONCE(s->sub_late, 1);
		smp_mb();
		t1 = READ_ONCE(s->t_sub1);
		if (t1 > s->t_sub0)
			zfr_sub_patch(zfr, s->seq, t1 - s->t_sub0);
	}
#endif
	if (errs) {
		atomic64_add(errs, &zfr->pkt_errors);
		atomic64_add(lost / (zfr->st.g.frame_bytes ? zfr->st.g.frame_bytes : 1), &zfr->lost_frames);
	}
	atomic64_add(urb->number_of_packets - errs, &zfr->pkt_ok);
	if (urb->status) {
		zfr->fail_why = urb->status;
		atomic_set(&zfr->failed, 1);
	} else {
		/*
		 * rd and rd_ns as one pair under rd_seq (CONTRACT.md "The rd/rd_ns pair"): odd while they change, even again with release.
		 * The data completions of the one endpoint are given back one at a time (xhci-hcd's event handling; dwc_otg's one
		 * giveback tasklet), so this is the only writer of the three.
		 */
		u64 seq = zfr->rd_seq;

		WRITE_ONCE(zfr->ctl->rd_seq, seq + 1);
		smp_wmb(); /* odd before the pair */
		WRITE_ONCE(zfr->ctl->rd_ns, ktime_get_ns());
		smp_store_release(&zfr->ctl->rd, s->end);
		smp_store_release(&zfr->ctl->rd_seq, seq + 2);
		zfr->rd_seq = seq + 2;
		smp_store_release(&zfr->rd, s->end);
	}
	atomic_set_release(&s->busy, 0);
}

static void zfr_fb_done(struct urb *urb)
{
	struct zfr_fb *f = urb->context;

	if (zfr_gate_quarantine(f->zfr, &f->quar, urb->status, true))
		return;
	if (urb->status && !zfr_killed(urb->status)) {
		f->zfr->fail_why = urb->status;
		atomic_set(&f->zfr->failed, 1);
	}
	f->done_ns = ktime_get_ns();
	f->status = urb->status;
	atomic_set_release(&f->done, 1);
}

/* ---------- feedback (the refill's) ---------- */

static int zfr_fb_submit(struct zfr *zfr, struct zfr_fb *f)
{
	struct trc_alt *a = &zfr->alt[zfr->alt_cur];
	struct urb *u = f->urb;
	unsigned long fl;
	unsigned int i;
	bool ok;
	int ret;

	spin_lock_irqsave(&zfr->gate_lock, fl); /* the claim: nothing of this transfer is written before it */
	ok = trc_gate_claim(&zfr->gate, zfr_fb_st(f), true);
	spin_unlock_irqrestore(&zfr->gate_lock, fl);
	if (!ok)
		return -ESHUTDOWN;
	memset(f->buf, 0, fb_packets * a->fmax); /* zero: not written by the device yet (a real value is never 0) */
	u->dev = zfr->udev;
	u->pipe = usb_rcvisocpipe(zfr->udev, a->fep);
	u->transfer_flags = URB_ISO_ASAP | URB_NO_TRANSFER_DMA_MAP;
	u->transfer_buffer = f->buf;
	u->transfer_dma = f->dma;
	u->transfer_buffer_length = fb_packets * a->fmax;
	u->number_of_packets = fb_packets;
	u->interval = a->finterval;
	u->context = f;
	u->complete = zfr_fb_done;
	for (i = 0; i < fb_packets; i++) {
		u->iso_frame_desc[i].offset = i * a->fmax;
		u->iso_frame_desc[i].length = a->fmax;
	}
	f->seq = zfr->fb_seq++;
	atomic_set(&f->done, 0);
	atomic_set(&f->busy, 1);
	ret = usb_submit_urb(u, GFP_KERNEL);
	if (ret) {
		atomic_set(&f->busy, 0);
		zfr->fb_submit_errors++;
	}
	return ret;
}

static void zfr_fb_take(struct zfr *zfr, u32 v, u64 seq, u64 ns)
{
	if (seq < zfr->fb_val_seq && zfr->fb_val)
		return;
	zfr->fb_val = v;
	zfr->fb_val_seq = seq;
	zfr->fb_ns = ns;
	if (v < zfr->fb_min)
		zfr->fb_min = v;
	if (v > zfr->fb_max)
		zfr->fb_max = v;
}

/* a completed feedback transfer, whatever its status: what its packets count and the newest valid value (trc_fb_harvest) */
static void zfr_fb_harvest(struct zfr *zfr, struct zfr_fb *f)
{
	struct urb *u = f->urb;
	u32 i, n = min_t(u32, u->number_of_packets, fb_packets), errs;
	int newest;

	for (i = 0; i < n; i++) {
		struct usb_iso_packet_descriptor *d = &u->iso_frame_desc[i];

		zfr->fbpk[i].status = d->status;
		zfr->fbpk[i].actual = d->actual_length;
		zfr->fbpk[i].v = le32_to_cpu(READ_ONCE(f->buf[d->offset / 4]));
	}
	newest = trc_fb_harvest(zfr->fbpk, n, f->status, zfr->nominal, ZFR_FB_TOL_PPM, &errs);
	zfr->fb_errors += errs;
	if (newest >= 0)
		zfr_fb_take(zfr, zfr->fbpk[newest].v, f->seq * fb_packets + newest, f->done_ns);
	atomic_set(&f->busy, 0);
}

/* the newest value of a feedback transfer still in flight: the device's packets are in the coherent buffer before the
 * transfer's completion is handled; a slot still zero is not written yet */
static void zfr_fb_peek(struct zfr *zfr, u64 now)
{
	unsigned int k;
	int i;

	for (k = 0; k < fb_urbs; k++) {
		struct zfr_fb *f = &zfr->fb[k];
		u32 step = zfr->alt[zfr->alt_cur].fmax / 4;

		if (!atomic_read(&f->busy) || atomic_read_acquire(&f->done))
			continue;
		for (i = fb_packets - 1; i >= 0; i--) {
			u32 v = le32_to_cpu(READ_ONCE(f->buf[i * step]));

			if (v && trc_fb_valid(zfr->nominal, v, ZFR_FB_TOL_PPM)) {
				u64 seq = f->seq * fb_packets + i;

				if (seq > zfr->fb_val_seq || !zfr->fb_val) {
					zfr_fb_take(zfr, v, seq, now);
					zfr->peeked++;
				}
				break;
			}
		}
	}
}

/* ---------- data (the refill's) ---------- */

static int zfr_submit(void *ctx, const struct trc_plan *p, const u16 *n, const struct trc_pkt *pk)
{
	struct zfr *zfr = ctx;
	struct zfr_slot *s = NULL;
	const struct trc_pkt *upk = pk;
	u32 base = 0, from = 0;
	unsigned long fl;
	bool cancelled;
	struct urb *u;
	unsigned int i;
#ifdef ZFRELEASE_DIAG
	u64 t1;
#endif
	int ret;

	(void)n;
	/* the claim, under gate_lock: a free slot (never a quarantined one), and none once the stream is cancelled on dwc_otg;
	 * busy from here, so nothing else takes it; nothing of the slot is written before */
	spin_lock_irqsave(&zfr->gate_lock, fl);
	for (i = 0; i < nurbs; i++)
		if (trc_gate_claim(&zfr->gate, zfr_slot_st(&zfr->slot[i]), false)) {
			s = &zfr->slot[i];
			atomic_set(&s->busy, 1);
			break;
		}
	cancelled = zfr->gate.cancelled;
	spin_unlock_irqrestore(&zfr->gate_lock, fl);
	if (!s)
		return cancelled ? -ESHUTDOWN : -EBUSY; /* -EBUSY cannot happen: trc_refill sends at most the free slots counted */
	if (zfr->hcd == ZFR_HCD_DWC) {
		/* the URB's base is this slot's lead area (dwc_otg sends a transfer's first packet from the URB's base, whatever its
		 * offset: trcore.c trc_dwc_layout); every offset a multiple of 4, or dwc_otg would leave its state machine for an
		 * interrupt per packet and a bounce buffer. Neither can fail (page-aligned buffer, 4- or 8-byte frames, the ring
		 * above the lead areas): if one does, the stream fails rather than send anything else */
		base = (u32)(s - zfr->slot) * zfr->lead_stride;
		if (trc_dwc_layout(pk, p->npk, base, zfr->upk, &from) || base % 4 || !trc_plan_dword_ok(zfr->upk, p->npk) ||
		    base + pk[0].length > zfr->st.g.ring_off) {
			atomic_set(&s->busy, 0); /* claimed, nothing written: free again */
			zfr->submit_errors++;
			return -EINVAL;
		}
		upk = zfr->upk;
	}
	if (p->guard_len) {
		/* the packet that runs past the ring's end reads its tail from the guard: the ring's head, frames below wr */
		memcpy((u8 *)zfr->buf + zfr->st.g.guard_off, (u8 *)zfr->buf + zfr->st.g.ring_off, p->guard_len);
		zfr->guard_copies++;
	}
	if (zfr->hcd == ZFR_HCD_DWC) /* the first packet's bytes (ring frames below wr, the guard, or silence) into the lead area */
		memcpy((u8 *)zfr->buf + base, (u8 *)zfr->buf + from, pk[0].length);
	u = s->urb;
	u->dev = zfr->udev;
	u->pipe = usb_sndisocpipe(zfr->udev, zfr->alt[zfr->alt_cur].dep);
	u->transfer_flags = URB_ISO_ASAP | URB_NO_TRANSFER_DMA_MAP;
	u->transfer_buffer = (u8 *)zfr->buf + base;
	u->transfer_dma = zfr->buf_dma + base;
	u->transfer_buffer_length = zfr->alloc_bytes - base;
	u->number_of_packets = p->npk;
	u->interval = 1;
	u->context = s;
	u->complete = zfr_data_done;
	for (i = 0; i < p->npk; i++) {
		u->iso_frame_desc[i].offset = upk[i].offset;
		u->iso_frame_desc[i].length = upk[i].length;
	}
	s->end = zfr->st.queued + p->real_frames;
	s->pkt_base = zfr->pkts;
	s->seq = zfr->xfers;
	s->base = base;
#ifdef ZFRELEASE_DIAG
	s->npk = p->npk;
	if (s->pk) { /* the slip count's copy, where the controller reads each packet: only the refill reads it, before it submits again */
		memcpy(s->pk, pk, p->npk * sizeof(*pk));
		s->pk[0].offset = base;
		s->valid = false;
	}
	WRITE_ONCE(s->t_sub1, 0);
	WRITE_ONCE(s->sub_late, 0);
	s->t_sub0 = ktime_get_ns();
	ret = usb_submit_urb(u, GFP_KERNEL);
	t1 = ktime_get_ns();
	WRITE_ONCE(s->t_sub1, t1);
	smp_mb();
	if (!ret && READ_ONCE(s->sub_late)) /* the completion came first */
		zfr_sub_patch(zfr, s->seq, t1 - s->t_sub0);
	if (t1 - s->t_sub0 > zfr->submit_max_ns)
		WRITE_ONCE(zfr->submit_max_ns, t1 - s->t_sub0);
#else
	ret = usb_submit_urb(u, GFP_KERNEL);
#endif
	if (ret) {
		atomic_set(&s->busy, 0);
		zfr->submit_errors++;
	} else {
#ifdef ZFRELEASE_DIAG
		if (s->pk)
			s->valid = true;
#endif
		zfr->pkts += p->npk;
		zfr->xfers++;
	}
	return ret;
}

#ifdef ZFRELEASE_DIAG
/*
 * dwc_otg (DESIGN.md "dwc_otg"): one sample of the armed packet and the microframe it is armed
 * for, read back to back through the controller's registers: HFNUM, then HCCHAR of every host channel and HCTSIZ and HCDMA of
 * those on our endpoint, then those channels' three registers again, then HFNUM again (a sample whose two HFNUM reads, or
 * whose two register reads, differ is not used: a re-arm in between); trc_dwc_sample picks the armed
 * channel and names its packet and microframe, trc_slip_sample counts. Reads only: no register is written, and none of these
 * has a side effect on read.
 */
static void zfr_uf_sample(struct zfr *zfr, u32 in_flight, u64 now)
{
	void __iomem *r = zfr->dwc_regs;
	struct trc_xfer xf[ZFR_MAX_URBS];
	struct trc_dwc_ch ch[ZFR_DWC_MAX_HC], ch2[ZFR_DWC_MAX_HC];
	u32 f1, f2, c, k, nx = 0, nm = 0, dep = zfr->alt[zfr->alt_cur].dep, dev = zfr->udev->devnum, target, idx[ZFR_DWC_MAX_HC];
	unsigned int i;
	struct trc_slip_rec rec;
	u32 added;
	u64 p, ns0, ns1;

	if (!in_flight) { /* a gap of our own (the queue ran empty): a new run */
		trc_slip_reset(&zfr->slip);
		trc_slip_hist_reset(&zfr->sliph);
		return;
	}
	for (i = 0; i < nurbs; i++)
		if (zfr->slot[i].valid)
			xf[nx++] = (struct trc_xfer){ zfr->slot[i].pkt_base, zfr->slot[i].npk, zfr->slot[i].pk };
	ns0 = ktime_get_ns(); /* the sample's own time: the clock either side of its register reads (the slip lies after the previous
			       * sample's reads and before this one's, not before the refill began) */
	f1 = readl(r + ZFR_DWC_HFNUM) & TRC_UF_MASK;
	for (c = 0; c < zfr->hc_channels; c++) {
		u32 h = readl(r + ZFR_DWC_HC(c) + ZFR_DWC_HCCHAR);

		if (((h >> 11) & 0xf) != dep || ((h >> 22) & 0x7f) != dev)
			continue;
		idx[nm] = c;
		ch[nm].hcchar = h;
		ch[nm].hctsiz = readl(r + ZFR_DWC_HC(c) + ZFR_DWC_HCTSIZ);
		ch[nm++].hcdma = readl(r + ZFR_DWC_HC(c) + ZFR_DWC_HCDMA);
	}
	for (k = 0; k < nm; k++) { /* the same channels again: a re-arm in between shows as a difference (trc_dwc_sample) */
		ch2[k].hcchar = readl(r + ZFR_DWC_HC(idx[k]) + ZFR_DWC_HCCHAR);
		ch2[k].hctsiz = readl(r + ZFR_DWC_HC(idx[k]) + ZFR_DWC_HCTSIZ);
		ch2[k].hcdma = readl(r + ZFR_DWC_HC(idx[k]) + ZFR_DWC_HCDMA);
	}
	f2 = readl(r + ZFR_DWC_HFNUM) & TRC_UF_MASK;
	ns1 = ktime_get_ns();
	if (f1 != f2 || trc_dwc_sample(ch, ch2, nm, dep, dev, (u32)zfr->buf_dma, xf, nx, zfr->st.g.zero_off, f1, &target, &p)) {
		zfr->uf_skipped++;
		trc_slip_hist_skip(&zfr->sliph);
		return;
	}
	added = trc_slip_sample(&zfr->slip, target, p, now);
	if (trc_slip_hist_note(&zfr->sliph, added, zfr->slip.slips, target, p, ns0, ns1, &rec)) { /* a rise: bracketed by this sample and the one before */
		u64 n = zfr->sliprec_total;
		struct trc_slip_rec *sr = &zfr->sliprec[n % TRC_SLIPREC_N];

		WRITE_ONCE(sr->ord, 0);
		smp_wmb();
		sr->slips = rec.slips;
		sr->added = rec.added;
		sr->skipped = rec.skipped;
		sr->prev = rec.prev;
		sr->cur = rec.cur;
		smp_store_release(&sr->ord, trc_rec_tag(zfr->hist_gen, n));
		WRITE_ONCE(zfr->sliprec_total, n + 1);
	}
}
#endif /* ZFRELEASE_DIAG */

static void zfr_publish(struct zfr *zfr)
{
	PUB(refills, zfr->refills);
	PUB(refill_late_max_ns, zfr->late_max_ns);
	PUB(underrun_events, zfr->st.underrun_events);
	PUB(underrun_frames, zfr->st.underrun_frames);
	PUB(queue_empty, zfr->queue_empty);
	PUB(usb_packet_errors, (u64)atomic64_read(&zfr->pkt_errors));
	PUB(usb_submit_errors, zfr->submit_errors);
	PUB(fb_errors, zfr->fb_errors);
	PUB(fb_q16, zfr->fb_val); /* the newest reading: after STOP's harvest the final one (CONTRACT.md "Stopping") */
	PUB(fb_ns, zfr->fb_ns);
}

/* the producer's wr, used only once it has published for this stream (CONTRACT.md "Starting"):
 * generation_seen first (acquire), then wr (acquire); another generation's wr is taken as 0 */
static u64 zfr_wr(struct zfr *zfr)
{
	if (smp_load_acquire(&zfr->ctl->generation_seen) != zfr->generation)
		return 0;
	return smp_load_acquire(&zfr->ctl->wr);
}

/* one refill: 0 go on, 1 the data stream started (the next refill is the phase away), -1 the stream failed */
static int zfr_refill(struct zfr *zfr, ktime_t due)
{
	u64 now = ktime_get_ns(), wr, rd, wr_eff;
	s64 late = (s64)(now - ktime_to_ns(due));
	u32 in_flight = 0, fb, i;
	enum trc_act last;
	bool drain, bad;
	int err, ret = 0;

	zfr->refills++;
	if (late > 0 && (u64)late > zfr->late_max_ns)
		zfr->late_max_ns = late;
	zfr->cpus_seen |= BIT(raw_smp_processor_id() & 31);
	PUB(refill_ns, now);
	if (atomic_read(&zfr->failed))
		return -1;

	/* the feedback: harvest and resubmit the completed transfers, then the newest value */
	for (i = 0; i < fb_urbs; i++) {
		struct zfr_fb *f = &zfr->fb[i];
		unsigned long fl;
		bool ok;

		spin_lock_irqsave(&zfr->gate_lock, fl); /* a completed one, claimed before the harvest frees it for the resubmit */
		ok = zfr_fb_st(f) == TRC_SLOT_DONE && trc_gate_claim(&zfr->gate, TRC_SLOT_DONE, true);
		spin_unlock_irqrestore(&zfr->gate_lock, fl);
		if (ok) {
			zfr_fb_harvest(zfr, f);
			if (zfr_fb_submit(zfr, f)) {
				zfr->fail_why = -EIO;
				return -1;
			}
		}
	}
	if (fb_peek)
		zfr_fb_peek(zfr, now);
	fb = zfr->fb_val; /* data starts only once there is one (trc_start_ok): no transfer is sized at the nominal rate */
	if (!fb) {
		fb = zfr->nominal;
		zfr->nominal_used++; /* ARMED without a reading yet: nothing is sized from it */
	}
	PUB(fb_q16, zfr->fb_val);
	PUB(fb_ns, zfr->fb_ns);

	drain = READ_ONCE(zfr->drain);
	smp_rmb(); /* drain before drain_wr (zfr_stop writes drain_wr, then drain) */
	wr = zfr_wr(zfr);
	if (drain && wr > zfr->drain_wr)
		wr = zfr->drain_wr;
	rd = smp_load_acquire(&zfr->rd);

	/* draining bypasses the start threshold (CONTRACT.md "Stopping"); a feedback reading is needed either way */
	if (!zfr->data_started && trc_start_ok(zfr->fb_val != 0, wr, drain ? 0 : zfr->start_frames, now, drain ? 0 : zfr->start_at_ns)) {
		WRITE_ONCE(zfr->data_started, true);
		if (!drain)
			zfr_set_state(zfr, ZFRELEASE_RUNNING);
		ret = 1;
	}
	if (drain && zfr->state != ZFRELEASE_STOPPING)
		zfr_set_state(zfr, ZFRELEASE_STOPPING);
	if (!zfr->data_started) {
		zfr_publish(zfr);
		return 0;
	}
	for (i = 0; i < nurbs; i++)
		if (atomic_read_acquire(&zfr->slot[i].busy))
			in_flight++;
	if (zfr->data_seen && !in_flight && !drain)
		zfr->queue_empty++;
#ifdef ZFRELEASE_DIAG
	if (zfr->dwc_regs)
		zfr_uf_sample(zfr, in_flight, now);
#endif
	if (zfr->data_seen && !drain) { /* the queue depth a refill finds, from the second data refill on */
		if (zfr->st.queued - rd < zfr->q_min)
			zfr->q_min = zfr->st.queued - rd;
		if (zfr->st.queued - rd > zfr->q_max)
			zfr->q_max = zfr->st.queued - rd;
	}
	wr_eff = trc_wr_eff(wr, zfr->st.queued, rd, trc_ring_frames(&zfr->st.g), &bad);
	if (bad)
		zfr->contract_errors++;
	trc_refill(&zfr->st, wr_eff, in_flight, nurbs - in_flight, drain, fb, zfr->nbuf, zfr->pkbuf, zfr_submit, zfr, &err, &last);
	if (last == TRC_DEFER)
		zfr->deferred++;
	zfr->data_seen = true;
	smp_store_release(&zfr->ctl->queued, zfr->st.queued);
	zfr_publish(zfr);
	if (err) {
		zfr->fail_why = err;
		return -1;
	}
	return ret;
}

/*
 * xHCI: every transfer stopped. usb_kill_urb returns once the transfer's completion has run, so each feedback slot keeps its
 * record (busy, done, status and packets) for STOP's harvest (zfr_fb_end): nothing is dropped between a harvest and the kill,
 * and a failed stream's feedback is still counted when STOP comes.
 */
static void zfr_kill_all(struct zfr *zfr)
{
	unsigned int i;

	for (i = 0; i < nurbs; i++)
		usb_kill_urb(zfr->slot[i].urb);
	for (i = 0; i < fb_urbs; i++)
		usb_kill_urb(zfr->fb[i].urb);
}

/*
 * The end of the feedback, once no transfer of the stream is out (killed on xHCI, every one in on dwc_otg) and the refill no
 * longer runs: each completed transfer is harvested whatever its status (trc_fb_harvest: a killed one's packets that ran
 * count, its unrun tail does not), then every slot is free for the next START. A quarantined slot (dwc_otg) is never read or
 * freed.
 */
static void zfr_fb_end(struct zfr *zfr)
{
	unsigned int i;

	for (i = 0; i < fb_urbs; i++) {
		struct zfr_fb *f = &zfr->fb[i];

		if (f->quar)
			continue;
		if (atomic_read(&f->busy) && atomic_read_acquire(&f->done))
			zfr_fb_harvest(zfr, f);
		atomic_set(&f->busy, 0);
	}
}

static bool zfr_all_done(struct zfr *zfr)
{
	unsigned int i;

	for (i = 0; i < nurbs; i++) /* out; a quarantined slot never completes again (trc_gate_wait) */
		if (trc_gate_wait(zfr_slot_st(&zfr->slot[i])))
			return false;
	for (i = 0; i < fb_urbs; i++)
		if (trc_gate_wait(zfr_fb_st(&zfr->fb[i])))
			return false;
	return true;
}

/*
 * The end of every transfer of the stream (the kthread already stopped: nothing more is submitted). xHCI: usb_kill_urb on
 * everything, as always, then the feedback harvested (zfr_fb_end); true. dwc_otg (DESIGN.md "dwc_otg"): nothing is
 * ever cancelled there (a cancelled transfer can strand a sleeping host channel, and an armed DMA can run on after the cancel
 * returns), so the queued data plays out and the queued feedback completes (at most the queues: about 300 ms each, side by
 * side), then the feedback is harvested; true. If that has not happened within the queues plus ZFR_QUIESCE_SLACK_NS, false:
 * the caller fails STOP and no buffer is reused or freed (counted in stop_timeouts); a later STOP waits again. With forever
 * (unbinding: the buffers are freed next) it waits until they have, saying so in the log every ZFR_QUIESCE_WARN_MS; when the
 * device is gone usbcore has already flushed the endpoint and every transfer comes back at once.
 */
static bool zfr_end_transfers(struct zfr *zfr, bool forever)
{
	u64 t0 = ktime_get_ns(), w, deadline, warn = t0 + ZFR_QUIESCE_WARN_MS * NSEC_PER_MSEC, now;

	if (zfr->hcd != ZFR_HCD_DWC) {
		zfr_kill_all(zfr);
		zfr_fb_end(zfr);
		return true;
	}
	deadline = t0 + ((u64)nurbs * urb_packets + (u64)fb_urbs * fb_packets * zfr->alt[zfr->alt_cur].finterval) * 125 * NSEC_PER_USEC +
		   ZFR_QUIESCE_SLACK_NS;
	while (!zfr_all_done(zfr)) {
		now = ktime_get_ns();
		if (!forever && now > deadline) {
			zfr->stop_timeouts++;
			dev_warn(&zfr->intf->dev,
				 "a transfer is not complete %llu ms after the stop: STOP fails and the buffers stay as they are until it is\n",
				 div_u64(now - t0, NSEC_PER_MSEC));
			return false;
		}
		if (forever && now > warn) {
			dev_warn(&zfr->intf->dev, "unbinding: still waiting for a transfer to complete after %llu ms (nothing is cancelled on dwc_otg)\n",
				 div_u64(now - t0, NSEC_PER_MSEC));
			warn += ZFR_QUIESCE_WARN_MS * NSEC_PER_MSEC;
		}
		msleep(ZFR_DRAIN_POLL_MS);
	}
	zfr_fb_end(zfr); /* every one completed: harvested, and the next START submits them afresh (a quarantined one never) */
	w = div_u64(ktime_get_ns() - t0, NSEC_PER_MSEC);
	if (w > zfr->stop_wait_max_ms)
		zfr->stop_wait_max_ms = w;
	return true;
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
	ktime_t phase = ns_to_ktime((u64)period_us * NSEC_PER_USEC * phase_pct / 100);
	ktime_t next = ktime_add(zfr->t_start, phase);
	int r;

	PUB(next_refill_ns, ktime_to_ns(next));
	while (zfr_sleep_until(next)) {
		r = zfr_refill(zfr, next);
		if (r < 0) {
			/* nothing more goes out; STOP (or close, or disconnect) returns the device to altsetting 0 and harvests the
			 * feedback the kill leaves in its slots (zfr_fb_end). dwc_otg: nothing is cancelled, what is queued completes
			 * and STOP waits for it (zfr_end_transfers) */
			if (zfr->hcd != ZFR_HCD_DWC)
				zfr_kill_all(zfr);
			zfr_set_state(zfr, ZFRELEASE_FAILED);
			pr_warn("zfrelease: the stream failed (%d): nothing more is sent\n", zfr->fail_why);
			break;
		}
		if (r == 1)
			next = ktime_add(ktime_get(), phase); /* completions then fall half a period from the refills */
		else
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

static int zfr_rate_req(struct zfr *zfr, bool set, u32 *val)
{
	u8 *b = kmalloc(4, GFP_KERNEL);
	int ret;

	if (!b)
		return -ENOMEM;
	put_unaligned_le32(*val, b);
	/* the clock source's sampling frequency control, CUR: the only class request this module sends */
	if (set)
		ret = usb_control_msg(zfr->udev, usb_sndctrlpipe(zfr->udev, 0), UAC2_CS_CUR,
				      USB_TYPE_CLASS | USB_RECIP_INTERFACE | USB_DIR_OUT, UAC2_CS_CONTROL_SAM_FREQ << 8,
				      (zfr->clock_id << 8) | ZFR_IF_CTRL, b, 4, ZFR_CTRL_TIMEOUT_MS);
	else
		ret = usb_control_msg(zfr->udev, usb_rcvctrlpipe(zfr->udev, 0), UAC2_CS_CUR,
				      USB_TYPE_CLASS | USB_RECIP_INTERFACE | USB_DIR_IN, UAC2_CS_CONTROL_SAM_FREQ << 8,
				      (zfr->clock_id << 8) | ZFR_IF_CTRL, b, 4, ZFR_CTRL_TIMEOUT_MS);
	if (!set) {
		if (ret == 4)
			*val = get_unaligned_le32(b);
		else if (ret >= 0)
			ret = -EIO;
	}
	kfree(b);
	return ret < 0 ? ret : 0;
}

/*
 * kthread stopped, every transfer ended (zfr_end_transfers: killed on xHCI, completed on dwc_otg), the feedback harvested,
 * the final counters and feedback reading published, altsetting 0: IDLE.
 * When the device is gone or altsetting 0 fails the stream stays FAILED and the error is returned; a later STOP tries again.
 */
static int zfr_stop_hard(struct zfr *zfr)
{
	int ret;

	if (zfr->thr) {
		kthread_stop(zfr->thr);
		put_task_struct(zfr->thr);
		zfr->thr = NULL;
	}
	if (zfr->state == ZFRELEASE_IDLE)
		return 0;
	if (zfr->state != ZFRELEASE_FAILED)
		zfr_set_state(zfr, ZFRELEASE_STOPPING);
	if (!zfr_end_transfers(zfr, false)) { /* dwc_otg: a transfer still out; nothing reuses the buffers until a STOP sees it in */
		zfr->fail_why = -ETIMEDOUT;
		zfr_set_state(zfr, ZFRELEASE_FAILED);
		zfr_publish(zfr);
		return -ETIMEDOUT;
	}
	zfr_publish(zfr); /* every completion is in: the last transfers' packet errors and the last feedback reach the control page
			 * before STOP returns */
	WRITE_ONCE(zfr->drain, false);
	if (zfr->gone) {
		zfr_set_state(zfr, ZFRELEASE_FAILED);
		return -ENODEV;
	}
	ret = usb_set_interface(zfr->udev, ZFR_IF_AS, 0);
	if (ret) {
		zfr->fail_why = ret;
		zfr_set_state(zfr, ZFRELEASE_FAILED);
		dev_warn(&zfr->intf->dev, "altsetting 0 failed (%d): the stream stays FAILED until a STOP succeeds\n", ret);
		return ret;
	}
	zfr_set_state(zfr, ZFRELEASE_IDLE);
	return 0;
}

static int zfr_start(struct zfr *zfr, const struct zfrelease_start *a)
{
	struct zfrelease_ctl *c = zfr->ctl;
	unsigned int i, alt;
	u32 fbytes, v;
	u64 span;
	int ret, k;

	if (zfr->state != ZFRELEASE_IDLE)
		return -EBUSY;
	if (zfr->hcd == ZFR_HCD_DWC && !zfr_all_done(zfr)) /* cannot happen (IDLE comes only after every transfer is in): never reuse */
		return -EBUSY;
	if (zfr_cancelled(zfr)) /* dwc_otg: usbcore cancelled a transfer: the buffers are never used again (the claims refuse too) */
		return -EIO;
	if (READ_ONCE(c->wr)) /* the producer resets wr before START (CONTRACT.md "Starting"); the module never writes it */
		return -EINVAL;
	for (i = 0; i < ARRAY_SIZE(zfr_rates) && zfr_rates[i] != a->rate; i++)
		;
	if (i == ARRAY_SIZE(zfr_rates) || a->channels != 2)
		return -EINVAL;
	/* the format's altsetting, as the descriptors say (bind, trc_alt_pick) */
	if (a->format != ZFRELEASE_FMT_S32_LE && a->format != ZFRELEASE_FMT_S16_LE)
		return -EINVAL;
	k = zfr->fmt_alt[a->format];
	if (k < 0)
		return -EINVAL;
	alt = (unsigned int)k;
	fbytes = 2u * zfr->alt[alt].subslot;
	if (!cpu_online(refill_cpu))
		return -ENODEV;
	span = (u64)nurbs * urb_packets * (zfr->alt[alt].dmax / fbytes);
	memset(&zfr->st, 0, sizeof(zfr->st));
	if (trc_geom_init_at(&zfr->st.g, zfr->ring_off, zfr->alloc_bytes, PAGE_SIZE, fbytes, zfr->alt[alt].dmax, span) ||
	    zfr->st.g.ring_bytes != zfr->ring_map_bytes)
		return -EINVAL;
	zfr->st.npk = urb_packets;
	zfr->st.min_inflight = min(min_urbs, nurbs);
	memset((u8 *)zfr->buf + zfr->st.g.zero_off, 0, zfr->st.g.max_frames * fbytes);

	/* the device: altsetting 0, the clock's rate (read back), the format's altsetting */
	ret = usb_set_interface(zfr->udev, ZFR_IF_AS, 0);
	if (ret)
		return ret;
	v = a->rate;
	ret = zfr_rate_req(zfr, true, &v);
	if (ret)
		return ret;
	v = 0;
	ret = zfr_rate_req(zfr, false, &v);
	if (ret)
		return ret;
	if (v != a->rate) {
		dev_warn(&zfr->intf->dev, "the clock reads %u Hz after SET_CUR %u\n", v, a->rate);
		return -EIO;
	}
	ret = usb_set_interface(zfr->udev, ZFR_IF_AS, zfr->alt[alt].num);
	if (ret)
		return ret;

	/* the stream's state and the control page's module half; wr too: indices count from 0 at each START */
	zfr->alt_cur = alt;
	zfr->rate = a->rate;
	zfr->format = a->format;
	zfr->nominal = trc_nominal_q16(a->rate);
	zfr->start_frames = a->start_frames ? a->start_frames :
		2 * trc_need_max(urb_packets, zfr->nominal, ZFR_FB_TOL_PPM, zfr->st.g.max_frames);
	zfr->start_frames = min_t(u64, zfr->start_frames, trc_ring_frames(&zfr->st.g));
	zfr->start_at_ns = a->start_at_ns;
	WRITE_ONCE(zfr->data_started, false);
	zfr->data_seen = false;
	atomic_set(&zfr->failed, 0);
	zfr->fail_why = 0;
	WRITE_ONCE(zfr->drain, false);
	zfr->drain_wr = 0;
	zfr->rd = 0;
	zfr->rd_seq = 0;
	zfr->fb_seq = 0;
	zfr->fb_val = 0;
	zfr->fb_val_seq = 0;
	zfr->fb_ns = 0;
	zfr->refills = zfr->late_max_ns = zfr->queue_empty = zfr->submit_errors = zfr->fb_errors = zfr->fb_submit_errors = 0;
	zfr->contract_errors = zfr->guard_copies = zfr->nominal_used = zfr->peeked = zfr->deferred = 0;
	atomic64_set(&zfr->pkt_errors, 0);
	atomic64_set(&zfr->pkt_ok, 0);
	atomic64_set(&zfr->lost_frames, 0);
	for (i = 0; i < ARRAY_SIZE(zfr->err_class); i++)
		atomic64_set(&zfr->err_class[i], 0);
	WRITE_ONCE(zfr->hist_gen, zfr->hist_gen + 1); /* odd: the records are being cleared (a reader gives up, zfr_hist_gen) */
	smp_mb();
	zfr->xfers = 0;
	zfr->failrec_total = 0;
	memset(zfr->failrec, 0, sizeof(zfr->failrec));
#ifdef ZFRELEASE_DIAG
	zfr->submit_max_ns = 0;
	zfr->xferlog_total = zfr->sliprec_total = 0;
	memset(zfr->xferlog, 0, sizeof(zfr->xferlog));
	memset(zfr->sliprec, 0, sizeof(zfr->sliprec));
	memset(&zfr->sliph, 0, sizeof(zfr->sliph));
	memset(&zfr->slip, 0, sizeof(zfr->slip));
	trc_slip_reset(&zfr->slip);
	zfr->uf_skipped = 0;
#endif
	zfr->pkts = 0;
	zfr->stop_wait_max_ms = zfr->stop_timeouts = 0;
	zfr->fb_min = U32_MAX;
	zfr->fb_max = 0;
	zfr->q_min = U64_MAX;
	zfr->q_max = 0;
	zfr->cpus_seen = 0;
	for (i = 0; i < nurbs; i++) {
		if (!zfr->slot[i].quar) /* cannot be (START refuses a cancelled stream): a quarantined slot stays busy */
			atomic_set(&zfr->slot[i].busy, 0);
#ifdef ZFRELEASE_DIAG
		zfr->slot[i].valid = false;
#endif
	}
	memset(c, 0, offsetof(struct zfrelease_ctl, wr));
	c->magic = ZFRELEASE_MAGIC;
	c->abi = ZFRELEASE_ABI;
	c->state = ZFRELEASE_IDLE;
	c->generation = ++zfr->generation;
	c->rate = a->rate;
	c->format = a->format;
	c->frame_bytes = fbytes;
	c->ring_bytes = zfr->st.g.ring_bytes;
	smp_wmb(); /* the reset fields before the state */

	/* the feedback endpoint runs from now (ARMED); the refill kthread on the refill CPU */
	zfr->t_start = ktime_get();
	zfr->t_zero_ns = ktime_to_ns(zfr->t_start);
	smp_store_release(&zfr->hist_gen, zfr->hist_gen + 1); /* even: the new stream's records, tagged with it, and its origin */
	zfr_set_state(zfr, ZFRELEASE_ARMED);
	for (i = 0; i < fb_urbs; i++) {
		ret = zfr_fb_submit(zfr, &zfr->fb[i]);
		if (ret)
			goto fail;
	}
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
	zfr_stop_hard(zfr);
	return ret;
}

/*
 * STOP (CONTRACT.md "Stopping"). drain = 0: at once. drain = 1: the frames below W = wr at the call are played (from ARMED too: the
 * start threshold is bypassed; the first transfer still waits for a feedback reading, at most ZFR_DRAIN_FB_NS), then the stream
 * stops; the playback deadline is T = call + (W - rd) / rate + queue + 2 periods + ZFR_DRAIN_FB_NS, past which it stops as
 * drain = 0 does and returns ETIMEDOUT. Stopping itself (zfr_stop_hard: the kthread, usb_kill_urb, altsetting 0) comes after T
 * and is not inside it. While FAILED a drain stops at once and returns EIO.
 */
static int zfr_stop(struct zfr *zfr, bool drain)
{
	u64 call = ktime_get_ns(), w, rd0, deadline;
	int ret = 0, cleanup;
	unsigned int i;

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
			   (u64)nurbs * urb_packets * 125 * NSEC_PER_USEC + 2ull * period_us * NSEC_PER_USEC + ZFR_DRAIN_FB_NS;
		zfr->drain_wr = w;
		smp_wmb(); /* drain_wr before drain */
		WRITE_ONCE(zfr->drain, true);
		for (;;) {
			bool busy = false;
			u64 now;

			for (i = 0; i < nurbs; i++)
				busy |= atomic_read(&zfr->slot[i].busy) != 0;
			if (!busy && READ_ONCE(zfr->st.queued) >= w && smp_load_acquire(&zfr->rd) >= w)
				break;
			if (atomic_read(&zfr->failed) || READ_ONCE(zfr->state) == ZFRELEASE_FAILED) {
				ret = -EIO;
				break;
			}
			now = ktime_get_ns();
			if (now > deadline || (!READ_ONCE(zfr->data_started) && now > call + ZFR_DRAIN_FB_NS)) {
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

static void zfr_free(struct kref *ref)
{
	struct zfr *zfr = container_of(ref, struct zfr, ref);
	unsigned int i;

	if (zfr->leaked) {
		/* dwc_otg after a cancel (zfr_teardown): the DMA buffers, the URBs and the struct they point into stay allocated for
		 * good; only what no controller ever touches goes */
		if (zfr->ctl_page)
			__free_page(zfr->ctl_page);
		kfree(zfr->nbuf);
		kfree(zfr->pkbuf);
		kfree(zfr->fbpk);
		kfree(zfr->upk);
		usb_put_dev(zfr->udev);
		return;
	}
	for (i = 0; i < ZFR_MAX_URBS; i++) {
		usb_free_urb(zfr->slot[i].urb);
#ifdef ZFRELEASE_DIAG
		kfree(zfr->slot[i].pk);
#endif
	}
	for (i = 0; i < ZFR_MAX_FB; i++) {
		usb_free_urb(zfr->fb[i].urb);
		if (zfr->fb[i].buf)
			usb_free_coherent(zfr->udev, fb_packets * 4, zfr->fb[i].buf, zfr->fb[i].dma);
	}
	if (zfr->buf)
		dma_free_coherent(zfr->dma_dev, zfr->alloc_bytes, zfr->buf, zfr->buf_dma);
	if (zfr->ctl_page)
		__free_page(zfr->ctl_page);
	kfree(zfr->nbuf);
	kfree(zfr->pkbuf);
	kfree(zfr->fbpk);
	kfree(zfr->upk);
	usb_put_dev(zfr->udev);
	kfree(zfr);
}

static int zfr_open(struct inode *inode, struct file *file)
{
	struct zfr *zfr;
	int ret = 0;

	mutex_lock(&zfr_glock);
	zfr = g_zfr;
	if (!zfr) {
		mutex_unlock(&zfr_glock);
		return -ENODEV;
	}
	mutex_lock(&zfr->lock);
	if (zfr->gone)
		ret = -ENODEV;
	else if (zfr->open)
		ret = -EBUSY;
	if (!ret) {
		zfr->open = true;
		kref_get(&zfr->ref);
		file->private_data = zfr;
	}
	mutex_unlock(&zfr->lock);
	mutex_unlock(&zfr_glock);
	return ret ? ret : nonseekable_open(inode, file);
}

static int zfr_release(struct inode *inode, struct file *file)
{
	struct zfr *zfr = file->private_data;

	mutex_lock(&zfr->lock);
	zfr_stop(zfr, false); /* the producer went away: STOP without drain */
	zfr->open = false;
	mutex_unlock(&zfr->lock);
	kref_put(&zfr->ref, zfr_free);
	return 0;
}

static long zfr_ioctl(struct file *file, unsigned int cmd, unsigned long arg)
{
	struct zfr *zfr = file->private_data;
	void __user *up = (void __user *)arg;
	long ret;

	mutex_lock(&zfr->lock);
	if (zfr->gone) {
		ret = -ENODEV;
		goto out;
	}
	switch (cmd) {
	case ZFRELEASE_IOC_INFO: {
		struct zfrelease_info in;

		memset(&in, 0, sizeof(in));
		in.abi = ZFRELEASE_ABI;
		in.formats = (zfr->fmt_alt[ZFRELEASE_FMT_S32_LE] >= 0 ? 1u << ZFRELEASE_FMT_S32_LE : 0) |
			     (zfr->fmt_alt[ZFRELEASE_FMT_S16_LE] >= 0 ? 1u << ZFRELEASE_FMT_S16_LE : 0);
		in.nrates = ARRAY_SIZE(zfr_rates);
		memcpy(in.rates, zfr_rates, sizeof(zfr_rates));
		in.ring_map_bytes = zfr->ring_map_bytes;
		in.period_us = period_us;
		in.queue_us = nurbs * urb_packets * 125;
		in.max_packet_frames = zfr->alt[zfr->fmt_alt[ZFRELEASE_FMT_S32_LE]].dmax / 8;
		in.refill_cpu = refill_cpu;
		ret = copy_to_user(up, &in, sizeof(in)) ? -EFAULT : 0;
		break;
	}
	case ZFRELEASE_IOC_START: {
		struct zfrelease_start st;

		if (copy_from_user(&st, up, sizeof(st))) {
			ret = -EFAULT;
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
out:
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
	/* the ring: the coherent buffer without its last page (guard and silence are the module's) and, on dwc_otg, without the
	 * lead areas' pages below it (vm_pgoff is the page the mapping starts at within the buffer) */
	vma->vm_pgoff = zfr->ring_off >> PAGE_SHIFT;
	ret = dma_mmap_coherent(zfr->dma_dev, vma, zfr->buf, zfr->buf_dma, zfr->ring_off + zfr->ring_map_bytes);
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

/* ---------- sysfs: /sys/class/misc/zfrelease/counters, read-only (CONFIG_DEBUG_FS is off in these kernels) ---------- */

static const char *const zfr_state_names[] = { "idle", "armed", "running", "stopping", "failed" };

static ssize_t counters_show(struct device *dev, struct device_attribute *attr, char *b)
{
	struct miscdevice *m = dev_get_drvdata(dev);
	struct zfr *zfr = container_of(m, struct zfr, misc);
	struct zfrelease_ctl *c = zfr->ctl;
	u32 st = READ_ONCE(zfr->state);
	/* the four classes once: usb_packet_errors printed is their sum, so the lines of one read always agree */
	s64 e_comm = atomic64_read(&zfr->err_class[TRC_PE_COMM]), e_proto = atomic64_read(&zfr->err_class[TRC_PE_PROTO]),
	    e_over = atomic64_read(&zfr->err_class[TRC_PE_OVERFLOW]), e_other = atomic64_read(&zfr->err_class[TRC_PE_OTHER]);
	ssize_t len;

	len = sysfs_emit(b,
			 "state %s\ngeneration %u\nrate %u\nformat %u\nwr %llu\nqueued %llu\nrd %llu\n"
			 "refills %llu\nrefill_late_max_ns %llu\nunderrun_events %llu\nunderrun_frames %llu\nqueue_empty %llu\n"
			 "usb_packet_errors %lld\nusb_packets_ok %lld\nusb_submit_errors %llu\nfb_errors %llu\nfb_submit_errors %llu\n"
			 "fb_q16 0x%08x\nfb_min 0x%08x\nfb_max 0x%08x\nfb_peeked %llu\nnominal_used %llu\n"
			 "queue_min_frames %llu\nqueue_max_frames %llu\ndeferred %llu\nguard_copies %llu\ncontract_errors %llu\n"
			 "refill_cpus 0x%x\nfail %d\nerstsz 0x%08x\n"
			 "dac %04x:%04x\nhcd %s\nhc_channels %u\naltsetting %u\nusb_lost_frames %lld\n"
			 "stop_wait_max_ms %llu\nstop_timeouts %llu\nring_off %u\n"
			 "usb_err_comm %lld\nusb_err_proto %lld\nusb_err_overflow %lld\nusb_err_other %lld\n",
			 st < ARRAY_SIZE(zfr_state_names) ? zfr_state_names[st] : "?", zfr->generation, zfr->rate, zfr->format,
			 READ_ONCE(c->wr), READ_ONCE(zfr->st.queued), READ_ONCE(zfr->rd), READ_ONCE(zfr->refills),
			 READ_ONCE(zfr->late_max_ns), READ_ONCE(zfr->st.underrun_events), READ_ONCE(zfr->st.underrun_frames),
			 READ_ONCE(zfr->queue_empty), e_comm + e_proto + e_over + e_other, (s64)atomic64_read(&zfr->pkt_ok),
			 READ_ONCE(zfr->submit_errors), READ_ONCE(zfr->fb_errors), READ_ONCE(zfr->fb_submit_errors),
			 READ_ONCE(zfr->fb_val), zfr->fb_min == U32_MAX ? 0 : READ_ONCE(zfr->fb_min), READ_ONCE(zfr->fb_max),
			 READ_ONCE(zfr->peeked), READ_ONCE(zfr->nominal_used), zfr->q_min == U64_MAX ? 0 : READ_ONCE(zfr->q_min),
			 READ_ONCE(zfr->q_max), READ_ONCE(zfr->deferred), READ_ONCE(zfr->guard_copies), READ_ONCE(zfr->contract_errors),
			 READ_ONCE(zfr->cpus_seen), READ_ONCE(zfr->fail_why), zfr->erstsz,
			 zfr->dac->vid, zfr->dac->pid, zfr_hcd_names[zfr->hcd], zfr->hc_channels, zfr->alt[READ_ONCE(zfr->alt_cur)].num,
			 (s64)atomic64_read(&zfr->lost_frames), READ_ONCE(zfr->stop_wait_max_ms), READ_ONCE(zfr->stop_timeouts), zfr->ring_off,
			 e_comm, e_proto, e_over, e_other);
#ifdef ZFRELEASE_DIAG
	/* the diagnosis build's lines, after the production ones (the production module has none of them: a line that has no value is absent) */
	len += sysfs_emit_at(b, len, "usb_xfers %llu\nusb_pkts_submitted %llu\nusb_submit_max_ns %llu\n", READ_ONCE(zfr->xfers),
			     READ_ONCE(zfr->pkts), READ_ONCE(zfr->submit_max_ns));
	len += sysfs_emit_at(b, len, "uf_samples %llu\nuf_skipped %llu\nuf_runs %llu\nuf_slips %llu\nuf_back %llu\n",
			     READ_ONCE(zfr->slip.samples), READ_ONCE(zfr->uf_skipped), READ_ONCE(zfr->slip.runs), READ_ONCE(zfr->slip.slips),
			     READ_ONCE(zfr->slip.back));
#endif
	return len;
}
static DEVICE_ATTR_RO(counters);

/*
 * The records: read-only text, each file inside one page, newest first (a file that would pass the page ends with
 * `truncated`). Times are nanoseconds since the stream's START, on the one clock (ktime_get_ns). A reader takes a record only
 * when its tag (stream generation and ordinal, written last) is the same either side of the copy and is the tag it expects
 * (trcore.h trc_rec_ok), and gives the whole read up (`restarted`) when a START began during it (hist_gen changed), so a row is
 * never torn and never from two streams. Kept after STOP until the next START, as the counters are.
 */
#define ZFR_SNAP(out, slot, g, o)                                                                                               \
	({                                                                                                                     \
		u64 __t = smp_load_acquire(&(slot)->ord);                                                                      \
		(out) = data_race(*(slot));                                                                                    \
		smp_rmb();                                                                                                     \
		trc_rec_ok(__t, (g), (o)) && __t == READ_ONCE((slot)->ord);                                                    \
	})

static u64 zfr_rel(u64 z, u64 t)
{
	return t > z ? t - z : 0;
}

/* the generation a read works in (even), or 0 and the line to answer when a START is clearing the records */
static bool zfr_hist_begin(struct zfr *zfr, u32 *g, u64 *z, char *b, ssize_t *len)
{
	*g = smp_load_acquire(&zfr->hist_gen);
	*z = READ_ONCE(zfr->t_zero_ns);
	if (*g & 1) {
		*len = sysfs_emit(b, "restarting: read again\n");
		return false;
	}
	return true;
}

static ssize_t zfr_hist_end(struct zfr *zfr, u32 g, char *b, ssize_t len)
{
	smp_rmb();
	if (READ_ONCE(zfr->hist_gen) != g)
		return sysfs_emit(b, "restarted: read again\n");
	return len;
}

static ssize_t failrec_show(struct device *dev, struct device_attribute *attr, char *b)
{
	struct zfr *zfr = container_of(dev_get_drvdata(dev), struct zfr, misc);
	u64 total, first, k, z;
	ssize_t len;
	u32 cnt, g;

	if (!zfr_hist_begin(zfr, &g, &z, b, &len))
		return len;
	total = READ_ONCE(zfr->failrec_total);
	trc_ring_window(total, TRC_FAILREC_N, &first, &cnt);
#ifdef ZFRELEASE_DIAG
	len = sysfs_emit(b, "failures %llu kept %u\n# n seq idx npk pos status len actual prev_len next_len where(0 lead,1 ring,2 guard,3 silence) off err_count xstatus t_sub0 sub_ns done_ns\n",
			 total, cnt);
#else
	len = sysfs_emit(b, "failures %llu kept %u\n# n seq idx npk pos status len actual prev_len next_len where(0 lead,1 ring,2 guard,3 silence) off err_count xstatus done_ns(since START)\n",
			 total, cnt);
#endif
	for (k = first + cnt; k > first; k--) {
		u64 o = k - 1;
		struct trc_fail_rec r;

		if (!ZFR_SNAP(r, &zfr->failrec[o % TRC_FAILREC_N], g, o))
			continue;
		if (PAGE_SIZE - len < 200) {
			len += sysfs_emit_at(b, len, "truncated\n");
			break;
		}
#ifdef ZFRELEASE_DIAG
		len += sysfs_emit_at(b, len, "%llu %llu %u %u %llu %d %u %u %u %u %u %u %u %d %llu %llu %llu\n", o, r.seq, r.idx, r.npk, r.pos,
				     r.status, r.len, r.actual, r.prev_len, r.next_len, r.where, r.off, r.err_count, r.xstatus,
				     zfr_rel(z, r.t_sub0), r.sub_ns, r.t_done - r.t_sub0);
#else
		len += sysfs_emit_at(b, len, "%llu %llu %u %u %llu %d %u %u %u %u %u %u %u %d %llu\n", o, r.seq, r.idx, r.npk, r.pos,
				     r.status, r.len, r.actual, r.prev_len, r.next_len, r.where, r.off, r.err_count, r.xstatus,
				     zfr_rel(z, r.t_done));
#endif
	}
	return zfr_hist_end(zfr, g, b, len);
}
static DEVICE_ATTR_RO(failrec);

#ifdef ZFRELEASE_DIAG
static ssize_t xferlog_show(struct device *dev, struct device_attribute *attr, char *b)
{
	struct zfr *zfr = container_of(dev_get_drvdata(dev), struct zfr, misc);
	u64 total, first, k, z;
	ssize_t len;
	u32 cnt, g;

	if (!zfr_hist_begin(zfr, &g, &z, b, &len))
		return len;
	total = READ_ONCE(zfr->xferlog_total);
	trc_ring_window(total, TRC_XFERLOG_N, &first, &cnt);
	len = sysfs_emit(b, "transfers %llu kept %u submit_max_ns %llu\n# seq pos npk errs t_sub0 sub_ns done_ns\n", total, cnt,
			 READ_ONCE(zfr->submit_max_ns));
	for (k = first + cnt; k > first; k--) {
		u64 o = k - 1;
		struct trc_xfer_rec r;

		if (!ZFR_SNAP(r, &zfr->xferlog[o % TRC_XFERLOG_N], g, o))
			continue;
		if (PAGE_SIZE - len < 120) {
			len += sysfs_emit_at(b, len, "truncated\n");
			break;
		}
		len += sysfs_emit_at(b, len, "%llu %llu %u %u %llu %llu %llu\n", r.seq, r.pos, r.npk, r.errs, zfr_rel(z, r.t_sub0), r.sub_ns,
				     r.t_done - r.t_sub0);
	}
	return zfr_hist_end(zfr, g, b, len);
}
static DEVICE_ATTR_RO(xferlog);

static ssize_t sliprec_show(struct device *dev, struct device_attribute *attr, char *b)
{
	struct zfr *zfr = container_of(dev_get_drvdata(dev), struct zfr, misc);
	u64 total, first, k, z;
	ssize_t len;
	u32 cnt, g;

	if (!zfr_hist_begin(zfr, &g, &z, b, &len))
		return len;
	total = READ_ONCE(zfr->sliprec_total);
	trc_ring_window(total, TRC_SLIPREC_N, &first, &cnt);
	len = sysfs_emit(b, "rises %llu kept %u\n# n uf_slips added skipped width_ns width_pkts prev_pkt prev_uf prev_ns prev_len_ns cur_pkt cur_uf cur_ns cur_len_ns\n",
			 total, cnt);
	for (k = first + cnt; k > first; k--) {
		u64 o = k - 1;
		struct trc_slip_rec r;

		if (!ZFR_SNAP(r, &zfr->sliprec[o % TRC_SLIPREC_N], g, o))
			continue;
		if (PAGE_SIZE - len < 160) {
			len += sysfs_emit_at(b, len, "truncated\n");
			break;
		}
		len += sysfs_emit_at(b, len, "%llu %llu %u %u %llu %llu %llu %u %llu %llu %llu %u %llu %llu\n", o, r.slips, r.added, r.skipped,
				     r.cur.ns_end - r.prev.ns, r.cur.pkt - r.prev.pkt, r.prev.pkt, r.prev.uf, zfr_rel(z, r.prev.ns),
				     r.prev.ns_end - r.prev.ns, r.cur.pkt, r.cur.uf, zfr_rel(z, r.cur.ns), r.cur.ns_end - r.cur.ns);
	}
	return zfr_hist_end(zfr, g, b, len);
}
static DEVICE_ATTR_RO(sliprec);
#endif /* ZFRELEASE_DIAG */

static struct attribute *zfr_attrs[] = {
	&dev_attr_counters.attr,
	&dev_attr_failrec.attr,
#ifdef ZFRELEASE_DIAG
	&dev_attr_xferlog.attr,
	&dev_attr_sliprec.attr,
#endif
	NULL,
};
ATTRIBUTE_GROUPS(zfr);

/* ---------- the USB driver ---------- */

static const struct zfr_dac *zfr_dac_of(struct usb_device *d)
{
	unsigned int i;

	for (i = 0; i < ARRAY_SIZE(zfr_dacs); i++)
		if (le16_to_cpu(d->descriptor.idVendor) == zfr_dacs[i].vid && le16_to_cpu(d->descriptor.idProduct) == zfr_dacs[i].pid)
			return &zfr_dacs[i];
	return NULL;
}

static int zfr_find_clock(struct usb_device *udev)
{
	struct usb_interface *c = usb_ifnum_to_if(udev, ZFR_IF_CTRL);
	unsigned char *p;
	int left;

	if (!c)
		return -ENODEV;
	p = c->cur_altsetting->extra;
	left = c->cur_altsetting->extralen;
	while (left >= 4 && p[0] >= 2 && p[0] <= left) {
		if (p[1] == USB_DT_CS_INTERFACE && p[2] == UAC2_CLOCK_SOURCE)
			return p[3];
		left -= p[0];
		p += p[0];
	}
	return -ENOENT;
}

/*
 * Every altsetting of the streaming interface with a format (its class-specific descriptors, trc_alt_parse_cs) and its
 * isochronous endpoints; then each contract format's altsetting (trc_alt_pick). An altsetting of raw
 * data (DSD) is never taken for PCM, and a format without an altsetting is not offered. No S32 altsetting: the interface is not bound.
 */
static int zfr_find_alts(struct zfr *zfr)
{
	unsigned int a, i;

	zfr->nalt = 0;
	for (a = 0; a < zfr->intf->num_altsetting && zfr->nalt < ZFR_MAX_ALT; a++) {
		struct usb_host_interface *h = &zfr->intf->altsetting[a];
		struct trc_alt *x = &zfr->alt[zfr->nalt];

		memset(x, 0, sizeof(*x));
		if (!h->desc.bAlternateSetting || trc_alt_parse_cs(h->extra, h->extralen > 0 ? h->extralen : 0, x))
			continue;
		x->num = h->desc.bAlternateSetting;
		for (i = 0; i < h->desc.bNumEndpoints; i++) {
			struct usb_endpoint_descriptor *e = &h->endpoint[i].desc;
			u16 iv = 1u << (clamp_t(u8, e->bInterval, 1, 16) - 1);

			if (!usb_endpoint_xfer_isoc(e))
				continue;
			if (usb_endpoint_dir_out(e)) {
				x->dep = usb_endpoint_num(e);
				x->dmax = usb_endpoint_maxp(e);
				x->dinterval = iv;
			} else {
				x->fep = usb_endpoint_num(e);
				x->fmax = usb_endpoint_maxp(e);
				x->finterval = iv;
			}
		}
		zfr->nalt++;
	}
	zfr->fmt_alt[0] = -1;
	zfr->fmt_alt[ZFRELEASE_FMT_S32_LE] = trc_alt_pick(zfr->alt, zfr->nalt, 4, PAGE_SIZE, zfr->dac->only_alt);
	zfr->fmt_alt[ZFRELEASE_FMT_S16_LE] = trc_alt_pick(zfr->alt, zfr->nalt, 2, PAGE_SIZE, zfr->dac->only_alt);
	if (zfr->fmt_alt[ZFRELEASE_FMT_S32_LE] < 0)
		return -ENODEV;
	zfr->alt_cur = zfr->fmt_alt[ZFRELEASE_FMT_S32_LE];
	return 0;
}

/*
 * The host controller, from its driver's name. xHCI: its event ring holds every TD's event until the transfer's last TD
 * interrupts (BEI on the others): a transfer it cannot hold is refused (DESIGN.md "The numbers"); capability and runtime registers.
 * dwc_otg: the core's id and its host channel count, and its registers kept for the slip count (uf_sample). Read only; no
 * register read here has a side effect.
 */
static void zfr_read_hcd(struct zfr *zfr)
{
	struct usb_hcd *hcd = bus_to_hcd(zfr->udev->bus);
	void __iomem *r;

	if (!hcd || !hcd->regs || !hcd->driver || !hcd->driver->description)
		return;
	r = hcd->regs;
	if (!strcmp(hcd->driver->description, "xhci-hcd")) {
		zfr->hcd = ZFR_HCD_XHCI;
		zfr->erstsz = readl(r + (readl(r + 0x18) & ~0x1fu) + 0x28);
	} else if (!strcmp(hcd->driver->description, "dwc_otg_hcd")) {
		zfr->hcd = ZFR_HCD_DWC;
		if ((readl(r + ZFR_DWC_GSNPSID) >> 16) != 0x4f54) {
			dev_warn(&zfr->intf->dev, "dwc_otg's core id reads 0x%08x: no slip count\n", readl(r + ZFR_DWC_GSNPSID));
			return;
		}
		zfr->hc_channels = ((readl(r + ZFR_DWC_GHWCFG2) >> 14) & 0xf) + 1; /* at most 16 = ZFR_DWC_MAX_HC */
#ifdef ZFRELEASE_DIAG
		if (uf_sample)
			zfr->dwc_regs = r;
#endif
	}
}

static int zfr_probe(struct usb_interface *intf, const struct usb_device_id *id)
{
	struct zfr *zfr;
	unsigned int i, cap;
	int ret;

	if (intf->cur_altsetting->desc.bInterfaceNumber != ZFR_IF_AS)
		return -ENODEV;
	mutex_lock(&zfr_glock);
	if (g_zfr) {
		mutex_unlock(&zfr_glock);
		return -EBUSY;
	}
	mutex_unlock(&zfr_glock);
	zfr = kzalloc(sizeof(*zfr), GFP_KERNEL);
	if (!zfr)
		return -ENOMEM;
	kref_init(&zfr->ref);
	mutex_init(&zfr->lock);
	spin_lock_init(&zfr->gate_lock);
	zfr->udev = usb_get_dev(interface_to_usbdev(intf));
	zfr->intf = intf;
	zfr->dma_dev = zfr->udev->bus->sysdev;
	zfr->dac = zfr_dac_of(zfr->udev);
	ret = -ENODEV;
	if (!zfr->dac)
		goto fail;
	ret = zfr_find_clock(zfr->udev);
	if (ret < 0)
		goto fail;
	zfr->clock_id = ret;
	ret = zfr_find_alts(zfr);
	if (ret)
		goto fail;
	zfr_read_hcd(zfr);
	zfr->gate.dwc = zfr->hcd == ZFR_HCD_DWC;
	if (zfr->hcd == ZFR_HCD_DWC) {
		u64 leaked;

		mutex_lock(&zfr_glock);
		leaked = zfr_leak.streams;
		mutex_unlock(&zfr_glock);
		if (leaked) {
			dev_err(&intf->dev, "not bound: a stream's DMA memory was leaked after an unplug during play (dwc_leaked_streams %llu); reboot first\n",
				leaked);
			ret = -EBUSY;
			goto fail;
		}
	}
	cap = (zfr->erstsz & 0xffff) * 256;
	if (cap && urb_packets + fb_packets + 64 > cap) {
		dev_err(&intf->dev, "the event ring holds %u events: a %u-packet transfer is refused\n", cap, urb_packets);
		ret = -E2BIG;
		goto fail;
	}
	ret = -ENOMEM;
	zfr->alloc_bytes = ring_kb * 1024;
	if (zfr->hcd == ZFR_HCD_DWC) {
		/* each transfer slot's lead area, the URB's base on dwc_otg (trc_dwc_layout), below the ring: room for the largest
		 * packet of any format offered, 8-byte aligned; the ring starts on the next page */
		u32 m = zfr->alt[zfr->fmt_alt[ZFRELEASE_FMT_S32_LE]].dmax;

		if (zfr->fmt_alt[ZFRELEASE_FMT_S16_LE] >= 0)
			m = max_t(u32, m, zfr->alt[zfr->fmt_alt[ZFRELEASE_FMT_S16_LE]].dmax);
		zfr->lead_stride = round_up(m, 8);
		zfr->ring_off = round_up(nurbs * zfr->lead_stride, PAGE_SIZE);
		zfr->upk = kcalloc(urb_packets, sizeof(*zfr->upk), GFP_KERNEL);
		if (!zfr->upk || zfr->ring_off + 2 * PAGE_SIZE > zfr->alloc_bytes)
			goto fail;
	}
	zfr->ring_map_bytes = zfr->alloc_bytes - PAGE_SIZE - zfr->ring_off;
	zfr->buf = dma_alloc_coherent(zfr->dma_dev, zfr->alloc_bytes, &zfr->buf_dma, GFP_KERNEL);
	zfr->ctl_page = alloc_page(GFP_KERNEL | __GFP_ZERO);
	zfr->nbuf = kcalloc(urb_packets, sizeof(*zfr->nbuf), GFP_KERNEL);
	zfr->pkbuf = kcalloc(urb_packets, sizeof(*zfr->pkbuf), GFP_KERNEL);
	zfr->fbpk = kcalloc(fb_packets, sizeof(*zfr->fbpk), GFP_KERNEL);
	if (!zfr->buf || !zfr->ctl_page || !zfr->nbuf || !zfr->pkbuf || !zfr->fbpk)
		goto fail;
	memset(zfr->buf, 0, zfr->alloc_bytes);
	zfr->ctl = page_address(zfr->ctl_page);
	zfr->ctl->magic = ZFRELEASE_MAGIC;
	zfr->ctl->abi = ZFRELEASE_ABI;
	zfr->ctl->state = ZFRELEASE_IDLE;
	for (i = 0; i < nurbs; i++) {
		zfr->slot[i].zfr = zfr;
		zfr->slot[i].urb = usb_alloc_urb(urb_packets, GFP_KERNEL);
		if (!zfr->slot[i].urb)
			goto fail;
#ifdef ZFRELEASE_DIAG
		if (zfr->dwc_regs) {
			zfr->slot[i].pk = kcalloc(urb_packets, sizeof(*zfr->slot[i].pk), GFP_KERNEL);
			if (!zfr->slot[i].pk)
				goto fail;
		}
#endif
	}
	for (i = 0; i < fb_urbs; i++) {
		zfr->fb[i].zfr = zfr;
		zfr->fb[i].urb = usb_alloc_urb(fb_packets, GFP_KERNEL);
		zfr->fb[i].buf = usb_alloc_coherent(zfr->udev, fb_packets * 4, GFP_KERNEL, &zfr->fb[i].dma);
		if (!zfr->fb[i].urb || !zfr->fb[i].buf)
			goto fail;
	}
	zfr->misc.minor = MISC_DYNAMIC_MINOR;
	zfr->misc.name = "zfrelease";
	zfr->misc.fops = &zfr_fops;
	zfr->misc.groups = zfr_groups;
	zfr->misc.mode = 0600;
	zfr->misc.parent = &intf->dev;
	mutex_lock(&zfr_glock);
	if (g_zfr) {
		mutex_unlock(&zfr_glock);
		ret = -EBUSY;
		goto fail;
	}
	ret = misc_register(&zfr->misc);
	if (ret) {
		mutex_unlock(&zfr_glock);
		goto fail;
	}
	zfr->misc_on = true;
	usb_set_intfdata(intf, zfr);
	g_zfr = zfr;
	mutex_unlock(&zfr_glock);
	{
		const struct trc_alt *a32 = &zfr->alt[zfr->fmt_alt[ZFRELEASE_FMT_S32_LE]];
		int k16 = zfr->fmt_alt[ZFRELEASE_FMT_S16_LE];
		char s16[32];

		if (k16 >= 0)
			scnprintf(s16, sizeof(s16), "S16 altsetting %u", zfr->alt[k16].num);
		else
			scnprintf(s16, sizeof(s16), "no S16");
		dev_info(&intf->dev,
			 "zfrelease: bound %s (clock 0x%x, S32 altsetting %u: %u bits, %u bytes, %s, feedback every %u uf, %s, erstsz 0x%x, %u host channels, ring %u bytes)\n",
			 zfr->dac->name, zfr->clock_id, a32->num, a32->bits, a32->dmax, s16, a32->finterval, zfr_hcd_names[zfr->hcd], zfr->erstsz,
			 zfr->hc_channels, zfr->ring_map_bytes);
	}
	return 0;
fail:
	kref_put(&zfr->ref, zfr_free);
	return ret;
}

/*
 * Unbinding: may the stream's DMA memory be freed (trc_teardown_leak)? On dwc_otg, when the device was unplugged with transfers
 * out, usbcore cancelled them before this disconnect (usb_unbind_interface flushes the endpoints of a device no longer
 * attached, soft_unbind or not): the cancel can leave the FIQ's channel armed and its DMA reading the buffer, and nothing the
 * module can read says when it stops. Then the buffers, the URBs and the struct are leaked on purpose, counted
 * (dwc_leaked_streams, dwc_leaked_bytes), said once in the log, and the module pins itself and binds nothing on dwc_otg again
 * until a reboot.
 */
static void zfr_teardown(struct zfr *zfr)
{
	unsigned int i, busy = 0;
	u64 bytes = zfr->alloc_bytes + (u64)fb_urbs * fb_packets * 4;
	bool first, cancelled = zfr_cancelled(zfr);

	for (i = 0; i < nurbs; i++) /* out or quarantined */
		busy += zfr_slot_st(&zfr->slot[i]) == TRC_SLOT_OUT || zfr_slot_st(&zfr->slot[i]) == TRC_SLOT_QUAR;
	for (i = 0; i < fb_urbs; i++)
		busy += zfr_fb_st(&zfr->fb[i]) == TRC_SLOT_OUT || zfr_fb_st(&zfr->fb[i]) == TRC_SLOT_QUAR;
	mutex_lock(&zfr_glock);
	first = !zfr_leak.streams;
	zfr->leaked = trc_teardown_leak(&zfr_leak, zfr->hcd == ZFR_HCD_DWC, cancelled, busy, bytes);
	mutex_unlock(&zfr_glock);
	if (!zfr->leaked)
		return;
	if (first)
		__module_get(THIS_MODULE); /* never unloaded with leaked memory: the count and the refusal stay until a reboot */
	dev_warn(&zfr->intf->dev,
		 "dwc_otg: %s, %u transfer(s) still out: %llu bytes of DMA memory and the URBs are leaked on purpose; nothing binds on dwc_otg again until a reboot\n",
		 cancelled ? "usbcore cancelled transfers (an unplug during play)" : "no cancel seen", busy, bytes);
}

static void zfr_disconnect(struct usb_interface *intf)
{
	struct zfr *zfr = usb_get_intfdata(intf);
	bool streaming;

	if (!zfr)
		return;
	mutex_lock(&zfr_glock);
	g_zfr = NULL;
	mutex_unlock(&zfr_glock);
	mutex_lock(&zfr->lock);
	streaming = zfr->state != ZFRELEASE_IDLE;
	zfr_stop(zfr, false); /* kthread stopped, transfers ended (killed on xHCI, complete on dwc_otg), altsetting 0 */
	if (zfr->hcd == ZFR_HCD_DWC && zfr->udev->state != USB_STATE_NOTATTACHED)
		zfr_end_transfers(zfr, true); /* unbinding with the device there (soft unbind: nothing cancelled): every transfer in */
	zfr_teardown(zfr);
	zfr->gone = true;
	if (streaming) /* the producer's next write fails */
		zfr_set_state(zfr, ZFRELEASE_FAILED);
	mutex_unlock(&zfr->lock);
	if (zfr->misc_on)
		misc_deregister(&zfr->misc);
	usb_set_intfdata(intf, NULL);
	kref_put(&zfr->ref, zfr_free);
}

static const struct usb_device_id zfr_ids[] = { /* the streaming interfaces (class 1/2/0x20) of zfr_dacs[] */
	{ USB_DEVICE_AND_INTERFACE_INFO(0x152a, 0x87c0, USB_CLASS_AUDIO, 0x02, 0x20) },
	{ USB_DEVICE_AND_INTERFACE_INFO(0x20b1, 0x3033, USB_CLASS_AUDIO, 0x02, 0x20) },
	{}
};
MODULE_DEVICE_TABLE(usb, zfr_ids);

static struct usb_driver zfr_driver = {
	.name = "zfrelease",
	.probe = zfr_probe,
	.disconnect = zfr_disconnect,
	.id_table = zfr_ids,
	.soft_unbind = 1, /* our disconnect stops the kthread, then kills our transfers itself */
};

/* ---------- load and unload: taking the DAC from snd-usb-audio and giving it back ---------- */

static int zfr_match(struct usb_device *d, void *data)
{
	if (zfr_dac_of(d)) {
		*(struct usb_device **)data = usb_get_dev(d);
		return 1;
	}
	return 0;
}

static const char *zfr_drv(struct usb_interface *i)
{
	return i && i->dev.driver ? i->dev.driver->name : "none";
}

static bool zfr_params_ok(void)
{
	return period_us >= 1000 && period_us <= 500000 && urb_packets >= 8 && urb_packets <= 8000 && nurbs >= 1 &&
	       nurbs <= ZFR_MAX_URBS && min_urbs >= 1 && fb_packets >= 1 && fb_packets <= 1000 && fb_urbs >= 2 &&
	       fb_urbs <= ZFR_MAX_FB && ring_kb >= 64 && ring_kb <= 4096 && ring_kb % (PAGE_SIZE / 1024) == 0 &&
	       phase_pct <= 100 && refill_cpu < nr_cpu_ids;
}

/*
 * The lock rules of the takeover and the give-back (DESIGN.md "Taking the interface"): the interfaces are
 * looked up, released, attached and checked under one hold of the USB device's lock, as usbfs does (devio.c proc_ioctl:
 * USBDEVFS_DISCONNECT and _CONNECT under usb_lock_device), so a disconnect (usb_disconnect takes the same lock before it frees
 * the interfaces and clears actconfig) cannot free an interface in between. Under it only the interfaces' own locks are taken
 * (device_release_driver and device_attach pass no parent; the probe and disconnect they run, ours and snd-usb-audio's, expect
 * the parent held). usb_register and usb_deregister take each interface's parent lock themselves (need_parent_lock): they are
 * never called with it held.
 */

/* our driver off the bus, then the card back: snd-usb-audio probes the control interface and claims the streaming one */
static void zfr_give_back(void)
{
	usb_deregister(&zfr_driver); /* first, and without the device lock: driver_detach takes it per interface */
	if (g_udev) {
		const char *name = zfr_dac_of(g_udev)->name;
		struct usb_interface *i0;
		int r = 1;

		usb_lock_device(g_udev);
		if (g_took && g_udev->state != USB_STATE_NOTATTACHED) {
			i0 = usb_ifnum_to_if(g_udev, ZFR_IF_CTRL); /* NULL once disconnected: actconfig is gone */
			if (i0 && !i0->dev.driver)
				r = device_attach(&i0->dev);
		}
		usb_unlock_device(g_udev);
		if (r != 1)
			pr_warn("zfrelease: snd-usb-audio did not bind %s's control interface again (%d)\n", name, r);
		usb_put_dev(g_udev);
		g_udev = NULL;
	}
	g_took = false;
}

static int __init zfr_init(void)
{
	struct usb_interface *i0, *i1;
	const char *name;
	bool ok;
	int ret;

	BUILD_BUG_ON(sizeof(struct zfrelease_ctl) != PAGE_SIZE);
	if (!zfr_params_ok()) {
		pr_err("zfrelease: a parameter is out of range (modinfo zfrelease.ko)\n");
		return -EINVAL;
	}
	ret = usb_register(&zfr_driver);
	if (ret)
		return ret;
	if (!take)
		return 0;
	usb_for_each_dev(&g_udev, zfr_match);
	if (!g_udev) {
		pr_info("zfrelease: no DAC of its list is on the bus (zfr_dacs[] in zfrelease_drv.c)\n");
		return 0;
	}
	name = zfr_dac_of(g_udev)->name;
	/* from the lookup to the ownership check under the device lock (the rules above zfr_give_back) */
	usb_lock_device(g_udev);
	i0 = i1 = NULL;
	if (g_udev->state != USB_STATE_NOTATTACHED) {
		i0 = usb_ifnum_to_if(g_udev, ZFR_IF_CTRL);
		i1 = usb_ifnum_to_if(g_udev, ZFR_IF_AS);
	}
	if (!i0 || !i1) {
		usb_unlock_device(g_udev);
		pr_warn("zfrelease: %s's interfaces 0 and 1 are not there\n", name);
		return 0;
	}
	/* interfaces 0 and 1 only: a DFU or HID interface and a second configuration are
	 * never touched */
	pr_info("zfrelease: taking %s: interface 0 %s, 1 %s\n", name, zfr_drv(i0), zfr_drv(i1));
	/* the streaming interface first (snd-usb-audio disconnects the card), then the control interface (the chip is freed) */
	if (i1->dev.driver)
		device_release_driver(&i1->dev);
	if (i0->dev.driver)
		device_release_driver(&i0->dev);
	g_took = true;
	ret = device_attach(&i1->dev);
	pr_info("zfrelease: interface 0 %s, 1 %s (attach %d)\n", zfr_drv(i0), zfr_drv(i1), ret);
	/* the takeover holds only if our probe bound the streaming interface; else the card goes back and the load fails */
	ok = i1->dev.driver == &zfr_driver.driver && usb_get_intfdata(i1);
	usb_unlock_device(g_udev);
	if (!ok) {
		pr_err("zfrelease: the streaming interface did not bind to zfrelease (attach %d): giving %s back to snd-usb-audio\n", ret, name);
		zfr_give_back(); /* after the unlock: it deregisters first, which takes the device lock itself */
		return ret < 0 ? ret : -ENODEV;
	}
	return 0;
}

static void __exit zfr_exit(void)
{
	zfr_give_back();
}

module_init(zfr_init);
module_exit(zfr_exit);
MODULE_DESCRIPTION("Timed-release isochronous output to a USB Audio Class 2 DAC");
MODULE_LICENSE("GPL");
