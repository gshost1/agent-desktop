#!/usr/bin/env python3
"""Held-out native run with a local model: one task, one local arm, one command per model reply.

python3 -I run_local.py --arm ad16|deskref2 --task <id> --step-url http://127.0.0.1:<port>/step [--runs N]

The model is served elsewhere (agent-data-gen's serve_ouro.py on the Mac, or local/step_stub.py for a dry run).
Its /step endpoint renders the prompt exactly as the model was trained and parses the reply:
  POST {"tool", "goal", "history": [{"command", "output", "exit_code"}]}
  ->   {"reply", "command" | null, "answer" | null, "prompt_tokens", "completion_tokens", "truncated_view"}
This runner owns everything else, as run_native.py does for `claude -p`: the task's setup and cleanup, the front
holder, the forbidden-command audit, the time cap and the verifier. The model always writes `agent-desktop`; the
runner maps that word to the arm's binary, runs the command without a shell, and appends its output to the history.
Every tool output is saved under the run folder as views/<step>.txt for scripts/measure-2.0.sh --views.
The caller holds the desktop lock, as for run_native.py.
"""
import argparse
import http.client
import json
import os
import shlex
import signal
import subprocess
import sys
import time
import urllib.error
import urllib.request
import uuid
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent))
import common  # noqa: E402
import run_audit  # noqa: E402
import run_guard  # noqa: E402
import run_native as rn  # noqa: E402

sys.path.insert(0, str(common.BENCH))
import driver  # noqa: E402

th = rn.th

LOCAL_ARMS = {"ad16": "agent-desktop", "deskref2": "deskref"}
"""Arm -> the program the model's `agent-desktop` word becomes."""
LOCAL_HOME_VAR = {"agent-desktop": "AGENT_DESKTOP_HOME", "deskref": "DESKREF_HOME"}
SHELL_TOKENS = {"|", "||", "&", "&&", ";", ";;", ">", ">>", "<", "<<", "<<<", ">&", "<&", "&>", "|&"}
STEP_TIMEOUT_S = 300
TOOL_TIMEOUT_S = 60
MAX_STEPS = 40


