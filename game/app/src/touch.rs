//! The phone's touch controls. The Android app's overlay (`TouchOverlay.java`) sends its state
//! here through JNI, and the input crate reads it like any other input.

use std::ffi::c_void;

use sb4_input::TouchState;

/// Called by `GameActivity.nativeSetTouch`. Buttons are `sb4_input::button` bits; the stick is
/// x right and y up; the pointer is in 0..1 across the view (0,0 is the top left), used only when
/// `has_pointer` is set. Booleans come through as bytes, as the JNI passes them.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_smg2_android_GameActivity_nativeSetTouch(
    _env: *mut c_void,
    _class: *mut c_void,
    buttons: i32,
    shake: u8,
    stick_x: f32,
    stick_y: f32,
    has_pointer: u8,
    pointer_x: f32,
    pointer_y: f32,
) {
    // The picture spans -1 to 1 on both axes (as the mouse's cursor does).
    let pointer = (has_pointer != 0).then(|| [pointer_x * 2.0 - 1.0, pointer_y * 2.0 - 1.0]);
    sb4_input::touch(TouchState {
        buttons: buttons as u32,
        stick: [stick_x, stick_y],
        pointer,
        shake: shake != 0,
    });
}
