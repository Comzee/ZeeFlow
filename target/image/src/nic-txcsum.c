// SPDX-License-Identifier: MIT
/* nic-txcsum: switch off a network card's own checksums for outgoing packets (`ethtool -K IFACE tx off`; the image has no ethtool).
 * The USB network chip AX88179 now and then sends a packet whose checksum it did not finish (about 1 in 1,000 UDP packets on our board),
 * and the other end drops it. With this the kernel computes them all.
 *   nic-txcsum IFACE get    prints "IFACE tx-checksum on|off"
 *   nic-txcsum IFACE off    switches it off and reads it back; exit 1 when it is still on
 * -DNIC_MODEL_TEST replaces the card by a model.
 */
#include <linux/ethtool.h>
#include <linux/sockios.h>
#include <net/if.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>

#ifdef NIC_MODEL_TEST
/* the model of test/test_nic.sh: eth0 has the offload on and takes off; stuck0 accepts the set and still reads on; any
 * other name is not there */
#include <errno.h>
static unsigned model_on = 1;
static int model_ioctl(int fd, unsigned long req, struct ifreq *ifr) {
    (void)fd;
    struct ethtool_value *ev = (struct ethtool_value *)ifr->ifr_data;
    int stuck = strcmp(ifr->ifr_name, "stuck0") == 0;
    if (req != SIOCETHTOOL || (strcmp(ifr->ifr_name, "eth0") != 0 && !stuck)) { errno = ENODEV; return -1; }
    if (ev->cmd == ETHTOOL_STXCSUM) { if (!stuck) model_on = ev->data; return 0; }
    if (ev->cmd == ETHTOOL_GTXCSUM) { ev->data = stuck ? 1 : model_on; return 0; }
    errno = EOPNOTSUPP;
    return -1;
}
#define ioctl(fd, req, ifr) model_ioctl(fd, req, ifr)
#endif

static int value(int fd, const char *name, unsigned cmd, unsigned *data) {
    struct ethtool_value ev = {.cmd = cmd, .data = data ? *data : 0};
    struct ifreq ifr;
    memset(&ifr, 0, sizeof ifr);
    strncpy(ifr.ifr_name, name, IFNAMSIZ - 1);
    ifr.ifr_data = (void *)&ev;
    if (ioctl(fd, SIOCETHTOOL, &ifr) != 0) return -1;
    if (data) *data = ev.data;
    return 0;
}

int main(int argc, char **argv) {
    if (argc != 3 || strlen(argv[1]) >= IFNAMSIZ || (strcmp(argv[2], "get") != 0 && strcmp(argv[2], "off") != 0)) {
        fprintf(stderr, "usage: nic-txcsum IFACE get|off\n");
        return 2;
    }
    int fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (fd < 0) { perror("nic-txcsum: socket"); return 1; }
    unsigned on = 0;
    if (strcmp(argv[2], "off") == 0 && value(fd, argv[1], ETHTOOL_STXCSUM, &on) != 0) { perror("nic-txcsum: ETHTOOL_STXCSUM"); return 1; }
    if (value(fd, argv[1], ETHTOOL_GTXCSUM, &on) != 0) { perror("nic-txcsum: ETHTOOL_GTXCSUM"); return 1; }
    printf("%s tx-checksum %s\n", argv[1], on ? "on" : "off");
    close(fd);
    return strcmp(argv[2], "off") == 0 && on ? 1 : 0;
}
