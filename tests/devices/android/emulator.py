# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional permissions: LICENSE-EXCEPTIONS.md
"""Checks the test app on a running emulator: start, TalkBack labels, typing, the inspection socket.

Usage: python3 emulator.py <debug.apk> <release.apk> <folder for screenshots or ->
"""

import json
import re
import socket
import subprocess
import sys
import time

PACKAGE = "alkanet.devices"
ACTIVITY = PACKAGE + "/dev.rune.RuneActivity"
PEOPLE = ["Ben", "Chidi", "Dana", "Omar"]
COMPOSER = "Message"
TYPED = "Alkanet"
INSPECT = ["--es", "dev.rune.INSPECT_SOCKET", "localabstract:rune-inspect"]
PORT = 9222


def adb(*args, check=True):
    done = subprocess.run(["adb", *args], capture_output=True, check=False)
    if check and done.returncode != 0:
        sys.exit(f"adb {' '.join(args)} failed: {done.stderr.decode(errors='replace')}")
    return done.stdout


def within(patience, condition):
    """Asks again until the condition holds: its answer, or None when the time is up."""
    deadline = time.monotonic() + patience
    while time.monotonic() < deadline:
        found = condition()
        if found:
            return found
        time.sleep(0.5)
    return None


def wait_for(what, condition, patience=60):
    """Asks again until the condition holds, then returns its answer."""
    return within(patience, condition) or sys.exit(f"gave up waiting: {what}")


def dump():
    adb("shell", "uiautomator", "dump", "/sdcard/ui.xml", check=False)
    return adb("shell", "cat", "/sdcard/ui.xml", check=False).decode(errors="replace")


def nodes(tree):
    return re.findall(r"<node [^>]*>", tree)


def attribute(node, name):
    found = re.search(name + r'="([^"]*)"', node)
    return found.group(1) if found else ""


def labelled(tree, label):
    """The middle of the first element whose TalkBack label contains `label`."""
    for node in nodes(tree):
        if label in attribute(node, "content-desc"):
            x1, y1, x2, y2 = map(int, re.findall(r"\d+", attribute(node, "bounds")))
            return ((x1 + x2) // 2, (y1 + y2) // 2)
    return None


def tree_with(label):
    """The element tree, if an element with this TalkBack label is on the screen."""
    tree = dump()
    return tree if labelled(tree, label) else None


def start(apk, inspect):
    # The debug and release builds are signed with different keys, so one cannot update the other.
    adb("uninstall", PACKAGE, check=False)
    adb("install", apk)
    adb("shell", "am", "force-stop", PACKAGE)
    adb("shell", "am", "start", "-W", "-n", ACTIVITY, *(INSPECT if inspect else []))


def chat_list_has_labels():
    tree = wait_for("the chat list", lambda: tree_with(PEOPLE[0]))
    missing = [person for person in PEOPLE if not labelled(tree, person)]
    if missing:
        sys.exit(f"the chat list has no TalkBack label for {missing}")
    print(f"ok: TalkBack labels for {PEOPLE}")
    return tree


def typing_reaches_the_composer(tree, folder):
    """Types with `adb shell input text` and reads the draft back from Rune's inspector."""
    adb("shell", "input", "tap", *map(str, labelled(tree, PEOPLE[0])))
    tree = wait_for("the composer", lambda: tree_with(COMPOSER))
    adb("shell", "input", "tap", *map(str, labelled(tree, COMPOSER)))
    if not within(10, lambda: find_draft().get("focused")):
        # Typing is what is checked here, so a tap that did not focus is not the failure. The tap can
        # come before the emulator, which draws in software, has drawn the conversation.
        screenshot(folder, "check-tapped")
        revision = (ask("find", {"key": "draft"}) or {}).get("revision", 0)
        print("focused by the inspector:", ask("action", {"key": "draft", "action": "focus", "revision": revision}))
    adb("shell", "input", "text", TYPED)
    wait_for("the typed text in the composer", lambda: TYPED in draft())
    print(f"ok: typed text arrived in the composer: {TYPED}")


def find_draft():
    """What Rune's inspector knows of the composer: focus, text and where it is."""
    for window in [None, "chats"]:
        params = {"key": "draft"} | ({"window": window} if window else {})
        found = (ask("find", params) or {}).get("match")
        if found:
            return found
    return {}


def draft():
    """The text of the composer, as Rune sees it."""
    return find_draft().get("text", "")


def ask(method, params=None):
    """One request to the inspection socket of the app: its result, or None without an answer."""
    adb("forward", f"tcp:{PORT}", "localabstract:rune-inspect")
    request = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params or {}}
    try:
        with socket.create_connection(("127.0.0.1", PORT), timeout=10) as connection:
            connection.sendall(json.dumps(request).encode() + b"\n")
            answer = json.loads(connection.makefile().readline() or "{}")
    except (OSError, ValueError):
        answer = {}
    adb("forward", "--remove", f"tcp:{PORT}", check=False)
    return answer.get("result")


