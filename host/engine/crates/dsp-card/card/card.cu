// SPDX-License-Identifier: MIT
// Long convolutions on a CUDA card, 64-bit. Kernels first, then the C interface of card.h.
//
// One transform length for everything: a real block of 2N samples goes through a complex transform of N = 2^log points.
// Spectra are kept in bit-reversed order, because the forward transform ends and the inverse one starts there: no pass
// is spent on sorting. Up to 2048 points stay in the on-chip memory of one thread block; longer transforms take two
// passes over the card's memory: "rows" (1024 neighbouring points) and "columns" (the other layers).
//
// Consumer cards have few 64-bit units, so the only cost that counts is 64-bit instructions. Every layer is therefore
// the same butterfly of six fused multiply-adds, and nothing is multiplied by a separate twiddle between the passes.
//
// SOURCE: common | Cooley-Tukey transform, bit-reversed order, two passes ("four-step", Bailey 1990)
// SOURCE: public | NVIDIA, CUDA Programming Guide, "Compute Capabilities" (48 KB of shared memory per block; FP32:FP64 = 32:1 on 7.5)
// SOURCE: own | operation counts and the comparison with other forms: docs/dsp/graphics-card-notes.md "The kernels"
#include "card.h"
#include <cuda_runtime.h>
#include <cstring>
#include <mutex>
#include <new>

