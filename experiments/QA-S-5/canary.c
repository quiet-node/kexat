/*
 * Throwaway spike code for QA/S-5: plants generated canaries in a disposable macOS guest and searches raw bytes for them.
 *
 * A canary is "CANARY-" plus 16 random Crockford characters (TESTING_STRATEGY section 1). Nothing here ever prints one: output is
 * offsets, counts and form names. Exit status: 0 the command ran (a verdict may still be FAIL), 1 not run in a guest or bad usage,
 * 2 an error, which is never a PASS.
 */
#include <errno.h>
#include <fcntl.h>
#include <os/log.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/disk.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/sysctl.h>
#include <unistd.h>

#define PREFIX "CANARY-"
#define PREFIX_LEN 7
#define RANDOM_LEN 16
#define VALUE_LEN (PREFIX_LEN + RANDOM_LEN)
#define FRAGMENT_LEN 8
#define WINDOWS (RANDOM_LEN - FRAGMENT_LEN + 1)
#define MAX_FORM (6 * VALUE_LEN) /* JSON \u00XX, the longest form */
#define MAX_PLANT (MAX_FORM + 2) /* one guard byte on each side */

#define CHUNK ((size_t)1 << 20)
#define CARRY (MAX_FORM - 1)
#define MAX_HITS 65536

#define BLOCK 4096
#define FILE_BLOCKS 256
#define FILE_BYTES ((uint64_t)BLOCK * FILE_BLOCKS)
#define SLOT_START 128
#define SLOT_LEN 256

#define LOG_ROUNDS 3
#define GIB ((uint64_t)1 << 30)
#define LOCK_ALIGN 16384 /* mlock needs a page boundary */

/* A masked byte is always 0x80 or higher and every search pattern is below 0x80, so the values file can never cause a hit. */
#define MASK 0x80

enum { LIVE, FREED, LOG, SWAP_NOISE, SWAP_SPARSE, ABSENT, SITES };
enum { RAW, UTF16LE, UTF16BE, BASE64_0, BASE64_1, BASE64_2, HEX_LOWER, HEX_UPPER, PERCENT_LOWER, PERCENT_UPPER, JSON_LOWER, JSON_UPPER, FRAGMENT, FORMS };
#define FULL_FORMS FRAGMENT

static const char *const site_names[SITES] = {"live", "freed", "log", "swap-noise", "swap-sparse", "absent"};
static const char *const form_names[FORMS] = {"raw",       "utf16le",       "utf16be",       "base64-align0", "base64-align1", "base64-align2", "hex-lower",
                                              "hex-upper", "percent-lower", "percent-upper", "json-u-lower",  "json-u-upper",  "fragment-8"};

/* Per site: `full` is planted in every full form; `part` is planted only as an 8-byte window, so a fragment hit is never a full hit. */
static _Alignas(LOCK_ALIGN) struct {
    uint8_t full[SITES][VALUE_LEN];
    uint8_t part[SITES][VALUE_LEN];
} values;

struct pattern {
    uint8_t bytes[MAX_FORM];
    size_t len;
    int site;
    int form;
};

struct hit {
    uint64_t offset;
    int site;
    int form;
};

static _Alignas(LOCK_ALIGN) struct {
    struct pattern patterns[SITES * (FULL_FORMS + WINDOWS)];
    size_t pattern_count;
    uint8_t starts[65536]; /* 1 where some pattern begins with this byte pair */
    uint8_t buf[CARRY + CHUNK];
    size_t carry;    /* bytes at the front of buf kept from the previous chunk */
    uint64_t offset; /* input offset of buf[0] */
    uint64_t count[SITES][FORMS];
    uint64_t first[SITES][FORMS];
    struct hit hits[MAX_HITS]; /* every hit of the two file sites, in input order */
    size_t hit_count;
    bool hits_full;
} scan;

static _Noreturn void die(const char *what)
{
    fprintf(stderr, "ERROR %s: %s\n", what, errno ? strerror(errno) : "failed");
    exit(2);
}

