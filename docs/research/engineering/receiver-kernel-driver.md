# A receiver kernel driver

## What is established

### Receiving a custom EtherType: `dev_add_pack` and `struct packet_type`

- `struct packet_type` has `type` ("This is really htons(ether_type)"), `dev` ("NULL is wildcarded here"),
  `ignore_outgoing`, `func(skb, dev, pt, orig_dev)`, an optional `list_func` for batched delivery, and `list`
  (`include/linux/netdevice.h`) [E2-src-netdevice-h].
- `dev_add_pack` links the handler into an RCU list: "The passed &packet_type is linked into kernel lists and may
  not be freed until it has been removed from the kernel lists. This call does not sleep therefore it can not
  guarantee all CPU's that are in middle of receiving packets will see the new packet type (until the next
  received packet)". `dev_remove_pack` "sleeps to guarantee that no CPU is looking at the packet type after
  return" (it calls `synchronize_net`); after it returns the structure "can be freed or reused"
  [E2-src-net-core-dev]. A handler with `type == htons(ETH_P_ALL)` goes on the `ptype_all` (tap) lists; a specific
  type goes on the device's `ptype_specific` list if `dev` is set, otherwise into the global hash
  `ptype_base[ntohs(type) & PTYPE_HASH_MASK]` [E2-src-net-core-dev].
- **Ownership:** before calling a handler, `deliver_skb` does `refcount_inc(&skb->users)` and then
  `pt_prev->func(...)` [E2-src-net-core-dev]; every handler receives a reference it must release on every path.
  When a tap is present (tcpdump, any `ETH_P_ALL` socket), the same skb is delivered to more than one consumer, so
  it is shared. The comment in `net/core/dev.c` warns: "Protocol handlers, mangling input packets, MUST BE last in
  hash buckets" [E2-src-net-core-dev].
- **Context:** the receive path runs from NAPI in softirq context under `rcu_read_lock`
  (`__netif_receive_skb_core`) [E2-src-net-core-dev]. In softirq context "You cannot call any routines which may
  sleep" [E2-kdoc-hacking]; allocations must be `GFP_ATOMIC`; locks shared with process context need the `_bh`
  variants [E2-kdoc-locking]; and code inside an RCU read-side critical section must not block
  [E2-kdoc-whatisRCU]. On PREEMPT_RT, softirqs run in threads and spinlocks become sleeping locks, but the rules
  for driver code are unchanged.

### skb handling

- `pskb_may_pull(skb, len)` makes sure the first `len` bytes are in the linear area (pulling them from paged
  fragments if needed) and fails if the packet is shorter; `pskb_pull` uses it before advancing `data`
  (`include/linux/skbuff.h`) [E2-src-skbuff-h]. Every header read must be preceded by it, with `len` covering the
  whole header, and pointers into `skb->data` re-read after the call (it may reallocate the head).
- `skb_shared(skb)` is true when `refcount_read(&skb->users) != 1`; `skb_share_check(skb, pri)` "If the buffer is
  shared the buffer is cloned and the old copy drops a reference", returns NULL on allocation failure; "When being
  called from interrupt status or with spinlocks held pri must be GFP_ATOMIC" [E2-src-skbuff-h]. Needed only if
  the handler modifies the skb (headers, data); a pure reader that copies the payload out need not clone, but
  must not write.
- Copying the payload out of a possibly non-linear skb: `skb_copy_bits` handles fragments; `skb_linearize`
  costs an allocation and copy and is avoidable when the handler copies anyway (inference from the API; not a
  quoted rule).
- **Freeing.** `consume_skb`: "Functions identically to kfree_skb, but kfree_skb assumes that the frame is being
  dropped after a failure" (`net/core/skbuff.c`) [E2-src-net-core-skbuff]; without tracepoints `consume_skb` is
  just `kfree_skb` (`skbuff.h`) [E2-src-skbuff-h]. The difference is observability: drop monitors and the
  `kfree_skb` tracepoint (with a drop reason in current kernels) count drops, so successful delivery must use
  `consume_skb` and real drops `kfree_skb` / `kfree_skb_reason`. Return `NET_RX_SUCCESS` or `NET_RX_DROP`.

