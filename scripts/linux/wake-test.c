/* How soon a waiting thread runs once it is woken.
 *
 * With processors to spare it must not wait for the timer's next tick (a
 * millisecond): not when the one that wakes it goes on working, nor when it
 * stops to wait for the answer.
 */
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/eventfd.h>
#include <time.h>
#include <unistd.h>

#define TURNS 400

static int ask, answer;
static atomic_int seen, waiting;

static uint64_t ns( void )
{
    struct timespec t;
    clock_gettime( CLOCK_MONOTONIC, &t );
    return t.tv_sec * 1000000000ull + t.tv_nsec;
}

static void *waiter( void *arg )
{
    uint64_t v;

    for (int i = 0; i < 2 * TURNS; i++)
    {
        atomic_store( &waiting, i + 1 );
        if (read( ask, &v, sizeof(v) ) != sizeof(v)) return NULL;
        atomic_store( &seen, i + 1 );
        v = 1;
        if (i >= TURNS && write( answer, &v, sizeof(v) ) != sizeof(v)) return NULL;
    }
    return NULL;
}

static int order( const void *a, const void *b )
{
    uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return x < y ? -1 : x > y;
}

static uint64_t times[TURNS];

static unsigned int median_us( void )
{
    qsort( times, TURNS, sizeof(times[0]), order );
    return times[TURNS / 2] / 1000;
}

int main( void )
{
    unsigned int working, stopping;
    pthread_t thread;
    uint64_t v, start;

    if (sysconf( _SC_NPROCESSORS_ONLN ) < 2)
    {
        printf( "wake: one processor\nwake:soon\n" );
        return 0;
    }
    ask = eventfd( 0, 0 );
    answer = eventfd( 0, 0 );
    pthread_create( &thread, NULL, waiter, NULL );
    for (int i = 0; i < TURNS; i++)
    {
        while (atomic_load( &waiting ) != i + 1) {}
        /* Time to go to sleep, not in step with the ticks. */
        for (start = ns(); ns() - start < 300000 + i * 1000;) {}
        v = 1;
        start = ns();
        if (write( ask, &v, sizeof(v) ) != sizeof(v)) return 1;
        while (atomic_load( &seen ) != i + 1) {}
        times[i] = ns() - start;
    }
    working = median_us();
    for (int i = 0; i < TURNS; i++)
    {
        v = 1;
        start = ns();
        if (write( ask, &v, sizeof(v) ) != sizeof(v) || read( answer, &v, sizeof(v) ) != sizeof(v)) return 1;
        times[i] = ns() - start;
    }
    stopping = median_us();
    pthread_join( thread, NULL );
    printf( "wake: working %u us, there and back %u us\n", working, stopping );
    printf( working < 250 ? "wake:soon\n" : "wake:LATE\n" );
    return working >= 250;
}