/* ---- Values ---- */

static void random_value(uint8_t *value)
{
    static const char alphabet[] = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

    memcpy(value, PREFIX, PREFIX_LEN);
    for (size_t i = PREFIX_LEN; i < VALUE_LEN; i++)
        value[i] = (uint8_t)alphabet[arc4random_uniform(32)];
}

static void generate_values(void)
{
    for (int site = 0; site < SITES; site++) {
        random_value(values.full[site]);
        random_value(values.part[site]);
    }
}

static void mask_values(uint8_t *out)
{
    const uint8_t *in = (const uint8_t *)&values;

    for (size_t i = 0; i < sizeof(values); i++)
        out[i] = in[i] ^ MASK;
}

static void keygen(const char *path)
{
    uint8_t masked[sizeof(values)];
    int fd = open(path, O_WRONLY | O_CREAT | O_EXCL, 0600);

    if (fd < 0)
        die("create values file");
    generate_values();
    mask_values(masked);
    if (write(fd, masked, sizeof(masked)) != (ssize_t)sizeof(masked) || fcntl(fd, F_FULLFSYNC) != 0 || close(fd) != 0)
        die("write values file");
}

/* Unmasks only the sites in `sites` (a bit set), so a process never holds a value it does not need. */
static void load_values(const char *path, unsigned sites)
{
    uint8_t masked[sizeof(values) + 1];
    int fd = open(path, O_RDONLY);

    if (fd < 0)
        die("open values file");
    if (read(fd, masked, sizeof(masked)) != (ssize_t)sizeof(values)) {
        errno = 0;
        die("values file has the wrong size");
    }
    close(fd);
    for (int site = 0; site < SITES; site++) {
        if (!(sites & (1u << site)))
            continue;
        for (size_t i = 0; i < VALUE_LEN; i++) {
            values.full[site][i] = masked[(size_t)site * VALUE_LEN + i] ^ MASK;
            values.part[site][i] = masked[(size_t)(SITES + site) * VALUE_LEN + i] ^ MASK;
        }
        if (memcmp(values.full[site], PREFIX, PREFIX_LEN) != 0 || memcmp(values.part[site], PREFIX, PREFIX_LEN) != 0) {
            errno = 0;
            die("values file is damaged");
        }
    }
}

/* ---- Forms ---- */

static size_t encode_escape(const uint8_t *value, const char *prefix, const char *digits, uint8_t *out)
{
    size_t n = 0;

    for (size_t i = 0; i < VALUE_LEN; i++) {
        for (const char *p = prefix; *p; p++)
            out[n++] = (uint8_t)*p;
        out[n++] = (uint8_t)digits[value[i] >> 4];
        out[n++] = (uint8_t)digits[value[i] & 15];
    }
    return n;
}

/*
 * Base64 of a value that starts `lead` bytes into a longer input, with random neighbours. With `whole` it returns the full text, as a
 * planted copy would look. Without it, only the characters that no neighbour can change, which is what a scanner can search for.
 */
