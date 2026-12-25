# Experiments and design choices for our chain: what to decide now, what to measure, what each measurement decides

**Summary.**
1. The speaker DAC is the Gustard DAC-R26 in NOS, fed 705.6/768k over I2S-HDMI; published measurements put it at 95-96 dB SINAD at full scale and 116-117 dB dynamic range, with a true zero-order hold at 48k and a gentle analog roll-off, 3 dB down near 92 kHz [l7-r26]. Two choices follow now: do not go to 1.4112/1.536M, and stay at 705.6/768k until E1 has compared it with 352.8/384k; and do not expect anything below about −116 dBFS to matter, because the DAC's own noise is there.
2. Five measurements would settle the rest, ranked by what they decide: E1 THD+N/IMD vs rate, E5 shaper order on the ladder, E3 output response to 400 kHz, E2 word length, and last E4, the ladder's bit weights, which is only worth doing if E1 shows a static error at high level.
3. All of them need an analog capture of the DAC's output by an ADC or analyzer, which we do not have yet. Without it every rate and shaper conclusion in this topic stays a model result plus one third-party lab's data.
4. Every test signal is played as a track through the real flow (our player → the engine → our sender → the receiver → the R26). The amplifier stays off. Nothing plays to the headphones endpoint, and nothing above 192 kHz goes to it.
5. For the 192 kHz-limited headphone DAC (a chip DAC behind a DDC), nothing here is worth measuring: its modulator, DEM and analog chain cannot be bypassed (`chip-dac-signal-chains.md` §3-§4).

## Contents
1. Decisions available now
2. The shared set-up
3. E1-E6
4. What each result changes in the code

---

## 1. Decisions available now (judgement, (f), from the evidence cited)
| Decision | Basis |
|---|---|
| Ladder output rate 705.6k/768k (as the C19 and speaker profiles already run), **open against 352.8/384k**: another ladder's distortion at 1 kHz rises with the rate (`measured-evidence-external-oversampling.md` §3). 1.4112/1.536M only if E1 shows a gain | waveform gains above 705.6k < 0.01 dB (`zoh-nos-mathematics.md` §1, §9); per-transition errors grow (`r2r-ladder-dacs.md` §4); USB/I2S ceilings (`interfaces-and-rate-ceilings.md` §1-3) |
| The case for oversampling into the R26 is measured, not only theoretical | NOS at 48k gives 0.18 % at 20 kHz, a dynamic fault of this DAC (other ladders reach 0.001 %), and its oversampling mode removes the folded lines [l7-r26; l7-spring3]; at 705.6k harmonics of treble stay out of band (`r2r-ladder-dacs.md` §3) |
| Word length: keep 24 bits. 20 bits with LNS15 would also put our noise below the DAC's in band | R26 dynamic range 116-117 dB [l7-r26]; the in-band noise of LNS15 is far below that at either length |
| Keep the current shaper setting until E5; do not adopt either "bounded shaper" or "16-bit LNS15" blind | a reduced word length helps only a ladder with a large mid-scale step (`r2r-ladder-dacs.md` §4b), and the R26's linearity data show no such step; the noise's ultrasonic level is harmless either way (`zoh-nos-mathematics.md` §2) |
| Filter designer accepts a complex target D(f) | free at run time; for the R26 at 705.6k that is 0.0115 dB at 20 kHz for the hold and about 0.2 dB for its analog stage, read from a published graph (`gustard-r26-evidence.md` §2) (`zoh-nos-mathematics.md` §7) |
| No hold compensation for chip DACs | the chip's own interpolator follows our samples (`chip-dac-signal-chains.md` §1) |

## 2. Shared set-up
- **Path**: test tracks (FLAC at 44.1k, and at 705.6k/768k where a test needs a fixed output) played through our player
  to the engine, our sender, the receiver and the R26 (tests run on the real flow). The amplifier stays
  off; the R26's line output goes to the capture device only.
