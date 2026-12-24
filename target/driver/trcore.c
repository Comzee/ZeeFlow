// SPDX-License-Identifier: GPL-2.0-only
/*
 * trcore.c: the timed-release module's logic that needs no kernel (the header says what each function is).
 * Built into zfrelease.ko and into the host unit tests (test/test_trcore.c), which prove each function and catch the planted
 * errors of test/plants.txt. Pure integer arithmetic: no clock, no lock, no allocation.
 */
#include "trcore.h"

u32 trc_nominal_q16(u32 rate)
{
	return (u32)(((u64)rate << 16) / TRC_UF_PER_SEC);
}

bool trc_fb_valid(u32 nominal, u32 v, u32 tol_ppm)
{
	u64 d = (u64)nominal * tol_ppm / 1000000u;

	return (u64)v + d >= nominal && (u64)v <= (u64)nominal + d;
}

bool trc_cancel_status(int status)
{
	return status == -ENOENT || status == -ECONNRESET || status == -ESHUTDOWN;
}

int trc_fb_harvest(const struct trc_fb_pkt *p, u32 n, int urb_status, u32 nominal, u32 tol_ppm, u32 *errors)
{
	u32 i, end = n, err = 0;
	int newest = -1;

	if (trc_cancel_status(urb_status)) /* the tail that never ran: usbcore's initial status, no bytes */
		while (end > 0 && p[end - 1].status == -EXDEV && p[end - 1].actual == 0)
			end--;
	for (i = 0; i < end; i++) {
		if (p[i].status || p[i].actual < 3 || !trc_fb_valid(nominal, p[i].v, tol_ppm)) {
			err++;
			continue;
		}
		newest = (int)i;
	}
	if (urb_status && !trc_cancel_status(urb_status) && !err)
		err = 1; /* failed as a whole: never counted as nothing */
	*errors = err;
	return newest;
}

u64 trc_need_max(u32 npk, u32 nominal, u32 tol_ppm, u32 max_frames)
{
	u64 fbmax = (u64)nominal + (u64)nominal * tol_ppm / 1000000u;
	u64 need = ((u64)npk * fbmax + (TRC_Q16 - 1)) >> 16;
	u64 cap = (u64)npk * max_frames;

	return need < cap ? need : cap;
}

int trc_geom_init(struct trc_geom *g, u32 alloc_bytes, u32 page_bytes, u32 frame_bytes, u32 max_packet_bytes, u64 span_frames)
{
	return trc_geom_init_at(g, 0, alloc_bytes, page_bytes, frame_bytes, max_packet_bytes, span_frames);
}

int trc_geom_init_at(struct trc_geom *g, u32 ring_off, u32 alloc_bytes, u32 page_bytes, u32 frame_bytes, u32 max_packet_bytes,
		     u64 span_frames)
{
	u32 pkt;

	if (!frame_bytes || !page_bytes || max_packet_bytes < frame_bytes || alloc_bytes % page_bytes || ring_off % page_bytes ||
	    alloc_bytes < ring_off + 2 * page_bytes)
		return -1;
	g->frame_bytes = frame_bytes;
	g->max_frames = max_packet_bytes / frame_bytes;
	pkt = g->max_frames * frame_bytes;
	if (2 * pkt > page_bytes) /* the last page holds the guard's spill-over and the silence */
		return -1;
	g->alloc_bytes = alloc_bytes;
	g->ring_off = ring_off;
	g->ring_bytes = (alloc_bytes - page_bytes - ring_off) / frame_bytes * frame_bytes;
	g->guard_off = ring_off + g->ring_bytes;
	g->zero_off = alloc_bytes - pkt;
	if ((u64)trc_ring_frames(g) < 2 * span_frames)
		return -1;
	return 0;
}

u32 trc_frame_off(const struct trc_geom *g, u64 f)
{
	return g->ring_off + (u32)(f % trc_ring_frames(g)) * g->frame_bytes;
}

