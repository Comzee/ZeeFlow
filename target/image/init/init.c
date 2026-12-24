// SPDX-License-Identifier: MIT
/* /init of the target image: the one program the kernel starts. It mounts the kernel's file systems, runs /etc/inittab, restarts what
 * the file says must run, and reboots when a program cannot be kept running. No shell and no network code of its own.
 *
 *   /etc/target/image.conf  key=value; read here: name, version
 *   /etc/inittab            the busybox format, `::action:command` (the first two fields are ignored)
 *       sysinit      run once, in order, waited for, before anything else
 *       wait         the same, after the sysinit lines
 *       once         started once, not waited for
 *       respawn      started, and again when it exits; 5 exits within 60 s reboot the board
 *       shutdown     run before the system goes down
 *       ctrlaltdel   run on SIGINT, then the system reboots
 *     A command is split at blanks (no quotes, at most 32 words; a longer one stops the start instead of losing its end).
 *
 * What it does is said on the console, "init: ..."; with `console=ttynull` on the boot line that goes nowhere.
 * No watchdog: the device files the kernel makes for one are removed, so that no program starts a timer that resets the board.
 * Signals: TERM reboot, USR1 halt, USR2 power off, INT ctrl-alt-del (what busybox's reboot, halt and poweroff send). */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/reboot.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define MAXENT 32
#define MAXARG 32
#define BURST 5
#define WINDOW 60

enum action { SYSINIT, WAIT, ONCE, RESPAWN, SHUTDOWN, CTRLALTDEL };
struct entry {
    enum action act;
    char *argv[MAXARG + 1];
    pid_t pid;
    time_t starts[BURST];
    int nstarts;
};

static struct entry tab[MAXENT];
static int ntab;
static char conf_name[64] = "?", conf_version[64] = "?";
static char text[8192]; /* the inittab text the entries point into */

static void say(const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    fputs("init: ", stdout);
    vfprintf(stdout, fmt, ap);
    fputc('\n', stdout);
    fflush(stdout);
    va_end(ap);
}

static void down(int cmd) {
    sync();
    reboot(cmd);
    for (;;) {
        pause();
    }
}

/* Something basic is missing: reboot. A trial of a new image then falls back to the old one. */
static void fail(const char *what) {
    say("%s: %s", what, strerror(errno));
    down(RB_AUTOBOOT);
}

static int read_file(const char *path, char *buf, size_t cap) {
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    ssize_t n, total = 0;
    if (fd < 0) {
        return -1;
    }
    while (total < (ssize_t)cap - 1 && (n = read(fd, buf + total, cap - 1 - (size_t)total)) > 0) {
        total += n;
    }
    close(fd);
    buf[total] = 0;
    return (int)total;
}

static void read_conf(void) {
    static char buf[2048];
    char *line, *save = NULL;
    if (read_file("/etc/target/image.conf", buf, sizeof buf) < 0) {
        return;
    }
    for (line = strtok_r(buf, "\n", &save); line; line = strtok_r(NULL, "\n", &save)) {
        char *eq = strchr(line, '=');
        char *dst = NULL;
        size_t cap = 0;
        if (line[0] == '#' || !eq) {
            continue;
        }
        *eq++ = 0;
        if (!strcmp(line, "name")) { dst = conf_name; cap = sizeof conf_name; }
        else if (!strcmp(line, "version")) { dst = conf_version; cap = sizeof conf_version; }
        if (dst) {
            snprintf(dst, cap, "%s", eq);
        }
    }
}