- **Capture**: an ADC or analyzer with its own clock at ≥ 192 kHz (≥ 768 kHz to see the shaper's band itself) and a
  floor better than −120 dBFS in 20 kHz. Not available today (§ Summary 3); no product is recommended here.
- **Bit-exactness first**: before any ladder experiment, confirm the R26 converts our samples unaltered at 705.6/768k in
  NOS (true hold at that rate, no hidden resampler, no volume). Gustard's manual says NOS bypasses the interpolating
  FIR and "the raw PCM stream is sent into the R-2R ladder directly", volume bypassed [gustard-r26-manual] (vendor claim). E4's
  carry test fails visibly if codes are altered. Two owners report that the filters stay active at these rates (`gustard-r26-evidence.md` §3a).
  A first check needs no instrument: play 705.6k with NOS on and step the PCM filter through Fast, Mid and Slow. Clicks or gaps mean that the filter
  block is live. Repeat at 352.8k, where those reports predict no effect.
- **Muting trap**: a DAC may mute very quiet input. HiFiMan's EF400 does below about −130 dBFS, so its silence reads far better than its
  dynamic range [l7-ef400]. Never take the noise floor from digital silence; use a −60 dBFS tone. In E4 keep a −60 dBFS tone or more
  present, because one-LSB steps on a constant code could trigger such a mute. Whether the R26 mutes is unknown.

## 3. Experiments

### E1. THD+N, IMD and multitone against the output rate (decides the rate and quantifies the gain)
- **Prediction**: 44.1k NOS → 176.4k removes the folded treble products (the −58 dBrA class [l7-r26]) and the HF
  THD+N rise; 176.4k → 705.6k smaller gains (slew distortion −12 dB, white-jitter floor −6 dB, images −12 dB);
  705.6k → higher rates no in-band gain, possibly a higher low-level floor if per-toggle injection matters. At 1 kHz the opposite
  can happen: a Holo Cyan 2 got 16 dB worse from 192k to 768k on one bench (`measured-evidence-external-oversampling.md` §3).
- **What proves what**: with one tone the folded lines vanish at a high rate by arithmetic alone. That does not show that the
  R26's dynamic error got smaller. The 19+20 kHz pair does, because its 1 kHz and 18/21 kHz products stay put at every rate.
  Compare it with 1 kHz at −1 and −60 dBFS, which would show a cost of faster switching.
- **Procedure**: one 44.1k source set (1 kHz at −1, −20, −60 dBFS; 19 and 20 kHz at −1 dBFS; 19+20 kHz twin tone; SMPTE;
  a 32-tone multitone) played with the same filter to 44.1k (NOS), 176.4k, 352.8k, 705.6k and 768k; compute in-band
  THD+N, IMD products and the multitone floor.
- **Decides**: the R26 profile's rate; how much of the external filter's benefit is in band at all.

### E5. Shaper order on the R26 (decides the default shaper for the speakers)
- **Prediction, rewritten in the examination** (`r2r-ladder-dacs.md` §4b): at 24 bits TPDF and LNS15 measure the same. At
  16 bits LNS15 changes little on the R26, because its data show no large mid-scale step to dither. A clear improvement
  at 16 bits would mean that the ladder is offset binary after all.
- **Procedure**: −60 and −90 dBFS 1 kHz and a level sweep to −120 dBFS (linearity) at 705.6k, same filter; outputs
  24-bit TPDF, 24-bit LNS15 (today's speaker setting), 16-bit TPDF, 16-bit LNS15 (GoldenSound's SINAD/6 rule for the
  R26), 16-bit NS5, and 24-bit TPDF with a small DC offset (the Philips trick, `r2r-ladder-dacs.md` §4b, only if the
  amplifier is AC-coupled or the offset is tiny); compare in-band noise and distortion, level linearity, and the ultrasonic output to 384 kHz.
- **Decides**: the speakers' word length and shaper.

### E3. Output response to 400 kHz and step response at 705.6k (decides the pre-compensation and the ultrasonic risk)
- **Prediction**: in band the hold (−0.0115 dB at 20 kHz) and about −0.2 dB from the analog stage; above 90 kHz unknown: this is where the shaper's band
  (200-350 kHz) sits.
- **Procedure**: a white-noise track and a track of isolated impulses and small and major-carry steps at 705.6k; capture
  at ≥ 768 kHz; remove the capture chain's own response (loop-back first); fit H_a.
- **Decides**: D(f) if H_a matters in band; how much of the shaper's band reaches the amplifier; whether settling is
  code dependent (compare small and major-carry steps).

### E4. Bit weights by major-carry lock-in, then known-level shaping (only if E1 shows a static error; principle published, `r2r-ladder-dacs.md` §5)
- **Step 1, do the bit errors add up? (stop here if not.)** Take the top eight bits. Measure each bit's step (that bit off,
  then on, about 1 kHz, 10 s, lock-in on the captured fundamental) in at least eight different settings of the other bits,
  cold and warm. If a bit's step changes by more than about 1 ppm of full scale (17 LSB at 24 bits), one weight per bit is
  the wrong model. Then try one with a segmented top or two half-ladders, fitted on half of the steps and tested on the
  other half. **If the spread that is left still exceeds 1 ppm, or the steps drift by that much, end the experiment**: an
  error the model misses reaches the output unshaped and can make quiet signals worse than doing nothing, by 15 to 21 dB
  on the one real DAC with public data (`r2r-ladder-dacs.md` §5, `scripts/bit_additivity_check.out`).
  Topic 14's plan A5 answers the same question from one ordinary capture, without DC or special codes; do that first and
  use the lock-in only to check a doubtful bit.
  **Levels to test**: the quarter points of the range as well as the middle. The largest steps show the coding (theory: [hirai2020] for the
  segmented case, the others (e)): middle about twice the quarters = plain binary; all three alike = top two bits segmented; quarters
  large and middle small = sign-magnitude; none stands out = trimmed or corrected, or more segments (then test the eighths).
