# The experiment plan: every topic's proposals, merged and ranked

1. Eight experiments remain. Three need no instrument: two run on files, one is a blind listening test. Five need the DAC's analog output recorded.
2. F2 (rank 1), the null of the 12,207-tap filter against our million-tap one, waits until that filter is wanted. Until then F1 comes first.
3. The analog five need a recording of the DAC. None has been made yet. A Volt 1 interface can do three of them, one channel at a time (§5). A1 comes first.
4. The host plays no file above 192 kHz. Everything else the experiments need is a setting (§3).
5. Dropped since the first version: the limiter and headroom tests, the wrap-around test, and everything that needed a running HQPlayer.

**Contents:** 1 Ranking · 2 What cannot be answered without an analog capture · 3 What the host can and cannot play · 4 Experiments without an instrument: F2, F1, L1 (and D1, dropped) ·
5 Analog: common set-up and instrument · 6 Analog: A1, A3, A5, A4, A2 · 7 What each result changes · 8 Dropped, answered, moved · 9 Where each proposal went

Checked and corrected on 2026-12-21; what was changed and why is in [examination.md](examination.md). Labels F, D, A and L are kept from the first version, so gaps in the numbers are dropped items.

## 1. Ranking

Two lists, because the second needs a recording. Ranked by what the answer changes against its cost. **Examined** means the claim tested has passed its topic's second check; **lead** means it has not. Numbers in brackets are topics.

**Can be run now, no instrument**

| Rank | Id | Question | Rests on | Needs |
|---|---|---|---|---|
| 1 | F2 | Do 12,207 taps give the same output as a million below 21 kHz? | examined (02, 04, 13) | files |
| 2 | F1 | How large is the rounding error of our own convolver? | examined (03, 10); lead (15) | files |
| 3 | L1 | Is any reconstruction-filter difference heard in this system? | examined (02, 04, 05, 13) | F2's renders, our ears |

**Need an analog capture**

| Rank | Id | Question | Rests on | Cheapest adequate instrument |
|---|---|---|---|---|
| 4 | A1 | Does a higher rate shrink the R26's dynamic treble error? | examined (08) | 192 kHz interface |
| 5 | A3 | Does C19's divider clock leave lines in the audio band? | examined (08), model | 192 kHz interface |
| 6 | A5 | Is the R26's distortion at low and middle frequencies a fixed function of the code? | examined (06, 08, 13); method computed here | 192 kHz interface; reuses A1's session |
| 7 | A4 | What does the R26 pass above 90 kHz? | examined (08) | 768 kHz ADC |
| 8 | A2 | Do shorter shaped words change anything on the R26? | examined (06, 08) | 768 kHz ADC |

## 2. What cannot be answered without an analog capture

No file, null or digital capture can say anything about these. They happen after the last digital word.

| Question | Why digital evidence cannot reach it |
|---|---|
| Does 705.6k beat 352.8k on the R26 (A1)? | both rates are equally correct as numbers; only the ladder, clock and output stage differ |
| Does the uneven clock of the C19 (an UpStars streamer with a Raspberry Pi CM4 and I2S output) reach the output, or does the R26 reclock (A3)? | the words are the same; the error is in when they are converted |
| Is the −95 dB distortion at 1 kHz static, and is it the ladder or the output stage (A5)? | it is a property of the resistors and amplifiers |
| What leaves the R26 above 90 kHz (A4)? | the analog filter is unknown |
| Do shorter words change the ladder's behaviour (A2)? | the model says no; only the ladder can contradict it |

Everything else in the research that was marked "open" is either answerable from files, or a listening question, or decides nothing for this chain (§8).

## 3. What the host can and cannot play

Read in the host's source ([`host/engine`](../../../../host/engine/README.md)). The settings are keys of `host.toml`, explained in [`host.example.toml`](../../../../host/engine/crates/zeeflow-host/host.example.toml).