namespace {

constexpr int LOG_ROWS = 10, ROWS = 1 << LOG_ROWS;
constexpr int LOG_POINTS = LOG_ROWS + 1, POINTS = 1 << LOG_POINTS;   // complex points one thread block holds: 32 KB
constexpr int THREADS = 256;

// ---------------------------------------------------------------- arithmetic

// a, b <- a + w b, a - w b. The second output is 2a - (a + w b): six fused operations in place of ten plain ones.
// SOURCE: common | radix-2 butterfly with fused multiply-add
__device__ __forceinline__ void butterfly(double2 &a, double2 &b, double2 w) {
    double re = fma(-w.y, b.y, fma(w.x, b.x, a.x));
    double im = fma(w.y, b.x, fma(w.x, b.y, a.y));
    b.x = fma(2.0, a.x, -re);
    b.y = fma(2.0, a.y, -im);
    a.x = re;
    a.y = im;
}

__device__ __forceinline__ void butterfly_one(double2 &a, double2 &b) {
    double2 t = b;
    b = make_double2(a.x - t.x, a.y - t.y);
    a = make_double2(a.x + t.x, a.y + t.y);
}

__device__ __forceinline__ double2 add_product(double2 sum, double2 a, double2 b) {
    return make_double2(fma(-a.y, b.y, fma(a.x, b.x, sum.x)), fma(a.y, b.x, fma(a.x, b.y, sum.y)));
}

__device__ __forceinline__ int log2_floor(unsigned v) { return 31 - __clz(v); }
__device__ __forceinline__ unsigned reverse(unsigned v, int bits) { return __brev(v) >> (32 - bits); }
// v with a zero put in at position `bit`
__device__ __forceinline__ int open_bit(int v, int bit) { return ((v >> bit) << (bit + 1)) | (v & ((1 << bit) - 1)); }

// ---------------------------------------------------------------- what a kernel is told

struct View {                       // one stage, one launch
    int up, down, log, parts;
    int ring;                       // spectra kept per channel, in blocks
    int first_slot;                 // ring slot of the cycle's first block
    int first, count;               // transforms of this launch
    int log_held;                   // points one thread block works on, as a power of two
    const double2 *spectra, *forward, *inverse, *rows;
    double2 *seen;                  // input spectra of this channel: [ring][down][N]
    double2 *work;
    const double *in;               // one old block, then the cycle's blocks
    double *out;
};

// ---------------------------------------------------------------- positions of k and N - k
//
// In bit-reversed order the partner of position r is r with all bits below its highest one flipped. So partners share
// a group [2^m, 2^(m+1)), run through it from both ends, and pair number u = 1, 2, ... is
//     m = floor(log2 u) + 1,  r = u + 2^(m-1),  partner = r ^ (2^m - 1);
// pair 0 stands for the two positions that are their own partners, 0 (k = 0) and 1 (k = N/2).
// The same rule numbers the pairs of whole rows.
// SOURCE: own | proof in docs/dsp/graphics-card-notes.md "Why nothing has to be sorted"

struct Pair { int a, b; };
__device__ __forceinline__ Pair pair(int u) {
    if (u == 0) return {0, 1};
    int half = 1 << log2_floor(u), r = u + half;
    return {r, r ^ (2 * half - 1)};
}

// Where pair u of a thread block lies: in shared memory, and in the spectrum. N <= 2048: the block holds one or more whole
// transforms. Longer: rows c and c' of one transform, which are partners of each other.
struct Place { Pair local, global; int transform; bool own; };
struct Rows {
    int log, transform, c[2]; bool whole;
    __device__ __forceinline__ Rows(const View &v, int block) : log(v.log) {
        int log_blocks = v.log - v.log_held;                    // blocks per transform
        if (log_blocks <= 0) { whole = true; transform = block << -log_blocks; c[0] = 0; c[1] = 1; return; }
        int t = block & ((1 << log_blocks) - 1);
        transform = block >> log_blocks;
        whole = t == 0;
        Pair p = pair(t);
        c[0] = p.a; c[1] = p.b;
    }
    __device__ __forceinline__ Place place(int u) const {
        if (!whole) return {{u, u ^ (POINTS - 1)}, {c[0] * ROWS + u, c[1] * ROWS + (u ^ (ROWS - 1))}, transform, false};
        int size = min(log, LOG_POINTS), in_block = u >> (size - 1);
        int v = u & ((1 << (size - 1)) - 1);
        Pair p = pair(v);
        int base = in_block << size;
        return {{base + p.a, base + p.b}, p, transform + in_block, v == 0};
    }
};

// ---------------------------------------------------------------- forward transform

// Both directions do two layers between two waits (radix 4); a single layer comes first if their number is odd.
// The arithmetic is that of single layers, only the waiting is halved.
// SOURCE: own | measured gain: docs/dsp/graphics-card-notes.md "Where the time goes"
__device__ __forceinline__ double2 times_i(double2 w) { return make_double2(-w.y, w.x); }
__device__ __forceinline__ double2 times_minus_i(double2 w) { return make_double2(w.y, -w.x); }

// Natural order in, bit-reversed out. Layer s has 2^s nodes; node g splits x^(2m) - r into (x^m - q)(x^m + q), q^2 = r,
// and its twiddle q depends on g alone, in an order that is the same for all layers (table `forward`); q(2g+1) = -i q(2g).
// The block holds `points` points in pieces of 2^size; piece n is node first_node(n) of the layer above its first. top: node 0 only.
// SOURCE: common | decimation in time with bit-reversed twiddles, the usual form of number-theoretic transforms
template <class F>
__device__ __forceinline__ void forward_layers(double2 *z, int points, const double2 *table, int size, int layers, bool top, F first_node) {
    int bit = size - 1;
    if (layers & 1) {
        for (int t = threadIdx.x; t < points / 2; t += THREADS) {
            int i = open_bit(t, bit), j = i | (1 << bit);
            if (top) butterfly_one(z[i], z[j]); else butterfly(z[i], z[j], table[first_node(i >> size)]);
        }
        __syncthreads();
        bit--;
    }
    for (; bit > size - layers; bit -= 2) {
        int low = bit - 1, above = size - 1 - bit;                      // layers already done
        for (int t = threadIdx.x; t < points / 4; t += THREADS) {
            int i = open_bit(open_bit(t, low), bit), m = 1 << low;
            int node = (first_node(i >> size) << above) + ((i & ((1 << size) - 1)) >> (bit + 1));
            double2 a = z[i], b = z[i + m], c = z[i + 2 * m], d = z[i + 3 * m];
            if (top && above == 0) { butterfly_one(a, c); butterfly_one(b, d); }
            else { double2 q = table[node]; butterfly(a, c, q); butterfly(b, d, q); }
            double2 q = table[2 * node];
            butterfly(a, b, q);
            butterfly(c, d, times_minus_i(q));
            z[i] = a; z[i + m] = b; z[i + 2 * m] = c; z[i + 3 * m] = d;
        }
        __syncthreads();
    }
}

// Bit-reversed order in, natural out: the layers that pair positions 2^bit apart, for bit = first .. first + layers - 1.
// twiddle(i, l) is e^(2 pi i x / 2^(l+1)) for the element at i, whose place in its group of layer l is x.
// SOURCE: common | decimation in time
template <class F>
__device__ __forceinline__ void inverse_layers(double2 *z, int points, int first, int layers, bool start, F twiddle) {
    int bit = first;
    if (layers & 1) {
        for (int t = threadIdx.x; t < points / 2; t += THREADS) {
            int i = open_bit(t, bit), j = i | (1 << bit);
            if (start) butterfly_one(z[i], z[j]); else butterfly(z[i], z[j], twiddle(i, 0));
        }
        __syncthreads();
        bit++;
    }
    for (; bit < first + layers; bit += 2) {
        for (int t = threadIdx.x; t < points / 4; t += THREADS) {
            int i = open_bit(open_bit(t, bit), bit + 1), m = 1 << bit;
            double2 a = z[i], b = z[i + m], c = z[i + 2 * m], d = z[i + 3 * m];
            if (start && bit == 0) {
                butterfly_one(a, b); butterfly_one(c, d);
                butterfly_one(a, c);
                d = times_i(d);
                butterfly_one(b, d);
            } else {
                double2 w = twiddle(i, bit - first);
                butterfly(a, b, w); butterfly(c, d, w);
                w = twiddle(i, bit - first + 1);
                butterfly(a, c, w); butterfly(b, d, times_i(w));
            }
            z[i] = a; z[i + m] = b; z[i + 2 * m] = c; z[i + 3 * m] = d;
        }
        __syncthreads();
    }
}

__device__ __forceinline__ double2 sample(const View &v, int transform, int n) {
    int block = transform / v.down, q = transform % v.down;
    const double *x = v.in + (((size_t)block << v.log) + 2 * (size_t)n) * v.down + q;
    return make_double2(x[0], x[v.down]);
}

__global__ void forward_columns(View v) {
    __shared__ double2 z[POINTS];
    int layers = v.log - LOG_ROWS, log_width = LOG_POINTS - layers, width = 1 << log_width;
    int per_transform = ROWS / width;
    int transform = v.first + blockIdx.x / per_transform, column = (blockIdx.x % per_transform) * width;
    double2 *work = v.work + ((size_t)(blockIdx.x / per_transform) << v.log);
    for (int i = threadIdx.x; i < POINTS; i += THREADS)
        z[i] = sample(v, transform, column + (i & (width - 1)) + ((i >> log_width) << LOG_ROWS));
    __syncthreads();
    forward_layers(z, POINTS, v.forward, LOG_POINTS, layers, true, [](int) { return 0; });
    for (int i = threadIdx.x; i < POINTS; i += THREADS)
        work[column + (i & (width - 1)) + ((i >> log_width) << LOG_ROWS)] = z[i];
}

__global__ void forward_rows(View v) {
    __shared__ double2 z[POINTS];
    Rows rows(v, blockIdx.x);
    int size = min(v.log, LOG_POINTS), points = 1 << v.log_held;
    bool two_passes = v.log > LOG_POINTS;
    for (int i = threadIdx.x; i < points; i += THREADS) {
        if (two_passes) z[i] = v.work[((size_t)rows.transform << v.log) + rows.c[i >> LOG_ROWS] * ROWS + (i & (ROWS - 1))];
        else {
            int t = rows.transform + (i >> size);
            z[i] = t < v.count ? sample(v, v.first + t, i & ((1 << size) - 1)) : make_double2(0, 0);
        }
    }
    __syncthreads();
    if (two_passes) forward_layers(z, points, v.forward, LOG_ROWS, LOG_ROWS, false, [&](int n) { return rows.c[n]; });
    else forward_layers(z, points, v.forward, size, size, true, [](int) { return 0; });
    // From the transform of x[2n] + i x[2n+1] to the spectrum of x, times two.
    // SOURCE: common | real transform through a complex one of half the length
    for (int u = threadIdx.x; u < points / 2; u += THREADS) {
        Place p = rows.place(u);
        if (p.transform >= v.count) continue;
        int t = v.first + p.transform, slot = (v.first_slot + t / v.down) % v.ring;
        double2 *seen = v.seen + (((size_t)slot * v.down + t % v.down) << v.log);
        double2 a = z[p.local.a], b = z[p.local.b];
        if (p.own) {
            seen[0] = make_double2(2 * (a.x + a.y), 2 * (a.x - a.y));   // k = 0 and k = N, both real
            seen[1] = make_double2(2 * b.x, -2 * b.y);                  // k = N/2
            continue;
        }
        double2 w = v.inverse[reverse(p.global.a, v.log)];              // e^(+2 pi i k / 2N); needed: -i conj(w) = (-w.y, -w.x)
        double2 sum = make_double2(a.x + b.x, a.y - b.y), dif = make_double2(a.x - b.x, a.y + b.y);
        butterfly(sum, dif, make_double2(-w.y, -w.x));
        seen[p.global.a] = sum;
        seen[p.global.b] = make_double2(dif.x, -dif.y);
    }
}

// ---------------------------------------------------------------- multiply, add up, inverse transform

// The sum over the partitions. Long sums are taken in groups, which keeps the rounding error from growing with their number.
// SOURCE: public | measured in docs/research/dsp/10-numerics-realtime-implementation/fft-and-convolution-error.md §6: +7 dB at 1024 partitions summed in a row, none in pairs
// SOURCE: own | group of 16: docs/dsp/graphics-card-notes.md "Accuracy"
__device__ __forceinline__ double2 spectrum(const View &v, const double2 *h, int slot, int at, bool real_pair) {
    double2 total = make_double2(0, 0), group = total;
    int in_group = 0;
    for (int part = 0; part < v.parts; part++) {
        const double2 *x = v.seen + (((size_t)((slot + v.ring - part) % v.ring) * v.down) << v.log) + at;
        for (int q = 0; q < v.down; q++) {
            double2 a = h[at], b = x[(size_t)q << v.log];
            h += (size_t)1 << v.log;
            if (real_pair) { group.x = fma(a.x, b.x, group.x); group.y = fma(a.y, b.y, group.y); }
            else group = add_product(group, a, b);
            if (++in_group == 16) {
                total.x += group.x; total.y += group.y;
                group = make_double2(0, 0);
                in_group = 0;
            }
        }
    }
    if (v.parts * v.down < 16) return group;
    return make_double2(total.x + group.x, total.y + group.y);
}

__device__ __forceinline__ void put(const View &v, int transform, int n, double2 z) {
    // overlap-save: of 2N samples the second half is good
    int size = 1 << v.log;
    if (2 * n < size) return;
    size_t j = ((size_t)(transform / v.up) << v.log) + (2 * n - size);
    double *y = v.out + j * v.up + transform % v.up;
    y[0] = z.x;
    y[v.up] = z.y;
}

__global__ void multiply_rows(View v) {
    __shared__ double2 z[POINTS];
    Rows rows(v, blockIdx.x);
    int size = min(v.log, LOG_POINTS), points = 1 << v.log_held;
    for (int u = threadIdx.x; u < points / 2; u += THREADS) {
        Place p = rows.place(u);
        if (p.transform >= v.count) { z[p.local.a] = z[p.local.b] = make_double2(0, 0); continue; }
        int t = v.first + p.transform, slot = (v.first_slot + t / v.up) % v.ring;
        const double2 *h = v.spectra + (((size_t)(t % v.up) * v.parts * v.down) << v.log);
        double2 a = spectrum(v, h, slot, p.global.a, p.own), b = spectrum(v, h, slot, p.global.b, false);
        if (p.own) {
            z[p.local.a] = make_double2(a.x + a.y, a.x - a.y);
            z[p.local.b] = make_double2(2 * b.x, -2 * b.y);
            continue;
        }
        double2 w = v.inverse[reverse(p.global.a, v.log)];              // needed: i w
        double2 sum = make_double2(a.x + b.x, a.y - b.y), dif = make_double2(a.x - b.x, a.y + b.y);
        butterfly(sum, dif, make_double2(-w.y, w.x));
        z[p.local.a] = sum;
        z[p.local.b] = make_double2(dif.x, -dif.y);
    }
    __syncthreads();
    int layers = v.log > LOG_POINTS ? LOG_ROWS : size;
    inverse_layers(z, points, 0, layers, true, [&](int i, int l) { return v.rows[(i & ((1 << l) - 1)) << (LOG_ROWS - l)]; });
    for (int i = threadIdx.x; i < points; i += THREADS) {
        if (v.log > LOG_POINTS) v.work[((size_t)rows.transform << v.log) + rows.c[i >> LOG_ROWS] * ROWS + (i & (ROWS - 1))] = z[i];
        else {
            int t = rows.transform + (i >> size);
            if (t < v.count) put(v, v.first + t, i & ((1 << size) - 1), z[i]);
        }
    }
}

__global__ void inverse_columns(View v) {
    __shared__ double2 z[POINTS];
    int layers = v.log - LOG_ROWS, log_width = LOG_POINTS - layers, width = 1 << log_width;
    int per_transform = ROWS / width;
    int transform = blockIdx.x / per_transform, column = (blockIdx.x % per_transform) * width;
    const double2 *work = v.work + ((size_t)transform << v.log);
    for (int i = threadIdx.x; i < POINTS; i += THREADS)
        z[i] = work[column + (i & (width - 1)) + ((i >> log_width) << LOG_ROWS)];
    __syncthreads();
    inverse_layers(z, POINTS, log_width, layers, false, [&](int i, int l) {
        int low = column + (i & (width - 1)) + (((i >> log_width) & ((1 << l) - 1)) << LOG_ROWS);
        return v.inverse[(size_t)low << (layers - l)];
    });
    for (int i = threadIdx.x; i < POINTS; i += THREADS)
        put(v, v.first + transform, column + (i & (width - 1)) + ((i >> log_width) << LOG_ROWS), z[i]);
}

// ---------------------------------------------------------------- fire drills

__global__ void busy_kernel(double *sink, long long ticks) {
    long long t0 = clock64();
    double x = threadIdx.x;
    while (clock64() - t0 < ticks) x = fma(x, 0.999, 1.0);
    if (x == 12345.0) *sink = x;
}
__global__ void crash_kernel() { __trap(); }

} // namespace