- **Step 2, only after a pass**: take all parameters of the model that passed from A5's fit, or measure them by the same
  lock-in with a non-carry step as reference. They cannot be found without an ADC on the output (`r2r-ladder-dacs.md` §5). Run the shaper with that model and repeat E1/E5's signals at −1, −20 and −60 dBFS.
- **Step 3**: keep it only if all three levels improve or stay equal.
- **Prediction**: nothing in the treble, where the R26's error is dynamic. Expect single-digit dB at 1 kHz. The only test on a real ladder gained 12 dB at 99 Hz and 3 dB at 999 Hz
  [eielsen-rsi2017]. The ideal static model says 23 dB at full scale and less below it, because the R26's own noise sits near −116 dBFS; nothing at
  low level. The model's −127 to −133 dB (`scripts/known_level_shaping.out`) is for a noiseless ladder with a purely
  static error. A balanced or sign-magnitude design needs a table per ladder.
- **Decides**: whether a per-DAC level table goes into the shaper's quantiser.
- **Risk**: the coding (offset binary, two's complement, sign-magnitude) and the balanced ladders' arrangement must be
  identified first; the low-level data of E5 show it (`r2r-ladder-dacs.md` §7 item 3).

### E2. Word length (decides the output format)
- **Procedure**: −90 dBFS dithered 1 kHz at 16, 18, 20, 22, 24 bits at 705.6k (Stereophile's resolution test).
- **Decides**: where our dither and shaping floor should sit for the R26; expected about 19 bits from L7's dynamic range.

### E6. The R26's DSD Direct path against PCM 705.6k (low priority)
- One measurement put the R26's DSD Direct at 68 dB SINAD [l7-r26] and its PCM ladder at 95-96 dB: DSD output to the R26
  is not worth building unless a re-measurement with a better modulator (topic 07) contradicts it.

## 4. What each result changes in the code
| Result | Change |
|---|---|
| E1 shows no gain above 176.4k or 352.8k | lower the R26 profile's rate (less CPU, less link load) |
| E5 shows a shaper penalty | bound the shaper order or its ultrasonic band for ladder profiles |
| E3 gives H_a with in-band effect | store D(f) per DAC profile; the filter designer uses it |
| E4 step 1 fails (steps not additive, or drifting) | no known-level shaper for this DAC |
| E4 passes and all levels improve | add a per-DAC level table to the shaper's quantiser (`r2r-ladder-dacs.md` §5) |
| E2 gives the floor | set the dither level per profile |
| ±11.025 kHz sidebands on a 10 kHz tone through the C19 | change its divider fraction (`gustard-r26-evidence.md` §3) |
| E6 confirms 68 dB | no DSD profile for the R26 |
