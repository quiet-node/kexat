/*
 * TM/SP-27 reader. It looks for throwaway values through KERN_PROCARGS2, in the
 * output of `ps -E`, or in a crash report, and prints visible or not, and where.
 * It never prints a value or the bytes it read.
 *
 * probe [--as-nobody] live <case> <pid> <control-arg> <name>=<value-file>...
 * probe [--as-nobody] file <case> <path> <control-text> <name>=<value-file>...
 *
 * --as-nobody needs root: the program first proves as root that the object is
 * readable, then becomes the existing account "nobody" for good and probes.
 * Every run needs KXSPIKE_PROBE_CONTROL in its own environment.
 */
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <pwd.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/sysctl.h>
#include <sys/wait.h>
#include <unistd.h>

#define BUF_CAP (8u * 1024u * 1024u)
#define VALUE_CAP 128
#define PART 16 /* this many consecutive characters of a value count as visible */
#define MAX_VALUES 4

struct value {
    char name[16];
    char text[VALUE_CAP];
    size_t len;
};

static struct value values[MAX_VALUES];
static int value_count;
static char buffer[BUF_CAP];
static const char *case_name, *reader;
static const char *control_env;

static void die(const char *what) {
    fprintf(stderr, "probe: %s\n", what);
    printf("INCONCLUSIVE | case=%s reader=%s | %s\n", case_name ? case_name : "-",
           reader ? reader : "-", what);
    exit(2);
}

/* Returns the byte count, -1 with errno on an error, or -2 when the cap is hit. */
static ssize_t read_fd(int fd, char *out, size_t cap) {
    size_t used = 0;
    for (;;) {
        if (used == cap) return -2;
        ssize_t n = read(fd, out + used, cap - used);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) return -1;
        if (n == 0) return (ssize_t)used;
        used += (size_t)n;
    }
}

static void load_value(const char *spec) {
    const char *eq = strchr(spec, '=');
    if (eq == NULL || value_count == MAX_VALUES) die("bad value argument");
    struct value *v = &values[value_count];
    size_t name_len = (size_t)(eq - spec);
    if (name_len == 0 || name_len >= sizeof v->name) die("bad value name");
    memcpy(v->name, spec, name_len);
    int fd = open(eq + 1, O_RDONLY | O_CLOEXEC);
    if (fd < 0) die("cannot open a value file");
    ssize_t n = read_fd(fd, v->text, sizeof v->text);
    close(fd);
    if (n < 2 * PART) die("a value file is too short or too long");
    v->len = (size_t)n;
    value_count++;
}

/* Finds any PART consecutive characters, so a cut value still counts. */
static const char *find_part(const char *data, size_t len, const struct value *v) {
    for (size_t i = 0; i + PART <= v->len; i++) {
        const char *hit = memmem(data, len, v->text + i, PART);
        if (hit != NULL) return hit;
    }
    return NULL;
}

static int has_text(const char *data, size_t len, const char *text) {
    return memmem(data, len, text, strlen(text)) != NULL;
}

/* Returns 0 or the errno of the kernel call. */
static int read_procargs(pid_t pid, size_t *len) {
    int mib[3] = {CTL_KERN, KERN_ARGMAX, 0};
    int argmax = 0;
    size_t size = sizeof argmax;
    if (sysctl(mib, 2, &argmax, &size, NULL, 0) != 0) return errno;
    if (argmax <= 0 || (size_t)argmax > sizeof buffer) return ENOMEM;
    mib[1] = KERN_PROCARGS2;
    mib[2] = pid;
    *len = (size_t)argmax;
    return sysctl(mib, 3, buffer, len, NULL, 0) == 0 ? 0 : errno;
}

/* Offset of the first byte after the argument strings (layout: argc, path, NULs, args, env). */
static size_t environment_offset(size_t len) {
    int argc = 0;
    if (len < sizeof argc) return len;
    memcpy(&argc, buffer, sizeof argc);
    size_t at = sizeof argc;
    while (at < len && buffer[at] != '\0') at++;
    while (at < len && buffer[at] == '\0') at++;
    for (int i = 0; i < argc && at < len; i++) {
        while (at < len && buffer[at] != '\0') at++;
        if (at < len) at++;
    }
    return at;
}

