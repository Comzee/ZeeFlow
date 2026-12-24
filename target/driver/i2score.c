// SPDX-License-Identifier: GPL-2.0-only
/*
 * i2score.c: the I2S back-end's kernel-free logic; i2score.h says what each function is and why.
 */
#include "i2score.h"

#define I2C_SLOT_STRIDE (I2C_CB_PER_SLOT * I2C_CB_BYTES)

void i2c_slot_cbs(const struct i2c_map *m, u32 j, u32 a, u32 off, struct i2c_cb cb[I2C_CB_PER_SLOT])
{
	u32 base = m->cb_bus + j * I2C_SLOT_STRIDE;
	u32 zero = m->buf_bus + m->zero_off;
	bool pad = a && a < I2C_SLOT_FRAMES;
	u32 i;

	for (i = 0; i < I2C_CB_PER_SLOT; i++) {
		cb[i].stride = 0;
		cb[i].rsv[0] = 0;
		cb[i].rsv[1] = 0;
	}
	/* D: the slot's data, or its whole length of silence */
	cb[I2C_CB_D].ti = I2C_TI_AUDIO(m->dreq);
	cb[I2C_CB_D].src = a ? m->buf_bus + off : zero;
	cb[I2C_CB_D].dst = m->fifo_bus;
	cb[I2C_CB_D].len = a ? a * I2C_FRAME_BYTES : I2C_SLOT_BYTES;
	cb[I2C_CB_D].next = base + (pad ? I2C_CB_Z : I2C_CB_X) * I2C_CB_BYTES;
	/* Z: the rest of a short slot from the silence area */
	cb[I2C_CB_Z].ti = I2C_TI_AUDIO(m->dreq);
	cb[I2C_CB_Z].src = zero;
	cb[I2C_CB_Z].dst = m->fifo_bus;
	cb[I2C_CB_Z].len = pad ? (I2C_SLOT_FRAMES - a) * I2C_FRAME_BYTES : I2C_SLOT_BYTES;
	cb[I2C_CB_Z].next = base + I2C_CB_X * I2C_CB_BYTES;
	/* X: D's source becomes the silence area once the slot has played; then the next slot */
	cb[I2C_CB_X].ti = I2C_TI_CLEAR;
	cb[I2C_CB_X].src = m->konst_bus;
	cb[I2C_CB_X].dst = base + 4; /* D's word 1, its source address */
	cb[I2C_CB_X].len = 4;
	cb[I2C_CB_X].next = m->cb_bus + ((j + 1) % m->nslots) * I2C_SLOT_STRIDE;
}

int i2c_locate(const struct i2c_map *m, u32 conblk, u32 *slot, u32 *cb)
{
	u32 d, k;

	if (conblk < m->cb_bus)
		return -1;
	d = conblk - m->cb_bus;
	if (d % I2C_CB_BYTES)
		return -1;
	k = d / I2C_CB_BYTES;
	if (k >= m->nslots * I2C_CB_PER_SLOT)
		return -1;
	*slot = k / I2C_CB_PER_SLOT;
	*cb = k % I2C_CB_PER_SLOT;
	return 0;
}

static u32 i2c_ceil_slots(u64 us, u32 rate)
{
	u64 den = 1000000ull * I2C_SLOT_FRAMES;

	return (u32)((us * rate + den - 1) / den);
}

int i2c_cfg_init(struct i2c_cfg *c, u32 rate, u32 nslots, u32 period_us, u32 queue_us, u32 min_ahead_us)
{
	if (!rate || nslots < 8 || !period_us)
		return -1;
	c->rate = rate;
	c->nslots = nslots;
	c->margin_slots = i2c_ceil_slots(I2C_MARGIN_US, rate) + 1;
	c->target_slots = i2c_ceil_slots(queue_us, rate);
	c->min_slots = i2c_ceil_slots(min_ahead_us, rate);
	c->period_frames = (u32)((u64)rate * period_us / 1000000);
	if (c->min_slots <= c->margin_slots || c->target_slots < c->min_slots ||
	    (u64)c->target_slots + c->margin_slots + 2 > nslots / 2)
		return -1;
	return 0;
}

