/* /dev/ntsync, the NT synchronization objects Wine keeps in the kernel:
 * semaphores, mutexes (recursive, owned, abandoned) and events (manual,
 * automatic, pulsed), WAIT_ANY with its alert event, WAIT_ALL taking all
 * of its objects at once or none, timeouts, and waits that another thread
 * satisfies. The rules checked are those of Linux's driver and of its
 * selftests (tools/testing/selftests/drivers/ntsync). Prints "nt:" lines
 * for scripts/test-linux.sh. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

struct sem_args { uint32_t count, max; };
struct mutex_args { uint32_t owner, count; };
struct event_args { uint32_t manual, signaled; };
struct wait_args {
    uint64_t timeout, objs;
    uint32_t count, index, flags, owner, alert, pad;
};

#define CREATE_SEM _IOW('N', 0x80, struct sem_args)
#define SEM_RELEASE _IOWR('N', 0x81, uint32_t)
#define WAIT_ANY _IOWR('N', 0x82, struct wait_args)
#define WAIT_ALL _IOWR('N', 0x83, struct wait_args)
#define CREATE_MUTEX _IOW('N', 0x84, struct mutex_args)
#define MUTEX_UNLOCK _IOWR('N', 0x85, struct mutex_args)
#define MUTEX_KILL _IOW('N', 0x86, uint32_t)
#define CREATE_EVENT _IOW('N', 0x87, struct event_args)
#define EVENT_SET _IOR('N', 0x88, uint32_t)
#define EVENT_RESET _IOR('N', 0x89, uint32_t)
#define EVENT_PULSE _IOR('N', 0x8a, uint32_t)
#define SEM_READ _IOR('N', 0x8b, struct sem_args)
#define MUTEX_READ _IOR('N', 0x8c, struct mutex_args)
#define EVENT_READ _IOR('N', 0x8d, struct event_args)

static int dev;

static uint64_t now_ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

/* A wait by `owner` on `n` objects (and `alert`), giving up `ms` from now
 * (-1: never). Returns 0 or the errno; the index in *index. */
static int wait_on(int all, const int *objs, int n, uint32_t owner, int alert, int ms, uint32_t *index) {
    struct wait_args a = {0};
    a.timeout = ms < 0 ? UINT64_MAX : now_ns() + (uint64_t)ms * 1000000;
    a.objs = (uintptr_t)objs;
    a.count = n;
    a.owner = owner;
    a.alert = alert;
    a.index = 0xdeadbeef;
    int r = ioctl(dev, all ? WAIT_ALL : WAIT_ANY, &a);
    if (index)
        *index = a.index;
    return r < 0 ? errno : 0;
}

static int err_of(int r) { return r < 0 ? errno : 0; }

static int sem_count(int s) {
    struct sem_args a;
    ioctl(s, SEM_READ, &a);
    return a.count;
}

static int mutex_state(int m, uint32_t *owner, uint32_t *count) {
    struct mutex_args a;
    int r = err_of(ioctl(m, MUTEX_READ, &a));
    *owner = a.owner;
    *count = a.count;
    return r;
}

static int event_signaled(int e) {
    struct event_args a;
    ioctl(e, EVENT_READ, &a);
    return a.signaled;
}

static int make_sem(uint32_t count, uint32_t max) {
    struct sem_args a = {count, max};
    return ioctl(dev, CREATE_SEM, &a);
}

static int make_mutex(uint32_t owner, uint32_t count) {
    struct mutex_args a = {owner, count};
    return ioctl(dev, CREATE_MUTEX, &a);
}

static int make_event(uint32_t manual, uint32_t signaled) {
    struct event_args a = {manual, signaled};
    return ioctl(dev, CREATE_EVENT, &a);
}

/* A wait in another thread. */
struct waiter {
    int all, objs[4], n, alert, ms;
    uint32_t owner, index;
    int ret;
    pthread_t t;
};

