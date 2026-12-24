// SPDX-License-Identifier: GPL-2.0-or-later
//
// ZfreleaseOutputPlugin.cxx: an MPD output that plays into the timed-release module's ring, /dev/zfrelease.
//
// MPD's `audio_output { type "zfrelease" }`. It is a producer of the module's feed contract (target/driver/include/zfrelease.h and
// CONTRACT.md beside it): PCM goes into the ring the module maps to user space by plain stores and one release store of `wr` per
// write. No ALSA, no sound card, no system call per write, no mixer of its own. userland/Dockerfile copies this file and
// zfrelease.h into MPD's source tree and adds the output to its registry. It is compiled into MPD, so it is under MPD's licence.
//
// How an MPD stream maps to the contract:
//   Open(format)   the device is opened once and kept (a close would stop the module's clocks, an ioctl STOP parks them: idle_clocks).
//                  The format becomes S32, 2 channels, at the stream's own rate when the module offers it; a rate it does not
//                  offer becomes the highest it does below it (same family first), and MPD resamples. `max_rate` is a ceiling on top of
//                  that: a stream above it becomes the highest offered rate at or below it of the same family (88.2k, 176.4k and
//                  DSD to 44.1k, 96k and 192k to 48k with max_rate "48000"); a stream at or below it is untouched. A stream MPD
//                  resamples is asked for in 24 bits (the 24 bits go in the top of the module's 32-bit sample, the low 8 are
//                  zero); a stream at its own rate goes through as S32, every bit of the source kept. With `decimate "yes"` an
//                  88.2k, 96k, 176.4k or 192k stream that is to play at 44.1k or 48k is not resampled by MPD: MPD hands it over
//                  at its own rate and this output decimates it with the integer filters of decimator/ (SPEC.md there: one
//                  linear-phase FIR per rate, exact integer sums, TPDF dither to `decimate_bits`), in MPD's output thread. Then:
//                  wr = 0, START (start_frames = the lead), generation_seen = generation, and the lead (two refill periods of
//                  silence, the module's default start level) is written. The module is ARMED and plays nothing of the ring yet.
//   Play           frames go in at the write index and wr is published. On top of the lead the output holds `buffer_ms` of audio,
//                  and never writes past rd + the ring (the contract's bound: frames the module may still read are not overwritten).
//                  A stream that ran dry (the fill below one period) gets its lead again before the next frames. A stream that
//                  was stopped (Drain, Cancel) is armed again by the next Play.
//   Delay          how long until there is room: MPD waits there, so a command can interrupt the wait. A module that reports
//                  FAILED, or whose rd has not moved for 2 s while the ring is full, ends the wait: Play then throws and MPD
//                  closes the output and opens it again.
//   Drain          STOP with drain (the module plays what is below wr).
//   Cancel         STOP without drain (a seek, a pause or a stop drops what is queued).
//   Close          STOP without drain. The descriptor stays open.
//
// Waiting is on time only (the contract: no wakeup crosses to the refill CPU and none comes back). MPD must not run on the module's
// refill CPU: the image starts it under taskset and the boot line isolates that CPU; Open refuses a thread that may run there.
//
// Built without decim.h beside it, the output leaves those rates to MPD's resampler too, and says so in the log.

#include "ZfreleaseOutputPlugin.hxx"
#include "../OutputAPI.hxx"
#include "../Error.hxx"
#include "lib/fmt/RuntimeError.hxx"
#include "lib/fmt/SystemError.hxx"
#include "pcm/AudioFormat.hxx"
#include "util/Domain.hxx"
#include "Log.hxx"

#include <atomic>
#include <cerrno>
#include <cstdint>
#include <cstring>
#include <string>

#include <fcntl.h>
#include <sched.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

#include "zfrelease.h"

