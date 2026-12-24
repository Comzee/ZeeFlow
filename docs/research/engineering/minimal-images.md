# Minimal real-time system images

## What is established

### The machine layer: meta-raspberrypi, CM4 and CM3+

- **Machines.** meta-raspberrypi lists these machines: `raspberrypi`, `raspberrypi0*`, `raspberrypi2(-64)`, `raspberrypi3(-64)`, `raspberrypi4(-64)`, `raspberrypi5`, `raspberrypi-cm` (an alias for `raspberrypi`), `raspberrypi-cm3`, plus the multi-board machines `raspberrypi-armv7` and `raspberrypi-armv8` [H-rpi-layer]. A CM5 IO-board machine also exists in master [H-metarpi-src]. **No CM4-specific machine exists.** `raspberrypi4-64.conf` ships `broadcom/bcm2711-rpi-cm4.dtb` and `bcm2711-rpi-cm4s.dtb` in `RPI_KERNEL_DEVICETREE`, uses `DEFAULTTUNE = "cortexa72-nocrypto"`, `kernel8.img`, `UBOOT_MACHINE = "rpi_arm64_config"` and `ARMSTUB ?= "armstub8-gic.bin"` [H-metarpi-src]. So a CM4 is built as `MACHINE = "raspberrypi4-64"`.
- **CM3+.** `raspberrypi-cm3.conf` is a **32-bit** machine: `DEFAULTTUNE ?= "cortexa7thf-neon-vfpv4"`, `kernel7.img`, `UBOOT_MACHINE = "rpi_3_32b_config"`, built from `bcm2709_defconfig` [H-metarpi-src]. The 64-bit `raspberrypi3-64` machine (cortex-a53 tune, `bcm2711_defconfig` in the recipe) includes `broadcom/bcm2710-rpi-cm3.dtb` in its device-tree list. A CM3/CM3+ can therefore also be built as aarch64 [H-metarpi-src]. That this boots on a CM3+ module in practice is our inference from the DTB list; we have not tested it.
- **Kernel provider.** `rpi-default-providers.inc` sets `PREFERRED_PROVIDER_virtual/kernel ??= "linux-raspberrypi"`. `rpi-default-versions.inc` sets `PREFERRED_VERSION_linux-raspberrypi ??= "6.18.%"`, or 6.12 for `raspberrypi-armv7`. Recipes for 6.1, 6.6, 6.12 and 6.18 exist. The 6.12 recipe pins `LINUX_VERSION ?= "6.12.87"` on the `rpi-6.12.y` branch of the Raspberry Pi kernel tree, with the Yocto kernel-cache branch `yocto-6.12` as kmeta [H-metarpi-src]. `linux-raspberrypi.inc` does `require recipes-kernel/linux/linux-yocto.inc` and uses `KCONFIG_MODE = "--alldefconfig"`. So the standard linux-yocto fragment machinery (`.cfg` fragments in `SRC_URI`, `KERNEL_FEATURES`) works on top of the Raspberry Pi defconfig [H-metarpi-src].
- **Real-time kernel options.**
  - OE-core's `linux-yocto-rt` (master now `linux-yocto-rt_6.18.bb` and `_7.2.bb`) sets `LINUX_KERNEL_TYPE = "preempt-rt"`. Its `COMPATIBLE_MACHINE` is limited to `qemux86|qemux86-64|qemuarm|qemuarmv5|qemuarm64|qemuppc|qemumips`, and the recipe skips itself unless `PREFERRED_PROVIDER_virtual/kernel = "linux-yocto-rt"` [H-oecore-linux-yocto-rt]. The reference manual defines the kernel types `standard`, `tiny` and `preempt-rt` [H-yocto-variables, `LINUX_KERNEL_TYPE`].
  - **linux-yocto-rt is not a Raspberry Pi kernel.** It lacks the Pi's downstream drivers (firmware mailbox, vcio, and others). On the Pi the RT route is `linux-raspberrypi` plus a config fragment.
  - PREEMPT_RT is in mainline. Kconfig: `config PREEMPT_RT ... depends on EXPERT && ARCH_SUPPORTS_RT && !COMPILE_TEST` [H-kconfig-preempt].
  - In today's master, `arch/x86`, `arch/arm64` **and** `arch/arm` all `select ARCH_SUPPORTS_RT` [read from torvalds/linux master].
  - For 32-bit ARM the enabling commit is "ARM: 9463/1: Allow to enable RT" (c6e61c06d606, authored 2026-04-24, merged through the rmk tree on 2026-04-25) [H-arm-rt-commit]. Earlier kernels, including the 6.12 and 6.18 bases meta-raspberrypi uses, do **not** offer PREEMPT_RT on 32-bit ARM without the out-of-tree RT patch.
  - Mainline gained PREEMPT_RT for x86, arm64 and riscv in 6.12; LoongArch followed in 6.13. A secondary source (lead) says 32-bit ARM was "queued but not in a tagged release" when it was written [H-kernelinternals-lead]. Wikipedia lists ARM among the 2024 architectures, which conflicts with the Kconfig history above. The git history is the stronger evidence.
