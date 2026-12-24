#!/bin/bash
# SPDX-License-Identifier: MIT
# The tests of the timed-release module's logic, on any PC: no kernel, no DAC, no board.
#   test.sh [--no-plants]   (--no-plants: the tests alone, under a minute; the whole run takes several)
#   JOBS=N test.sh     N planted errors at a time (default 2); their lines come out in the script's order whatever N is
#                      build test_trcore.c with trcore.c (gcc, -Werror, ASan and UBSan) and run it; then every planted error
#                      below, each one changed text in a copy of trcore.c, which the tests must FAIL (a plant that does not
#                      apply, does not build or passes fails this script). The same for the I2S back-end's logic:
#                      test_i2score.c with i2score.c, then its planted errors in a copy of i2score.c; and the exact bit clock:
#                      test_i2sclk.c with i2sclk.c, then its planted errors in a copy of i2sclk.c.
#                      Prints `TIMEDRELEASE tests=PASS plants=<caught>/<n>` (both back-ends' plants together).
# Also builds tools/trplay.c for the host (a compile check of the contract from user space).
# Needs gcc (with its sanitizer runtimes) and python3. Writes only under a scratch directory it removes.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mod=$(cd "$here/.." && pwd)
plants=1
case ${1:-} in "") ;; --no-plants) plants=0 ;; *) echo "usage: [JOBS=N] test.sh [--no-plants]" >&2; exit 2 ;; esac
jobs_max=${JOBS:-2}
[[ $jobs_max =~ ^[1-9][0-9]*$ ]] || { echo "test.sh: JOBS must be a number from 1" >&2; exit 2; }
w=$(mktemp -d "${TMPDIR:-/tmp}/zfrelease-test.XXXXXX")
trap 'kill $(jobs -p) 2> /dev/null || true; rm -rf "$w"' EXIT
cflags=(-std=c11 -O2 -g -Wall -Wextra -Werror -pedantic -Wshadow -Wconversion -Wno-sign-conversion)
san=(-fsanitize=address,undefined -fno-sanitize-recover=all)

# the kernel's own build of trcore.c uses no other flags that matter here; -Wconversion is extra care for the host build
# both builds of the logic: the production one (no ZFRELEASE_DIAG: no frame-slip sampler, no transfer-log or submit-time record fields) and
# the diagnosis one (-DZFRELEASE_DIAG: all of it, with its tests); the planted errors below are built as the diagnosis one, which holds every line
for diag in "" "-DZFRELEASE_DIAG"; do
    gcc "${cflags[@]}" "${san[@]}" $diag -I "$mod" -o "$w/test$diag" "$here/test_trcore.c" "$mod/trcore.c"
    "$w/test$diag" > "$w/test$diag.log" 2>&1 || { cat "$w/test$diag.log"; echo "test.sh: the tests FAILED (${diag:-production build})" >&2; exit 1; }
    echo "== ${diag:-production build}"
    grep '^ok   sim\|^TRCORE' "$w/test$diag.log"
    grep -q '^TRCORE checks=[0-9]* failures=0$' "$w/test$diag.log" || { echo "test.sh: no summary line from the tests (${diag:-production build})" >&2; exit 1; }
done
# the production object holds none of the diagnostic functions
gcc "${cflags[@]}" -I "$mod" -c -o "$w/trcore-prod.o" "$mod/trcore.c"
if nm "$w/trcore-prod.o" | grep -E ' T (trc_dwc_sample|trc_map_addr|trc_uf_target|trc_slip_[a-z_]*)$'; then
    echo "test.sh: the production trcore.o holds a diagnostic function" >&2; exit 1
fi
echo "production trcore.o: no sampler, no slip count"

# the I2S back-end's logic: its unit tests and the simulated stream against the DMA model
gcc "${cflags[@]}" "${san[@]}" -I "$mod" -o "$w/test-i2s" "$here/test_i2score.c" "$mod/i2score.c" "$mod/trcore.c"
"$w/test-i2s" > "$w/test-i2s.log" 2>&1 || { cat "$w/test-i2s.log"; echo "test.sh: the I2S back-end's tests FAILED" >&2; exit 1; }
echo "== the I2S back-end (i2score.c)"
grep '^ok   sim\|^ok   park\|^ok   life\|^clock\|^I2SCORE' "$w/test-i2s.log"
grep -q '^I2SCORE checks=[0-9]* failures=0$' "$w/test-i2s.log" || { echo "test.sh: no summary line from the I2S tests" >&2; exit 1; }

# the exact bit clock: its unit tests (the parent from the board's PLLD registers, the dividers of the ten rates against
# R in 128 bits and the clock driver's choice, an hour of steering at each rate and parent, the timeline), then its planted errors
gcc "${cflags[@]}" "${san[@]}" -I "$mod" -o "$w/test-i2k" "$here/test_i2sclk.c" "$mod/i2sclk.c" "$mod/i2score.c" "$mod/trcore.c"
"$w/test-i2k" > "$w/test-i2k.log" 2>&1 || { cat "$w/test-i2k.log"; echo "test.sh: the exact bit clock's tests FAILED" >&2; exit 1; }
echo "== the exact bit clock (i2sclk.c)"
grep '^steer plld_per\|^I2SCLK' "$w/test-i2k.log"
grep -q '^I2SCLK checks=[0-9]* failures=0$' "$w/test-i2k.log" || { echo "test.sh: no summary line from the exact clock's tests" >&2; exit 1; }

# trplay (the test producer) compiles against the contract's header from user space, as the receiver does
gcc -std=c11 -O2 -Wall -Wextra -Werror -pedantic -I "$mod/include" -o "$w/trplay" "$mod/tools/trplay.c" -lm
echo "trplay: builds against include/zfrelease.h"

if [ "$plants" = 0 ]; then echo "TIMEDRELEASE tests=PASS plants=NOT RUN"; exit 0; fi

