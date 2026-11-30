/* Bind mounts as a container launcher builds its tree (the Android
 * Translation Layer's, bubblewrap): a root folder with the system's /dev
 * and /proc and a folder of the user bound into it, then chroot. Prints
 * "bm:" lines for scripts/test-linux.sh. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <stdio.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

static void put(const char *path, const char *text) {
    int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (fd >= 0) { write(fd, text, strlen(text)); close(fd); }
}

static int get(const char *path, char *buf, int cap) {
    int fd = open(path, O_RDONLY);
    if (fd < 0) return -errno;
    int n = read(fd, buf, cap - 1);
    close(fd);
    buf[n > 0 ? n : 0] = 0;
    return n;
}

int main(void) {
    char cwd[256], buf[128];
    setvbuf(stdout, NULL, _IONBF, 0);
    getcwd(cwd, sizeof cwd);
    mkdir("bmt", 0755); mkdir("bmt/root", 0755); mkdir("bmt/outside", 0755);
    const char *dirs[] = {"dev", "proc", "home", "etc"};
    for (int i = 0; i < 4; i++) { snprintf(buf, sizeof buf, "bmt/root/%s", dirs[i]); mkdir(buf, 0755); }
    put("bmt/root/etc/hello", "inside");
    put("bmt/outside/x", "from outside");

    pid_t child = fork();
    if (child == 0) {
        int un = (unshare(CLONE_NEWNS)) == 0 ? 0 : errno;
        int mp = (mount(NULL, "/", NULL, MS_REC | MS_PRIVATE, NULL)) == 0 ? 0 : errno;
        int b1 = (mount("/dev", "bmt/root/dev", NULL, MS_BIND | MS_REC, NULL)) == 0 ? 0 : errno;
        int b2 = (mount("proc", "bmt/root/proc", "proc", 0, NULL)) == 0 ? 0 : errno;
        int b3 = (mount("bmt/outside", "bmt/root/home", NULL, MS_BIND, NULL)) == 0 ? 0 : errno;
        int missing = mount("bmt/nothing", "bmt/root/home", NULL, MS_BIND, NULL) == -1 ? errno : 0;
        printf("bm: mounts %d %d %d %d %d missing=%d\n", un, mp, b1, b2, b3, missing);
        int cr = (chroot("bmt/root")) == 0 ? 0 : errno;
        int cd = (chdir("/home")) == 0 ? 0 : errno;
        char here[256] = "";
        getcwd(here, sizeof here);
        int n = get("x", buf, sizeof buf);
        printf("bm: chroot %d %d cwd=%s read=%s n=%d\n", cr, cd, here, buf, n);
        get("/etc/hello", buf, sizeof buf);
        struct stat st;
        int null = stat("/dev/null", &st) == 0 && S_ISCHR(st.st_mode);
        int self = access("/proc/self/status", R_OK) == 0;
        printf("bm: etc=%s devnull=%d proc=%d\n", buf, null, self);
        /* New folders inside a bound one (ATL makes ~/.local/share/...). */
        int m1 = mkdir("/home/.l", 0755) == 0 ? 0 : errno;
        int m2 = mkdir("/home/.l/s", 0755) == 0 ? 0 : errno;
        int m3 = mkdir("s2", 0755) == 0 ? 0 : errno;
        int isdir = stat("/home/.l/s", &st) == 0 && S_ISDIR(st.st_mode);
        printf("bm: mkdir %d %d %d dir=%d\n", m1, m2, m3, isdir);
        int um = (umount2("/home", 0)) == 0 ? 0 : errno;
        int gone = access("/home/x", F_OK) == -1 ? errno : 0;
        int again = umount2("/home", 0) == -1 ? errno : 0;
        printf("bm: umount %d gone=%d again=%d\n", um, gone, again);
        _exit(7);
    }
    int status = 0;
    waitpid(child, &status, 0);
    /* The parent never saw the child's mounts. */
    int seen = access("bmt/root/home/x", F_OK) == -1 ? errno : 0;
    printf("bm: done exit=%d parent=%d\n", WEXITSTATUS(status), seen);
    return 0;
}