- **CPU isolation.** meta-raspberrypi exposes `ISOLATED_CPUS = "1-2"`, which adds `isolcpus=` to `cmdline.txt`. CPU 0 cannot be isolated [H-rpi-extra].
- **USB host on CM4.** "By default in case of the Compute Module 4 IO Board the standard USB driver … is disabled for power saving reasons". `ENABLE_DWC2_HOST = "1"` enables it. `ENABLE_DWC2_PERIPHERAL`, `ENABLE_DWC2_HOST` and `ENABLE_DWC2_OTG` are mutually exclusive [H-rpi-extra]. This matters to us: the UAC2 interface hangs off this USB port.
- **U-Boot.**
  - `RPI_USE_U_BOOT = "1"` makes the firmware load U-Boot, which then loads the kernel (`KERNEL_IMAGETYPE_UBOOT`, `KERNEL_BOOTCMD`, which is `booti`/`Image` on arm64). U-Boot on the Pi 3 and Pi 4 (32 and 64 bit) "requires enable_uart=1" [H-rpi-extra].
  - The same document notes that on the Pi 3 the UART "needs a fixed core frequency and enable_uart will set it to the minimum" [H-rpi-extra]. Inference: on a CM3+ this lowers the VideoCore core clock, which may affect the mini-UART-derived clocks but not the audio path. Check it on the target.
- **Initramfs in the BSP.** meta-raspberrypi documents a bundle recipe: `INITRAMFS_IMAGE`, `INITRAMFS_IMAGE_BUNDLE = "1"`, `BOOT_SPACE`, `INITRAMFS_MAXSIZE`, `IMAGE_FSTYPES:pn-${INITRAMFS_IMAGE} = "${INITRAMFS_FSTYPES}"` [H-rpi-extra]. When bundling, the kernel recipe adds `initramfs-image-bundle.cfg`, which enables `OVERLAY_FS`, `SQUASHFS`, `MTD`, `UBI` and `UBIFS` [H-metarpi-src]. The Pi firmware can also load a separate initramfs: `initramfs <file> followkernel` or `auto_initramfs=1` in `config.txt` [H-rpi-configtxt].

### A/B updates: RAUC, SWUpdate, Mender, and the Pi's tryboot

- **RAUC** (docs 1.15.x) [H-rauc-integration]:
  - Bootloader backends: barebox (bootchooser, the recommended one), U-Boot (`fw_setenv`/`fw_getenv`), GRUB (`grub-editenv`), EFI (`efibootmgr`, BootNext/BootCurrent), and a **custom backend** for anything else.
  - Slots are grouped: a bootable slot plus child slots with `parent=`.
  - The kernel needs loop devices and SquashFS for bundles, and `CONFIG_DM_VERITY` with SHA256 for the recommended verity format. Streaming over HTTP needs `CONFIG_BLK_DEV_NBD`; encryption needs `DM_CRYPT`.
  - Booted-slot detection uses `rauc.slot=`, `root=` or `systemd.verity_root_data=` on the kernel command line, or the backend's `get-current`.
