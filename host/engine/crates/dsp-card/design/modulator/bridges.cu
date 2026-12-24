// SPDX-License-Identifier: MIT
// Study: a 1-bit modulator for ONE channel, cut in time and run in parallel on a card.
//
//   residues  every lane runs one segment of the linear recurrence with y = 1; the start state of each segment, mod 2,
//             then follows by a scan with binomial coefficients
//   trunks    every lane runs the real loop over one segment, started WARM samples early in the right remainder class
//   bridges   from the true end state of trunk k-1, LANES variants run on side by side (their first decisions are
//             disturbed); each looks for a moment at which its state differs from trunk k only where it cannot be heard
//   splice    the best bridge is run once more to write its bits
//
// States are whole numbers in units of 2^-34, so all of this is exact; only the decision itself uses 32-bit floats.
// SOURCE: public | docs/research/dsp/10-numerics-realtime-implementation/parallel-modulators.md §3-4 (remainder classes; joins by waiting)
// SOURCE: own | the bridges, and the weight w^(i-1) of state i: docs/dsp/graphics-card-notes.md "A 1-bit modulator on a card"
#include <cuda_runtime.h>
#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>
#ifndef ORDER
#define ORDER 7
#endif
typedef long long i64; typedef unsigned long long u64; typedef unsigned u32;
constexpr i64 ONE = 1ll << 34;
constexpr float UNIT = 1.0f / (float)(1ll << 34);
struct State { i64 x[ORDER]; };
struct Loop { float c[ORDER]; };

// The states grow from one integrator to the next. For the decision, 32 bits of each are enough, taken SHIFT(i) bits up;
// turning 64-bit integers into floats would need the card's few 64-bit units. Room for state i: +-2^(SHIFT(i) - 3).
// SOURCE: own | docs/dsp/graphics-card-notes.md "A 1-bit modulator on a card" (largest states measured; 3 to 26 times as much is allowed)
__host__ __device__ constexpr int SHIFT(int i) { return 6 + 3 * i; }
__host__ __device__ inline float decision(const State &s, i64 u, const Loop &l) {
    float v = (float)(int)(u >> 6) * (64 * UNIT);
    for (int i = ORDER - 1; i >= 0; i--) v = fmaf(l.c[i] * (UNIT * (float)(1 << SHIFT(i))), (float)(int)(s.x[i] >> SHIFT(i)), v);
    return v;
}
__host__ __device__ inline void advance(State &s, i64 u, bool one) {
    for (int i = ORDER - 1; i > 0; i--) s.x[i] += s.x[i - 1];
    s.x[0] += u + (one ? -ONE : ONE);
}
__host__ __device__ inline float disturbance(u32 lane, int t) {            // +-0.5, different for every lane
    u32 h = lane * 0x9E3779B1u ^ (u32)(t + 1) * 0x85EBCA77u;
    h ^= h >> 15; h *= 0xC2B2AE3Du; h ^= h >> 13;
    return ((int)h) * (1.0f / 4294967296.0f);
}
constexpr int DISTURBED = 48;

__global__ void residue_kernel(const i64 *u, i64 *out, int len, int segments) {
    int k = blockIdx.x * blockDim.x + threadIdx.x;
    if (k >= segments) return;
    State s = {};
    const i64 *p = u + (i64)k * len;
    for (int t = 0; t < len; t++) advance(s, p[t], true);
    for (int i = 0; i < ORDER; i++) out[k * ORDER + i] = s.x[i];
}
// Bits from kL on; states of the first `overlap` samples of the segment; the state at its end.
__global__ void trunk_kernel(const i64 *u, const i64 *start, u32 *bits, i64 *path, i64 *ends, int len, int warm, int overlap, int segments, Loop l) {
    int k = blockIdx.x * blockDim.x + threadIdx.x;
    if (k >= segments) return;
    State s; for (int i = 0; i < ORDER; i++) s.x[i] = start[k * ORDER + i];
    const i64 *p = u + (i64)k * len;
    u32 word = 0;
    for (int t = k ? -warm : 0; t < len; t++) {
        if (k && t >= 0 && t < overlap) for (int i = 0; i < ORDER; i++) path[((i64)(k - 1) * overlap + t) * ORDER + i] = s.x[i];
        bool one = decision(s, p[t], l) >= 0;
        advance(s, p[t], one);
        if (t >= 0) { word = word << 1 | one; if ((t & 31) == 31) bits[((i64)k * len + t) >> 5] = word; }
    }
    for (int i = 0; i < ORDER; i++) ends[k * ORDER + i] = s.x[i];
}
struct Find { float cost; int t; };
__global__ void bridge_kernel(const i64 *u, const i64 *path, const i64 *ends, Find *finds, int len, int overlap, Loop l, Loop weight) {
    int join = blockIdx.x, lane = threadIdx.x;
    State s; for (int i = 0; i < ORDER; i++) s.x[i] = ends[join * ORDER + i];
    const i64 *p = u + (i64)(join + 1) * len, *q = path + (i64)join * overlap * ORDER;
    Find best = {1e30f, -1};
    for (int t = 0; t < overlap; t++) {
        if (s.x[0] == q[t * ORDER]) {
            float cost = 0;
            for (int i = 1; i < ORDER; i++) { float d = (float)(s.x[i] - q[t * ORDER + i]) * UNIT; cost += weight.c[i] * d * d; }
            if (cost < best.cost) best = {cost, t};
        }
        float v = decision(s, p[t], l);
        if (t < DISTURBED) v += disturbance(lane, t);
        advance(s, p[t], v >= 0);
    }
    finds[join * blockDim.x + lane] = best;
}

