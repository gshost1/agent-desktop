#include "axwalk.h"

static void bag_add(CFMutableBagRef bag, const char *s) {
  CFStringRef str = CFStringCreateWithCString(NULL, s, kCFStringEncodingUTF8);
  if (!str) str = CFStringCreateWithCString(NULL, "?", kCFStringEncodingUTF8);
  CFBagAddValue(bag, str);
  CFRelease(str);
}

static CFIndex bag_count(CFBagRef bag, const char *s) {
  CFStringRef str = CFStringCreateWithCString(NULL, s, kCFStringEncodingUTF8);
  if (!str) return 0;
  CFIndex c = CFBagGetCountOfValue(bag, str);
  CFRelease(str);
  return c;
}

static void stable_path(const d2_read *r, int idx, char *out, size_t cap) {
  const char *parent = r->nodes[idx].parent >= 0 ? r->nodes[r->nodes[idx].parent].key : "root";
  snprintf(out, cap, "%s>%s", parent, r->nodes[idx].key);
}

static void print_top_roles(const char *label, CFBagRef bag) {
  CFIndex n = CFBagGetCount(bag);
  printf("%s_roles:", label);
  if (n == 0) {
    printf(" none\n");
    return;
  }
  const void **vals = malloc(sizeof(void *) * (size_t)n);
  CFBagGetValues(bag, vals);
  CFMutableSetRef printed = CFSetCreateMutable(NULL, 0, &kCFTypeSetCallBacks);
  for (int round = 0; round < 6; round++) {
    CFStringRef best = NULL;
    CFIndex best_count = 0;
    for (CFIndex i = 0; i < n; i++) {
      CFStringRef s = (CFStringRef)vals[i];
      if (CFSetContainsValue(printed, s)) continue;
      CFIndex c = CFBagGetCountOfValue(bag, s);
      if (c > best_count) {
        best = s;
        best_count = c;
      }
    }
    if (!best) break;
    CFSetAddValue(printed, best);
    char buf[D2_ROLE];
    CFStringGetCString(best, buf, sizeof buf, kCFStringEncodingUTF8);
    printf(" %s=%ld", buf[0] ? buf : "(none)", (long)best_count);
  }
  printf("\n");
  CFRelease(printed);
  free(vals);
}

