#ifndef D2_AXWALK_H
#define D2_AXWALK_H

#include <ApplicationServices/ApplicationServices.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#define D2_MAX_NODES 40000
#define D2_MAX_DEPTH 60
#define D2_KEY 512
#define D2_ROLE 64

typedef CFDataRef (*d2_token_fn)(AXUIElementRef);

typedef struct {
  AXUIElementRef el;
  CFDataRef token;
  int parent;
  pid_t pid;
  char role[D2_ROLE];
  char key[D2_KEY];
} d2_node;

typedef struct {
  d2_node *nodes;
  int n;
  CFMutableDictionaryRef by_element;
  int dup_seen;
  int dup_role_conflict;
  int windows_not_in_children;
  int read_errors;
  double ms;
} d2_read;

static inline double d2_now_ms(void) {
  struct timespec t;
  clock_gettime(CLOCK_REALTIME, &t);
  return t.tv_sec * 1000.0 + t.tv_nsec / 1e6;
}

static inline double d2_mono_ms(void) {
  struct timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return t.tv_sec * 1000.0 + t.tv_nsec / 1e6;
}

static inline d2_token_fn d2_token_create(void) {
  static int looked = 0;
  static d2_token_fn fn = NULL;
  if (!looked) {
    looked = 1;
    fn = (d2_token_fn)dlsym(RTLD_DEFAULT, "_AXUIElementRemoteTokenCreate");
  }
  return fn;
}

static inline void d2_copy_str(AXUIElementRef e, CFStringRef attr, char *out, size_t cap) {
  out[0] = 0;
  CFTypeRef v = NULL;
  if (AXUIElementCopyAttributeValue(e, attr, &v) != kAXErrorSuccess || !v) return;
  if (CFGetTypeID(v) == CFStringGetTypeID()) {
    CFIndex used = 0;
    CFStringRef s = (CFStringRef)v;
    CFIndex len = CFStringGetLength(s);
    CFStringGetBytes(s, CFRangeMake(0, len), kCFStringEncodingUTF8, '?', false, (UInt8 *)out,
                     (CFIndex)cap - 1, &used);
    out[used] = 0;
    for (CFIndex i = 0; i < used; i++)
      if (out[i] == '\n' || out[i] == '\t' || out[i] == '|') out[i] = ' ';
  } else if (CFGetTypeID(v) == CFNumberGetTypeID()) {
    double d = 0;
    CFNumberGetValue((CFNumberRef)v, kCFNumberDoubleType, &d);
    snprintf(out, cap, "%g", d);
  } else if (CFGetTypeID(v) == CFBooleanGetTypeID()) {
    snprintf(out, cap, "%s", CFBooleanGetValue((CFBooleanRef)v) ? "true" : "false");
  }
  CFRelease(v);
}

static inline void d2_identity(AXUIElementRef e, char *role, char *key) {
  char subrole[D2_ROLE], title[160], desc[120], ident[120];
  d2_copy_str(e, kAXRoleAttribute, role, D2_ROLE);
  d2_copy_str(e, kAXSubroleAttribute, subrole, sizeof subrole);
  d2_copy_str(e, kAXTitleAttribute, title, sizeof title);
  d2_copy_str(e, kAXDescriptionAttribute, desc, sizeof desc);
  d2_copy_str(e, CFSTR("AXIdentifier"), ident, sizeof ident);
  snprintf(key, D2_KEY, "%s|%s|%s|%s|%s", role, subrole, title, desc, ident);
}

