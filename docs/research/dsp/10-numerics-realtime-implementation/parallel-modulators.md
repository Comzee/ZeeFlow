# Can one channel's delta-sigma modulator run on several cores? What fails, what the literature does, and a splice that works

**Summary.** Cutting a channel into segments, modulating them in parallel from zero state and joining the bitstreams ruins the
in-band noise (−76 to −80 dB instead of −210 at DSD256), and neither warm-up nor a search for the best joining point helps.
The reason is exact: in a chain of integrators the difference between two runs' states can only change by even integers, so its
fractional part is frozen from the start. That fractional part is fixed by the *input alone* and is computable by plain prefix sums.
Starting each segment in the right residue class makes the difference an even integer vector whose important components reach zero, and
the join then costs little: for a 7th-order 1-bit loop at DSD256 and six test signals, **−190 to −197 dB with joins every 23 ms and 8 % extra work, and within 5 dB of the
unbroken loop with joins every 93 ms and 7 %**; 2nd- and 3rd-order loops merge
bit for bit. It needs an integer-valued integrator chain, so NTFs with optimised zeros are excluded as they stand. A multi-bit
shaper with NTF (1 − z⁻¹)^L is parallel exactly. The earlier claim of this topic, "a delta-sigma loop cannot be split in time", is withdrawn.

## Contents
1. What the literature does
2. What players do
3. Why the plain cut fails (computed here)
4. Starting in the right residue class (computed here)
5. A case that is parallel exactly: NTF = (1 − z⁻¹)^L
6. What it would be worth
7. Limits

---

## 1. What the literature does

Four families, mostly from all-digital radio transmitters, where the problem is a clock limit rather than core count:

- **Exact time-interleaving.** Write the loop's equations for M consecutive samples and compute them in one slower clock (block digital
  filtering; Khoini-Poorfard et al., Kozak and Kale, as cited in [podsiadlik2014]). Podsiadlik and Farrell run 3rd- and
  4th-order 2-level loops at M = 16 and get the same SNR as the plain loop (111 and 131 dB at OSR 200), lifting an FPGA from
  100 to 400 MHz. The output is exact, but the M decisions still depend on each other in sequence, so the critical path grows with M.
  It relieves a clock limit; it does not shorten the dependency chain that limits a CPU core. They also show that simply
  running N independent modulators on interleaved samples gains only 3 dB per doubling. Ebrahimi et al. use the same structure
  for 8x the bandwidth at about 60 dB SNDR [ebrahimi2011].
- **Look-ahead through the quantiser.** Parhi (1991) extended look-ahead pipelining to loops containing a finite-level quantiser by
  computing all possible outcomes in parallel branches and selecting [parhi1991, abstract]. Xu et al. (2023) do the same bit by bit
  for a 2nd-order FIR NTF [xu2023]. Exact; the number of branches grows with the loop's memory.
- **Segments with a margin.** Wang et al. (2018) cut the stream into 32 segments of 20,000 samples with 2,000 samples of overlap and
  say plainly that there is "performance penalty to segment a continuous sample stream into several blocks, and the smaller
  block size is, the larger penalty will be" [wang2018]. It is acceptable at the tens of dB a radio link needs. This is the
  plain cut of §3.
- **Segments with state propagation.** Dinis et al. pass state registers from one parallel modulator to the next
  [dinis2018]. The thesis behind it (§6.1) says the state is passed on for only as many clock cycles as the loop's order, so the breaks
  come every N×K samples instead of every K: rarer, not gone [dinis-thesis]. The measured SNR is about 30 dB.

- **Exact restart of a 2nd-order loop.** sox-vulkan (public since February 2026) runs a 1-bit modulator in parallel on a GPU: a two-stage MASH whose accumulators are
  prefix sums modulo 2^24, then a 1-bit reducer with 69 reachable states, whose block-by-block transition tables are composed by a parallel prefix. Every block starts from
  its exact serial state, so by design the output equals the serial run bit for bit (code read, not run). Its README gives 100.5 dB in band at DSD256 and 129.7 at DSD1024,
  against 129.1 and 159.6 for its serial CPU loop; its author says higher orders make the state space too large [sox-vulkan].