static void *waiter_main(void *p) {
    struct waiter *w = p;
    w->ret = wait_on(w->all, w->objs, w->n, w->owner, w->alert, w->ms, &w->index);
    return NULL;
}

static void start(struct waiter *w) {
    pthread_create(&w->t, NULL, waiter_main, w);
    usleep(50000); /* asleep in the wait by now */
}

static int finished(struct waiter *w) {
    pthread_join(w->t, NULL);
    return 1;
}

int main(void) {
    dev = open("/dev/ntsync", O_RDONLY | O_CLOEXEC);
    if (dev < 0) {
        printf("nt: no device errno=%d\n", errno);
        return 1;
    }
    uint32_t idx, v, owner, count;

    /* Semaphores. */
    int bad = make_sem(3, 2) < 0 ? errno : 0;
    int s = make_sem(2, 2);
    int w1 = wait_on(0, &s, 1, 123, 0, 0, &idx);
    int left = sem_count(s);
    v = 2;
    int over = err_of(ioctl(s, SEM_RELEASE, &v));
    v = 0;
    ioctl(s, SEM_RELEASE, &v);
    wait_on(0, &s, 1, 123, 0, 0, NULL);
    int empty = wait_on(0, &s, 1, 123, 0, 0, NULL);
    v = 2;
    ioctl(s, SEM_RELEASE, &v);
    printf("nt: sem bad=%d wait=%d index=%u left=%d overflow=%d prev=%u empty=%d now=%d\n",
           bad, w1, idx, left, over, v, empty, sem_count(s));

    /* Mutexes: recursive for their owner, refused to others, abandoned. */
    int mbad = make_mutex(123, 0) < 0 ? errno : 0;
    int m = make_mutex(123, 2);
    int again = wait_on(0, &m, 1, 123, 0, 0, NULL);
    mutex_state(m, &owner, &count);
    int other = wait_on(0, &m, 1, 456, 0, 0, NULL);
    struct mutex_args u = {456, 0};
    int notmine = err_of(ioctl(m, MUTEX_UNLOCK, &u));
    u.owner = 123;
    ioctl(m, MUTEX_UNLOCK, &u);
    int prev = u.count;
    uint32_t kill = 123;
    int killed = err_of(ioctl(m, MUTEX_KILL, &kill));
    uint32_t ko, kc;
    int dead = mutex_state(m, &ko, &kc);
    int taken = wait_on(0, &m, 1, 456, 0, 0, NULL);
    uint32_t to, tc;
    int after = mutex_state(m, &to, &tc);
    printf("nt: mutex bad=%d again=%d owner=%u count=%u other=%d notmine=%d prev=%d killed=%d dead=%d,%u,%u taken=%d after=%d,%u,%u\n",
           mbad, again, owner, count, other, notmine, prev, killed, dead, ko, kc, taken, after, to, tc);

    /* Events. */
    int ea = make_event(0, 1);
    int em = make_event(1, 0);
    int auto1 = wait_on(0, &ea, 1, 1, 0, 0, NULL);
    int auto2 = wait_on(0, &ea, 1, 1, 0, 0, NULL);
    ioctl(em, EVENT_SET, &v);
    int set_prev = v;
    int man1 = wait_on(0, &em, 1, 1, 0, 0, NULL);
    int man2 = wait_on(0, &em, 1, 1, 0, 0, NULL);
    ioctl(em, EVENT_RESET, &v);
    int reset_prev = v;
    ioctl(em, EVENT_PULSE, &v);
    int pulsed = event_signaled(em);
    printf("nt: event auto=%d,%d set=%d manual=%d,%d reset=%d pulse=%d\n",
           auto1, auto2, set_prev, man1, man2, reset_prev, pulsed);

    /* WAIT_ANY: the first signaled object, in order; the alert last. */
    int s0 = make_sem(0, 3), s1 = make_sem(1, 3), al = make_event(1, 1);
    int two[2] = {s0, s1};
    int any = wait_on(0, two, 2, 1, al, 0, &idx);
    uint32_t any_idx = idx;
    int alerted = wait_on(0, two, 2, 1, al, 0, &idx);
    printf("nt: any ret=%d index=%u alert ret=%d index=%u\n", any, any_idx, alerted, idx);

    /* WAIT_ALL: all at once or nothing. */
    int sa = make_sem(1, 1), mx = make_mutex(0, 0), ev = make_event(0, 0);
    int three[3] = {sa, mx, ev};
    int none = wait_on(1, three, 3, 7, 0, 0, NULL);
    int kept = sem_count(sa);
    uint32_t mo;
    mutex_state(mx, &mo, &count);
    ioctl(ev, EVENT_SET, &v);
    int all = wait_on(1, three, 3, 7, 0, 0, &idx);
    uint32_t ao, ac;
    mutex_state(mx, &ao, &ac);
    int dup[2] = {sa, sa};
    int twice = wait_on(1, dup, 2, 7, 0, 0, NULL);
    printf("nt: all none=%d kept=%d owner=%u ret=%d index=%u sem=%d mutex=%u,%u event=%d dup=%d\n",
           none, kept, mo, all, idx, sem_count(sa), ao, ac, event_signaled(ev), twice);

    /* Waits other threads satisfy: a release, a pulse, a WAIT_ALL whose
     * last object comes, an alert, and one that runs out of time. */
    struct waiter a = {.objs = {s0}, .n = 1, .owner = 2, .ms = -1};
    start(&a);
    v = 1;
    ioctl(s0, SEM_RELEASE, &v);
    finished(&a);
    int pe = make_event(1, 0);
    struct waiter b = {.objs = {pe}, .n = 1, .owner = 2, .ms = -1};
    start(&b);
    ioctl(pe, EVENT_PULSE, &v);
    finished(&b);
    int ws = make_sem(1, 1), we = make_event(0, 0);
    struct waiter c = {.all = 1, .objs = {ws, we}, .n = 2, .owner = 3, .ms = -1};
    start(&c);
    int early = sem_count(ws);
    ioctl(we, EVENT_SET, &v);
    finished(&c);
    int ae = make_event(0, 0);
    struct waiter d = {.objs = {s0}, .n = 1, .alert = ae, .owner = 2, .ms = -1};
    start(&d);
    ioctl(ae, EVENT_SET, &v);
    finished(&d);
    struct waiter e = {.objs = {s0}, .n = 1, .owner = 2, .ms = 100};
    uint64_t t0 = now_ns();
    start(&e);
    finished(&e);
    int waited = now_ns() - t0 >= 90000000;
    printf("nt: woken release=%d,%u pulse=%d,%d all=%d,%u,%d,%d alert=%d,%u timeout=%d,%d\n",
           a.ret, a.index, b.ret, event_signaled(pe), c.ret, c.index, early, sem_count(ws),
           d.ret, d.index, e.ret, waited);

    /* Two threads after one mutex: the second gets it when the first
     * lets go, and an abandoned one is reported. */
    int hm = make_mutex(10, 1);
    struct waiter f = {.objs = {hm}, .n = 1, .owner = 11, .ms = -1};
    start(&f);
    u.owner = 10;
    ioctl(hm, MUTEX_UNLOCK, &u);
    finished(&f);
    mutex_state(hm, &owner, &count);
    struct waiter g = {.objs = {hm}, .n = 1, .owner = 12, .ms = -1};
    start(&g);
    kill = 11;
    ioctl(hm, MUTEX_KILL, &kill);
    finished(&g);
    uint32_t go, gc;
    mutex_state(hm, &go, &gc);
    printf("nt: handoff ret=%d owner=%u count=%u abandoned=%d owner=%u\n", f.ret, owner, count, g.ret, go);

    printf("nt: done\n");
    return 0;
}