| Assumed by the plan | Fact |
|---|---|
| raw 705.6k test files | **Not playable.** The loader takes FLAC at 44.1, 48, 88.2, 96, 176.4 and 192 kHz only. No experiment below needs one |
| files passed unchanged to the R26 | `filter = "none"`, `dither = "none"`, no `processes`, volume 0 dB |
| 16- and 20-bit words | `bits = 16` or `bits = 20` |
| flat TPDF dither | `dither = "triangular"`; the shaper of this plan is `"slope-15"` |
| the same music at 352.8k and at 705.6k | `format = "pcm384"` or `"pcm768"`; also a choice in the player |
| exact words known afterwards | the dither is the same in every run, so two plays of one file give the same words |

**Safety.** At 0 dB with no limiter the DAC gets the full level: the amplifier must be off and unplugged.

## 4. Experiments without an instrument

### F2. The right-sized filter against the million-tap one (rank 1)

- **When.** Only if the short filter is wanted: we decided against adding it for now (2026-12-22; [recipe](../02-fir-design-long-filters/short-filter-recipe.md)).
- **Claim.** C1 (12,207 taps, Kaiser β 28, flat to 21,017 Hz, stop from 22,050 Hz) equals our million-tap filter below 21 kHz, with 8.7 ms of latency instead of 743 (topic 02). The two differ on purpose from
  21.02 to 22.05 kHz: C1 keeps that band, the long filter cuts it, so C1 does not apodize.
- **What is still missing.** The same through our own convolver, with the two regions separated.
- **Procedure.**
  1. Take ten 44.1k tracks, 30 s from the middle: five with the most level at 21 to 22 kHz in topic 04's census, five at random.
  2. Take the host's own million-tap filter ([long sinc](../../../dsp/long-sinc.md), `Fir.taps` of the design). Generate C1 with topic 02's `scripts/c1_taps.py <file>` (DC gain 16, as the convolver expects).
  3. Run both through the host's convolver, ratio 16, one channel at a time: `cargo run --release --example resample -- IN OUT --from 44100 --to 705600 --taps FILE` in `host/engine/crates/dsp-convolver`. It reads and writes 64-bit floats. A 32-bit file would stop the null near −200 dBFS.
  4. The delay of both filters is taken off already, so the outputs line up. Subtract.
  5. Report rms and peak of the difference in 0-21.0 kHz, 21.0-22.05 kHz, 22.05-24.1 kHz and above, relative to the track.
- **Pass:** below −240 dB in 0-21.0 kHz on every track. **Fail:** anything above −200 dB there. Between the two, look for a tap or alignment error first. The first version's threshold of −140 dBFS was a guess, far too loose:
  a wrong design passes it.
- **Expected in 21.0-22.05 kHz:** the track's own content there, −60 to −110 dBFS rms. That is the real choice between the filters, and L1 tests it.
- **Smallest valid version:** one track with content at 21.5 kHz, 10 s, one channel.
- **Mistakes to avoid:** aligning by eye or by correlation; comparing after the noise shaper, whose noise hides the answer.

### D1. The words at the receiver (dropped as a step; the procedure is kept for debugging)

- **Claim.** What the host computes is what the receiver writes to its output, bit for bit.
- **Tap point.** [`target/receiver/src/receiver.cpp`](../../../../target/receiver/src/receiver.cpp), the one call `sink_.write(buf_.data(), bytes)`. A test build of the sink also appends the same bytes to a file in memory, or keeps a SHA-256 per second of audio.
- **Procedure.**
  1. Play `11-words-all-bits-stereo.flac` (`scripts/make_signals.py`): 20 s, left and right different, all 24 bits moving, two seconds of digital silence with one frame at −1 dBFS in the middle, + left and − right. The whole flow: player, host, receiver.
  2. Host at 0 dB with filter, dither and `processes` off, amplifier unplugged. The words sent are then the words of the file.
  3. Find the first block of the file in the capture, compare word for word to the end.
  4. For a play with filter and shaper: capture it twice. The dither is the same in every run, so the captures must be equal.
- **Pass:** zero differing words. **Fail:** any difference. A constant shift, a swap of channels or a missing block each has its own pattern.
- **Prove the check can fail:** flip one bit of the captured copy and run it again.
- **Smallest valid version:** one play.
- **Cannot show:** the I2S wires after the receiver's buffer. A5's fit would.
- **When:** once, and again when the output path changes.

### F1. Rounding error of our convolver (rank 2)

- **Reduced from the first version.** The wrap-around question is closed by reading: with the block and kernel lengths our convolver uses, circular wrap-around
  cannot occur.
