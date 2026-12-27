# Environment audit

## Purpose and scope

Run T02 before graphical provisioning to capture what the guest already exposes and which recovery paths an operator can use. The standalone Bash script takes one read-only snapshot, prints it and exits. It does not install software, repair the host, configure a display or change the Rust CLI.

Inspect the OS, kernel, CPU and memory inventory, root filesystem, virtualization, boot target, graphics, input, terminal, session, runtime directory and recovery indicators. Memory figures describe one moment. Storage and memory use binary MiB. Virtualized resources describe only the guest's view.

| Later task | Evidence still needed |
|---|---|
| T03 | Repeatable host performance baseline |
| T04 | Technology and dependency evaluation |
| T05 | Real compositor, renderer and modesetting tests |
| T06 | Runtime readiness checks in the application |
| T08 | Session shutdown and crash recovery |

## Environment and prerequisites

The reference environment is an x86_64 Ubuntu Server 24.04 LTS VirtualBox guest with existing SSH access and an ordinary local console login. WSL, containers, sandboxes and other Linux systems can expose different devices, mounts, seats and service managers. A matching Ubuntu release and CPU architecture alone cannot establish the server role or boot behavior.

Use Bash 4 or later. The script reads Linux procfs, sysfs, device metadata and selected OS release fields. Standard tools include `uname`, `getconf` or `nproc`, `readlink`, `tty`, GNU `df`, `stat` and `timeout`. Optional tools include `systemd-detect-virt`, `systemctl`, `loginctl` and `lspci`. Missing tools reduce coverage. For example, PCI class and driver links can remain visible without controller names. Queries through `timeout` have a three-second deadline and one second of termination grace. Without it, the script skips those queries.

## Running the audit

From the repository root, use either invocation as an ordinary user. The script can also run by absolute path from another directory.

```sh
./scripts/audit-environment.sh
bash scripts/audit-environment.sh
./scripts/audit-environment.sh --help
```

Use the Bash form if the checkout lacks execute permission. Both `-h` and `--help` print usage. Reports and help go to stdout. Usage and fatal errors go to stderr. The script saves no report.

| Exit | Meaning |
|---|---|
| 0 | Help displayed or audit completed, including warnings and missing capabilities |
| 1 | Fatal execution problem such as an unsupported OS or failed report write |
| 2 | Unsupported or extra arguments |

## SSH and local console comparison

Use the same guest, ordinary account and repository revision for both passes. Check the revision with `git rev-parse HEAD`. Keep the original shell available throughout.

1. **Pass A — existing SSH.** In an already connected shell, run `bash scripts/audit-environment.sh`. Record SSH indicators, terminal, remote status, seat, runtime checks and direct device permissions. Keep this connection open.
2. **Pass B — local console.** Open the VirtualBox guest console and sign in at a text login prompt. Run `tty` to identify the original virtual console, then run `bash scripts/audit-environment.sh` from the same checkout. Compare the foreground VT with the login terminal, active state, remote flag, seat and access observations from Pass A.
3. Investigate disagreements before drawing conclusions. Record unavailable data explicitly. SSH alone cannot demonstrate local input access, active seat ownership or display control.

A TTY is a terminal interface. A numbered Linux virtual terminal (VT) provides a local text console. A pseudo-terminal can belong to SSH, a multiplexer or a terminal window in a graphical session. Non-interactive input may be a pipe or a file. SSH environment indicators can be inherited or absent. A seat groups devices available at a workstation. An active local session is identified conservatively using the current logind session, its seat, remote flag and matching foreground VT. A graphical session may use a compositor even when a shell inside it has a pseudo-terminal.

## Linux graphics and session concepts

