/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * trcore.h: the timed-release module's logic that needs no kernel: the packet-size schedule from the feedback
 * values, the ring arithmetic and the guard, the refill's decision and its bookkeeping. The module (zfrelease_drv.c) and the host
 * unit tests (test/test_trcore.c) compile the same trcore.c; nothing here sleeps, allocates, locks or reads a clock.
 * The feed contract: CONTRACT.md, its layout: include/zfrelease.h; the design: DESIGN.md.
 */
#ifndef TRCORE_H
#define TRCORE_H

#ifdef __KERNEL__
#include <linux/types.h>
#include <linux/errno.h>
#else
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef uint64_t u64;
typedef int32_t s32;
typedef int64_t s64;
#endif

/* USB high speed: one microframe is 125 us, 8000 a second; the feedback is frames per microframe, unsigned 16.16 */
#define TRC_UF_PER_SEC 8000u
#define TRC_Q16 65536u

/* Where the ring, the guard and the silence sit in the one coherent buffer (all byte offsets from its start). */
struct trc_geom {
	u32 frame_bytes; /* 8 (S32_LE stereo) or 4 (S16_LE stereo) */
	u32 max_frames;  /* the most frames one packet carries (wMaxPacketSize / frame_bytes; 97 for 776 bytes of S32) */
	u32 ring_off;    /* where frame 0 is: 0 (xHCI), or past the lead areas (dwc_otg: trc_dwc_layout), a page multiple */
	u32 ring_bytes;  /* the usable ring: frames 0 .. ring_frames-1, a multiple of frame_bytes */
	u32 guard_off;   /* == ring_off + ring_bytes: max_frames x frame_bytes bytes after the ring, where a straddling packet's head is copied */
	u32 zero_off;    /* max_frames x frame_bytes bytes of zeros: every silence packet points here */
	u32 alloc_bytes; /* the whole buffer */
};

/* One stream's refill state: the module keeps it, the producer never sees it (the published copies are in zfrelease_ctl). */
struct trc_stream {
	struct trc_geom g;
	u32 npk;          /* packets (microframes) of a full transfer */
	u32 min_inflight; /* a refill sends short (with silence) only when fewer transfers than this are in flight */
	u32 acc;          /* the 16.16 phase accumulator's fraction, carried from transfer to transfer */
	u64 queued;       /* frames handed to the USB queue (their sizes fixed) */
	u64 underrun_events;
	u64 underrun_frames;
};

/* What a refill does with one free transfer slot. */
enum trc_act {
	TRC_DEFER,     /* not now: too few frames, and the queue reaches the next refill without it */
	TRC_FULL,      /* a full transfer of ring frames */
	TRC_UNDERRUN,  /* a full transfer: the frames there are, then silence at the schedule's sizes (counted) */
	TRC_DRAIN,     /* draining: the frames up to the snapshot, then silence to the transfer's end (not an underrun) */
	TRC_DONE,      /* draining and every frame is queued: nothing more to send */
};

struct trc_pkt {
	u32 offset; /* from the buffer's start */
	u32 length; /* bytes */
};

/* One transfer as laid out (not yet committed to the stream). */
struct trc_plan {
	enum trc_act act;
	u32 npk;           /* packets in the transfer: st->npk */
	u32 real_frames;   /* ring frames it carries: queued moves by this */
	u32 short_frames;  /* frames the schedule asked for and the ring could not give (silence or a cut packet) */
	u32 guard_len;     /* bytes of the ring's head to copy to guard_off before the submit (0: none) */
	u32 acc_after;     /* the accumulator after this transfer */
	u64 need;          /* frames the schedule asked for */
};

static inline u32 trc_ring_frames(const struct trc_geom *g)
{
	return g->ring_bytes / g->frame_bytes;
}

/* the nominal feedback for a rate: frames per microframe, 16.16, rounded down */
u32 trc_nominal_q16(u32 rate);
/* a feedback value is used only within tol_ppm of the nominal (1 % = 10000) */
bool trc_fb_valid(u32 nominal, u32 v, u32 tol_ppm);
/* a transfer's status when it was ended early, not failed: our usb_kill_urb (-ENOENT, -ECONNRESET) or usbcore's flush at an
 * unplug (-ESHUTDOWN) */
bool trc_cancel_status(int status);

