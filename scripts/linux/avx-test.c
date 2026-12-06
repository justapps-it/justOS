// The vector state of programs: with AVX (when the processor has it and the
// kernel turned XSAVE on), the YMM registers survive switches between
// threads, a signal handler finds them in its frame laid out as Linux does
// (the XSAVE area, its magic numbers, UC_FP_XSTATE) and can change them for
// the return; AT_MINSIGSTKSZ covers the frame and /proc/cpuinfo agrees with
// CPUID. Without AVX it checks what is left (the x87/SSE frame) and says so.
// Then the floating-point environment: a new thread and a forked child keep
// MXCSR and the x87 control word, execve starts from the initial ones.
// Prints "av: done ok" when everything held.
#define _GNU_SOURCE
#include <cpuid.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/auxv.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <ucontext.h>
#include <unistd.h>

// Round toward zero in both units, so it differs from the initial state.
#define MXCSR_RZ 0x7f80u
#define FCW_RZ 0x0f7fu

static void check(int ok, const char *what);

static unsigned get_mxcsr(void) {
    unsigned v;
    __asm__ volatile("stmxcsr %0" : "=m"(v));
    return v;
}

static void set_mxcsr(unsigned v) {
    __asm__ volatile("ldmxcsr %0" ::"m"(v));
}

static unsigned get_fcw(void) {
    uint16_t v;
    __asm__ volatile("fnstcw %0" : "=m"(v));
    return v;
}

static void set_fcw(uint16_t v) {
    __asm__ volatile("fldcw %0" ::"m"(v));
}

static void *env_thread(void *arg) {
    (void)arg;
    return (void *)(long)(get_mxcsr() == MXCSR_RZ && get_fcw() == FCW_RZ);
}

static int child_status(int status) {
    return WIFEXITED(status) ? WEXITSTATUS(status) : 99;
}

static void env_test(const char *self) {
    set_mxcsr(MXCSR_RZ);
    set_fcw(FCW_RZ);
    pthread_t t;
    void *r = 0;
    if (pthread_create(&t, NULL, env_thread, NULL) == 0)
        pthread_join(t, &r);
    int status = 0, forked = 99, execed = 99;
    pid_t pid = fork();
    if (pid == 0)
        _exit(get_mxcsr() == MXCSR_RZ && get_fcw() == FCW_RZ ? 0 : 1);
    if (pid > 0 && waitpid(pid, &status, 0) == pid)
        forked = child_status(status);
    pid = fork();
    if (pid == 0) {
        execl(self, self, "exec", (char *)NULL);
        _exit(98);
    }
    if (pid > 0 && waitpid(pid, &status, 0) == pid)
        execed = child_status(status);
    set_fcw(0x037f);
    set_mxcsr(0x1f80);
    printf("av: fpenv thread=%ld fork=%d exec=%d\n", (long)r, forked, execed);
    check(r != 0, "MXCSR/FCW in a new thread");
    check(forked == 0, "MXCSR/FCW in a forked child");
    check(execed == 0, "initial MXCSR/FCW after execve");
}

#ifndef AT_MINSIGSTKSZ
#define AT_MINSIGSTKSZ 51
#endif

static int avx;
static unsigned avx_off; // where the YMM upper halves are in an XSAVE area
static int failed;

static void check(int ok, const char *what) {
    if (!ok) {
        printf("av: FAILED %s\n", what);
        failed = 1;
    }
}

static inline __attribute__((always_inline)) int same(const uint64_t *a, const uint64_t *b) {
    return a[0] == b[0] && a[1] == b[1] && a[2] == b[2] && a[3] == b[3];
}

// sched_yield without a call: before calling a function not built for AVX,
// GCC clears the upper halves of the YMM registers (vzeroupper) itself.
static inline void yield_cpu(void) {
    long nr = SYS_sched_yield;
    __asm__ volatile("syscall" : "+a"(nr) : : "rcx", "r11", "memory");
}

__attribute__((target("avx"))) static void *worker(void *arg) {
    long id = (long)arg;
    uint64_t in[4] = {id, id * 3 + 1, ~(uint64_t)id, (uint64_t)id << 32 | 7}, out[4];
    long bad = 0;
    __asm__ volatile("vmovdqu %0, %%ymm8" ::"m"(in) : "xmm8");
    for (int i = 0; i < 300000; i++) {
        if ((i & 4095) == 0)
            yield_cpu();
        __asm__ volatile("vmovdqu %%ymm8, %0" : "=m"(out));
        if (!same(in, out)) {
            bad++;
            __asm__ volatile("vmovdqu %0, %%ymm8" ::"m"(in) : "xmm8");
        }
    }
    return (void *)bad;
}

// Without AVX: the same with XMM8 (FXSAVE's state).
static void *worker_sse(void *arg) {
    long id = (long)arg;
    uint64_t in[4] = {id, id * 3 + 1, 0, 0}, out[4] = {0, 0, 0, 0};
    long bad = 0;
    __asm__ volatile("movdqu %0, %%xmm8" ::"m"(in) : "xmm8");
    for (int i = 0; i < 300000; i++) {
        if ((i & 4095) == 0)
            yield_cpu();
        __asm__ volatile("movdqu %%xmm8, %0" : "=m"(out));
        if (!same(in, out)) {
            bad++;
            __asm__ volatile("movdqu %0, %%xmm8" ::"m"(in) : "xmm8");
        }
    }
    return (void *)bad;
}

