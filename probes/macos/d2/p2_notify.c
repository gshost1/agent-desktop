#include "axwalk.h"
#include <spawn.h>

extern char **environ;

static const char *NAMES[] = {
    "AXFocusedUIElementChanged", "AXFocusedWindowChanged", "AXMainWindowChanged", "AXValueChanged",
    "AXUIElementDestroyed", "AXCreated", "AXTitleChanged", "AXSelectedChildrenChanged",
    "AXSelectedTextChanged", "AXRowCountChanged", "AXSelectedRowsChanged", "AXSelectedColumnsChanged",
    "AXSelectedCellsChanged", "AXLayoutChanged", "AXWindowCreated", "AXWindowMiniaturized",
    "AXWindowDeminiaturized", "AXWindowMoved", "AXWindowResized", "AXSheetCreated", "AXDrawerCreated",
    "AXMenuOpened", "AXMenuClosed", "AXMenuItemSelected", "AXResized", "AXMoved",
    "AXElementBusyChanged", "AXRowExpanded", "AXRowCollapsed", "AXUnitsChanged", "AXHelpTagCreated",
    "AXAnnouncementRequested", "AXApplicationActivated", "AXApplicationDeactivated",
    "AXApplicationHidden", "AXApplicationShown", "AXChildrenChanged", "AXLiveRegionChanged",
    "AXLiveRegionCreated", "AXLoadComplete", "AXLayoutComplete", "AXExpandedChanged",
    "AXInvalidStatusChanged", "AXFocusedTabChanged", "AXSelectedChildrenMoved"};
#define NAME_COUNT (sizeof NAMES / sizeof NAMES[0])

static AXUIElementRef g_app;
static double g_start;
static unsigned g_last_hash;
static int g_have_hash;
static double g_max_walk_ms;
static int g_counts[NAME_COUNT];
static int g_total;
static const char *g_action;

static unsigned fnv(unsigned h, const char *s) {
  for (; *s; s++) h = (h ^ (unsigned char)*s) * 16777619u;
  return (h ^ '|') * 16777619u;
}

static void hash_walk(AXUIElementRef e, int depth, unsigned *h, int *n) {
  if (depth > D2_MAX_DEPTH || *n > 20000) return;
  char role[D2_ROLE], title[160], value[160], desc[120];
  d2_copy_str(e, kAXRoleAttribute, role, sizeof role);
  d2_copy_str(e, kAXTitleAttribute, title, sizeof title);
  d2_copy_str(e, kAXValueAttribute, value, sizeof value);
  d2_copy_str(e, kAXDescriptionAttribute, desc, sizeof desc);
  *h = fnv(fnv(fnv(fnv(*h, role), title), value), desc);
  (*n)++;
  CFArrayRef kids = NULL;
  if (AXUIElementCopyAttributeValue(e, kAXChildrenAttribute, (CFTypeRef *)&kids) == kAXErrorSuccess &&
      kids) {
    char count[16];
    snprintf(count, sizeof count, "%ld", (long)CFArrayGetCount(kids));
    *h = fnv(*h, count);
    for (CFIndex i = 0; i < CFArrayGetCount(kids); i++)
      hash_walk((AXUIElementRef)CFArrayGetValueAtIndex(kids, i), depth + 1, h, n);
    CFRelease(kids);
  }
}

static void model_tick(CFRunLoopTimerRef timer, void *info) {
  (void)timer;
  (void)info;
  AXUIElementRef win = NULL;
  double t0 = d2_mono_ms();
  unsigned h = 2166136261u;
  int n = 0;
  if (AXUIElementCopyAttributeValue(g_app, kAXFocusedWindowAttribute, (CFTypeRef *)&win) ==
          kAXErrorSuccess &&
      win) {
    hash_walk(win, 0, &h, &n);
    CFRelease(win);
  }
  double walk = d2_mono_ms() - t0;
  if (walk > g_max_walk_ms) g_max_walk_ms = walk;
  if (!g_have_hash || h != g_last_hash) {
    printf("%.0f M hash=%08x nodes=%d walk_ms=%.1f\n", d2_now_ms() - g_start, h, n, walk);
    fflush(stdout);
    g_last_hash = h;
    g_have_hash = 1;
  }
}