- **meta-rauc-raspberrypi** (meta-rauc-community) [H-meta-rauc-rpi]:
  - It is "an example layer" ("for demo purpose only").
  - It uses **U-Boot**, not tryboot: `RPI_USE_U_BOOT = "1"`, `ENABLE_UART = "1"`, `DISTRO_FEATURES:append = " rauc"`, `WKS_FILE = "sdimage-dual-raspberrypi.wks.in"`.
  - Partition layout: `/boot` vfat, rootfs_A and rootfs_B ext4, a 100 MB `/data`, and `/home`.
  - `system.conf`: `bootloader=uboot`, `[slot.rootfs.0] device=/dev/mmcblk0p2 bootname=A`, `[slot.rootfs.1] device=/dev/mmcblk0p3 bootname=B`.
  - The U-Boot script `boot.cmd.in` implements boot counting (`BOOT_ORDER "A B"`, `BOOT_A_LEFT 3`, `BOOT_B_LEFT 3`, decrement, `saveenv`, append `root=… rauc.slot=…`, reset both counters to 3 when no slot is left).
  - The kernel lives **inside the rootfs slot** (`load ${BOOT_DEV} … boot/@@KERNEL_IMAGETYPE@@` from `mmc 0:2`/`0:3`), so kernel and rootfs update atomically together.
- **Raspberry Pi tryboot** (official docs) [H-rpi-configtxt]:
  - `autoboot.txt` sits in the first FAT partition. It accepts the `[all]`, `[none]` and `[tryboot]` filters and sets `boot_partition=N`.
  - `tryboot_a_b=1` switches whole partitions ("load the normal config.txt and boot.img files instead of tryboot.txt and tryboot.img when the tryboot flag is set").
  - The documented layout: p1 FAT holding `autoboot.txt`, p2 and p3 FAT boot slots, p4 and p5 roots, p6 data. Initial content: `[all] tryboot_a_b=1 boot_partition=2 [tryboot] boot_partition=3`.
  - Test with `sudo reboot "0 tryboot"`. Commit by swapping the two partition numbers in `autoboot.txt`. If the tryboot fails, a normal reboot clears the one-shot flag and the old slot boots.
  - Runtime state is in `/proc/device-tree/chosen/bootloader/{tryboot,partition}` as raw 32-bit big-endian integers.
  - A `[boot_partition=N]` conditional in `config.txt` can pick `cmdline_rootfs_a.txt` or `cmdline_rootfs_b.txt`, so both boot partitions can carry identical files.
- **RAUC on the Pi firmware, without U-Boot.** There is a custom backend (Rtone/gportay, LGPL-2.1) [H-rauc-rpi-fw-backend]:
  - "Unlike the U-Boot and Barebox bootloader backends, the custom bootloader backend for the Raspberry Pi firmware cannot implement a boot-attempts counter. Its one-shot reboot flag is very similar to the EFI variable BootNext … like an implementation boot-attempts counter of 1."
  - "The firmware cannot fallback to the other slot if the primary slot gets unbootable for some reason."
  - It edits `autoboot.txt` and sets the flag from userspace with `vcmailbox` (tag `0x00030064`, "Set reboot flags"), so RAUC does not have to reboot to set it.
  - The firmware slot is tied to its rootfs with `parent=`.
