package com.smg2.android;

import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.drawable.GradientDrawable;
import android.util.SparseIntArray;
import android.view.MotionEvent;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * On-screen remote for Super Mario Galaxy 2. It draws the controls over the game and sends their
 * state to the runtime (sb4_input::touch). Positions are fractions of the screen, so they keep
 * their place on any screen, ultrawide included. The player can move, resize and fade each control.
 *
 * A finger on empty screen always points the Wii Remote (no button to turn it on). The camera pad
 * turns the camera: pushed left, right, up or down. Both work at any time, as in GalaxyMobile.
 */
public class TouchOverlay extends View {

    // Bits of sb4_input::button (crates/input/src/lib.rs).
    static final int A = 1, B = 2, PLUS = 1 << 4, MINUS = 1 << 5, UP = 1 << 7, DOWN = 1 << 8,
            LEFT = 1 << 9, RIGHT = 1 << 10, Z = 1 << 11, C = 1 << 12;

    private static final int JOY = 0, BTN_A = 1, BTN_B = 2, BTN_C = 3, BTN_Z = 4, PLUS_C = 5,
            MINUS_C = 6, SHAKE_C = 7, CAM = 8, COUNT = 9;
    private static final String[] IDS = {"joy", "a", "b", "c", "z", "plus", "minus", "shake", "cam"};
    private static final String[] LABELS = {"Stick", "A", "B", "C", "Z", "+", "-", "Shake", "Camera"};
    // Defaults as fractions of the screen (center x, center y). The first four are the mockup's layout.
    private static final float[] DEF_X = {0.125f, 0.865f, 0.82f, 0.72f, 0.88f, 0.94f, 0.84f, 0.60f, 0.40f};
    private static final float[] DEF_Y = {0.76f, 0.80f, 0.61f, 0.62f, 0.65f, 0.12f, 0.12f, 0.86f, 0.78f};
    // Size as a fraction of the shorter screen side, at scale 1.
    private static final float[] BASE = {0.32f, 0.19f, 0.15f, 0.15f, 0.14f, 0.10f, 0.10f, 0.24f, 0.20f};
    // The camera pad has no picture: it is drawn (see drawCamPad).
    private static final int[] RES = {
            R.drawable.joystick, R.drawable.btn_a, R.drawable.btn_b, R.drawable.btn_c, R.drawable.btn_z,
            R.drawable.btn_plus, R.drawable.btn_minus, R.drawable.btn_shake, 0};

    // How far the finger must go from the camera pad's center, as a share of its width, to turn the camera.
    private static final float CAMERA_DEAD = 0.2f;
    private static final float STICK_DEAD = 0.15f;

    private final SharedPreferences prefs;
    private final float density;
    private final float[] cx = new float[COUNT];
    private final float[] cy = new float[COUNT];
    private final float[] scale = new float[COUNT];
    private final float[] alpha = new float[COUNT];
    private final Bitmap[] bitmaps = new Bitmap[COUNT];
    private final float[] aspect = new float[COUNT];

    // Pointer id -> control it is pressing.
    private final SparseIntArray pointerControl = new SparseIntArray();
    private int joyPointer = -1;
    private float joyX, joyY;

    // The finger on the camera pad, and the directions it is pushed toward (LEFT, RIGHT, UP, DOWN bits).
    private int camPointer = -1;
    private int cameraBits;

    // The finger on empty screen points the Wii Remote. It stays where it was when the finger lifts,
    // once it has been put on the screen (pointerValid).
    private int pointerPointer = -1;
    private float pointerX, pointerY;
    private boolean pointerValid;
    private final Path arrowPath = new Path();

    private boolean editing;
    private int dragControl = -1;
    private int dragPointer = -1;
    private float lastX, lastY;
    private int selected = BTN_A;
    private LinearLayout panel;

    // What was last sent, so only changes go to the runtime.
    private int lastButtons = -1;
    private boolean lastShake;
    private float lastSx, lastSy, lastPx, lastPy;
    private boolean lastHas;