/* one packet of a completed feedback transfer, as its completion left it */
struct trc_fb_pkt {
	int status; /* the packet's iso_frame_desc status */
	u32 actual; /* its actual_length */
	u32 v;      /* the value in its slot (0: not written; the buffer is zeroed before each submit, a real value is never 0) */
};
/*
 * What one completed feedback transfer gives (CONTRACT.md "Stopping"): the index of its newest usable reading (-1: none) and
 * *errors, its packets that count in fb_errors. A packet is usable with status 0, at least 3 bytes and a plausible value
 * (trc_fb_valid); every other packet counts, whatever the transfer's status, with one exception: in a cancelled transfer
 * (trc_cancel_status(urb_status): our kill at STOP or after a failure) the packets after the last one the controller touched
 * never ran. They keep usbcore's initial status (-EXDEV, no bytes: usb_submit_urb), are not failures and do not count. A missed
 * service interval leaves the same mark, so one in that tail, right before the kill, is not counted either; one before a packet
 * that ran is. A transfer that failed with any other nonzero status counts at least one, though every packet looks good.
 */
int trc_fb_harvest(const struct trc_fb_pkt *p, u32 n, int urb_status, u32 nominal, u32 tol_ppm, u32 *errors);
/* the most frames one transfer of npk packets may need while the feedback stays valid (start_frames' default is two of these) */
u64 trc_need_max(u32 npk, u32 nominal, u32 tol_ppm, u32 max_frames);

/* the geometry for a buffer of alloc_bytes: the last page holds the guard and the silence, the rest is the ring (DESIGN.md).
 * Returns 0, or -1 when the buffer is too small for a ring of at least 2 x span_frames (at most one packet straddles the
 * ring's end at a time when everything in flight spans less than half a lap) */
int trc_geom_init(struct trc_geom *g, u32 alloc_bytes, u32 page_bytes, u32 frame_bytes, u32 max_packet_bytes, u64 span_frames);
/* the same with the ring starting at ring_off (a page multiple; the pages below it are dwc_otg's lead areas) */
int trc_geom_init_at(struct trc_geom *g, u32 ring_off, u32 alloc_bytes, u32 page_bytes, u32 frame_bytes, u32 max_packet_bytes,
		     u64 span_frames);

/* byte offset of frame f in the buffer (ring_off + its place in the ring) */
u32 trc_frame_off(const struct trc_geom *g, u64 f);

/* the packet sizes of a transfer of npk packets at feedback fb: n = (acc += fb) >> 16, acc &= 0xffff, capped at max_frames.
 * Writes n[0..npk-1], updates *acc, returns the sum. */
u64 trc_schedule(u32 *acc, u32 fb, u32 max_frames, u32 npk, u16 *n);

/* the producer's wr as the module may use it: never below queued, never past rd + ring_frames (a value outside that range
 * breaks the contract: *bad is set and the value is clamped) */
u64 trc_wr_eff(u64 wr, u64 queued, u64 rd, u32 ring_frames, bool *bad);

/* data may start: a feedback reading is in (no transfer is ever sized at the nominal rate), wr >= start_frames and now >=
 * start_at (0 = at once) */
bool trc_start_ok(bool have_fb, u64 wr, u64 start_frames, u64 now_ns, u64 start_at_ns);

/* the decision for one free slot: avail = wr_eff - queued, need = the schedule's frames for it */
enum trc_act trc_decide(u64 avail, u64 need, u32 in_flight, u32 min_inflight, bool drain);

/* Lays out one transfer: the schedule at fb into n[] (st->npk entries), the decision, then the packets into pk[]. Changes
 * nothing in st: trc_commit() does once the transfer is submitted. */
void trc_build(const struct trc_stream *st, u64 wr_eff, u32 in_flight, bool drain, u32 fb, u16 *n, struct trc_pkt *pk,
	       struct trc_plan *p);

/* the transfer was submitted: the accumulator and queued move, an underrun is counted */
void trc_commit(struct trc_stream *st, const struct trc_plan *p);

/* Hands the transfer to the USB queue: copies the guard (p->guard_len bytes of the ring's head to guard_off) and submits n/pk's
 * p->npk packets. 0 = submitted; anything else stops the refill and is returned in *err. */
typedef int (*trc_submit_fn)(void *ctx, const struct trc_plan *p, const u16 *n, const struct trc_pkt *pk);