static void parse_inittab(void) {
    char *line, *save = NULL;
    if (read_file("/etc/inittab", text, sizeof text) < 0) {
        errno = ENOENT;
        fail("no /etc/inittab");
    }
    for (line = strtok_r(text, "\n", &save); line; line = strtok_r(NULL, "\n", &save)) {
        char *f[4], *p = line, *tok, *tsave = NULL;
        struct entry *e;
        int i, n = 0;
        while (*p == ' ' || *p == '\t') {
            p++;
        }
        if (*p == '#' || !*p) {
            continue;
        }
        for (i = 0; i < 3; i++) { /* id : runlevels : action : process */
            f[i] = p;
            p = strchr(p, ':');
            if (!p) {
                break;
            }
            *p++ = 0;
        }
        if (i < 3) {
            say("inittab: cannot read the line '%s'", line);
            errno = EINVAL;
            fail("inittab");
        }
        f[3] = p;
        if (ntab >= MAXENT) {
            errno = E2BIG;
            fail("inittab: too many lines");
        }
        e = &tab[ntab];
        if (!strcmp(f[2], "sysinit")) e->act = SYSINIT;
        else if (!strcmp(f[2], "wait")) e->act = WAIT;
        else if (!strcmp(f[2], "once")) e->act = ONCE;
        else if (!strcmp(f[2], "respawn")) e->act = RESPAWN;
        else if (!strcmp(f[2], "shutdown")) e->act = SHUTDOWN;
        else if (!strcmp(f[2], "ctrlaltdel")) e->act = CTRLALTDEL;
        else {
            say("inittab: unknown action '%s'", f[2]);
            errno = EINVAL;
            fail("inittab");
        }
        for (tok = strtok_r(f[3], " \t", &tsave); tok && n < MAXARG; tok = strtok_r(NULL, " \t", &tsave)) {
            e->argv[n++] = tok;
        }
        if (tok) { /* never run a command that lost its last words */
            say("inittab: more than %d words in a command: '%s'", MAXARG, e->argv[0]);
            errno = E2BIG;
            fail("inittab");
        }
        if (n == 0) {
            continue;
        }
        e->argv[n] = NULL;
        ntab++;
    }
}

static pid_t spawn(char *const argv[]) {
    pid_t pid = fork();
    if (pid < 0) {
        return -1;
    }
    if (pid == 0) {
        sigset_t none;
        sigemptyset(&none);
        sigprocmask(SIG_SETMASK, &none, NULL);
        setsid();
        execvp(argv[0], argv);
        fprintf(stderr, "init: cannot start %s: %s\n", argv[0], strerror(errno));
        _exit(127);
    }
    return pid;
}

static int run_wait(char *const argv[]) {
    int st;
    pid_t pid = spawn(argv);
    if (pid < 0) {
        return -1;
    }
    while (waitpid(pid, &st, 0) < 0 && errno == EINTR) {
    }
    return WIFEXITED(st) ? WEXITSTATUS(st) : 128 + WTERMSIG(st);
}

static void run_all(enum action act) {
    for (int i = 0; i < ntab; i++) {
        if (tab[i].act == act) {
            int rc = run_wait(tab[i].argv);
            say("%s exited %d", tab[i].argv[0], rc);
        }
    }
}

static void remove_watchdog_nodes(void) {
    char path[32];
    unlink("/dev/watchdog");
    for (int i = 0; i < 10; i++) {
        snprintf(path, sizeof path, "/dev/watchdog%d", i);
        unlink(path);
    }
    unlink("/sbin/watchdog");
    unlink("/usr/sbin/watchdog");
    unlink("/bin/watchdog");
    unlink("/usr/bin/watchdog");
}

static void mount_or_fail(const char *src, const char *tgt, const char *type, unsigned long flags, const char *data) {
    if (mount(src, tgt, type, flags, data) < 0 && errno != EBUSY) {
        fail(tgt);
    }
}

static void go_down(int cmd) {
    run_all(SHUTDOWN);
    kill(-1, SIGTERM);
    for (int i = 0; i < 20; i++) { /* up to 2 s for the services to leave: every process left is our child */
        struct timespec ts = {0, 100000000};
        int st;
        pid_t pid;
        while ((pid = waitpid(-1, &st, WNOHANG)) > 0) {
        }
        if (pid < 0 && errno == ECHILD) {
            break;
        }
        nanosleep(&ts, NULL);
    }
    kill(-1, SIGKILL);
    down(cmd);
}

