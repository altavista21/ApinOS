# ApinOS 2.0 System Manager Advanced

**Status:** Approved for phased implementation  
**Target release:** ApinOS 2.0.0  
**Base platform:** Debian 13 (Trixie), AMD64, XFCE, LightDM, Xorg  
**Application:** ApinOS System Manager Advanced  
**UI direction:** Professional, desktop-first, Indonesian language by default  
**Implementation language:** Rust with GTK4  
**License:** GPL-3.0-or-later

## 1. Product goal

Provide a professional graphical control center for monitoring and administering an ApinOS computer. The application must make system status understandable while keeping privileged operations explicit, authorized, auditable, and difficult to trigger accidentally.

## 2. Compatibility and preservation requirements

The ApinOS 1.x experience must remain intact while 2.0 is developed. The following are preservation requirements:

- Debian 13 Trixie AMD64 base, XFCE desktop, LightDM, and Xorg.
- Brave Browser, XFCE Terminal, Thunar, NetworkManager, and existing command-line utilities.
- Existing ApinOS wallpaper, logo, XFCE panel identity, and desktop defaults.
- Existing Calamares installer, branding, and partitioning behavior unless a separately reviewed 2.0-specific change is required.
- Existing `apps/apinos-info` utility and all existing security/build hooks.
- Existing `v1.0.0` GitHub Release and its ISO asset. ApinOS 2.0 must publish to a separate `v2.0.0` release.

New application code is isolated under `apps/apinos-system-manager/`. Integration changes must be additive wherever possible.

## 3. User experience

- Professional layout with a persistent left navigation rail and a clear content area.
- Navy/slate sidebar, off-white workspace, restrained blue accents, readable cards, and consistent spacing.
- Native GTK symbolic icons; no emoji-based navigation.
- Indonesian labels and concise explanatory copy.
- Clear loading, unavailable, warning, success, and error states.
- No controls that imply a feature is operational before it is implemented.

## 4. Functional modules

| Module | Planned capabilities | Initial safety boundary |
| --- | --- | --- |
| Dashboard | OS, kernel, uptime, CPU, RAM, disk, network and update status | Read-only |
| Hardware | CPU, RAM, GPU, board, firmware, disks, sensors | Read-only |
| Performance | Live resource charts and process list | Process termination requires confirmation |
| Services | Inspect and manage systemd services and logs | Protect critical services; authorize changes |
| Network | NetworkManager status, IP, DNS, gateway and diagnostics | Use NetworkManager APIs; avoid direct config rewrites |
| Applications | Search, install, remove, update and inspect APT packages | Serialize APT jobs; preview changes |
| Drivers | Device/driver/firmware inventory | No automatic kernel or driver replacement |
| Firewall | Firewall status and rule management | Warn about remote disconnect; require authorization |
| Startup | Inspect and manage user autostart entries | Restrict changes to the current user's entries |
| Storage | Disks, partitions, filesystems, mounts and SMART data | Read-only in initial release; no formatting or partitioning |
| Security | Firewall, update, service and permission checks | Report findings without claiming malware-free status |
| Maintenance | APT cache, broken packages, disk space and logs | Preview destructive cleanup |
| Diagnostics | Connectivity, DNS, service, disk and memory checks | Redact sensitive data from exported reports |
| About | Version, license, project and support links | Informational |

## 5. Security architecture

- The GUI runs as the logged-in user and must not run as root.
- Privileged operations must use narrowly scoped PolicyKit authorization and a constrained helper/service.
- Never execute arbitrary user-provided shell strings or use `sh -c` with user input.
- Do not expose a generic root terminal or unrestricted command runner.
- Prefer system D-Bus APIs: systemd, NetworkManager, and UDisks2 where applicable.
- APT operations must be serialized and must show the proposed package transaction before confirmation.
- Destructive storage operations are out of scope for the first 2.0 release.
- Log administrative actions without storing passwords, tokens, or unnecessary personal data.

## 6. Technical architecture

- Rust GTK4 desktop application, separate from the existing `apinos-info` utility.
- Read-only hardware and resource data from documented Linux interfaces such as `/proc`, `/sys`, and safe system utilities.
- NetworkManager, systemd, and UDisks2 integration through D-Bus in later milestones.
- PolicyKit-backed privileged helper only for operations that genuinely require elevated privileges.
- Runtime dependencies must be added to the live image without replacing existing packages.
- The ISO build compiles the application in the Debian Trixie build environment and stages only the application binary in the live filesystem.

## 7. Delivery milestones

### Milestone 1: Application foundation
- GTK4 application shell and professional navigation.
- Read-only dashboard with OS, kernel, uptime, CPU, RAM and root filesystem information.
- Live CPU and memory refresh.
- Build integration and a dedicated Rust CI workflow.

### Milestone 2: Hardware and performance
- Hardware inventory and sensor availability checks.
- Resource charts and process inventory.
- Safe process termination with confirmation and permission checks.

### Milestone 3: System administration
- Service inspection and controlled systemd actions.
- NetworkManager status and diagnostics.
- Startup application inventory and management.

### Milestone 4: Packages and security
- APT search and transaction preview.
- Package updates and removals with serialized operations.
- Firewall and security status with PolicyKit authorization.

### Milestone 5: Maintenance and diagnostics
- Safe cleanup previews, package health checks and log inspection.
- Diagnostic report export with sensitive-data redaction.

### Milestone 6: ApinOS 2.0 integration
- Desktop menu integration and application metadata.
- Update 2.0-specific release branding without overwriting 1.x release assets.
- ISO build, boot test, live-session test, and Calamares installation test.
- Publish a separate GitHub Release tagged `v2.0.0` only after validation.

## 8. Acceptance criteria

- Existing ApinOS 1.x components remain present and their configuration is not silently replaced.
- The System Manager launches from the XFCE Applications menu.
- Dashboard values come from the running system and degrade gracefully when data is unavailable.
- No privileged action can run without explicit authorization.
- APT, service, network, and firewall operations have error handling and confirmation flows.
- Rust formatting, unit tests, and lint checks pass.
- ISO build completes; live boot and installer are tested in a virtual machine before release.
- The v1.0.0 release remains unchanged; v2.0.0 is a separate release.

## 9. Current implementation status

The first implementation milestone has a working foundation on the development branch. GitHub CI has confirmed two unit tests pass, Clippy passes with warnings denied, and the release binary compiles. The application shell, module navigation, read-only system dashboard, live CPU/RAM refresh, desktop launcher, GTK4 runtime package, and ISO build integration are present. Administrative modules are deliberately shown as not yet enabled. Rust formatting still needs a clean final check. No ISO 2.0 has been built or published at this stage.
