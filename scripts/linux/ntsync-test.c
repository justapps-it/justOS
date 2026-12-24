/* /dev/ntsync, Windows's semaphores, mutexes and events (Wine's): what each
 * call answers, a thread woken by another for any and for all of several,
 * the alert, the time limit, another process with the descriptor, and how
 * long a round trip between two threads takes. The answers are Linux's
 * (tools/testing/selftests/drivers/ntsync has them all). */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

/* linux/ntsync.h, which most systems do not have yet. */
struct two { uint32_t a, b; };
struct wait { uint64_t timeout, objs; uint32_t count, index, flags, owner, alert, pad; };
#define CREATE_SEM _IOW('N', 0x80, struct two)
#define SEM_RELEASE _IOWR('N', 0x81, uint32_t)
#undef WAIT_ANY /* waitpid's */
#define WAIT_ANY _IOWR('N', 0x82, struct wait)
#define WAIT_ALL _IOWR('N', 0x83, struct wait)
#define CREATE_MUTEX _IOW('N', 0x84, struct two)
#define MUTEX_UNLOCK _IOWR('N', 0x85, struct two)
#define MUTEX_KILL _IOW('N', 0x86, uint32_t)
#define CREATE_EVENT _IOW('N', 0x87, struct two)
#define EVENT_SET _IOR('N', 0x88, uint32_t)
#define EVENT_RESET _IOR('N', 0x89, uint32_t)
#define EVENT_PULSE _IOR('N', 0x8a, uint32_t)
#define SEM_READ _IOR('N', 0x8b, struct two)
#define MUTEX_READ _IOR('N', 0x8c, struct two)
#define EVENT_READ _IOR('N', 0x8d, struct two)

static int dev;

static uint64_t now(void)
{
    struct timespec t;

    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000000000ull + t.tv_nsec;
}

static int make(unsigned long what, uint32_t a, uint32_t b)
{
    struct two v = {a, b};

    return ioctl(dev, what, &v);
}

/* The call's word in and out; its error as a negative number. */
static int word(int o, unsigned long call, uint32_t v)
{
    return ioctl(o, call, &v) < 0 ? -errno : (int)v;
}

static const char *state(int o, unsigned long call)
{
    static char text[4][32];
    static int n;
    char *t = text[n++ % 4];
    struct two v = {77, 77};
    int e = ioctl(o, call, &v) < 0 ? errno : 0;

    sprintf(t, e ? "%u/%u!%d" : "%u/%u", v.a, v.b, e);
    return t;
}

/* The index, or the error as a negative number (100 less with the index an
 * abandoned mutex has). */
static int wait_for(unsigned long call, uint32_t owner, int alert, int ms, int n, const int *o)
{
    struct wait w = {.objs = (uintptr_t)o, .count = n, .index = 99, .owner = owner, .alert = alert};

    w.timeout = ms < 0 ? UINT64_MAX : now() + ms * 1000000ull;
    if (ioctl(dev, call, &w) == 0)
        return w.index;
    return errno == EOWNERDEAD ? -100 - (int)w.index : -errno;
}
#define ANY(owner, ms, ...) wait_for(WAIT_ANY, owner, 0, ms, sizeof((int[]){__VA_ARGS__}) / sizeof(int), (int[]){__VA_ARGS__})
#define ALL(owner, ms, ...) wait_for(WAIT_ALL, owner, 0, ms, sizeof((int[]){__VA_ARGS__}) / sizeof(int), (int[]){__VA_ARGS__})

/* Another thread that waits, and what it got. */
struct other {
    unsigned long call;
    int owner, alert, n, o[3], got;
    pthread_t t;
};

static void *other_main(void *arg)
{
    struct other *w = arg;

    w->got = wait_for(w->call, w->owner, w->alert, 5000, w->n, w->o);
    return NULL;
}

static void start(struct other *w)
{
    w->got = 1000;
    pthread_create(&w->t, NULL, other_main, w);
    usleep(50000);
}

static int end(struct other *w)
{
    pthread_join(w->t, NULL);
    return w->got;
}

static void on_signal(int s)
{
    (void)s;
}

