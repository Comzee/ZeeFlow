#!/bin/bash
# SPDX-License-Identifier: MIT
# zf-slot and zf-update against a model of a board, on this PC: a directory stands in for the board, a file for its card, and `power_on` does what
# the Raspberry Pi firmware does with autoboot.txt and the restart argument. Both ways to start a slot once are run. Needs mtools, dosfstools.
# zf-slot runs here with the PC's sh. The board's shell is busybox, whose own mount and reboot would come before the model's: test/qemu.sh runs that.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d /var/tmp/zf-update-test.XXXXXX); trap 'rm -rf "$T"' EXIT
export S=$T/board MTOOLS_SKIP_CHECK=1
pass=0 fail=0
ok() { if [ "$2" = "$3" ]; then pass=$((pass + 1)); else fail=$((fail + 1)); printf 'FAIL %s\n  got      %s\n  expected %s\n' "$1" "$2" "$3"; fi; }
# has NAME TEXT COMMAND...: the command's output holds TEXT
has() { local n=$1 w=$2 o; shift 2; o=$("$@" 2>&1 || true); case $o in *"$w"*) pass=$((pass + 1)) ;; *) fail=$((fail + 1)); printf 'FAIL %s\n  got      %s\n  expected %s\n' "$n" "$o" "$w" ;; esac; }
sha() { sha256sum < "$1" | cut -d' ' -f1; }