### Getting data to user space

- **kfifo**: "There is no locking required until only one reader and one writer is using the fifo and no
  kfifo_reset will be called"; sizes "must be a power of 2" (rounded up); `kfifo_to_user` copies to user
  space (`include/linux/kfifo.h`) [E2-src-kfifo-h]. One producer (the packet handler, which for one RX queue runs on
  one CPU at a time under NAPI) and one consumer (the reading process) fits this model, but `kfifo_to_user` may
  fault and sleep, so it belongs in `read`, never in the handler.
- **mmap'd ring with barriers** (Documentation/core-api/circular-buffers.rst) [E2-kdoc-circular-buffers]: the
  producer fills the slot, then `smp_store_release(&head, next)`; the consumer reads
  `head = smp_load_acquire(&head)` before reading the slot and publishes progress with
  `smp_store_release(&tail, next)`. "This will instruct the CPU that the contents of the new item must be written
  before the head index makes it available to the consumer". `wake_up` "does not guarantee any sort of barrier
  unless something is actually awakened", so ordering must not rely on it. In user space the same pattern is C11
  `atomic_store_explicit(..., memory_order_release)` / `atomic_load_explicit(..., memory_order_acquire)` (inference:
  standard mapping; the full model is Documentation/memory-barriers.txt [E2-kdoc-memory-barriers]).
- **Wait queues and poll:** the handler calls `wake_up_interruptible` after publishing; `read` uses
  `wait_event_interruptible` on "ring not empty"; `poll` calls `poll_wait` and returns `EPOLLIN` when data is
  available. ALSA's own model is the same: the middle layer "wakes up the sleeping poll threads" when the pointer
  advances [E2-kdoc-writing-alsa-driver].
