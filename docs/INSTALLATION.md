# Ubuntu Server Workspace 0.1.0 — Developer Preview

Use Ubuntu Server 24.04 LTS on amd64 with a local keyboard, a connected
display and supported DRM/KMS graphics. The reference is Intel integrated
graphics at 1920×1080 and 100% scale. Other GPUs, virtual displays and
scaling remain unqualified. This preview has no screen locker. Keep a
second text console or existing SSH access available for recovery.

## Install

Obtain the matching .deb and SHA256SUMS from the owner through an approved
channel. No public download has been issued. Confirm the expected digest
independently with the owner. A checksum alone cannot identify the sender.
Run these commands in the download directory. Stop on any mismatch.

```sh
sha256sum -c SHA256SUMS
apt-get -s --no-install-recommends install ./ubuntu-server-workspace_0.1.0_amd64.deb
```

Check the proposed downloads, disk use, upgrades and removals. Ubuntu's
repositories must provide the dependencies, including Sway and Foot in
Universe. APT may need network access or a local package source. Keep its
normal verification settings. When satisfied, install the local package.

```sh
sudo apt install --no-install-recommends ./ubuntu-server-workspace_0.1.0_amd64.deb
```

APT supplies Sway, Foot, DejaVu fallback fonts and required system libraries.
No compiler is needed. Omitting the option can add recommended applications
and artwork. The project installs no services or login configuration.
Ubuntu packages have their own setup actions. For example, Foot can enable
user service and socket units and register terminal alternatives. This
desktop launches standalone terminals. Review changes on shared hosts.

## Start and use

Log in directly on the active physical text console as an ordinary user.
Run the check first. Resolve any failures or unknowns before starting.

```sh
desktop-session check
desktop-session start
```

Keep the launcher in the foreground. Startup verifies additional conditions
including the keyboard and Workspace Home executable. No network is needed
to operate the desktop. SSH and root sessions cannot start it.

- Press **Super+Enter** or **Ctrl+Alt+T** to open Foot. Super is usually the Windows key.
- Press **Super+H** for Home and **Super+T** for terminals. Use **Tab** or **Shift+Tab** and **Enter** or **Space** on Home.
- Close a shell with `exit`. Closing the last terminal returns to Home.
- Save work, then choose **Exit Desktop** or press **Super+Shift+E** or **Ctrl+Alt+Shift+Q**. With terminals open, confirm the action or repeat the shortcut. **Esc** cancels. Exit can end jobs running inside terminals. Keep independent server workloads outside the session.

## Troubleshooting and recovery

- For seat, SSH, runtime or input errors, sign in afresh on the active local console. Check the keyboard, display and graphics driver. Do not use sudo, fake session variables or loosen device permissions.
- If Home fails or a terminal will not open, read the diagnostic on the original console after exit. Check `desktop-session --version`, `dpkg -V ubuntu-server-workspace`, and `apt-cache policy sway foot fonts-dejavu-core fonts-dejavu-mono libxkbcommon0`. A successful readiness check cannot guarantee rendering or terminal startup.
- If the display freezes, try the exit shortcut. Switch to another TTY with **Ctrl+Alt+F3** (or another free function key) and log in, or use existing SSH. Inspect `ps -u "$USER" -o pid,ppid,tty,lstart,args`. Match account, original shell, TTY, start time and exact command. Only if authorized and certain of the supervisor PID, request `kill -TERM PID` for that one process. This may lose work. If uncertain or the supervisor died, seek administrator help. Never kill by name or delete unknown runtime files.
- Check for survivors and leftover session files immediately and again after 60 seconds. Return to the original TTY, for example **Ctrl+Alt+F1** for tty1. Retry the check only once the old session is gone.

## Update or remove

Save work and exit all desktop sessions first. Replacing files during use
can mix versions or leave old processes running. For a future release,
verify the new file and checksum first. For example, if 0.1.1 is issued, use

```sh
sudo apt install --no-install-recommends ./ubuntu-server-workspace_0.1.1_amd64.deb
```

To uninstall, run `sudo apt remove ubuntu-server-workspace`. To also remove
package-managed configuration, use `sudo apt purge ubuntu-server-workspace`.
This preview ships no conffiles. Neither operation targets personal files.
Review the transaction before accepting. Independently installed applications
such as Sway and Foot should remain. Automatically installed dependencies
can become unused. Review their other uses separately before any selective
cleanup. No blanket cleanup is needed.

Formal resource qualification, independent visual checks and exceptional
recovery tests remain open. Installation and removal on a clean server
still need validation. This preview is for evaluation.