static inline void d2_walk(d2_read *r, AXUIElementRef e, int parent, int depth) {
  if (depth > D2_MAX_DEPTH || r->n >= D2_MAX_NODES) return;
  char role[D2_ROLE], key[D2_KEY];
  d2_identity(e, role, key);
  CFNumberRef seen = (CFNumberRef)CFDictionaryGetValue(r->by_element, e);
  if (seen) {
    int idx = 0;
    CFNumberGetValue(seen, kCFNumberIntType, &idx);
    r->dup_seen++;
    if (strcmp(r->nodes[idx].role, role) != 0) r->dup_role_conflict++;
    return;
  }
  int idx = r->n++;
  d2_node *node = &r->nodes[idx];
  node->el = (AXUIElementRef)CFRetain(e);
  node->parent = parent;
  node->pid = 0;
  AXUIElementGetPid(e, &node->pid);
  d2_token_fn tok = d2_token_create();
  node->token = tok ? tok(e) : NULL;
  strcpy(node->role, role);
  strcpy(node->key, key);
  CFNumberRef num = CFNumberCreate(NULL, kCFNumberIntType, &idx);
  CFDictionarySetValue(r->by_element, e, num);
  CFRelease(num);
  CFArrayRef kids = NULL;
  AXError err = AXUIElementCopyAttributeValue(e, kAXChildrenAttribute, (CFTypeRef *)&kids);
  if (err != kAXErrorSuccess && err != kAXErrorNoValue && err != kAXErrorAttributeUnsupported)
    r->read_errors++;
  if (err == kAXErrorSuccess && kids) {
    for (CFIndex i = 0; i < CFArrayGetCount(kids); i++)
      d2_walk(r, (AXUIElementRef)CFArrayGetValueAtIndex(kids, i), idx, depth + 1);
    CFRelease(kids);
  }
}

static inline int d2_prior_enhanced = -1;
static inline int d2_prior_manual = -1;

static inline int d2_read_flag(AXUIElementRef app, CFStringRef attr) {
  CFTypeRef v = NULL;
  int out = 0;
  if (AXUIElementCopyAttributeValue(app, attr, &v) == kAXErrorSuccess && v) {
    if (CFGetTypeID(v) == CFBooleanGetTypeID()) out = CFBooleanGetValue((CFBooleanRef)v) ? 1 : 0;
    CFRelease(v);
  }
  return out;
}

static inline AXUIElementRef d2_app(pid_t pid, int activate) {
  AXUIElementRef system = AXUIElementCreateSystemWide();
  AXUIElementSetMessagingTimeout(system, 2.0f);
  CFRelease(system);
  AXUIElementRef app = AXUIElementCreateApplication(pid);
  AXUIElementSetMessagingTimeout(app, 2.0f);
  if (activate) {
    d2_prior_enhanced = d2_read_flag(app, CFSTR("AXEnhancedUserInterface"));
    d2_prior_manual = d2_read_flag(app, CFSTR("AXManualAccessibility"));
    AXUIElementSetAttributeValue(app, CFSTR("AXEnhancedUserInterface"), kCFBooleanTrue);
    AXUIElementSetAttributeValue(app, CFSTR("AXManualAccessibility"), kCFBooleanTrue);
  }
  return app;
}

static inline void d2_restore(AXUIElementRef app) {
  if (d2_prior_enhanced == 0)
    AXUIElementSetAttributeValue(app, CFSTR("AXEnhancedUserInterface"), kCFBooleanFalse);
  if (d2_prior_manual == 0)
    AXUIElementSetAttributeValue(app, CFSTR("AXManualAccessibility"), kCFBooleanFalse);
}

static inline void d2_read_app(d2_read *r, AXUIElementRef app) {
  memset(r, 0, sizeof *r);
  r->nodes = calloc(D2_MAX_NODES, sizeof(d2_node));
  r->by_element = CFDictionaryCreateMutable(NULL, 0, &kCFTypeDictionaryKeyCallBacks,
                                            &kCFTypeDictionaryValueCallBacks);
  double t0 = d2_mono_ms();
  d2_walk(r, app, -1, 0);
  CFArrayRef wins = NULL;
  if (AXUIElementCopyAttributeValue(app, kAXWindowsAttribute, (CFTypeRef *)&wins) == kAXErrorSuccess &&
      wins) {
    for (CFIndex i = 0; i < CFArrayGetCount(wins); i++) {
      AXUIElementRef w = (AXUIElementRef)CFArrayGetValueAtIndex(wins, i);
      if (!CFDictionaryGetValue(r->by_element, w)) {
        r->windows_not_in_children++;
        d2_walk(r, w, 0, 1);
      }
    }
    CFRelease(wins);
  }
  r->ms = d2_mono_ms() - t0;
}

#endif