void i2c_stream_init(struct i2c_stream *st, const struct trc_geom *g, const struct i2c_cfg *c, struct i2c_slot *slot)
{
	u32 i;

	st->g = *g;
	st->c = *c;
	st->slot = slot;
	for (i = 0; i < c->nslots; i++) {
		slot[i].seq = I2C_NONE;
		slot[i].f = 0;
		slot[i].a = 0;
		slot[i].off = 0;
	}
	st->started = false;
	st->have_last = false;
	st->g_h = 0;
	st->rp = 0;
	st->queued = 0;
	st->rd = 0;
	st->last_g = 0;
	st->underrun_events = st->underrun_frames = st->queue_empty = st->gap_frames = 0;
	st->deferred = st->guard_copies = st->slots_written = 0;
}

u64 i2c_est_slots(u64 elapsed_ns, u32 rate)
{
	if (elapsed_ns > 1000000000000ull) /* 1000 s: far past any lap; keeps the product inside 64 bits */
		elapsed_ns = 1000000000000ull;
	return elapsed_ns * rate / (1000000000ull * I2C_SLOT_FRAMES);
}

u64 i2c_track(u64 g_prev, u32 j, u32 nslots, u64 est)
{
	u64 d = (j + nslots - (u32)(g_prev % nslots)) % nslots;
	u64 g = g_prev + d;

	if (est > d + nslots / 2)
		g += (est - d + nslots / 2) / nslots * nslots;
	return g;
}

u32 i2c_slot_read(const struct i2c_stream *st, const struct i2c_map *m, u64 gnow, u32 cb, u32 src)
{
	const struct i2c_slot *s = &st->slot[gnow % st->c.nslots];
	u32 s0;

	if (s->seq != gnow || !s->a)
		return 0;
	if (cb != I2C_CB_D)
		return s->a;
	s0 = m->buf_bus + s->off;
	if (src < s0 || src - s0 > s->a * I2C_FRAME_BYTES)
		return 0;
	return (src - s0) / I2C_FRAME_BYTES;
}

u64 i2c_advance(struct i2c_stream *st, u64 gnow, u32 read)
{
	const struct i2c_slot *s;

	if (!st->started)
		return st->rd;
	if (gnow >= st->g_h) { /* past the horizon: every slot written has played */
		st->rd = st->queued;
		if (st->rp < gnow)
			st->rp = gnow;
		return st->rd;
	}
	while (st->rp < gnow) {
		s = &st->slot[st->rp % st->c.nslots];
		if (s->seq == st->rp && s->a && s->f + s->a > st->rd)
			st->rd = s->f + s->a;
		st->rp++;
	}
	s = &st->slot[gnow % st->c.nslots];
	if (s->seq == gnow && read && s->f + read > st->rd)
		st->rd = s->f + (read > s->a ? s->a : read);
	return st->rd;
}

