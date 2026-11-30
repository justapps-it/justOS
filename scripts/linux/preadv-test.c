/* preadv / pwritev and their v2, as dex2oat writes its files: at an
 * offset without moving the file position, or at the position with -1.
 * Prints the "pv2:" line for scripts/test-linux.sh. */
#define _GNU_SOURCE
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/uio.h>
#include <unistd.h>

int main(void) {
    int fd = open("pv2.tmp", O_RDWR | O_CREAT | O_TRUNC, 0644);
    if (fd < 0)
        return 1;
    struct iovec w[2] = {{"hello ", 6}, {"world", 5}};
    ssize_t a = pwritev(fd, w, 2, 4);
    off_t pos = lseek(fd, 0, SEEK_CUR);
    struct iovec w2 = {"[v2]", 4};
    ssize_t b = pwritev2(fd, &w2, 1, -1, 0);
    char x[8] = {0}, y[16] = {0};
    struct iovec r[2] = {{x, 4}, {y, 11}};
    ssize_t c = preadv2(fd, r, 2, 0, 0);
    printf("pv2: wrote=%zd pos=%ld v2=%zd read=%zd head=%s tail=%s\n", a, (long)pos, b, c, x, y);
    unlink("pv2.tmp");
    return 0;
}