- **Bootlin** (secondary, an engineering firm's blog) did the same on a Pi 5 because U-Boot had no BCM2712 PCIe (NVMe) support [H-bootlin-rauc-rpi5]:
  - `vcmailbox` needs `/dev/vcio`, a downstream (Raspberry Pi kernel) driver.
  - RAUC has "no official RPi firmware backend" yet; a PR exists.
  - The vFAT slot and the rootfs slot are tested together.
  - Keep `cmdline.txt` right per slot, either with a bundle hook or with the `[boot_partition=N]` conditional, which arrived in rpi-eeprom 2025-03-10.
  - RAUC prefers `root=` over the backend's `get-current`.
  - The RAUC 1.15 integration docs read today still list only barebox, U-Boot, GRUB, EFI and custom [H-rauc-integration]. So the native backend had **not** landed when this was read.
- **SWUpdate** [H-swupdate]:
  - Strategies are "Double copy with fall-back" and "Single copy - running as standalone image" (a rescue system of about 2.5 to 8 MB).
  - Bootloader handshakes: U-Boot (power-safe redundant environment), GRUB (a fixed 1024-byte environment block) and EFI Boot Guard.
  - Signed and encrypted images, Lua handlers, delta updates.
- **Mender** [H-mender-bootloader]:
  - "By default, Mender uses GRUB to boot … even on platforms that ordinarily use U-Boot". U-Boot is needed for raw flash (UBI) and needs patching.
  - All Mender clients work with either bootloader. Mender is a client plus a server (hosted or self-hosted). That is a heavier stack than RAUC or SWUpdate. This is a summary, not a quote.

### Read-only rootfs, overlayfs-etc, RAM root

- **`IMAGE_FEATURES += "read-only-rootfs"`** (or `EXTRA_IMAGE_FEATURES`).
  - With it, the build fails if any `pkg_postinst` would have to run on first boot.
  - Runtime writes must go to writable places such as `/tmp` or `/var/run` [H-yocto-rorootfs].
  - `read-only-rootfs-delayed-postinsts` lifts the post-install check. It "does not do anything to ensure" the root becomes writable [H-yocto-features].
- **`IMAGE_FEATURES += "overlayfs-etc"`** puts `/etc` in an overlayfs [H-yocto-classes, §6.95].
  - The machine sets `OVERLAYFS_ETC_MOUNT_POINT` (e.g. `/data`), `OVERLAYFS_ETC_DEVICE` (e.g. `/dev/mmcblk0p2`) and `OVERLAYFS_ETC_FSTYPE`, with optional `OVERLAYFS_ETC_MOUNT_OPTIONS`.
  - By default the class renames `/sbin/init` to `/sbin/init.orig` and installs a generated init, which rules out package management. `OVERLAYFS_ETC_USE_ORIG_INIT_NAME = "0"` installs `/sbin/preinit` instead, which then needs `init=` on the command line.
  - The class "must not be inherited directly".
- **initramfs-framework** offers `initramfs-module-overlayroot`: "a read-write overlay on top of a read-only root filesystem" [H-yocto-initramfs].
- **Bundling.** `INITRAMFS_IMAGE_BUNDLE = "1"` [H-yocto-variables, H-yocto-initramfs]:
  - It runs an extra `do_bundle_initramfs` pass that passes `CONFIG_INITRAMFS_SOURCE=${B}/usr/${INITRAMFS_IMAGE_NAME}.cpio` to the kernel build [H-oecore-excerpts].
  - It must be set in a configuration file, not a recipe.
  - The doc warns: "Bundling the Initramfs with the kernel conflates the code in the Initramfs with the GPLv2 licensed Linux kernel binary. Thus only GPLv2 compatible software may be part of a bundled Initramfs."
  - In the initramfs recipe, add packages with `PACKAGE_INSTALL`, not `IMAGE_INSTALL`.
  - A separate multiconfig (`INITRAMFS_MULTICONFIG`) can build the initramfs against another libc, e.g. musl.

### Reproducible builds in Yocto

- **Definition.** "a given input build configuration will give the same binary output regardless of when it is built (now or in 5 years time), regardless of the path on the filesystem the build is run in, and regardless of the distro and tools on the underlying host system". This has held "down to the binary level including timestamps" since 3.1 (dunfell) [H-yocto-repro].
- **Mechanisms** [H-yocto-repro]:
  - `DEBUG_PREFIX_MAP` (`-fmacro-prefix-map`, `-fdebug-prefix-map`)
  - explicit `PACKAGECONFIG`
  - recipe-specific sysroots
  - reduced package sets
  - `HOSTTOOLS` filtering
- **Warranty.** "Only BitBake and OpenEmbedded-Core (OE-Core) guarantee complete reproducibility. The moment you add another layer, this warranty is voided" [H-yocto-repro].
- **Test.** `oe-selftest -r reproducible.ReproducibleTests.test_reproducible_builds`, steered by:
  - `OEQA_REPRODUCIBLE_TEST_TARGET`
  - `OEQA_REPRODUCIBLE_TEST_SSTATE_TARGETS`
  - `OEQA_REPRODUCIBLE_TEST_LEAF_TARGETS`
  - `OEQA_DEBUGGING_SAVED_OUTPUT`, which saves differing packages for diffoscope

  The test builds twice; the second build disables sstate [H-yocto-repro].
- **Status page today.** "38817 out of 38817 (100.00%) packages tested were reproducible". The run is `oeselftest_ubuntu-26.10_qemux86-64_20261130010425`, with deb, ipk and rpm at 12,939 packages each [H-yocto-repro-results].
- **`BUILD_REPRODUCIBLE_BINARIES` is obsolete.** Since 4.0 (kirkstone): "Reproducibility is now considered as standard functionality … the `BUILD_REPRODUCIBLE_BINARIES` variable is no longer used". To get kernel build timestamps back, set `KERNEL_DEBUG_TIMESTAMPS = "1"` [H-yocto-mig40]. Guides that still tell you to set `BUILD_REPRODUCIBLE_BINARIES = "1"` are stale.
- **`SOURCE_DATE_EPOCH`** [H-oe-reproducible-py]:
  - It is computed per recipe by `meta/lib/oe/reproducible.py`, in this order: an existing `__source_date_epoch.txt`; the last git commit time; the mtime of "known" files (NEWS, ChangeLog, …); the youngest file in the source tree; finally `SOURCE_DATE_EPOCH_FALLBACK`.
  - `bitbake.conf` has `export SOURCE_DATE_EPOCH ?= "${@get_source_date_epoch_value(d)}"`, `SOURCE_DATE_EPOCH_FALLBACK ??= "1302044400"` and `REPRODUCIBLE_TIMESTAMP_ROOTFS ??= "1520598896"` [H-oecore-excerpts].
  - The kernel class sets `KBUILD_BUILD_TIMESTAMP` from `SOURCE_DATE_EPOCH`, or else from the kernel git commit time, or else from `REPRODUCIBLE_TIMESTAMP_ROOTFS`. It also sets `KCONFIG_NOTIMESTAMP=1`.
  - `kernel-arch.bbclass` exports `KBUILD_BUILD_VERSION = "1"`, `KBUILD_BUILD_USER ?= "oe-user"` and `KBUILD_BUILD_HOST ?= "oe-host"` [H-oecore-excerpts].
- **SBOM** [H-yocto-sbom]:
  - It is on by default: `create-spdx` is in `INHERIT_DISTRO`, and in master `create-spdx` is a one-liner, `inherit create-spdx-3.0`. So the output is **SPDX 3.0** JSON [H-oecore-excerpts].
  - Output file: `tmp/deploy/images/MACHINE/IMAGE-MACHINE.spdx.json`. A recipe-only SBOM comes from `bitbake <recipe> -c create_recipe_sbom`.
  - Options: `SPDX_PRETTY`, `SPDX_INCLUDE_SOURCES`, `SPDX_INCLUDE_COMPILED_SOURCES`, `SPDX_INCLUDE_KERNEL_CONFIG` (exports the `CONFIG_*` set), `SPDX_INCLUDE_PACKAGECONFIG`, `SPDX_FILE_EXCLUDE_PATTERNS`, and supplier fields.
  - The glossary warns that the build-host and invoker identity options (`SPDX_INCLUDE_BITBAKE_PARENT_BUILD`, `SPDX_INVOKED_BY`, `SPDX_ON_BEHALF_OF`) make the SPDX output **non-reproducible** [H-yocto-variables].
  - The `sbom-cve-check` class does post-build CVE analysis from the SPDX output [H-yocto-classes].
- **Current release names** in the doc switcher: Wrynose 6.0.4, Scarthgap 5.0.21 (the older LTS) and Blacksail 6.1 [H-yocto-repro]. Which release is the current LTS was not checked separately.

### A minimal initramfs-only x86 KVM-guest kernel

- **`make tinyconfig`** starts from allnoconfig plus `kernel/configs/tiny.config`. That file holds `CONFIG_CC_OPTIMIZE_FOR_SIZE=y`, `CONFIG_KERNEL_XZ=y`, `CONFIG_SLUB=y`, `CONFIG_SLUB_TINY=y` and `CONFIG_LD_DEAD_CODE_DATA_ELIMINATION=y` [H-tiny-config].
- **`make kvm_guest.config`** merges `kernel/configs/kvm_guest.config` ("Bootable as a KVM guest"):
  - `NET`, `INET`, `BLOCK`, `TTY`, `SERIAL_8250(_CONSOLE)`, `IP_PNP(_DHCP)`, `BINFMT_ELF`, `PCI(_MSI)`
  - `DEBUG_KERNEL`, `HYPERVISOR_GUEST`, `PARAVIRT`, `KVM_GUEST`
  - `VIRTIO`, `VIRTIO_PCI`, `VIRTIO_BLK`, `VIRTIO_CONSOLE`, `VIRTIO_NET`
  - 9P over virtio, `SCSI_VIRTIO`, `VIRTIO_INPUT`, `DRM_VIRTIO_GPU`
  - `NOHIGHMEM`, `UNWINDER_GUESS` [H-kvm-guest-config]

  For an engine guest, several of these are surplus: DRM_VIRTIO_GPU, 9P, VIRTIO_INPUT, IP_PNP, DEBUG_KERNEL. Note too that `kvm_guest.config` does not enable PREEMPT_RT.
- **`SLUB_TINY`** "Configure for minimal memory footprint, sacrificing scalability … not recommended for systems with more than" a small amount of memory [H-kconfig-mm]. That is the wrong trade for a multi-core RT guest (inference). Do not carry it over from tiny.config.
- **`CONFIG_INITRAMFS_SOURCE`** takes "a single cpio archive with a .cpio suffix or a space-separated list of directories and files" (in `gen_init_cpio` format) [H-kconfig-usr].
  - When the kernel builds the cpio itself from directories or a list, `usr/Makefile` passes `-d "$(KBUILD_BUILD_TIMESTAMP)"` to `gen_initramfs.sh`, so file mtimes are reproducible [H-kconfig-usr].
  - A ready-made `.cpio` is embedded as is. Its own mtimes and order must already be deterministic.
  - `CONFIG_INITRAMFS_FORCE` ignores any bootloader initrd. `CONFIG_INITRAMFS_PRESERVE_MTIME` defaults to y.
- **`CONFIG_PVH`** enables "the PVH entry point for guest virtual machines as specified in the x86/HVM direct boot ABI" [H-kconfig-x86]. With it, QEMU (`-kernel vmlinux`) and Firecracker-style VMMs can boot an uncompressed ELF directly. That skips the decompressor. The PVH claim is from Kconfig; the boot-time benefit is our inference.
- **Boot-time reference points.**
  - Firecracker's specification: "It takes `<= 125 ms` to go from receiving the Firecracker InstanceStart API call to the start of the Linux guest user-space `/sbin/init` process … with the serial console disabled and a minimal kernel and root file system" [H-firecracker-spec].
  - QEMU's `microvm` machine is "inspired by Firecracker", has no PCI and no ACPI, "optimized for both boot time and footprint". It offers up to eight virtio-mmio devices and options to drop the PIT, PIC, RTC and option ROMs [H-qemu-microvm].
  - A Proxmox q35/i440fx guest with SeaBIOS or OVMF firmware will boot slower than that. Firmware and PCI enumeration dominate; this is an inference and was not measured here.
- **Reproducible kernel builds** (kernel doc "Reproducible builds") [H-kernel-repro]:
  - **Timestamps.** "The kernel embeds timestamps in three places": the `uname` and `/proc/version` string, "file timestamps in the embedded initramfs", and kheaders (`CONFIG_IKHEADERS`). "This must be overridden using the KBUILD_BUILD_TIMESTAMP variable. If you are building from a git commit, you could use its commit date." For external code that uses `__DATE__`/`__TIME__`, set `SOURCE_DATE_EPOCH`.
  - **User and host.** "These must be overridden using the KBUILD_BUILD_USER and KBUILD_BUILD_HOST variables."
  - **Paths.** Out-of-tree builds need `-fdebug-prefix-map` in `KCFLAGS` and `KAFLAGS`. Kbuild adds `-fmacro-prefix-map` itself. Disable `CONFIG_DEBUG_EFI`, which embeds absolute paths.
  - **Module signing.** "If you enable CONFIG_MODULE_SIG_ALL, the default behaviour is to generate a different temporary key for each build, resulting in the modules being unreproducible." The recipe:
    1. Make a persistent key and put its certificate in `CONFIG_SYSTEM_TRUSTED_KEYS`.
    2. Set `CONFIG_MODULE_SIG_KEY=""` and disable `MODULE_SIG_ALL`.
    3. Build.
    4. Make detached signatures and publish them as sources.
    5. Run a second build that attaches them.
  - **`CONFIG_RANDSTRUCT`** needs a pre-generated `scripts/basic/randstruct.seed`.
  - **`CONFIG_BUILD_SALT`** keeps vDSO debug info apart between versions.
  - **Git state.** Uncommitted changes and differing commit ids change `include/config/kernel.release`.
  - Build source packages from a pristine tree (`make mrproper` or `git clean -dfx`).

## Formulas

```
Kernel reproducibility (engine guest), the minimum environment:
  KBUILD_BUILD_TIMESTAMP="$(git log -1 --format=%cd --date=rfc2822)"   # commit date
  KBUILD_BUILD_USER=build  KBUILD_BUILD_HOST=build  KBUILD_BUILD_VERSION=1
  SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)"
  KCFLAGS="-fdebug-prefix-map=$PWD=." KAFLAGS="-fdebug-prefix-map=$PWD=."
  same compiler + binutils (pin the toolchain container by digest)
  check: build twice in different directories at different times -> sha256(bzImage|vmlinux) equal; diffoscope on mismatch

Yocto SOURCE_DATE_EPOCH precedence (reproducible.py):
  __source_date_epoch.txt > git commit time > known-file mtime > youngest file > SOURCE_DATE_EPOCH_FALLBACK(1302044400)

RAUC + U-Boot boot counting (meta-rauc-raspberrypi):
  each boot: for slot in BOOT_ORDER: if LEFT[slot] > 0: LEFT[slot]--, boot slot
  userspace after a healthy boot: rauc status mark-good  -> LEFT[slot] reset (3)
  no slot left: reset all LEFT to 3, reset board
Tryboot (Pi firmware): attempts = 1, one-shot; no later fallback once committed.
```

## Numbers

| Item | Value | Source |
|---|---|---|
| meta-raspberrypi default kernel | linux-raspberrypi 6.18.% (armv7 multi-machine: 6.12.%) | [H-metarpi-src] |
| CM4 machine | `raspberrypi4-64` (dtb `bcm2711-rpi-cm4.dtb`), tune cortexa72-nocrypto | [H-metarpi-src] |
| CM3+ machines | `raspberrypi-cm3` (32-bit cortexa7, kernel7.img) or `raspberrypi3-64` (has `bcm2710-rpi-cm3.dtb`) | [H-metarpi-src] |
| PREEMPT_RT availability | arm64, x86: mainline since 6.12; 32-bit ARM: commit of 2026-04-24/25, after the 6.18 base | [H-arm-rt-commit], [H-kconfig-preempt] |
| RAUC demo boot counter | 3 attempts per slot (U-Boot script) | [H-meta-rauc-rpi] |
| Tryboot attempts | 1 (one-shot flag), no fallback after commit | [H-rauc-rpi-fw-backend] |
| Demo data partition | 100 MB ext4 `/data` | [H-meta-rauc-rpi] |
| SWUpdate rescue image | about 2.5 to 8 MB | [H-swupdate] |
| OE-core reproducibility | 38,817 / 38,817 packages (100 %), 2026-11-30 run | [H-yocto-repro-results] |
| OE fixed timestamps | `SOURCE_DATE_EPOCH_FALLBACK` 1302044400; `REPRODUCIBLE_TIMESTAMP_ROOTFS` 1520598896 | [H-oecore-excerpts] |
| OE kernel identity | `KBUILD_BUILD_USER` oe-user, `KBUILD_BUILD_HOST` oe-host, `KBUILD_BUILD_VERSION` 1 | [H-oecore-excerpts] |
| SBOM format | SPDX 3.0 JSON (`create-spdx-3.0`) | [H-oecore-excerpts] |
| microVM boot reference | at most 125 ms, VMM start to guest `/sbin/init` | [H-firecracker-spec] |
| Stream payload, stereo 24-bit (computed here) | 705.6 kHz: 33.87 Mbit/s packed 3 B, 45.16 Mbit/s in 4 B; 768 kHz: 36.86 / 49.15 Mbit/s | computed |

## What it means for a build

- **CM4:** `MACHINE = "raspberrypi4-64"`, `PREFERRED_PROVIDER_virtual/kernel = "linux-raspberrypi"`.
  - Add a `.cfg` fragment with `CONFIG_EXPERT=y` and `CONFIG_PREEMPT_RT=y` via a bbappend. Do not use linux-yocto-rt, which is qemu-only and lacks the Pi drivers.
  - Set `ENABLE_DWC2_HOST = "1"` only if the UAC2 interface hangs off the CM4 IO board's DWC2 port (the board's other USB path is the VL805/PCIe xHCI on some carriers; check the carrier).
  - Set `ISOLATED_CPUS = "2-3"` (CPU 0 cannot be isolated).