void i2c_refill(struct i2c_stream *st, u64 gnow, u64 wr_eff, bool drain, i2c_emit_fn emit, void *ctx, struct i2c_out *o)
{
	const struct i2c_cfg *c = &st->c;
	u64 g, avail;
	u32 a, off, end, guard;
	struct i2c_slot *s;

	o->written = 0;
	o->first_g = 0;
	o->gap = o->underrun = o->deferred = o->done = false;
	if (!st->started) {
		st->started = true;
		st->g_h = gnow + c->margin_slots;
		st->rp = st->g_h;
	} else if (st->g_h < gnow + c->margin_slots) {
		if (!drain || st->queued < wr_eff) {
			o->gap = true;
			st->queue_empty++;
			st->gap_frames += (gnow + c->margin_slots - st->g_h) * I2C_SLOT_FRAMES;
		}
		st->g_h = gnow + c->margin_slots;
	}
	for (g = st->g_h; g < gnow + c->target_slots; g++) {
		avail = wr_eff > st->queued ? wr_eff - st->queued : 0;
		if (avail >= I2C_SLOT_FRAMES) {
			a = I2C_SLOT_FRAMES;
		} else if (drain) {
			if (!avail)
				break;
			a = (u32)avail; /* the drain's last frames; the rest of the slot is silence, not an underrun */
		} else if (g >= gnow + c->min_slots) {
			o->deferred = true; /* the timeline still reaches the next refill: wait for the frames */
			break;
		} else {
			a = (u32)avail; /* the producer is late: what there is, then silence */
			o->underrun = true;
			st->underrun_frames += I2C_SLOT_FRAMES - a;
		}
		off = trc_frame_off(&st->g, st->queued);
		end = off + a * I2C_FRAME_BYTES;
		guard = end > st->g.guard_off ? end - st->g.guard_off : 0;
		emit(ctx, (u32)(g % c->nslots), a, off, guard);
		if (guard)
			st->guard_copies++;
		s = &st->slot[g % c->nslots];
		s->seq = g;
		s->f = st->queued;
		s->a = a;
		s->off = off;
		if (a) {
			st->last_g = g;
			st->have_last = true;
		}
		if (!o->written)
			o->first_g = g;
		o->written++;
		st->slots_written++;
		st->queued += a;
	}
	st->g_h = g;
	if (drain && st->queued >= wr_eff)
		o->done = true;
	if (o->underrun)
		st->underrun_events++;
	if (o->deferred)
		st->deferred++;
}

bool i2c_drained(const struct i2c_stream *st, u64 gnow, u64 w)
{
	return st->queued >= w && st->rd >= w && (!st->have_last || gnow >= st->last_g + 2);
}

void i2c_obs_init(struct i2c_obs *o, u64 t_ns)
{
	o->g = 0;
	o->t_ns = t_ns;
	o->cb = I2C_CB_D;
	o->src = 0;
}

int i2c_observe(struct i2c_stream *st, const struct i2c_map *m, struct i2c_obs *o, u32 conblk, u32 src, u64 now_ns, bool check_stall,
		u64 *gnow)
{
	u32 slot, cb;
	u64 g;

	if (i2c_locate(m, conblk, &slot, &cb))
		return -1;
	g = i2c_track(o->g, slot, st->c.nslots, i2c_est_slots(now_ns > o->t_ns ? now_ns - o->t_ns : 0, st->c.rate));
	if (check_stall && g == o->g && cb == o->cb && src == o->src)
		return -2;
	o->g = g;
	o->t_ns = now_ns;
	o->cb = cb;
	o->src = src;
	i2c_advance(st, g, i2c_slot_read(st, m, g, cb, src));
	*gnow = g;
	return 0;
}

void i2c_park(struct i2c_cb *cbs, const struct i2c_map *m, u32 from)
{
	u32 i, j, z = m->buf_bus + m->zero_off;

	for (i = 0; i < m->nslots; i++) {
		j = (from + i) % m->nslots;
		*(volatile u32 *)&cbs[j * I2C_CB_PER_SLOT + I2C_CB_D].src = z;
	}
}

u64 i2c_park_end(const struct i2c_map *m, u64 g_a, u32 slot_b, u32 cb_b, u32 src_b)
{
	u32 z = m->buf_bus + m->zero_off;

	if (slot_b == (u32)((g_a + 1) % m->nslots) && cb_b == I2C_CB_D && !(src_b >= z && src_b <= z + I2C_SLOT_BYTES))
		return g_a + 1; /* the next slot's D reads the ring: loaded before its store, its frames play */
	return g_a; /* still in g_a, or past it where the next slot's D may have read either: not counted */
}

bool i2c_park_rd(struct i2c_stream *st, u64 g_end)
{
	u64 rd = st->rd;

	i2c_advance(st, g_end + 1, 0);
	return st->rd != rd;
}

int i2c_life_stop_way(const struct i2c_life *L, bool idle_clocks, bool closing, bool failed, bool look_ok)
{
	return idle_clocks && !closing && !failed && look_ok && L->clk_on && L->dma_on ? I2C_STOP_PARK : I2C_STOP_OFF;
}

