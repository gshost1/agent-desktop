#include "axwalk.h"

int main(int argc, char **argv) {
  if (argc < 2) {
    fprintf(stderr, "usage: p4_pids <pid>\n");
    return 2;
  }
  if (!AXIsProcessTrusted()) {
    fprintf(stderr, "this process is not trusted for Accessibility\n");
    return 3;
  }
  pid_t pid = (pid_t)atoi(argv[1]);
  AXUIElementRef app = d2_app(pid, 0);
  d2_read r;
  d2_read_app(&r, app);
  pid_t seen[64];
  int counts[64], kinds = 0, boundaries = 0;
  for (int i = 0; i < r.n; i++) {
    int k = 0;
    while (k < kinds && seen[k] != r.nodes[i].pid) k++;
    if (k == kinds && kinds < 64) {
      seen[kinds] = r.nodes[i].pid;
      counts[kinds++] = 0;
    }
    if (k < 64) counts[k]++;
    int p = r.nodes[i].parent;
    if (p >= 0 && r.nodes[p].pid != r.nodes[i].pid) {
      boundaries++;
      if (boundaries <= 10)
        printf("boundary parent pid=%d role=%s -> child pid=%d key=%s\n", r.nodes[p].pid, r.nodes[p].role,
               r.nodes[i].pid, r.nodes[i].key);
    }
  }
  printf("elements=%d ms=%.1f boundaries=%d pids:", r.n, r.ms, boundaries);
  for (int k = 0; k < kinds; k++) printf(" %d=%d", seen[k], counts[k]);
  printf("\n");
  return 0;
}
