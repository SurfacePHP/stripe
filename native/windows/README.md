Desktop uses the system browser and your existing trusted HTTPS backend. Compile with `SURFACE_STRIPE_ORIGIN=https://your.example.org` and install this build only in your own app. A backend implementing the following endpoints is required; no provider secret belongs in the client.

* POST `/surface/stripe/start` receives JSON `{operation,arguments}` from the PHP call. Validate the operation and bind it to an existing user-initiated server session. Respond with two distinct random 32-byte base64url strings `{launch,poll}` (five-minute TTL).
* GET `/surface/stripe/open/{launch}` exchanges the single-use code for the browser session. Strip it by redirecting immediately; use no-store, no-referrer, HTTPS, and redact sensitive paths and bodies from logs. Show the user what they are approving.
* POST `/surface/stripe/status` with bearer `poll` returns `{state}`: pending, cancelled, failed or completed. Consume completed results once. Never accept a browser redirect as proof of success. The client waits up to five minutes and reports `status_unknown` on lost responses.

Use Stripe Payment Element on your hosted page for the original PaymentIntent. Match the client secret to the server-created order, amount, currency and authenticated customer. Confirm completion via the Stripe API or verified webhook. Never put the intent secret in a URL. Native Apple Pay options are unsupported.

Build with `cargo build --release --manifest-path native/windows/Cargo.toml`. Install the library in the SDK plugin cache for this target.
