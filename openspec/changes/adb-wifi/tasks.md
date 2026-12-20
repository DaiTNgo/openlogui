## 1. Spike

- [ ] 1.1 Android 11 and 16 emulators and one phone: the QR text Android Studio shows and the `_adb-tls-pairing` service name the phone advertises after scanning; pair with it through `adb pair`; record `host:mdns:services` bytes under `crates/log_core/src/adb/testdata/`
- [ ] 1.2 `tcpip:5555` on an Android 10 emulator and a phone: the bytes returned, how long until `host:connect` succeeds; the Wi-Fi address from `ip -f inet addr show wlan0` and `ip route get 1.1.1.1` on a few ROMs
- [ ] 1.3 `host:mdns:check` with mDNS on and off (`ADB_MDNS=0`)

## 2. log_core

- [x] 2.1 `adb/pair.rs`: QR text, random name and password, wait for the pairing service, pair; fake-server test; the password is absent from every log line
- [x] 2.2 `adb/tcpip.rs`: Wi-Fi address, `tcpip:`, connect and wait; fake-server tests incl. no Wi-Fi address
- [x] 2.3 `adb/devices.rs`: pick the only USB device / emulator; none, one, several; tests
- [x] 2.4 `adb/status.rs` (or with `adb-server`'s): `host:mdns:check`

## 3. log_nsh

- [x] 3.1 `device/mod.rs`, `store.rs`: `adb_any`; reading old Devices unchanged; tests
- [x] 3.2 `device/adb.rs`: reach order with `adb_any`; "Which one?" in the connect steps; status bar naming the phone; Break on another phone and no resume by time across phones; `FakeRemote` tests
- [x] 3.3 `devices/settings.rs`: four-way Enter by hand; Pair with QR code… dialog with a drawn QR code; Switch to Wi-Fi with its steps and result; the mDNS sentence; the port 5555 note
- [x] 3.4 The ADB Device tab: Switch to Wi-Fi next to the Logcat panel while connected over USB
- [x] 3.5 Tests in `tests/devices_adb_wifi.rs` (its own binary, as the config folder and the fake are per process): the four choices, the names, the notes

## 4. Docs and manual checks

- [x] 4.1 `CONTEXT.md` **Device** (any USB device, any emulator)
- [ ] 4.2 Manual: pair a phone by QR; Switch to Wi-Fi on an Android 10 device and unplug; any-usb with two phones and with a swap