None of these is an audio-grade (> 150 dB) split of one channel over CPU cores, and the searches made for this pass found none.
The property used in §4 is the starting point of a mathematical literature: Thao and Güntürk write the modulator with
integrator states as a map that adds integers to a linear part, and prove, for constant inputs, that a stable scheme has invariant sets that
tile the state space under integer translations; practical schemes appear to have a single tile, in which case the state is
determined by its residue [thao-gunturk2003 §4-6]. Starting segments from the right state by sums modulo a power of two is thus prior art at 2nd order (above); for high-order loops we found no such use, which is not proof that there is none.

## 2. What players do

- HQPlayer: "Modulator does not use nVidia CUDA. It runs always on CPU, 1 core per channel. Modulator needs high CPU frequency"
  (d: an experienced user, not the developer; the developer replied in the same thread without disputing it) [as-30983-p321].
- Roon: the "Parallelize Sigma-Delta Modulator" setting distributes the work "across multiple cores with stereo content" (Roon
  support, c); users add that it is one core per channel, two at most (d) [roon-303861].

## 3. Why the plain cut fails (computed here)

`scripts/splice_theory.py` (`.out`), the 7th-order loop of `modulator-computation.md` §4, DSD256, 0.25-amplitude 1 kHz sine; in band = 20 Hz-20 kHz,
dB re full-scale sine; the continuous run gives −210.3 dB.

(e) Let A and B be two runs of the same loop on the same input. If the output switches from A to B at sample k, then after k
the output error y − u is what B's loop would produce, plus the free response of the loop filter to the state difference
d = x_A(k) − x_B(k). So the splice adds one short pulse, `−c A^j d`, whose length is that of the NTF's poles (radius 0.83-0.96
here: tens of samples). A short pulse has a flat spectrum in the audio band: it is a click. (An earlier version of this topic called it
a "step".) The prediction from d matches the real spliced stream to 0.0 dB in the search experiment.

**Searching for a good joining point does not save it.** With the two runs side by side over V samples and the join made where the
predicted in-band energy is least:

| overlap V | 1 | 2^8 | 2^12 | 2^16 | 2^20 |
|---|---|---|---|---|---|
| predicted in-band noise, one join per 92.9 ms (mean of 6 positions) | −83.4 | −86.6 | −86.6 | −86.6 | −86.6 dB |

A thousand times more search buys nothing after V = 256. That flatness is the clue. In integrator coordinates
`x_1[k+1] = x_1[k] + u[k] − y[k]`, and both runs see the same u while y is ±1, so **d_1 changes only by 0 or ±2**. Its value modulo 2 never changes,
and the later integrators, sums of the earlier ones, inherit the obstruction. A zero-state start gives d_1 a random fractional part: the best
join leaves an error of that size for ever.

## 4. Starting in the right residue class (computed here)

(e) The same identity gives the cure. Since y ≡ 1 (mod 2) always,
```
x_1[k+1] ≡ x_1[k] + u[k] + 1        (mod 2)
x_i[k+1] ≡ x_i[k] + x_{i−1}[k]      (mod 2),   i = 2..m
```
so the residue of every state at every instant follows from the input, with no quantiser in it: m integer additions per sample, all
independent within a sample, and as a linear recurrence it can itself be computed in parallel. Start segment B at any time with
`x_i = that residue, taken in [−1, 1)`, and d is an exact vector of even integers. Its components can then become exactly zero, and
the low-order ones (which carry the in-band weight) do.

The states must be held exactly, so they are integers here: 64 bits in units of 2^−34, input rounded to that grid. The quantiser
input is still formed in binary64. `scripts/timesplit.{c,py}` (`timesplit.out`), 2^22 samples, a join every 2^18 (23 ms at DSD256),
each segment started 4,096 samples early, join at the best point of an overlap of V samples; "extra work" is (V + 4096)/2^18:

| | extra work | 7th order, DSD256 | same, ±0.15 dither | 7th order, DSD1024 | 5th order, DSD256 |
|---|---|---|---|---|---|
| continuous | 0 | −210.3 | −209.5 | −301.6 | −174.7 |
| zero-state starts | | −77.6 | −75.8 | −81.5 | −77.6 |
| zero-state starts, search over 2^16 | 27 % | −79.8 | −79.6 | −89.6 | −79.8 |
| **residue starts**, V = 256 | 1.7 % | −167.7 | −158.1 | −184.4 | −174.5 |
| V = 4,096 | 3.1 % | −180.4 | −178.8 | −228.2 | −175.0 |
| V = 16,384 | 7.8 % | −196.9 | −196.5 | −250.0 | −175.1 |
| V = 65,536 | 27 % | −202.8 | −197.9 | −260.9 | −175.1 |
| V = 131,072 | 52 % | −206.8 | −204.7 | −272.6 | −175.2 |