static const uint64_t P[4] = {0x1111111122222222, 0x3333333344444444, 0x5555555566666666, 0x7777777788888888};
static const uint64_t Q[4] = {0x0123456789abcdef, 0x1032547698badcfe, 0xfedcba9876543210, 0xefcdab8967452301};
static int seen_magic, seen_ymm, seen_flags, seen_fcw;

static void handler(int sig, siginfo_t *si, void *ctx) {
    (void)sig;
    (void)si;
    ucontext_t *uc = ctx;
    unsigned char *fp = (unsigned char *)uc->uc_mcontext.fpregs;
    uint16_t fcw;
    memcpy(&fcw, fp, 2);
    seen_fcw = fcw == 0x037f;
    if (!avx)
        return;
    uint32_t magic1, size, magic2;
    memcpy(&magic1, fp + 464, 4);
    memcpy(&size, fp + 480, 4);
    seen_flags = (uc->uc_flags & 1) != 0;
    if (magic1 != 0x46505853 || size < 576 || size > 65536)
        return;
    memcpy(&magic2, fp + size, 4);
    seen_magic = magic2 == 0x46505845;
    // XMM9 in the legacy area, the upper half of YMM9 in the AVX component.
    uint64_t got[4];
    memcpy(got, fp + 160 + 9 * 16, 16);
    memcpy(got + 2, fp + avx_off + 9 * 16, 16);
    seen_ymm = same(got, P);
    memcpy(fp + 160 + 9 * 16, Q, 16);
    memcpy(fp + avx_off + 9 * 16, Q + 2, 16);
    // The handler's own use of the register must not leak into the return.
    __asm__ volatile("vpxor %%xmm9, %%xmm9, %%xmm9" ::: "xmm9");
}

__attribute__((target("avx"))) static void signal_test(void) {
    uint64_t after[4];
    long nr = SYS_tgkill;
    __asm__ volatile("vmovdqu %[in], %%ymm9\n\t"
                     "syscall\n\t"
                     "vmovdqu %%ymm9, %[out]"
                     : [out] "=m"(after), "+a"(nr)
                     : [in] "m"(P), "D"((long)getpid()), "S"((long)gettid()), "d"((long)SIGUSR1)
                     : "rcx", "r11", "memory", "xmm9");
    printf("av: signal magic=%d flags=%d ymm=%d changed=%d\n", seen_magic, seen_flags, seen_ymm, same(after, Q));
    check(seen_magic && seen_flags && seen_ymm && same(after, Q), "signal frame");
}

static int cpuinfo_has(const char *flag) {
    FILE *f = fopen("/proc/cpuinfo", "r");
    char line[4096];
    int found = -1;
    if (!f)
        return -1;
    while (fgets(line, sizeof line, f)) {
        if (strncmp(line, "flags", 5) != 0)
            continue;
        found = 0;
        for (char *t = strtok(strchr(line, ':') + 1, " \n"); t; t = strtok(NULL, " \n"))
            if (strcmp(t, flag) == 0)
                found = 1;
        break;
    }
    fclose(f);
    return found;
}

int main(int argc, char **argv) {
    // Run again by env_test through execve: the state a new program gets.
    if (argc > 1 && strcmp(argv[1], "exec") == 0)
        return get_mxcsr() == 0x1f80 && get_fcw() == 0x037f ? 0 : 1;
    unsigned a, b, c, d;
    __cpuid(1, a, b, c, d);
    int osxsave = (c >> 27) & 1;
    uint64_t xcr0 = 0;
    if (osxsave) {
        unsigned lo, hi;
        __asm__ volatile("xgetbv" : "=a"(lo), "=d"(hi) : "c"(0));
        xcr0 = (uint64_t)hi << 32 | lo;
    }
    avx = (c >> 28 & 1) && (xcr0 & 6) == 6;
    int avx2 = 0;
    if (avx) {
        __cpuid_count(0xd, 2, a, b, c, d);
        avx_off = b;
        __cpuid_count(7, 0, a, b, c, d);
        avx2 = (b >> 5) & 1;
    }
    printf("av: osxsave=%d xcr0=%llx avx=%d avx2=%d minsigstksz=%lu\n", osxsave, (unsigned long long)xcr0, avx, avx2,
           getauxval(AT_MINSIGSTKSZ));
    check(cpuinfo_has("avx") == avx && cpuinfo_has("avx2") == avx2 && cpuinfo_has("xsave") == osxsave, "cpuinfo flags");

    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_sigaction = handler;
    sa.sa_flags = SA_SIGINFO;
    sigaction(SIGUSR1, &sa, NULL);
    pthread_t t[4];
    long bad = 0;
    for (long i = 0; i < 4; i++)
        pthread_create(&t[i], NULL, avx ? worker : worker_sse, (void *)(i + 1));
    for (int i = 0; i < 4; i++) {
        void *r;
        pthread_join(t[i], &r);
        bad += (long)r;
    }
    printf("av: threads %s lost=%ld\n", avx ? "ymm" : "xmm", bad);
    check(bad == 0, "threads");
    if (avx) {
        __cpuid_count(0xd, 0, a, b, c, d);
        check(getauxval(AT_MINSIGSTKSZ) >= b + 4 + 440, "AT_MINSIGSTKSZ");
        signal_test();
    } else {
        raise(SIGUSR1);
    }
    check(seen_fcw, "x87 control word in the frame");
    env_test(argv[0]);
    printf("av: done %s\n", failed ? "FAILED" : "ok");
    return failed;
}