#if __has_include("decim.h")
#define HAVE_DECIMATOR true
extern "C" {
#define _Alignas alignas /* decim.h is C11 */
#include "decim.h"
#undef _Alignas
}
#else
#define HAVE_DECIMATOR false
struct decimator { uint32_t side = 0, decim = 1; uint64_t clipped = 0; };
struct filter_spec { uint32_t in_rate, out_rate; };
static constexpr size_t N_FILTERS = 0, MAX_SIDE = 1;
static constexpr filter_spec FILTERS[1] = {};
static int decim_init(decimator *, uint32_t, unsigned, double, uint64_t) noexcept { return -1; }
static size_t decim_process(decimator *, const int32_t *, size_t, int32_t *) noexcept { return 0; }
#endif

static constexpr Domain zfrelease_domain("zfrelease");

static constexpr unsigned LEAD_PERIODS = 2;   /* the module's own default start level; four made the time from play to sound 0.2 s longer */
static constexpr unsigned PAIR_TRIES = 1000;          /* reads of the rd/rd_ns pair before rd is taken alone */
static constexpr size_t DECIM_IN = 4096;              /* most source frames decimated in one Play */
static constexpr uint64_t STALL_NS = 2000000000ull;   /* rd not moving this long with the ring full: the module has stalled */

template<typename T>
static T LoadAcq(const T &v) noexcept {
	return std::atomic_ref<T>(const_cast<T &>(v)).load(std::memory_order_acquire);
}

template<typename T>
static void StoreRel(T &v, T x) noexcept {
	std::atomic_ref<T>(v).store(x, std::memory_order_release);
}

static uint64_t NowNs() noexcept {
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return uint64_t(t.tv_sec) * 1000000000ull + uint64_t(t.tv_nsec);
}

class ZfreleaseOutput final : AudioOutput {
	const std::string device;
	const unsigned buffer_ms;
	const unsigned max_rate; /* 0: no ceiling */
	const bool decimate;     /* 2x and 4x streams go through decimator/ here, not through MPD's resampler */
	const unsigned decimate_bits;
	const double decimate_atten_db;

	int fd = -1;
	struct zfrelease_info info{};
	struct zfrelease_ctl *ctl = nullptr;
	uint8_t *ring = nullptr;

	bool armed = false;
	bool decimating = false; /* this stream comes at source_rate and goes through dec */
	uint32_t source_rate = 0;
	decimator dec;
	int32_t dec_out[2 * (DECIM_IN / 2 + 1)];
	bool pad24 = false; /* MPD hands S24_P32 (a resampled stream): shifted into the top 24 bits on the way into the ring */
	std::atomic_bool interrupted{false};
	uint32_t rate = 0, generation = 0;
	uint64_t ring_frames = 0, period_frames = 0, lead = 0, max_fill = 0;
	uint64_t wr = 0;
	mutable uint64_t pos_max = 0;
	mutable uint64_t rd_last = 0, rd_moved_ns = 0; /* the module's rd as last read, and when it last moved (or the stream was armed) */

public:
	explicit ZfreleaseOutput(const ConfigBlock &block)
		:AudioOutput(0),
		 device(block.GetBlockValue("device", ZFRELEASE_DEV)),
		 buffer_ms(block.GetPositiveValue("buffer_ms", 250U)),
		 max_rate(block.GetBlockValue("max_rate", 0U)),
		 decimate(block.GetBlockValue("decimate", false) && HAVE_DECIMATOR),
		 decimate_bits(block.GetBlockValue("decimate_bits", 18U)),
		 decimate_atten_db(double(block.GetBlockValue("decimate_atten_db", 0U))) {
		if (!HAVE_DECIMATOR && block.GetBlockValue("decimate", false))
			LogWarning(zfrelease_domain, "built without the decimator: MPD's resampler does its rates");
		if (decimate && decim_init(&dec, 96000, decimate_bits, decimate_atten_db, 1) != 0)
			throw FmtRuntimeError("decimate_bits is 16, 18, 20 or 24 and decimate_atten_db 0 to 60 (got {} and {})",
					      decimate_bits, decimate_atten_db);
	}

