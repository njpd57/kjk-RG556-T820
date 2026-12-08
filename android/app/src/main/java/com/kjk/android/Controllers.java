package com.kjk.android;

import android.content.Context;
import android.hardware.input.InputManager;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;

import java.util.HashSet;
import java.util.Set;

/**
 * The controllers' input, sent to the game. Android gives it to the activity,
 * so the activity passes each event here first.
 */
final class Controllers implements InputManager.InputDeviceListener {
    private final InputManager manager;
    private final Set<Integer> known = new HashSet<>();

    Controllers(Context context) {
        manager = (InputManager) context.getSystemService(Context.INPUT_SERVICE);
    }

    void start() {
        manager.registerInputDeviceListener(this, null);
        for (int id : manager.getInputDeviceIds()) {
            add(id);
        }
    }

    void stop() {
        manager.unregisterInputDeviceListener(this);
    }

    private static boolean isController(InputDevice device) {
        return device != null && !device.isVirtual()
                && (device.supportsSource(InputDevice.SOURCE_GAMEPAD)
                        || device.supportsSource(InputDevice.SOURCE_JOYSTICK));
    }

    private static boolean has(InputDevice device, int axis) {
        return device.getMotionRange(axis) != null;
    }

    private void add(int id) {
        InputDevice device = manager.getInputDevice(id);
        if (!isController(device) || !known.add(id)) {
            return;
        }
        boolean triggerAxes = has(device, MotionEvent.AXIS_LTRIGGER)
                || has(device, MotionEvent.AXIS_BRAKE);
        Native.deviceAdded(id, device.getDescriptor(), device.getName(), device.getVendorId(),
                device.getProductId(), triggerAxes);
    }

    @Override
    public void onInputDeviceAdded(int id) {
        add(id);
    }

    @Override
    public void onInputDeviceRemoved(int id) {
        if (known.remove(id)) {
            Native.deviceRemoved(id);
        }
    }

    @Override
    public void onInputDeviceChanged(int id) {
        add(id);
    }

    /** Whether the key was a controller's button, and so went to the game. */
    boolean key(KeyEvent event) {
        int code = event.getKeyCode();
        boolean button = KeyEvent.isGamepadButton(code)
                || (code >= KeyEvent.KEYCODE_DPAD_UP && code <= KeyEvent.KEYCODE_DPAD_CENTER);
        if (!button) {
            return false;
        }
        add(event.getDeviceId());
        if (!known.contains(event.getDeviceId())) {
            return false;
        }
        int action = event.getAction();
        if (action == KeyEvent.ACTION_UP
                || (action == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0)) {
            Native.key(event.getDeviceId(), code, action == KeyEvent.ACTION_DOWN);
        }
        return true;
    }

    /** Whether the motion was a controller's sticks, triggers or hat. */
    boolean motion(MotionEvent event) {
        if ((event.getSource() & InputDevice.SOURCE_JOYSTICK) != InputDevice.SOURCE_JOYSTICK
                || event.getAction() != MotionEvent.ACTION_MOVE) {
            return false;
        }
        add(event.getDeviceId());
        InputDevice device = event.getDevice();
        if (device == null || !known.contains(event.getDeviceId())) {
            return false;
        }
        // The right stick is Z and RZ on most pads, RX and RY on the rest.
        boolean rz = has(device, MotionEvent.AXIS_Z) && has(device, MotionEvent.AXIS_RZ);
        Native.motion(event.getDeviceId(),
                event.getAxisValue(MotionEvent.AXIS_X),
                event.getAxisValue(MotionEvent.AXIS_Y),
                event.getAxisValue(rz ? MotionEvent.AXIS_Z : MotionEvent.AXIS_RX),
                event.getAxisValue(rz ? MotionEvent.AXIS_RZ : MotionEvent.AXIS_RY),
                Math.max(event.getAxisValue(MotionEvent.AXIS_LTRIGGER),
                        event.getAxisValue(MotionEvent.AXIS_BRAKE)),
                Math.max(event.getAxisValue(MotionEvent.AXIS_RTRIGGER),
                        event.getAxisValue(MotionEvent.AXIS_GAS)),
                event.getAxisValue(MotionEvent.AXIS_HAT_X),
                event.getAxisValue(MotionEvent.AXIS_HAT_Y));
        return true;
    }
}