// ==================================================================== host side

#define TRY(call) do { cudaError_t e_ = (call); if (e_ != cudaSuccess) return (int)e_; } while (0)

struct card { int device, units; cudaStream_t compute, copy; };

namespace {
struct Stage {
    int up, down, log, parts, blocks;                         // blocks per cycle
    int ring;
    size_t slice;                                             // transforms per launch
    double2 *spectra = nullptr, *forward = nullptr, *inverse = nullptr;
    double2 *seen = nullptr;                                  // [channel][ring][down][N]
    double *tail = nullptr;                                   // second stage: last block of input, [channel][down * N]
    size_t size() const { return (size_t)1 << log; }
    size_t seen_values() const { return ((size_t)ring * down) << log; }
    size_t tail_values() const { return (size_t)down << log; }
    size_t cycle_out() const { return ((size_t)up * blocks) << log; }
    size_t cycle_in() const { return ((size_t)down * blocks) << log; }
};
constexpr int MAX_STAGES = 2, BUFFERS = 2;
// Work memory for one launch: more transforms per launch gain nothing past this, and short launches let other programs in.
// SOURCE: own | docs/dsp/graphics-card-notes.md "Where the time goes"
constexpr size_t WORK_BYTES = (size_t)64 << 20;

Stage shape(const card_stage &s) {
    Stage g;
    g.up = s.up; g.down = s.down; g.log = s.log_block; g.parts = s.parts; g.blocks = s.blocks_per_cycle;
    g.ring = s.parts + s.blocks_per_cycle - 1;
    size_t fit = WORK_BYTES / (sizeof(double2) << g.log);
    g.slice = fit > 0 ? fit : 1;
    return g;
}
size_t work_values(const Stage &s) {
    if (s.log <= LOG_POINTS) return 0;                        // everything stays on the chip
    size_t most = (size_t)(s.up > s.down ? s.up : s.down) * s.blocks;
    return (most < s.slice ? most : s.slice) << s.log;
}
} // namespace

