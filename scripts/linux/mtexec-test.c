// execve from a process with several threads (glibc, dynamic): the other
// threads end wherever they are (blocked in read, waiting on a futex,
// spinning in user mode), the program starts again with one thread whose
// id is the process's, and descriptors without close-on-exec stay. First
// from a thread that is not the main one, then from the main one.
#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

static int never[2];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cond = PTHREAD_COND_INITIALIZER;
static volatile int spin;
static char *self_argv[4];

static void *reader(void *arg) {
    char c;
    (void)arg;
    read(never[0], &c, 1); // nobody writes: blocked until it ends
    return NULL;
}

static void *waiter(void *arg) {
    (void)arg;
    pthread_mutex_lock(&lock);
    for (;;) pthread_cond_wait(&cond, &lock);
    return NULL;
}

static void *spinner(void *arg) {
    (void)arg;
    for (;;) spin++;
    return NULL;
}

static void *execer(void *arg) {
    (void)arg;
    usleep(200 * 1000);
    execv("/proc/self/exe", self_argv);
    printf("mx: exec from a thread failed: %s\n", strerror(errno));
    exit(1);
}

static void start_threads(void) {
    pthread_t t;
    pipe(never);
    pthread_create(&t, NULL, reader, NULL);
    pthread_create(&t, NULL, waiter, NULL);
    pthread_create(&t, NULL, spinner, NULL);
}

static int same_id(void) {
    return syscall(SYS_gettid) == getpid();
}

int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IONBF, 0);
    if (argc >= 3 && strcmp(argv[1], "thread") == 0) {
        // Started again by a thread: the pipe of the first program is here.
        char kept[8] = {0};
        int fd = atoi(argv[2]);
        read(fd, kept, 4);
        printf("mx: from a thread argc=%d tid=pid %d kept=%s\n", argc, same_id(), kept);
        start_threads();
        usleep(200 * 1000);
        char *again[] = {argv[0], "main", NULL};
        execv("/proc/self/exe", again);
        printf("mx: exec from main failed: %s\n", strerror(errno));
        return 1;
    }
    if (argc >= 2 && strcmp(argv[1], "main") == 0) {
        printf("mx: from main tid=pid %d\n", same_id());
        return 0;
    }
    int p[2];
    pipe(p);
    write(p[1], "kept", 4);
    static char fd[12];
    snprintf(fd, sizeof fd, "%d", p[0]);
    self_argv[0] = argv[0];
    self_argv[1] = "thread";
    self_argv[2] = fd;
    start_threads();
    pthread_t t;
    pthread_create(&t, NULL, execer, NULL);
    pthread_join(t, NULL); // the main thread waits in a futex meanwhile
    printf("mx: still here\n");
    return 1;
}
