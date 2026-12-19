<?php

declare(strict_types=1);

use Surface\NativePluginException;
use Surface\NativeRequest;
use Surface\Stripe\Stripe;

require ($argv[1] ?? dirname(__DIR__) . '/vendor/autoload.php');
require_once dirname(__DIR__) . '/src/Stripe.php';

function surface_native_call(string $plugin, string $operation, string $payload): string
{
    global $calls, $error;
    if ($plugin !== 'stripe') {
        throw new LogicException('Wrong Stripe plugin ID');
    }
    if ($operation === 'poll') {
        return $error
            ? json_encode(['ok' => false, 'error' => $error])
            : '{"ok":true,"value":{"done":true,"value":"completed"}}';
    }
    if ($operation !== 'present') {
        throw new LogicException('Unexpected operation');
    }
    $calls[] = json_decode($payload, true, flags: JSON_THROW_ON_ERROR);
    return '{"ok":true,"value":{"request":"sheet"}}';
}

$key = 'pk_test_fixture';
$secret = 'pi_demo_secret_fixture';
$calls = [];
foreach ([
    ['sk_test_fixture', $secret, 'Shop'],
    [$key, 'seti_demo_secret_fixture', 'Shop'],
    [$key, $secret, ' '],
    [$key, $secret, 'Shop', 'usa'],
    [$key, $secret, 'Shop', null, 'merchant.example'],
    [$key, $secret, 'Shop', 'US', 'example'],
] as $invalid) {
    try {
        Stripe::present(...$invalid);
        throw new LogicException('Accepted invalid request');
    } catch (InvalidArgumentException $exception) {
        if (str_contains($exception->getMessage(), $secret)) {
            throw new LogicException('Leaked client secret');
        }
    }
}
if ($calls !== []) {
    throw new LogicException('Invalid request reached the host');
}
$expected = ['publishableKey' => $key, 'clientSecret' => $secret, 'merchant' => 'Shop'];
foreach ([null, 'cancelled', 'payment_failed', 'status_unknown'] as $error) {
    $actual = null;
    Stripe::present($key, $secret, 'Shop', 'US', 'merchant.example')->then(
        function ($value) use (&$actual) { $actual = $value; },
        function (NativePluginException $failure) use (&$actual) { $actual = $failure->reason; },
    );
    NativeRequest::tick();
    if ($actual !== ($error ?? 'completed') ||
        array_pop($calls) !== $expected + ['country' => 'US', 'appleMerchantId' => 'merchant.example']) {
        throw new LogicException('Unexpected PaymentSheet response or wallet configuration');
    }
}
Stripe::present($key, $secret, 'Shop');
if (array_pop($calls) !== $expected) {
    throw new LogicException('Wallet must be optional');
}
echo "Stripe PHP contract passed\n";