- **Alternatives that need no new kernel code.**
  - `AF_PACKET` with `PACKET_MMAP` (`PACKET_RX_RING`): a kernel-filled mmap ring per socket, per-frame status words
    (`TP_STATUS_KERNEL` / `TP_STATUS_USER`), poll for readiness [E2-kdoc-packet-mmap]. **TPACKET_V3 hands over
    whole blocks** ("Read/poll is at a block-level (as opposed to packet-level)", with a block timeout, e.g.
    `tp_retire_blk_tov = 60` ms in the doc's example) [E2-kdoc-packet-mmap]: good for capture throughput, bad for
    a 42 to 167 µs audio cadence. TPACKET_V2 is per frame.
  - `AF_XDP`: zero-copy if the driver supports it, otherwise copy mode; `XDP_USE_NEED_WAKEUP` lets user space avoid
    syscalls while busy [E2-kdoc-af-xdp]. For the CM4's GENET, an XDP series (XDP_PASS/DROP/TX/REDIRECT,
    `ndo_xdp_xmit`, page_pool) was posted in 2026, "Tested on Raspberry Pi CM4 ... XDP_PASS latency: 0.164ms avg"
    and reached v7 in April [E2-lkml-bcmgenet-xdp-v1] [E2-netdev-bcmgenet-xdp-v7]. The current mainline
    `bcmgenet.c` uses page_pool but contains no XDP code (checked here on the mirror's master), so native XDP on
    GENET is not mainline as far as this check shows; generic (skb-mode) XDP works on any driver.
  - io_uring: NAPI busy polling exists [E2-kdoc-napi]; io_uring zero-copy RX needs NIC header/data split, flow
    steering and RSS and is for TCP [E2-kdoc-io_uring-zcrx], so it does not apply to GENET or to UDP/L2 audio.
  - A plain UDP socket (IPv6 link-local) with a SCHED_FIFO receiving thread.

### Control interface: ioctl, netlink, sysfs

- From the kernel's ioctl guide [E2-kdoc-ioctl]: use `_IO/_IOR/_IOW/_IOWR`; `_IOW` passes data into the kernel; the
  size field is 13 or 14 bits ("a limit of 8191 bytes"); "do not pass sizeof(data_type) type into
  _IOR/_IOW/IOWR"; add a new command rather than versioning a struct; unknown commands return `-ENOTTY`; every
  driver with `.unlocked_ioctl` also sets `.compat_ioctl` (usually `compat_ptr_ioctl`); structures use only
  `__u8.._u64`/`__s*` types, no `long`, no pointers (use `__u64` and `u64_to_user_ptr`), no implicit padding
  (explicit reserved fields; check with `pahole`), no bitfields or enums; uninitialised padding copied to user
  space is an information leak (memset first); timestamps as `__u64` nanoseconds of `CLOCK_MONOTONIC`.
  Generic layout (`include/uapi/asm-generic/ioctl.h`): `_IOC_NRBITS 8`, `_IOC_TYPEBITS 8`, `_IOC_SIZEBITS 14`,
  `_IOC_DIRBITS 2`; "_IOC_WRITE means userland is writing and kernel is reading" [E2-src-ioctl-h]. A type letter
  should be reserved in `ioctl-number.rst` [E2-kdoc-ioctl-number].
- "Alternatives to ioctl": "netlink is the preferred way of configuring any network related objects through
  sockets"; "sysfs is a good way to expose the state of an in-kernel object that is not tied to a file
  descriptor"; "debugfs is used for ad-hoc interfaces for debugging" [E2-kdoc-ioctl]. Netlink "aims to replace
  fixed-format C structures as supplied to ioctl with a format which allows an easy way to add or extended the
  arguments" (TLV attributes) [E2-kdoc-netlink-intro]. sysfs attributes are "ASCII text files, preferably with only
  one value per file" [E2-kdoc-sysfs].

### ALSA side

- A minimal ALSA PCM driver implements `open/close/hw_params/hw_free/prepare/trigger/pointer` and calls
  `snd_pcm_period_elapsed` from its interrupt (or timer) when a period completes; `trigger`, `pointer` and `ack`
  are atomic by default (spinlock held, no sleeping), unless the PCM sets `nonatomic`; the pointer callback returns
  the hardware position in frames, 0 to `buffer_size - 1`; for hardware without period interrupts the driver
  accumulates position at a fixed timer rate and calls `snd_pcm_period_elapsed` once when a period is crossed
  ("you don't have to call snd_pcm_period_elapsed many times. Call only once") [E2-kdoc-writing-alsa-driver].
- ALSA has no public in-kernel API for one driver to play into another driver's PCM. The core does contain
  `snd_pcm_kernel_ioctl` and `snd_pcm_kernel_write` (`include/sound/pcm.h`), used by the OSS emulation layer
  [E2-src-sound-pcm-h]; using them from an out-of-tree network driver to drive the USB audio PCM would be unusual
  and fragile (inference).
- Therefore, with a USB Audio Class 2 asynchronous DAC behind `snd-usb-audio`, the two realistic shapes are:
  (a) the network driver (or a socket) delivers frames to user space, and one user-space RT thread writes them to
  the USB device's `hw:` PCM, ideally with mmap access; or (b) the network driver registers its own ALSA *capture*
  PCM, and user space still copies capture to the USB playback PCM, adding a second ring and a second clock
  domain. Shape (b) only pays off if other ALSA applications must consume the stream (inference).

### Common pitfalls (from the kernel documentation)

- **Length validation and integer overflow.** Validate every length field against `skb->len` after
  `pskb_may_pull`, and every count in an ioctl against fixed maxima before use. "Dynamic size calculations
  (especially multiplication) should not be performed in memory allocator (or similar) function arguments due to
  the risk of them overflowing" [E2-kdoc-deprecated]; use `array_size`, `struct_size`,
  `check_mul_overflow` (same document).
- **copy_from_user:** copy the whole argument struct once into kernel memory and validate the copy (never read a
  user field twice: double-fetch); reject non-zero reserved fields so they can be used later (inference consistent
  with [E2-kdoc-ioctl]'s "add a new command" advice).
- **Concurrency in the handler:** NAPI runs one poll per queue at a time [E2-kdoc-napi], but a multi-queue NIC (or
  RPS steering) can run the handler on several CPUs at once (inference from the per-queue NAPI model); state shared with process context needs `spin_lock_bh` or
  lock-free SPSC structures; per-packet state read under RCU must not be freed before a grace period
  [E2-kdoc-whatisRCU].
- **Softirq restrictions:** no sleeping, no `GFP_KERNEL`, no mutexes, no `copy_to_user` in the handler
  [E2-kdoc-hacking] [E2-kdoc-locking].
- **Module unload races:** `dev_remove_pack` (which synchronizes) must run before the ring and any state the
  handler touches is freed [E2-src-net-core-dev]; a char device's `file_operations.owner = THIS_MODULE` pins the
  module while files are open (long-standing kernel convention, LDD3; not re-quoted here); if the handler is bound to one `dev`, a netdevice notifier must remove it on
  `NETDEV_UNREGISTER` (inference from `packet_type.dev` holding a device pointer and tracker).
- **LDD3** (2005, kernel 2.6.10) is still the clearest introduction to char devices, wait queues and mmap, but many
  of its APIs changed (`ioctl` became `unlocked_ioctl`, kfifo, timers, the skb and NAPI APIs). Current kernel
  documentation wins wherever they differ (book not re-read for this section).

### Out-of-tree module build and signing on Yocto

- Kbuild: an external module is built with `make -C <kernel build dir> M=$PWD` (and `modules_install`)
  [E2-kdoc-kbuild-modules]. Yocto: copy the `hello-mod` recipe template; the `module` class sets `KERNEL_SRC` and
  `KERNEL_PATH` to `${STAGING_KERNEL_DIR}`, the Makefile calls `$(MAKE) -C $(KERNEL_SRC) M=$(SRC)`; install by
  `MACHINE_EXTRA_RRECOMMENDS += "kernel-module-mymodule"` (or the `MACHINE_ESSENTIAL_EXTRA_*` / `_RDEPENDS`
  variants) [E2-yocto-kernel-dev-common]. Autoloading at boot is `KERNEL_MODULE_AUTOLOAD` (Yocto reference manual;
  not re-read here).
- Signing (kernel): `CONFIG_MODULE_SIG_FORCE` (or `module.sig_enforce=1`) refuses unsigned modules; otherwise they
  load and taint the kernel ('E'). `CONFIG_MODULE_SIG_ALL` signs at `modules_install`; manual signing is
  `scripts/sign-file <hash> <key> <x509> module.ko`. "Signed modules are BRITTLE as the signature is outside of the
  defined ELF container. Thus they MAY NOT be stripped once the signature is computed" [E2-kdoc-module-signing].
- Signing (Yocto): packaging strips modules, so OE-Core re-signs them after stripping by running the kernel's
  `make ... M=<dir> modules_sign` in `do_package` (`kernel-module-split.bbclass`). A patch under review on
  2026-11-27 shows a live pitfall: modules whose Kbuild runs in a subdirectory of `${S}` were "not signed again
  after package stripping and end up in the packages without a signature", so a `CONFIG_MODULE_SIG_FORCE=y`
  kernel rejects them ("Loading of unsigned module is rejected"); the fix points `M` at `${B}` /
  `MODULES_MODULE_SYMVERS_LOCATION` [E2-oe-core-patch-modsign-resign].

## Formulas

```
ioctl number (asm-generic):  cmd = dir << 30 | size << 16 | type << 8 | nr
  dir: 0 none, 1 write (user -> kernel), 2 read (kernel -> user); size < 2^14 (8191 on 13-bit arches)
SPSC ring (size S = 2^n):    CIRC_CNT   = (head - tail) & (S - 1)
                             CIRC_SPACE = (tail - head - 1) & (S - 1)      (one slot always empty)
  free-running u32 indices instead: count = head - tail (mod 2^32), slot = idx & (S - 1); valid while S <= 2^31
Producer (handler):   write slot[head & (S-1)]; smp_store_release(&ring->head, head + 1); wake_up_interruptible
Consumer (user/read): h = load_acquire(&ring->head); read slot[tail & (S-1)]; store_release(&ring->tail, tail + 1)
Header check:         if (!pskb_may_pull(skb, sizeof(hdr))) drop;  hdr = (void *)skb->data;
                      if (hdr->len > skb->len - sizeof(hdr) || hdr->frames > MAX_FRAMES) drop;
Ring depth for a receiver buffer of B frames, N frames/packet:  slots >= ceil(B / N), rounded up to 2^n
```

## Numbers

| Item | Value | Source |
|---|---|---|
| ioctl argument size field | 14 bits generic (13 on some arches), max 8191 bytes guaranteed | [E2-kdoc-ioctl] [E2-src-ioctl-h] |
| kfifo size | power of 2 (rounded up) | [E2-src-kfifo-h] |
| packet_mmap TPACKET_V3 delivery | per block, timeout in ms (example 60) | [E2-kdoc-packet-mmap] |
| Packets per second at the receiver | 4 267 to 24 000 (table in [packet-pacing.md](packet-pacing.md)) | computed here |
| Example ring: 2^7 = 128 slots × 64 frames | 8 192 frames = 10.7 ms at 768 kHz | computed here |
| GENET XDP_PASS latency (posted series, CM4) | 0.164 ms avg (ping-style) | [E2-lkml-bcmgenet-xdp-v1] |
| GENET raw-socket TX line rate needs | ≥ 700-byte packets, full CPU | [E2-xue2026keepon] |
| OE-Core re-sign after strip | `make modules_sign` in do_package | [E2-oe-core-patch-modsign-resign] |

## What it means for a build

- First measure the no-new-kernel-code path (UDP socket or TPACKET_V2 + SCHED_FIFO thread + ALSA `hw:` mmap
  write); write the driver only for a measured gain. Avoid TPACKET_V3 (block delivery).
- For a driver of your own: `packet_type` with your EtherType and `dev` set to the one interface; handler does
  `pskb_may_pull` → validate header against `skb->len` and fixed maxima → copy payload with `skb_copy_bits` into a
  pre-allocated power-of-2 SPSC ring → `smp_store_release` head → `wake_up_interruptible` → `consume_skb`; every
  error path `kfree_skb` (with a reason) and counts the drop. Never modify the skb (no `skb_share_check` needed).
  Allocate nothing per packet.
- Feedback and resend requests go out from user space (or a workqueue), never from the RX handler.
- User-space interface: `read` + `poll` first; an mmap'd ring with release/acquire indices only if copies show
  up in profiles. Configuration and counters over generic netlink or sysfs (one value per file); if any ioctl is
  kept, fixed-width fields, explicit padding, `compat_ptr_ioctl`, a reserved type letter.
- Module exit order: `dev_remove_pack` first, then wake and flush readers, then free the ring; netdevice notifier
  for unregister; `.owner = THIS_MODULE`.
- Do not write an ALSA PCM driver for the network stream unless other ALSA clients need it; the user-space thread
  that writes to the UAC2 device is also where the DAC-clock feedback is measured.
- Yocto: `module`-class recipe built against the image's kernel, `MACHINE_EXTRA_RRECOMMENDS` + autoload; enable
  `CONFIG_MODULE_SIG_FORCE` + `CONFIG_MODULE_SIG_ALL`; verify in the built package that the `.ko` ends with
  `~Module signature appended~` after stripping (the 2026-11 OE-Core bug), and that it loads on the target.
