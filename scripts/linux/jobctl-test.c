// Job control: a child stopped with SIGSTOP, seen stopped and
// continued by wait4 (WUNTRACED, WCONTINUED) and waitid, SIGCHLD with
// CLD_STOPPED, a SIGTSTP handler taking the signal instead of stopping,
// and SIGKILL ending a stopped child.
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/select.h>
#include <sys/wait.h>
#include <unistd.h>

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

int main(int argc, char **argv) {
    // `jc tty`: waits to be suspended with Ctrl+Z in the shell and
    // brought back with fg.
    if (argc > 1 && strcmp(argv[1], "tty") == 0) {
        signal(SIGCONT, on_cont);
        printf("jz: waiting for Ctrl+Z\n");
        fflush(stdout);
        for (;;) pause();
    }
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