	~ZfreleaseOutput() noexcept override {
		if (ring != nullptr)
			munmap(ring, info.ring_map_bytes);
		if (ctl != nullptr)
			munmap(ctl, ZFRELEASE_CTL_BYTES);
		if (fd >= 0)
			close(fd);
	}

	static AudioOutput *Create(EventLoop &, const ConfigBlock &block) {
		return new ZfreleaseOutput(block);
	}

private:
	void OpenDevice();
	uint32_t PickRate(uint32_t want) const noexcept;
	void Arm();
	void Halt(bool drain) noexcept;
	bool DecimatorTakes(uint32_t from, uint32_t to) const noexcept;
	uint64_t PlayPos() const noexcept;
	bool Stalled(uint64_t fill) const noexcept;
	void Put(uint64_t at, const std::byte *src, uint64_t frames) noexcept;

	void Open(AudioFormat &audio_format) override;
	void Close() noexcept override { Halt(false); }
	void Interrupt() noexcept override { interrupted.store(true); }
	std::chrono::steady_clock::duration Delay() const noexcept override;
	size_t Play(std::span<const std::byte> src) override;
	void Drain() override;
	void Cancel() noexcept override;
};

void
ZfreleaseOutput::OpenDevice()
{
	if (fd >= 0)
		return;
	int f = open(device.c_str(), O_RDWR | O_CLOEXEC);
	if (f < 0)
		throw FmtErrno("Failed to open {}", device);
	struct zfrelease_info in{};
	if (ioctl(f, ZFRELEASE_IOC_INFO, &in) < 0) {
		int e = errno;
		close(f);
		throw FmtErrno(e, "{}: ZFRELEASE_IOC_INFO", device);
	}
	if (in.abi != ZFRELEASE_ABI || !(in.formats & (1u << ZFRELEASE_FMT_S32_LE)) || in.nrates == 0 || in.nrates > 16 ||
	    in.period_us == 0 || in.ring_map_bytes < 65536) {
		close(f);
		throw FmtRuntimeError("{} is not a module this output knows (abi {}, formats {:#x}, {} rates)",
				      device, in.abi, in.formats, in.nrates);
	}
	void *c = mmap(nullptr, ZFRELEASE_CTL_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED, f, 0);
	if (c == MAP_FAILED) {
		int e = errno;
		close(f);
		throw FmtErrno(e, "{}: mapping the control page", device);
	}
	void *r = mmap(nullptr, in.ring_map_bytes, PROT_READ | PROT_WRITE, MAP_SHARED, f,
		       off_t(ZFRELEASE_RING_PGOFF) * sysconf(_SC_PAGESIZE));
	if (r == MAP_FAILED) {
		int e = errno;
		munmap(c, ZFRELEASE_CTL_BYTES);
		close(f);
		throw FmtErrno(e, "{}: mapping the ring", device);
	}
	auto *cc = static_cast<struct zfrelease_ctl *>(c);
	if (cc->magic != ZFRELEASE_MAGIC || cc->abi != ZFRELEASE_ABI) {
		munmap(r, in.ring_map_bytes);
		munmap(c, ZFRELEASE_CTL_BYTES);
		close(f);
		throw FmtRuntimeError("{}: the control page is not the module's", device);
	}
	fd = f;
	info = in;
	ctl = cc;
	ring = static_cast<uint8_t *>(r);
	std::string rates;
	for (unsigned i = 0; i < info.nrates; ++i)
		rates += fmt::format("{}{}", i ? " " : "", info.rates[i]);
	FmtNotice(zfrelease_domain, "{}: rates {}; period {} us; ring {} bytes; refill cpu {}",
		  device, rates, info.period_us, info.ring_map_bytes, info.refill_cpu);
}

/* the stream's own rate when the module offers it and it is not above the ceiling; else the highest offered rate of the same
   family below it (and not above the ceiling), else the highest such rate of any family, else the lowest offered */