- **Claim left.** Topic 10 measured about −310 dBFS rms on other FFT libraries. For ours, [Resampling engine](../../../dsp/resampling.md) gives −292 dB as the worst error of its test cases; the dependence on position is still to be checked.
- **Procedure.** Direct polyphase convolution in 80-bit long double, same taps: about 65,500 products per output sample. Compute 4,000 outputs: 1,000 each side of a hop boundary, 2,000 elsewhere. Inputs: full-scale noise; one impulse just before and one just after the boundary; a 20 kHz tone that starts and stops.
- **Pass:** rms error below −300 dBFS and no dependence on position. **Fail:** above −280, or a step at the boundary.
- **Cost:** 260 million products per input, seconds of CPU.
- **Smallest valid version:** the noise input.
- **If it fails**, repair the convolver before F2.
- **Worth it because** F2 leans on the same code. For an exact reference, [the adjustable convolver](../../../dsp/convolver.md) has a mode with exact sums.

### L1. Is any filter difference heard? (rank 3)

- **Question.** No blind, powered test of long against short filters at a fixed passband was found in any language searched (topic 05).
- **No change of the host needed.** Render every variant to 176.4 kHz, 24-bit FLAC, and play the files with `filter_hires` set to a filter that passes everything to about 88 kHz, or to `"none"`, so the difference baked into the file survives. Same length, start and level by construction, so no
  switch, no latency difference and no volume match.
- **Making the files.** The program of F2 with `--to 176400` and taps made for that rate, then `cargo run --release --example requantise -- IN OUT --rate 176400 --bits 24` in `host/engine/crates/dsp-dither` (triangular dither). Apply one common gain so that no variant passes −1 dB true peak.
- **Order,** each step only if the one before was heard:
  1. positive control: 0.5 dB at 10 kHz (topic 05);
  2. sample-and-hold like at 44.1k (−3 dB at 20 kHz, images kept to 88 kHz) against the million-tap filter;
  3. C1 against the million-tap filter, on the tracks with the most content at 21 to 22 kHz;
  4. linear against minimum phase, same passband.
- **One trial:** two tracks in a playlist, order drawn by a script with a fresh fair coin for every trial, key hidden; the listener names the processed one. Order and answer are both logged. Stopping and error rates: `listening-statistics.md` §3.
- **Report** the anytime-valid limit, not the ordinary one: 20 right of 40 after free stopping still allows a difference heard on 45 % of trials.
- **Smallest valid version:** the control and pair 2. If pair 2 is not heard, stop: the others are smaller.
- **Power, honestly:** each pair at 80 % gives 64 % to pass two in a row and 51 % for three.
- **Needs** a listener in the room, amplifier on.

## 5. Analog: common set-up and instrument

**Instrument.** The cheapest adequate one depends on the question.

| Instrument | Answers | Does not answer | Why |
|---|---|---|---|
| A 192 kHz USB interface with a line input above 5 V rms, for example Focusrite Scarlett 2i2 4th gen: +22 dBu, 115.5 dB(A), $225 on its maker's page [focusrite-2i2] | A1, A3, A5 | A4, the ultrasonic half of A2, the R26's noise level | its noise is 9 to 13 dB above the R26's, but lines and code errors are found by longer or repeated captures: the C19 line needs 0.03 s |
| **Universal Audio Volt 1** (first version or Gen 2, not yet told apart): 192 kHz, line input +22 dBu, 111 dB(A) and −102 dB THD+N, or 119 and −108 for Gen 2, by its manuals [volt-1] | A1, A3, A5, **one channel at a time** | the same as above | one line input only (its pair of rear TRS jacks are outputs), so left and right are captured in turn; the first version is about 4.5 dB noisier than the Scarlett, so averages run about three times longer. Response above 20 kHz not stated; none of the three needs it |
| **Cosmos ADC DM**, 499 euro at the shop read [audiophonics-dm] | all five | above 384 kHz | reads the R26's noise 0.8 to 1.9 dB high; response to 320 kHz |

