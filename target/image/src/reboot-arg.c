// SPDX-License-Identifier: MIT
/* reboot-arg ARG: reboot and hand ARG to the Raspberry Pi firmware (busybox's reboot takes no such argument).
 *   reboot-arg 3            boot partition 3, once
 *   reboot-arg "0 tryboot"  boot the [tryboot] partition of autoboot.txt, once
 * Writes nothing: the firmware reads ARG from the chip and forgets it. */
#include <linux/reboot.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc != 2) {
        fprintf(stderr, "usage: reboot-arg ARG\n");
        return 2;
    }
    sync();
    syscall(SYS_reboot, LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2, LINUX_REBOOT_CMD_RESTART2, argv[1]);
    perror("reboot-arg");
    return 1;
}
