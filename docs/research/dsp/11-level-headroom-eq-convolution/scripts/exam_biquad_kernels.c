/* SPDX-License-Identifier: MIT */
/* Second-order sections in one precision each; compiled by exam_biquad_sweep.py for float, double and long double.
   c[] = coefficients already rounded to the working type. No FMA, no extended intermediates (-ffp-contract=off, SSE). */
#define DEF(T, S) \
void run_##S(int kind, long n, const T *x, T *y, const T *c) { \
  T s1 = 0, s2 = 0, x1 = 0, x2 = 0, y1 = 0, y2 = 0; long i; \
  switch (kind) { \
  case 0: /* DF1: b0 b1 b2 a1 a2 */ \
    for (i = 0; i < n; i++) { T v = c[0]*x[i] + c[1]*x1 + c[2]*x2 - c[3]*y1 - c[4]*y2; x2 = x1; x1 = x[i]; y2 = y1; y1 = v; y[i] = v; } break; \
  case 1: /* DF2T */ \
    for (i = 0; i < n; i++) { T v = s1 + c[0]*x[i]; s1 = s2 + c[1]*x[i] - c[3]*v; s2 = c[2]*x[i] - c[4]*v; y[i] = v; } break; \
  case 2: /* trapezoidal SVF: a1 a2 a3 m0 m1 m2 */ \
    for (i = 0; i < n; i++) { T v3 = x[i] - s2; T v1 = c[0]*s1 + c[1]*v3; T v2 = s2 + c[1]*s1 + c[2]*v3; \
      s1 = (T)2*v1 - s1; s2 = (T)2*v2 - s2; y[i] = c[3]*x[i] + c[4]*v1 + c[5]*v2; } break; \
  case 3: /* coupled: u v d c1 c2 */ \
    for (i = 0; i < n; i++) { T t = c[0]*s1 - c[1]*s2 + x[i]; y[i] = c[2]*x[i] + c[3]*s1 + c[4]*s2; s2 = c[1]*s1 + c[0]*s2; s1 = t; } break; \
  case 4: /* delta-operator DF2T: b0, 2b0+b1, b0+b1+b2, 2+a1, 1+a1+a2 */ \
    for (i = 0; i < n; i++) { T v = s1 + c[0]*x[i]; s1 = s1 + (s2 + (c[1]*x[i] - c[3]*v)); s2 = s2 + (c[2]*x[i] - c[4]*v); y[i] = v; } break; \
  case 5: /* SVF as case 2 but v2's two small terms are added together first */ \
    for (i = 0; i < n; i++) { T v3 = x[i] - s2; T v1 = c[0]*s1 + c[1]*v3; T v2 = s2 + (c[1]*s1 + c[2]*v3); \
      s1 = (T)2*v1 - s1; s2 = (T)2*v2 - s2; y[i] = c[3]*x[i] + c[4]*v1 + c[5]*v2; } break; \
  case 6: /* SVF, increments: 1-a1 a2 a3 m0 m1 m2; the states only ever receive their (small) change */ \
    for (i = 0; i < n; i++) { T v3 = x[i] - s2; T e1 = c[1]*v3 - c[0]*s1; T e2 = c[1]*s1 + c[2]*v3; \
      y[i] = c[3]*x[i] + c[4]*(s1 + e1) + c[5]*(s2 + e2); s1 = s1 + (e1 + e1); s2 = s2 + (e2 + e2); } break; \
  case 7: /* Simper 2011 'low noise' trapezoidal SVF: g1 g2 g3 g4 m0 m1 m2; states are v1, v2 themselves */ \
    for (i = 0; i < n; i++) { T v3 = x[i] + x1 - (T)2*s2; T z = s1; s1 = s1 + (c[0]*v3 - c[1]*z); s2 = s2 + (c[2]*v3 + c[3]*z); x1 = x[i]; \
      y[i] = c[4]*x[i] + c[5]*s1 + c[6]*s2; } break; \
  } }
DEF(float, f)
DEF(double, d)
DEF(long double, l)
