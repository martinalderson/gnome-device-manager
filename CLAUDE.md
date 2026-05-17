# Project notes for future Claude sessions

This repo is a Rust + GTK4 + libadwaita hardware profiler for the GNOME
desktop — read `README.md` first for what it does and how to run it. The
following are the conventions worth knowing before you change anything.

## Workspace layout

```
crates/
  gdm-data/      no GTK; one DeviceProvider per device domain, plus services/
  gdm-actions/   trait + NoopActions; the slot for a future interactive mode
  gdm-app/       the GTK4 binary
```

The `gdm-data` crate must not depend on GTK. If you find yourself reaching
for a glib type from there, stop — the data layer is meant to be reusable
from a CLI or a test harness.

## Adding a new device domain

1. Add a variant to `gdm_data::DeviceKind`.
2. Implement `DeviceProvider` in `crates/gdm-data/src/providers/<domain>.rs`
   and re-export it from `providers/mod.rs`.
3. Add the matching `Section` variant to `crates/gdm-app/src/ui/pages/mod.rs`
   — update `ALL`, `id`, `title`, `icon`, `device_kind`.
4. Add the page in `pages/<domain>.rs`. Pick the scaffold that fits:
   - `scaffold::single_device` for one-device-per-domain (CPU, Memory, Battery)
   - `scaffold::master_detail` for many-devices-per-domain (USB, PCI, etc.)
5. Dispatch the section in `pages::build_for(section)`.
6. Add the sidebar entry to a group in `ui/sidebar.rs` (`GROUPS`).
7. If the icon name isn't in stock Adwaita, ship a custom SVG under
   `data/icons/hicolor/scalable/actions/<name>-symbolic.svg`, add it to
   `data/icons.gresource.xml`, and rebuild. Note: the gresource resource
   path must NOT contain another `hicolor/` segment — `IconTheme::add_resource_path`
   already adds that. The on-disk file path can keep the hicolor/ subdir for
   tooling convenience, but the `alias` inside `icons.gresource.xml` must be
   `scalable/actions/<name>-symbolic.svg`.

The provider gets `fwupd` cross-referencing for free if it sets
`device.physical_path` to a sysfs path — `FwupdService::annotate` is called by
both scaffolds and matches by sysfs-path suffix.

## Async / runtime bridging

There is one global `tokio::Runtime` initialised in `gdm-app::runtime::init()`.
The convention for calling async data-layer code from a GTK widget is:

```rust
glib::spawn_future_local(async move {
    let handle = runtime::handle().clone();
    let join = handle.spawn(async move { provider.enumerate().await });
    match join.await {
        Ok(Ok(devices)) => { /* touch widgets safely on the main thread */ }
        Ok(Err(e))      => tracing::error!(?e, "enumeration failed"),
        Err(e)          => tracing::error!(?e, "task panicked"),
    }
});
```

`spawn_future_local` runs on glib's main loop (so widget calls are safe);
`runtime::handle().spawn` does the real work on a tokio worker. The
`tokio::task::JoinHandle` is a regular `Future` so it can be awaited from
glib's executor.

Inside data-layer providers, sync libudev/sysfs walks go through
`tokio::task::spawn_blocking` so they don't block the tokio runtime.

## DBus

We talk DBus through `zbus 5` with `default-features = false, features = ["tokio"]`.
Generate proxies inline with the `#[proxy]` macro rather than depending on
third-party wrapper crates — `upower_dbus` was tempting but its 0.3.x pins
`zbus 3.x` and the two versions don't interoperate. Writing a 30-line proxy
trait is faster than wrangling version-conflicting crates.

DBus services already wired up: `org.freedesktop.UPower`, `org.freedesktop.UDisks2`,
`org.freedesktop.NetworkManager`, `org.bluez`, `org.freedesktop.fwupd`.

## UI conventions

- **One outer header bar** in `window.rs` (with Refresh). Pages return content
  only — do not wrap them in another `ToolbarView`/`HeaderBar`, or you'll get
  doubled headers with two sets of window controls.
- The sidebar pane's `NavigationPage` title is the app name; the content
  pane's title is set dynamically to the current `Section::title()` on
  sidebar selection. See `ui/window.rs`.
- Reusable widgets live in `ui/widgets/` (property_row, driver_card,
  highlight_card). CSS goes in `ui/style.rs` — keep it minimal, prefer
  Adwaita classes over custom rules.
- Symbolic icons: use `fill="#2e3434"` and the Adwaita `width="16px"`/`height="16px"`
  form; multiple `<rect>` elements work but a single `<path>` recolors most
  reliably with GTK's symbolic processing.

## Things deliberately deferred

These are not bugs; they're the v1 scope line. Listed in README too.

- Per-DIMM memory via SMBIOS Type 17 — needs root, plan is a small pkexec
  helper binary.
- v4l2 ioctls for webcam capabilities (capture formats, resolutions).
- Live sensors view with sparklines and 1-second polling — provider exists
  as a snapshot; live update plumbing (`broadcast::channel`) is in the
  `DeviceProvider` trait but no implementation uses it yet.
- SMART for storage — would shell out to `smartctl --json` gated behind
  pkexec.
- Interactive device-manager mode (disable / eject / rebind drivers) — the
  `gdm-actions` trait is the slot for this; v1 ships `NoopActions`.

## Things explicitly considered and rejected

- **inxi-as-data-source.** Big Hardware Info (the closest existing project)
  uses this and has a 1315-line parser plus per-section fallbacks plus a
  "did inxi crash?" heuristic, and *still* shells out to lspci/lsusb/v4l2-ctl
  for missing data. We picked direct DBus + udev. See
  `design/data-source-comparison.html` for the full reasoning.
- **`fwupd-dbus` crate.** Slowly maintained, pins old zbus. We generate the
  proxy ourselves in `services/fwupd.rs`.
- **relm4.** Considered for the UI; raw gtk4-rs + libadwaita-rs is closer to
  GNOME Platform examples and plays nicer with `AdwNavigationView` push/pop.

## Pre-commit sanity

- `cargo build` should be warning-free. Suppress with `#[allow(dead_code)]`
  only when the symbol is wired up by a follow-up task.
- Don't commit `reference-big-hardware-info/` — it's a local clone of an
  unrelated GPL project for design reference; `.gitignore` excludes it.
- Don't commit `target/`, `.flatpak-builder/`, `build-dir/`, `repo/`.
