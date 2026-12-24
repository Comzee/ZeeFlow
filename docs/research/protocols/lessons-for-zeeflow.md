# What ZeeFlow can learn

ZeeFlow v1 is specified in [zeeflow-v1.md](../../../protocol/zeeflow-v1.md). This page compares it with the field and lists ideas. "Ours" marks an idea or a combination we have not seen described elsewhere; "from X" names the source. **Except for number 10, none is built or tried.**

## The same as others

| ZeeFlow v1 | Also found in |
| --- | --- |
| the DAC sets the pace, the target asks | PulseAudio; an earlier protocol by Roon's designer; HTTP players in effect |
| a smallest request, so that the target sleeps between bursts | PulseAudio's `minreq` |
| finished samples, no decoder in the target | Roon, Snapcast (PCM or FLAC) |
| TCP with a buffer longer than its repair | Roon since 2017, Snapcast, Sendspin |
| one stream for a whole queue of tracks at one rate | Sendspin |

What we saw nowhere else: a checksum of the samples at both ends as a routine check, and the rule that the wire carries no volume.

## Possible with v1 today

**1. A deep queue with a quick start** (from Roon). Ask as fast as the host answers until 5 to 10 s are there; begin to play at 0.3 s. It survives Wi-Fi and a busy host. Price: stop, skip and volume in the host are heard late, until idea 5 exists. The host must be faster than real time and must not pad with silence.

**2. Choose the queue by measuring** (from Sendspin, adapted). Keep the distribution of the time from REQUEST to the last byte, and the lowest fill of the queue in each minute; show the *worst one in a thousand*, not the mean. If the worst answer took 209 ms, 300 ms is a thin margin and 400 a fair one. The target can print a suggestion.

**3. Shorten TCP's repair** (ours, from the kernel's documentation). Lower `rto_min` for the target's address, and switch off slow start after idle, or each burst starts slowly ([details](buffering.md#why-a-repair-takes-about-200-ms-and-what-could-shorten-it)). Try it with artificial loss before believing it.

**4. Announce the target by DNS-SD** (from Sendspin, Snapcast, AirPlay). The target announces, the host connects, as now. Texts: `txtvers=1`, name, highest rate. Print the address as well, because multicast fails in many homes. No change on the wire.

## For a version 2

**5. Drop from a position** (from Sendspin and PulseAudio). A message "discard everything from frame N on". The target answers with the first frame it really could drop, since the driver's own queue is out of reach. Then a skip, a seek, a stop or a new EQ setting is heard after the driver's queue, however deep the buffer.
It is what makes ideas 1 and [RAM preload](../../concepts/ram-preload.md) comfortable to use.

**6. Number the frames** (from Songcast and PulseAudio). A 64-bit number of the first frame in AUDIO, and the number of the frame now being played in REQUEST. It serves idea 5, gives an exact position without arithmetic on fill levels, and lets both ends notice at once when they disagree. AUDIO's 4 reserved bytes are too few for 64 bits; 32 bits last 93 minutes at 768 kHz (computed) and would have
to wrap.

**7. Hold** (from Roon and SlimProto). On pause the target stops its output, keeps the queue, and sends "still here" once a second in place of a request. Resume is immediate. v1's 2 s limits forbid this today.

**8. A no that says what would work** (from Sendspin, SlimProto, UPnP). A refusal with the list of rates and formats, in order of preference. The host then never guesses.

**9. Report underruns** (from Roon, SlimProto). A running count in REQUEST. The person looks at the host's screen, not at the target's log.

**10. Silence that belongs to the format** (from the DoP standard, Squeezelite). Already in the [specification](../../../protocol/zeeflow-v1.md#dsd-silence-is-not-zero), and built for our ALSA output: gaps in native DSD are 0x69, and DoP is recognised by its 32 markers and filled with marked silence. DoP needs no format number of its own.
Still open: our timed-release output does not look for the markers and fills a gap in DoP with zeros; and all of it waits for a test on a real DAC.

**11. Features are chosen, not assumed** (from Sendspin). HELLO offers a set of features, READY repeats those accepted, and only these are used. The version number changes only when the basic messages do.

If only one thing is built, take 5 with 6: they remove the reason for keeping the buffer short.

## Not worth copying

| Idea | Why not here |
| --- | --- |
| dropping or repeating samples; resampling to follow a clock | the reason ZeeFlow exists is not to need it |
| PTP or time stamps | one DAC has nobody to be in step with |
| a model of the DAC's clock in place of requests | elegant for many rooms; for one it moves work into the host and gains nothing (f) |
| redundant packets, own repair over UDP | useful below 100 ms of buffer; we have more |
| volume on the wire | a protocol that cannot set a level cannot make a loud mistake |
| decoding in the target | more code beside the DAC; the traffic saved is not a problem on a wire |
| logic sent to the target at run time | the target should run only what was checked when it was built |
