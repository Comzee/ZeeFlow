// SPDX-License-Identifier: MIT
/* nic-coalesce: how long a network card may collect packets before it interrupts the processor (what `ethtool -c` and `-C` do; the
 * image has no ethtool). A Pi 4's card interrupts for nearly every packet by default, about 4,000 times a second during a stream.
 *
 *   nic-coalesce IFACE set USECS FRAMES   one interrupt per USECS microseconds or FRAMES packets, whichever comes first; adaptive mode
 *                                         off; everything else as it was. Reads it back and fails when the driver says otherwise
 *                                         (within 16 us: the Pi 4 counts in steps of 8.192 us, so 500 reads back as 507)
 *   nic-coalesce IFACE get                prints the values
 *
 * Exit: 0 done, 1 refused or not as asked, 2 usage. The setting is gone after a reboot. -DNIC_MODEL_TEST replaces the card by a model.
 */
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>

#include <linux/ethtool.h>
#include <linux/sockios.h>
#include <net/if.h>

#ifdef NIC_MODEL_TEST
static struct ethtool_coalesce model = {.cmd = ETHTOOL_GCOALESCE, .rx_coalesce_usecs = 18, .rx_max_coalesced_frames = 1, .use_adaptive_rx_coalesce = 1,
                                        .tx_coalesce_usecs = 18, .tx_max_coalesced_frames = 128};
static int do_ioctl(int fd, struct ifreq *ifr) {
    (void)fd;
    struct ethtool_coalesce *ec = (struct ethtool_coalesce *)ifr->ifr_data;
    if (strcmp(ifr->ifr_name, "nonic0") == 0) { errno = ENODEV; return -1; }
    if (ec->cmd == ETHTOOL_GCOALESCE) { unsigned c = ec->cmd; *ec = model; ec->cmd = c; return 0; }
    if (ec->cmd == ETHTOOL_SCOALESCE) {
        if (ec->rx_max_coalesced_frames > 511 || ec->rx_max_coalesced_frames == 0) { errno = EINVAL; return -1; }
        model = *ec;
        model.rx_coalesce_usecs = ((ec->rx_coalesce_usecs * 1000 + 8191) / 8192) * 8192 / 1000;   /* GENET rounds up to its unit, 8.192 us */
        return 0;
    }
    errno = EOPNOTSUPP;
    return -1;
}
#else
static int do_ioctl(int fd, struct ifreq *ifr) { return ioctl(fd, SIOCETHTOOL, ifr); }
#endif

static int usage(void) {
    fputs("usage: nic-coalesce IFACE get | nic-coalesce IFACE set RX_USECS RX_FRAMES\n", stderr);
    return 2;
}

static int number(const char *s, unsigned long max, unsigned *out) {
    char *end;
    if (!*s) return 0;
    errno = 0;
    unsigned long v = strtoul(s, &end, 10);
    if (*end || errno || v > max || *s == '-') return 0;
    *out = (unsigned)v;
    return 1;
}

static int coalesce(int fd, const char *name, unsigned cmd, struct ethtool_coalesce *ec) {
    struct ifreq ifr;
    memset(&ifr, 0, sizeof ifr);
    snprintf(ifr.ifr_name, sizeof ifr.ifr_name, "%s", name);
    ec->cmd = cmd;
    ifr.ifr_data = (void *)ec;
    return do_ioctl(fd, &ifr);
}

static void line(const char *name, const struct ethtool_coalesce *ec) {
    printf("COAL %s rx_usecs=%u rx_frames=%u adaptive_rx=%u tx_usecs=%u tx_frames=%u\n", name, ec->rx_coalesce_usecs, ec->rx_max_coalesced_frames,
           ec->use_adaptive_rx_coalesce, ec->tx_coalesce_usecs, ec->tx_max_coalesced_frames);
}

int main(int argc, char **argv) {
    if (argc < 3 || strlen(argv[1]) == 0 || strlen(argv[1]) >= IFNAMSIZ) return usage();
    const char *name = argv[1];
    unsigned usecs = 0, frames = 0;
    int set = 0;
    if (strcmp(argv[2], "get") == 0) {
        if (argc != 3) return usage();
    } else if (strcmp(argv[2], "set") == 0) {
        if (argc != 5 || !number(argv[3], 1000000, &usecs) || !number(argv[4], 65535, &frames)) return usage();
        set = 1;
    } else {
        return usage();
    }
    int fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (fd < 0) { fprintf(stderr, "nic-coalesce: socket: %s\n", strerror(errno)); return 1; }
    struct ethtool_coalesce ec;
    memset(&ec, 0, sizeof ec);
    if (coalesce(fd, name, ETHTOOL_GCOALESCE, &ec) != 0) { fprintf(stderr, "nic-coalesce: %s: ETHTOOL_GCOALESCE: %s\n", name, strerror(errno)); return 1; }
    if (set) {
        ec.use_adaptive_rx_coalesce = 0;
        ec.rx_coalesce_usecs = usecs;
        ec.rx_max_coalesced_frames = frames;
        if (coalesce(fd, name, ETHTOOL_SCOALESCE, &ec) != 0) { fprintf(stderr, "nic-coalesce: %s: ETHTOOL_SCOALESCE %u %u: %s\n", name, usecs, frames, strerror(errno)); return 1; }
        memset(&ec, 0, sizeof ec);
        if (coalesce(fd, name, ETHTOOL_GCOALESCE, &ec) != 0) { fprintf(stderr, "nic-coalesce: %s: read back: %s\n", name, strerror(errno)); return 1; }
        unsigned diff = ec.rx_coalesce_usecs > usecs ? ec.rx_coalesce_usecs - usecs : usecs - ec.rx_coalesce_usecs;
        if (diff > 16 || ec.rx_max_coalesced_frames != frames || ec.use_adaptive_rx_coalesce != 0) {
            line(name, &ec);
            fprintf(stderr, "nic-coalesce: %s: the driver reports other values than were set\n", name);
            return 1;
        }
    }
    line(name, &ec);
    close(fd);
    return 0;
}