u64 trc_schedule(u32 *acc, u32 fb, u32 max_frames, u32 npk, u16 *n)
{
	u64 sum = 0;
	u32 a = *acc, i;

	for (i = 0; i < npk; i++) {
		u64 x = (u64)a + fb;
		u32 k = (u32)(x >> 16);

		a = (u32)(x & 0xffffu);
		if (k > max_frames)
			k = max_frames;
		n[i] = (u16)k;
		sum += k;
	}
	*acc = a;
	return sum;
}

u64 trc_wr_eff(u64 wr, u64 queued, u64 rd, u32 ring_frames, bool *bad)
{
	*bad = false;
	if (wr < queued) {
		*bad = true;
		return queued;
	}
	if (wr > rd + ring_frames) {
		*bad = true;
		return rd + ring_frames;
	}
	return wr;
}

bool trc_start_ok(bool have_fb, u64 wr, u64 start_frames, u64 now_ns, u64 start_at_ns)
{
	return have_fb && wr >= start_frames && now_ns >= start_at_ns;
}

enum trc_act trc_decide(u64 avail, u64 need, u32 in_flight, u32 min_inflight, bool drain)
{
	if (drain) {
		if (!avail)
			return TRC_DONE;
		return avail >= need ? TRC_FULL : TRC_DRAIN;
	}
	if (avail >= need)
		return TRC_FULL;
	return in_flight < min_inflight ? TRC_UNDERRUN : TRC_DEFER;
}

void trc_build(const struct trc_stream *st, u64 wr_eff, u32 in_flight, bool drain, u32 fb, u16 *n, struct trc_pkt *pk,
	       struct trc_plan *p)
{
	const struct trc_geom *g = &st->g;
	u32 acc = st->acc, i;
	u64 avail = wr_eff > st->queued ? wr_eff - st->queued : 0;
	u64 left, f = st->queued;

	p->need = trc_schedule(&acc, fb, g->max_frames, st->npk, n);
	p->acc_after = acc;
	p->act = trc_decide(avail, p->need, in_flight, st->min_inflight, drain);
	p->npk = 0;
	p->real_frames = 0;
	p->short_frames = 0;
	p->guard_len = 0;
	if (p->act == TRC_DEFER || p->act == TRC_DONE)
		return;
	left = avail < p->need ? avail : p->need;
	for (i = 0; i < st->npk; i++) {
		u32 k = n[i];

		if (left == 0) { /* the ring ran out (an underrun) or the drain reached its end: silence at the schedule's size */
			pk[i].offset = g->zero_off;
			pk[i].length = k * g->frame_bytes;
			p->short_frames += k;
		} else {
			u32 m = left < k ? (u32)left : k; /* a cut packet carries the frames there are, ending on a frame boundary */
			u32 off = trc_frame_off(g, f);

			pk[i].offset = off;
			pk[i].length = m * g->frame_bytes;
			if (off + pk[i].length > g->guard_off) /* it runs past the ring's end: its head is copied to the guard */
				p->guard_len = off + pk[i].length - g->guard_off;
			p->short_frames += k - m;
			p->real_frames += m;
			f += m;
			left -= m;
		}
		p->npk = i + 1;
	}
}

void trc_commit(struct trc_stream *st, const struct trc_plan *p)
{
	if (p->act == TRC_DEFER || p->act == TRC_DONE)
		return;
	st->acc = p->acc_after;
	st->queued += p->real_frames;
	if (p->act == TRC_UNDERRUN) {
		st->underrun_events++;
		st->underrun_frames += p->short_frames;
	}
}

u32 trc_refill(struct trc_stream *st, u64 wr_eff, u32 in_flight, u32 nfree, bool drain, u32 fb, u16 *n, struct trc_pkt *pk,
	       trc_submit_fn submit, void *ctx, int *err, enum trc_act *last)
{
	struct trc_plan p;
	u32 sent = 0;

	*err = 0;
	*last = TRC_DEFER;
	while (sent < nfree) {
		trc_build(st, wr_eff, in_flight + sent, drain, fb, n, pk, &p);
		*last = p.act;
		if (p.act == TRC_DEFER || p.act == TRC_DONE)
			break;
		*err = submit(ctx, &p, n, pk);
		if (*err)
			break;
		trc_commit(st, &p);
		sent++;
	}
	return sent;
}