struct card_chain {
    card *owner;
    int count, channels, slots;
    Stage stage[MAX_STAGES];
    double2 *work = nullptr, *rows = nullptr;
    double *in = nullptr, *middle = nullptr;
    double *out[BUFFERS] = {};
    cudaEvent_t computed[BUFFERS] = {}, copied[BUFFERS] = {};
    cudaEvent_t *finished = nullptr;                          // [channel][slot]
    long long *blocks_seen = nullptr;                         // [channel], cycles so far (ring position)
    int next_buffer = 0;
};

namespace {
size_t in_values(const Stage &s) { return s.tail_values() + s.cycle_in(); }

int launch(const card_chain *ch, const Stage &s, int channel, long long cycle, const double *in, double *out) {
    cudaStream_t q = ch->owner->compute;
    View v = {};
    v.up = s.up; v.down = s.down; v.log = s.log; v.parts = s.parts; v.ring = s.ring;
    v.first_slot = (int)((cycle * s.blocks) % s.ring);
    v.spectra = s.spectra; v.forward = s.forward; v.inverse = s.inverse; v.rows = ch->rows;
    v.seen = s.seen + channel * s.seen_values();
    v.work = ch->work; v.in = in; v.out = out;
    bool two_passes = s.log > LOG_POINTS;
    // Short transforms share a thread block, unless there are too few to give every unit of the card its two blocks:
    // then they are spread out.
    // SOURCE: own | docs/dsp/graphics-card-notes.md "Where the time goes"
    auto blocks = [&](size_t transforms) {
        v.log_held = LOG_POINTS;
        while (v.log_held > s.log && (transforms << s.log >> v.log_held) < (size_t)2 * ch->owner->units) v.log_held--;
        return (int)(((transforms << s.log) + ((size_t)1 << v.log_held) - 1) >> v.log_held);
    };
    size_t inputs = (size_t)s.down * s.blocks, outputs = (size_t)s.up * s.blocks;
    for (size_t i = 0; i < inputs; i += s.slice) {
        v.first = (int)i; v.count = (int)(inputs - i < s.slice ? inputs - i : s.slice);
        int groups = blocks(v.count);
        if (two_passes) forward_columns<<<groups, THREADS, 0, q>>>(v);
        forward_rows<<<groups, THREADS, 0, q>>>(v);
    }
    for (size_t i = 0; i < outputs; i += s.slice) {
        v.first = (int)i; v.count = (int)(outputs - i < s.slice ? outputs - i : s.slice);
        int groups = blocks(v.count);
        multiply_rows<<<groups, THREADS, 0, q>>>(v);
        if (two_passes) inverse_columns<<<groups, THREADS, 0, q>>>(v);
    }
    return (int)cudaGetLastError();
}

template <class T> int take(T *&p, size_t values) {
    if (values == 0) return 0;
    void *raw = nullptr;
    TRY(cudaMalloc(&raw, values * sizeof(T)));
    p = (T *)raw;
    TRY(cudaMemset(raw, 0, values * sizeof(T)));
    return 0;
}

int build(card_chain *ch, const card_stage *stages, const double *rows) {
    size_t work = 0;
    for (int i = 0; i < ch->count; i++) {
        Stage &s = ch->stage[i];
        size_t w = work_values(s), h = ((size_t)s.up * s.parts * s.down) << s.log;
        work = w > work ? w : work;
        int e;
        if ((e = take(s.spectra, h)) || (e = take(s.forward, s.size() / 2)) || (e = take(s.inverse, s.size()))) return e;
        if ((e = take(s.seen, s.seen_values() * ch->channels))) return e;
        if (i > 0 && (e = take(s.tail, s.tail_values() * ch->channels))) return e;
        TRY(cudaMemcpy(s.spectra, stages[i].spectra, h * sizeof(double2), cudaMemcpyHostToDevice));
        TRY(cudaMemcpy(s.forward, stages[i].forward, s.size() / 2 * sizeof(double2), cudaMemcpyHostToDevice));
        TRY(cudaMemcpy(s.inverse, stages[i].inverse, s.size() * sizeof(double2), cudaMemcpyHostToDevice));
    }
    int e;
    if ((e = take(ch->work, work)) || (e = take(ch->rows, ROWS)) || (e = take(ch->in, in_values(ch->stage[0])))) return e;
    TRY(cudaMemcpy(ch->rows, rows, ROWS * sizeof(double2), cudaMemcpyHostToDevice));
    if (ch->count > 1 && (e = take(ch->middle, in_values(ch->stage[1])))) return e;
    for (int b = 0; b < BUFFERS; b++) {
        if ((e = take(ch->out[b], ch->stage[ch->count - 1].cycle_out()))) return e;
        TRY(cudaEventCreateWithFlags(&ch->computed[b], cudaEventDisableTiming));
        TRY(cudaEventCreateWithFlags(&ch->copied[b], cudaEventDisableTiming));
    }
    for (int i = 0; i < ch->channels * ch->slots; i++) TRY(cudaEventCreateWithFlags(&ch->finished[i], cudaEventDisableTiming));
    TRY(cudaDeviceSynchronize());
    return 0;
}
} // namespace