    private final RectF tmp = new RectF();
    private final Path circlePath = new Path();
    private final Paint bitmapPaint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final Paint fillPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint ringPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint textPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint selectPaint = new Paint(Paint.ANTI_ALIAS_FLAG);

    public TouchOverlay(Context context) {
        super(context);
        density = context.getResources().getDisplayMetrics().density;
        prefs = context.getSharedPreferences("touch_layout", Context.MODE_PRIVATE);
        for (int c = 0; c < COUNT; c++) {
            bitmaps[c] = RES[c] == 0 ? null : BitmapFactory.decodeResource(context.getResources(), RES[c]);
            aspect[c] = bitmaps[c] == null ? 1f : bitmaps[c].getHeight() / (float) bitmaps[c].getWidth();
        }
        loadAll();

        ringPaint.setStyle(Paint.Style.STROKE);
        ringPaint.setStrokeWidth(dp(2));
        fillPaint.setStyle(Paint.Style.FILL);
        textPaint.setColor(Color.WHITE);
        textPaint.setTextAlign(Paint.Align.CENTER);
        textPaint.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        selectPaint.setStyle(Paint.Style.STROKE);
        selectPaint.setStrokeWidth(dp(2));
        selectPaint.setColor(Color.YELLOW);
    }

    // ---- Layout persistence ------------------------------------------------------------

    private void loadAll() {
        for (int c = 0; c < COUNT; c++) {
            cx[c] = prefs.getFloat(IDS[c] + ".x", DEF_X[c]);
            cy[c] = prefs.getFloat(IDS[c] + ".y", DEF_Y[c]);
            scale[c] = prefs.getFloat(IDS[c] + ".s", 1f);
            alpha[c] = prefs.getFloat(IDS[c] + ".a", 0.8f);
        }
    }

    private void saveAll() {
        SharedPreferences.Editor e = prefs.edit();
        for (int c = 0; c < COUNT; c++) {
            putControl(e, c);
        }
        e.apply();
    }

    private void saveOne(int c) {
        SharedPreferences.Editor e = prefs.edit();
        putControl(e, c);
        e.apply();
    }

    private void putControl(SharedPreferences.Editor e, int c) {
        e.putFloat(IDS[c] + ".x", cx[c])
                .putFloat(IDS[c] + ".y", cy[c])
                .putFloat(IDS[c] + ".s", scale[c])
                .putFloat(IDS[c] + ".a", alpha[c]);
    }

    private void resetAll() {
        prefs.edit().clear().apply();
        loadAll();
        invalidate();
    }

    // ---- Geometry ----------------------------------------------------------------------

    private RectF rectOf(int c, RectF out) {
        float minSide = Math.min(getWidth(), getHeight());
        float w = BASE[c] * minSide * scale[c];
        float h = w * aspect[c];
        float x = cx[c] * getWidth();
        float y = cy[c] * getHeight();
        out.set(x - w / 2f, y - h / 2f, x + w / 2f, y + h / 2f);
        return out;
    }

    private RectF gearRect() {
        float m = dp(8);
        return new RectF(m, m, m + dp(44), m + dp(44));
    }

    // The control under (x, y), or -1. Where two overlap, the one whose center is nearer wins.
    private int hit(float x, float y) {
        int best = -1;
        float bestD = Float.MAX_VALUE;
        for (int c = 0; c < COUNT; c++) {
            RectF r = rectOf(c, tmp);
            if (!r.contains(x, y)) {
                continue;
            }
            float dx = x - r.centerX(), dy = y - r.centerY();
            float d = dx * dx + dy * dy;
            if (d < bestD) {
                bestD = d;
                best = c;
            }
        }
        return best;
    }

    private float clamp(float v) {
        return Math.max(0.02f, Math.min(0.98f, v));
    }