uint32_t
ZfreleaseOutput::PickRate(uint32_t want) const noexcept
{
	uint32_t family = 0, below = 0;
	for (unsigned i = 0; i < info.nrates; ++i) {
		uint32_t r = info.rates[i];
		if (max_rate != 0 && r > max_rate)
			continue;
		if (r == want)
			return r;
		if (r < want) {
			below = r;
			if (want % r == 0)
				family = r;
		}
	}
	return family ? family : below ? below : info.rates[0];
}

/* the decimator has a filter from this rate to that one */
bool
ZfreleaseOutput::DecimatorTakes(uint32_t from, uint32_t to) const noexcept
{
	if (!decimate)
		return false;
	for (size_t i = 0; i < N_FILTERS; ++i)
		if (FILTERS[i].in_rate == from && FILTERS[i].out_rate == to)
			return true;
	return false;
}

void
ZfreleaseOutput::Halt(bool drain) noexcept
{
	if (!armed)
		return;
	if (decimating && dec.clipped != 0)
		FmtWarning(zfrelease_domain, "the decimator clipped {} samples: set decimate_atten_db", dec.clipped);
	struct zfrelease_stop sp{};
	sp.drain = drain ? 1 : 0;
	if (ioctl(fd, ZFRELEASE_IOC_STOP, &sp) < 0) {
		int e = errno;
		FmtWarning(zfrelease_domain, "STOP{}: {}", drain ? " (drain)" : "", strerror(e));
		if (drain) { /* a drain that timed out or failed has already stopped as drain = 0 does, or does now */
			sp.drain = 0;
			ioctl(fd, ZFRELEASE_IOC_STOP, &sp);
		}
	}
	armed = false;
}

void
ZfreleaseOutput::Arm()
{
	Halt(false);
	if (decimating) /* a new stream: no history of the last one in the filter */
		decim_init(&dec, source_rate, decimate_bits, decimate_atten_db, NowNs());
	StoreRel(ctl->wr, uint64_t(0));
	struct zfrelease_start st{};
	st.rate = rate;
	st.format = ZFRELEASE_FMT_S32_LE;
	st.channels = 2;
	st.start_frames = uint32_t(lead);
	if (ioctl(fd, ZFRELEASE_IOC_START, &st) < 0)
		throw FmtErrno("{}: START at {} Hz", device, rate);
	armed = true;
	generation = LoadAcq(ctl->generation);
	if (LoadAcq(ctl->frame_bytes) != 8 || LoadAcq(ctl->ring_bytes) / 8 != ring_frames) {
		Halt(false);
		throw FmtRuntimeError("{}: the module's ring is not the mapping's", device);
	}
	StoreRel(ctl->generation_seen, generation);
	Put(0, nullptr, lead);
	wr = lead;
	pos_max = 0;
	rd_last = 0;
	rd_moved_ns = NowNs();
}

void
ZfreleaseOutput::Open(AudioFormat &audio_format)
{
	OpenDevice();
	cpu_set_t set;
	if (sched_getaffinity(0, sizeof(set), &set) == 0 && info.refill_cpu < CPU_SETSIZE && CPU_ISSET(info.refill_cpu, &set))
		throw FmtRuntimeError("this thread may run on cpu {}, the module's refill CPU: start MPD under taskset", info.refill_cpu);
	source_rate = audio_format.sample_rate;
	rate = PickRate(source_rate);
	decimating = rate != source_rate && DecimatorTakes(source_rate, rate);
	pad24 = rate != source_rate && !decimating;
	audio_format.sample_rate = decimating ? source_rate : rate;
	audio_format.format = pad24 ? SampleFormat::S24_P32 : SampleFormat::S32;
	audio_format.channels = 2;
	ring_frames = info.ring_map_bytes / 8;
	period_frames = uint64_t(rate) * info.period_us / 1000000u;
	lead = LEAD_PERIODS * period_frames;
	max_fill = lead + uint64_t(rate) * buffer_ms / 1000u;
	if (max_fill + period_frames > ring_frames)
		max_fill = ring_frames - period_frames;
	if (max_fill <= lead + period_frames / 4)
		throw FmtRuntimeError("{}: the ring ({} frames) has no room above the lead at {} Hz", device, ring_frames, rate);
	interrupted.store(false);
	Arm();
	if (decimating)
		FmtNotice(zfrelease_domain, "open at {} Hz, {} bit, decimated here from {} Hz ({} taps): lead {} frames, fill up to {}", rate, decimate_bits, source_rate, 2 * dec.side + 1, lead, max_fill);
	else if (pad24)
		FmtNotice(zfrelease_domain, "open at {} Hz, 24 bit, resampled from {} Hz: lead {} frames, fill up to {}", rate, source_rate, lead, max_fill);
	else
		FmtNotice(zfrelease_domain, "open at {} Hz, the stream's own rate: lead {} frames, fill up to {}", rate, lead, max_fill);
}

