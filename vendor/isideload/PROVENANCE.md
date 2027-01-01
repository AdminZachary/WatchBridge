# isideload source

This directory contains a modified copy of the MIT-licensed
[isideload](https://github.com/nab138/isideload) crate by nab138, which iloader
uses for Apple ID sign-in, signing and installation. It is built from here as a
path dependency, so no other checkout is needed.

Base: `nab138/isideload` at `f6a4d5dba717d72fc2af63eaba26b27ba44116be`
(the revision the original iloader used before it moved to isideload 0.4).
Later upstream fixes ported here: app ID name normalization, retry on HTTP 429
from Apple's sign-in servers, `Connection: close` for sign-in requests, larger
AFC upload chunks and less frequent upload progress logging.

Changes made in this fork:

- Apple Watch companion signing and installation over RSD (`sideload/watch_install.rs`,
  `sideload/bundle.rs`, `sideload/install.rs`, `sideload/sideloader.rs`,
  `sideload/sign.rs`, `sideload/application.rs`). Watch companion support
  includes contributions by Data_C0re_ (Rzbck).
- Watch device registration (`dev/device_type.rs`, `dev/devices.rs`, `dev/app_ids.rs`).
- Certificate and signing identity policies (`sideload/cert_identity.rs`,
  `sideload/builder.rs`, `sideload/certificate_policy_tests.rs`).
- Non-interactive sign-in with saved credentials for automatic renewal
  (`auth/apple_account/noninteractive.rs`, `auth/apple_account.rs`,
  `auth/grandslam.rs`).
- Anisette endpoint normalization (`anisette/mod.rs`, `anisette/remote_v3`).

The crate source, its tests, manifest, upstream README and LICENSE are kept;
repository workflows and examples are not included. Keep LICENSE and this
attribution when updating the copy.

## WatchBridge follow-up (2026-11-12)

The remote anisette provider fetches public `client_info` and `user_agent` from
its already selected server rather than hard-coding a Mac identity. The GET
sends no account/provisioning data. Local synthetic HTTP tests cover identity
refresh, HTTP errors, malformed data and invalid headers. The user explicitly authorized `ani.jkcoxson.com` as the default for new
installations. Existing saved preferences are not overwritten. This is protocol adaptation, not
copied SideStore code; the original authorship and MIT license remain intact.

## WatchBridge follow-up (2026-11-15)

Apple rejects sign-ins with GrandSlam error -23782 ("A Mac with macOS version
10.13 or later is required") when the client identity claims an OS older than
it accepts; public anisette servers currently report `Mac OS X;10.12.6`, and
the check applies to a subset of accounts. Sign-ins go out with the identity
the anisette server reports; on -23782, GrandSlam retries the request once
with a caller-supplied fallback identity and keeps it for the session
(`auth/grandslam.rs`). The fallback uses upstream iLoader's macOS 27.0 claim
with the shipping RTM build `26A428`, and is to be dropped once servers report
an accepted identity themselves.

## WatchBridge local integration of PR #8 (2026-11-24)

Based on [seomin0610's Watch installation improvements](https://github.com/AdminZachary/WatchBridge/pull/8)
at `8fd51211be5fa9c716b381b7eef3ce3401cdf400`: directory checks for embedded
bundles, 32 KiB transfer chunks, Bluetooth pacing, a Wi-Fi forwarding preference,
bounded connection retries, and installation progress logging.

The local integration adds timeouts to USB and RSD setup/forwarding/cleanup,
typed retry classification, and pacing that includes socket write time. Only
connection setup is retried automatically; a transport failure after submitting
the installation is reported as unconfirmed and is not replayed. Confirmed apps
are skipped if setup for a later companion needs reconnecting. The existing
watchOS coordinator-rejection retry remains in place.

The final integration uses the tested `adaptive_unlimited` V2 sender as its
only policy. It starts without intentional pacing, backs off on sustained local
write pressure and recovers toward unpaced operation. Fixed pacing, the bounded
credit controller and their environment settings have been removed. There is no
preset rate ceiling or refill limiter. Requesting Wi-Fi does not confirm which
transport iOS actually uses. Local write timing does not measure downstream
buffer occupancy or Watch acknowledgements.

The progress-bar follow-up adds optional structured observers to the USB and
RSD installers. Existing callback APIs remain available. Transfer updates count
successfully written app-file bytes and are throttled; installation completion
is determined by the original protocol result. The installation-result watchdog
expires after three minutes without a change of progress or stage, rather than
imposing a total installation deadline.

The uncapped v2 controller follows slow-start/AIMD ideas from RFC 5681 with
application-specific timing. It estimates local I/O throughput over the last
32 writes, smooths ordinary write latency with an EWMA, and debounces isolated
stalls. Sustained/long stalls cause multiplicative backoff; recovery first grows
to a learned threshold and then uses additive increases. Stable windows with
headroom permit another unpaced probe. These observations are neither TCP ACKs
nor Watch delivery rates. Relevant background:
https://www.rfc-editor.org/rfc/rfc5681.html and
https://www.rfc-editor.org/rfc/rfc6298.html (smoothing only, not RTO behavior).

## WatchBridge sign-in compatibility

Interactive sign-in uses the identity override from
[iLoader v2.4.5](https://github.com/nab138/iloader/blob/v2.4.5/src-tauri/src/account.rs#L200-L212).
The provider still obtains the identity from the selected server when no override
is configured, including during automatic renewal. Both paths retain the existing
GrandSlam fallback for -23782.

Recovery follows the [isideload 0.6.3 provider](https://github.com/nab138/isideload/blob/72047a9617b06d4ffee584b74519adad62f8a870/isideload/src/anisette/remote_v3/mod.rs#L217-L223).
Only a get_headers error containing the exact -45061 code triggers one fresh
provisioning attempt and one new header request. This does not replay Apple
login or installation. Manual reset uses the active storage backend and the
existing WatchBridge anisette_state key.

The local candidate uses the five active presets from
[iLoader v2.4.5](https://github.com/nab138/iloader/blob/v2.4.5/src/pages/Settings.tsx#L38-L46).
WatchBridge defaults to new.ani.sidestore.io. Saved server choices and existing
renewal configurations are preserved. No automatic provider switching occurs.

## Authentication changes in 0.1.10

- [#35](https://github.com/AdminZachary/WatchBridge/pull/35) by @mgpjsmgs
  contributed GrandSlam metadata and state versioning.
- [#37](https://github.com/AdminZachary/WatchBridge/pull/37) by @zhou112200
  informed the investigation of sign-in failures. The final integration uses
  shared metadata and does not include repeated identity changes.
- Ported the shared GrandSlam headers, client data, state key and explicit
  resync challenge handling from [isideload 1.0.2](https://crates.io/crates/isideload/1.0.2)
  as used by iLoader 2.4.8. The base version of this fork is unchanged.
  Both login steps use refreshed client data after a successful resync.
  A sync challenge can trigger one retry per initial exchange. An ordinary
  authentication rejection alone never triggers a resync.
- Resync sends the challenge and provisioning identifiers to the selected
  Anisette provider. No other provider is contacted automatically. Older
  state keys are preserved for rollback.

## Sign-in error -20970 (2027-01-01)

Client name, bundle ID and serial number headers in `auth/grandslam.rs` follow upstream isideload
commit `be83b0a4c0cc904b95d255b6bbe7b6cd0f5e5e08` (1.0.4, used by iLoader 2.4.9).
