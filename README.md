# SurfacePHP Stripe

Development package for Stripe PaymentSheet in custom Android and iOS builds.
Use it for eligible goods and services. Follow each store's billing rules
for digital products. Surface Go does not include the native SDKs.

```sh
composer config repositories.stripe vcs https://github.com/SurfacePHP/stripe.git
composer require surfacephp/stripe:dev-main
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

For Apple Pay, configure a merchant ID, payment processing certificate via
Stripe, Apple Pay capability, matching provisioning profile and
`com.apple.developer.in-app-payments` entitlement. Pass the same identifier
and your merchant country. Omit `appleMerchantId` to disable Apple Pay.

## Checks

Run `php tests/contract.php /path/to/surface/autoload.php` for the PHP contract
with a fake host. Before publishing, test Stripe test-mode success, cancellation,
decline, authentication, app restart, delayed webhooks and both wallets on
supported devices. The Swift bridge requires macOS validation.
