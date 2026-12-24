# Recipe: a short filter for 44.1 and 48 kHz sources

`Status: built by us, not measured` (the taps and their figures are computed; no listening test).

**What it is.** 12,207 taps instead of about a million, for 44.1 and 48 kHz sources. Below 21 kHz the output is the same as that of a million-tap filter cut at 21,025 Hz (−279 dB
on a flat source, computed). From 21.02 to 21.5 kHz it keeps most of what sinc-Mx cuts. The full specification, response and trade-offs are in
[`candidates-and-open-questions.md`](candidates-and-open-questions.md) C1; the other choices of edge and depth are in the same section.

**What it changes in use.** The filter's own delay falls from about 743 ms, for a million taps at 705.6 kHz, to 8.7 ms, and the convolver can work in much smaller blocks (16,384 frames instead of a million), so a play starts sooner.

## 1. Make the taps

```bash
cd docs/research/dsp/02-fir-design-long-filters/scripts
python3 c1_taps.py /var/tmp/c1-taps.f64      # numpy, scipy; x86 (80-bit long double)
```

It writes 12,207 little-endian doubles with a DC gain of 16, the usual scaling for a ×16 kernel. Their sha256 must be
`8e822eaf1ead6030cdc17edffb547fb88cef52a6dd7cd6dfcf3b9a064fd8f946`. The same table serves 44.1 → 705.6 kHz and 48 → 768 kHz.

**Checked:** through an FFT convolution (×16), five tones from 100 Hz to 21 kHz
come out within −282 dBFS rms of the ideal, at the expected delay (`scripts/out/c1_taps.out`; `--check` repeats it).

## 2. Add it to your program

Load the table from a file; do not compute it at run time, and compare its sha256 with the one above. It is for a ratio of 16 only (44.1 to 705.6 kHz, 48 to 768 kHz):
refuse any other ratio with an error, never play without a filter in silence. Position and delay follow from the tap count.

## 3. Check it before it is offered

1. The null against sinc-Mx on files: experiment F2 in [`../14-measurement-and-experiments/experiment-plan.md`](../14-measurement-and-experiments/experiment-plan.md) §4.
2. With any other filter chosen, the output must not change by one bit.
