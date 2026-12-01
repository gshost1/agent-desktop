#include "axwalk.h"

typedef struct {
  const char *name;
  CGKeyCode code;
} keymap;

static const keymap KEYS[] = {
    {"a", 0},     {"s", 1},     {"d", 2},      {"f", 3},       {"h", 4},     {"g", 5},    {"z", 6},
    {"x", 7},     {"c", 8},     {"v", 9},      {"b", 11},      {"q", 12},    {"w", 13},   {"e", 14},
    {"r", 15},    {"y", 16},    {"t", 17},     {"1", 18},      {"2", 19},    {"3", 20},   {"4", 21},
    {"6", 22},    {"5", 23},    {"=", 24},     {"9", 25},      {"7", 26},    {"-", 27},   {"8", 28},
    {"0", 29},    {"o", 31},    {"u", 32},     {"i", 34},      {"p", 35},    {"return", 36},
    {"l", 37},    {"j", 38},    {"k", 40},     {",", 43},      {"n", 45},    {"m", 46},   {".", 47},
    {"tab", 48},  {"space", 49}, {"delete", 51}, {"esc", 53},  {"left", 123}, {"right", 124},
    {"down", 125}, {"up", 126}};

static void post_key(CGKeyCode code, CGEventFlags flags, const UniChar *text, UniCharCount len) {
  for (int down = 1; down >= 0; down--) {
    CGEventRef ev = CGEventCreateKeyboardEvent(NULL, code, down ? true : false);
    if (!ev) return;
    CGEventSetFlags(ev, flags);
    if (text) CGEventKeyboardSetUnicodeString(ev, len, text);
    CGEventPost(kCGHIDEventTap, ev);
    CFRelease(ev);
    usleep(8000);
  }
}

static int combo(const char *spec) {
  char buf[64];
  snprintf(buf, sizeof buf, "%s", spec);
  CGEventFlags flags = 0;
  const char *key = NULL;
  for (char *part = strtok(buf, "+"); part; part = strtok(NULL, "+")) {
    if (strcmp(part, "cmd") == 0)
      flags |= kCGEventFlagMaskCommand;
    else if (strcmp(part, "shift") == 0)
      flags |= kCGEventFlagMaskShift;
    else if (strcmp(part, "alt") == 0)
      flags |= kCGEventFlagMaskAlternate;
    else if (strcmp(part, "ctrl") == 0)
      flags |= kCGEventFlagMaskControl;
    else
      key = part;
  }
  if (!key) return 2;
  for (size_t i = 0; i < sizeof KEYS / sizeof KEYS[0]; i++)
    if (strcmp(KEYS[i].name, key) == 0) {
      post_key(KEYS[i].code, flags, NULL, 0);
      return 0;
    }
  fprintf(stderr, "unknown key %s\n", key);
  return 2;
}

static int type_text(const char *text) {
  CFStringRef s = CFStringCreateWithCString(NULL, text, kCFStringEncodingUTF8);
  if (!s) return 2;
  for (CFIndex i = 0; i < CFStringGetLength(s); i++) {
    UniChar c = CFStringGetCharacterAtIndex(s, i);
    post_key(0, 0, &c, 1);
  }
  CFRelease(s);
  return 0;
}

static int press_menu(pid_t pid, const char *title) {
  AXUIElementRef app = d2_app(pid, 0);
  AXUIElementRef bar = NULL;
  if (AXUIElementCopyAttributeValue(app, kAXMenuBarAttribute, (CFTypeRef *)&bar) != kAXErrorSuccess || !bar)
    return 3;
  CFArrayRef items = NULL;
  int rc = 4;
  if (AXUIElementCopyAttributeValue(bar, kAXChildrenAttribute, (CFTypeRef *)&items) == kAXErrorSuccess &&
      items) {
    for (CFIndex i = 0; i < CFArrayGetCount(items); i++) {
      AXUIElementRef item = (AXUIElementRef)CFArrayGetValueAtIndex(items, i);
      char t[128];
      d2_copy_str(item, kAXTitleAttribute, t, sizeof t);
      if (strcmp(t, title) == 0) {
        AXUIElementSetMessagingTimeout(item, 0.5f);
        rc = AXUIElementPerformAction(item, kAXPressAction) == kAXErrorSuccess ? 0 : 5;
        break;
      }
    }
    CFRelease(items);
  }
  CFRelease(bar);
  return rc;
}

int main(int argc, char **argv) {
  if (argc >= 3 && strcmp(argv[1], "combo") == 0) return combo(argv[2]);
  if (argc >= 3 && strcmp(argv[1], "type") == 0) return type_text(argv[2]);
  if (argc >= 4 && strcmp(argv[1], "menu") == 0) return press_menu((pid_t)atoi(argv[2]), argv[3]);
  fprintf(stderr, "usage: keys combo cmd+n | keys type TEXT | keys menu PID TITLE\n");
  return 2;
}
