import UIKit
import StripePaymentSheet

@MainActor
@objc(SurfaceStripePresenter)
public final class Presenter: NSObject {
    private static var active: PaymentSheet?
    private static var generation = 0

    // Invalidate the reply without inferring a payment outcome or dismissing
    // a controller presented by a different part of the application.
    @objc public static func stopPending() {
        generation &+= 1
        active = nil
    }

    @objc(presentFrom:arguments:completion:)
    public static func present(from host: UIViewController, arguments: NSDictionary,
                               completion: @escaping (String?, String?) -> Void) {
        guard active == nil, host.presentedViewController == nil else {
            completion(nil, "busy")
            return
        }
        guard let key = arguments["publishableKey"] as? String,
              key.hasPrefix("pk_test_") || key.hasPrefix("pk_live_"),
              let secret = arguments["clientSecret"] as? String,
              secret.hasPrefix("pi_"), secret.contains("_secret_"),
              let merchant = arguments["merchant"] as? String, !merchant.isEmpty else {
            completion(nil, "invalid_request")
            return
        }
        var config = PaymentSheet.Configuration()
        config.apiClient = .init(publishableKey: key)
        config.merchantDisplayName = merchant
        if let id = arguments["appleMerchantId"] as? String {
            guard let country = arguments["country"] as? String, country.count == 2,
                  id.hasPrefix("merchant.") else {
                completion(nil, "invalid_request")
                return
            }
            config.applePay = .init(merchantId: id, merchantCountryCode: country)
        }
        let sheet = PaymentSheet(paymentIntentClientSecret: secret, configuration: config)
        generation &+= 1
        let handle = generation
        active = sheet
        sheet.present(from: host) { result in
            guard generation == handle else { return }
            stopPending()
            switch result {
            case .completed: completion("completed", nil)
            case .canceled: completion(nil, "cancelled")
            case .failed: completion(nil, "payment_failed")
            @unknown default: completion(nil, "status_unknown")
            }
        }
    }
}