int main(int argc, char **argv) {
  if (argc < 3) {
    fprintf(stderr, "usage: p1_identity <pid> <seconds-between-reads> [noactivate]\n");
    return 2;
  }
  pid_t pid = (pid_t)atoi(argv[1]);
  int gap = atoi(argv[2]);
  int activate = !(argc > 3 && strcmp(argv[3], "noactivate") == 0);
  if (!AXIsProcessTrusted()) {
    fprintf(stderr, "this process is not trusted for Accessibility\n");
    return 3;
  }
  printf("pid=%d token_api=%s activate=%d gap_s=%d\n", pid, d2_token_create() ? "yes" : "no", activate,
         gap);
  AXUIElementRef app = d2_app(pid, activate);
  if (activate) sleep(1);
  d2_read a, b;
  d2_read_app(&a, app);
  sleep((unsigned)gap);
  d2_read_app(&b, app);

  CFMutableDictionaryRef tokens_a = CFDictionaryCreateMutable(NULL, 0, &kCFTypeDictionaryKeyCallBacks,
                                                              &kCFTypeDictionaryValueCallBacks);
  int a_tokens = 0;
  for (int i = 0; i < a.n; i++)
    if (a.nodes[i].token) {
      CFNumberRef num = CFNumberCreate(NULL, kCFNumberIntType, &i);
      CFDictionarySetValue(tokens_a, a.nodes[i].token, num);
      CFRelease(num);
      a_tokens++;
    }

  int *a_matched = calloc((size_t)a.n + 1, sizeof(int));
  int eq_match = 0, tok_match = 0, token_only = 0, element_only = 0, role_changed = 0;
  int b_tokens = 0, cross_pid = 0;
  CFMutableBagRef vanished = CFBagCreateMutable(NULL, 0, &kCFTypeBagCallBacks);
  CFMutableBagRef fresh = CFBagCreateMutable(NULL, 0, &kCFTypeBagCallBacks);
  CFMutableBagRef fresh_roles = CFBagCreateMutable(NULL, 0, &kCFTypeBagCallBacks);
  int *b_new = calloc((size_t)b.n + 1, sizeof(int));
  for (int i = 0; i < b.n; i++) {
    d2_node *nb = &b.nodes[i];
    if (nb->pid != pid) cross_pid++;
    CFNumberRef by_el = (CFNumberRef)CFDictionaryGetValue(a.by_element, nb->el);
    CFNumberRef by_tok = nb->token ? (CFNumberRef)CFDictionaryGetValue(tokens_a, nb->token) : NULL;
    if (nb->token) b_tokens++;
    if (by_el) {
      int idx = 0;
      CFNumberGetValue(by_el, kCFNumberIntType, &idx);
      eq_match++;
      a_matched[idx] = 1;
      if (strcmp(a.nodes[idx].role, nb->role) != 0) role_changed++;
    }
    if (by_tok) tok_match++;
    if (by_tok && !by_el) token_only++;
    if (by_el && nb->token && !by_tok) element_only++;
    if (!by_el) {
      b_new[i] = 1;
      char path[D2_KEY * 2 + 2];
      stable_path(&b, i, path, sizeof path);
      bag_add(fresh, path);
      bag_add(fresh_roles, nb->role);
    }
  }
  CFMutableBagRef vanished_roles = CFBagCreateMutable(NULL, 0, &kCFTypeBagCallBacks);
  int vanished_n = 0;
  for (int i = 0; i < a.n; i++)
    if (!a_matched[i]) {
      vanished_n++;
      char path[D2_KEY * 2 + 2];
      stable_path(&a, i, path, sizeof path);
      bag_add(vanished, path);
      bag_add(vanished_roles, a.nodes[i].role);
    }
  int fresh_n = 0, rebindable = 0, ambiguous = 0, unmatched = 0;
  for (int i = 0; i < b.n; i++) {
    if (!b_new[i]) continue;
    fresh_n++;
    char path[D2_KEY * 2 + 2];
    stable_path(&b, i, path, sizeof path);
    CFIndex in_a = bag_count(vanished, path), in_b = bag_count(fresh, path);
    if (in_a == 1 && in_b == 1)
      rebindable++;
    else if (in_a >= 1)
      ambiguous++;
    else
      unmatched++;
  }
  printf("read_a: elements=%d tokens=%d dup_seen=%d dup_role_conflict=%d windows_not_in_children=%d "
         "read_errors=%d ms=%.1f\n",
         a.n, a_tokens, a.dup_seen, a.dup_role_conflict, a.windows_not_in_children, a.read_errors, a.ms);
  printf("read_b: elements=%d tokens=%d dup_seen=%d dup_role_conflict=%d windows_not_in_children=%d "
         "read_errors=%d ms=%.1f cross_pid=%d\n",
         b.n, b_tokens, b.dup_seen, b.dup_role_conflict, b.windows_not_in_children, b.read_errors, b.ms,
         cross_pid);
  printf("match: cfequal=%d (%.1f%% of b) token=%d token_only=%d element_only=%d role_changed=%d\n",
         eq_match, b.n ? 100.0 * eq_match / b.n : 0, tok_match, token_only, element_only, role_changed);
  printf("churn: vanished=%d new=%d rebindable=%d ambiguous=%d unmatched=%d\n", vanished_n, fresh_n,
         rebindable, ambiguous, unmatched);
  print_top_roles("new", fresh_roles);
  print_top_roles("vanished", vanished_roles);
  return 0;
}