/* the play position of the stream, in frames since START (CONTRACT.md "Steady state and the producer's pacing") */
uint64_t
ZfreleaseOutput::PlayPos() const noexcept
{
	if (!armed || LoadAcq(ctl->generation) != generation)
		return pos_max;
	uint64_t s1, rd = 0, rd_ns = 0;
	unsigned tries = 0;
	for (;; ++tries) {
		if (tries == PAIR_TRIES) { /* no pair after this many reads: rd alone, no extrapolation */
			rd = LoadAcq(ctl->rd);
			rd_ns = 0;
			break;
		}
		s1 = LoadAcq(ctl->rd_seq);
		if (s1 & 1)
			continue;
		rd = LoadAcq(ctl->rd);
		rd_ns = LoadAcq(ctl->rd_ns);
		std::atomic_thread_fence(std::memory_order_acquire);
		if (s1 == std::atomic_ref<uint64_t>(ctl->rd_seq).load(std::memory_order_relaxed))
			break;
	}
	const uint64_t now = NowNs();
	if (rd != rd_last) {
		rd_last = rd;
		rd_moved_ns = now;
	}
	uint64_t pos = rd;
	if (rd_ns != 0) {
		const uint64_t queued = LoadAcq(ctl->queued);
		uint64_t el = now > rd_ns ? now - rd_ns : 0;
		if (el > 1000000000ull)
			el = 1000000000ull;
		pos = rd + el * LoadAcq(ctl->fb_q16) / 8192000000ull;
		if (pos > queued)
			pos = queued;
	}
	if (pos > wr)
		pos = wr;
	if (pos > pos_max)
		pos_max = pos;
	return pos_max;
}

/* the ring is full and the module's rd has not moved for STALL_NS: nothing is being played */
bool
ZfreleaseOutput::Stalled(uint64_t fill) const noexcept
{
	return fill >= max_fill && NowNs() - rd_moved_ns > STALL_NS;
}

/* write only, sequentially: the ring is uncached DMA memory and is never read back */
void
ZfreleaseOutput::Put(uint64_t at, const std::byte *src, uint64_t frames) noexcept
{
	while (frames > 0) {
		const uint64_t off = at % ring_frames;
		uint64_t n = ring_frames - off;
		if (n > frames)
			n = frames;
		if (src != nullptr && pad24) {
			/* S24_P32 to S32: the 24 bits into the top of the sample. One store per sample, in order, nothing read back. */
			auto *d = reinterpret_cast<uint32_t *>(ring + off * 8);
			for (uint64_t i = 0; i < n * 2; ++i) {
				uint32_t v;
				memcpy(&v, src + i * 4, 4);
				d[i] = v << 8;
			}
			src += n * 8;
		} else if (src != nullptr) {
			memcpy(ring + off * 8, src, n * 8);
			src += n * 8;
		} else
			memset(ring + off * 8, 0, n * 8);
		at += n;
		frames -= n;
	}
}