**Start with a Volt 1 or another 192 kHz interface.** The Volt 1 needs one XLR female to 1/4" TRS cable (its XLR contacts go to the microphone input). Buy the Cosmos only if A4 or A2 is wanted.
One channel at a time is enough for all three: A1 and A3 compare captures of the same channel, and A5 fits each channel's ladder by itself. Finish every rate and file on one channel before moving the cable. Its own distortion is only 7 dB (first version) to 13 dB below the R26's
at 1 kHz, so check (3) below is not optional. Details: `instruments-and-floors.md`.

**The whole flow.** Test files are tracks: player, host, receiver, R26.

**Safety.** Speaker amplifier off and its cable unplugged from the R26 while the ADC is connected. Host at 0 dB for the capture, back to its usual level afterwards. Peaks at or below −1 dBFS.

**Connections.** R26 XLR out to the ADC's balanced line input, in the lowest range that holds 5 V rms. ADC to a laptop on battery or the measuring computer.

**A0, checks in every session.** (1) Input shorted: the ADC's own noise. Never take the *DAC's* floor from digital silence: some DACs mute it (HiFiMan's EF400 does below about −130 dBFS, topic 08; the R26 is unknown). Use a −60 dBFS tone. (2) The first file repeated last: agreement within 0.05 dB. (3) The same file with the ADC one range less sensitive: the DAC's products keep their level relative to the
tone, the ADC's own change. On an interface without ranges, put a passive 6 dB pad in the cable instead. This matters more than the maker's figure, because the Cosmos's chip can cancel its own 2nd and 3rd harmonics [es9822pro], a setting that holds at one level only.

**Counts as a difference:** more than three times the spread between repeated captures, the same way in both channels (captured in turn if need be).

**Files:** `scripts/make_signals.py <folder>`, 24-bit FLAC. Settings: `fft-measurement-practice.md` §7.

## 6. Analog experiments

### A1. Output rate (rank 4; first of the analog five)
- **What is known.** At 48k NOS a 20 kHz tone's error is −55 dB, 36 dB worse than at 1 kHz. Topic 08 shows by exclusion that this excess is **dynamic**: a fixed code error could be at most about 5 dB worse there. Its mechanism is unknown. Nothing published covers the R26 at 352.8k or above.
- **Why two tones.** With one treble tone the lines in the audio band vanish at a high rate by arithmetic alone, because its harmonics no longer fold. That would look like a success whatever the DAC does. The products of 19+20 kHz at 1 and 18 kHz stay in band at every rate, so they show whether the error itself shrinks.
- **Claim.** It shrinks, because each step between samples is smaller: about half the size at 705.6k as at 352.8k, and an eleventh of that at 48k for a 20 kHz tone.
- **Procedure.** One channel. Play `04-twin`, then `02-tone-997Hz` at −1 and −60 dBFS, through C19 as `pcm768`, then as `pcm384`; repeat the first rate at the end. Read the lines at 1 and 18 kHz, and the 997 Hz tone's harmonics and noise. Then the other channel.
- **What each outcome means,** 705.6k against 352.8k:

| Products at 1 and 18 kHz | 997 Hz tone | Meaning |
|---|---|---|
| more than 3 dB lower (6 dB if it is slewing) | same | the dynamic error shrinks with the step: 705.6k earns its place |
| within 3 dB | same | timing skew, a static error or the interface's own floor: 352.8k is as good. Check (3) of A0 tells the last apart |
| 3 dB higher or more | higher at −1 or −60 dBFS | a cost per switching: the lower rate wins |

- **Refutes the claim:** the second or third row. The first version predicted "within 3 dB" as the success case; that rested on a static error.
- **44.1k row, wanted but optional:** the same twin tone with the filter off (§3) measures how much oversampling helps this DAC at all. No published twin-tone figure for the R26 in NOS is known here, and L7's 48k tone is no substitute.
- **Smallest valid version:** the twin tone at both rates, one channel, with A0's check (3).
- **Mistakes to avoid:** crediting the vanished lines of a single tone to the DAC; judging by SINAD at 1 kHz; reading the 21 kHz product, which lies outside the band the interface specifies.

### A3. C19's clock (rank 5)
- **Claim.** Lines round a 10 kHz tone at 705.6k, the largest in band at 1.03 kHz, −119.2 dBc; none at 768k (topic 08, model). It assumes the ladder latches once per word clock and that the R26 has no clean-up loop, which is known second hand only.
- **Procedure.** `03-tone-10kHz` at 705.6k through C19. Controls: a 48k-family 10 kHz tone (768k) through C19; the first file through a streamer whose clock has no such divider, such as the Holo Audio Red.
- **Confirms:** the line within 3 dB of prediction, absent in both controls. **Refutes:** no line at −130 dBc: the R26 reclocks, and no receiver's clock pattern matters on this DAC.
- **Smallest valid version:** the 705.6k capture, 3 s, one channel: both channels share the clock. Through a first-version Volt 1 the line needs about 0.1 s.
- **Changes:** little that can be heard. It settles whether the receiver's clock counts at all.

### A5. Is the low-frequency distortion a fixed function of the code? (rank 6)
- **Scope.** Only the part of the error that does not depend on frequency: the −95 dB at 1 kHz. The treble excess is dynamic (A1), and no table of levels can remove it.
- **Claim.** Static ladder errors explain the 95 dB. A shaper that knows them would gain up to 23 dB at full scale, 5 at −20 dBFS, nothing at −60 (model, topic 08). On another maker's 16-bit ladder, hardware gained 12 dB at 99 Hz and 3 dB at 999 Hz (topic 06).
- **Worth, at real listening levels: small.** With the volume at −16 dB, a usual level here, music sits where the model gives a few dB or nothing, and nothing in the treble. Run it for the knowledge and because it rides on A1's session.
- **Procedure.** `measuring-the-ladder.md` §4, one channel at a time. Capture `12-noise-2k-on-37Hz`, `02-tone-997Hz-1dBFS` and `09-noise-on-37Hz-a`, each three times. Fit on 12, whose noise stops at 2 kHz. Judge on the tone, then on 09.
- **Confirms:** on file 12 the residual falls to the spread between repeated captures, and the correction explains the tone's harmonics to 10 dB below their level. **Refutes:** the residual stays on file 12: even the low-frequency error is dynamic, and no table helps. A residual left only on 09 is the treble part and refutes nothing.
- **Then read the largest steps** in the fitted levels at the middle and at the quarter points of the range. They name the ladder (topic 08): middle about twice the quarters, plain binary; all alike, top two bits segmented; quarters large and middle small, sign-magnitude; none stands out, trimmed or more segments, so look at the eighths.
  For scale, two HiFiMan ladders of plain-binary behaviour show 56 to 89 ppm at the middle, the R26's published linearity allows about 1.
- **Tested on synthetic DACs** (`scripts/low_band_fit.py`): with a first-version Volt 1's noise and a −55 dB dynamic treble error added, the low-band fit still reached the noise and gave every one of these steps within about 1 ppm.
- **Interface's share:** a smooth curve found at −102 dB or below may be the Volt 1's own. A ladder's step pattern cannot be.
- **Then** repeat the fit on a capture from the end of the session. If the weights moved by more than a few ppm, a table is useless even if the fit was good.
- **Mistakes to avoid:** judging only on a second noise file, which a wrong structure passes; asking for a fixed "10 dB improvement", which a true structure cannot always give in one capture (§4 there).

### A4. Response above 90 kHz (rank 7)
- **Claim.** Up to 90 kHz the R26 follows the hold curve with one pole at about 92 kHz on top; beyond is unknown (topic 08).
- **Procedure.** The images themselves are the probe: a 20 kHz tone at 352.8k leaves images at 332.8 and 372.8 kHz of known level, at 176.4k (files passed unchanged, §3) at 156.4 and 196.4 kHz. With tones at 5, 10, 15 and 20 kHz this gives the response at sixteen points without a wideband file.
  If A2 is run, its 16-bit noise gives the whole curve from 50 to 320 kHz at once.
- **Gives** a curve, or "nothing above x kHz". It decides whether ultrasonic level needs a limit for the amplifier.
- **Smallest valid version:** 20 kHz at 352.8k, images read at 332.8 and 372.8 kHz.

### A2. Word length and shaper (rank 8)
- **Claims.** At 24 bits our shaper's noise cannot be seen on this DAC. At 16 to 20 bits it raises the ultrasonic band and leaves the audio band alone; topic 08's model predicts little change of the ladder's own error.
- **Settings:** `bits` (§3). Flat TPDF is not needed: the 24-bit shaper is the reference.
- **Procedure.** `02-tone-997Hz` at −20, −60 and −90 dBFS with 24- and 16-bit shaped words. Read harmonics and noise to 20 kHz.
- **Prediction:** no in-band difference beyond 0.2 dB. **Refutes:** in-band noise or harmonics that rise with the 16-bit version: the ladder mixes shaped noise down, and stronger shapers are ruled out for it.
- **Ranked last** because topics 06 and 08, now examined, both advise leaving the 24-bit shaper as it is, and the likely result changes nothing.

## 7. What each result changes

| Result | Change |
|---|---|
| F2 passes | the short filter can be offered; it saves 734 ms and most of the convolver's work. The default is chosen after L1 |
| L1, pair 2 not heard | no filter choice in this research can be heard here; choose by latency and cost |
| A1: 352.8k equals 705.6k | a lower rate is free |
| A1: 352.8k is better | the error grows with each switching; lower the R26's rate |
| A3: no line | the R26 reclocks; receiver clock work ends for this DAC |
| A5: static and stable | a table-based shaper is possible; its worth at listening levels is a few dB |
| A5: not static even below 2 kHz | ladder-aware ideas in topics 06, 08 and 13 end for this DAC. For treble they have ended already |

## 8. Dropped, answered, moved

**Answered since the first version**
- Wrap-around in the convolver: impossible by construction (F1).
- Library census: done by topic 04 on 164 tracks. 70 % show no band edge below 22.0 kHz, 20 % an edge below 21.5 kHz, 40 % pass HQPlayer's "over 10" count. A second library would generalise it and change nothing here.
- HQPlayer's behaviour (adaptive "clean" filters, Apod counter): needs a running HQPlayer, which this plan does without.

**Dropped, with the reason**
- **D1, the words at the receiver**: both ends are our own code, each checked on its own, with TCP between them. The procedure in §4 is there if a fault ever points at the path.
- **F3, headroom per track, and L2, limiter against lower level.** The usual volume is −16 dB. The library's worst true peak is +4.8 dB (topic 11), so nothing reaches full scale below about −5 dB on the volume control. A per-track gain is not planned.
- **DSD output** (07, 09): the R26's DSD input measures 68 dB against 95 for PCM [l7-r26].
- **Alias separation and line detection** (13 P1, P7): expected audible value nil by its own topic; revisit only if someone wants to publish it.
- **Blind fingerprint of a recording's ADC filter** (04, 12): decides nothing in playback.
- **Analog null of two filters, two-ADC cross-spectrum, injected ultrasonic noise, separate carry test:** as before.
- **MQA stripping, headphone-DAC headroom:** no file pair; decides nothing for this chain.

**Moved to unit tests:** de-emphasis, crossfeed at 705.6k, limiter curve, integer phases in tone generators (15).

## 9. Where each proposal went

| Topic | Its proposals | Here |
|---|---|---|
| 01 | jitter per output format; start and end extrapolation | A3; dropped |
| 02 | C1; C5 | F2; L1 |
| 03 | wrap-around; "-2s" equivalence | answered; F2's program can null it in the same run |
| 04 | A census; B fingerprint; C edge null; D-H | done; dropped; done as a model, F2 repeats it on our code; L1 |
| 05 | blind tests; ripple threshold | L1 |
| 06 | E1-E4; E5, D3 | A2; A5 |
| 07 | DSD modulators on music and on a DAC | dropped |
| 08 | E1; E2, E5; E3; E4; C19 lines; E6 | A1; A2; A4; A5; A3; dropped |
| 09 | probes of a running HQPlayer | dropped |
| 10 | exact transform as reference | F1 (small form) |
| 11 | per-track guard, real-chain scan, limiter | dropped (F3, L2) |
| 12 | X1, X2, M1, M2, D1 | done; dropped; dropped; done; unit test |
| 13 | P1; P2; P4; P5; P3, P6, P7, P8 | done; A5; L1; F2; dropped or waiting on those |
| 15 | exact convolver as test reference; count of changed words; integer phases | F1; not planned; unit test |