static double now() { return std::chrono::duration<double>(std::chrono::steady_clock::now().time_since_epoch()).count(); }
#define CHECK(x) do { cudaError_t e = (x); if (e) { fprintf(stderr, "%s: %s\n", #x, cudaGetErrorString(e)); exit(1); } } while (0)

// bridges INPUT(i64) OUT_SERIAL OUT_CARD SAMPLES SEGMENT WARM OVERLAP LANES MODE c... w...    MODE: 0 bridges, 1 zero-state cut
int main(int argc, char **argv) {
    i64 n = atoll(argv[4]); int len = atoi(argv[5]), warm = atoi(argv[6]), overlap = atoi(argv[7]), lanes = atoi(argv[8]), mode = atoi(argv[9]);
    Loop l, weight; for (int i = 0; i < ORDER; i++) { l.c[i] = atof(argv[10 + i]); weight.c[i] = atof(argv[10 + ORDER + i]); }
    std::vector<i64> u(n); FILE *f = fopen(argv[1], "rb"); if (fread(u.data(), 8, n, f) != (size_t)n) return 2; fclose(f);
    int segments = n / len, joins = segments - 1;
    // the unbroken loop on the processor
    std::vector<u32> serial(n / 32), bits(n / 32);
    double t0 = now(); State s = {}; bool wild = false;
    for (i64 t = 0; t < n; t++) { bool one = decision(s, u[t], l) >= 0; advance(s, u[t], one); serial[t >> 5] = serial[t >> 5] << 1 | one; }
    double serial_time = now() - t0;
    i64 range[ORDER] = {}; s = {};
    for (i64 t = 0; t < n; t++) { bool one = decision(s, u[t], l) >= 0; advance(s, u[t], one); for (int i = 0; i < ORDER; i++) range[i] = std::max(range[i], (i64)llabs(s.x[i])); }
    for (int i = 0; i < ORDER; i++) wild |= range[i] >= 1ll << (31 + SHIFT(i));

    i64 *du, *dstart, *dpart, *dpath, *dends; u32 *dbits; Find *dfinds;
    CHECK(cudaMalloc(&du, n * 8)); CHECK(cudaMalloc(&dstart, segments * ORDER * 8)); CHECK(cudaMalloc(&dpart, segments * ORDER * 8));
    CHECK(cudaMalloc(&dpath, (i64)joins * overlap * ORDER * 8)); CHECK(cudaMalloc(&dends, segments * ORDER * 8)); CHECK(cudaMalloc(&dbits, n / 8)); CHECK(cudaMalloc(&dfinds, (i64)joins * lanes * sizeof(Find)));
    std::vector<i64> part(segments * ORDER), start(segments * ORDER), ends(segments * ORDER), path((i64)joins * overlap * ORDER);
    std::vector<Find> finds((i64)joins * lanes);
    std::vector<int> best_lane(joins), best_t(joins); std::vector<float> best_cost(joins);
    double phase[4] = {}, best_time = 1e9;
    for (int run = 0; run < 6; run++) {
        double a = now();
        CHECK(cudaMemcpy(du, u.data(), n * 8, cudaMemcpyHostToDevice));
        // Warm-up begins `warm` samples before each segment, so the recurrence is cut there: shift by len - warm.
        residue_kernel<<<(segments + 63) / 64, 64>>>(du + (len - warm), dpart, len, segments - 1);
        std::vector<i64> first(ORDER);
        CHECK(cudaMemcpy(part.data(), dpart, (segments - 1) * ORDER * 8, cudaMemcpyDeviceToHost));
        { State r = {}; for (int t = 0; t < len - warm; t++) advance(r, u[t], true); for (int i = 0; i < ORDER; i++) start[ORDER + i] = r.x[i]; }
        // x_i(t + len) = sum_j C(len, i - j) x_j(t) + part_i, all mod 2^64
        u64 choose[ORDER]; { unsigned __int128 c = 1; for (int j = 0; j < ORDER; j++) { choose[j] = (u64)c; c = c * (len - j) / (j + 1); } }
        for (int k = 2; k < segments; k++) for (int i = 0; i < ORDER; i++) {
            u64 x = part[(k - 2) * ORDER + i];
            for (int j = 0; j <= i; j++) x += choose[i - j] * (u64)start[(k - 1) * ORDER + j];
            start[k * ORDER + i] = (i64)x;
        }
        std::vector<i64> from(segments * ORDER);
        for (int k = 1; k < segments; k++) for (int i = 0; i < ORDER; i++) {
            u64 r = ((u64)start[k * ORDER + i] + ONE) & (2 * ONE - 1);         // into [-1, 1)
            from[k * ORDER + i] = mode == 1 ? 0 : (i64)r - ONE;
        }
        CHECK(cudaMemcpy(dstart, from.data(), segments * ORDER * 8, cudaMemcpyHostToDevice));
        double b = now();
        trunk_kernel<<<(segments + 31) / 32, 32>>>(du, dstart, dbits, dpath, dends, len, warm, overlap, segments, l);
        CHECK(cudaDeviceSynchronize());
        double c = now();
        if (mode == 0) { bridge_kernel<<<joins, lanes>>>(du, dpath, dends, dfinds, len, overlap, l, weight); CHECK(cudaDeviceSynchronize()); }
        double d = now();
        CHECK(cudaMemcpy(bits.data(), dbits, n / 8, cudaMemcpyDeviceToHost)); CHECK(cudaMemcpy(ends.data(), dends, segments * ORDER * 8, cudaMemcpyDeviceToHost));
        if (mode == 0) {
            CHECK(cudaMemcpy(finds.data(), dfinds, (i64)joins * lanes * sizeof(Find), cudaMemcpyDeviceToHost));
            for (int k = 0; k < joins; k++) {
                Find *g = &finds[(i64)k * lanes]; int j = std::min_element(g, g + lanes, [](Find x, Find y) { return x.cost < y.cost; }) - g;
                best_lane[k] = j; best_t[k] = g[j].t; best_cost[k] = g[j].cost;
                State r; for (int i = 0; i < ORDER; i++) r.x[i] = ends[k * ORDER + i];
                i64 base = (i64)(k + 1) * len;
                for (int t = 0; t < g[j].t; t++) {
                    float v = decision(r, u[base + t], l); if (t < DISTURBED) v += disturbance(j, t);
                    bool one = v >= 0; advance(r, u[base + t], one);
                    u32 m = 1u << (31 - ((base + t) & 31)); u32 &w = bits[(base + t) >> 5]; w = one ? w | m : w & ~m;
                }
            }
        }
        double e = now();
        if (e - a < best_time) { best_time = e - a; phase[0] = b - a; phase[1] = c - b; phase[2] = d - c; phase[3] = e - d; }
    }
    float worst = 0; int missing = 0, exact = 0;
    if (mode == 0) for (int k = 0; k < joins; k++) { if (best_t[k] < 0) missing++; else { worst = std::max(worst, best_cost[k]); exact += best_cost[k] == 0; } }
    f = fopen(argv[2], "wb"); fwrite(serial.data(), 4, n / 32, f); fclose(f);
    f = fopen(argv[3], "wb"); fwrite(bits.data(), 4, n / 32, f); fclose(f);
    printf("{\"largest_states\": [");
    for (int i = 0; i < ORDER; i++) printf("%s%.3g", i ? ", " : "", (double)range[i] / ONE);
    printf("], \"serial_ns\": %.2f, \"card_ns\": %.3f, \"input_ms\": %.2f, \"trunks_ms\": %.2f, \"bridges_ms\": %.2f, \"splice_ms\": %.2f, \"joins\": %d, \"exact\": %d, \"missing\": %d, \"worst_cost\": %g, \"wild\": %d}\n",
        serial_time / n * 1e9, best_time / n * 1e9, phase[0] * 1e3, phase[1] * 1e3, phase[2] * 1e3, phase[3] * 1e3, joins, exact, missing, worst, (int)wild);
}
