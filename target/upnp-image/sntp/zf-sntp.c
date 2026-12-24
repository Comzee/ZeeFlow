// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * zf-sntp SERVER...   Set the system clock once from the first SNTP server that answers (RFC 4330, one request,
 * UDP 123, 3 s to answer). A Pi has no clock that runs without power, the image's busybox has no ntpd, and the player needs the date: a TLS
 * certificate is checked against it. Exit 0 when the clock was set, 1 when no server answered. The image's `zf-upnp-run ntpd` loop calls
 * it again every 10 s until it works, then every 6 hours. It steps the clock (CLOCK_REALTIME); nothing in the audio path reads that
 * clock (the module and the output wait on CLOCK_MONOTONIC).
 */
#include <arpa/inet.h>
#include <netdb.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#define NTP_UNIX 2208988800u /* seconds from 1900 to 1970 */

static int ask(const char *host)
{
	struct addrinfo hints = { .ai_family = AF_UNSPEC, .ai_socktype = SOCK_DGRAM }, *res, *a;
	unsigned char pkt[48];
	int ok = 0;

	if (getaddrinfo(host, "123", &hints, &res) != 0)
		return 0;
	for (a = res; a && !ok; a = a->ai_next) {
		struct timeval tv = { 3, 0 };
		struct timespec t0, t1, set;
		int s = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
		if (s < 0)
			continue;
		setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
		unsigned char sent[8];
		memset(pkt, 0, sizeof(pkt));
		pkt[0] = 0x23; /* LI 0, version 4, mode 3 (client) */
		clock_gettime(CLOCK_MONOTONIC, &t0);
		/* our transmit timestamp is a nonce: the answer must carry it back as its originate timestamp (bytes 24..31) */
		if (getrandom(sent, sizeof(sent), 0) != (ssize_t)sizeof(sent))
			memcpy(sent, &t0, sizeof(sent));
		memcpy(pkt + 40, sent, sizeof(sent));
		if (connect(s, a->ai_addr, a->ai_addrlen) == 0 && send(s, pkt, sizeof(pkt), 0) == (ssize_t)sizeof(pkt) &&
		    recv(s, pkt, sizeof(pkt), 0) == (ssize_t)sizeof(pkt) && (pkt[0] & 7) == 4 && (pkt[0] >> 6) != 3 && pkt[1] != 0 && pkt[1] < 16 &&
		    memcmp(pkt + 24, sent, sizeof(sent)) == 0) { /* a server's answer, synchronized, stratum 1..15, to this request */
			uint32_t sec, frac;
			double rt;
			clock_gettime(CLOCK_MONOTONIC, &t1);
			memcpy(&sec, pkt + 40, 4);  /* the transmit timestamp */
			memcpy(&frac, pkt + 44, 4);
			sec = ntohl(sec);
			frac = ntohl(frac);
			rt = (t1.tv_sec - t0.tv_sec) + (t1.tv_nsec - t0.tv_nsec) / 1e9;
			if (sec > NTP_UNIX + 1700000000u) { /* later than 2023: a real clock */
				double now = (double)(sec - NTP_UNIX) + frac / 4294967296.0 + rt / 2;
				set.tv_sec = (time_t)now;
				set.tv_nsec = (long)((now - (double)set.tv_sec) * 1e9);
				if (clock_settime(CLOCK_REALTIME, &set) == 0) {
					printf("zf-sntp: the clock is set from %s (round trip %.0f ms)\n", host, rt * 1e3);
					ok = 1;
				}
			}
		}
		close(s);
	}
	freeaddrinfo(res);
	return ok;
}

int main(int argc, char **argv)
{
	for (int i = 1; i < argc; i++)
		if (ask(argv[i]))
			return 0;
	fprintf(stderr, "zf-sntp: no time server answered\n");
	return 1;
}
