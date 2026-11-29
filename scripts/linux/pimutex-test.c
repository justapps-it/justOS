/* Priority-inheritance mutexes as glibc makes them (PTHREAD_PRIO_INHERIT:
 * FUTEX_LOCK_PI, FUTEX_UNLOCK_PI, FUTEX_TRYLOCK_PI), which Chromium's and
 * Steam's threads use: threads contending one, trylock on a held one, and
 * a robust one whose owner ends holding it. Prints "pi:" lines for
 * scripts/test-linux.sh. */
#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stdio.h>

static pthread_mutex_t m;
static long counter;

static void *work(void *arg) {
    (void)arg;
    for (int i = 0; i < 100000; i++) {
        pthread_mutex_lock(&m);
        counter++;
        pthread_mutex_unlock(&m);
    }
    return NULL;
}

static pthread_mutex_t robust;

static void *die_holding(void *arg) {
    (void)arg;
    pthread_mutex_lock(&robust);
    return NULL; /* ends holding it */
}

static void *try_it(void *arg) {
    return (void *)(long)pthread_mutex_trylock((pthread_mutex_t *)arg);
}

int main(void) {
    pthread_mutexattr_t a;
    pthread_mutexattr_init(&a);
    pthread_mutexattr_setprotocol(&a, PTHREAD_PRIO_INHERIT);
    pthread_mutex_init(&m, &a);
    pthread_t t[4];
    for (int i = 0; i < 4; i++)
        pthread_create(&t[i], NULL, work, NULL);
    for (int i = 0; i < 4; i++)
        pthread_join(t[i], NULL);
    printf("pi: counter=%ld\n", counter);

    pthread_mutex_lock(&m);
    pthread_t tt;
    void *r;
    pthread_create(&tt, NULL, try_it, &m);
    pthread_join(tt, &r);
    pthread_mutex_unlock(&m);
    printf("pi: trylock busy=%d\n", (long)r == EBUSY);

    pthread_mutexattr_setrobust(&a, PTHREAD_MUTEX_ROBUST);
    pthread_mutex_init(&robust, &a);
    pthread_create(&tt, NULL, die_holding, NULL);
    pthread_join(tt, NULL);
    int got = pthread_mutex_lock(&robust);
    int made = got == EOWNERDEAD ? pthread_mutex_consistent(&robust) : -1;
    pthread_mutex_unlock(&robust);
    printf("pi: robust ownerdead=%d consistent=%d\n", got == EOWNERDEAD, made);
    return 0;
}