# The planted errors do not depend on each other. Each runs as a background job in its own directory ($w/p<number>), with its own output
# file; only a job that saw its error caught makes the file p<number>/caught, so a job that dies for any reason counts as not caught.
n=0; shown=0; caught=0; bad=0
start() { # function, then the plant's arguments
    n=$((n + 1))
    while [ "$(jobs -rp | wc -l)" -ge "$jobs_max" ]; do wait -n || true; done
    mkdir "$w/p$n"
    { d=$w/p$n; "$@" > "$d/out" 2>&1; touch "$d/done"; } &
    show
}
show() { # the lines of the finished plants, in order, up to the first that still runs; "all": every one, after the last job ended
    local d
    while [ "$shown" -lt "$n" ]; do
        d=$w/p$((shown + 1))
        [ -e "$d/done" ] || [ "${1:-}" = all ] || return 0
        shown=$((shown + 1))
        cat "$d/out"
        if [ -e "$d/caught" ]; then caught=$((caught + 1)); else bad=1; fi
        [ -e "$d/done" ] || echo "PLANT number $shown: its job died"
        rm -rf "$d"
    done
}
plant() { start plant_usb "$@"; }
plant_i2s() { start plant_i2s_run "$@"; }
plant_i2k() { start plant_i2k_run "$@"; }

plant_usb() { # name 'old text' 'new text': one change to a copy of trcore.c; the tests must fail on it
    local name=$1 old=$2 new=$3 rc
    cp "$mod/trcore.c" "$mod/trcore.h" "$d/"
    if ! OLD="$old" NEW="$new" python3 -I -c 'import os,sys
p=sys.argv[1]; s=open(p).read(); o=os.environ["OLD"]; n=os.environ["NEW"]
if s.count(o) != 1: sys.exit("the plant text is in trcore.c %d times" % s.count(o))
open(p,"w").write(s.replace(o,n))' "$d/trcore.c"; then echo "PLANT $name: could not apply"; return; fi
    # a compiler that crashes (an ICE, "Segmentation fault" in a GIMPLE pass: seen once, on a plant that built
    # before and after) says nothing about the plant: it is built again, twice at most, and says so
    try=0
    while ! gcc "${cflags[@]}" -DZFRELEASE_DIAG -I "$d" -o "$d/test" "$here/test_trcore.c" "$d/trcore.c" 2> "$d/build.log"; do
        if grep -q 'internal compiler error' "$d/build.log" && [ "$try" -lt 2 ]; then
            try=$((try + 1)); echo "PLANT $name: the compiler crashed (try $try): building again"; continue
        fi
        echo "PLANT $name: does not build: $(head -3 "$d/build.log")"; return
    done
    rc=0; timeout 120 "$d/test" > "$d/log" 2>&1 || rc=$?
    if [ "$rc" = 1 ] && grep -q '^FAIL' "$d/log"; then
        touch "$d/caught"; echo "PLANT $name: caught: $(grep -m1 '^FAIL' "$d/log")"
    else
        echo "PLANT $name: NOT CAUGHT (exit $rc)"
    fi
}