bool trc_plan_dword_ok(const struct trc_pkt *pk, u32 npk)
{
	u32 i;

	for (i = 0; i < npk; i++)
		if (pk[i].offset & 3u)
			return false;
	return true;
}

/* UAC2 class-specific interface descriptors (bDescriptorType CS_INTERFACE) of a streaming altsetting */
#define TRC_CS_INTERFACE 0x24u
#define TRC_AS_GENERAL 0x01u
#define TRC_FORMAT_TYPE 0x02u
#define TRC_FORMAT_TYPE_I 0x01u

int trc_alt_parse_cs(const u8 *p, u32 len, struct trc_alt *a)
{
	bool gen = false, fmt = false;

	while (len >= 2 && p[0] >= 2 && p[0] <= len) {
		if (p[1] == TRC_CS_INTERFACE && p[0] >= 11 && p[2] == TRC_AS_GENERAL) {
			/* bTerminalLink, bmControls, bFormatType, bmFormats (4, little-endian), bNrChannels */
			a->pcm = p[5] == TRC_FORMAT_TYPE_I && (p[6] & 1u);
			a->channels = p[10];
			gen = true;
		} else if (p[1] == TRC_CS_INTERFACE && p[0] >= 6 && p[2] == TRC_FORMAT_TYPE && p[3] == TRC_FORMAT_TYPE_I) {
			a->subslot = p[4];
			a->bits = p[5];
			fmt = true;
		}
		len -= p[0];
		p += p[0];
	}
	return gen && fmt ? 0 : -1;
}

int trc_alt_pick(const struct trc_alt *a, u32 n, u32 subslot, u32 page_bytes, u32 only_num)
{
	u32 fbytes = 2 * subslot, i;
	int best = -1;

	for (i = 0; i < n; i++) {
		const struct trc_alt *x = &a[i];

		if ((only_num && x->num != only_num) || !x->pcm || x->channels != 2 || x->subslot != subslot || x->bits < (subslot >= 4 ? 24u : 16u) || x->bits > 8 * subslot)
			continue;
		if (!x->dep || !x->fep || x->fmax != 4 || x->dinterval != 1 || x->dmax < fbytes || x->dmax % fbytes ||
		    2u * x->dmax > page_bytes)
			continue;
		if (best < 0 || x->bits > a[best].bits || (x->bits == a[best].bits && x->num < a[best].num))
			best = (int)i;
	}
	return best;
}

#ifdef ZFRELEASE_DIAG
int trc_map_addr(const struct trc_xfer *x, u32 nx, u32 zero_off, u32 addr, u64 *pkt)
{
	bool found = false;
	u64 p = 0;
	u32 k, j;

	for (k = 0; k < nx; k++)
		for (j = 0; j < x[k].npk; j++) {
			const struct trc_pkt *q = &x[k].pk[j];

			if (q->offset == zero_off) /* silence: every one at the same place */
				continue;
			if (addr < q->offset || addr - q->offset >= q->length)
				continue;
			if (found && x[k].pkt_base + j != p)
				return -1;
			found = true;
			p = x[k].pkt_base + j;
		}
	if (!found)
		return -1;
	*pkt = p;
	return 0;
}
#endif /* ZFRELEASE_DIAG */

int trc_dwc_layout(const struct trc_pkt *pk, u32 npk, u32 lead_off, struct trc_pkt *out, u32 *copy_from)
{
	u32 i;

	if (!npk)
		return -1;
	out[0].offset = 0;
	out[0].length = pk[0].length;
	*copy_from = pk[0].offset;
	for (i = 1; i < npk; i++) {
		if (pk[i].offset < lead_off + pk[0].length)
			return -1;
		out[i].offset = pk[i].offset - lead_off;
		out[i].length = pk[i].length;
	}
	return 0;
}