- **Orders 2 and 3 are exact**: all 15 joins merged, i.e. the two runs reached the identical state within the warm-up and the
  output is the continuous stream bit for bit. That is the single-tile behaviour of the theory, here for a sine input.
- **Order 5 is as good as exact**: the joins' own error (−184 to −226 dB) is under the modulator's noise from V = 256 on.
- **Order 7 is nearly there**: the runs do not merge, because the high integrators wander over a range of about 10^5 and their even-integer differences rarely
  all vanish, but the residual falls steadily with V. With this signal the total is at −196 dB or better from V = 16,384.

**Other inputs** (`timesplit_inputs.out`; 7th order, DSD256, ±0.15 dither; S = distance between joins, V = overlap):

| input | continuous | zero-state cut | S = 23 ms, V = 2^14 (8 % extra) | S = 23 ms, V = 2^16 (27 %) | S = 93 ms, V = 2^16 (7 %) | S = 93 ms, V = 2^18 (25 %) |
|---|---|---|---|---|---|---|
| silence | −210.1 | −73.3 | −194.9 | −207.3 | −209.5 | −209.9 |
| DC 0.1 | −209.6 | −76.9 | −193.4 | −202.3 | −208.0 | −208.4 |
| 1 kHz at −60 dBFS | −209.9 | −72.2 | −191.4 | −199.3 | −209.8 | −210.0 |
| 19 + 20 kHz, 0.15 each | −190.8 | −71.7 | −189.7 | −190.6 | −190.7 | −190.8 |
| pink noise, peak 0.35 | −208.1 | −74.3 | −194.9 | −204.4 | −202.9 | −207.0 |

With joins 93 ms apart, **7 % extra work leaves the in-band noise within 5 dB of the unbroken loop on every signal, and 25 % within
1.2 dB**. The 93 ms columns contain only three joins each, so they are less certain than the 23 ms ones (15 joins). (Why the unbroken loop itself is 19 dB noisier on the 19 + 20 kHz pair was not
investigated.)

## 5. A case that is parallel exactly: NTF = (1 − z⁻¹)^L

(e, checked in `scripts/splice_theory.py` Part 3.) For a multi-bit loop that never saturates, with this NTF, the quantiser error is
determined modulo 1 LSB by the L-fold prefix sum of the input (plus dither), again with no feedback in the formula. Every
output then follows from local differences of those sums, and prefix sums are the textbook parallel operation. With 24-bit output, 24 fractional input
bits and L = 1, 2, 5, 9, with and without TPDF dither, **all 1,048,576 outputs equalled the sequential loop's** in every case. It does not carry over
to a shaper with non-integer coefficients, nor to a loop that clips. This NTF is not a good audio shaper at high L (its
out-of-band gain is 2^L); the result matters as the clean end of the scale.

## 6. What it would be worth

(f.) At DSD256 nothing: a stereo pair of 7th-order loops takes a small part of one core (`modulator-computation.md` §2). It could matter where one channel
does not fit in one core in real time: EC-class or look-ahead modulators at DSD512-1024, or offline conversion. The same trick would let
one core run several segments of one channel in SIMD lanes, where §2 of that document measured 3x the throughput for independent
streams. That speed-up was not measured for segments.

Two improvements to try: several candidate starts per segment (the residue plus different even vectors), keeping whichever comes
closest, which should cut V; and steering B's decisions towards A during the overlap, at a small local noise cost.

## 7. Limits

- **Optimised NTF zeros break it.** A resonator feeds x_{i+1} back into x_i with a small non-integer coefficient, so the integer lattice is not
  preserved. All NTFs here have their zeros at DC. Audio modulators usually spread them, so a practical design would have to give that up
  (at DSD256 and above there is noise to spare) or find another form.
- It is our own construction, tested in one program, on the signals listed, with a join every 23-93 ms. Tonality of the periodic joins, behaviour near
  overload, and listening were not examined. The residual at order 7 is a measurement, not a bound.
- The input must be on a fixed grid and the integer residue must be carried exactly from the start of the stream.
- Look-ahead and EC modulators were not tried. With a look-ahead selection the residue argument still holds (it uses only y = ±1), but the
  merging behaviour is unknown.
