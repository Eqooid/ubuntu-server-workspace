# Ubuntu Server Workspace v0.1.0 — Developer Preview

**T12 closed with conditions · 2026-12-31.** The owner verified Debian package installation on the existing native Ubuntu Server 24.04 LTS amd64 workstation and accepted the Developer Preview for private local use. Public release remains on hold. This decision grants no production certification or release waiver. See [the owner disposition](PROJECT_MASTER_SPECIFICATION.md#201-developer-preview-closure), [installation, controls and removal](INSTALLATION.md) and the [changelog](../CHANGELOG.md).

## Development after the preview

T13 adds an optional supervised Layer Shell client and shell design tokens in source builds. Home remains required at startup. [Review and native smoke verification](DEVELOPMENT.md#t13-desktop-shell-foundation) remain open. The preview package, version, acceptance record and release gates are unchanged. The package procedure below describes the 0.1.0 revision.

The [remaining roadmap](PROJECT_MASTER_SPECIFICATION.md#202-planned-milestones-for-020) covers wallpaper (T14), panel and taskbar (T15), launcher (T16), windows and workspaces (T17), indicators (T18), session menu (T19), integration and on-demand Home (T20), performance and stability qualification (T21) and Debian packaging (T22). Each needs separate authorization.

## Readiness

[Specification §23.2](PROJECT_MASTER_SPECIFICATION.md#232-v010-release-gates--p-verification-of-established-requirements) applies unchanged. The hardware reference is the [native Intel i915 laptop](PERFORMANCE.md#t11-native-qualification), one internal 1920×1080 output at scale 1. The original T12 package checks included no desktop session or physical performance trial. T11 measured source builds. The subsequent owner installation report does not establish clean-server behavior.

| Gate | Status | Evidence and gaps |
|---|---|---|
| G1 Boot and independence | UNVERIFIED | Headless help and inactive cleanup pass. Confirm installed cold CLI boot, disconnected startup and no automatic graphics after reboot. |
| G2 Runtime readiness | PASS for tested paths | Native local startup and SSH rejection, plus automated UID, seat, missing executable, runtime and concurrent reservation cases. Installed console regression remains part of the smoke test. |
| G3 Usable session | PASS for normal use | [T09 and T10](DEVELOPMENT.md#t09-terminal-validation) demonstrate terminal operation, Home, focus and exit. Both compositor shortcuts were observed in NV01. Independent T10 interaction checks remain conditional. |
| G4 Recovery | UNVERIFIED | [T08](DEVELOPMENT.md#t08-shutdown-and-recovery) normal exit and controlled TERM, automated failure cases and T11 normal cleanup pass. Physical startup interruption, crash, timeout, escalation, supervisor loss and exceptional workload continuity remain open. |
| G5 Resources | UNVERIFIED | [T11](PERFORMANCE.md#t11-native-qualification) recorded five valid complete trials. Four shared-service PSS counters were inaccessible. Dedicated VRAM and static frame requests remain open. |
| G6 Visual quality | UNVERIFIED | [T10](DEVELOPMENT.md#t10-workspace-home) static design review, layout, contrast and keyboard fixtures pass. Independent physical review of both themes, scaling, focus, pointer, exit paths and redraws remains pending. Accessibility limitations persist. |
| G7 Release integrity | UNVERIFIED | Build, tests, package inspection, simulations, isolated dpkg checks and existing-workstation installation passed. Clean-server APT, installed Home process path, installed session exit status, independent release review, licensing and redistribution approval remain open. |

[T11 measurements](PERFORMANCE.md#complete-desktop-trials) averaged 103.148 MiB observed session PSS. The required total includes positive attributable shared-service changes and must be strictly below 300,000,000 bytes per trial. Combined CPU passed the strict 1% of one logical CPU limit. Normal cleanup passed immediately and at +60 s. **FAIL** for the separate observer CPU development goal, 0.9500–0.9600% versus 0.5%. No threshold changed. Retain [NV01 conditions](SWAY_EXPERIMENT.md#nv01--native-linux-hardware-qualification), including firmware, baseline and storage gaps, software fallback and broader workload health. Preserve all prior attempts and visibility limits.

## Build and inspect

Use a trusted Ubuntu 24.04 amd64 checkout as an ordinary user. Follow [development prerequisites](DEVELOPMENT.md#prerequisites). Provide stable Rust with standard-library notices, Cargo, a C linker and headers, pkg-config, libxkbcommon-dev, Bash, Python 3.12, binutils, coreutils, libc-bin and dpkg. The first build may fetch locked crates. With a populated cache set `CARGO_NET_OFFLINE=true` for offline construction.

```sh
./scripts/build-deb.sh
(cd dist && sha256sum -c SHA256SUMS)
deb=dist/ubuntu-server-workspace_0.1.0_amd64.deb
dpkg-deb --info "$deb"
dpkg-deb --contents "$deb"
python3 -I -B packaging/debian/test_deb.py "$deb"
apt-get -s --no-install-recommends install "./$deb"
apt-get -s install "./$deb"
```

The wrapper builds only the locked production pair with the GNU Linux release target in `target/debian`. It remaps source paths and strips staged copies. Python's standard library assembles notices, renders [control metadata](../packaging/debian/control.in) from the workspace version and payload size, then invokes `dpkg-deb --root-owner-group`. Only the private staging directory is cleaned. A matching previous archive and checksum pair in ignored `dist/` may be replaced. Preserve earlier artifacts separately. Test only trusted local builds because verification executes the extracted CLI and inspects dynamic linking. No byte-for-byte reproducibility claim.

The package owns `/usr/bin/desktop-session`, `/usr/lib/ubuntu-server-workspace/workspace-home` and four files under `/usr/share/doc/ubuntu-server-workspace/`. Root owns directories and executables at 0755 and documentation at 0644. The control archive contains only control and md5sums for dpkg file checks. No maintainer scripts, units, conffiles, shell edits or automatic graphical startup. See [executable selection and runtime boundaries](SECURITY.md#t10-home-boundary). No changes to the UI, rendering loop or server configuration.

## Dependency and licensing review

- Sway and Foot supply the compositor and terminal. systemd and udev supply loginctl and udevadm. libpam-systemd provides logind session registration. Ubuntu's Essential coreutils supplies timeout, test and printenv.
- The amd64 loader, libc and libm come from libc6 (≥ 2.39). Both binaries need libgcc-s1. Home adds libm and libxkbcommon0 (≥ 1.6.0). These conservative Noble package bounds come from installed Debian shlibs records. The tests compare ELF NEEDED entries to dpkg ownership and those records. No dpkg-shlibdeps or lintian was available. No tools were installed.
- fonts-dejavu-core supplies Sans regular and bold and depends on fonts-dejavu-mono. File ownership and the configured Fontconfig patterns confirmed the fallback locally. Inter and JetBrains Mono are optional. XKB data, Wayland, Mesa, input libraries, swaybg and polkitd arrive through Ubuntu dependencies. Some X client libraries are transitive. Neither APT plan selected an X server, display manager, build toolchain or additional terminal.
- Ubuntu controls dependency scripts. On this host Sway and DejaVu have obsolete conffile handling. [Foot](DEPENDENCY_REVIEW.md#t09-foot-on-the-physical-host) requests user service/socket enablement and alternative registration. The units depend on the user manager's Wayland environment. polkitd setup can create its system account and manage its service. libpam-systemd can update PAM integration. Simulations execute none of these actions.
- The [locked graph](DEPENDENCY_REVIEW.md#t10-workspace-home) is unchanged. The uncompressed copyright file collects 55 Linux metadata entries (54 normal/build dependencies plus errno), 73 Wayland protocol notices and Rust terms. It retains MIT, Apache, BSD, Zlib, Unicode and other supplied notices. The Rust standard library's own notice inventory is compressed alongside it. Ubuntu libraries, fonts, Sway and Foot stay in their original packages.
- Before redistribution confirm project rights and license, review the actual notice bundle, any source or attribution duties, and refresh advisory checks. Preserve copyright, disclaimers and non-endorsement terms. See [Debian documentation policy](https://www.debian.org/doc/debian-policy/ch-docs.html#copyright-information), [Rust licensing](https://rust-lang.org/policies/licenses/), [BSD terms](https://opensource.org/license/bsd-3-clause) and [Unicode terms](https://www.unicode.org/license.txt). The project license remains an owner decision.

## T12 verification record

Built from the release branch based on `7f0551425881aff129e25ec88953cdbec212114f` on Ubuntu Server 24.04.5, Linux 6.8.0-155-generic, Rust/Cargo 1.101.0, dpkg 1.22.6ubuntu6.7 and binutils 2.42. The local review copy `ubuntu-server-workspace_0.1.0_amd64.deb` is **910,550 bytes**, Installed-Size **3,021 KiB**. Its SHA-256 is `7254fe7a82e5d4181f13fe8dd07716d318e64775360b54ed2a7d1928660d1557`. Recheck each build against its own SHA256SUMS.

Formatting, warning-denied workspace Clippy, 87 locked Rust tests, debug and release builds, 12 native Python tests, Bash syntax and four package tests passed. Both stripped x86-64 ELF files resolved all libraries. The extracted CLI reported 0.1.0 and rejected SSH readiness with status 1. Archive allowlists, modes, ownership, installed size, notices, checksums and private-data marker checks passed. Marker checks cannot exclude every possible secret. A second offline build from a fresh Git export matched all six payload files byte for byte. The archive digests differed.

APT simulations used existing Noble indexes without refresh. No destination conflicts were found. The model used a disposable dpkg status file populated from the 297 candidates selected from empty status for Essential packages, ubuntu-minimal and ubuntu-server-minimal without recommendations. Counts include the local package. Storage estimates sum dependency metadata only, excluding the local package, caches and filesystem overhead.

| APT baseline | Recommendations | New | Upgraded / removed | Dependency archive bytes | Dependency installed bytes |
|---|---|---:|---:|---:|---:|
| Native with runtime present | Either | 1 | 0 / 0 | 0 | 0 |
| Minimal model | Disabled | 94 | 0 / 0 | 51,796,696 | 225,233,920 |
| Minimal model | Default | 98 | 0 / 0 | 74,287,308 | 328,968,192 |

Both modeled plans selected both DejaVu packages. Default recommendations added libgdk-pixbuf2.0-bin, mesa-vulkan-drivers, sway-backgrounds and wmenu. Actual machine state and indexes determine the transaction.

In Ubuntu 24.04 WSL, ordinary-user dpkg with a disposable root, separate log, dependency status fixtures and triggers disabled installed a lower metadata fixture (`0.1.0~fixture1`), upgraded to the review archive, verified files, removed, reinstalled and purged it. A personal sentinel and dependency records survived. This exercises project package operations only. Real dependency provisioning, triggers, fresh-server fonts, privileged ownership after install and graphical use remain unverified.

## Remaining smoke test

After independent review and separate authorization, use a disposable Ubuntu Server 24.04 amd64 system with a real local seat and recovery access.

1. Record CLI boot, access, services, package marks, file ownership and available space. Follow the [user guide](INSTALLATION.md) with recommendations disabled. Compare the transaction and user units, verify `dpkg -V ubuntu-server-workspace` and inspect the three DejaVu files under `/usr/share/fonts/truetype/dejavu/`.
2. Reboot to CLI, check headless help and SSH rejection, then test offline local check and startup. Verify the running Home child resolves to `/usr/lib/ubuntu-server-workspace/workspace-home`. Confirm typing in Foot, Home return and orderly exit. Record `echo "$?"` immediately in the invoking shell and expect 0. Check the original TTY, independent service health and zero owned residue immediately and at +60 s.
3. With sessions closed test upgrade using a reviewed higher version when available. Verify removal and purge separately. Check personal files, independently installed applications, boot and access again. Review unused dependencies individually.
4. Keep unresolved physical and licensing conditions open. Tagging and publication require separate owner approval.