extern "C" {

// Opened cards of this process, by number. A process that has touched a card keeps it awake, at some 50 W instead of 8, until it
// says that it is done with it; closing streams and freeing memory is not enough.
// SOURCE: public | NVIDIA, cuda_runtime_api.h, cudaDeviceReset (the caller makes sure that no other thread uses the card)
// SOURCE: own | measured with examples/worth.rs --power: docs/dsp/graphics-card.md, "Power"
constexpr int MAX_CARDS = 64;
static std::mutex use_lock;
static int in_use[MAX_CARDS];
static void rest_if_unused(int index) {
    if (index >= 0 && index < MAX_CARDS && in_use[index] == 0 && cudaSetDevice(index) == cudaSuccess) cudaDeviceReset();
}

int card_count(int *count) { *count = 0; return (int)cudaGetDeviceCount(count); }
const char *card_error_text(int error) { return cudaGetErrorString((cudaError_t)error); }

int card_describe(int index, card_info *info) {
    std::lock_guard<std::mutex> hold(use_lock);
    cudaDeviceProp p;
    TRY(cudaGetDeviceProperties(&p, index));
    memset(info, 0, sizeof *info);
    strncpy(info->name, p.name, sizeof info->name - 1);
    memcpy(info->uuid, p.uuid.bytes, 16);
    info->capability = p.major * 10 + p.minor;
    info->integrated = p.integrated;
    TRY(cudaSetDevice(index));
    size_t available = 0, total = 0;
    cudaError_t asked = cudaMemGetInfo(&available, &total);
    rest_if_unused(index);
    TRY(asked);
    info->memory_free = available;
    info->memory_total = total;
    return 0;
}

static void discard(card *c) {
    if (c->compute) cudaStreamDestroy(c->compute);
    if (c->copy) cudaStreamDestroy(c->copy);
    delete c;
}

int card_open(int index, int urgent, card **out) {
    if (index < 0 || index >= MAX_CARDS) return (int)cudaErrorInvalidDevice;
    std::lock_guard<std::mutex> hold(use_lock);
    TRY(cudaSetDevice(index));
    card *c = new (std::nothrow) card{index, 0, nullptr, nullptr};
    if (!c) return (int)cudaErrorMemoryAllocation;
    if (cudaDeviceGetAttribute(&c->units, cudaDevAttrMultiProcessorCount, index) != cudaSuccess) c->units = 1;
    // Lower numbers are more urgent; CUDA clamps the number to what the card offers.
    // SOURCE: public | NVIDIA, CUDA Runtime API, cudaStreamCreateWithPriority
    int e = (int)cudaStreamCreateWithPriority(&c->compute, cudaStreamNonBlocking, urgent ? -1 : 0);
    if (!e) e = (int)cudaStreamCreateWithPriority(&c->copy, cudaStreamNonBlocking, urgent ? -1 : 0);
    if (e) { discard(c); rest_if_unused(index); return e; }
    in_use[index]++;
    *out = c;
    return 0;
}

void card_close(card *c) {
    if (!c) return;
    std::lock_guard<std::mutex> hold(use_lock);
    int index = c->device;
    discard(c);
    in_use[index]--;
    rest_if_unused(index);
}

unsigned long long card_chain_bytes(const card_stage *stages, int count, int channels) {
    size_t work = 0, bytes = ROWS * sizeof(double2);
    for (int i = 0; i < count; i++) {
        Stage s = shape(stages[i]);
        size_t w = work_values(s);
        work = w > work ? w : work;
        bytes += (((size_t)s.up * s.parts * s.down << s.log) + s.size() / 2 + s.size() + s.seen_values() * channels) * sizeof(double2);
        bytes += (in_values(s) + (i > 0 ? s.tail_values() * channels : 0)) * sizeof(double);
        if (i == count - 1) bytes += BUFFERS * s.cycle_out() * sizeof(double);
    }
    return bytes + work * sizeof(double2);
}

int card_chain_open(card *c, const card_stage *stages, int count, const double *rows, int channels, int slots, card_chain **out) {
    if (count < 1 || count > MAX_STAGES) return (int)cudaErrorInvalidValue;
    card_chain *ch = new (std::nothrow) card_chain;
    if (!ch) return (int)cudaErrorMemoryAllocation;
    ch->owner = c; ch->count = count; ch->channels = channels; ch->slots = slots;
    for (int i = 0; i < count; i++) ch->stage[i] = shape(stages[i]);
    ch->finished = new (std::nothrow) cudaEvent_t[(size_t)channels * slots]();
    ch->blocks_seen = new (std::nothrow) long long[channels]();
    int e = ch->finished && ch->blocks_seen ? build(ch, stages, rows) : (int)cudaErrorMemoryAllocation;
    if (e) { card_chain_close(ch); return e; }
    *out = ch;
    return 0;
}

void card_chain_close(card_chain *ch) {
    if (!ch) return;
    for (int i = 0; i < ch->count; i++) {
        Stage &s = ch->stage[i];
        cudaFree(s.spectra); cudaFree(s.forward); cudaFree(s.inverse); cudaFree(s.seen); cudaFree(s.tail);
    }
    cudaFree(ch->work); cudaFree(ch->rows); cudaFree(ch->in); cudaFree(ch->middle);
    for (int b = 0; b < BUFFERS; b++) {
        cudaFree(ch->out[b]);
        if (ch->computed[b]) cudaEventDestroy(ch->computed[b]);
        if (ch->copied[b]) cudaEventDestroy(ch->copied[b]);
    }
    if (ch->finished) for (int i = 0; i < ch->channels * ch->slots; i++) if (ch->finished[i]) cudaEventDestroy(ch->finished[i]);
    delete[] ch->finished;
    delete[] ch->blocks_seen;
    delete ch;
}

int card_pin(void *memory, unsigned long long bytes) { return (int)cudaHostRegister(memory, bytes, cudaHostRegisterDefault); }
void card_unpin(void *memory) { cudaHostUnregister(memory); }

int card_start(card_chain *ch, int channel, int slot, const double *in, double *out, int fresh) {
    cudaStream_t q = ch->owner->compute, copy = ch->owner->copy;
    const Stage &s0 = ch->stage[0], &last = ch->stage[ch->count - 1];
    if (fresh) {
        ch->blocks_seen[channel] = 0;
        for (int i = 0; i < ch->count; i++) {
            const Stage &s = ch->stage[i];
            TRY(cudaMemsetAsync(s.seen + channel * s.seen_values(), 0, s.seen_values() * sizeof(double2), q));
            if (s.tail) TRY(cudaMemsetAsync(s.tail + channel * s.tail_values(), 0, s.tail_values() * sizeof(double), q));
        }
    }
    long long cycle = ch->blocks_seen[channel]++;
    int b = ch->next_buffer;
    ch->next_buffer = (b + 1) % BUFFERS;
    TRY(cudaMemcpyAsync(ch->in, in, in_values(s0) * sizeof(double), cudaMemcpyHostToDevice, q));
    // The copy to the computer runs beside the next cycle's kernels; this buffer may still be on its way.
    TRY(cudaStreamWaitEvent(q, ch->copied[b], 0));
    int e;
    if (ch->count == 1) {
        if ((e = launch(ch, s0, channel, cycle, ch->in, ch->out[b]))) return e;
    } else {
        const Stage &s1 = ch->stage[1];
        double *tail = s1.tail + channel * s1.tail_values();
        size_t old = s1.tail_values() * sizeof(double);
        TRY(cudaMemcpyAsync(ch->middle, tail, old, cudaMemcpyDeviceToDevice, q));
        if ((e = launch(ch, s0, channel, cycle, ch->in, ch->middle + s1.tail_values()))) return e;
        TRY(cudaMemcpyAsync(tail, ch->middle + s1.cycle_in(), old, cudaMemcpyDeviceToDevice, q));
        if ((e = launch(ch, s1, channel, cycle, ch->middle, ch->out[b]))) return e;
    }
    cudaEvent_t done = ch->finished[channel * ch->slots + slot];
    if (!out) return (int)cudaEventRecord(done, q);
    TRY(cudaEventRecord(ch->computed[b], q));
    TRY(cudaStreamWaitEvent(copy, ch->computed[b], 0));
    TRY(cudaMemcpyAsync(out, ch->out[b], last.cycle_out() * sizeof(double), cudaMemcpyDeviceToHost, copy));
    TRY(cudaEventRecord(ch->copied[b], copy));
    return (int)cudaEventRecord(done, copy);
}

int card_poll(card_chain *ch, int channel, int slot) {
    cudaError_t e = cudaEventQuery(ch->finished[channel * ch->slots + slot]);
    return e == cudaErrorNotReady ? -1 : (int)e;
}

int card_drill(card *c, int kind, int amount) {
    if (kind == 1) {
        int khz = 0;
        TRY(cudaDeviceGetAttribute(&khz, cudaDevAttrClockRate, c->device));
        // Many short kernels, so that a card with a display is never held for long.
        for (int ms = 0; ms < amount; ms += 10) busy_kernel<<<1024, 256, 0, c->compute>>>(nullptr, (long long)khz * 10 / 4);
        return (int)cudaGetLastError();
    }
    crash_kernel<<<1, 1, 0, c->compute>>>();
    return (int)cudaGetLastError();
}

} // extern "C"
