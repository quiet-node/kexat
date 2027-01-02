/* Not for merge (#744). Stands in front of mlock and writes down every refusal and every new peak of
   the locked memory of the process. It changes no result. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <unistd.h>

static long peak;
static pthread_mutex_t one = PTHREAD_MUTEX_INITIALIZER;

static long locked(void) {
    char text[4096];
    int file = open("/proc/self/status", O_RDONLY | O_CLOEXEC);
    if (file < 0) return -1;
    ssize_t length = read(file, text, sizeof text - 1);
    close(file);
    if (length < 0) return -1;
    text[length] = 0;
    char *line = strstr(text, "VmLck:");
    return line ? atol(line + 6) : -1;
}

static void note(const char *what, size_t length, int error, long now) {
    const char *path = getenv("LOCKS_LOG");
    if (!path) return;
    char name[17] = "", line[256];
    prctl(PR_GET_NAME, name);
    int size = snprintf(line, sizeof line, "%s pid=%d thread=%s bytes=%zu errno=%d locked=%ldkB\n",
                        what, getpid(), name, length, error, now);
    int file = open(path, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0600);
    if (file >= 0) {
        if (write(file, line, size) < 0) { /* The counts at the end show a missing line. */ }
        close(file);
    }
}

int mlock(const void *start, size_t length) {
    static int (*real)(const void *, size_t);
    if (!real) real = (int (*)(const void *, size_t))dlsym(RTLD_NEXT, "mlock");
    int result = real(start, length);
    int error = errno;
    if (result != 0) {
        note("REFUSED", length, error, locked());
    } else if (getenv("LOCKS_PEAK")) {
        long now = locked();
        pthread_mutex_lock(&one);
        int more = now > peak + 15;
        if (more) peak = now;
        pthread_mutex_unlock(&one);
        if (more) note("PEAK", length, 0, now);
    }
    errno = error;
    return result;
}