def model_step(url, payload, timeout=STEP_TIMEOUT_S):
    req = urllib.request.Request(url, data=json.dumps(payload).encode(), headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return json.loads(resp.read())


def tool_argv(command, program):
    """The argv for a model command, or (None, why) when the runner refuses to run it."""
    try:
        lexer = shlex.shlex(command, posix=True, punctuation_chars=";&|<>")
        lexer.whitespace_split = True
        lexer.commenters = ""
        words = list(lexer)
    except ValueError as exc:
        return None, f"unparsable command: {exc}"
    if not words or words[0] != "agent-desktop":
        return None, "a command must start with agent-desktop"
    if any(w in SHELL_TOKENS or set(w) <= set(";&|<>") or w.startswith(("$(", "`")) for w in words[1:]):
        return None, "shell syntax is not run: one tool command per reply"
    return [program, *words[1:]], None


def run_tool(argv, env, cwd, timeout=TOOL_TIMEOUT_S):
    """Run one tool call in its own process group; a timeout kills the whole group, not only the wrapper."""
    t0 = time.time()
    proc = subprocess.Popen(argv, env=env, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            stdin=subprocess.DEVNULL, start_new_session=True)
    try:
        out, _ = proc.communicate(timeout=timeout)
        return proc.returncode, out.decode("utf-8", errors="replace"), time.time() - t0
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
        proc.communicate()
        return 124, f"bench: the command did not finish in {timeout:.0f} s", time.time() - t0


def drive(a, task, env, cwd, rdir, deadline):
    """The observe-act loop. Returns the summary fields the row needs."""
    program = LOCAL_ARMS[a.arm]
    audit = run_audit.RunAudit(a.arm, th.FORBIDDEN, bool(getattr(task, "allows_foreground", False)))
    history, steps, forbidden = [], [], []
    views = rdir / "views"
    views.mkdir()
    answer, stop = "", "max_steps"
    prompt_tokens = completion_tokens = truncated = 0
    view_tokens = []
    for n in range(MAX_STEPS):
        if time.time() >= deadline:
            stop = "cap"
            break
        t0 = time.time()
        try:
            reply = model_step(a.step_url, {"tool": "agent-desktop", "goal": common.TASK_PREFIX + task.prompt(),
                                            "history": history}, timeout=max(0.1, deadline - time.time()))
            if not isinstance(reply, dict):
                raise ValueError("the /step reply is not a JSON object")
        except (urllib.error.URLError, OSError, ValueError, http.client.HTTPException) as exc:
            stop = "cap" if time.time() >= deadline else f"model_error {type(exc).__name__}: {exc}"[:200]
            break
        model_s = time.time() - t0
        if time.time() >= deadline:
            stop = "cap"
            break
        prompt_tokens += int(reply.get("prompt_tokens") or 0)
        completion_tokens += int(reply.get("completion_tokens") or 0)
        truncated += 1 if reply.get("truncated_view") else 0
        if reply.get("view_tokens") is not None:
            view_tokens.append(int(reply["view_tokens"]))
        step = {"n": n, "reply": reply.get("reply", ""), "model_s": round(model_s, 3),
                "prompt_tokens": reply.get("prompt_tokens"), "view_tokens": reply.get("view_tokens"),
                "system_prompt_id": reply.get("system_prompt_id"), "truncated_view": bool(reply.get("truncated_view"))}
        steps.append(step)
        if reply.get("answer") is not None:
            answer, stop = str(reply["answer"]), "answer"
            break
        command = reply.get("command")
        if not command:
            stop = "unparseable_reply"
            break
        finding = audit.check(command)
        if finding:
            forbidden.append(finding)
        argv, refused = tool_argv(command, program)
        if refused:
            rc, output, tool_s = 2, f"bench: {refused}", 0.0
        else:
            rc, output, tool_s = run_tool(argv, env, cwd, timeout=max(1.0, min(TOOL_TIMEOUT_S, deadline - time.time())))
        (views / f"{n:03d}.txt").write_text(output)
        step.update({"command": command, "exit_code": rc, "tool_s": round(tool_s, 3), "output_bytes": len(output)})
        history.append({"command": command, "output": output, "exit_code": rc})
    return {"answer": answer, "stop": stop, "steps": steps, "calls": len(history), "forbidden": forbidden,
            "prompt_tokens": prompt_tokens, "completion_tokens": completion_tokens, "truncated_views": truncated,
            "view_tokens": view_tokens}


def attempt(a, run_id, rdir):
    task = th.NATIVE_TASKS[a.task](run_id.replace("-", ""), str(common.VERIFY_AD))
    task.round = a.round
    allow_fg = bool(getattr(task, "allows_foreground", False))
    rn.reset_heldout_desktop()
    time.sleep(1.5)
    task.setup()
    cwd = rn.work_dir(rdir, run_id)
    tool_home = rn.make_tool_home(run_id)
    home = rdir / "tool-state"
    home.mkdir(mode=0o700)
    (rdir / "arm-home").mkdir()
    program = LOCAL_ARMS[a.arm]
    env = dict(os.environ)
    env.update({"PATH": f"{common.arm_bin_dir(a.arm)}:{env['PATH']}", "AD_LOG": str(rdir / "ad.log"),
                LOCAL_HOME_VAR[program]: str(home), "HO_ARM_HOME": str(rdir / "arm-home"), "HO_CAPTURE": "off",
                "HO_TOOL_HOME": str(tool_home)})
    for var in ("AGENT_DESKTOP_SESSION", "DESKREF_SESSION"):
        env.pop(var, None)
    fault = run_guard.hold_front()
    if fault:
        return record_infra_fault(a, task, run_id, rdir, fault)
    watch = run_guard.FrontWatch(rn.bench_apps())
    if watch.start() != "holder":
        watch.stop()
        return record_infra_fault(a, task, run_id, rdir, "a task app took the front back before the model started")
    t0 = time.time()
    try:
        result = drive(a, task, env, cwd, rdir, t0 + th.NATIVE_CAP_S)
    finally:
        front = watch.stop()
        wall = time.time() - t0
        resident = stop_resident(program, env, cwd)
        crashed = [f"{app} during the run" for app in rn.crashed_apps()]
        cleanup_failed = []
        try:
            task.cleanup()
        except Exception as exc:
            cleanup_failed.append(f"{type(exc).__name__}: {exc}"[:200])
            print(f"{run_id} cleanup failed: {exc}", flush=True)
        crashed += [f"{app} during cleanup" for app in rn.crashed_apps() if f"{app} during the run" not in crashed]
        rn.desktop.dismiss_crash_dialogs(rn.DESKTOP, rn.bench_apps())
    try:
        ok, why = task.verify(result["answer"])
    except Exception as exc:
        ok, why = False, f"verify error {exc}"
    forbidden = list(result["forbidden"])
    fronted = run_guard.foreground_violation(front, allow_fg)
    forbidden += [fronted] if fronted else []
    if forbidden:
        ok, why = False, f"forbidden command {forbidden[0]}; {why}"
    if result["stop"] == "cap":
        ok, why = False, f"timed out at the {th.NATIVE_CAP_S} s cap; {why}"
    (rdir / "steps.json").write_text(json.dumps(result["steps"], indent=1))
    row = {"suite": "native-local", "arm": a.arm, "arm_version": common.ARM_VERSIONS[a.arm], "run_id": run_id,
           "task": a.task, "round": a.round, "model": a.model, "success": ok, "verify": why, "wall_s": round(wall, 3),
           "calls": result["calls"], "stop": result["stop"], "prompt_tokens": result["prompt_tokens"],
           "completion_tokens": result["completion_tokens"], "truncated_views": result["truncated_views"],
           "view_tokens_max": max(result["view_tokens"], default=None), "resident_stop": resident,
           "violations": forbidden[:5], "cap_s": th.NATIVE_CAP_S, "timed_out": result["stop"] == "cap",
           "views": str(rdir / "views"), "cleanup_failed": cleanup_failed, "host": a.host, "slot": a.slot,
           "experiment": a.experiment, "valid": not crashed and not result["stop"].startswith("model_error"), **front}
    if crashed:
        row["invalid_reason"] = "infrastructure: crash-report dialog for " + ", ".join(crashed)
    elif result["stop"].startswith("model_error"):
        row["invalid_reason"] = f"infrastructure: {result['stop']}"
    (rdir / "summary.json").write_text(json.dumps(row, indent=1))
    with open(rn.RUNS / "results-native-local.jsonl", "a") as fh:
        fh.write(json.dumps(row) + "\n")
    print(f"{run_id} {a.arm:8} {a.task} ok={ok!s:5} wall={wall:6.1f}s calls={result['calls']} "
          f"stop={result['stop']} truncated={result['truncated_views']} | {why}", flush=True)
    return row


def stop_resident(program, env, cwd):
    """deskref 2.0 keeps a resident process per state root; stop this run's so its AXObservers do not outlive the
    run (`deskref --stop-resident`, which waits for the exit). 1.6 has none. Returns what the tool printed."""
    if program != "deskref":
        return None
    rc, output, _ = run_tool([program, "--stop-resident"], env, cwd, timeout=10)
    return f"exit {rc}: {output.strip()[:160]}"


def record_infra_fault(a, task, run_id, rdir, fault):
    """An arm that cannot start is the harness's fault: no model call, an invalid row in this suite's results."""
    try:
        task.cleanup()
    except Exception as exc:
        print(f"{run_id} cleanup failed: {exc}", flush=True)
    row = {"suite": "native-local", "arm": a.arm, "arm_version": common.ARM_VERSIONS[a.arm], "run_id": run_id,
           "task": a.task, "round": a.round, "model": a.model, "success": False, "verify": f"not run: {fault}",
           "host": a.host, "valid": False, "not_run": True, "slot": a.slot, "experiment": a.experiment,
           "invalid_reason": f"infrastructure: {fault}"}
    (rdir / "summary.json").write_text(json.dumps(row, indent=1))
    with open(rn.RUNS / "results-native-local.jsonl", "a") as fh:
        fh.write(json.dumps(row) + "\n")
    print(f"{run_id} {a.arm:8} {a.task} not run | INVALID infrastructure: {fault}", flush=True)
    return row


def run_once(a):
    run_id = time.strftime("%m%d%H%M%S") + "-" + uuid.uuid4().hex[:4]
    rdir = rn.RUNS / "native-local" / run_id
    rdir.mkdir(parents=True)
    cell = {"run_id": run_id, "arm": a.arm, "task": a.task, "round": a.round, "slot": a.slot,
            "experiment": a.experiment, "suite": "native-local"}
    rn.ledger(dict(cell, state="started"))
    try:
        row = attempt(a, run_id, rdir)
    except BaseException as exc:
        rn.ledger(dict(cell, state="harness_error", error=f"{type(exc).__name__}: {exc}"[:300]))
        raise
    state = "infra_fault" if row.get("not_run") else "timed_out" if row.get("timed_out") else "finished"
    rn.ledger(dict(cell, state=state, success=row.get("success")))
    return row


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--arm", required=True, choices=sorted(LOCAL_ARMS))
    ap.add_argument("--task", required=True, choices=sorted(th.NATIVE_TASKS))
    ap.add_argument("--step-url", required=True)
    ap.add_argument("--model", default="ouro-2.6b-sharedkv-v3-4bit")
    ap.add_argument("--runs", type=int, default=1)
    ap.add_argument("--round", type=int, default=0)
    ap.add_argument("--host", default="air")
    ap.add_argument("--slot", type=int, default=None)
    ap.add_argument("--experiment", default=None)
    a = ap.parse_args()
    if not driver.holds_lock():
        sys.exit(f"take the bench lock first: {driver.LOCK}")
    rn.RUNS.mkdir(parents=True, exist_ok=True)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    for _ in range(a.runs):
        row = run_once(a)
        if row.get("cleanup_failed"):
            print("cleanup failed: the next run's starting state is unknown, stopping", flush=True)
            sys.exit(rn.CLEANUP_FAILED)


if __name__ == "__main__":
    main()
