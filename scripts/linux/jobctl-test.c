// Job control: a child stopped with SIGSTOP, seen stopped and
// continued by wait4 (WUNTRACED, WCONTINUED) and waitid, SIGCHLD with
// CLD_STOPPED, a SIGTSTP handler taking the signal instead of stopping,
// and SIGKILL ending a stopped child. `jc pg`: process groups in the
// terminal (setpgid, tcsetpgrp, SIGTTIN for a background reader, EIO when
// it ignores SIGTTIN, kill(-pgid), setsid).
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/select.h>
#include <sys/wait.h>
#include <unistd.h>
#include <errno.h>
#include <termios.h>

static volatile sig_atomic_t chld_code, tstp_seen;

static void on_chld(int sig, siginfo_t *si, void *ctx) {
    (void)sig; (void)ctx;
    chld_code = si->si_code;
}

static void on_tstp(int sig) { (void)sig; tstp_seen = 1; }

static int fail(const char *what) {
    printf("jc: FAIL %s\n", what);
    return 1;
}

static void on_cont(int sig) {
    (void)sig;
    static const char m[] = "jz: back after fg\n";
    write(1, m, sizeof m - 1);
    _exit(0);
}

static int groups(void) {
    pid_t me = getpid();
    // As a shell does: it moves the terminal between groups from the
    // background.
    signal(SIGTTOU, SIG_IGN);
    if (getpgrp() != me) return fail("pg: getpgrp");
    if (tcgetpgrp(0) != me) return fail("pg: tcgetpgrp");
    if (getsid(0) <= 0) return fail("pg: getsid");
    int st;

    // A child in a group of its own reads the terminal from the
    // background: SIGTTIN stops it.
    pid_t c = fork();
    if (c == 0) {
        setpgid(0, 0);
        char b;
        read(0, &b, 1);
        _exit(9);
    }
    setpgid(c, c);
    if (getpgid(c) != c) return fail("pg: setpgid");
    if (waitpid(c, &st, WUNTRACED) != c || !WIFSTOPPED(st) || WSTOPSIG(st) != SIGTTIN) return fail("pg: SIGTTIN");
    // Put in the foreground it may read; ended instead.
    if (tcsetpgrp(0, c) != 0 || tcgetpgrp(0) != c) return fail("pg: tcsetpgrp");
    if (tcsetpgrp(0, me) != 0) return fail("pg: tcsetpgrp back");
    kill(-c, SIGKILL);
    if (waitpid(c, &st, 0) != c || !WIFSIGNALED(st)) return fail("pg: kill group");

    // Ignoring SIGTTIN, the read fails with EIO.
    c = fork();
    if (c == 0) {
        setpgid(0, 0);
        signal(SIGTTIN, SIG_IGN);
        char b;
        _exit(read(0, &b, 1) < 0 && errno == EIO ? 5 : 6);
    }
    setpgid(c, c);
    if (waitpid(c, &st, 0) != c || !WIFEXITED(st) || WEXITSTATUS(st) != 5) return fail("pg: EIO");

    // kill(-pgid) reaches every process of the group.
    pid_t a = fork();
    if (a == 0) {
        setpgid(0, 0);
        for (;;) pause();
    }
    setpgid(a, a);
    pid_t b = fork();
    if (b == 0) {
        setpgid(0, a);
        for (;;) pause();
    }
    setpgid(b, a);
    if (getpgid(b) != a) return fail("pg: join group");
    if (kill(-a, SIGTERM) != 0) return fail("pg: kill(-pgid)");
    if (waitpid(a, &st, 0) != a || !WIFSIGNALED(st) || WTERMSIG(st) != SIGTERM) return fail("pg: first of group");
    if (waitpid(b, &st, 0) != b || !WIFSIGNALED(st) || WTERMSIG(st) != SIGTERM) return fail("pg: second of group");

    // setsid: not for the leader of a group with others in it; its child
    // may, and leads both a session and a group.
    a = fork();
    if (a == 0) {
        for (;;) pause();
    }
    if (setsid() != -1 || errno != EPERM) return fail("pg: setsid of a leader");
    kill(a, SIGKILL);
    waitpid(a, &st, 0);
    c = fork();
    if (c == 0) _exit(setsid() == getpid() && getsid(0) == getpid() && getpgrp() == getpid() ? 0 : 1);
    if (waitpid(c, &st, 0) != c || !WIFEXITED(st) || WEXITSTATUS(st) != 0) return fail("pg: setsid");

    printf("jc: process groups ok\n");
    return 0;
}

int main(int argc, char **argv) {
    // `jc tty`: waits to be suspended with Ctrl+Z in the shell and
    // brought back with fg.
    if (argc > 1 && strcmp(argv[1], "tty") == 0) {
        signal(SIGCONT, on_cont);
        printf("jz: waiting for Ctrl+Z\n");
        fflush(stdout);
        for (;;) pause();
    }
    if (argc > 1 && strcmp(argv[1], "pg") == 0) return groups();
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_sigaction = on_chld;
    sa.sa_flags = SA_SIGINFO;
    sigaction(SIGCHLD, &sa, 0);

    int p[2];
    pipe(p);
    pid_t c = fork();
    if (c == 0) {
        close(p[0]);
        for (;;) {
            write(p[1], "x", 1);
            usleep(20000);
        }
    }
    close(p[1]);
    char b;
    read(p[0], &b, 1);

    int st;
    kill(c, SIGSTOP);
    if (waitpid(c, &st, WUNTRACED) != c || !WIFSTOPPED(st) || WSTOPSIG(st) != SIGSTOP) return fail("SIGSTOP");
    usleep(100000);
    if (chld_code != CLD_STOPPED) return fail("SIGCHLD stopped");
    // Stopped: nothing comes down the pipe once what was written is read.
    char buf[256];
    for (int rounds = 0;; rounds++) {
        struct timeval tv = {0, 200000};
        fd_set fs;
        FD_ZERO(&fs);
        FD_SET(p[0], &fs);
        if (select(p[0] + 1, &fs, 0, 0, &tv) <= 0) break;
        if (read(p[0], buf, sizeof buf) <= 0) break;
        if (rounds > 5) return fail("still running while stopped");
    }

    kill(c, SIGCONT);
    if (waitpid(c, &st, WCONTINUED) != c || !WIFCONTINUED(st)) return fail("SIGCONT");
    read(p[0], &b, 1);

    // (SIGTSTP from outside would be dropped by Linux here: the process
    // group has no job-control shell.)
    kill(c, SIGSTOP);
    siginfo_t si;
    memset(&si, 0, sizeof si);
    if (waitid(P_PID, c, &si, WSTOPPED) != 0 || si.si_code != CLD_STOPPED || si.si_status != SIGSTOP) return fail("waitid stopped");

    kill(c, SIGKILL);
    if (waitpid(c, &st, 0) != c || !WIFSIGNALED(st) || WTERMSIG(st) != SIGKILL) return fail("SIGKILL while stopped");

    // A handled SIGTSTP runs the handler and does not stop.
    signal(SIGTSTP, on_tstp);
    raise(SIGTSTP);
    if (!tstp_seen) return fail("SIGTSTP handler");

    printf("jc: stop, continue, tstp, kill ok\n");
    return 0;
}
