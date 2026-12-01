# Platform, privacy, and API contracts

Primary source: the current, unversioned [Core Bluetooth overview](https://developer.apple.com/documentation/corebluetooth).

- Core Bluetooth manager/peer/attribute classes are framework-owned. Use composition; Apple states that subclassing any Core Bluetooth class is unsupported and undefined.
- `NSBluetoothAlwaysUsageDescription` is required for Bluetooth access in apps linked on or after iOS 13. Add `NSBluetoothPeripheralUsageDescription` too when deployment supports iOS 12 or earlier. Verify the effective built target, not merely a source plist.
- A manager may act only after its state becomes `.poweredOn`. Treat authorization independently through `CBManager.authorization` where available.
- `CBCentralManager` is available across current Apple platforms, with per-symbol version differences. Check exact symbol availability at the deployment target.
- `CBPeripheralManager` advertising is unavailable on watchOS, tvOS, and visionOS even though some peripheral-manager symbols appear in shared headers/documentation.
- Core Bluetooth background execution modes are unsupported for iPad apps running on macOS.
- `startAdvertising` accepts only `CBAdvertisementDataLocalNameKey` and `CBAdvertisementDataServiceUUIDsKey`; Core Bluetooth sends them best-effort within platform limits.
- In iOS 26 and later, an app with an instantiated `CBManager` that starts a legitimate Live Activity before entering background can use foreground-equivalent Core Bluetooth privileges, including unfiltered scans and scanning with duplicate filtering disabled. This supplements rather than erases lifecycle, product eligibility, battery, and platform constraints.
- Core Bluetooth supports both LE and BR/EDR (Classic); Apple provides [Using Core Bluetooth Classic](https://developer.apple.com/documentation/corebluetooth/using-core-bluetooth-classic). This is not a general arbitrary BR/EDR profile API. Verify the device/profile/MFi/entitlement/platform contract before choosing it; otherwise use the documented framework such as External Accessory.
- Core Bluetooth exposes L2CAP channels, but logical PSM/framing/security/backpressure design belongs in `ble-protocol-stack`.
- Optional ranging is separate from this skill's BLE data workflow: see Apple's [Channel Sounding sample](https://developer.apple.com/documentation/corebluetooth/measuring-distance-between-devices-using-channel-sounding), documented for iOS 27/Xcode 27. It requires Channel Sounding-capable hardware (iPhone 17 or later in the sample), a Bluetooth 6.3 Channel Sounding peripheral, and AccessorySetupKit pairing; Simulator is unsupported. In that flow, initialize `CBCentralManager` only after pairing, and check `supports(.channelSounding)` only after the manager reaches `.poweredOn`. Follow the primary sample rather than inferring implementation from ordinary GATT APIs.

Use current symbol pages as the availability oracle. Treat the archived programming guide as background semantics/context where current pages do not replace it, not as an API-signature oracle.