static void action_tick(CFRunLoopTimerRef timer, void *info) {
  (void)timer;
  (void)info;
  if (!g_action || strcmp(g_action, "-") == 0) return;
  pid_t child;
  char *args[] = {"/bin/sh", "-c", (char *)g_action, NULL};
  double t = d2_now_ms() - g_start;
  int rc = posix_spawn(&child, "/bin/sh", NULL, NULL, args, environ);
  printf("%.0f A spawn rc=%d cmd=%s\n", t, rc, g_action);
  fflush(stdout);
}

static void stop_tick(CFRunLoopTimerRef timer, void *info) {
  (void)timer;
  (void)info;
  CFRunLoopStop(CFRunLoopGetCurrent());
}

static void on_note(AXObserverRef obs, AXUIElementRef e, CFStringRef name, CFDictionaryRef info,
                    void *ctx) {
  (void)obs;
  (void)ctx;
  char n[64], role[D2_ROLE], title[96];
  CFStringGetCString(name, n, sizeof n, kCFStringEncodingUTF8);
  d2_copy_str(e, kAXRoleAttribute, role, sizeof role);
  d2_copy_str(e, kAXTitleAttribute, title, sizeof title);
  pid_t pid = 0;
  AXUIElementGetPid(e, &pid);
  for (size_t i = 0; i < NAME_COUNT; i++)
    if (strcmp(NAMES[i], n) == 0) g_counts[i]++;
  g_total++;
  printf("%.0f N %s pid=%d role=%s title=%s info_keys=%ld\n", d2_now_ms() - g_start, n, pid, role, title,
         info ? (long)CFDictionaryGetCount(info) : 0L);
  fflush(stdout);
}

static void subscribe(pid_t pid) {
  AXObserverRef obs = NULL;
  if (AXObserverCreateWithInfoCallback(pid, on_note, &obs) != kAXErrorSuccess) {
    printf("observer pid=%d create failed\n", pid);
    return;
  }
  AXUIElementRef app = AXUIElementCreateApplication(pid);
  printf("subscribe pid=%d:", pid);
  for (size_t i = 0; i < NAME_COUNT; i++) {
    CFStringRef s = CFStringCreateWithCString(NULL, NAMES[i], kCFStringEncodingUTF8);
    AXError err = AXObserverAddNotification(obs, app, s, NULL);
    printf(" %s=%d", NAMES[i], (int)err);
    CFRelease(s);
  }
  printf("\n");
  CFRunLoopAddSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(obs), kCFRunLoopDefaultMode);
}

static void add_timer(double after_s, double every_s, CFRunLoopTimerCallBack cb) {
  CFRunLoopTimerRef t =
      CFRunLoopTimerCreate(NULL, CFAbsoluteTimeGetCurrent() + after_s, every_s, 0, 0, cb, NULL);
  CFRunLoopAddTimer(CFRunLoopGetCurrent(), t, kCFRunLoopDefaultMode);
}

int main(int argc, char **argv) {
  if (argc < 6) {
    fprintf(stderr,
            "usage: p2_notify <seconds> <action-delay-ms> <model-interval-ms> <action-cmd|-> <pid> "
            "[extra-pid...]\n");
    return 2;
  }
  if (!AXIsProcessTrusted()) {
    fprintf(stderr, "this process is not trusted for Accessibility\n");
    return 3;
  }
  double seconds = atof(argv[1]);
  double delay = atof(argv[2]) / 1000.0;
  double interval = atof(argv[3]) / 1000.0;
  g_action = argv[4];
  pid_t pid = (pid_t)atoi(argv[5]);
  g_app = d2_app(pid, 0);
  g_start = d2_now_ms();
  printf("start epoch_ms=%.0f pid=%d\n", g_start, pid);
  for (int i = 5; i < argc; i++) subscribe((pid_t)atoi(argv[i]));
  add_timer(0.0, interval, model_tick);
  add_timer(delay, 0, action_tick);
  add_timer(seconds, 0, stop_tick);
  CFRunLoopRun();
  printf("summary total=%d max_walk_ms=%.1f", g_total, g_max_walk_ms);
  for (size_t i = 0; i < NAME_COUNT; i++)
    if (g_counts[i]) printf(" %s=%d", NAMES[i], g_counts[i]);
  printf("\n");
  return 0;
}
