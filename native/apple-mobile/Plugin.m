#import "SurfaceApplePlugin.h"

#if TARGET_OS_IOS
@protocol StripePresenter <NSObject>
+ (void)presentFrom:(UIViewController *)host arguments:(NSDictionary *)args completion:(SurfaceCompletion)done;
@end
#endif

SURFACE_APPLE_PLUGIN(stripe, ^(NSString *op, NSDictionary *args, SurfaceCompletion done) {
#if TARGET_OS_IOS
    if (![op isEqualToString:@"present"]) { done(nil, @"unknown_operation"); return; }
    UIViewController *host = surface_apple_presenter();
    if (!host.view.window) { done(nil, @"no_presenter"); return; }
    NSURL *url = [NSBundle.mainBundle.privateFrameworksURL URLByAppendingPathComponent:@"SurfaceStripe.framework"];
    NSBundle *bundle = [NSBundle bundleWithURL:url];
    if (![bundle load]) { done(nil, @"missing_stripe_framework"); return; }
    Class<StripePresenter> presenter = (Class<StripePresenter>)[bundle classNamed:@"SurfaceStripePresenter"];
    if (![presenter respondsToSelector:@selector(presentFrom:arguments:completion:)]) {
        done(nil, @"invalid_stripe_framework"); return;
    }
    [presenter presentFrom:host arguments:args completion:done];
#else
    done(nil, @"unsupported_platform");
#endif
})
