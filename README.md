<p align="center">
  <a href="https://github.com/SurfacePHP/surface"><img src="docs/banner.svg" alt="SurfacePHP Stripe" width="100%"></a>
</p>

<p align="center"><strong>Stripe PaymentSheet, Google Pay and Apple Pay for SurfacePHP</strong></p>

<p align="center"><a href="LICENSE">MIT</a> · <a href="https://opencollective.com/surfacephp">Sponsor SurfacePHP</a></p>

Plugin for Stripe PaymentSheet in custom Android and iOS builds.
Use it for eligible goods and services. Follow each store's billing rules
for digital products. Surface Go does not include the native SDKs.

```sh
# Run inside your project with the private catalog configured.
surface plugin add stripe
```

## Payment flow

Your authenticated backend calculates the order amount and currency, creates
a PaymentIntent with an idempotency key for that order, and returns its client
secret over HTTPS. Keep Stripe secret API keys and webhook secrets on the server.
Do not log client secrets, include them in URLs or commit them to the app.
Use card payments initially. Redirect-based methods requiring a custom return
URL and saved payment methods are outside this version.

```php
use Surface\Stripe\Stripe;

Stripe::present(
    publishableKey: $publishableKey,
    clientSecret: $intentClientSecret,
    merchant: 'Example Shop',
    country: 'US',
    appleMerchantId: 'merchant.com.example.shop',
)->then($refreshOrder, $handleError);
```

Use closures. The success callback receives `completed` when the sheet finishes.
It does **not** authorize fulfillment. Verify Stripe webhook signatures on your
server, match the PaymentIntent, amount and currency to the order, and fulfill
only once after `payment_intent.succeeded`. Fetch order status on resume or
`status_unknown` before retrying. Handle `cancelled`, `busy`, `payment_failed`
and presentation errors as well as synchronous exceptions.

## Android

Use SurfacePHP 0.5.0+, Gradle 8.14.5 and JDK 17 or 21. The builder resolves
Stripe PaymentSheet. `checkout.aar` contains only `AndroidManifest.xml`;
rebuild with `zip -Xq checkout.aar AndroidManifest.xml`. The non-exported
activity hosts the sheet. Supplying `country` enables Google Pay for eligible
devices. Test keys select the test environment. Complete Google Pay production
onboarding before using live keys. Omit both wallet options for card-only use.

Rebuild the Android app on upgrade. Call `present()` while the app window
has focus. If the presenter cannot open, handle `presentation_failed` and
wait until the app is active. Rotation reattaches the original sheet. Closing
the host during checkout or reaching the 270-second deadline reports
`status_unknown`. After a process restart, recover from your server's order
record. Never retry automatically or interpret a timeout as a declined payment.

## iOS

The Surface builder compiles Objective-C plugins. PaymentSheet requires Swift,
so this package includes a Swift framework built separately on macOS using
Xcode with Swift 6.1+ and XcodeGen. Build a `.app` first. Run the following
before archiving, using a **new** output path:

```sh
bash vendor/surfacephp/stripe/ios/embed.sh /path/to/SurfacePHP.app /path/to/Shop.app
```

The script builds Stripe iOS 27.1.0 through Swift Package Manager, embeds the
bridge and resources in a copy, signs it and verifies its signature. Device
builds need the original embedded profile, `APPLE_SIGN_IDENTITY` and
`APPLE_ENTITLEMENTS`. Use the resulting app for installation or packaging.
Without this step the plugin reports `missing_stripe_framework`.

Rebuild the framework with the updated host. Only one presentation can be
pending. The iOS bridge returns `status_unknown` at 270 seconds or on an
unrecognized result. A terminating host returns `host_closed`. Both require
checking order status with your server; neither proves the user cancelled.
The bridge ignores late sheet replies and never dismisses unrelated UI.

For Apple Pay, configure a merchant ID, payment processing certificate via
Stripe, Apple Pay capability, matching provisioning profile and
`com.apple.developer.in-app-payments` entitlement. Pass the same identifier
and your merchant country. Omit `appleMerchantId` to disable Apple Pay.

## Checks

Run `php tests/contract.php /path/to/surface/autoload.php` for the PHP contract
with a fake host. Before publishing, test Stripe test-mode success, cancellation,
decline, authentication, app restart, delayed webhooks and both wallets on
supported devices. The Swift bridge requires macOS validation.


## Desktop support

Desktop uses the system browser and your existing trusted HTTPS backend.
Set `SURFACE_STRIPE_ORIGIN=https://your.example.org` for `surface run` and
`surface build`. An explicit port is allowed. The SDK packages this origin
beside the prebuilt library. A custom Cargo build can still pin the origin;
a conflicting app setting fails. For an internal CA, optionally set
`SURFACE_STRIPE_CA_FILE` to an absolute path to one public CA certificate in
PEM format at build time. The browser needs its own trusted connection.
Sign the application and protect the plugin directory. Omit `appleMerchantId`
on desktop. A backend implementing the following endpoints is required;
keep all provider secrets on the server.

* POST `/surface/stripe/start` receives JSON `{operation,arguments}` from the PHP call. Validate the operation and bind it to an existing user-initiated server session. Respond with two distinct random 32-byte base64url strings `{launch,poll}` (five-minute TTL).
* GET `/surface/stripe/open/{launch}` exchanges the single-use code for the browser session. Strip it by redirecting immediately; use no-store, no-referrer, HTTPS, and redact sensitive paths and bodies from logs. Show the user what they are approving.
* POST `/surface/stripe/status` with bearer `poll` returns `{state}`: pending, cancelled, failed or completed. Consume completed results once. Never accept a browser redirect as proof of success. The client waits up to five minutes and reports `status_unknown` on lost responses.

Use Stripe Payment Element on your hosted page for the original PaymentIntent. Match the client secret to the server-created order, amount, currency and authenticated customer. Confirm completion via the Stripe API or verified webhook. Never put the intent secret in a URL. Native Apple Pay options are unsupported.
