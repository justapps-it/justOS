/* process_vm_readv / process_vm_writev on the process itself, as ART's
 * SafeCopy uses them in its fault handler: memory that is there is copied,
 * an unmapped address is EFAULT, and writing to a read-only page fails.
 * Prints the "pvm:" line for scripts/test-linux.sh. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/uio.h>
#include <unistd.h>

int main(void) {
    char src[64] = "justOS reads itself", dst[64] = {0};
    struct iovec l = {dst, sizeof dst}, r = {src, sizeof src};
    ssize_t n = process_vm_readv(getpid(), &l, 1, &r, 1, 0);
    int read_ok = n == (ssize_t)sizeof src && strcmp(dst, src) == 0;

    char *gone = mmap(NULL, 4096, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    munmap(gone, 4096);
    r.iov_base = gone;
    errno = 0;
    n = process_vm_readv(getpid(), &l, 1, &r, 1, 0);
    int unmapped = n < 0 ? errno : 0;

    char out[16] = {0};
    struct iovec w = {"written", 8}, t = {out, 8};
    n = process_vm_writev(getpid(), &w, 1, &t, 1, 0);
    int write_ok = n == 8 && strcmp(out, "written") == 0;

    char *ro = mmap(NULL, 4096, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    t.iov_base = ro;
    errno = 0;
    n = process_vm_writev(getpid(), &w, 1, &t, 1, 0);
    int readonly = n < 0 ? errno : 0;
    printf("pvm: read=%d unmapped=%d write=%d readonly=%d\n", read_ok, unmapped, write_ok, readonly);
    return 0;
}