#ifdef ZFRELEASE_DIAG
u32 trc_uf_target(u32 f, u32 oddfrm)
{
	return (f & 1u) == (oddfrm & 1u) ? f & TRC_UF_MASK : (f + 1) & TRC_UF_MASK;
}
#endif /* ZFRELEASE_DIAG */

#ifdef ZFRELEASE_DIAG
int trc_dwc_sample(const struct trc_dwc_ch *ch, const struct trc_dwc_ch *ch2, u32 nch, u32 dep, u32 devaddr, u32 base_dma,
		   const struct trc_xfer *x, u32 nx, u32 zero_off, u32 f, u32 *target, u64 *pkt)
{
	int armed = -1;
	u32 c;

	for (c = 0; c < nch; c++) /* a re-arm between the two reads: not one channel state */
		if (ch[c].hcchar != ch2[c].hcchar || ch[c].hctsiz != ch2[c].hctsiz || ch[c].hcdma != ch2[c].hcdma)
			return -1;
	for (c = 0; c < nch; c++) {
		u32 h = ch[c].hcchar;

		/* HCCHAR: epnum 11-14, epdir 15 (0 OUT), eptype 18-19 (1 isochronous), devaddr 22-28, oddfrm 29, chen 31 */
		if (((h >> 11) & 0xfu) != dep || ((h >> 15) & 1u) || ((h >> 18) & 3u) != 1 || ((h >> 22) & 0x7fu) != devaddr)
			continue;
		if (!(h >> 31) || !((ch[c].hctsiz >> 19) & 0x3ffu)) /* at rest, or its packet already sent (HCTSIZ pktcnt 19-28) */
			continue;
		if (armed >= 0)
			return -1;
		armed = (int)c;
	}
	if (armed < 0 || trc_map_addr(x, nx, zero_off, ch[armed].hcdma - base_dma, pkt))
		return -1;
	*target = trc_uf_target(f, ch[armed].hcchar >> 29);
	return 0;
}
#endif /* ZFRELEASE_DIAG */

enum trc_slot_state trc_gate_complete(struct trc_gate *g, enum trc_slot_state st, bool cancel, bool fb)
{
	if (st != TRC_SLOT_OUT)
		return st; /* cannot happen: only a transfer that is out completes */
	if (g->dwc && cancel) {
		g->cancelled = true;
		return TRC_SLOT_QUAR;
	}
	return fb ? TRC_SLOT_DONE : TRC_SLOT_FREE;
}

bool trc_gate_claim(const struct trc_gate *g, enum trc_slot_state st, bool fb)
{
	if (g->dwc && g->cancelled)
		return false;
	return st == TRC_SLOT_FREE || (fb && st == TRC_SLOT_DONE);
}

bool trc_gate_wait(enum trc_slot_state st)
{
	return st == TRC_SLOT_OUT;
}

bool trc_dwc_must_leak(bool dwc, bool cancelled, u32 busy)
{
	return dwc && (cancelled || busy);
}

bool trc_teardown_leak(struct trc_leak *l, bool dwc, bool cancelled, u32 busy, u64 bytes)
{
	if (!trc_dwc_must_leak(dwc, cancelled, busy))
		return false;
	l->streams++;
	l->bytes += bytes;
	return true;
}

#ifdef ZFRELEASE_DIAG
void trc_slip_reset(struct trc_slip *s)
{
	s->on = false;
}
#endif /* ZFRELEASE_DIAG */

#ifdef ZFRELEASE_DIAG
u32 trc_slip_sample(struct trc_slip *s, u32 uf_target, u64 pkt, u64 now_ns)
{
	s64 d;
	u32 add;

	uf_target &= TRC_UF_MASK;
	s->samples++;
	if (s->on && now_ns - s->last_ns > TRC_SLIP_MAX_GAP_NS)
		s->on = false; /* the microframe may have wrapped since the last accepted sample */
	s->last_ns = now_ns;
	if (!s->on) {
		s->on = true;
		s->uf_raw = uf_target;
		s->uf = pkt; /* any origin will do: d's changes are what counts */
		s->d_first = s->d_max = 0;
		s->runs++;
		return 0;
	}
	s->uf += (uf_target - s->uf_raw) & TRC_UF_MASK;
	s->uf_raw = uf_target;
	d = (s64)(s->uf - pkt);
	if (d < s->d_first) { /* not counted: the method is wrong on this board, and `back` says so */
		s->back++;
		return 0;
	}
	if (d <= s->d_max)
		return 0;
	add = (u32)(d - s->d_max);
	s->d_max = d;
	s->slips += add;
	return add;
}
#endif /* ZFRELEASE_DIAG */