# ---- slot images: only their list and their form matter here --------------------------------------------------------------------------
image() {  # FILE BOARD VERSION [EXTRA_FILE]
    rm -rf "$T/i"; mkdir "$T/i"
    { echo "kernel $3"; head -c 300000 /dev/urandom; } > "$T/i/kernel8.img"
    [ -z "${4:-}" ] || echo x > "$T/i/$4"
    { printf 'name=%s-live\nversion=%s\nrole=live\nboard=%s\n' "$2" "$3" "$2"
      (cd "$T/i" && for f in *; do echo "file=$f $(stat -c %s "$f") $(sha "$f")"; done); } > "$T/target.txt"
    mv "$T/target.txt" "$T/i/"
    mkfs.vfat -C -F 32 -s 1 -S 512 "$1" $((64 * 1024)) > /dev/null
    mcopy -i "$1" "$T"/i/* ::
}
image "$T/v1" test-board v1; image "$T/v2" test-board v2; image "$T/v3" test-board v3
image "$T/other" other-board v1; image "$T/eeprom" test-board v1 pieeprom.upd
head -c 1000 /dev/zero > "$T/short"
cp "$T/v2" "$T/damaged"; echo "other text" > "$T/k"; mcopy -o -i "$T/damaged" "$T/k" ::kernel8.img
sed 's/^DEADLINE=.*/DEADLINE=2/' "$here/layout.conf" > "$T/layout.conf"
export ZF_LAYOUT=$T/layout.conf
# shellcheck source=../layout.conf
. "$ZF_LAYOUT"

# ---- the board ---------------------------------------------------------------------------------------------------------------------------
cat > "$T/settings" <<X
BOARD=test-board HOSTNAME=t HOST_KEYS=$T SSH_KEY=$T/none TARGET=t
X
new_board() {  # TRY COMMITTED: a new card with v1 in slot A
    rm -rf "$S"; mkdir -p "$S"/{bin,dev,run,p1,etc/target,proc/device-tree/chosen/bootloader,proc/sys/kernel/random,sys/class/misc/zfrelease}
    head -c 1048576 /dev/zero > "$T/p1.vfat"
    python3 -I "$here/tools/mkcard.py" "$here/layout.conf" "$T/p1.vfat" "$T/v1" "$S/dev/mmcblk0"
    truncate -s $(((P3_START + SLOT_SECTORS) * 512)) "$S/dev/mmcblk0"
    ln -s /dev/null "$S/dev/zfrelease"
    echo "state idle" > "$S/sys/class/misc/zfrelease/counters"
    echo "$1" > "$S/try"; : > "$S/crash"; : > "$S/arg"
    printf '#!/bin/sh\nexec env ZF_SIM=%s sh %s/rootfs/usr/bin/zf-slot "$@"\n' "$S" "$here" > "$S/bin/zf-slot"
    printf '#!/bin/sh\nfor a; do d=$a; done; rmdir "$d"; ln -s "$S/p1" "$d"\n' > "$S/bin/mount"
    printf '#!/bin/sh\nrm "$1"; mkdir "$1"\n' > "$S/bin/umount"
    printf '#!/bin/sh\necho "$1" > "$S/arg"; exec "$S/bin/power_on"\n' > "$S/bin/reboot-arg"
    printf '#!/bin/sh\n: > "$S/arg"; exec "$S/bin/power_on"\n' > "$S/bin/reboot"
    printf '#!/bin/sh\n[ ! -e "$S/no-receiver" ]\n' > "$S/bin/pidof"
    # the firmware. $S/crash names a slot whose system hangs: the power is switched off and on, and the restart argument is gone
    cat > "$S/bin/power_on" <<'X'
#!/bin/bash
all=1 try=1 sec=all; [ -f "$S/p1/autoboot.txt" ] && while read -r l; do case $l in "[tryboot]") sec=try ;; "[all]") sec=all ;; boot_partition=*) declare "$sec=${l#*=}" ;; esac; done < "$S/p1/autoboot.txt"
arg=$(cat "$S/arg"); : > "$S/arg"
P=$all t=0
case $arg in "0 tryboot") P=$try t=1 ;; [123]) P=$arg ;; esac
if [ "$P" = "$(cat "$S/crash")" ]; then echo "crash $P" >> "$S/starts"; P=$all t=0; fi
echo "$P" >> "$S/starts"
D=$S/proc/device-tree/chosen/bootloader; printf "\0\0\0\\$P" > "$D/partition"; printf "\0\0\0\\$t" > "$D/tryboot"
role=live; [ "$P" != 1 ] || role=rescue
printf 'name=test-board-%s\nversion=in-%s\nrole=%s\nboard=test-board\nmodule=yes\ntry=%s\n' $role "$P" $role "$(cat "$S/try")" > "$S/etc/target/image.conf"
echo "$RANDOM$RANDOM$RANDOM" > "$S/proc/sys/kernel/random/boot_id"
X
    chmod +x "$S"/bin/*
    printf 'try=%s\n' "$1" > "$S/etc/target/image.conf"
    "$S/bin/zf-slot" autoboot "$2" "$2" > "$S/p1/autoboot.txt"
    "$S/bin/power_on"
}
z() { "$S/bin/zf-slot" "$@"; }
st() { z status | grep -E "^(committed|trial|running|mode)=" | tr '\n' ' '; }
mkdir "$T/pc"; printf '#!/bin/bash\n[ ! -e "$S/no-answer" ] || exit 255\nc=${!#}; PATH=$S/bin:$PATH exec bash -c "${c//\\/usr\\/bin\\/zf-slot/zf-slot}"\n' > "$T/pc/ssh"; chmod +x "$T/pc/ssh"
up() { PATH=$T/pc:$PATH python3 "$here/zf-update" --settings "$T/settings" "$@"; }
v1=$(sha "$T/v1") v2=$(sha "$T/v2") v3=$(sha "$T/v3")

has "verify: a good image" "every file as listed" up verify "$T/v2"
has "verify: another board's image" "for other-board" up verify "$T/other"
has "verify: a file that writes the bootloader" "pieeprom.upd: a slot image never does" up verify "$T/eeprom"
has "verify: a changed file" "not as its list" up verify "$T/damaged"
has "verify: not a slot image" "is not a slot image" up verify "$T/short"

for try in partition tryboot; do
    new_board $try 2
    ok "$try: first start" "$(st)" "committed=2 trial=2 running=2 mode=committed "
    # ---- what zf-slot refuses
    has "write to the running slot" "is the running one" z write 2 "$v2" < /dev/null
    has "write to the rescue system" "the slot is 2 or 3" z write 1 "$v2" < /dev/null
    has "a sha256 that is none" "64 hex digits" z write 3 abc < /dev/null
    has "commit without a trial" "is not the trial" z commit 2 "$v1"
    has "select of an empty slot" "refused: slot 3 holds" z select 3 "$v2"
    has "a cut transfer" "nothing will start it" bash -c 'gzip -1 < "$1" | head -c 20000 | "$S/bin/zf-slot" write 3 "$2"' - "$T/v2" "$v2"
    ok "after the refusals" "$(st)" "committed=2 trial=2 running=2 mode=committed "
    mkdir -p "$S/run/zf-slot/lock"; echo $$ > "$S/run/zf-slot/lock/pid"
    has "two commands at once" "another zf-slot command" z rescue
    echo 999999999 > "$S/run/zf-slot/lock/pid"     # its owner is gone: taken over from here on
    # ---- a good update
    has "push" "slot 3 is now the committed one" up push "$T/v2"
    ok "after the push" "$(st)" "committed=3 trial=3 running=3 mode=committed "
    ok "slot 3 holds it" "$(dd if="$S/dev/mmcblk0" bs=1M skip=$((P3_START / 2048)) count=64 2> /dev/null | sha256sum | cut -c1-64)" "$v2"
    "$S/bin/reboot"; ok "power off and on" "$(st)" "committed=3 trial=3 running=3 mode=committed "
    # ---- music plays
    echo "state running" > "$S/sys/class/misc/zfrelease/counters"
    has "push while music plays" "music is playing" up push "$T/v3"
    ok "after it" "$(st)" "committed=3 trial=3 running=3 mode=committed "
    echo "state idle" > "$S/sys/class/misc/zfrelease/counters"
    # ---- a new image that hangs
    echo 2 > "$S/crash"
    has "push of an image that hangs" "slot 2 did not start" up push "$T/v3"
    ok "after it" "$(z status | grep -E '^(committed|running|mode)=' | tr '\n' ' ')" "committed=3 running=3 mode=committed "
    : > "$S/crash"
    # ---- a new image whose receiver does not run: not committed, and the 2 s of this test's trial bring the old one back
    : > "$S/no-receiver"
    has "push of an image without a receiver" "the receiver is not running" up push "$T/v3"
    ok "during its trial" "$(st)" "committed=3 trial=2 running=2 mode=trial "
    has "write during a trial" "is the running one" z write 2 "$v3" < /dev/null
    has "select during a trial" "not confirmed" z select 2 "$v3"
    z boot; sleep 4
    ok "the trial ran out" "$(st)" "committed=3 trial=2 running=3 mode=committed "
    rm "$S/no-receiver"
    # ---- listening first, then commit
    has "push --no-commit" "not committed" up push --no-commit "$T/v3"
    has "commit of another file" "refused: slot 2 holds" up commit "$T/v2"
    has "commit" "slot 2 is now the committed one" up commit "$T/v3"
    # ---- back to the last image without writing
    has "select the other slot" "slot 3 is now the committed one" up select 3 "$T/v2"
    ok "after it" "$(st)" "committed=3 trial=3 running=3 mode=committed "
    # ---- the rescue system
    has "rescue" "from partition 1" up rescue
    ok "in it" "$(z status | grep -E '^(committed|running|mode)=' | tr '\n' ' ')" "committed=3 running=1 mode=rescue "
    has "push from the rescue system" "slot 2 is now the committed one" up push "$T/v1"
    # ---- no autoboot.txt: a power cut in the middle of a change
    rm "$S/p1/autoboot.txt"; "$S/bin/reboot"
    ok "no autoboot.txt starts the rescue system" "$(st)" "committed=1 trial=none running=1 mode=rescue "
    has "and an update from there" "slot 2 is now the committed one" up push "$T/v2"
    # ---- a card that is not ours
    printf '\x00' | dd of="$S/dev/mmcblk0" bs=1 seek=460 conv=notrunc 2> /dev/null
    has "a card with another partition table" "no card with the partition table" z write 3 "$v2" < /dev/null
done

# ---- a card with the rescue system only, as build.sh makes it without a receiver
new_board partition 1
ok "rescue-only card" "$(st)" "committed=1 trial=1 running=1 mode=rescue "
has "its first live image" "slot 2 is now the committed one" up push "$T/v2"
echo "test_update: $pass passed, $fail failed"
[ $fail = 0 ]
