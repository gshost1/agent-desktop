#include <ApplicationServices/ApplicationServices.h>
#include <dlfcn.h>
#include <libproc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef pid_t (*responsible_fn)(pid_t);

static void report(FILE *out, const char *mode) {
  responsible_fn fn = (responsible_fn)dlsym(RTLD_DEFAULT, "responsibility_get_pid_responsible_for_pid");
  pid_t me = getpid();
  pid_t resp = fn ? fn(me) : -1;
  char name[PROC_PIDPATHINFO_MAXSIZE] = "";
  if (resp > 0) proc_pidpath(resp, name, sizeof name);
  fprintf(out, "mode=%s pid=%d ppid=%d sid=%d ax_trusted=%d screen_capture=%d responsible_pid=%d responsible=%s\n",
          mode, me, getppid(), getsid(0), AXIsProcessTrusted() ? 1 : 0,
          CGPreflightScreenCaptureAccess() ? 1 : 0, resp, name[0] ? name : "(unknown)");
  fflush(out);
}

int main(int argc, char **argv) {
  if (argc >= 3 && strcmp(argv[1], "daemon") == 0) {
    pid_t first = fork();
    if (first < 0) return 1;
    if (first > 0) return 0;
    setsid();
    pid_t second = fork();
    if (second < 0) return 1;
    if (second > 0) _exit(0);
    sleep(1);
    FILE *out = fopen(argv[2], "w");
    if (!out) return 1;
    report(out, "daemon");
    fclose(out);
    return 0;
  }
  report(stdout, "direct");
  return 0;
}