    // ---- Input -------------------------------------------------------------------------

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        int action = e.getActionMasked();
        switch (action) {
            case MotionEvent.ACTION_DOWN:
            case MotionEvent.ACTION_POINTER_DOWN: {
                int i = e.getActionIndex();
                onDown(e.getPointerId(i), e.getX(i), e.getY(i));
                return true;
            }
            case MotionEvent.ACTION_MOVE:
                for (int i = 0; i < e.getPointerCount(); i++) {
                    onMove(e.getPointerId(i), e.getX(i), e.getY(i));
                }
                return true;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP:
                onUp(e.getPointerId(e.getActionIndex()));
                return true;
            case MotionEvent.ACTION_CANCEL:
                releaseAll();
                return true;
            default:
                return false;
        }
    }

    private void onDown(int id, float x, float y) {
        if (editing) {
            int c = hit(x, y);
            if (c >= 0) {
                selected = c;
                dragControl = c;
                dragPointer = id;
                lastX = x;
                lastY = y;
            }
            invalidate();
            return;
        }
        if (gearRect().contains(x, y)) {
            setEditing(true);
            return;
        }
        int c = hit(x, y);
        if (c == JOY) {
            joyPointer = id;
            pointerControl.put(id, JOY);
            updateJoy(x, y);
        } else if (c == CAM) {
            camPointer = id;
            pointerControl.put(id, CAM);
            updateCamPad(x, y);
        } else if (c >= 0) {
            pointerControl.put(id, c);
        } else {
            // Empty screen: the finger points the Wii Remote, at any time.
            pointerPointer = id;
            pointerX = x;
            pointerY = y;
            pointerValid = true;
        }
        sendState();
        invalidate();
    }

    private void onMove(int id, float x, float y) {
        if (editing) {
            if (dragControl >= 0 && id == dragPointer) {
                cx[dragControl] = clamp(cx[dragControl] + (x - lastX) / getWidth());
                cy[dragControl] = clamp(cy[dragControl] + (y - lastY) / getHeight());
                lastX = x;
                lastY = y;
                invalidate();
            }
            return;
        }
        if (id == joyPointer) {
            updateJoy(x, y);
        }
        if (id == pointerPointer) {
            pointerX = x;
            pointerY = y;
        }
        if (id == camPointer) {
            updateCamPad(x, y);
        }
        sendState();
        invalidate();
    }

    private void onUp(int id) {
        if (editing) {
            if (id == dragPointer) {
                dragControl = -1;
                dragPointer = -1;
                saveAll();
            }
            return;
        }
        pointerControl.delete(id);
        if (id == joyPointer) {
            joyPointer = -1;
            joyX = 0f;
            joyY = 0f;
        }
        if (id == pointerPointer) {
            pointerPointer = -1;
        }
        if (id == camPointer) {
            camPointer = -1;
            cameraBits = 0;
        }
        sendState();
        invalidate();
    }

    // The stick reads where the finger is inside the stick, from its center; the runtime wants y up.
    private void updateJoy(float x, float y) {
        RectF r = rectOf(JOY, tmp);
        float half = r.width() / 2f;
        float dx = (x - r.centerX()) / half;
        float dy = (y - r.centerY()) / half;
        float len = (float) Math.sqrt(dx * dx + dy * dy);
        if (len > 1f) {
            dx /= len;
            dy /= len;
        }
        if (len < STICK_DEAD) {
            dx = 0f;
            dy = 0f;
        }
        joyX = dx;
        joyY = -dy;
    }

    // The camera pad: the directions the finger is pushed toward, from its center.
    private void updateCamPad(float x, float y) {
        RectF r = rectOf(CAM, tmp);
        float dead = r.width() * CAMERA_DEAD;
        float dx = x - r.centerX();
        float dy = y - r.centerY();
        int bits = 0;
        if (dx < -dead) bits |= LEFT;
        if (dx > dead) bits |= RIGHT;
        if (dy < -dead) bits |= UP;
        if (dy > dead) bits |= DOWN;
        cameraBits = bits;
    }

    private void releaseAll() {
        pointerControl.clear();
        joyPointer = -1;
        joyX = 0f;
        joyY = 0f;
        camPointer = -1;
        cameraBits = 0;
        pointerPointer = -1;
        sendState();
        invalidate();
    }

    // Sends the combined state of everything pressed, only when it changes.
    private void sendState() {
        if (getWidth() == 0 || editing) {
            return;
        }
        int buttons = cameraBits;
        boolean shake = false;
        for (int i = 0; i < pointerControl.size(); i++) {
            switch (pointerControl.valueAt(i)) {
                case BTN_A: buttons |= A; break;
                case BTN_B: buttons |= B; break;
                case BTN_C: buttons |= C; break;
                case BTN_Z: buttons |= Z; break;
                case PLUS_C: buttons |= PLUS; break;
                case MINUS_C: buttons |= MINUS; break;
                case SHAKE_C: shake = true; break;
                default: break;
            }
        }
        boolean has = pointerValid;
        float px = has ? pointerX / getWidth() : 0f;
        float py = has ? pointerY / getHeight() : 0f;
        if (buttons == lastButtons && shake == lastShake && joyX == lastSx && joyY == lastSy
                && has == lastHas && px == lastPx && py == lastPy) {
            return;
        }
        lastButtons = buttons;
        lastShake = shake;
        lastSx = joyX;
        lastSy = joyY;
        lastHas = has;
        lastPx = px;
        lastPy = py;
        GameActivity.nativeSetTouch(buttons, shake, joyX, joyY, has, px, py);
    }

    // ---- Edit mode ---------------------------------------------------------------------

    void setEditing(boolean on) {
        editing = on;
        if (on) {
            releaseAll();
        } else {
            dragControl = -1;
            dragPointer = -1;
            saveAll();
        }
        if (panel != null) {
            panel.setVisibility(on ? VISIBLE : GONE);
        }
        invalidate();
    }

    // The panel GameActivity adds on top: resize, fade, reset, done. Tap a control, then drag it.
    public View createPanel() {
        LinearLayout box = new LinearLayout(getContext());
        box.setOrientation(LinearLayout.HORIZONTAL);
        int pad = dp(8);
        box.setPadding(pad, pad, pad, pad);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(0xE6101010);
        bg.setCornerRadius(dp(14));
        box.setBackground(bg);

        box.addView(action("Smaller", v -> resize(-0.1f)));
        box.addView(action("Bigger", v -> resize(0.1f)));
        box.addView(action("Fainter", v -> fade(-0.1f)));
        box.addView(action("Clearer", v -> fade(0.1f)));
        box.addView(action("Reset", v -> resetAll()));
        box.addView(action("Game data", v -> {
            if (getContext() instanceof GameActivity) {
                ((GameActivity) getContext()).chooseGameData();
            }
        }));
        box.addView(action("Done", v -> setEditing(false)));

        panel = box;
        panel.setVisibility(GONE);
        return box;
    }

    private void resize(float by) {
        scale[selected] = Math.max(0.5f, Math.min(2f, scale[selected] + by));
        saveOne(selected);
        invalidate();
    }

    private void fade(float by) {
        alpha[selected] = Math.max(0.2f, Math.min(1f, alpha[selected] + by));
        saveOne(selected);
        invalidate();
    }

    private TextView action(String text, View.OnClickListener listener) {
        TextView t = new TextView(getContext());
        t.setText(text);
        t.setTextColor(Color.WHITE);
        t.setTextSize(14);
        t.setPadding(dp(10), dp(8), dp(10), dp(8));
        t.setOnClickListener(listener);
        return t;
    }

    // ---- Drawing -----------------------------------------------------------------------

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        for (int c = 0; c < COUNT; c++) {
            drawControl(canvas, c);
        }
        if (!editing) {
            drawGear(canvas);
            drawPointer(canvas);
        }
    }

    private void drawControl(Canvas canvas, int c) {
        RectF r = rectOf(c, new RectF());
        boolean pressed = isPressed(c);
        int a = Math.round(alpha[c] * 255f);
        if (c == CAM) {
            drawCamPad(canvas, r, a);
        } else if (bitmaps[c] != null) {
            // + and - are round art with a square black background: cut them to their circle.
            boolean round = c == PLUS_C || c == MINUS_C;
            if (round) {
                canvas.save();
                circlePath.reset();
                circlePath.addOval(r, Path.Direction.CW);
                canvas.clipPath(circlePath);
            }
            bitmapPaint.setAlpha(pressed ? 255 : a);
            canvas.drawBitmap(bitmaps[c], null, r, bitmapPaint);
            if (round) {
                canvas.restore();
            }
        }
        if (c == JOY && joyPointer != -1) {
            // The knob follows the thumb inside the stick, so it is clear where the stick is pushed.
            float travel = r.width() * 0.3f;
            float kx = r.centerX() + joyX * travel;
            float ky = r.centerY() - joyY * travel;
            fillPaint.setColor(Color.WHITE);
            fillPaint.setAlpha(Math.round(a * 0.85f));
            canvas.drawCircle(kx, ky, r.width() * 0.16f, fillPaint);
        }
        if (editing) {
            if (c == selected) {
                canvas.drawRoundRect(r.left - dp(6), r.top - dp(6), r.right + dp(6), r.bottom + dp(6),
                        dp(8), dp(8), selectPaint);
            }
            textPaint.setAlpha(255);
            textPaint.setTextSize(dp(12));
            canvas.drawText(LABELS[c], r.centerX(), r.top - dp(8), textPaint);
        }
    }

    // A round pad with four arrows; the arrow of each direction the camera is turned toward lights up.
    private void drawCamPad(Canvas canvas, RectF r, int a) {
        float cx = r.centerX(), cy = r.centerY(), rad = r.width() / 2f;
        fillPaint.setColor(Color.BLACK);
        fillPaint.setAlpha(Math.round(a * 0.35f));
        canvas.drawCircle(cx, cy, rad, fillPaint);
        ringPaint.setColor(Color.WHITE);
        ringPaint.setAlpha(a);
        canvas.drawCircle(cx, cy, rad - dp(1), ringPaint);
        drawArrow(canvas, cx, cy, rad, -Math.PI / 2, (cameraBits & UP) != 0, a);
        drawArrow(canvas, cx, cy, rad, Math.PI / 2, (cameraBits & DOWN) != 0, a);
        drawArrow(canvas, cx, cy, rad, Math.PI, (cameraBits & LEFT) != 0, a);
        drawArrow(canvas, cx, cy, rad, 0, (cameraBits & RIGHT) != 0, a);
    }

    private void drawArrow(Canvas canvas, float cx, float cy, float rad, double angle, boolean lit, int a) {
        float tip = rad * 0.82f, base = rad * 0.5f, half = rad * 0.16f;
        double c = Math.cos(angle), s = Math.sin(angle);
        arrowPath.reset();
        arrowPath.moveTo(cx + (float) (tip * c), cy + (float) (tip * s));
        arrowPath.lineTo(cx + (float) (base * c - half * s), cy + (float) (base * s + half * c));
        arrowPath.lineTo(cx + (float) (base * c + half * s), cy + (float) (base * s - half * c));
        arrowPath.close();
        fillPaint.setColor(Color.WHITE);
        fillPaint.setAlpha(lit ? 255 : Math.round(a * 0.7f));
        canvas.drawPath(arrowPath, fillPaint);
    }

    private void drawPointer(Canvas canvas) {
        if (!pointerValid) {
            return;
        }
        // Bright while the finger is on the screen, faint where it was left.
        fillPaint.setColor(Color.YELLOW);
        fillPaint.setAlpha(pointerPointer != -1 ? 230 : 110);
        canvas.drawCircle(pointerX, pointerY, dp(8), fillPaint);
    }

    private boolean isPressed(int c) {
        for (int i = 0; i < pointerControl.size(); i++) {
            if (pointerControl.valueAt(i) == c) {
                return true;
            }
        }
        return false;
    }

    private void drawGear(Canvas canvas) {
        RectF g = gearRect();
        fillPaint.setColor(Color.BLACK);
        fillPaint.setAlpha(90);
        canvas.drawRoundRect(g, dp(10), dp(10), fillPaint);
        textPaint.setAlpha(220);
        textPaint.setTextSize(dp(22));
        float baseline = g.centerY() - (textPaint.descent() + textPaint.ascent()) / 2f;
        canvas.drawText("\u2699", g.centerX(), baseline, textPaint);
    }

    private int dp(float v) {
        return Math.round(v * density);
    }
}