plant nominal-divisor     '<< 16) / TRC_UF_PER_SEC);'              '<< 16) / 8001u);'
plant fb-edge-low         '(u64)v + d >= nominal'                  '(u64)v + d > nominal'
plant fb-edge-high        '(u64)v <= (u64)nominal + d'             '(u64)v < (u64)nominal + d'
plant need-max-rounding   '((u64)npk * fbmax + (TRC_Q16 - 1)) >> 16' '((u64)npk * fbmax) >> 16'
plant geom-ring-no-page   'g->ring_bytes = (alloc_bytes - page_bytes - ring_off) / frame_bytes * frame_bytes;' 'g->ring_bytes = (alloc_bytes - ring_off) / frame_bytes * frame_bytes;'
plant geom-zero-at-0      'g->zero_off = alloc_bytes - pkt;'       'g->zero_off = 0;'
plant geom-span-unchecked '(u64)trc_ring_frames(g) < 2 * span_frames' '(u64)trc_ring_frames(g) < span_frames'
plant frame-off-modulo    'return g->ring_off + (u32)(f % trc_ring_frames(g)) * g->frame_bytes;' 'return g->ring_off + (u32)(f % (trc_ring_frames(g) - 1)) * g->frame_bytes;'
plant sched-fraction      'a = (u32)(x & 0xffffu);'                'a = (u32)(x & 0x7fffu);'
plant sched-no-carry      'u32 a = *acc, i;'                       'u32 a = 0, i;'
plant sched-cap           'k = max_frames;'                        'k = max_frames - 1;'
plant wr-past-ring        'return rd + ring_frames;'               'return wr;'
plant wr-below-queued     'if (wr < queued) {'                     'if (wr < rd) {'
plant start-or            'return have_fb && wr >= start_frames && now_ns >= start_at_ns;' 'return have_fb && (wr >= start_frames || now_ns >= start_at_ns);'
plant start-no-feedback   'return have_fb && wr >= start_frames' 'return (have_fb || !have_fb) && wr >= start_frames'
plant decide-underrun-le  'return in_flight < min_inflight ? TRC_UNDERRUN : TRC_DEFER;' 'return in_flight <= min_inflight ? TRC_UNDERRUN : TRC_DEFER;'
plant decide-never-defer  'return in_flight < min_inflight ? TRC_UNDERRUN : TRC_DEFER;' 'return in_flight < min_inflight + 100 ? TRC_UNDERRUN : TRC_DEFER;'
plant drain-ends-short    '		if (left == 0) { /* the ring ran out' '		if (left == 0 && p->act == TRC_DRAIN)
			break;
		if (left == 0) { /* the ring ran out'
plant drain-is-underrun   'if (p->act == TRC_UNDERRUN) {'          'if (p->act == TRC_UNDERRUN || p->act == TRC_DRAIN) {'
plant silence-from-ring   'pk[i].offset = g->zero_off;'            'pk[i].offset = trc_frame_off(g, f);'
plant cut-whole-packet    'u32 m = left < k ? (u32)left : k;'      'u32 m = k;'
plant guard-one-short     'p->guard_len = off + pk[i].length - g->guard_off;' 'p->guard_len = off + pk[i].length - g->guard_off - g->frame_bytes;'
plant guard-never         'if (off + pk[i].length > g->guard_off)' 'if (off + pk[i].length > g->alloc_bytes)'
plant commit-need         'st->queued += p->real_frames;'          'st->queued += p->need;'
plant commit-no-acc       'st->acc = p->acc_after;'                ';'
plant underrun-uncounted  'st->underrun_frames += p->short_frames;' ';'
plant refill-inflight     'trc_build(st, wr_eff, in_flight + sent, drain, fb, n, pk, &p);' 'trc_build(st, wr_eff, in_flight, drain, fb, n, pk, &p);'
plant refill-one-slot     'while (sent < nfree) {'                 'while (sent < nfree && sent < 1) {'
# the altsettings read at bind, dwc_otg's layout (the lead areas, the first packet at the URB's base), the sample of the
# armed packet and the slip count
plant dword-mask          'if (pk[i].offset & 3u)'                 'if (pk[i].offset & 8u)'
plant parse-dsd-as-pcm    'a->pcm = p[5] == TRC_FORMAT_TYPE_I && (p[6] & 1u);' 'a->pcm = p[5] == TRC_FORMAT_TYPE_I;'
plant pick-fewest-bits    'x->bits > a[best].bits'                 'x->bits < a[best].bits'
plant pick-bits-unbounded 'x->bits > 8 * subslot'                  'x->bits > 99'
plant pick-every-other-uf 'x->dinterval != 1'                      'x->dinterval > 2'
plant pick-only-ignored   '(only_num && x->num != only_num) ||'    '(only_num && x->num > only_num + 5) ||'
plant geom-ring-off-lost  'g->ring_off = ring_off;'                'g->ring_off = 0;'
plant geom-ring-off-any   'ring_off % page_bytes ||'               ''
plant layout-first-offset 'out[0].offset = 0;'                     'out[0].offset = pk[0].offset - lead_off;'
plant layout-copy-wrong   '*copy_from = pk[0].offset;'             '*copy_from = pk[1].offset;'
plant layout-overlap      'if (pk[i].offset < lead_off + pk[0].length)' 'if (pk[i].offset < lead_off)'
plant map-silence-counts  'if (q->offset == zero_off)'             'if (q->offset == zero_off && 0)'
plant map-end-inclusive   'addr - q->offset >= q->length'          'addr - q->offset > q->length'
plant map-first-wins      'if (found && x[k].pkt_base + j != p)'   'if (found && x[k].pkt_base + j != p && 0)'
plant target-parity       '(f & 1u) == (oddfrm & 1u) ? f & TRC_UF_MASK : (f + 1) & TRC_UF_MASK' '(f & 1u) == (oddfrm & 1u) ? (f + 1) & TRC_UF_MASK : f & TRC_UF_MASK'
plant sample-chen-ignored 'if (!(h >> 31) || !((ch[c].hctsiz >> 19) & 0x3ffu))' 'if (!((ch[c].hctsiz >> 19) & 0x3ffu))'
plant sample-pktcnt-ignored 'if (!(h >> 31) || !((ch[c].hctsiz >> 19) & 0x3ffu))' 'if (!(h >> 31))'
plant sample-dir-ignored  '((h >> 15) & 1u) ||'                    ''
plant sample-two-armed    'if (armed >= 0)
			return -1;'                                                     ''
plant sample-reads-unchecked 'if (ch[c].hcchar != ch2[c].hcchar || ch[c].hctsiz != ch2[c].hctsiz || ch[c].hcdma != ch2[c].hcdma)' 'if (ch[c].hctsiz != ch2[c].hctsiz || ch[c].hcdma != ch2[c].hcdma)'
plant gate-cancel-frees     'if (g->dwc && cancel) {
		g->cancelled = true;
		return TRC_SLOT_QUAR;'                                          'if (g->dwc && cancel) {
		g->cancelled = true;
		return fb ? TRC_SLOT_DONE : TRC_SLOT_FREE;'
plant gate-claim-after-cancel 'if (g->dwc && g->cancelled)' 'if (g->dwc && g->cancelled && 0)'
plant gate-claim-quarantined 'return st == TRC_SLOT_FREE || (fb && st == TRC_SLOT_DONE);' 'return st == TRC_SLOT_FREE || st == TRC_SLOT_QUAR || (fb && st == TRC_SLOT_DONE);'
plant gate-waits-quarantined 'return st == TRC_SLOT_OUT;'             'return st == TRC_SLOT_OUT || st == TRC_SLOT_QUAR;'
plant gate-xhci-quarantines 'if (g->dwc && cancel) {'                  'if (cancel) {'
plant leak-cancel-ignored 'return dwc && (cancelled || busy);'    'return dwc && ((cancelled && 0) || busy);'
plant leak-busy-ignored   'return dwc && (cancelled || busy);'    'return dwc && (cancelled || (busy && 0));'
plant leak-on-xhci        'return dwc && (cancelled || busy);'    'return (dwc || 1) && (cancelled || busy);'
plant leak-not-counted    'l->bytes += bytes;'                     'l->bytes = bytes;'
plant slip-no-wrap        's->uf += (uf_target - s->uf_raw) & TRC_UF_MASK;' 's->uf += (uf_target - s->uf_raw);'
plant slip-gap-ignored    'if (s->on && now_ns - s->last_ns > TRC_SLIP_MAX_GAP_NS)' 'if (s->on && now_ns - s->last_ns > 100 * TRC_SLIP_MAX_GAP_NS)'
plant slip-back-counted   'if (d < s->d_first) {'                  'if (d < s->d_first - 10) {'
plant slip-max-not-kept   's->d_max = d;'                          ';'
plant slip-reset-ignored  'void trc_slip_reset(struct trc_slip *s)
{
	s->on = false;'                                                         'void trc_slip_reset(struct trc_slip *s)
{
	s->on = s->on;'

# the failed packets' records
plant err-comm-class      'case -ECOMM:
		return TRC_PE_COMM;'                                           'case -ENOSR:
		return TRC_PE_COMM;'
plant err-proto-class     'case -EPROTO:
		return TRC_PE_PROTO;'                                         'case -ETIME:
		return TRC_PE_PROTO;'
plant err-overflow-class  'case -EOVERFLOW:
		return TRC_PE_OVERFLOW;'                                   'case -ERANGE:
		return TRC_PE_OVERFLOW;'
plant err-other-class     'default:
		return TRC_PE_OTHER;'                                         'default:
		return TRC_PE_COMM;'
plant where-silence-edge  'if (off >= g->zero_off) {'               'if (off > g->zero_off) {'
plant where-lead-edge     'if (off < g->ring_off) {'                'if (off <= g->ring_off) {'
plant where-guard-edge    'if (off >= g->guard_off || off + len > g->guard_off)' 'if (off >= g->guard_off || off + len >= g->guard_off)'
plant where-guard-ignored 'if (off >= g->guard_off || off + len > g->guard_off)' 'if (off >= g->guard_off || off + 0 * len > g->guard_off)'
plant where-rel-absolute  '*rel = off - g->ring_off;'               '*rel = off;'
plant ring-first-zero     '*first = total - *count;'                '*first = 0;'
plant ring-count-uncapped '*count = total < cap ? (u32)total : cap;' '*count = total < cap ? (u32)total : cap + 1;'
plant rec-tag-ordinal     'return ((u64)gen << 32) | (ordinal + 1);' 'return ((u64)gen << 32) | ordinal;'
plant rec-tag-gen-lost    'return ((u64)gen << 32) | (ordinal + 1);' 'return ((u64)gen & 0) | (ordinal + 1);'
plant rec-ok-newer        'return rec_tag == trc_rec_tag(gen, ordinal);' 'return rec_tag >= trc_rec_tag(gen, ordinal);'
plant fill-pos-no-index   'r->pos = in->pkt0 + in->idx;'            'r->pos = in->pkt0;'
plant fill-seq            'r->seq = in->seq;'                       'r->seq = in->pkt0;'
plant fill-neighbours     'r->prev_len = in->prev_len;'             'r->prev_len = in->next_len;'
plant fill-actual         'r->actual = in->actual;'                 'r->actual = in->len;'
plant fill-errcount       'r->err_count = in->err_count;'           'r->err_count = in->npk;'
plant fill-status         'r->status = in->status;'                 'r->status = in->xstatus;'
plant fill-submit-times   'r->sub_ns = in->sub_ns;'                 'r->sub_ns = in->t_sub0;'
plant fill-where-len      'r->where = (u32)trc_where(g, in->off_abs, in->len, &rel);' 'r->where = (u32)trc_where(g, in->off_abs, 0, &rel);'
plant hist-needs-prev     'bool rise = added && h->have;'           'bool rise = added != 0;'
plant hist-prev-kept      'h->prev.pkt = pkt;'                      ';'
plant hist-prev-end-kept  'h->prev.ns_end = ns1;'                   ';'
plant hist-cur-end        'out->cur.ns_end = ns1;'                  'out->cur.ns_end = ns0;'
plant hist-skip-uncounted 'h->skipped++;'                           '(void)h;'
plant hist-skip-kept      'h->skipped = 0;
	h->have = true;'     'h->have = true;'
plant hist-skip-not-given 'out->skipped = h->skipped;'              ';'
plant hist-uf-masked      'out->cur.uf = uf_target & TRC_UF_MASK;'  'out->cur.uf = uf_target;'
plant hist-not-counted    'h->total++;'                             ';'
plant hist-reset-ignored  'void trc_slip_hist_reset(struct trc_slip_hist *h)
{
	h->have = false;'                                               'void trc_slip_hist_reset(struct trc_slip_hist *h)
{
	h->have = h->have;'

# what a completed feedback transfer counts and gives (a killed one's unrun tail, a failed one's at least one)
plant cancel-no-shutdown  '|| status == -ESHUTDOWN;'               ';'
plant cancel-no-reset     'status == -ECONNRESET ||'               ''
plant fbh-tail-any-status 'if (trc_cancel_status(urb_status)) /*' 'if (1) /*'
plant fbh-tail-on-failure 'if (trc_cancel_status(urb_status)) /*' 'if (urb_status) /*'
plant fbh-tail-no-status  'p[end - 1].status == -EXDEV && p[end - 1].actual == 0' 'p[end - 1].actual == 0'
plant fbh-tail-no-length  'p[end - 1].status == -EXDEV && p[end - 1].actual == 0' 'p[end - 1].status == -EXDEV'
plant fbh-tail-keeps-one  'while (end > 0 && p[end - 1].status'    'while (end > 1 && p[end - 1].status'
plant fbh-status-ignored  'if (p[i].status || p[i].actual < 3'     'if (p[i].actual < 3'
plant fbh-short-edge      'p[i].actual < 3 ||'                     'p[i].actual < 2 ||'
plant fbh-value-wide      '!trc_fb_valid(nominal, p[i].v, tol_ppm)' '!trc_fb_valid(nominal, p[i].v, 5 * tol_ppm)'
plant fbh-oldest-taken    'newest = (int)i;'                       'newest = newest < 0 ? (int)i : newest;'
plant fbh-failed-nothing  'err = 1; /* failed as a whole'         '(void)err; /* failed as a whole'
plant fbh-failed-replaces '&& !err)'                               ')'
plant fbh-cancel-fails    'urb_status && !trc_cancel_status(urb_status) && !err' 'urb_status && !err'

# the I2S back-end's planted errors, each one changed text in a copy of i2score.c that test_i2score.c must FAIL
plant_i2s_run() { # name 'old text' 'new text'
    local name=$1 old=$2 new=$3 rc
    cp "$mod/i2score.c" "$mod/i2score.h" "$mod/trcore.c" "$mod/trcore.h" "$d/"
    if ! OLD="$old" NEW="$new" python3 -I -c 'import os,sys
p=sys.argv[1]; s=open(p).read(); o=os.environ["OLD"]; n=os.environ["NEW"]
if s.count(o) != 1: sys.exit("the plant text is in i2score.c %d times" % s.count(o))
open(p,"w").write(s.replace(o,n))' "$d/i2score.c"; then echo "PLANT i2s $name: could not apply"; return; fi
    if ! gcc "${cflags[@]}" -I "$d" -o "$d/test" "$here/test_i2score.c" "$d/i2score.c" "$d/trcore.c" 2> "$d/build.log"; then
        echo "PLANT i2s $name: does not build: $(head -3 "$d/build.log")"; return
    fi
    rc=0; timeout 120 "$d/test" > "$d/log" 2>&1 || rc=$?
    if [ "$rc" = 1 ] && grep -q '^FAIL' "$d/log"; then
        touch "$d/caught"; echo "PLANT i2s $name: caught: $(grep -m1 '^FAIL' "$d/log")"
    else
        echo "PLANT i2s $name: NOT CAUGHT (exit $rc)"
    fi
}

# the control blocks
plant_i2s cb-pad-skipped      'cb[I2C_CB_D].next = base + (pad ? I2C_CB_Z : I2C_CB_X) * I2C_CB_BYTES;' 'cb[I2C_CB_D].next = base + I2C_CB_X * I2C_CB_BYTES;'
plant_i2s cb-data-len-half    'cb[I2C_CB_D].len = a ? a * I2C_FRAME_BYTES : I2C_SLOT_BYTES;' 'cb[I2C_CB_D].len = a ? a * 4 : I2C_SLOT_BYTES;'
plant_i2s cb-silence-from-ring 'cb[I2C_CB_D].src = a ? m->buf_bus + off : zero;' 'cb[I2C_CB_D].src = m->buf_bus + off;'
plant_i2s cb-pad-no-dreq      'cb[I2C_CB_Z].ti = I2C_TI_AUDIO(m->dreq);' 'cb[I2C_CB_Z].ti = I2C_TI_CLEAR;'
plant_i2s cb-pad-len          'cb[I2C_CB_Z].len = pad ? (I2C_SLOT_FRAMES - a) * I2C_FRAME_BYTES : I2C_SLOT_BYTES;' 'cb[I2C_CB_Z].len = pad ? (I2C_SLOT_FRAMES - a + 1) * I2C_FRAME_BYTES : I2C_SLOT_BYTES;'
plant_i2s cb-clear-wrong-word 'cb[I2C_CB_X].dst = base + 4;'         'cb[I2C_CB_X].dst = base + 8;'
plant_i2s cb-no-clear         'cb[I2C_CB_X].src = m->konst_bus;'     'cb[I2C_CB_X].src = base + 4;'
plant_i2s cb-ring-short       'cb[I2C_CB_X].next = m->cb_bus + ((j + 1) % m->nslots) * I2C_SLOT_STRIDE;' 'cb[I2C_CB_X].next = m->cb_bus + ((j + 1) % (m->nslots - 1)) * I2C_SLOT_STRIDE;'
plant_i2s locate-past-end     'if (k >= m->nslots * I2C_CB_PER_SLOT)' 'if (k > m->nslots * I2C_CB_PER_SLOT)'
plant_i2s locate-half-block   'if (d % I2C_CB_BYTES)'                'if (d % 16)'
# the slot counts
plant_i2s cfg-margin-no-slot  'c->margin_slots = i2c_ceil_slots(I2C_MARGIN_US, rate) + 1;' 'c->margin_slots = i2c_ceil_slots(I2C_MARGIN_US, rate);'
plant_i2s cfg-floor           'return (u32)((us * rate + den - 1) / den);' 'return (u32)((us * rate) / den);'
plant_i2s cfg-lap-whole       '(u64)c->target_slots + c->margin_slots + 2 > nslots / 2' '(u64)c->target_slots + c->margin_slots + 2 > nslots'
plant_i2s cfg-min-at-margin   'c->min_slots <= c->margin_slots'      'c->min_slots < c->margin_slots'
# where the DMA is, and rd
plant_i2s est-divisor         'return elapsed_ns * rate / (1000000000ull * I2C_SLOT_FRAMES);' 'return elapsed_ns * rate / (1000000000ull * 255);'
plant_i2s track-no-laps       'if (est > d + nslots / 2)'            'if (est > d + nslots * 100)'
plant_i2s read-pad-none       '	if (cb != I2C_CB_D)
		return s->a;'                                                         '	if (cb != I2C_CB_D)
		return 0;'
plant_i2s read-unbounded      'if (src < s0 || src - s0 > s->a * I2C_FRAME_BYTES)' 'if (src < s0)'
plant_i2s read-any-lap        'if (s->seq != gnow || !s->a)'         'if (!s->a)'
plant_i2s advance-horizon     '		st->rd = st->queued;
		if (st->rp < gnow)'                                                   '		if (st->rp < gnow)'
plant_i2s advance-whole-slots 'if (s->seq == gnow && read && s->f + read > st->rd)' 'if (0 && s->seq == gnow && read && s->f + read > st->rd)'
plant_i2s observe-stall-blind 'if (check_stall && g == o->g && cb == o->cb && src == o->src)' 'if (0 && check_stall)'
plant_i2s observe-forgets     '	o->g = g;
	o->t_ns = now_ns;'                                                    '	o->t_ns = now_ns;'
plant_i2s raced-at-first      'return g >= first_g;'                 'return g > first_g;'
# the refill
plant_i2s refill-at-the-dma   '		st->g_h = gnow + c->margin_slots;
		st->rp = st->g_h;'                                                    '		st->g_h = gnow;
		st->rp = st->g_h;'
plant_i2s gap-uncounted       '			st->queue_empty++;'      '			;'
plant_i2s gap-frames-lost     'st->gap_frames += (gnow + c->margin_slots - st->g_h) * I2C_SLOT_FRAMES;' 'st->gap_frames += 0;'
plant_i2s gap-not-moved       '		st->g_h = gnow + c->margin_slots;
	}
	for'                                                                  '		st->g_h = st->g_h;
	}
	for'
plant_i2s gap-in-drain        'if (!drain || st->queued < wr_eff) {' 'if (1) {'
plant_i2s defer-at-target     '} else if (g >= gnow + c->min_slots) {' '} else if (g >= gnow + c->target_slots) {'
plant_i2s underrun-uncounted  'st->underrun_frames += I2C_SLOT_FRAMES - a;' ';'
plant_i2s drain-is-underrun   'a = (u32)avail; /* the drain'"'"'s last frames' 'st->underrun_frames += 1; a = (u32)avail; /* the drain'"'"'s last frames'
plant_i2s guard-one-short     'guard = end > st->g.guard_off ? end - st->g.guard_off : 0;' 'guard = end > st->g.guard_off ? end - st->g.guard_off - 8 : 0;'
plant_i2s guard-never         'guard = end > st->g.guard_off ?'      'guard = end > st->g.alloc_bytes ?'
plant_i2s queued-by-slot      'st->queued += a;'                     'st->queued += I2C_SLOT_FRAMES;'
plant_i2s last-slot-unset     '		st->last_g = g;'          '		;'
plant_i2s drained-in-fifo     'gnow >= st->last_g + 2'               'gnow >= st->last_g + 1'
# the clock
plant_i2s cm-div-rounded      'd = (parent_hz << I2C_CM_FRAC) / want_hz;' 'd = ((parent_hz << I2C_CM_FRAC) + want_hz / 2) / want_hz;'
plant_i2s cm-div-min-one      'if (d < (2u << I2C_CM_FRAC))
		d = 2u << I2C_CM_FRAC;'                                               'if (d < (1u << I2C_CM_FRAC))
		d = 1u << I2C_CM_FRAC;'
plant_i2s metric-smaller-dev  'dev = avg - low > high - avg ? avg - low : high - avg;' 'dev = avg - low < high - avg ? avg - low : high - avg;'
plant_i2s pick-last-tie       'if (i2c_absdiff(want_hz, m) < i2c_absdiff(want_hz, best_rate))' 'if (i2c_absdiff(want_hz, m) <= i2c_absdiff(want_hz, best_rate))'
plant_i2s fb-q16-128          'parent_hz * 65536ull / ((u64)div * 125)' 'parent_hz * 65536ull / ((u64)div * 128)'
plant_i2s err-sign            's64 diff = (s64)(parent_hz << I2C_CM_FRAC) - (s64)(want_hz * div);' 's64 diff = (s64)(want_hz * div) - (s64)(parent_hz << I2C_CM_FRAC);'
# which rates are offered (the clock framework's answer against the tolerance and max_rate)
plant_i2s rate-no-hz-rounding '(u64)max_err_ppb * want + 1000000000ull)' '(u64)max_err_ppb * want)'
plant_i2s rate-max-excluded   'if (!rate || rate > max_rate)'        'if (!rate || rate >= max_rate)'
plant_i2s rate-err-unsigned   '		*err_ppb = -*err_ppb;'     '		*err_ppb = *err_ppb;'
plant_i2s rate-any-clock      '		return I2C_RATE_CLOCK;
	return I2C_RATE_OK;'                                                  '		return I2C_RATE_OK;
	return I2C_RATE_OK;'
# the clocks kept running between streams (park, join)
plant_i2s park-x-not-d        '*(volatile u32 *)&cbs[j * I2C_CB_PER_SLOT + I2C_CB_D].src = z;' '*(volatile u32 *)&cbs[j * I2C_CB_PER_SLOT + I2C_CB_Z].src = z;'
plant_i2s park-half-ring      '	for (i = 0; i < m->nslots; i++) {'  '	for (i = 0; i < m->nslots / 2; i++) {'
plant_i2s park-len-too        '*(volatile u32 *)&cbs[j * I2C_CB_PER_SLOT + I2C_CB_D].src = z;' '{ *(volatile u32 *)&cbs[j * I2C_CB_PER_SLOT + I2C_CB_D].src = z; cbs[j * I2C_CB_PER_SLOT + I2C_CB_D].len = I2C_SLOT_BYTES; }'
plant_i2s join-from-zero      '	o->g = slot;'                          '	o->g = slot - slot;'
plant_i2s join-next-slot      '	o->g = slot;'                          '	o->g = slot + 1;'
plant_i2s join-any-rate       'if (rate != p->rate)'                 'if (!rate)'
plant_i2s join-any-silence    'if (zero_off != p->zero_off || zero_off != m->zero_off)' 'if (zero_off != m->zero_off)'
plant_i2s join-stalled-ok     '	    (l->conblk1 == l->conblk2 && l->src1 == l->src2))' '	    0)'
plant_i2s join-second-unchecked 'i2c_locate(m, l->conblk2, &s2, &c2) ||' '(i2c_locate(m, l->conblk2, &s2, &c2) && 0) ||'
plant_i2s join-fifo-ignored   '	if (l->txerr) /* the FIFO ran dry while parked: the wire had a gap */
		return I2C_JOIN_FIFO;'                                                   ''
plant_i2s join-clock-ignored  '	if (!l->div_ok)
		return I2C_JOIN_CLOCK;'                                                  ''
plant_i2s join-off-ok         '	if (!p->on)
		return I2C_JOIN_COLD;'                                                   ''
# the life of the clocks (the module's decisions) and the park's last data slot
plant_i2s park-end-never-next  'return g_a + 1; /* the next slot'\''s D reads the ring' 'return g_a; /* the next slot'\''s D reads the ring'
# past the next slot's D its source is not told apart: never counted
plant_i2s park-end-guess      '	return g_a; /* still in g_a, or past it' '	return slot_b == (u32)(g_a % m->nslots) || (cb_b == I2C_CB_D && src_b >= z && src_b <= z + I2C_SLOT_BYTES) ? g_a : g_a + 1; /* still in g_a, or past it'
plant_i2s park-end-any-slot   'if (slot_b == (u32)((g_a + 1) % m->nslots) && cb_b == I2C_CB_D' 'if ((slot_b || !slot_b) && cb_b == I2C_CB_D'
plant_i2s park-end-silence-counted '&& cb_b == I2C_CB_D && !(src_b >= z && src_b <= z + I2C_SLOT_BYTES))' '&& cb_b == I2C_CB_D && (z || !z || src_b))'
plant_i2s park-rd-always      '	return st->rd != rd;'                '	return (void)rd, true;'
plant_i2s park-rd-never       '	return st->rd != rd;'                '	return (void)rd, false;'
plant_i2s park-fifo-reason-only '	if (txerr) /* the FIFO ran empty after the last refill: counted as the refill counts it, whatever else failed */
		(*fifo_errors)++;'                                                        '	if (txerr && moved && active && !dma_err) /* counted only when the FIFO was the reason */
		(*fifo_errors)++;'
plant_i2s stop-park-failed    '!closing && !failed && look_ok'      '!closing && (failed || !failed) && look_ok'
plant_i2s stop-park-closing   '!closing && !failed && look_ok'      '(closing || !closing) && !failed && look_ok'
plant_i2s stop-park-look      '!closing && !failed && look_ok'      '!closing && !failed && (look_ok || !look_ok)'
plant_i2s stop-park-no-param  'return idle_clocks && !closing'      'return (idle_clocks || !idle_clocks) && !closing'
plant_i2s stop-park-dma-off   'L->clk_on && L->dma_on ? I2C_STOP_PARK' 'L->clk_on ? I2C_STOP_PARK'
plant_i2s stop-thread-left    '	L->thread = false;
}