/* The slots' half of one refill: for each of nfree free transfer slots, trc_build, submit, trc_commit; it stops at the first
 * TRC_DEFER or TRC_DONE (left in *last) or submit error (*err). Returns the transfers submitted. n and pk hold st->npk entries. */
u32 trc_refill(struct trc_stream *st, u64 wr_eff, u32 in_flight, u32 nfree, bool drain, u32 fb, u16 *n, struct trc_pkt *pk,
	       trc_submit_fn submit, void *ctx, int *err, enum trc_act *last);

/* every packet's offset is a multiple of 4 (dwc_otg's state machine takes a high-speed isochronous transfer only then:
 * fiq_fsm_transaction_suitable; the buffer itself is page aligned) */
bool trc_plan_dword_ok(const struct trc_pkt *pk, u32 npk);

/* ---------- the device's streaming altsettings, read at bind ---------- */

/* What one altsetting of the streaming interface offers: the format from its class-specific descriptors (UAC2 AS_GENERAL and
 * FORMAT_TYPE I), the endpoints from its endpoint descriptors (the module fills those from usbcore's parse). */
struct trc_alt {
	u8 num;        /* bAlternateSetting */
	u8 pcm;        /* AS_GENERAL bFormatType 1 (FORMAT_TYPE_I) and bmFormats bit 0 (PCM) */
	u8 channels;   /* bNrChannels */
	u8 subslot;    /* FORMAT_TYPE I bSubslotSize: bytes a sample takes on the bus */
	u8 bits;       /* bBitResolution */
	u8 dep, fep;   /* data OUT and feedback IN endpoint numbers (0: none) */
	u16 dinterval; /* the data endpoint's period, microframes (2^(bInterval-1)) */
	u16 finterval; /* the feedback endpoint's period, microframes */
	u16 dmax, fmax; /* wMaxPacketSize of each */
};

/* the class-specific descriptors of one altsetting (usbcore's `extra` of the interface): pcm, channels, subslot, bits.
 * 0 when both AS_GENERAL and FORMAT_TYPE were found, else -1 (a malformed descriptor stops the walk) */
int trc_alt_parse_cs(const u8 *p, u32 len, struct trc_alt *a);

/* The altsetting the module streams a stereo format of `subslot` bytes a sample on (4: ZFRELEASE_FMT_S32_LE, 2: S16_LE): PCM, two
 * channels, that subslot, 16..subslot x 8 valid bits (at least 24 in a 4-byte subslot), explicit 4-byte feedback, one data
 * packet every microframe, a packet of whole frames that fits half a page; when only_num is not 0, that altsetting number and
 * no other (struct zfr_dac only_alt). Of those, the most valid bits, then the lowest number. Returns the index in a[], or -1: no altsetting
 * carries that format (the format is then not offered). */
int trc_alt_pick(const struct trc_alt *a, u32 n, u32 subslot, u32 page_bytes, u32 only_num);

/* ---------- dwc_otg (DESIGN.md "dwc_otg") ---------- */

/*
 * The transfer as its URB carries it on dwc_otg. The dwc_otg of Raspberry Pi's Linux 6.12 programs a high-speed isochronous transfer's first packet at
 * the URB's own DMA address, not at that address plus the first packet's offset (dwc_otg_hcd.c fiq_fsm_queue_isoc_transaction
 * writes hcdma_copy, the URB's base, to HCDMA; only the later packets get base + offset, fiq_fsm_update_hs_isoc). So every
 * transfer's first packet must start at its URB's base: on dwc_otg the URB's base is the transfer slot's lead area (below the
 * ring), the first packet's bytes are copied there from *copy_from, and every packet's offset is counted from lead_off.
 * out[0] is {0, pk[0].length}; out[i] {pk[i].offset - lead_off, pk[i].length}. Returns 0, or -1 when a packet after the first
 * lies below lead_off + pk[0].length (it would overlap the lead area or need a negative offset).
 */
int trc_dwc_layout(const struct trc_pkt *pk, u32 npk, u32 lead_off, struct trc_pkt *out, u32 *copy_from);

#ifdef ZFRELEASE_DIAG /* the diagnosis build only (DESIGN.md "The diagnosis build") */
#define TRC_UF_MASK 0x3fffu /* HFNUM's microframe number: 14 bits, it wraps every 16384 microframes (2.048 s) */
#define TRC_SLIP_MAX_GAP_NS 1000000000ull /* accepted samples further apart than this start a new run (well inside the wrap) */

