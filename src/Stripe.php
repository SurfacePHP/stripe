<?php

declare(strict_types=1);

namespace Surface\Stripe;

use InvalidArgumentException;
use Surface\Native;
use Surface\NativeRequest;

final class Stripe
{
    /** Present a server-created PaymentIntent. Never pass a Stripe secret API key. */
    public static function present(
        string $publishableKey,
        #[\SensitiveParameter] string $clientSecret,
        string $merchant,
        ?string $country = null,
        ?string $appleMerchantId = null,
    ): NativeRequest {
        if (!preg_match('/\Apk_(test|live)_[A-Za-z0-9]+\z/', $publishableKey)) {
            throw new InvalidArgumentException('Expected a Stripe publishable key.');
        }
        if (!preg_match('/\Api_[A-Za-z0-9]+_secret_[A-Za-z0-9_-]+\z/', $clientSecret)) {
            throw new InvalidArgumentException('Expected a PaymentIntent client secret.');
        }
        $merchant = trim($merchant);
        if ($merchant === '' || strlen($merchant) > 200 || preg_match('/[\x00-\x1f]/', $merchant)) {
            throw new InvalidArgumentException('Expected a merchant display name.');
        }
        if ($country !== null && !preg_match('/\A[A-Z]{2}\z/', $country)) {
            throw new InvalidArgumentException('Use an uppercase two-letter merchant country code.');
        }
        if ($appleMerchantId !== null && ($country === null ||
            !preg_match('/\Amerchant\.[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\z/', $appleMerchantId))) {
            throw new InvalidArgumentException('Apple Pay requires a merchant ID and country.');
        }
        $args = compact('publishableKey', 'clientSecret', 'merchant');
        if ($country !== null) $args['country'] = $country;
        if ($appleMerchantId !== null) $args['appleMerchantId'] = $appleMerchantId;
        return Native::request('stripe', 'present', $args);
    }
}