int i2c_park_check'                                                              '	(void)L;
}

int i2c_park_check'
plant_i2s park-fifo-ignored   '	if (txerr)
		return I2C_PARK_FIFO;'                                                    '	if (txerr && 0)
		return I2C_PARK_FIFO;'
plant_i2s park-dma-err-ignored '	if (!active || dma_err)'            '	if (!active || (dma_err && 0))'
plant_i2s park-stuck-ok       '	if (!moved)'                         '	if (!moved && 0)'
plant_i2s park-fail-uncounted '		L->park_failures++;'                '		;'
plant_i2s parked-uncounted    '	L->idle_parks++;'                     ''
plant_i2s off-clock-left      '	L->clk_on = false;
	L->restore = false;'                                                       '	L->restore = false;'
plant_i2s off-dma-left        '	L->dma_on = false;
	L->clk_on = false;'                                                        '	L->clk_on = false;'
plant_i2s off-parked-left     '	L->idle.on = false;
	L->thread = false;
	L->dma_on = false;'                                                        '	L->thread = false;
	L->dma_on = false;'
plant_i2s off-no-restore      'u32 d = L->clk_on && L->restore ? L->div_fw : 0;' 'u32 d = 0 * L->div_fw;'
plant_i2s off-restore-stock   'u32 d = L->clk_on && L->restore ? L->div_fw : 0;' 'u32 d = L->clk_on ? L->div_fw : 0;'
plant_i2s join-no-thread      '		L->idle.on = false;
		L->thread = true;'                                                      '		L->idle.on = false;'