/* the microframe a channel is armed for: HCCHAR.oddfrm is the parity of the microframe it transmits in, which dwc_otg sets
 * to the one after the HFNUM it reads when it arms; seen in microframe f it is f (parity f's: not yet sent) or f + 1 */
u32 trc_uf_target(u32 f, u32 oddfrm);

/* one data transfer as submitted: its packets where the controller reads them (from the buffer's start; on dwc_otg the first
 * is in the lead area), and the stream's index of its first packet */
struct trc_xfer {
	u64 pkt_base;
	u32 npk;
	const struct trc_pkt *pk;
};

/* The packet whose bytes [offset, offset + length) hold addr, from the buffer's start. Silence packets (all at zero_off) say
 * nothing. 0 and *pkt, or -1 when no packet holds it or two different ones do. */
int trc_map_addr(const struct trc_xfer *x, u32 nx, u32 zero_off, u32 addr, u64 *pkt);

/* One host channel's registers as read in a sample. */
struct trc_dwc_ch {
	u32 hcchar, hctsiz, hcdma;
};

/*
 * One sample of the audio channel: of the channels whose HCCHAR names our device, endpoint, OUT and isochronous, the one that
 * is armed (chen 1) with a packet still to send (HCTSIZ pktcnt >= 1); its DMA address names the armed packet (trc_map_addr from
 * base_dma, the buffer's DMA address) and its oddfrm the microframe it goes in (trc_uf_target, from f, the HFNUM read on both
 * sides of the register reads). The channels' registers are read twice, back to back (ch, then ch2, the same channels in the
 * same order): the FIQ can re-arm the channel between two reads within one microframe, which would pair the old packet's
 * oddfrm with the next packet's HCTSIZ and HCDMA (a false slip, or a false packet ahead); a sample whose two reads differ in
 * any register is not used. 0 and *target, *pkt; -1 when the reads differ, there is no such channel (between packets, a
 * channel at rest), two of them, or an address that names no packet: the sample is not used.
 */
int trc_dwc_sample(const struct trc_dwc_ch *ch, const struct trc_dwc_ch *ch2, u32 nch, u32 dep, u32 devaddr, u32 base_dma,
		   const struct trc_xfer *x, u32 nx, u32 zero_off, u32 f, u32 *target, u64 *pkt);
#endif /* ZFRELEASE_DIAG */

/*
 * dwc_otg, unbinding (DESIGN.md "dwc_otg"): may the stream's DMA buffers and URBs be freed
 * (or used again)? On xHCI always (usb_kill_urb returns with the transfer stopped). On dwc_otg only when every transfer came back
 * by completing (busy 0) and none was cancelled (by usbcore: an unplug flushes the endpoint before the driver's disconnect):
 * a cancelled transfer can leave the FIQ's channel armed with its DMA still reading the buffer. Otherwise the memory is leaked
 * on purpose: true, and the leak counted in *l (streams, bytes).
 */
/*
 * The gate on the transfer slots' memory (DESIGN.md "dwc_otg"). The driver keeps it, and
 * every slot's state change that matters, under one lock that both the completions and the refill take. A slot's buffer (on
 * dwc_otg its lead area, a feedback transfer's buffer) and its URB are written only after a claim the gate allows. On dwc_otg
 * a transfer that completes with a cancel status (usbcore's flush at an unplug) may still have its DMA running: the slot is
 * quarantined (never claimable again) and the stream is cancelled, after which no slot is claimed at all. On xHCI a cancel is
 * our own usb_kill_urb at STOP, which returns with the transfer stopped: the slot is free as before.
 */
enum trc_slot_state {
	TRC_SLOT_FREE, /* nothing out: may be claimed */
	TRC_SLOT_OUT,  /* submitted, not completed */
	TRC_SLOT_DONE, /* a feedback transfer completed, not harvested yet: may be claimed (harvest, then submit again) */
	TRC_SLOT_QUAR, /* dwc_otg: completed by a cancel; never claimed, never waited for */
};
struct trc_gate {
	bool dwc;
	bool cancelled; /* dwc_otg: a transfer of the stream completed by a cancel */
};
/* a completion of a slot that is out (cancel: its status is a cancel's): the slot's next state */
enum trc_slot_state trc_gate_complete(struct trc_gate *g, enum trc_slot_state st, bool cancel, bool fb);
/* may a slot in st be claimed now (its memory or URB written)? data from FREE, feedback from FREE or DONE; never once the
 * stream is cancelled on dwc_otg */
