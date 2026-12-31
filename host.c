// Time, terminal and SQLite bindings (POSIX and Windows). All byte slices are borrowed for one call.
#ifdef _WIN32
#define _CRT_SECURE_NO_WARNINGS
#include <winsqlite/winsqlite3.h>
#include <io.h>
#else
#define _GNU_SOURCE
#include <sqlite3.h>
#include <unistd.h>
#include <signal.h>
#endif
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static char *cal_dup(const char *s, size_t n) {
    char *p = (char *)malloc(n + 1);
    if (!p) return NULL;
    if (n) memcpy(p, s, n);
    p[n] = 0;
    return p;
}

static int cal_month(const char *m) {
    static const char *const names[12] = {
        "Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"
    };
    for (int i = 0; i < 12; i++) {
        if (strcmp(m, names[i]) == 0) return i;
    }
    return -1;
}

static int64_t cal_utc_mktime(struct tm *t) {
#ifdef _WIN32
    return (int64_t)_mkgmtime(t);
#else
    return (int64_t)timegm(t);
#endif
}

int64_t cal_now(void) { return (int64_t)time(NULL) * 1000; }

int64_t cal_parse(const char *s, size_t n) {
    char buf[128];
    if (!n || n >= sizeof buf) return 0;
    memcpy(buf, s, n);
    buf[n] = 0;
    struct tm t;
    memset(&t, 0, sizeof t);

    if (n == 10) {
        int y = 0, mo = 0, d = 0;
        char extra = 0;
        if (sscanf(buf, "%4d-%2d-%2d%c", &y, &mo, &d, &extra) == 3 &&
            y >= 1970 && mo >= 1 && mo <= 12 && d >= 1 && d <= 31) {
            t.tm_year = y - 1900;
            t.tm_mon = mo - 1;
            t.tm_mday = d;
            t.tm_isdst = -1;
            return (int64_t)mktime(&t) * 1000;
        }
        return 0;
    }

    char day[32], mon[8], ampm[4];
    int mday = 0, year = 0, hour = 0, min = 0, pos = 0;
    if (sscanf(buf, "%31[^,], %7s %d, %d, %d:%d %3s (UTC%n",
               day, mon, &mday, &year, &hour, &min, ampm, &pos) != 7 || pos <= 0) {
        return 0;
    }
    int mi = cal_month(mon);
    if (mi < 0 || year < 1970 || mday < 1 || mday > 31 || hour < 1 || hour > 12 || min < 0 || min > 59) {
        return 0;
    }
    if (strcmp(ampm, "AM") == 0) {
        if (hour == 12) hour = 0;
    } else if (strcmp(ampm, "PM") == 0) {
        if (hour != 12) hour += 12;
    } else {
        return 0;
    }
    t.tm_year = year - 1900;
    t.tm_mon = mi;
    t.tm_mday = mday;
    t.tm_hour = hour;
    t.tm_min = min;

    const char *p = buf + pos;
    int h = 0, m = 0;
    if (*p == '+' || *p == '-') {
        if (sscanf(p + 1, "%2d:%2d", &h, &m) < 1 || h > 23 || m > 59) return 0;
        if (*p == '-') { h = -h; m = -m; }
    }
    return (cal_utc_mktime(&t) - h * 3600 - m * 60) * 1000;
}

uint64_t cal_date(int64_t ms, int32_t utc, char *out, size_t cap) {
    time_t sec = (time_t)(ms / 1000);
    struct tm t;
#ifdef _WIN32
    if ((utc ? _gmtime64_s(&t, &sec) : _localtime64_s(&t, &sec)) != 0) return 0;
#else
    if (!(utc ? gmtime_r(&sec, &t) : localtime_r(&sec, &t))) return 0;
#endif
    return (uint64_t)strftime(out, cap, utc ? "%Y-%m-%dT%H:%M:%S" : "%Y-%m-%d %H:%M:%S", &t);
}

uint64_t cal_real(const char *s, size_t n, char *out, size_t cap) {
    char *name = cal_dup(s, n);
    if (!name) return 0;
#ifdef _WIN32
    if (_access(name, 0) != 0) { free(name); return 0; }
    char *path = _fullpath(NULL, name, 0);
#else
    char *path = realpath(name, NULL);
#endif
    free(name);
    if (!path) return 0;
    size_t len = strlen(path);
    if (len > cap) len = 0;
    memcpy(out, path, len);
#ifdef _WIN32
    for (size_t i = 0; i < len; i++) {
        if (out[i] == '\\') out[i] = '/';
    }
#endif
    free(path);
    return (uint64_t)len;
}