plant_i2s join-uncounted      '		L->starts_joined++;'               ''
plant_i2s restart-uncounted   '		L->starts_restarted++;'            ''
plant_i2s restart-no-reason   '		L->last_restart = join_why;'      ''
plant_i2s cold-uncounted      '	L->starts_cold++;'                    ''
plant_i2s refill-always-idle  '	if (L->idle.on)
		L->idle_refills++;'                                                     '	L->idle_refills++;'

# the exact bit clock's planted errors, each one changed text in a copy of i2sclk.c that test_i2sclk.c must FAIL
plant_i2k_run() { # name 'old text' 'new text'
    local name=$1 old=$2 new=$3 rc
    cp "$mod/i2sclk.c" "$mod/i2sclk.h" "$mod/i2score.c" "$mod/i2score.h" "$mod/trcore.c" "$mod/trcore.h" "$d/"
    if ! OLD="$old" NEW="$new" python3 -I -c 'import os,sys
p=sys.argv[1]; s=open(p).read(); o=os.environ["OLD"]; n=os.environ["NEW"]
if s.count(o) != 1: sys.exit("the plant text is in i2sclk.c %d times" % s.count(o))
open(p,"w").write(s.replace(o,n))' "$d/i2sclk.c"; then echo "PLANT i2k $name: could not apply"; return; fi
    if ! gcc "${cflags[@]}" -I "$d" -o "$d/test" "$here/test_i2sclk.c" "$d/i2sclk.c" "$d/i2score.c" "$d/trcore.c" 2> "$d/build.log"; then
        echo "PLANT i2k $name: does not build: $(head -3 "$d/build.log")"; return
    fi
    rc=0; timeout 120 "$d/test" > "$d/log" 2>&1 || rc=$?
    if [ "$rc" = 1 ] && grep -q '^FAIL' "$d/log"; then
        touch "$d/caught"; echo "PLANT i2k $name: caught: $(grep -m1 '^FAIL' "$d/log")"
    else
        echo "PLANT i2k $name: NOT CAUGHT (exit $rc)"
    fi
}