static size_t encode_base64(const uint8_t *value, size_t lead, bool whole, uint8_t *out)
{
    static const char digits[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    uint8_t in[VALUE_LEN + 4];
    uint8_t text[36];
    size_t in_len = (lead + VALUE_LEN + 2) / 3 * 3;
    size_t n = 0;

    arc4random_buf(in, sizeof(in));
    memcpy(in + lead, value, VALUE_LEN);
    for (size_t i = 0; i < in_len; i += 3) {
        uint32_t group = (uint32_t)in[i] << 16 | (uint32_t)in[i + 1] << 8 | in[i + 2];

        for (int shift = 18; shift >= 0; shift -= 6)
            text[n++] = (uint8_t)digits[group >> shift & 63];
    }
    size_t from = whole ? 0 : (lead * 8 + 5) / 6;
    size_t to = whole ? n : (lead + VALUE_LEN) * 8 / 6;

    memcpy(out, text + from, to - from);
    return to - from;
}

static size_t encode_full(int form, const uint8_t *value, bool whole, uint8_t *out)
{
    static const char lower[] = "0123456789abcdef";
    static const char upper[] = "0123456789ABCDEF";

    switch (form) {
    case RAW:
        memcpy(out, value, VALUE_LEN);
        return VALUE_LEN;
    case UTF16LE:
    case UTF16BE:
        for (size_t i = 0; i < VALUE_LEN; i++) {
            out[2 * i] = form == UTF16LE ? value[i] : 0;
            out[2 * i + 1] = form == UTF16LE ? 0 : value[i];
        }
        return 2 * VALUE_LEN;
    case BASE64_0:
    case BASE64_1:
    case BASE64_2:
        return encode_base64(value, (size_t)(form - BASE64_0), whole, out);
    case HEX_LOWER:
        return encode_escape(value, "", lower, out);
    case HEX_UPPER:
        return encode_escape(value, "", upper, out);
    case PERCENT_LOWER:
        return encode_escape(value, "%", lower, out);
    case PERCENT_UPPER:
        return encode_escape(value, "%", upper, out);
    case JSON_LOWER:
        return encode_escape(value, "\\u00", lower, out);
    case JSON_UPPER:
        return encode_escape(value, "\\u00", upper, out);
    default:
        errno = 0;
        die("unknown form");
    }
}

/* Writes one planted copy. The guard bytes stop a UTF-16 copy next to a zero byte from also matching the other byte order. */
static size_t plant_form(int site, int form, uint8_t *out)
{
    size_t n;

    out[0] = '.';
    if (form == FRAGMENT) {
        memcpy(out + 1, values.part[site] + PREFIX_LEN + arc4random_uniform(WINDOWS), FRAGMENT_LEN);
        n = FRAGMENT_LEN;
    } else {
        n = encode_full(form, values.full[site], true, out + 1);
    }
    out[n + 1] = '.';
    return n + 2;
}

/* One disk block that holds every form, so any block that survives can prove every form. */
static void make_block(int site, uint8_t *block)
{
    memset(block, '.', BLOCK);
    for (int form = 0; form < FORMS; form++)
        plant_form(site, form, block + SLOT_START + form * SLOT_LEN);
}

/* ---- Scanner ---- */

static struct pattern *next_pattern(int site, int form)
{
    struct pattern *p = &scan.patterns[scan.pattern_count++];

    p->site = site;
    p->form = form;
    return p;
}

static void scan_reset(unsigned sites)
{
    memset(&scan, 0, sizeof(scan));
    for (int site = 0; site < SITES; site++) {
        if (!(sites & (1u << site)))
            continue;
        for (int form = 0; form < FULL_FORMS; form++) {
            struct pattern *p = next_pattern(site, form);

            p->len = encode_full(form, values.full[site], false, p->bytes);
        }
        for (size_t window = 0; window < WINDOWS; window++) {
            struct pattern *p = next_pattern(site, FRAGMENT);

            memcpy(p->bytes, values.part[site] + PREFIX_LEN + window, FRAGMENT_LEN);
            p->len = FRAGMENT_LEN;
        }
    }
    for (size_t i = 0; i < scan.pattern_count; i++)
        scan.starts[(size_t)scan.patterns[i].bytes[0] << 8 | scan.patterns[i].bytes[1]] = 1;
}

static void record_hit(const struct pattern *p, uint64_t offset)
{
    if (scan.count[p->site][p->form]++ == 0)
        scan.first[p->site][p->form] = offset;
    if (p->site != LIVE && p->site != FREED)
        return;
    if (scan.hit_count == MAX_HITS)
        scan.hits_full = true;
    else
        scan.hits[scan.hit_count++] = (struct hit){offset, p->site, p->form};
}

/*
 * Searches the `fresh` new bytes that the caller placed after the carried ones. The carry is one byte shorter than the longest pattern,
 * so a copy split over two chunks is seen whole in the second one. A copy that ends inside the carry was counted already.
 */
static void scan_chunk(size_t fresh)
{
    size_t total = scan.carry + fresh;
    size_t keep = total < CARRY ? total : CARRY;

    for (size_t i = 0; i + 1 < total; i++) {
        if (!scan.starts[(size_t)scan.buf[i] << 8 | scan.buf[i + 1]])
            continue;
        for (size_t j = 0; j < scan.pattern_count; j++) {
            const struct pattern *p = &scan.patterns[j];

            if (p->len <= total - i && i + p->len > scan.carry && memcmp(scan.buf + i, p->bytes, p->len) == 0)
                record_hit(p, scan.offset + i);
        }
    }
    memmove(scan.buf, scan.buf + total - keep, keep);
    scan.offset += total - keep;
    scan.carry = keep;
}

/* Scans standard input to its end. A read error, a short device read or an empty input ends the program: no verdict is printed. */
static void scan_input(void)
{
    struct stat st;
    uint64_t size = UINT64_MAX;
    uint64_t done = 0;

    if (fstat(STDIN_FILENO, &st) != 0)
        die("stat input");
    if (S_ISCHR(st.st_mode) || S_ISBLK(st.st_mode)) {
        uint32_t block_size;
        uint64_t block_count;

        if (ioctl(STDIN_FILENO, DKIOCGETBLOCKSIZE, &block_size) != 0 || ioctl(STDIN_FILENO, DKIOCGETBLOCKCOUNT, &block_count) != 0)
            die("read the size of the device");
        size = block_size * block_count;
    }
    while (done < size) {
        size_t want = size - done < CHUNK ? (size_t)(size - done) : CHUNK;
        size_t got = 0;

        while (got < want) {
            ssize_t n = read(STDIN_FILENO, scan.buf + scan.carry + got, want - got);

            if (n < 0 && errno == EINTR)
                continue;
            if (n < 0)
                die("read input");
            if (n == 0)
                break;
            got += (size_t)n;
        }
        scan_chunk(got);
        done += got;
        if (got < want)
            break;
    }
    errno = 0;
    if (done == 0)
        die("input is empty");
    if (size != UINT64_MAX && done != size)
        die("the device ended early");
    printf("INFO bytes scanned: %llu\n", (unsigned long long)done);
}

static uint64_t site_total(int site)
{
    uint64_t total = 0;

    for (int form = 0; form < FORMS; form++)
        total += scan.count[site][form];
    return total;
}

static int missing_forms(int site)
{
    int missing = 0;

    for (int form = 0; form < FORMS; form++)
        missing += scan.count[site][form] == 0;
    return missing;
}

static void print_counts(int site)
{
    for (int form = 0; form < FORMS; form++) {
        printf("INFO %-11s %-13s hits %llu", site_names[site], form_names[form], (unsigned long long)scan.count[site][form]);
        if (scan.count[site][form])
            printf(" first at %llu", (unsigned long long)scan.first[site][form]);
        printf("\n");
    }
}

/* ---- Self-test: the scanner against known offsets, in memory, with its own throwaway values ---- */

static void selftest(void)
{
    const int copies = FORMS * 3; /* each form split over a chunk border after its first byte, in the middle and before its last byte */
    size_t size = (size_t)(copies + 1) * CHUNK;
    uint8_t *image = malloc(size);
    uint64_t expected[FORMS * 3];
    uint64_t total = 0;

    if (!image)
        die("allocate the test image");
    memset(image, '.', size);
    generate_values();
    for (int n = 0; n < copies; n++) {
        uint8_t copy[MAX_FORM];
        int form = n / 3;
        size_t len = FRAGMENT_LEN;

        if (form == FRAGMENT)
            memcpy(copy, values.part[LIVE] + PREFIX_LEN + arc4random_uniform(WINDOWS), len);
        else
            len = encode_full(form, values.full[LIVE], false, copy);
        size_t before = n % 3 == 0 ? 1 : n % 3 == 1 ? len / 2 : len - 1;

        expected[n] = (uint64_t)(n + 1) * CHUNK - before;
        memcpy(image + expected[n], copy, len);
    }
    scan_reset((1u << SITES) - 1);
    for (size_t at = 0; at < size; at += CHUNK) {
        memcpy(scan.buf + scan.carry, image + at, CHUNK);
        scan_chunk(CHUNK);
    }
    free(image);
    errno = 0;
    for (int site = 0; site < SITES; site++)
        total += site_total(site);
    if (total != (uint64_t)copies || scan.hit_count != (size_t)copies)
        die("selftest: wrong number of hits at chunk borders");
    for (int n = 0; n < copies; n++)
        if (scan.hits[n].offset != expected[n] || scan.hits[n].form != n / 3 || scan.hits[n].site != LIVE)
            die("selftest: a hit has the wrong offset or form");

    scan_reset((1u << SITES) - 1);
    make_block(LIVE, scan.buf);
    scan_chunk(BLOCK);
    for (int form = 0; form < FORMS; form++)
        if (scan.count[LIVE][form] != 1)
            die("selftest: a planted block does not hold each form once");
    if (scan.hit_count != FORMS || site_total(ABSENT) != 0)
        die("selftest: a planted block gives extra hits");

    scan_reset((1u << SITES) - 1);
    mask_values(scan.buf);
    scan_chunk(sizeof(values));
    for (int site = 0; site < SITES; site++)
        if (site_total(site) != 0)
            die("selftest: the masked values file gives a hit");
    printf("SELFTEST OK: %d copies over chunk borders at the exact offsets, one block with all %d forms, no hit in the masked values\n", copies, FORMS);
}

/* ---- Planting ---- */

/* Writes, flushes and locates one file. Returns its device offset; the blocks must follow each other on the device. */
static uint64_t plant_file(int dir, const char *name, int site)
{
    uint8_t block[BLOCK];
    off_t start = 0;
    int fd = openat(dir, name, O_RDWR | O_CREAT | O_EXCL, 0600);

    if (fd < 0)
        die("create a plant file");
    for (int i = 0; i < FILE_BLOCKS; i++) {
        make_block(site, block);
        if (write(fd, block, BLOCK) != BLOCK)
            die("write a plant file");
    }
    if (fcntl(fd, F_FULLFSYNC) != 0)
        die("flush a plant file");
    for (off_t at = 0; at < (off_t)FILE_BYTES;) {
        struct log2phys where = {.l2p_contigbytes = (off_t)FILE_BYTES - at, .l2p_devoffset = at};

        if (fcntl(fd, F_LOG2PHYS_EXT, &where) != 0)
            die("locate a plant file");
        if (at == 0)
            start = where.l2p_devoffset;
        errno = 0;
        if (where.l2p_contigbytes <= 0 || where.l2p_devoffset != start + at)
            die("a plant file is not one contiguous extent");
        at += where.l2p_contigbytes;
    }
    close(fd);
    return (uint64_t)start;
}

static void plant_files(const char *dir_path)
{
    int dir = open(dir_path, O_RDONLY | O_DIRECTORY);

    if (dir < 0)
        die("open the plant directory");
    uint64_t live = plant_file(dir, "live.bin", LIVE);
    uint64_t freed = plant_file(dir, "freed.bin", FREED);

    if (unlinkat(dir, "freed.bin", 0) != 0)
        die("delete the freed file");
    sync();
    if (fcntl(dir, F_FULLFSYNC) != 0)
        die("flush the deletion");
    if (faccessat(dir, "freed.bin", F_OK, 0) == 0 || errno != ENOENT)
        die("the freed file is still there");
    printf("LIVE_OFFSET %llu\nFREED_OFFSET %llu\n", (unsigned long long)live, (unsigned long long)freed);
}

/* UTF-16 holds zero bytes, so those two forms go out as raw data and the others as strings. */
static void plant_log(void)
{
    os_log_t log = os_log_create("invalid.kexat.spike", "qa-s-5");

    for (int round = 0; round < LOG_ROUNDS; round++) {
        for (int form = 0; form < FORMS; form++) {
            uint8_t copy[MAX_PLANT + 1] = {0};
            size_t len = plant_form(LOG, form, copy);

            if (form == UTF16LE || form == UTF16BE)
                os_log(log, "kxqa5 form %{public}s %{public}.*P", form_names[form], (int)len, copy);
            else
                os_log(log, "kxqa5 form %{public}s %{public}s", form_names[form], (const char *)copy);
        }
        sleep(5);
    }
    printf("LOG_EVENTS %d\n", LOG_ROUNDS * FORMS);
}

static uint64_t swap_used(void)
{
    struct xsw_usage usage;
    size_t len = sizeof(usage);

    if (sysctlbyname("vm.swapusage", &usage, &len, NULL, 0) != 0)
        die("read vm.swapusage");
    printf("INFO vm.swapusage used %llu bytes, encrypted flag %d\n", (unsigned long long)usage.xsu_used, usage.xsu_encrypted != 0);
    return usage.xsu_used;
}

/*
 * Writes more random data than the guest has memory, then holds it until the guest is stopped. Seven of eight pages are noise with one
 * form each: noise cannot be compressed, so when there is more of it than memory, part of it must be in swap. Every eighth page is
 * zeros with one form: the usual shape of a real leak, and one the kernel compresses before it swaps.
 */
static void plant_swap(void)
{
    uint64_t memory;
    size_t len = sizeof(memory);
    size_t page = (size_t)getpagesize();
    struct statfs fs;

    if (sysctlbyname("hw.memsize", &memory, &len, NULL, 0) != 0)
        die("read hw.memsize");
    uint64_t bytes = memory + memory / 4 + 4 * GIB;

    if (statfs("/private/var/vm", &fs) != 0)
        die("read the free space");
    errno = 0;
    if ((uint64_t)fs.f_bavail * fs.f_bsize < bytes + 8 * GIB)
        die("not enough free disk space to swap safely");
    uint8_t *map = mmap(NULL, bytes, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);

    if (map == MAP_FAILED)
        die("reserve memory");
    for (uint64_t i = 0; i < bytes / page; i++) {
        uint8_t *at = map + i * page;
        bool sparse = i % 8 == 7;

        if (!sparse)
            arc4random_buf(at, page);
        plant_form(sparse ? SWAP_SPARSE : SWAP_NOISE, (int)(i % FORMS), at + arc4random_uniform((uint32_t)(page - MAX_PLANT)));
    }
    sleep(10);
    uint64_t noise = bytes / 8 * 7;
    bool proven = noise > memory + GIB && swap_used() > GIB;

    printf("INFO noise written %llu bytes, guest memory %llu bytes\n", (unsigned long long)noise, (unsigned long long)memory);
    printf("SWAP_PROVEN %d\n", proven);
    fflush(stdout);
    for (;;)
        pause();
}

/* ---- Verdicts ---- */

/* The negative control: a value that was never planted must not be found, or no hit means anything. */
static bool absent_is_clean(void)
{
    uint64_t hits = site_total(ABSENT);

    printf("INFO never-planted canary: %llu hits\n", (unsigned long long)hits);
    return hits == 0;
}

static void judge_log(uint64_t events)
{
    print_counts(LOG);
    int missing = missing_forms(LOG);

    if (!absent_is_clean())
        printf("INCONCLUSIVE log: the never-planted canary was found\n");
    else if (events < LOG_ROUNDS * FORMS)
        printf("INCONCLUSIVE log: the archive shows %llu of %d planted events\n", (unsigned long long)events, LOG_ROUNDS * FORMS);
    else if (missing)
        printf("FAIL log: %d of %d forms not found in the raw archive bytes\n", missing, FORMS);
    else
        printf("PASS log: all %d forms found in the raw archive bytes\n", FORMS);
}

/* Finds the live file as 256 raw hits exactly one block apart, and returns the image offset where it starts. */
static bool find_live_file(int64_t *start)
{
    uint64_t run_start = 0;
    uint64_t run = 0;

    for (size_t i = 0; i < scan.hit_count; i++) {
        const struct hit *h = &scan.hits[i];

        if (h->site != LIVE || h->form != RAW)
            continue;
        if (run && h->offset == run_start + run * BLOCK) {
            run++;
        } else {
            run_start = h->offset;
            run = 1;
        }
        if (run == FILE_BLOCKS) {
            *start = (int64_t)run_start - SLOT_START - RAW * SLOT_LEN - 1;
            return true;
        }
    }
    return false;
}

static void judge_freed(int64_t live_start, uint64_t live, uint64_t freed, uint64_t snapshots)
{
    uint64_t found[FORMS] = {0};
    int missing = 0;
    int zero_blocks = 0;

    if (scan.hits_full) {
        printf("INCONCLUSIVE freed: too many hits to place\n");
        return;
    }
    /* Both offsets come from the same call in the guest, so their difference holds whatever the offsets are relative to. */
    int64_t start = live_start + ((int64_t)freed - (int64_t)live);

    printf("INFO live file at image offset %lld, freed blocks at %lld\n", (long long)live_start, (long long)start);
    for (size_t i = 0; i < scan.hit_count; i++) {
        const struct hit *h = &scan.hits[i];

        if (h->site == FREED && (int64_t)h->offset >= start && (int64_t)h->offset < start + (int64_t)FILE_BYTES)
            found[h->form]++;
    }
    for (int form = 0; form < FORMS; form++) {
        printf("INFO freed blocks: %-13s hits %llu of %d\n", form_names[form], (unsigned long long)found[form], FILE_BLOCKS);
        missing += found[form] == 0;
    }
    for (int i = 0; i < FILE_BLOCKS; i++) {
        static const uint8_t zeros[BLOCK] = {0};
        uint8_t block[BLOCK];

        if (start < 0 || pread(STDIN_FILENO, block, BLOCK, start + i * BLOCK) != BLOCK) {
            printf("INCONCLUSIVE freed: the freed blocks cannot be read back\n");
            return;
        }
        zero_blocks += memcmp(block, zeros, BLOCK) == 0;
    }
    printf("INFO freed blocks that now read as zeros: %d of %d\n", zero_blocks, FILE_BLOCKS);
    if (snapshots)
        printf("INCONCLUSIVE freed: a snapshot may still hold the blocks, so they are not proven free\n");
    else if (missing == FORMS)
        printf("INCONCLUSIVE freed: the live file was found, but nothing is left in the freed blocks (erased or reused)\n");
    else if (missing)
        printf("FAIL freed: %d of %d forms not found in the freed blocks\n", missing, FORMS);
    else
        printf("PASS freed: all %d forms found in freed blocks\n", FORMS);
}

/* Only the noise pages are proven to have been swapped, so only a form missing from them is a failure of the scanner. */
static void judge_swap(bool proven)
{
    int missing_noise = missing_forms(SWAP_NOISE);
    int missing_sparse = missing_forms(SWAP_SPARSE);

    if (!proven)
        printf("INCONCLUSIVE swap: the guest did not prove that planted pages were swapped out\n");
    else if (missing_noise)
        printf("FAIL swap: forms not found: %d of %d in noise pages, %d of %d in sparse pages\n", missing_noise, FORMS, missing_sparse, FORMS);
    else if (missing_sparse)
        printf("INCONCLUSIVE swap: %d of %d forms not found in sparse pages, which are not proven to have been swapped out\n", missing_sparse, FORMS);
    else
        printf("PASS swap: all %d forms found from both kinds of page\n", FORMS);
}

static void judge_image(uint64_t live, uint64_t freed, uint64_t swap_proven, uint64_t snapshots)
{
    int64_t live_start;

    for (int site = 0; site < SITES; site++)
        print_counts(site);
    if (!absent_is_clean()) {
        printf("INCONCLUSIVE freed: the never-planted canary was found\nINCONCLUSIVE swap: the never-planted canary was found\n");
        return;
    }
    /* The positive control: without the live file, nothing shows that this is the target's image or that it is readable. */
    if (!find_live_file(&live_start)) {
        const char *why = scan.hits_full ? "too many hits to place the live control file"
                          : site_total(LIVE) ? "the live control file was found only in part"
                                             : "the live control file was not found (wrong image, or encrypted image)";

        printf("INCONCLUSIVE freed: %s\nINCONCLUSIVE swap: %s\n", why, why);
        return;
    }
    judge_freed(live_start, live, freed, snapshots);
    judge_swap(swap_proven == 1);
}

/* ---- Command line ---- */

static uint64_t parse_number(const char *text)
{
    char *end;

    errno = 0;
    unsigned long long number = strtoull(text, &end, 10);

    if (errno || end == text || *end || *text < '0' || *text > '9' || number > INT64_MAX) {
        fprintf(stderr, "ERROR bad number on the command line\n");
        exit(1);
    }
    return number;
}

int main(int argc, char **argv)
{
    int guest = 0;
    size_t len = sizeof(guest);
    const char *command = argc > 1 ? argv[1] : "";

    if (sysctlbyname("kern.hv_vmm_present", &guest, &len, NULL, 0) != 0 || guest != 1) {
        fprintf(stderr, "REFUSED: this is not a virtual machine guest\n");
        return 1;
    }
    /* Keeps the search patterns out of swap: they would be hits that nobody planted. */
    if (mlock(&values, sizeof(values)) != 0 || mlock(&scan, sizeof(scan)) != 0)
        die("lock memory");

    if (strcmp(command, "keygen") == 0 && argc == 3) {
        keygen(argv[2]);
    } else if (strcmp(command, "selftest") == 0 && argc == 2) {
        selftest();
    } else if (strcmp(command, "plant-log") == 0 && argc == 3) {
        load_values(argv[2], 1u << LOG);
        plant_log();
    } else if (strcmp(command, "plant-swap") == 0 && argc == 3) {
        load_values(argv[2], 1u << SWAP_NOISE | 1u << SWAP_SPARSE);
        plant_swap();
    } else if (strcmp(command, "plant-files") == 0 && argc == 4) {
        load_values(argv[2], 1u << LIVE | 1u << FREED);
        plant_files(argv[3]);
    } else if (strcmp(command, "count-log") == 0 && argc == 3) {
        load_values(argv[2], 1u << LOG);
        scan_reset(1u << LOG);
        scan_input();
        print_counts(LOG);
    } else if (strcmp(command, "judge-log") == 0 && argc == 4) {
        uint64_t events = parse_number(argv[3]);

        load_values(argv[2], 1u << LOG | 1u << ABSENT);
        scan_reset(1u << LOG | 1u << ABSENT);
        scan_input();
        judge_log(events);
    } else if (strcmp(command, "judge-image") == 0 && argc == 7) {
        uint64_t live = parse_number(argv[3]);
        uint64_t freed = parse_number(argv[4]);
        uint64_t swap_proven = parse_number(argv[5]);
        uint64_t snapshots = parse_number(argv[6]);

        load_values(argv[2], (1u << SITES) - 1);
        scan_reset((1u << SITES) - 1);
        scan_input();
        judge_image(live, freed, swap_proven, snapshots);
    } else {
        fprintf(stderr, "usage: canary keygen FILE | selftest | plant-log FILE | plant-swap FILE | plant-files FILE DIR |\n"
                        "       count-log FILE < BYTES | judge-log FILE EVENTS < BYTES | judge-image FILE LIVE FREED SWAP_PROVEN SNAPSHOTS < DISK\n");
        return 1;
    }
    return 0;
}
