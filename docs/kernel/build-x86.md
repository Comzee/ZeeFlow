# Build your own kernel: PC or virtual machine

**What it is.** The kernel is one program, compiled from public source with a list of about ten thousand on/off options (the *config*). You take a
working list, change a few lines, compile, and install the result **beside** the kernel you have.

**When you want it.** Rarely. Ubuntu and Debian kernels already contain the options that matter, and boot words switch them. Look first:

| You want | Do this instead of building |
| --- | --- |
| Low latency | `preempt=full` on the boot line ([realtime.md](realtime.md#get-one-without-building)) |
| Real-time | install the distribution's real-time package (same link) |
| Isolated cores, no tick | boot words ([isolation-and-interrupts.md](isolation-and-interrupts.md)): already compiled in |
| A 3 MB kernel for a RAM-only VM, or an option your distribution lacks | build: this page |

An own kernel also means **you** install the security fixes. Plan to rebuild when your series gets an update, or do not start.

## 1. Tools and source

About 12 GB of disk for a full distribution config, under 3 GB for a small one.

```sh
sudo apt install build-essential bc bison flex libssl-dev libelf-dev libncurses-dev dwarves \
                 debhelper rsync cpio zstd xz-utils python3 curl gnupg
V=6.18.71       # take the newest number of a "longterm" series from https://www.kernel.org
mkdir -p ~/kernel && cd ~/kernel
curl -OL https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$V.tar.xz
curl -OL https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$V.tar.sign
gpg --locate-keys torvalds@kernel.org gregkh@kernel.org
xz -cd linux-$V.tar.xz | gpg --verify linux-$V.tar.sign -      # must say: Good signature
tar -xf linux-$V.tar.xz && cd linux-$V
```

*Longterm* because it gets fixes for years without new features. The "not certified with a trusted signature" warning is normal; a "BAD signature" is not.

## 2. The options: start from the distribution's list

`Status: written from documentation, not yet tried` as a whole. This step, 2, we did run: Ubuntu 26.04's config merged with both option files on
6.18.71, no line lost. Steps 3 and 4 we did not, because our own kernels take the small route below.

```sh
cp /boot/config-$(uname -r) .config
scripts/config --set-str SYSTEM_TRUSTED_KEYS "" --set-str SYSTEM_REVOCATION_KEYS ""   # the distribution's keys are not in the source
scripts/config -d DEBUG_INFO_DWARF_TOOLCHAIN_DEFAULT -d DEBUG_INFO_DWARF4 -d DEBUG_INFO_DWARF5 -e DEBUG_INFO_NONE   # much smaller and faster
F=~/ZeeFlow/docs/kernel/fragments
scripts/kconfig/merge_config.sh -m .config $F/audio.config       # add $F/rt.config after it for real-time
make olddefconfig
```

A **fragment** is a short file with only the options you care about. [`audio.config`](fragments/audio.config) has nine, each with its reason. Keeping your
changes there, and not in the big list, means the next version is the same four commands.

**Check that every line arrived.** An option whose requirement is missing is dropped without an error:

```sh
grep -vE '^$|^#( |$)' $F/audio.config | while read -r l; do grep -qxF "$l" .config || echo "MISSING $l"; done
```

To shrink the build to what this PC uses now, plug in every device you need and run `yes "" | make localmodconfig` before merging. Anything not in use at
that moment will be missing later.

## 3. Compile and install

```sh
make -j$(nproc) bindeb-pkg                      # from 10 minutes to over an hour
sudo dpkg -i ../linux-image-*audio*.deb ../linux-headers-*audio*.deb
```

As packages the kernel is removed as cleanly as it came: `sudo apt remove linux-image-6.18.71-audio`. The `-audio` in its name (from `LOCALVERSION`) keeps it and its
modules apart from the stock ones.

## 4. Start it, with a way back

Do not make it the default until it has proved itself. In `/etc/default/grub`:

```
GRUB_DEFAULT=saved
GRUB_CMDLINE_LINUX_DEFAULT="... panic=10"
```

```sh
sudo update-grub
sudo grub-set-default 0                                  # then check that entry 0 is not the new one, see below
grep -E "menuentry '|submenu '" /boot/grub/grub.cfg | cut -d"'" -f2
sudo grub-reboot 'Advanced options for Ubuntu>Ubuntu, with Linux 6.18.71-audio'     # the next start only
sudo reboot
```

`grub-reboot` picks an entry **for one start**. If the new kernel hangs, switch off and on: the old one starts. If it panics, `panic=10` restarts after ten seconds by itself.
GRUB puts the highest version first, so for `grub-set-default` give the full name of your **stock** entry rather than `0` if yours is newer. After the test start, `sudo grub-editenv list` must no longer show
`next_entry`; on some disk layouts GRUB cannot clear it, then clear it yourself with `sudo grub-editenv - unset next_entry`.

When it has played for a while: `sudo grub-set-default` with its name. Keep the stock kernel installed for good.

**Secure Boot** refuses a kernel you built. Switch it off in the firmware setup, or sign the kernel with a key of your own that you enrol with `mokutil --import`.

## A small kernel for a VM

The other direction: begin with nothing and add only what is needed. The result is one file of about 3 MB without loadable modules, disk, USB, sound
or graphics, that starts in well under a second together with a RAM disk. This is what our host runs.

The code is [`host/vm-image/kernel/`](../../host/vm-image/kernel/README.md): the options in short files, one job each, every line with its reason; a script that downloads,
checks and builds; and a test that boots the result. `Status: built and measured by us` (6.18.66 with real-time: 3.2 MB, 0.14 to 0.3 s to the first program; what differs in the
published options is said there).

```sh
cd host/vm-image/kernel
./build.sh production debug          # a few minutes each; the result is bzImage
./check.sh                           # boots it in QEMU and looks from inside
```

How it works, if you want to do it by hand: `make allnoconfig` with `KCONFIG_ALLCONFIG=<your list>` answers "no" to everything that is not in the list.
`KCONFIG_WARN_UNKNOWN_SYMBOLS=1 KCONFIG_WERROR=1` makes a misspelled option an error instead of silence.

**The trap of starting from nothing: `allnoconfig` also says no to protection.** `CONFIG_CPU_MITIGATIONS=y` stays on, but each single mitigation under it (Spectre, Meltdown and the rest) is
turned off, and so are the stack protector and address randomisation. Ordinary system calls that programs need (`FUTEX`, `EPOLL`, `POSIX_TIMERS`) go too. Our files name them all (`10-base.cfg`, `opt-mitigations.cfg`); if you write your
own, compare. In the running guest: `grep . /sys/devices/system/cpu/vulnerabilities/*` must show no `Vulnerable`.

Try it at once, without installing anything, with any zstd-compressed initramfs that has an `/init` (making one: [host/vm-image](../../host/vm-image/README.md)):

```sh
qemu-system-x86_64 -enable-kvm -cpu host -smp 4 -m 1G -nographic -no-reboot \
  -kernel /var/tmp/zeeflow-vm/kernel/out/debug/bzImage -initrd initramfs.cpio.zst -append 'console=ttyS0' \
  -netdev user,id=n0 -device virtio-net-pci,netdev=n0 -device virtio-rng-pci
```

The way back for a VM is simple: keep the previous pair of files and point the VM at them. Kernel and initramfs belong together, so
give every pair its own directory ([how](../../host/vm-image/README.md#update-and-the-way-back)). Creating the VM and pinning it: [host/clean-vm.md](../../host/clean-vm.md).

Notes from ours:

- `/init` must mount `/dev` itself (`mount -t devtmpfs devtmpfs /dev`): the kernel does not do it for a RAM disk.
- The initramfs must be compressed with zstd, the only method this kernel can unpack.
- No EFI boot code is in it: use the classic BIOS (SeaBIOS), not OVMF.
- The `production` variant is completely silent: no `PRINTK`, and the console leads nowhere (`NULL_TTY`). Get the `debug` one to work first: the silent one shows no error at all.
- In a guest a clock read through `kvm-clock` took about 22 ns, through the emulated HPET 3,900 to 5,700 ns. Leave the default.

## Modules from outside the kernel

A driver that is not part of the kernel (an output module of your own, for instance) is compiled against **exactly** the kernel it will run on. The smallest one, `hello.c`:

```c
#include <linux/init.h>
#include <linux/module.h>
static int __init hello_init(void) { pr_info("hello: loaded\n"); return 0; }
static void __exit hello_exit(void) { pr_info("hello: unloaded\n"); }
module_init(hello_init);
module_exit(hello_exit);
MODULE_DESCRIPTION("smallest possible module");
MODULE_LICENSE("Dual MIT/GPL");
```

with a file `Kbuild` that says `obj-m += hello.o`:

```sh
make -C /lib/modules/$(uname -r)/build M=$PWD modules     # for another kernel: the path of its built source tree after -C
modinfo hello.ko | grep vermagic                          # must name that kernel
```

`Status: built by us, not measured` (compiled on Ubuntu 26.04, not loaded). A real-time and a normal kernel need separate builds. To rebuild a module at every kernel update, register it with DKMS.

## The same result twice

A *reproducible* build gives the same bytes from the same input, so you can prove what is in your image. We build each of ours twice and compare. What it takes:

```sh
export KBUILD_BUILD_TIMESTAMP='2026-01-01 00:00:00 UTC' KBUILD_BUILD_USER=me KBUILD_BUILD_HOST=builder
```

plus `# CONFIG_LOCALVERSION_AUTO is not set`, no automatic module signing (`CONFIG_MODULE_SIG_ALL` makes a new key per build), and a **fixed compiler**: note the sha256 of the source
archive and of a [ready compiler from kernel.org](https://mirrors.edge.kernel.org/pub/tools/crosstool/), and pass it as `CROSS_COMPILE=`. Then `sha256sum` two builds from two fresh directories.

## What goes wrong

| Message or sign | Cause |
| --- | --- |
| `No rule to make target 'debian/canonical-certs.pem'` | the `SYSTEM_TRUSTED_KEYS` line of step 2 was skipped |
| `BTF: ... pahole` | install `dwarves`, or the debug line of step 2 |
| `Unable to mount root fs` | no initramfs, or the disk's driver is missing (after `localmodconfig`) |
| Black screen, Secure Boot message | see step 4 |
| Your option is not in `.config` | an unmet requirement: `make menuconfig`, press `/`, type its name, read "Depends on" |

Source: [the kernel's own build guide](https://docs.kernel.org/admin-guide/quickly-build-trimmed-linux.html), [signatures](https://www.kernel.org/signature.html),
[reproducible builds](https://docs.kernel.org/kbuild/reproducible-builds.html), [external modules](https://docs.kernel.org/kbuild/modules.html).

## Ask your LLM

- "Read docs/kernel/build-x86.md and fragments/audio.config. My system: (distribution, version, output of `uname -a`). Do I need to build at all? If yes, write one script for steps 1 to 3 that stops at the first error."
- "Read host/vm-image/kernel/fragments. My VM also needs (a disk / IPv6 / a USB device). Which options do I add? Give the reason for each."
- "Here is the end of my failed build: (paste). What is missing?"
