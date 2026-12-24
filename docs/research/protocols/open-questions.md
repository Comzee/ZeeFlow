# Open questions, and what could not be read

## Open

1. **Is the 200 ms repair the tail of the burst?** Both kernel timers fit, and our figures fit them. A packet capture of one slow answer would decide it, and show which timer it was. → [buffering](buffering.md#why-a-repair-takes-about-200-ms-and-what-could-shorten-it)
2. **Does a lower `rto_min` help without harm** at 768 kHz, with pacing on?
3. **How many wake-ups does a target save with TCP bursts against UDP?** Roon reports a gain without numbers. We have only our own side: about 30 wake-ups a second.
4. **How far apart may rooms be before it is heard?** The systems choose between 0.1 and 10 ms, and none cites a test.
5. **How large must a home's buffer be?** Every maker gives a value, none a distribution of delays. Idea 2 in [lessons](lessons-for-zeeflow.md) would collect one.
6. **Which DACs make noise when DSD stops,** and is a stretch of DSD silence before the stop always enough? Only workarounds were found, no list.
7. **Does any of these transports sound different** with the same bits and the DAC's own clock? No controlled test was found ([what matters](../../concepts/what-matters.md)).

## What could not be read

| What | Tried | Used instead | Matters? |
| --- | --- | --- | --- |
| AES67 itself | sold by the AES | Wikipedia, RAVENNA's papers, [our notes](../engineering/network-transport.md) | little |
| IEEE 1722, 1722.1, 802.1AS | sold by the IEEE | encyclopedia, a public Avnu presentation, GStreamer's documentation | little |
| The full Milan specification | free, but behind a form; two older direct links are dead | Avnu's paper and presentation | little |
| AirPlay 2 | not published. Of the main analysis site, some pages were readable in an archive; the page on real-time audio was not | Shairport Sync's documents | for a receiver, yes |
| RAAT and NAA on the wire | not published; not sought in any other way | public posts by their authors | no: we do not need to speak them |
| Current page on RAAT | loads only with scripts | archived copy of 2023 | the figures may have changed since |
| Forum threads on audiophilestyle.com about NAA | refused automated reading | the same author's posts in Roon's forum | some history is missing |
| Dante's clock FAQ at audinate.com | refused automated reading | Audinate's user guide and network guide | no |
| How speaker groups in Google Cast and Sonos keep step today | not published, or not found | patents for Sonos | for multi-room only |
| Meyer Sound's AVB overview | address dead | Avnu's paper | no |

None of these systems was run for this topic. Statements about code are from reading it, at the state of the main branch on 2026-12-23.