std::chrono::steady_clock::duration
ZfreleaseOutput::Delay() const noexcept
{
	if (!armed || LoadAcq(ctl->state) == ZFRELEASE_FAILED)
		return std::chrono::steady_clock::duration::zero();
	const uint64_t fill = wr - PlayPos();
	if (Stalled(fill))
		return std::chrono::steady_clock::duration::zero(); /* Play throws */
	const uint64_t want = period_frames / 8 ? period_frames / 8 : 1; /* room worth waking for */
	if (fill + want <= max_fill && wr + want <= rd_last + ring_frames)
		return std::chrono::steady_clock::duration::zero();
	if (fill + want <= max_fill) /* room by the fill, none by the contract's bound (rd + the ring): rd moves once a period */
		return std::chrono::milliseconds(2);
	const uint64_t over = fill + want - max_fill;
	return std::chrono::nanoseconds(over * 1000000000ull / rate + 500000);
}

size_t
ZfreleaseOutput::Play(std::span<const std::byte> src)
{
	if (!armed)
		Arm();
	const uint64_t frames = src.size() / 8;
	if (frames == 0)
		return src.size();
	for (;;) {
		if (LoadAcq(ctl->state) == ZFRELEASE_FAILED)
			throw FmtRuntimeError("{}: the module reports a failed stream", device);
		const uint64_t pos = PlayPos();
		uint64_t fill = wr - pos;
		if (wr > lead && fill < period_frames) {
			/* the stream ran dry (MPD fed too slowly): its lead again, as at the start */
			uint64_t pad = lead - fill;
			if (pad > rd_last + ring_frames - wr)
				pad = rd_last + ring_frames - wr;
			Put(wr, nullptr, pad);
			wr += pad;
			fill += pad;
			FmtWarning(zfrelease_domain, "the ring ran low ({} frames): {} frames of silence put ahead", fill - pad, pad);
		}
		if (Stalled(fill))
			throw FmtRuntimeError("{}: the module has not played for 2 s (rd {}, wr {})", device, rd_last, wr);
		/* the contract's bound: only frames in [wr, rd + ring_frames) are the producer's to write */
		const uint64_t bound = rd_last + ring_frames > wr ? rd_last + ring_frames - wr : 0;
		if (decimating) {
			/* room in ring frames; room * decim source frames make at most room (dec.skip is below decim), so the fill can reach
			   max_fill, which the stall check needs */
			uint64_t room = fill < max_fill ? max_fill - fill : 0;
			if (room > bound)
				room = bound;
			if (room >= 1) {
				uint64_t n = room * dec.decim;
				if (n > frames)
					n = frames;
				if (n > DECIM_IN)
					n = DECIM_IN;
				const size_t made = decim_process(&dec, reinterpret_cast<const int32_t *>(src.data()), n, dec_out);
				Put(wr, reinterpret_cast<const std::byte *>(dec_out), made);
				wr += made;
				StoreRel(ctl->wr, wr);
				return n * 8;
			}
		} else if (fill < max_fill && bound > 0) {
			uint64_t n = max_fill - fill;
			if (n > frames)
				n = frames;
			if (n > bound)
				n = bound;
			Put(wr, src.data(), n);
			wr += n;
			StoreRel(ctl->wr, wr);
			return n * 8;
		}
		if (interrupted.exchange(false))
			throw AudioOutputInterrupted{};
		struct timespec t = { 0, 2000000 };
		nanosleep(&t, nullptr);
	}
}

void
ZfreleaseOutput::Drain()
{
	if (!armed)
		return;
	if (decimating && wr + dec.side / dec.decim + 1 <= rd_last + ring_frames) {
		/* the filter's tail: the last `side` source frames are still inside it */
		static const int32_t zero[2 * MAX_SIDE] = {};
		const size_t made = decim_process(&dec, zero, dec.side, dec_out);
		Put(wr, reinterpret_cast<const std::byte *>(dec_out), made);
		wr += made;
	}
	StoreRel(ctl->wr, wr);
	Halt(true);
}

void
ZfreleaseOutput::Cancel() noexcept
{
	interrupted.store(false);
	Halt(false);
}

const struct AudioOutputPlugin zfrelease_output_plugin = {
	"zfrelease",
	nullptr,
	&ZfreleaseOutput::Create,
	nullptr,
};