int main(void) {
    sigset_t set;
    siginfo_t si;
    struct statfs fs;
    int i;

    umask(022);
    read_conf();
    mount_or_fail("proc", "/proc", "proc", MS_NOSUID | MS_NODEV | MS_NOEXEC, NULL);
    mount_or_fail("sysfs", "/sys", "sysfs", MS_NOSUID | MS_NODEV | MS_NOEXEC, NULL);
    mount_or_fail("devtmpfs", "/dev", "devtmpfs", MS_NOSUID, "mode=0755");
    mount_or_fail("run", "/run", "tmpfs", MS_NOSUID | MS_NODEV, "mode=0755,size=64m");
    mkdir("/dev/pts", 0755);
    mount("devpts", "/dev/pts", "devpts", MS_NOSUID | MS_NOEXEC, "gid=5,mode=620");
    mount_or_fail("tmp", "/tmp", "tmpfs", MS_NOSUID | MS_NODEV, "mode=1777,size=256m");
    remove_watchdog_nodes();
    setenv("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", 1);
    setenv("HOME", "/root", 1);
    setenv("TERM", "linux", 1);
    say("%s %s", conf_name, conf_version);
    if (statfs("/", &fs) == 0) {
        say("root=%s", fs.f_type == 0x858458f6 ? "ramfs" : fs.f_type == 0x01021994 ? "tmpfs" : "other");
    }
    if (access("/bin/busybox", X_OK) == 0) {
        char *const argv[] = {"/bin/busybox", "--install", "-s", NULL};
        run_wait(argv);
        remove_watchdog_nodes(); /* the applet links again: busybox's watchdog applet gets no name */
    }

    sigemptyset(&set);
    sigaddset(&set, SIGCHLD);
    sigaddset(&set, SIGTERM);
    sigaddset(&set, SIGUSR1);
    sigaddset(&set, SIGUSR2);
    sigaddset(&set, SIGINT);
    sigprocmask(SIG_BLOCK, &set, NULL);

    parse_inittab();
    run_all(SYSINIT);
    run_all(WAIT);
    for (i = 0; i < ntab; i++) {
        if (tab[i].act == ONCE || tab[i].act == RESPAWN) {
            tab[i].pid = spawn(tab[i].argv);
            tab[i].starts[tab[i].nstarts++] = time(NULL);
            say("started %s (pid %d)", tab[i].argv[0], (int)tab[i].pid);
        }
    }
    say("ready name=%s version=%s", conf_name, conf_version);

    for (;;) {
        int sig = sigwaitinfo(&set, &si);
        if (sig < 0) {
            continue;
        }
        if (sig == SIGTERM) go_down(RB_AUTOBOOT);
        if (sig == SIGUSR1) go_down(RB_HALT_SYSTEM);
        if (sig == SIGUSR2) go_down(RB_POWER_OFF);
        if (sig == SIGINT) {
            run_all(CTRLALTDEL);
            go_down(RB_AUTOBOOT);
        }
        for (;;) { /* SIGCHLD: reap everything that ended, restart what is respawned */
            int st;
            pid_t pid = waitpid(-1, &st, WNOHANG);
            if (pid <= 0) {
                break;
            }
            for (i = 0; i < ntab; i++) {
                struct entry *e = &tab[i];
                time_t now = time(NULL);
                if (e->pid != pid) {
                    continue;
                }
                e->pid = 0;
                if (e->act != RESPAWN) {
                    break;
                }
                say("%s exited (status %d)", e->argv[0], st);
                if (e->nstarts == BURST && now - e->starts[0] < WINDOW) {
                    say("%s exited %d times within %d s: reboot", e->argv[0], BURST, WINDOW);
                    go_down(RB_AUTOBOOT);
                }
                if (e->nstarts == BURST) {
                    memmove(e->starts, e->starts + 1, sizeof e->starts - sizeof e->starts[0]);
                    e->nstarts--;
                }
                e->starts[e->nstarts++] = now;
                e->pid = spawn(e->argv);
                break;
            }
        }
    }
}