- **CM3+:** build as **`raspberrypi3-64` (aarch64)**. Mainline PREEMPT_RT then needs no out-of-tree patch. The 32-bit `raspberrypi-cm3` machine is on kernels (6.12/6.18) that predate 32-bit ARM RT support. This is a proposal from the Kconfig history, still to be validated on hardware (open question 2).
- **A/B scheme:** RAUC.
  - On CM4, use the **Pi firmware's tryboot** with `tryboot_a_b=1` and a custom backend. Each slot is a FAT partition holding firmware, `config.txt`, the kernel **with bundled initramfs**, and a slot-specific `cmdline.txt` (or `[boot_partition=N]` `cmdline=`).
  - If the receiver runs entirely from RAM, there is no rootfs slot at all, and the "kernel and rootfs tested together" pitfall goes away.
  - Add a hardware watchdog and a userspace health check before the commit: tryboot has one attempt and no later fallback.
  - On CM3+, use U-Boot boot counting (meta-rauc-raspberrypi pattern) unless tryboot is confirmed there.
  - Keep one bundle format: verity, signed.
- **Read-only root:** `IMAGE_FEATURES += "read-only-rootfs"` (or a RAM-only initramfs), plus a small ext4 `/data` for persistent identity, logs and RAUC state, plus `overlayfs-etc` only if `/etc` must change at runtime. A RAM-only image needs neither.
- **Reproducibility:** pin every layer by commit. Run `oe-selftest -r reproducible…` with `OEQA_REPRODUCIBLE_TEST_LEAF_TARGETS` set to your own recipes (receiver driver and daemon) in CI. Keep `SPDX_INCLUDE_BITBAKE_PARENT_BUILD`, `SPDX_INVOKED_BY` and `SPDX_ON_BEHALF_OF` unset, so the SBOM stays reproducible. Ship the `.spdx.json` with each RAUC bundle.
- **Do not set `BUILD_REPRODUCIBLE_BINARIES`.** It is obsolete since 4.0.
- **Engine guest kernel:** start from `make tinyconfig`, merge `kvm_guest.config` minus the surplus (DRM_VIRTIO_GPU, 9P, VIRTIO_INPUT, IP_PNP, DEBUG_KERNEL), and add:
  - `PREEMPT_RT`, `PVH`
  - `NO_HZ_FULL`/`RCU_NOCB_CPU` if wanted; see [real-time Linux](realtime-linux.md)
  - `SLUB` without `SLUB_TINY`
  - `CONFIG_INITRAMFS_SOURCE=<list file>` and `INITRAMFS_FORCE`
  - `MODULES=n`, which removes the module-signing reproducibility problem entirely
  - `KERNEL_LZ4` or a direct PVH boot of `vmlinux` instead of XZ (inference: XZ trades decompress time for size)
- **Engine kernel build environment:** set `KBUILD_BUILD_TIMESTAMP` (commit date), `KBUILD_BUILD_USER/HOST/VERSION`, `SOURCE_DATE_EPOCH` and prefix maps. Build the initramfs from a `gen_init_cpio` list, never a pre-made cpio, so `-d $KBUILD_BUILD_TIMESTAMP` applies. CI builds twice in two paths and compares sha256.
