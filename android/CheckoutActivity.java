package dev.surfacephp.plugins.stripe;

import android.os.Bundle;
import androidx.activity.ComponentActivity;
import com.stripe.android.PaymentConfiguration;
import com.stripe.android.paymentsheet.PaymentSheet;
import com.stripe.android.paymentsheet.PaymentSheetResult;
import org.json.JSONObject;

public final class CheckoutActivity extends ComponentActivity {
    private Stripe.Session session;

    @Override protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        session = Stripe.find(getIntent().getStringExtra("session"));
        if (session == null) { finish(); return; }
        JSONObject args = session.args;
        String key = args.optString("publishableKey");
        try {
            PaymentConfiguration.init(getApplicationContext(), key);
            PaymentSheet sheet = new PaymentSheet.Builder(result -> {
                session.finish(result instanceof PaymentSheetResult.Completed ? null
                        : result instanceof PaymentSheetResult.Canceled ? "cancelled" : "payment_failed");
                finish();
            }).build(this);
            if (saved != null) return; // ActivityResultRegistry restores the existing presentation.
            PaymentSheet.Configuration.Builder config =
                    new PaymentSheet.Configuration.Builder(args.optString("merchant"));
            if (args.has("country")) {
                config.googlePay(new PaymentSheet.GooglePayConfiguration(
                        key.startsWith("pk_test_") ? PaymentSheet.GooglePayConfiguration.Environment.Test
                                : PaymentSheet.GooglePayConfiguration.Environment.Production,
                        args.optString("country")));
            }
            sheet.presentWithPaymentIntent(args.optString("clientSecret"), config.build());
        } catch (RuntimeException error) {
            session.finish("presentation_failed");
            finish();
        }
    }

    @Override protected void onDestroy() {
        if (isFinishing() && session != null) session.finish("status_unknown");
        super.onDestroy();
    }
}