/* `ps -E` for one process; pid 0 makes ps show itself. */
static ssize_t read_ps(pid_t pid) {
    int fds[2];
    if (pipe(fds) != 0) return -1;
    pid_t child = fork();
    if (child < 0) return -1;
    if (child == 0) {
        char text[16];
        snprintf(text, sizeof text, "%d", (int)(pid != 0 ? pid : getpid()));
        if (dup2(fds[1], STDOUT_FILENO) < 0) _exit(71);
        close(fds[0]);
        close(fds[1]);
        execl("/bin/ps", "ps", "-E", "-ww", "-o", "command=", "-p", text, (char *)NULL);
        _exit(71);
    }
    close(fds[1]);
    ssize_t n = read_fd(fds[0], buffer, sizeof buffer);
    close(fds[0]);
    int status = 0;
    if (waitpid(child, &status, 0) != child || !WIFEXITED(status) || WEXITSTATUS(status) != 0)
        return -1;
    return n;
}

static void report(const char *verdict, const char *route, const char *value,
                   const char *where, const char *evidence) {
    printf("%s | case=%s reader=%s route=%s value=%s where=%s | %s\n", verdict, case_name,
           reader, route, value, where, evidence);
}

static void report_all(const char *verdict, const char *route, const char *evidence) {
    for (int i = 0; i < value_count; i++) report(verdict, route, values[i].name, "-", evidence);
}

static void become_nobody(void) {
    struct passwd *pw = getpwnam("nobody");
    if (pw == NULL) die("no account nobody");
    uid_t uid = pw->pw_uid;
    gid_t gid = pw->pw_gid;
    if (setgroups(1, &gid) != 0 || setgid(gid) != 0 || setuid(uid) != 0)
        die("cannot become nobody");
    if (getuid() != uid || geteuid() != uid || setuid(0) == 0) die("still privileged");
}

/* Reads a forked copy of this program: a live process of the same user as the reader. */
static int own_child_readable(const char *control) {
    pid_t child = fork();
    if (child < 0) return 0;
    if (child == 0) {
        alarm(60);
        for (;;) pause();
    }
    size_t len = 0;
    int ok = read_procargs(child, &len) == 0 && has_text(buffer, len, control);
    kill(child, SIGKILL);
    waitpid(child, NULL, 0);
    return ok;
}

static void probe_sysctl(pid_t pid, const char *control, int as_nobody) {
    const char *route = "KERN_PROCARGS2";
    char evidence[256];
    size_t len = 0;

    size_t env_at = 0;
    int self_env = read_procargs(getpid(), &len) == 0;
    if (self_env) {
        env_at = environment_offset(len);
        self_env = has_text(buffer + env_at, len - env_at, control_env);
    }
    int child_ok = own_child_readable(control);

    len = 0;
    int err = read_procargs(pid, &len);
    if (err != 0) {
        /* EPERM from kill means: alive and owned by someone else. A zombie gives 0. */
        int alive_other = kill(pid, 0) != 0 && errno == EPERM;
        snprintf(evidence, sizeof evidence,
                 "call refused, errno=%d (%s); target alive=%s; control: reader reads its own child=%s",
                 err, strerror(err), alive_other ? "yes" : "unknown", child_ok ? "yes" : "no");
        int refused = as_nobody && alive_other && child_ok && (err == EINVAL || err == EPERM);
        report_all(refused ? "OBSERVED NOT VISIBLE" : "INCONCLUSIVE", route, evidence);
        return;
    }
    env_at = environment_offset(len);
    int control_ok = has_text(buffer, env_at, control);
    snprintf(evidence, sizeof evidence,
             "bytes=%zu environment_bytes=%zu; control: argument visible=%s, reader sees own environment=%s",
             len, len - env_at, control_ok ? "yes" : "no", self_env ? "yes" : "no");
    for (int i = 0; i < value_count; i++) {
        const char *hit = find_part(buffer, len, &values[i]);
        if (!control_ok)
            report("INCONCLUSIVE", route, values[i].name, "-", evidence);
        else if (hit != NULL)
            report("OBSERVED VISIBLE", route, values[i].name,
                   (size_t)(hit - buffer) >= env_at ? "environment" : "arguments", evidence);
        else
            report(self_env ? "OBSERVED NOT VISIBLE" : "INCONCLUSIVE", route, values[i].name, "-",
                   evidence);
    }
}

