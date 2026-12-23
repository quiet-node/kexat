/*
 * TM/SP-27 child program. It receives a throwaway value in its environment and
 * another on standard input, records whether it really holds them, and then
 * waits, crashes, or becomes /bin/sleep.
 *
 * target <control-arg> <mode> <status-file> <env-value-file> <stdin-value-file>
 *        [<grandchild-program> <grandchild-control-arg> <grandchild-status-file>]
 * mode: hold | spawn | crash | apple
 */
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define VALUE_MAX 128
#define ENV_NAME "KXSPIKE_VALUE"

static size_t read_all(int fd, char *out, size_t cap) {
    size_t used = 0;
    while (used < cap - 1) {
        ssize_t n = read(fd, out + used, cap - 1 - used);
        if (n <= 0) break;
        used += (size_t)n;
    }
    out[used] = '\0';
    return used;
}

/* True when `value` is not empty and equals the content of the file. */
static int matches_file(const char *value, const char *path) {
    char expected[VALUE_MAX];
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0 || value == NULL || value[0] == '\0') {
        if (fd >= 0) close(fd);
        return 0;
    }
    read_all(fd, expected, sizeof expected);
    close(fd);
    return strcmp(value, expected) == 0;
}

/* The rename makes the status file appear complete or not at all. */
static int write_status(const char *path, int env_held, int stdin_held) {
    char tmp[1024];
    if (snprintf(tmp, sizeof tmp, "%s.tmp", path) >= (int)sizeof tmp) return -1;
    FILE *f = fopen(tmp, "w");
    if (f == NULL) return -1;
    fprintf(f, "%d %s %s\n", (int)getpid(), env_held ? "held" : "not-held",
            stdin_held ? "held" : "not-held");
    if (fclose(f) != 0) return -1;
    return rename(tmp, path);
}

int main(int argc, char **argv) {
    char stdin_value[VALUE_MAX];
    if (argc != 6 && argc != 9) return 64;
    const char *mode = argv[2];

    alarm(3600); /* a forgotten process ends by itself */
    read_all(STDIN_FILENO, stdin_value, sizeof stdin_value);
    int env_held = matches_file(getenv(ENV_NAME), argv[4]);
    int stdin_held = matches_file(stdin_value, argv[5]);

    if (strcmp(mode, "spawn") == 0) {
        if (argc != 9) return 64;
        pid_t pid = fork();
        if (pid < 0) return 71;
        if (pid == 0) {
            execl(argv[6], argv[6], argv[7], "hold", argv[8], argv[4], argv[5], (char *)NULL);
            _exit(71);
        }
    }
    if (write_status(argv[3], env_held, stdin_held) != 0) return 73;

    if (strcmp(mode, "apple") == 0) {
        execl("/bin/sleep", "sleep", "3607", (char *)NULL);
        return 71;
    }
    if (strcmp(mode, "crash") == 0) {
        /* The value is still in this stack frame when the write faults. */
        volatile char *bad = NULL;
        *bad = stdin_value[0];
    }
    for (;;) pause();
}