int32_t cal_macos(void) {
#ifdef __APPLE__
    return 1;
#else
    return 0;
#endif
}

int32_t cal_windows(void) {
#ifdef _WIN32
    return 1;
#else
    return 0;
#endif
}

int32_t cal_tty(int32_t fd) {
#ifdef _WIN32
    return _isatty(fd);
#else
    return isatty(fd);
#endif
}

int32_t cal_confirm(void) {
    char line[32];
    if (!cal_tty(0) || !cal_tty(1)) return 0;
    fputs("Apply these changes? [y/N] ", stderr);
    return fgets(line, sizeof line, stdin) && (line[0] == 'y' || line[0] == 'Y');
}

int32_t cal_page(const char *cmd, size_t length, const char *s, size_t n) {
#ifdef _WIN32
    (void)cmd; (void)length; (void)s; (void)n;
    return 0;
#else
    char *p = cal_dup(cmd, length);
    if (!p) return 0;
    FILE *pipe = popen(p, "w");
    free(p);
    if (!pipe) return 0;
    void (*prev)(int) = signal(SIGPIPE, SIG_IGN);
    fwrite(s, 1, n, pipe);
    int rc = pclose(pipe);
    signal(SIGPIPE, prev);
    return rc == 0;
#endif
}

// One connection per CLI operation. Column data never outlives its SQLite statement.
static sqlite3 *db;
static sqlite3_stmt *query;

void cal_close(void) {
    sqlite3_finalize(query);
    query = NULL;
    sqlite3_close(db);
    db = NULL;
}

int32_t cal_open(const char *s, size_t n, int32_t readonly) {
    cal_close();
    if (!n || memchr(s, 0, n)) return 0;
    char *name = cal_dup(s, n);
    if (!name) return 0;
    int flags = readonly ? SQLITE_OPEN_READONLY | SQLITE_OPEN_URI : SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE;
    int rc = sqlite3_open_v2(name, &db, flags, NULL);
    free(name);
    if (rc != SQLITE_OK) { cal_close(); return 0; }
    sqlite3_busy_timeout(db, 100);
#ifdef SQLITE_DBCONFIG_TRUSTED_SCHEMA
    sqlite3_db_config(db, SQLITE_DBCONFIG_TRUSTED_SCHEMA, 0, NULL);
#endif
    return 1;
}

// Return the first column's byte count, or zero at EOF. Scan queries exclude
// empty values so they can distinguish EOF from an empty result.
int32_t cal_next(void) {
    if (!query) return -1;
    int rc = sqlite3_step(query);
    if (rc == SQLITE_ROW) return sqlite3_column_bytes(query, 0);
    return rc == SQLITE_DONE ? 0 : -1;
}

int32_t cal_sql(const char *s, size_t n, const char *a, size_t na, const char *b, size_t nb) {
    if (!db || n > INT32_MAX || na > INT32_MAX || nb > INT32_MAX) return -1;
    const char *prev = query ? sqlite3_sql(query) : NULL;
    if (prev && strlen(prev) == n && !memcmp(s, prev, n)) {
        sqlite3_reset(query);
        sqlite3_clear_bindings(query);
    } else {
        sqlite3_finalize(query);
        query = NULL;
        if (sqlite3_prepare_v2(db, s, (int)n, &query, NULL) != SQLITE_OK || !query) return -1;
    }
    int params = sqlite3_bind_parameter_count(query);
    if (params > 0 && sqlite3_bind_text(query, 1, a, (int)na, SQLITE_TRANSIENT)) return -1;
    if (params > 1 && sqlite3_bind_text(query, 2, b, (int)nb, SQLITE_TRANSIENT)) return -1;
    return cal_next();
}

void cal_copy(char *out, size_t n) {
    if (query && n && n == (size_t)sqlite3_column_bytes(query, 0)) {
        const void *p = sqlite3_column_blob(query, 0);
        if (p) memcpy(out, p, n);
    }
}