static void probe_ps(pid_t pid, const char *control) {
    const char *route = "ps-E";
    char evidence[256];
    ssize_t n = read_ps(0);
    int self_env = n > 0 && has_text(buffer, (size_t)n, control_env);
    n = read_ps(pid);
    int control_ok = n > 0 && has_text(buffer, (size_t)n, control);
    snprintf(evidence, sizeof evidence,
             "bytes=%zd; control: argument visible=%s, ps shows its own environment=%s", n,
             control_ok ? "yes" : "no", self_env ? "yes" : "no");
    for (int i = 0; i < value_count; i++) {
        if (!control_ok)
            report("INCONCLUSIVE", route, values[i].name, "-", evidence);
        else if (find_part(buffer, (size_t)n, &values[i]) != NULL)
            report("OBSERVED VISIBLE", route, values[i].name, "ps-output", evidence);
        else
            report(self_env ? "OBSERVED NOT VISIBLE" : "INCONCLUSIVE", route, values[i].name, "-",
                   evidence);
    }
}

/* Returns the byte count, or -1 with errno, or -2 when the file is over the cap. */
static ssize_t read_path(const char *path) {
    int fd = open(path, O_RDONLY | O_CLOEXEC | O_NOFOLLOW);
    if (fd < 0) return -1;
    ssize_t n = read_fd(fd, buffer, sizeof buffer);
    int saved = errno;
    close(fd);
    errno = saved;
    return n;
}

static void probe_file(const char *path, const char *control, int as_nobody) {
    const char *route = "crash-report";
    char evidence[256];
    ssize_t n = read_path(path);
    if (n < 0) {
        int err = n == -1 ? errno : EFBIG;
        snprintf(evidence, sizeof evidence, "open or read refused, errno=%d (%s)", err, strerror(err));
        report_all(as_nobody && (err == EACCES || err == EPERM) ? "OBSERVED NOT VISIBLE"
                                                                : "INCONCLUSIVE",
                   route, evidence);
        return;
    }
    int control_ok = has_text(buffer, (size_t)n, control);
    snprintf(evidence, sizeof evidence, "bytes=%zd; control: process name in report=%s", n,
             control_ok ? "yes" : "no");
    for (int i = 0; i < value_count; i++) {
        int hit = find_part(buffer, (size_t)n, &values[i]) != NULL;
        report(!control_ok ? "INCONCLUSIVE" : hit ? "OBSERVED VISIBLE" : "OBSERVED NOT VISIBLE",
               route, values[i].name, hit ? "report-text" : "-", evidence);
    }
}

int main(int argc, char **argv) {
    int as_nobody = argc > 1 && strcmp(argv[1], "--as-nobody") == 0;
    char **a = argv + 1 + as_nobody;
    int left = argc - 1 - as_nobody;
    setvbuf(stdout, NULL, _IOLBF, 0);
    if (left < 5) die("usage: see the comment at the top of probe.c");
    int live = strcmp(a[0], "live") == 0;
    if (!live && strcmp(a[0], "file") != 0) die("unknown mode");
    case_name = a[1];
    reader = as_nobody ? "nobody" : "same-user";
    const char *object = a[2], *control = a[3];
    control_env = getenv("KXSPIKE_PROBE_CONTROL");
    if (control_env == NULL || control_env[0] == '\0' || control[0] == '\0') die("no control text");
    for (int i = 4; i < left; i++) load_value(a[i]);

    pid_t pid = 0;
    if (live) {
        char *end = NULL;
        long parsed = strtol(object, &end, 10);
        if (*end != '\0' || parsed <= 1 || parsed > 999999) die("bad pid");
        pid = (pid_t)parsed;
    }
    if (as_nobody) {
        if (geteuid() != 0) die("--as-nobody needs root");
        size_t len = 0;
        ssize_t n = live ? (read_procargs(pid, &len) == 0 ? (ssize_t)len : -1) : read_path(object);
        if (n <= 0 || !has_text(buffer, (size_t)n, control))
            die("root control failed: the object is gone or is not the expected one");
        become_nobody();
    } else if (geteuid() == 0) {
        die("the same-user probe must not run as root");
    }

    if (live) {
        probe_sysctl(pid, control, as_nobody);
        probe_ps(pid, control);
    } else {
        probe_file(object, control, as_nobody);
    }
    return 0;
}
