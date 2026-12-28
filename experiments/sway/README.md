# Standalone Sway experiment

T05.4 provides an unvalidated configuration for an empty, disposable session
on Ubuntu Server 24.04.5 LTS (amd64). Native validation and launch require
separate approval after GitHub review. This manual procedure provides no T06
readiness guard and sets no production shutdown policy.

## Design and limits

Use the existing Sway 1.9-1build2 installation with libwlroots12t64 0.17.1,
libseat1, libinput10, Mesa, Pixman and active systemd-logind. Install nothing.
The explicit config path bypasses user and distribution config discovery.
There are no includes, startup commands, service environment imports, bars,
status jobs, terminals, launchers, clipboard or idle managers, lockers,
notifications, portals or policy agents. Keep the unlocked console attended.

The owner approved a §15 visual exception for this experiment only.
Sway 1.9 handles even a [solid output color](https://manpages.ubuntu.com/manpages/noble/man5/sway-output.5.html)
through its [background command](https://manpages.ubuntu.com/manpages/noble/man5/sway.5.html).
Leave the empty output unstyled instead of starting the installed swaybg
to paint Graphite `#191E23`. There is no text UI or added font.

`swaynag_command -` comes first to disable the diagnostic helper as early as
possible. Read console diagnostics. `swaybg_command -` disables the background
helper and `xwayland disable` prevents X11 activation. Configuration isolation
does not sanitize inherited settings, sandbox Sway, block same-user access to
its local sockets or control independently started services.

VBoxSVGA has 16 MiB of video memory, 3D disabled and a vboxvideo primary
device with no observed render node. KMS, acceleration, renderer selection,
presentation and cursor resources remain unverified. Keep automatic selection
and record the actual renderer, including any automatic Pixman choice.
Forcing Pixman, adding cursor packages or test clients, changing the graphics
controller or trying Weston requires separate approval.

## Future local procedure (T05.5 only)

1. Keep the existing SSH shell responsive for recovery. Never validate or
   launch over SSH or as root. At the VM console, use an ordinary local
   login. Verify login on an unused alternate VT (previously tty2) and
   return to the original shell (previously tty1).
2. From the reviewed repository root, run the following checks.

   ```sh
   git rev-parse HEAD
   git status --short
   tty
   bash scripts/audit-environment.sh
   ```

   Require the approved revision, clean tree, active non-remote logind
   session on the local seat, matching login and foreground VT, and private
   user-owned runtime directory. SSH can have DRM access too. Device access
   alone proves no seat eligibility. Stop on uncertainty, existing graphics,
   inherited display or backend/renderer overrides, or missing recovery.
   Note the shell PID (`echo "$$"`), VT, processes, runtime sockets, device
   users, services and workloads for comparison.
3. Validate with the [Sway 1.9 CLI](https://manpages.ubuntu.com/manpages/noble/man1/sway.1.html).
   Stop on errors, warnings or unexpected side effects.

   ```sh
   /usr/bin/sway -C -c "$PWD/experiments/sway/config"
   ```

4. Reconfirm foreground eligibility. Run in the foreground from the same
   shell. Read the exit status immediately on return.

   ```sh
   /usr/bin/sway -d -c "$PWD/experiments/sway/config"
   printf 'Sway exit status %s\n' "$?"
   ```

## Interaction, recovery and acceptance

- Require a real guest display on DRM. Record sanitized evidence of version,
  seat, backend, allocator, renderer, connector, mode and refresh. Reject
  nested or headless operation. Move the pointer in several directions and
  confirm visible tracking. A blank screen, missing cursor or logs alone
  cannot pass. Empty workspace changes look identical and cursor warping
  depends on cursor visibility. There is no reliable independent in-session
  keyboard indicator here. Use visible return to the shell as keyboard proof.
- Confirm SSH responsiveness and switch to the alternate VT and back while
  Sway runs. Guest Ctrl+Alt+F2 selects tty2 and Ctrl+Alt+F1 selects tty1.
  VirtualBox Host Key combinations belong to the host. Use its keyboard
  menu to send guest keys if intercepted. VT switching leaves Sway running.
- With guest focus, press **Super+Shift+E** (`Mod4+Shift+e`) or
  **Ctrl+Alt+Shift+Q** (`Control+Mod1+Shift+q`). Both invoke built-in
  `exit` immediately without confirmation. Verify delivery of each on
  separate authorized runs. Require status zero and working input in the
  original shell with the same PID and VT.
- On failed input, timeout, crash, unexpected helpers or service changes,
  stop testing. Recover via the alternate VT or existing SSH. Inspect
  `ps -eo user,pid,ppid,tty,lstart,comm` and verify the candidate's owner,
  start time, parent shell, VT, executable and exact config argument via
  its procfs entry. Only if uniquely confirmed and authorized, send TERM
  to that single experiment PID. Stop if uncertain. Emergency exit fails
  the trial.
- Immediately after exit and again at +60 seconds, compare against the
  preflight state. Check processes, private runtime files and sockets,
  DRM and input holders (inspect accessible process file descriptors),
  console control, alternate VT, SSH, services and independent workloads.
  Require device release, no experiment residue and no disruption. Record
  inaccessible evidence as unresolved. Do not delete unrelated state.

VirtualBox timing warnings remain unresolved. Both incomplete installed CLI
samples are diagnostic only. T03 remains the historical pre-graphics reference.
The owner deferred performance qualification. [Budgets](../../docs/PERFORMANCE.md)
and [benchmark requirements](../../docs/BENCHMARKING.md) still apply, including
formal native qualification before applicable release acceptance.