bool trc_gate_claim(const struct trc_gate *g, enum trc_slot_state st, bool fb);
/* does the end of a stream wait for this slot (OUT); a quarantined one never completes again */
bool trc_gate_wait(enum trc_slot_state st);

struct trc_leak {
	u64 streams, bytes;
};
bool trc_dwc_must_leak(bool dwc, bool cancelled, u32 busy);
bool trc_teardown_leak(struct trc_leak *l, bool dwc, bool cancelled, u32 busy, u64 bytes);

#ifdef ZFRELEASE_DIAG
/*
 * The slip count of one run of the stream (a run: data going out with no gap the module made itself). Each sample is the
 * armed packet and the microframe it is armed for; with one packet per microframe d = target - packet is constant while no
 * microframe passes without a packet of ours, and each one that does (a late re-arm, a late start of the next transfer, a
 * frame overrun) raises it by one for good. The run's slips are the highest d less the first: exact at each sample, so a slip
 * is counted at the first sample after it (a slip in the last refill period before a run ends is not).
 */
struct trc_slip {
	bool on;          /* a run is open */
	u32 uf_raw;       /* the last accepted sample's 14-bit microframe */
	u64 uf;           /* microframes since the run's first sample (unwrapped) */
	u64 last_ns;      /* when the last sample was accepted */
	s64 d_first, d_max;
	u64 slips;        /* every run's, summed */
	u64 back;         /* samples with d below the run's first: packets ahead of their microframes, which cannot happen if the
			   * model is right (the board's check of the method); not counted as slips */
	u64 samples, runs;
};

/* a new run: the next sample is its first (the queue ran empty: a gap of our own) */
void trc_slip_reset(struct trc_slip *s);
/* one accepted sample at now_ns: a new run first when the last accepted one is more than TRC_SLIP_MAX_GAP_NS old (the 14-bit
 * microframe could have wrapped in between). Returns the slips it adds to s->slips. */
u32 trc_slip_sample(struct trc_slip *s, u32 uf_target, u64 pkt, u64 now_ns);
#endif /* ZFRELEASE_DIAG */

/* ---------- what each failed data packet was and where it sat (a read-only diagnostic, nothing on the wire changes) ---------- */

/* dwc_otg's status of a packet (dwc_otg_fiq_unmangle_isoc): -ECOMM a frame overrun (OUT), -EPROTO a transaction error,
 * -EOVERFLOW babble, anything else -1; the counts are by these classes */
enum trc_pkt_err {
	TRC_PE_COMM,     /* -ECOMM */
	TRC_PE_PROTO,    /* -EPROTO */
	TRC_PE_OVERFLOW, /* -EOVERFLOW */
	TRC_PE_OTHER,    /* every other nonzero status */
};
/* the class of a nonzero packet status */
enum trc_pkt_err trc_pkt_err_class(int status);

/* where a packet's bytes were, by its offset from the buffer's start and its length */
enum trc_where {
	TRC_WH_LEAD,    /* the slot's lead area (dwc_otg: the transfer's first packet, copied there) */
	TRC_WH_RING,    /* wholly inside the ring */
	TRC_WH_GUARD,   /* starts in the ring and runs through the guard past the ring's end (or starts in the guard) */
	TRC_WH_SILENCE, /* the silence area */
};
/* the class of the packet at off (length len), and *rel: the offset in the lead areas (LEAD), from the ring's start (RING, GUARD)
 * or 0 (SILENCE) */
enum trc_where trc_where(const struct trc_geom *g, u32 off, u32 len, u32 *rel);

/* The last `cap` of the records a ring has taken (`total` in all): the oldest kept is ordinal *first (0-based), *count follow;
 * a record's place is its ordinal % cap. A record's tag (rec.ord) is its stream generation and its ordinal + 1 together: the
 * writer clears it, writes the payload, then stores the tag last (release); a reader reads the tag (acquire), copies the payload,
 * reads the tag again (after a read barrier) and takes the record only when both reads are the tag it expects for this
 * generation and ordinal (trc_rec_ok): anything else is a record being written, already overwritten, or another stream's. */
