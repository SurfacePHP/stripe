package dev.surfacephp.plugins.stripe;

import android.app.Activity;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import dev.surfacephp.app.SurfacePlugin;
import java.util.UUID;
import java.util.function.Consumer;
import org.json.JSONException;
import org.json.JSONObject;

public final class Stripe implements SurfacePlugin {
    // The Surface host is a plain Activity. Hand off to an internal ComponentActivity
    // using a random handle so a PaymentIntent secret never enters an Intent.
    static final class Session {
        final String id = UUID.randomUUID().toString();
        final JSONObject args;
        final Consumer<JSONObject> done;
        final Handler main = new Handler(Looper.getMainLooper());
        final Runnable timeout = () -> finish("status_unknown");

        Session(JSONObject args, Consumer<JSONObject> done) {
            this.args = args;
            this.done = done;
        }

        void finish(String error) {
            if (active != this) return;
            active = null;
            main.removeCallbacks(timeout);
            done.accept(result(error));
        }
    }

    private static Session active;

    static Session find(String id) {
        return active != null && active.id.equals(id) ? active : null;
    }

    private static JSONObject result(String error) {
        try {
            return error == null ? new JSONObject().put("ok", true).put("value", "completed")
                    : new JSONObject().put("ok", false).put("error", error);
        } catch (JSONException impossible) {
            throw new AssertionError(impossible);
        }
    }

    @Override public void call(Activity host, String op, JSONObject args, Consumer<JSONObject> done) {
        if (!"present".equals(op)) { done.accept(result("unknown_operation")); return; }
        if (active != null) { done.accept(result("busy")); return; }
        if (!args.optString("publishableKey").matches("pk_(test|live)_[A-Za-z0-9]+")
                || !args.optString("clientSecret").matches("pi_[A-Za-z0-9]+_secret_[A-Za-z0-9_-]+")
                || args.optString("merchant").trim().isEmpty()
                || (args.has("country") && !args.optString("country").matches("[A-Z]{2}"))) {
            done.accept(result("invalid_request")); return;
        }
        Session session = new Session(args, done);
        active = session;
        session.main.postDelayed(session.timeout, 270000);
        try {
            host.startActivity(new Intent(host, CheckoutActivity.class).putExtra("session", session.id));
        } catch (RuntimeException error) {
            session.finish("presentation_failed");
        }
    }
}