# the parent
plant_i2k pll-frac-16-bits    'n = (ndiv << 20) + (a2w_frac & 0xfffffu);' 'n = (ndiv << 20) + (a2w_frac & 0xffffu);'
plant_i2k pll-pwrdn-ignored   'int i2k_parent_pll(u32 a2w_ctrl, u32 a2w_frac, u32 a2w_chan, struct i2k_parent *p)
{
	u64 ndiv = a2w_ctrl & 0x3ffu, pdiv = (a2w_ctrl >> 12) & 7u, div = a2w_chan & 0xffu, n, d, g;

	if ((a2w_ctrl & (1u << 16)) || ' 'int i2k_parent_pll(u32 a2w_ctrl, u32 a2w_frac, u32 a2w_chan, struct i2k_parent *p)
{
	u64 ndiv = a2w_ctrl & 0x3ffu, pdiv = (a2w_ctrl >> 12) & 7u, div = a2w_chan & 0xffu, n, d, g;

	if ('
plant_i2k parent-not-reduced  'p->den = d / g;'                     'p->den = d;'
plant_i2k driver-hz-floor     'return (pll + div - 1) / div;'       'return pll / div;'
# the constants
plant_i2k init-d0-rounded     '	d0 = kk / fd;
	rem = kk % fd;'                                                          '	d0 = (kk + fd / 2) / fd;
	rem = kk % fd;'
plant_i2k test-d0-rounded     '	d0 = kk / fd;
	dts'                                                                      '	d0 = (kk + fd / 2) / fd;
	dts'
plant_i2k init-w0-sign        'k->w[0] = -(s64)rem;'                'k->w[0] = (s64)rem;'
plant_i2k init-mash-off-taken '	if (rem && !(d0 & ((1u << I2K_FRAC_BITS) - 1)))
		return -1;
'                                                                        ''
plant_i2k init-min-div-1      'd0 < (2ull << I2K_FRAC_BITS)'        'd0 < (1ull << I2K_FRAC_BITS)'
plant_i2k init-band-wide      'k->band = (s64)(kk / I2K_BAND_DIV);' 'k->band = (s64)(kk / 4);'
plant_i2k share-tenth         'return (u32)(rem * 1000000 / fd);'   'return (u32)(rem * 100000 / fd);'
plant_i2k offer-at-least      'return (parent_hz << I2K_FRAC_BITS) / k.d0 == offered_hz ? 0 : -1;' 'return (parent_hz << I2K_FRAC_BITS) / k.d0 >= offered_hz ? 0 : -1;'
# the account
plant_i2k acct-k-before-slot  '		if (i2k_slot(k))
			return -1;
		if (next) {'                                                          '		if (next)
			k->da = next;
		if (i2k_slot(k))
			return -1;
		if (next) {'
plant_i2k acct-writes-uncounted '			k->writes++;'                 '			;'
plant_i2k acct-no-lap-limit   'if (gnow - k->ga > (u64)I2K_MAX_LAPS * n) {' 'if (0) {'
plant_i2k acct-foreign-taken  '			if (!i2k_valid(k, next)) {
				k->fault = true;
				return -1;
			}
			k->writes++;'                                                         '			k->writes++;'
plant_i2k slot-hi-uncounted   '	if (hi)
		k->hi_frames += k->slot_frames;'                                      '	if (!hi)
		k->hi_frames += k->slot_frames;'
# the plan
plant_i2k plan-from-ignored   '		if (g < from) { /* within reach of the DMA: as it stands */' '		if (0) {'
plant_i2k plan-ignores-memory '				d = kdiv[j];
			}
			continue;'                                                            '			}
			continue;'
plant_i2k plan-sign-swapped   'want = e > k->band ? k->d0 : e < -k->band ? k->d0 + 1 : d;' 'want = e > k->band ? k->d0 + 1 : e < -k->band ? k->d0 : d;'
plant_i2k plan-no-hysteresis  'want = e > k->band ? k->d0 : e < -k->band ? k->d0 + 1 : d;' 'want = e > 0 ? k->d0 : k->d0 + 1;'
plant_i2k plan-links-same     'entry = want != d ? want : 0;'       'entry = want;'
plant_i2k plan-lap-allowed    'to - k->ga > n'                      'to - k->ga > 2 * n'
plant_i2k plan-first-wrong    '			if (!c)
				*first = g;'                                                          '			*first = g;'
# the reports
plant_i2k uframes-whole       'return q * 1000000 + (ku ? r / ku : 0);' 'return q * 1000000 + (ku ? 0 : r);'
plant_i2k err-sign            'return -(uf * 1000000) / (s64)k->frames;' 'return (uf * 1000000) / (s64)k->frames;'
plant_i2k fb-1024             'return (u32)((u64)rate * 8192 / 1000);' 'return (u32)((u64)rate * 8192 / 1024);'
# the deliberate offset
plant_i2k test-step-sign      'dts = (s64)d0 + steps;'              'dts = (s64)d0 - steps;'
plant_i2k test-min-div-1      'dts < (2ll << I2K_FRAC_BITS)'        'dts < (1ll << I2K_FRAC_BITS)'
plant_i2k test-bound-open     '*ppb > I2K_TEST_MAX_PPB || *ppb < -I2K_TEST_MAX_PPB ? I2K_TEST_PPM' '*ppb > I2K_TEST_MAX_PPB ? I2K_TEST_PPM'
plant_i2k test-rem-dropped    'x = (s64)(kk - fd * d0) - (steps < 0 ? -(s64)fs : (s64)fs);' 'x = -(steps < 0 ? -(s64)fs : (s64)fs);'
plant_i2k test-ppb-8-digits   '	for (i = 0; i < 9; i++) {'            '	for (i = 0; i < 8; i++) {'
plant_i2k test-ppb-rounded    '	return x < 0 ? -(s64)q : (s64)q;'    '	return x < 0 ? -(s64)(q + (r * 2 >= d)) : (s64)(q + (r * 2 >= d));'

wait
show all
echo "TIMEDRELEASE tests=PASS plants=$caught/$n"
[ "$bad" = 0 ] && [ "$caught" = "$n" ] || { echo "test.sh: a planted error was not caught" >&2; exit 1; }