void trc_ring_window(u64 total, u32 cap, u64 *first, u32 *count);
u64 trc_rec_tag(u32 gen, u64 ordinal);
bool trc_rec_ok(u64 rec_tag, u32 gen, u64 ordinal);

#define TRC_FAILREC_N 32  /* failed data packets kept (the last of a stream) */
#ifdef ZFRELEASE_DIAG
#define TRC_XFERLOG_N 64  /* data transfers kept (the last of a stream) */
#define TRC_SLIPREC_N 32  /* slip rises kept (the last of a stream) */
#endif

/* one failed data packet; times are ktime_get_ns() */
struct trc_fail_rec {
	u64 ord;     /* ordinal + 1, written last */
	u64 seq;     /* the transfer's sequence number in the stream (0-based, as submitted) */
	u64 pos;     /* the packet's place in the stream: packets submitted since START before it */
	u64 t_done;  /* the transfer's completion */
#ifdef ZFRELEASE_DIAG
	u64 t_sub0;  /* the transfer's usb_submit_urb entry */
	u64 sub_ns;  /* usb_submit_urb's duration (its return less t_sub0); 0 until the submitter has recorded the return */
#endif
	s32 status;  /* the packet's status as the driver gave it */
	s32 xstatus; /* the transfer's status */
	u32 idx, npk;       /* the packet's index in its transfer, and the transfer's packets */
	u32 len, actual;    /* its length and actual_length */
	u32 prev_len, next_len; /* its neighbours' lengths (0: none) */
	u32 where, off;     /* enum trc_where, and the offset (trc_where's *rel) */
	u32 err_count;      /* the transfer's error_count */
};

/* what the completion knows of a failed packet; trc_fail_fill turns it into the record (off_abs: from the buffer's start) */
struct trc_fail_in {
	u64 seq, pkt0; /* the transfer's sequence number and the stream's index of its first packet */
	u64 t_done;
#ifdef ZFRELEASE_DIAG
	u64 t_sub0, sub_ns;
#endif
	int status, xstatus;
	u32 idx, npk, len, actual, prev_len, next_len, off_abs, err_count;
};
/* everything but r->ord */
void trc_fail_fill(struct trc_fail_rec *r, const struct trc_geom *g, const struct trc_fail_in *in);

#ifdef ZFRELEASE_DIAG
/* one data transfer of the log */
struct trc_xfer_rec {
	u64 ord;
	u64 seq, pos; /* its sequence number, the stream's index of its first packet */
	u64 t_sub0, t_done;
	u64 sub_ns; /* as trc_fail_rec's */
	u32 npk, errs; /* packets, and how many completed with an error */
};

/* one rise of uf_slips: the accepted sample that counted it and the one before it */
struct trc_slip_pt {
	u64 pkt;    /* the armed packet's stream index */
	u64 ns;     /* ktime_get_ns() just before the sample's first register read */
	u64 ns_end; /* and just after its last */
	u32 uf;     /* the microframe it is armed for (14 bits) */
};
struct trc_slip_rec {
	u64 ord;
	u64 slips;   /* uf_slips after this rise */
	u32 added;   /* the rise */
	u32 skipped; /* samples refused (uf_skipped) between the two: the bracket is that many refill periods wider */
	struct trc_slip_pt prev, cur;
};
struct trc_slip_hist {
	bool have;
	struct trc_slip_pt prev;
	u32 skipped; /* samples refused since the last accepted one */
	u64 total;   /* rises noted */
};
/* a new run: the sample before is not this run's */
void trc_slip_hist_reset(struct trc_slip_hist *h);
/* a sample the module could not use (uf_skipped): the next rise's bracket is wider by it */
void trc_slip_hist_skip(struct trc_slip_hist *h);
/* one accepted sample (after trc_slip_sample added `added` slips, `slips` in all) whose register reads took place between ns0 and
 * ns1: remembered as the next one's predecessor; true and *out (all but ord) when it raised the count. The slip lies after the
 * previous sample's reads and before this one's: out->cur.ns_end - out->prev.ns is the bracket's width. */
bool trc_slip_hist_note(struct trc_slip_hist *h, u32 added, u64 slips, u32 uf_target, u64 pkt, u64 ns0, u64 ns1, struct trc_slip_rec *out);
#endif /* ZFRELEASE_DIAG */

#endif /* TRCORE_H */