static int ping, pong;

static void *answer(void *arg)
{
    for (long i = 0; i < (long)arg; i++) {
        ANY(2, -1, ping);
        word(pong, EVENT_SET, 0);
    }
    return NULL;
}

int main(void)
{
    setvbuf(stdout, NULL, _IONBF, 0);
    dev = open("/dev/ntsync", O_CLOEXEC | O_RDONLY);
    if (dev < 0) {
        printf("nt: no device (%d)\n", errno);
        return 1;
    }
    /* One value for each call: arguments are worked out in any order. */
#define N(text, value) printf(text "%d", value)
#define S(text, o, call) printf(text "%s", state(o, call))

    int s = make(CREATE_SEM, 2, 3);
    N("nt: sem bad=", make(CREATE_SEM, 4, 3) < 0 ? errno : 0);
    S(" state=", s, SEM_READ);
    N(" over=", word(s, SEM_RELEASE, 2));
    N(" release=", word(s, SEM_RELEASE, 1));
    N(" waits=", ANY(1, 0, s));
    N(",", ANY(1, 0, s));
    N(",", ANY(1, 0, s));
    N(",", ANY(1, 0, s));
    S(" state=", s, SEM_READ);
    N(" other=", word(s, EVENT_SET, 0));
    N(",", word(s, 0x4e01, 0));

    int m = make(CREATE_MUTEX, 0, 0);
    struct two v = {2, 0};
    N("\nnt: mutex bad=", make(CREATE_MUTEX, 1, 0) < 0 ? errno : 0);
    N(" waits=", ANY(1, 0, m));
    N(",", ANY(1, 0, m));
    N(",", ANY(2, 0, m));
    S(" state=", m, MUTEX_READ);
    N(" notmine=", ioctl(m, MUTEX_UNLOCK, &v) < 0 ? errno : 0);
    v.a = 1;
    N(" unlock=", ioctl(m, MUTEX_UNLOCK, &v));
    N(":", v.b);
    N(" kill=", word(m, MUTEX_KILL, 0));
    N(",", word(m, MUTEX_KILL, 2));
    N(",", word(m, MUTEX_KILL, 1));
    S(" left=", m, MUTEX_READ);
    N(" next=", ANY(2, 0, s, m));
    S(" then=", m, MUTEX_READ);

    int au = make(CREATE_EVENT, 0, 1), man = make(CREATE_EVENT, 1, 0);
    N("\nnt: event waits=", ANY(1, 0, au));
    N(",", ANY(1, 0, au));
    N(" set=", word(man, EVENT_SET, 9));
    N(",", word(man, EVENT_SET, 9));
    N(" waits=", ANY(1, 0, au, man));
    N(",", ANY(1, 0, au, man));
    S(" state=", man, EVENT_READ);
    N(" pulse=", word(man, EVENT_PULSE, 9));
    N(" reset=", word(man, EVENT_RESET, 9));
    N(" waits=", ANY(1, 0, man));

    /* All or none: the semaphore keeps its count while the mutex is taken. */
    word(s, SEM_RELEASE, 2);
    N("\nnt: all taken=", ALL(1, 0, s, m));
    S(" sem=", s, SEM_READ);
    N(" twice=", ALL(2, 0, s, s));
    N(" got=", ALL(2, 0, s, m));
    S(" sem=", s, SEM_READ);
    S(" mutex=", m, MUTEX_READ);
    N(" none=", wait_for(WAIT_ANY, 1, 0, 0, 0, NULL));
    N(" foreign=", ANY(1, 0, 1));
    N(" many=", wait_for(WAIT_ANY, 1, 0, 0, 65, (int[65]){0}));

    /* Woken by another thread. */
    struct other a = {.call = WAIT_ANY, .owner = 5, .n = 3, .o = {m, au, man}};
    start(&a);
    word(au, EVENT_SET, 0);
    N("\nnt: woken any=", end(&a));
    S(" event=", au, EVENT_READ);
    word(s, SEM_RELEASE, 1); /* 2 of 3 */
    struct other b = {.call = WAIT_ALL, .owner = 5, .n = 3, .o = {s, au, m}};
    start(&b);
    word(au, EVENT_SET, 0);
    usleep(20000);
    S(" half=", au, EVENT_READ); /* not taken alone */
    v.a = 2;
    ioctl(m, MUTEX_UNLOCK, &v);
    ioctl(m, MUTEX_UNLOCK, &v);
    N(" all=", end(&b));
    S(" after=", s, SEM_READ);
    S(",", au, EVENT_READ);
    S(",", m, MUTEX_READ);
    struct other c = {.call = WAIT_ALL, .owner = 6, .alert = man, .n = 2, .o = {au, m}};
    start(&c);
    word(man, EVENT_PULSE, 0);
    N(" alert=", end(&c));
    struct other d[2] = {{.call = WAIT_ANY, .owner = 7, .n = 1, .o = {m}}, {.call = WAIT_ANY, .owner = 8, .n = 1, .o = {m}}};
    start(&d[0]);
    start(&d[1]);
    word(m, MUTEX_KILL, 5);
    usleep(20000);
    S(" first=", m, MUTEX_READ);
    v.a = 7;
    ioctl(m, MUTEX_UNLOCK, &v);
    N(" killed=", end(&d[0]));
    N(" then=", end(&d[1]));

    /* Time limits, and a signal's handler in the middle of a wait. */
    uint64_t t = now();
    N("\nnt: late=", ANY(1, 60, au));
    t = (now() - t) / 1000000;
    N(" time=", t >= 59 && t < 200);
    struct sigaction act = {.sa_handler = on_signal}; /* no SA_RESTART */
    sigaction(SIGALRM, &act, NULL);
    ualarm(30000, 0);
    N(" signal=", ANY(1, 2000, au));
    struct timespec wall;
    clock_gettime(CLOCK_REALTIME, &wall);
    struct wait w = {.timeout = wall.tv_sec * 1000000000ull + wall.tv_nsec + 40000000, .objs = (uintptr_t)&au, .count = 1, .flags = 1};
    t = now();
    N(" wall=", ioctl(dev, WAIT_ANY, &w) < 0 ? errno : 0);
    t = (now() - t) / 1000000;
    N(" time=", t >= 39 && t < 200);

    /* Another process with the same descriptors; another open is a world of
     * its own. */
    pid_t child = fork();
    if (child == 0) {
        usleep(30000);
        word(au, EVENT_SET, 0);
        _exit(0);
    }
    N("\nnt: process=", ANY(1, 5000, au));
    waitpid(child, NULL, 0);
    int first = dev;
    dev = open("/dev/ntsync", O_CLOEXEC | O_RDONLY);
    N(" apart=", ANY(1, 0, au));
    close(dev);
    dev = first;
    char link[64] = "", path[32];
    struct stat st;
    sprintf(path, "/proc/self/fd/%d", au);
    if (readlink(path, link, sizeof link - 1) < 0)
        strcpy(link, "?");
    printf(" link=%s", link);
    N(" device=", stat("/dev/ntsync", &st) == 0 && S_ISCHR(st.st_mode));
    N(" cloexec=", fcntl(au, F_GETFD));

    /* How fast two threads wake each other. */
    const long rounds = 5000;
    pthread_t other;
    ping = make(CREATE_EVENT, 0, 0), pong = make(CREATE_EVENT, 0, 0);
    pthread_create(&other, NULL, answer, (void *)rounds);
    t = now();
    int ok = 1;
    for (long i = 0; i < rounds; i++) {
        word(ping, EVENT_SET, 0);
        ok &= ANY(1, 5000, pong) == 0;
    }
    t = now() - t;
    pthread_join(other, NULL);
    uint64_t alone = now();
    for (long i = 0; i < rounds; i++) {
        word(pong, EVENT_SET, 0);
        ok &= ANY(1, 5000, pong) == 0;
    }
    alone = now() - alone;
    N("\nnt: done rounds=", ok);
    printf("\nnt (ns): a round trip between two threads %d, alone %d\n", (int)(t / rounds), (int)(alone / rounds));
    return 0;
}
