#import "SurfaceApplePlugin.h"

#if TARGET_OS_IOS
#define SurfacePendingOperation SurfaceStripeCheckout
#include "../apple-operation.h"
@protocol StripePresenter <NSObject>
+ (void)presentFrom:(UIViewController *)host arguments:(NSDictionary *)args completion:(SurfaceCompletion)done;
@optional
+ (void)stopPending;
@end
static __weak SurfaceStripeCheckout *active;

static BOOL validCheckout(NSDictionary *args) {
    NSString *merchant = args[@"merchant"];
    return surfaceText(merchant, 200) &&
        [merchant rangeOfCharacterFromSet:NSCharacterSet.controlCharacterSet].location == NSNotFound &&
        surfaceMatches(args[@"publishableKey"], @"\\Apk_(test|live)_[A-Za-z0-9]+\\z") &&
        surfaceMatches(args[@"clientSecret"], @"\\Api_[A-Za-z0-9]+_secret_[A-Za-z0-9_-]+\\z") &&
        (!args[@"country"] || surfaceMatches(args[@"country"], @"\\A[A-Z]{2}\\z")) &&
        (!args[@"appleMerchantId"] || (args[@"country"] &&
         surfaceMatches(args[@"appleMerchantId"], @"\\Amerchant\\.[A-Za-z0-9-]+(?:\\.[A-Za-z0-9-]+)*\\z")));
}
#endif

SURFACE_APPLE_PLUGIN(stripe, ^(NSString *op, NSDictionary *args, SurfaceCompletion done) {
#if TARGET_OS_IOS
    if (![op isEqualToString:@"present"]) { done(nil, @"unknown_operation"); return; }
    if (active && !active.closed) { done(nil, @"busy"); return; }
    if (!validCheckout(args)) { done(nil, @"invalid_request"); return; }
    UIViewController *host = surface_apple_presenter();
    if (!host.view.window) { done(nil, @"no_presenter"); return; }
    SurfaceStripeCheckout *request = [SurfaceStripeCheckout begin:^(id value, NSString *error) {
        if (!error && ![value isEqual:@"completed"]) error = @"status_unknown";
        done(error ? nil : value, error);
    } seconds:270 timeout:@"status_unknown"];
    active = request;
    @try {
        NSURL *url = [NSBundle.mainBundle.privateFrameworksURL URLByAppendingPathComponent:@"SurfaceStripe.framework"];
        NSBundle *bundle = url ? [NSBundle bundleWithURL:url] : nil;
        if (![bundle load]) { [request resolve:nil error:@"missing_stripe_framework"]; return; }
        Class<StripePresenter> presenter = (Class<StripePresenter>)[bundle classNamed:@"SurfaceStripePresenter"];
        if (![presenter respondsToSelector:@selector(presentFrom:arguments:completion:)]) {
            [request resolve:nil error:@"invalid_stripe_framework"]; return;
        }
        request.onStop = ^{
            if ([presenter respondsToSelector:@selector(stopPending)]) [presenter stopPending];
        };
        [presenter presentFrom:host arguments:args completion:request.callback];
    } @catch (NSException *exception) {
        [request abort:@"status_unknown"];
    }
#else
    done(nil, @"unsupported_platform");
#endif
})
