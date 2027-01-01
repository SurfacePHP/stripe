package dev.surfacephp.plugins.stripe;

import android.app.Activity;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import dev.surfacephp.app.SurfacePlugin;
import java.nio.charset.StandardCharsets;
import java.util.UUID;
import java.util.function.Consumer;
import org.json.JSONException;
import org.json.JSONObject;

public final class Stripe implements SurfacePlugin {
    private boolean destroyed;

    // The Surface host is a plain Activity. Hand off to an internal ComponentActivity
    // using a random handle so a PaymentIntent secret never enters an Intent.
    static final class Session {
        final String id = UUID.randomUUID().toString();
        Stripe owner;
        CheckoutActivity presenter;
        JSONObject args;
        Consumer<JSONObject> done;
        final Handler main = new Handler(Looper.getMainLooper());
        final Runnable timeout = () -> finish("status_unknown");

        Session(Stripe owner, JSONObject args, Consumer<JSONObject> done) {
            this.owner = owner;
            this.args = args;
            this.done = done;
        }

        void finish(String error) {
            if (active != this) return;
            active = null;
            main.removeCallbacks(timeout);
            CheckoutActivity screen = presenter;
            Consumer<JSONObject> callback = done;
            done = null;
            owner = null;
            args = null;
            presenter = null;
            try {
                if (screen != null && !screen.isFinishing() && !screen.isDestroyed()) screen.finish();
            } finally {
                callback.accept(result(error));
            }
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

    private static boolean valid(JSONObject args) {
        if (!(args.opt("merchant") instanceof String) || !(args.opt("publishableKey") instanceof String)
                || !(args.opt("clientSecret") instanceof String)) return false;
        String name = args.optString("merchant");
        return !name.trim().isEmpty() && name.getBytes(StandardCharsets.UTF_8).length <= 200
                && !name.matches("(?s).*[\\x00-\\x1f].*")
                && args.optString("publishableKey").matches("pk_(test|live)_[A-Za-z0-9]+")
                && args.optString("clientSecret").matches("pi_[A-Za-z0-9]+_secret_[A-Za-z0-9_-]+")
                && (!args.has("country") || (args.opt("country") instanceof String
                    && args.optString("country").matches("[A-Z]{2}")));
    }

    @Override public void onHostDestroyed() {
        destroyed = true;
        // The sheet may already have submitted the intent. The backend must
        // reconcile the order before the app offers another payment.
        if (active != null && active.owner == this) active.finish("status_unknown");
    }

    @Override public void call(Activity host, String op, JSONObject args, Consumer<JSONObject> done) {
        if (destroyed) { done.accept(result("cancelled")); return; }
        if (!"present".equals(op)) { done.accept(result("unknown_operation")); return; }
        if (active != null) { done.accept(result("busy")); return; }
        if (!valid(args)) { done.accept(result("invalid_request")); return; }
        if (host.isFinishing() || host.isDestroyed() || !host.hasWindowFocus()) {
            done.accept(result("presentation_failed")); return;
        }
        Session session = new Session(this, args, done);
        active = session;
        session.main.postDelayed(session.timeout, 270000);
        try {
            host.startActivity(new Intent(host, CheckoutActivity.class).putExtra("session", session.id));
        } catch (RuntimeException | LinkageError error) {
            session.finish("presentation_failed");
        }
    }
}