void i2c_life_stopped(struct i2c_life *L)
{
	L->thread = false;
}

int i2c_park_check(bool moved, bool active, bool dma_err, bool txerr, u64 *fifo_errors)
{
	if (txerr) /* the FIFO ran empty after the last refill: counted as the refill counts it, whatever else failed */
		(*fifo_errors)++;
	if (!moved)
		return I2C_PARK_STUCK;
	if (!active || dma_err)
		return I2C_PARK_DMA;
	if (txerr)
		return I2C_PARK_FIFO;
	return I2C_PARK_OK;
}

const char *i2c_park_name(int why)
{
	static const char *const n[I2C_PARK_N] = { "ok", "stuck", "dma", "fifo" };

	return why >= 0 && why < I2C_PARK_N ? n[why] : "?";
}

void i2c_life_park_done(struct i2c_life *L, int why, u32 rate, u32 zero_off)
{
	if (why != I2C_PARK_OK) {
		L->park_failures++;
		L->last_park_fail = why;
		return;
	}
	L->idle.on = true;
	L->idle.rate = rate;
	L->idle.zero_off = zero_off;
	L->idle_parks++;
}

u32 i2c_life_off(struct i2c_life *L)
{
	u32 d = L->clk_on && L->restore ? L->div_fw : 0;

	L->idle.on = false;
	L->thread = false;
	L->dma_on = false;
	L->clk_on = false;
	L->restore = false;
	return d;
}

bool i2c_life_start(struct i2c_life *L, int join_why)
{
	if (L->idle.on && join_why == I2C_JOIN_OK) {
		L->idle.on = false;
		L->thread = true;
		L->starts_joined++;
		return true;
	}
	if (L->idle.on) {
		L->starts_restarted++;
		L->last_restart = join_why;
	}
	return false;
}

void i2c_life_cold(struct i2c_life *L, bool restore, u32 div_fw)
{
	L->clk_on = true;
	L->dma_on = true;
	L->thread = true;
	L->restore = restore;
	L->div_fw = div_fw;
	L->starts_cold++;
}

void i2c_life_refill(struct i2c_life *L)
{
	if (L->idle.on)
		L->idle_refills++;
}

void i2c_obs_join(struct i2c_obs *o, u32 slot, u32 cb, u32 src, u64 t_ns)
{
	o->g = slot;
	o->t_ns = t_ns;
	o->cb = cb;
	o->src = src;
}

int i2c_join_check(const struct i2c_idle *p, const struct i2c_map *m, u32 rate, u32 zero_off, const struct i2c_join_look *l)
{
	u32 s1, c1, s2, c2;

	if (!p->on)
		return I2C_JOIN_COLD;
	if (rate != p->rate)
		return I2C_JOIN_RATE;
	if (zero_off != p->zero_off || zero_off != m->zero_off)
		return I2C_JOIN_GEOM;
	/* the DMA running, no error, in our ring at both looks, and moved between them (a stalled DMA would starve the FIFO) */
	if (!l->active || l->dma_err || i2c_locate(m, l->conblk1, &s1, &c1) || i2c_locate(m, l->conblk2, &s2, &c2) ||
	    (l->conblk1 == l->conblk2 && l->src1 == l->src2))
		return I2C_JOIN_DMA;
	if (l->txerr) /* the FIFO ran dry while parked: the wire had a gap */
		return I2C_JOIN_FIFO;
	if (!l->div_ok)
		return I2C_JOIN_CLOCK;
	return I2C_JOIN_OK;
}

const char *i2c_join_name(int why)
{
	static const char *const n[I2C_JOIN_N] = { "ok", "cold", "rate", "geometry", "dma", "fifo", "clock" };

	return why >= 0 && why < I2C_JOIN_N ? n[why] : "?";
}

bool i2c_raced(const struct i2c_map *m, const struct i2c_obs *o, u32 conblk, u64 now_ns, u64 first_g, u32 rate)
{
	u32 slot, cb;
	u64 g;

	if (i2c_locate(m, conblk, &slot, &cb))
		return true;
	g = i2c_track(o->g, slot, m->nslots, i2c_est_slots(now_ns > o->t_ns ? now_ns - o->t_ns : 0, rate));
	return g >= first_g;
}

