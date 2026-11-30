/* mremap as Linux answers it: growing in place when the next page is free
 * (and refusing when it is taken), and EFAULT for an address with nothing
 * mapped, which ART uses to look for free room (dex2oat). Prints the
 * "mr:" line for scripts/test-linux.sh. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>

int main(void) {
    long pg = 4096;
    char *p = mmap(NULL, 3 * pg, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED)
        return 1;
    p[0] = 'x';
    /* The second page taken: no room to grow. */
    errno = 0;
    void *r = mremap(p, pg, 2 * pg, 0);
    int taken = r == MAP_FAILED ? errno : 0;
    /* Free it: grows in place, and keeps what was there. */
    munmap(p + pg, 2 * pg);
    r = mremap(p, pg, 2 * pg, 0);
    int grown = r == p && p[0] == 'x';
    p[pg] = 'y';
    /* Nothing mapped there any more. */
    munmap(p, 2 * pg);
    errno = 0;
    r = mremap(p, pg, 2 * pg, 0);
    int unmapped = r == MAP_FAILED ? errno : 0;
    printf("mr: taken=%d grown=%d unmapped=%d\n", taken, grown, unmapped);
    return 0;
}
