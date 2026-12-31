// POSIX time, terminal and SQLite bindings. All byte slices are borrowed for one call.
#define _GNU_SOURCE
#include <sqlite3.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <signal.h>

int64_t cal_now(void) { return (int64_t)time(NULL) * 1000; }
int64_t cal_parse(const char *s, size_t n) {
    char buf[128];
    if (!n || n >= sizeof buf) return 0;
    memcpy(buf,s,n); buf[n]=0;
    struct tm t={0};
    if (n==10 && strptime(buf,"%Y-%m-%d",&t)==buf+n) {
        t.tm_isdst=-1;
        return (int64_t)mktime(&t)*1000;
    }
    char *p=strptime(buf,"%A, %b %d, %Y, %I:%M %p (UTC",&t);
    if (!p) return 0;
    int h=0,m=0;
    if (*p=='+' || *p=='-') {
        if (sscanf(p+1,"%2d:%2d",&h,&m)<1 || h>23 || m>59) return 0;
        if (*p=='-') { h=-h; m=-m; }
    }
    return ((int64_t)timegm(&t)-h*3600-m*60)*1000;
}
uint64_t cal_date(int64_t ms, int32_t utc, char *out, size_t cap) {
    time_t sec=ms/1000;
    struct tm t;
    if (!(utc ? gmtime_r(&sec,&t) : localtime_r(&sec,&t))) return 0;
    return strftime(out,cap,utc?"%Y-%m-%dT%H:%M:%S":"%Y-%m-%d %H:%M:%S",&t);
}
uint64_t cal_real(const char *s,size_t n,char *out,size_t cap) {
    char *name=strndup(s,n);
    if (!name) return 0;
    char *path=realpath(name,NULL);
    free(name);
    if (!path) return 0;
    size_t len=strlen(path);
    if (len>cap) len=0;
    memcpy(out,path,len); free(path); return len;
}
int32_t cal_macos(void) {
#ifdef __APPLE__
    return 1;
#else
    return 0;
#endif
}
int32_t cal_tty(int32_t fd) { return isatty(fd); }
int32_t cal_confirm(void) {
    char line[32];
    if (!isatty(0) || !isatty(1)) return 0;
    fputs("Apply these changes? [y/N] ",stderr);
    return fgets(line,sizeof line,stdin) && (line[0]=='y' || line[0]=='Y');
}
int32_t cal_page(const char *cmd,size_t length,const char *s,size_t n) {
    char *p=strndup(cmd,length);
    if (!p) return 0;
    FILE *pipe=popen(p,"w"); free(p);
    if (!pipe) return 0;
    void (*prev)(int)=signal(SIGPIPE,SIG_IGN);
    fwrite(s,1,n,pipe);
    int rc=pclose(pipe);
    signal(SIGPIPE,prev);
    return rc==0;
}

// One connection per CLI operation. Column data never outlives its SQLite statement.
static sqlite3 *db;
static sqlite3_stmt *query;
void cal_close(void) {
    sqlite3_finalize(query); query=NULL;
    sqlite3_close(db); db=NULL;
}
int32_t cal_open(const char *s,size_t n,int32_t readonly) {
    cal_close();
    if (!n || memchr(s,0,n)) return 0;
    char *name=strndup(s,n);
    if (!name) return 0;
    int flags=readonly ? SQLITE_OPEN_READONLY|SQLITE_OPEN_URI : SQLITE_OPEN_READWRITE|SQLITE_OPEN_CREATE;
    int rc=sqlite3_open_v2(name,&db,flags,NULL); free(name);
    if (rc!=SQLITE_OK) { cal_close(); return 0; }
    sqlite3_busy_timeout(db,100);
    sqlite3_db_config(db,SQLITE_DBCONFIG_TRUSTED_SCHEMA,0,NULL);
    return 1;
}
// Return the first column's byte count, or zero at EOF. Scan queries exclude
// empty values so they can distinguish EOF from an empty result.
int32_t cal_next(void) {
    if (!query) return -1;
    int rc=sqlite3_step(query);
    if (rc==SQLITE_ROW) return sqlite3_column_bytes(query,0);
    return rc==SQLITE_DONE ? 0 : -1;
}
int32_t cal_sql(const char *s,size_t n,const char *a,size_t na,const char *b,size_t nb) {
    if (!db || n>INT32_MAX || na>INT32_MAX || nb>INT32_MAX) return -1;
    const char *prev=query ? sqlite3_sql(query) : NULL;
    if (prev && strlen(prev)==n && !memcmp(s,prev,n)) {
        sqlite3_reset(query);
        sqlite3_clear_bindings(query);
    } else {
        sqlite3_finalize(query); query=NULL;
        if (sqlite3_prepare_v2(db,s,(int)n,&query,NULL)!=SQLITE_OK || !query) return -1;
    }
    int params=sqlite3_bind_parameter_count(query);
    if (params>0 && sqlite3_bind_text(query,1,a,(int)na,SQLITE_TRANSIENT)) return -1;
    if (params>1 && sqlite3_bind_text(query,2,b,(int)nb,SQLITE_TRANSIENT)) return -1;
    return cal_next();
}
void cal_copy(char *out,size_t n) {
    if (query && n && n==(size_t)sqlite3_column_bytes(query,0)) {
        const void *p=sqlite3_column_blob(query,0);
        if (p) memcpy(out,p,n);
    }
}