enum trc_pkt_err trc_pkt_err_class(int status)
{
	switch (status) {
	case -ECOMM:
		return TRC_PE_COMM;
	case -EPROTO:
		return TRC_PE_PROTO;
	case -EOVERFLOW:
		return TRC_PE_OVERFLOW;
	default:
		return TRC_PE_OTHER;
	}
}

enum trc_where trc_where(const struct trc_geom *g, u32 off, u32 len, u32 *rel)
{
	if (off >= g->zero_off) {
		*rel = 0;
		return TRC_WH_SILENCE;
	}
	if (off < g->ring_off) {
		*rel = off;
		return TRC_WH_LEAD;
	}
	*rel = off - g->ring_off;
	if (off >= g->guard_off || off + len > g->guard_off)
		return TRC_WH_GUARD;
	return TRC_WH_RING;
}

void trc_ring_window(u64 total, u32 cap, u64 *first, u32 *count)
{
	*count = total < cap ? (u32)total : cap;
	*first = total - *count;
}

u64 trc_rec_tag(u32 gen, u64 ordinal)
{
	return ((u64)gen << 32) | (ordinal + 1);
}

bool trc_rec_ok(u64 rec_tag, u32 gen, u64 ordinal)
{
	return rec_tag == trc_rec_tag(gen, ordinal);
}

void trc_fail_fill(struct trc_fail_rec *r, const struct trc_geom *g, const struct trc_fail_in *in)
{
	u32 rel;

	r->seq = in->seq;
	r->pos = in->pkt0 + in->idx;
#ifdef ZFRELEASE_DIAG
	r->t_sub0 = in->t_sub0;
	r->sub_ns = in->sub_ns;
#endif
	r->t_done = in->t_done;
	r->status = in->status;
	r->xstatus = in->xstatus;
	r->idx = in->idx;
	r->npk = in->npk;
	r->len = in->len;
	r->actual = in->actual;
	r->prev_len = in->prev_len;
	r->next_len = in->next_len;
	r->where = (u32)trc_where(g, in->off_abs, in->len, &rel);
	r->off = rel;
	r->err_count = in->err_count;
}

#ifdef ZFRELEASE_DIAG
void trc_slip_hist_reset(struct trc_slip_hist *h)
{
	h->have = false;
	h->skipped = 0;
}
#endif /* ZFRELEASE_DIAG */

#ifdef ZFRELEASE_DIAG
void trc_slip_hist_skip(struct trc_slip_hist *h)
{
	h->skipped++;
}
#endif /* ZFRELEASE_DIAG */

#ifdef ZFRELEASE_DIAG
bool trc_slip_hist_note(struct trc_slip_hist *h, u32 added, u64 slips, u32 uf_target, u64 pkt, u64 ns0, u64 ns1, struct trc_slip_rec *out)
{
	bool rise = added && h->have;

	if (rise) {
		out->slips = slips;
		out->added = added;
		out->skipped = h->skipped;
		out->prev = h->prev;
		out->cur.pkt = pkt;
		out->cur.ns = ns0;
		out->cur.ns_end = ns1;
		out->cur.uf = uf_target & TRC_UF_MASK;
		h->total++;
	}
	h->prev.pkt = pkt;
	h->prev.ns = ns0;
	h->prev.ns_end = ns1;
	h->prev.uf = uf_target & TRC_UF_MASK;
	h->skipped = 0;
	h->have = true;
	return rise;
}
#endif /* ZFRELEASE_DIAG */