/* ---------- the PCM clock ---------- */

#define I2C_CM_FRAC 12

u32 i2c_cm_div(u64 parent_hz, u64 want_hz)
{
	u64 d;

	if (!want_hz)
		return 4095u << I2C_CM_FRAC;
	d = (parent_hz << I2C_CM_FRAC) / want_hz;
	if (d < (2u << I2C_CM_FRAC))
		d = 2u << I2C_CM_FRAC;
	if (d > (4095u << I2C_CM_FRAC))
		d = 4095u << I2C_CM_FRAC;
	return (u32)d;
}

u64 i2c_cm_mhz(u64 parent_hz, u32 div)
{
	return div ? (parent_hz << I2C_CM_FRAC) * 1000 / div : 0;
}

s64 i2c_cm_err_ppb(u64 parent_hz, u32 div, u64 want_hz)
{
	s64 diff = (s64)(parent_hz << I2C_CM_FRAC) - (s64)(want_hz * div);
	s64 lim = 9000000000ll; /* |diff| x 10^9 stays inside 64 bits */

	if (!div || !want_hz)
		return 0;
	if (diff > lim)
		diff = lim;
	if (diff < -lim)
		diff = -lim;
	return diff * 1000000000ll / (s64)(want_hz * div);
}

static u64 i2c_cm_hz(u64 parent_hz, u32 div)
{
	return div ? (parent_hz << I2C_CM_FRAC) / div : 0;
}

u64 i2c_cm_metric(u64 parent_hz, u64 want_hz)
{
	u32 div = i2c_cm_div(parent_hz, want_hz), idiv;
	u64 avg = i2c_cm_hz(parent_hz, div), high, low, dev;

	if (!(div & ((1u << I2C_CM_FRAC) - 1)))
		return avg;
	idiv = div & ~((1u << I2C_CM_FRAC) - 1);
	high = i2c_cm_hz(parent_hz, idiv);
	low = i2c_cm_hz(parent_hz, idiv + (1u << I2C_CM_FRAC));
	dev = avg - low > high - avg ? avg - low : high - avg;
	return avg - dev;
}

static u64 i2c_absdiff(u64 a, u64 b)
{
	return a > b ? a - b : b - a;
}

u32 i2c_cm_pick(const u64 *parent_hz, u32 n, u64 want_hz)
{
	u64 best_rate = 0, m;
	u32 i, best = 0;

	for (i = 0; i < n; i++) {
		m = i2c_cm_metric(parent_hz[i], want_hz);
		if (i2c_absdiff(want_hz, m) < i2c_absdiff(want_hz, best_rate)) {
			best = i;
			best_rate = m;
		}
	}
	return best;
}

u32 i2c_fb_q16(u64 parent_hz, u32 div)
{
	/* frames per 125 us in 16.16 = (parent x 4096 / div) / 64 / 8000 x 65536 = parent x 65536 / (div x 125) */
	return div ? (u32)(parent_hz * 65536ull / ((u64)div * 125)) : 0;
}

int i2c_rate_check(u32 rate, u64 offered_hz, u32 max_rate, u32 max_err_ppb, s64 *err_ppb)
{
	u64 want = (u64)rate * 64, d;

	*err_ppb = 0;
	if (!rate || rate > max_rate)
		return I2C_RATE_ABOVE_MAX;
	if (!offered_hz)
		return I2C_RATE_CLOCK;
	d = i2c_absdiff(offered_hz, want);
	*err_ppb = (s64)(d * 1000000000ull / want);
	if (offered_hz < want)
		*err_ppb = -*err_ppb;
	/* within the tolerance, the driver's rounding down to the hertz allowed on top */
	if (d * 1000000000ull > (u64)max_err_ppb * want + 1000000000ull)
		return I2C_RATE_CLOCK;
	return I2C_RATE_OK;
}