- A kernel graphics driver binds to an adapter. The Direct Rendering Manager (DRM) exposes graphics interfaces. Primary nodes such as `cardN` can provide display control. Render nodes such as `renderDN` support rendering without modesetting and may be absent.
- Kernel Mode Setting (KMS) controls display outputs and their modes. A connector represents an output. Its connection state and advertised modes do not establish a usable active display. The report shows the count and up to five mode entries per connector.
- Wayland is a protocol for display clients. A compositor manages surfaces, output and input. Successful enumeration cannot establish KMS, acceleration, GPU passthrough or compositor compatibility.
- Input event nodes represent kernel input interfaces. The script counts visible nodes and checks readable permissions without opening streams. Keyboard and pointer hints use `kbd` and `mouse` handlers. Buttons may look like keyboards and some pointing devices lack a mouse handler.
- systemd-logind tracks sessions and seats and can mediate device access. Direct permission tests apply only to the audit process. A restricted node may still be accessible to a future managed session.
- `XDG_RUNTIME_DIR` holds per-user runtime objects such as sockets. Look for effective-user ownership, access and mode 0700. Missing display variables are normal on a text console. Their presence cannot establish connectivity.

## Status interpretation

| Label | Meaning |
|---|---|
| PASS | Evidence satisfies this individual check |
| INFO | Observation without an automatic action |
| WARN | Review a discrepancy or limitation |
| MISSING | Resource absent in the inspected view |
| UNAVAILABLE | Tool or inspection capability unavailable |
| DENIED | Access insufficient |
| UNKNOWN | Insufficient or ambiguous evidence |
| N/A | Check does not apply in this context |

Audit completion only confirms report generation. Keep graphical readiness pending until T05. A default target records configuration. Verify actual console boot separately.

## VirtualBox manual inspection

On the host, inspect the existing VM settings without changing them. Record the values even when a control is disabled.

- **Display** — graphics controller, video memory, monitor count and 3D acceleration setting.
- **System** — allocated RAM, processor count and EFI setting.

Compare guest-visible hardware with these settings. A checkbox records configuration only. Neither an enabled acceleration option nor a virtual adapter proves host GPU passthrough or working acceleration.

## Recovery verification

- Keep the existing SSH shell open and confirm that it remains responsive. A loaded SSH unit indicates a known unit definition. An active service and a listening activation socket are separate observations. Neither proves that a new connection will succeed. The audit makes no connection attempts.
- Confirm an ordinary login on the guest console. Note the original VT number. If the original access path is uncertain, stop here.
- Using VirtualBox guest keyboard controls, select a known unused alternate virtual console. Verify that a login prompt is available and that ordinary login works. Avoid disturbing occupied sessions.
- Return to the original VT using the guest controls. Verify the original shell and the existing SSH shell still respond. Record any unverified paths. Do not close existing sessions, restart services or simulate failures.

## Privacy and security

The report omits usernames, hostnames, IP and MAC addresses, serial numbers, disk identifiers, raw environment values for connection details, private paths, credentials and unrelated session lists. The script never reads input events or acquires display control. Device models, kernel releases, resource sizes and session details can still identify an environment. Review and redact findings before sharing. Keep real machine reports out of the repository.

## Sanitized findings template

Copy this template into a private review record. Use separate entries for differences between passes.

```markdown
| Field | Observation |
|---|---|
| Audit date | |
| Repository commit | |
| Operating system | |
| Kernel | |
| Architecture | |
| Virtualization | |
| CPU allocation | |
| RAM allocation | |
| Swap | |
| Root storage | |
| Default target and CLI boot | |
| VirtualBox graphics controller | |
| Video memory | |
| Monitor count | |
| 3D acceleration configuration | |
| EFI configuration | |
| Graphics driver | |
| DRM primary devices | |
| Render nodes | |
| Display connectors and status | |
| Available modes | |
| SSH session observations | |
| Local console observations | |
| Seat and logind information | |
| Input capabilities | |
| Runtime directory observations | |
| Recovery observations | |
| Missing capabilities | |
| Verification limitations | |
| Follow-up tasks | |
```
