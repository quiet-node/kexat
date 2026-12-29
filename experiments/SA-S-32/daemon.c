// The small program of SA/S-32 (IMPLEMENTATION_PLAN section 2). It writes the account it runs as to the file that its one argument names. SPIKE_TAG is set at build time: "genuine" or "foreign", so the two builds of this source have different CDHashes.
#include <pwd.h>
#include <stdio.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    uid_t uid = geteuid();
    struct passwd *account = getpwuid(uid);
    if (account == NULL) return 1;
    // The script reads the file without root rights.
    umask(022);
    FILE *out = fopen(argv[1], "w");
    if (out == NULL) return 1;
    int written = fprintf(out, "%s account=%s uid=%u\n", SPIKE_TAG, account->pw_name, (unsigned)uid);
    return fclose(out) != 0 || written < 0;
}