def answers_inspection():
    return ask("hello") is not None


def screenshot(folder, name):
    if folder != "-":
        with open(f"{folder}/{name}.png", "wb") as file:
            file.write(adb("exec-out", "screencap", "-p"))


def back_to_samples():
    """Back closes the conversation first, then the chats."""
    if labelled(dump(), "Type the English sample"):
        return True
    adb("shell", "input", "keyevent", "KEYCODE_BACK")
    return False


def screenshots(folder):
    for mode in ["no", "yes"]:
        adb("shell", "cmd", "uimode", "night", mode, check=False)
        theme = "dark" if mode == "yes" else "light"
        start(sys.argv[2], inspect=False)
        tree = chat_list_has_labels()
        screenshot(folder, f"chats-{theme}")
        adb("shell", "input", "tap", *map(str, labelled(tree, PEOPLE[0])))
        wait_for("the conversation", lambda: labelled(dump(), COMPOSER))
        screenshot(folder, f"conversation-{theme}")
        wait_for("the samples", back_to_samples, patience=30)
        screenshot(folder, f"samples-{theme}")


def main():
    debug, release, folder = sys.argv[1:4]
    start(debug, inspect=True)
    tree = chat_list_has_labels()
    if not wait_for("the inspection socket of the debug build", answers_inspection, patience=30):
        sys.exit("the debug build does not answer on the inspection socket")
    print("ok: the debug build answers on the inspection socket")
    typing_reaches_the_composer(tree, folder)
    start(release, inspect=True)
    chat_list_has_labels()
    if answers_inspection():
        sys.exit("the release build answers on the inspection socket")
    print("ok: the release build does not open the inspection socket")
    screenshots(folder)


def report_failure(folder):
    """What the screen and Rune showed when a check failed."""
    print("--- elements with a label or text ---")
    for node in nodes(dump()):
        label, text = attribute(node, "content-desc"), attribute(node, "text")
        if label or text:
            print(f"  {label!r} {text!r} {attribute(node, 'bounds')}")
    print(f"--- the composer, as Rune sees it: {find_draft()}")
    print("--- logcat (Rune and crashes) ---")
    log = adb("logcat", "-d", "Rune:V", "AndroidRuntime:E", "*:S", check=False)
    print("\n".join(log.decode(errors="replace").splitlines()[-200:]))
    print("--- abstract sockets ---")
    sockets = adb("shell", "cat", "/proc/net/unix", check=False).decode(errors="replace")
    print("\n".join(line for line in sockets.splitlines() if "rune" in line) or "none named rune")
    screenshot(folder, "failure")


if __name__ == "__main__":
    try:
        main()
    except SystemExit as failure:
        if failure.code not in (None, 0):
            print(failure.code, file=sys.stderr)
            report_failure(sys.argv[3])
        raise
