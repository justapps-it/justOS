/* Named pipes, and what a program that ends while it waits leaves open.
 *
 * Prints "fifo: NAME ok" for each part, or the line that failed.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#define NAME "/tmp/fifo-test"
#define CK(x) do { if (!(x)) { printf( "fifo: line %d: %s, errno %d\n", __LINE__, #x, errno ); return; } } while (0)

static short state( int fd, short what )
{
    struct pollfd p = { fd, what, 0 };
    return poll( &p, 1, 0 ) < 0 ? -1 : p.revents;
}

static void names( void )
{
    struct stat st;
    int fd;

    unlink( NAME );
    unlink( NAME "2" );
    umask( 022 );
    CK( !mkfifo( NAME, 0666 ) );
    CK( mkfifo( NAME, 0666 ) == -1 && errno == EEXIST );
    CK( !stat( NAME, &st ) && S_ISFIFO( st.st_mode ) && (st.st_mode & 0777) == 0644 );
    CK( !access( NAME, F_OK ) );
    CK( !chmod( NAME, 0600 ) && !stat( NAME, &st ) && (st.st_mode & 0777) == 0600 );
    CK( open( NAME, O_RDWR | O_CREAT | O_EXCL, 0600 ) == -1 && errno == EEXIST );
    CK( !rename( NAME, NAME "2" ) && access( NAME, F_OK ) == -1 && !access( NAME "2", F_OK ) );
    CK( !unlink( NAME "2" ) && stat( NAME "2", &st ) == -1 && errno == ENOENT );
    CK( mkfifo( "/tmp/no-such-folder/x", 0600 ) == -1 && errno == ENOENT );
    CK( !mknod( NAME, S_IFREG | 0600, 0 ) && !stat( NAME, &st ) && S_ISREG( st.st_mode ) && !unlink( NAME ) );
    CK( (fd = open( NAME, O_RDONLY )) == -1 && errno == ENOENT );
    puts( "fifo: names ok" );
}

static void alone( void )
{
    char b[8];
    int r, w, both;

    CK( !mkfifo( NAME, 0600 ) );
    CK( open( NAME, O_WRONLY | O_NONBLOCK ) == -1 && errno == ENXIO );
    CK( (r = open( NAME, O_RDONLY | O_NONBLOCK )) >= 0 );
    CK( state( r, POLLIN ) == 0 );                 /* nobody came yet: not the end */
    CK( read( r, b, 8 ) == 0 );
    CK( (w = open( NAME, O_WRONLY | O_NONBLOCK )) >= 0 );
    CK( read( r, b, 8 ) == -1 && errno == EAGAIN );
    CK( write( w, "abc", 3 ) == 3 && state( r, POLLIN ) == POLLIN );
    CK( !close( w ) && state( r, POLLIN ) == (POLLIN | POLLHUP) );
    CK( read( r, b, 8 ) == 3 && !memcmp( b, "abc", 3 ) && read( r, b, 8 ) == 0 );
    CK( !close( r ) );
    CK( (both = open( NAME, O_RDWR | O_NONBLOCK )) >= 0 );
    CK( state( both, POLLIN | POLLOUT ) == POLLOUT );
    CK( write( both, "xy", 2 ) == 2 && read( both, b, 8 ) == 2 && b[1] == 'y' );
    CK( write( both, "left", 4 ) == 4 && !close( both ) );
    CK( (both = open( NAME, O_RDWR | O_NONBLOCK )) >= 0 && read( both, b, 8 ) == -1 && errno == EAGAIN );
    CK( !close( both ) );
    puts( "fifo: alone ok" );
}

static void meeting( void )
{
    char b[8] = "";
    int r, s;
    pid_t p;

    if (!(p = fork()))
    {
        int w;
        usleep( 200000 );
        w = open( NAME, O_WRONLY );
        _exit( write( w, "hello", 5 ) != 5 );
    }
    CK( (r = open( NAME, O_RDONLY )) >= 0 && read( r, b, 8 ) == 5 && !strcmp( b, "hello" ) && read( r, b, 8 ) == 0 );
    CK( waitpid( p, &s, 0 ) == p && s == 0 && !close( r ) );
    /* The writer that waits is ended: its end does not stay. */
    if (!(p = fork()))
    {
        open( NAME, O_WRONLY );
        _exit( 0 );
    }
    usleep( 200000 );
    CK( !kill( p, SIGKILL ) && waitpid( p, &s, 0 ) == p );
    CK( (r = open( NAME, O_RDONLY | O_NONBLOCK )) >= 0 && state( r, POLLIN ) == 0 && !close( r ) );
    CK( !unlink( NAME ) );
    puts( "fifo: meeting ok" );
}

static void *reads( void *fd )
{
    char c;
    return (void *)read( *(int *)fd, &c, 1 );
}

/* A thread waits on a socket (or a pipe) as its process ends: who has the
 * other end sees it. */
static void ended( int killed )
{
    int s[2], p[2], st;
    pthread_t t;
    char c;
    pid_t pid;

    signal( SIGPIPE, SIG_IGN );
    CK( !socketpair( AF_UNIX, SOCK_STREAM, 0, s ) && !pipe( p ) );
    if (!(pid = fork()))
    {
        close( s[0] );
        close( p[1] );
        pthread_create( &t, NULL, reads, &s[1] );
        pthread_create( &t, NULL, reads, &p[0] );
        usleep( 200000 );
        if (killed) pause();
        _exit( 0 );
    }
    close( s[1] );
    close( p[0] );
    usleep( 400000 );
    if (killed) kill( pid, SIGKILL );
    CK( waitpid( pid, &st, 0 ) == pid );
    usleep( 300000 );
    CK( state( s[0], POLLIN ) & POLLHUP );
    CK( read( s[0], &c, 1 ) == 0 );
    CK( write( p[1], "x", 1 ) == -1 && errno == EPIPE );
    close( s[0] );
    close( p[1] );
    printf( "fifo: %s ok\n", killed ? "killed" : "ended" );
}

int main( void )
{
    setbuf( stdout, NULL );
    names();
    alone();
    meeting();
    ended( 0 );
    ended( 1 );
    return 0;
}
