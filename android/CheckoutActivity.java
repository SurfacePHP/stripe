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
        session = getIntent() == null ? null : Stripe.find(getIntent().getStringExtra("session"));
        if (session == null || session.presenter != null) { finish(); return; }
        session.presenter = this;
        JSONObject args = session.args;
        String key = args.optString("publishableKey");
        try {
            PaymentConfiguration.init(getApplicationContext(), key);
            PaymentSheet sheet = new PaymentSheet.Builder(result -> {
                if (session.presenter != this) return;
                session.finish(result instanceof PaymentSheetResult.Completed ? null
                        : result instanceof PaymentSheetResult.Canceled ? "cancelled" : "payment_failed");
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
        } catch (RuntimeException | LinkageError error) {
            session.finish("presentation_failed");
        }
    }

    @Override protected void onDestroy() {
        if (session != null && session.presenter == this) {
            session.presenter = null;
            if (isFinishing()) session.finish("status_unknown");
        }
        super.onDestroy();
    }
}
