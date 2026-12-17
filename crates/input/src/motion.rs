//! A gamepad's motion sensors and touchpad, turned into what the Wii Remote did with its own:
//! turning the pad moves the pointer as turning the remote did, a finger drawn across the
//! touchpad drags it, and a sharp shake is the remote's shake.
//!
//! Only some gamepads have them (PlayStation's and Switch's, read through SDL: `sdl.rs`).

/// What a gamepad's sensors and touchpad report at one read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    /// How fast the pad turns, in radians a second, about its own axes: x to its right (so
    /// x is the pitch), y up out of its face (the yaw), z towards the player holding it (the
    /// roll). Counter-clockwise, looking down the axis towards the pad, is positive.
    pub gyro: Option<[f32; 3]>,
    /// The push it feels, in g, along the same axes: lying still on its back it reads 1 up.
    /// (Read through SDL, the push furthest from the pad's weight since the last read, so that
    /// a shake between two reads is not missed.)
    pub accel: Option<[f32; 3]>,
    /// The first finger on the touchpad: x to the right, y down, 0 to 1 across it.
    pub touch: Option<[f32; 2]>,
}

/// How far the pad turns to take the pointer across the whole picture at speed 1: about as
/// far as a Wii Remote turns from one edge of a television to the other, seen from a sofa.
const ACROSS: f32 = 35.0 * std::f32::consts::PI / 180.0;
/// Turning slower than this (radians a second) moves the pointer less than in proportion, and
/// the slowest hardly at all: a held hand's tremble does not shake the pointer.
const TREMBLE: f32 = 0.035;
/// Turning slower than this, with the pad feeling nothing but its weight, is the pad lying
/// still (or held very still): what it reads then is its sensor's own error.
const STILL: f32 = 0.04;
/// How long the pad must lie still before its error is learnt from it, and how long the
/// learning takes to follow (seconds).
const SETTLE: f32 = 0.6;
const LEARN: f32 = 2.0;
/// The pad turns on purpose faster than this (radians a second, some 40 degrees): with the
/// automatic pointer, the pad takes the pointer from the mouse.
const TAKES_POINTER: f32 = 0.7;
/// A finger drawn across the whole touchpad drags the pointer this far (the picture is 2
/// pointer units across and down): the touchpad is the picture in small.
const TOUCH_SCALE: f32 = 2.0;
/// A finger moving this far (touchpad widths) between reads is drawn on purpose.
const TOUCH_MOVED: f32 = 0.004;
/// A push this much beyond the pad's weight (in g, so 2.4 g in all) is a shake; the shake is
/// held this long (seconds), as a shake of the remote lasts some reads.
const SHAKE: f32 = 1.4;
const SHAKE_HOLD: f32 = 0.15;
/// How quickly the pad's sense of which way is up follows what it feels (seconds), from pushes
/// no further than this from its weight alone (in g): a swing or a shake is no news of up.
const UP_FOLLOWS: f32 = 0.25;
const UP_CALM: f32 = 0.3;

/// The pointer units the picture is across for each unit down (see the pointer in `lib.rs`).
const ASPECT: f32 = 16.0 / 9.0;

/// What one read of the sensors and touchpad does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Felt {
    /// How far the pad's turning moves the pointer, in pointer units (x right, y down), at
    /// speed 1.
    pub turn: [f32; 2],
    /// How far the finger drags it.
    pub drag: [f32; 2],
    /// The pad is turned on purpose, and the finger drawn: with the automatic pointer, either
    /// takes the pointer for the gamepad.
    pub turned: bool,
    pub drew: bool,
    /// A shake.
    pub shake: bool,
    /// Which way is up, from the pad's point of view (a unit vector), once known: how it is
    /// leant ([`lean`]).
    pub up: Option<[f32; 3]>,
}

/// How far a pad is leant, from which way is `up` for it: rolled to the right (its right side
/// down) and tipped forwards (its far edge down), in radians. A pad lying flat is (0, 0); one
/// held tipped up towards the player is tipped back (below 0) however it is rolled.
pub fn lean(up: [f32; 3]) -> [f32; 2] {
    [(-up[0]).clamp(-1.0, 1.0).asin(), up[2].atan2(up[1])]
}

/// What one gamepad's sensors have shown so far.
#[derive(Clone, Debug, Default)]
pub struct Feel {
    /// The gyro's own error, learnt while the pad lies still, and for how long it has.
    error: [f32; 3],
    still_for: f32,
    /// Which way is up, from the pad's point of view (a unit vector), once known.
    up: Option<[f32; 3]>,
    /// Where the finger was at the last read.
    touch: Option<[f32; 2]>,
    /// How much longer the shake is held.
    shaking: f32,
}

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

impl Feel {
    /// Forgets the finger: a read missed (the window in the background, a menu open) is no
    /// drag from where it was to where it is now.
    pub fn forget(&mut self) {
        self.touch = None;
    }

    /// The pad's error as learnt so far (for the tests).
    #[cfg(test)]
    fn error(&self) -> [f32; 3] {
        self.error
    }

    /// Takes in one read, `dt` seconds after the last.
    pub fn read(&mut self, motion: Option<&Motion>, dt: f32) -> Felt {
        let mut felt = Felt::default();
        let Some(motion) = motion else {
            *self = Feel { error: self.error, ..Feel::default() };
            return felt;
        };

        let weight = motion.accel.map(length);
        // Turned meanwhile: up, which stays where it is in the room, turns the other way as
        // seen from the pad (so a quick lean is followed at once, not a quarter second late).
        if let (Some(raw), Some(up)) = (motion.gyro, self.up) {
            let w = [0, 1, 2].map(|i| raw[i] - self.error[i]);
            let cross = [w[1] * up[2] - w[2] * up[1], w[2] * up[0] - w[0] * up[2], w[0] * up[1] - w[1] * up[0]];
            let turned = [0, 1, 2].map(|i| up[i] - cross[i] * dt);
            let l = length(turned);
            if l > 0.0 {
                self.up = Some(turned.map(|v| v / l));
            }
        }
        if let Some(accel) = motion.accel.filter(|_| weight.is_some_and(|w| (w - 1.0).abs() < UP_CALM)) {
            let w = weight.unwrap_or(1.0);
            let now = accel.map(|v| v / w);
            let up = match self.up {
                Some(up) => {
                    let k = (dt / UP_FOLLOWS).min(1.0);
                    let mixed = [0, 1, 2].map(|i| up[i] + (now[i] - up[i]) * k);
                    let l = length(mixed);
                    if l > 0.0 { mixed.map(|v| v / l) } else { now }
                }
                None => now,
            };
            self.up = Some(up);
        }
        self.shaking = (self.shaking - dt).max(0.0);
        if weight.is_some_and(|w| w - 1.0 > SHAKE) {
            self.shaking = SHAKE_HOLD;
        }
        felt.shake = self.shaking > 0.0;

        if let Some(raw) = motion.gyro {
            // Lying still: what the gyro reads then is its error, learnt slowly.
            let turning = [0, 1, 2].map(|i| raw[i] - self.error[i]);
            let calm = weight.is_none_or(|w| (w - 1.0).abs() < 0.05);
            if length(turning) < STILL && calm {
                self.still_for += dt;
                if self.still_for >= SETTLE {
                    let k = (dt / LEARN).min(1.0);
                    self.error = [0, 1, 2].map(|i| self.error[i] + (raw[i] - self.error[i]) * k);
                }
            } else {
                self.still_for = 0.0;
            }
            let [pitch, yaw, roll] = [0, 1, 2].map(|i| raw[i] - self.error[i]);
            // Turned about the up of the room, not the pad's own: a pad held tipped up towards
            // the player, or stood on end, still moves the pointer across when turned to the
            // side (the roll counts as far as the pad stands on end). The pitch stays the pad's
            // own up and down, as a player holding a pad (not a remote) means it: a pad rolled
            // right onto its side is not followed across (the turn about its own x is pitch).
            let across = match self.up {
                Some(up) => {
                    let about_up = up[1] * yaw + up[2] * roll;
                    // Leaning on what the pad itself turns about as well keeps a pad held
                    // straight up from losing the turn altogether.
                    let own = (yaw * yaw + roll * roll).sqrt();
                    about_up.signum() * (about_up.abs() * 1.41).min(own)
                }
                None => yaw,
            };
            let soft = |v: f32| v * (v.abs() / TREMBLE).min(1.0);
            let (across, down) = (soft(across), soft(pitch));
            // Turned to the right (clockwise from above) the pointer goes right; tipped up,
            // it goes up the picture.
            let per_radian = 2.0 / ACROSS;
            felt.turn = [-across * per_radian * dt, -down * per_radian * ASPECT * dt];
            felt.turned = (across * across + down * down).sqrt() > TAKES_POINTER;
        }

        if let (Some(now), Some(before)) = (motion.touch, self.touch) {
            let moved = [now[0] - before[0], now[1] - before[1]];
            felt.drag = moved.map(|v| v * TOUCH_SCALE);
            felt.drew = moved[0].abs().max(moved[1].abs()) > TOUCH_MOVED;
        }
        self.touch = motion.touch;
        felt.up = self.up;
        felt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const FLAT: [f32; 3] = [0.0, 1.0, 0.0];

    fn turning(gyro: [f32; 3]) -> Motion {
        Motion { gyro: Some(gyro), accel: Some(FLAT), touch: None }
    }

    /// How far one second of reads moves the pointer.
    fn a_second_of(feel: &mut Feel, motion: Motion) -> [f32; 2] {
        let mut moved = [0.0, 0.0];
        for _ in 0..60 {
            let felt = feel.read(Some(&motion), DT);
            moved = [moved[0] + felt.turn[0], moved[1] + felt.turn[1]];
        }
        moved
    }

    #[test]
    fn turning_the_pad_right_and_up_moves_the_pointer_right_and_up() {
        let mut feel = Feel::default();
        // Clockwise seen from above is negative about the pad's up.
        let [x, y] = a_second_of(&mut feel, turning([0.0, -ACROSS, 0.0]));
        assert!((x - 2.0).abs() < 0.01 && y.abs() < 1e-6, "{x} {y}");
        // Tipped up: its far edge rises, positive about its right.
        let [x, y] = a_second_of(&mut feel, turning([ACROSS / ASPECT, 0.0, 0.0]));
        assert!(x.abs() < 1e-6 && (y + 2.0).abs() < 0.01, "{x} {y}");
    }

    #[test]
    fn a_pad_stood_on_end_still_points_across_when_turned_to_the_side() {
        let mut feel = Feel::default();
        // Stood on its far edge, its face to the screen, the pad's near edge is up: turning it
        // to the side is a roll about its own z.
        let side = |gyro| Motion { gyro: Some(gyro), accel: Some([0.0, 0.0, 1.0]), touch: None };
        let [x, _] = a_second_of(&mut feel, side([0.0, 0.0, -ACROSS]));
        assert!((x - 2.0).abs() < 0.01, "{x}");
    }

    #[test]
    fn a_shake_is_no_news_of_which_way_is_up() {
        let mut feel = Feel::default();
        feel.read(Some(&turning([0.0; 3])), DT);
        // Shaken hard to the side while turning right: up stays up, so the turn is all across.
        let shaken = Motion { gyro: Some([0.0, -ACROSS, 0.0]), accel: Some([3.0, 1.0, 0.0]), touch: None };
        let felt = feel.read(Some(&shaken), 1.0);
        assert!((felt.turn[0] - 2.0).abs() < 1e-4 && felt.turn[1].abs() < 1e-6 && felt.shake, "{felt:?}");
        // A push short of the weight (a pad dropped, falling) is no shake.
        let mut feel = Feel::default();
        assert!(!feel.read(Some(&Motion { accel: Some([0.0, 0.0, 0.0]), ..Motion::default() }), DT).shake);
    }

    #[test]
    fn a_quick_roll_is_followed_by_the_gyro_at_once_and_then_by_the_weight() {
        let mut feel = Feel::default();
        assert_eq!(feel.read(Some(&turning([0.0; 3])), DT).up, Some(FLAT));
        // Rolled left (anticlockwise, seen from the player) at a radian a second for a tenth of
        // a second, the weight not read meanwhile: up is a tenth of a radian over already.
        let rolling = Motion { gyro: Some([0.0, 0.0, 1.0]), accel: None, touch: None };
        let up = feel.read(Some(&rolling), 0.1).up.unwrap();
        let [roll, tip] = lean(up);
        assert!((roll + 0.1).abs() < 0.005 && tip.abs() < 1e-4, "{roll} {tip}");
        // Held still there, the weight agrees and up stays.
        let held = Motion { gyro: Some([0.0; 3]), accel: Some(up), touch: None };
        assert!((lean(feel.read(Some(&held), DT).up.unwrap())[0] + 0.1).abs() < 0.005);
    }

    #[test]
    fn a_trembling_hand_hardly_moves_the_pointer() {
        let mut feel = Feel::default();
        let felt = feel.read(Some(&turning([0.0, -TREMBLE / 4.0, 0.0])), 1.0);
        let full = TREMBLE / 4.0 * 2.0 / ACROSS;
        assert!(felt.turn[0] > 0.0 && felt.turn[0] <= full / 4.0 + 1e-6, "{felt:?}");
        assert!(!felt.turned);
        assert!(feel.read(Some(&turning([0.0, -1.0, 0.0])), DT).turned);
    }

    #[test]
    fn a_pad_lying_still_learns_its_own_error_and_the_pointer_stays_put() {
        let mut feel = Feel::default();
        let drifting = turning([0.01, -0.02, 0.005]);
        for _ in 0..600 {
            feel.read(Some(&drifting), DT);
        }
        let error = feel.error();
        assert!((error[1] + 0.02).abs() < 0.001, "{error:?}");
        let [x, y] = a_second_of(&mut feel, drifting);
        assert!(x.abs() < 0.001 && y.abs() < 0.001, "{x} {y}");
        // Turned on purpose, it is a turn, not an error.
        let mut moving = Feel::default();
        for _ in 0..600 {
            moving.read(Some(&turning([0.0, -0.5, 0.0])), DT);
        }
        assert_eq!(moving.error(), [0.0; 3]);
    }

    #[test]
    fn a_finger_drawn_across_the_touchpad_drags_the_pointer() {
        let mut feel = Feel::default();
        let touch = |x, y| Motion { touch: Some([x, y]), ..Motion::default() };
        assert_eq!(feel.read(Some(&touch(0.2, 0.5)), DT).drag, [0.0, 0.0], "a finger put down drags nothing");
        let felt = feel.read(Some(&touch(0.45, 0.4)), DT);
        assert!((felt.drag[0] - 0.5).abs() < 1e-5 && (felt.drag[1] + 0.2).abs() < 1e-5, "{felt:?}");
        assert!(felt.drew && !felt.turned);
        // Lifted and put down elsewhere: no jump.
        feel.read(Some(&Motion::default()), DT);
        assert_eq!(feel.read(Some(&touch(0.9, 0.9)), DT).drag, [0.0, 0.0]);
        feel.forget();
        assert_eq!(feel.read(Some(&touch(0.1, 0.1)), DT).drag, [0.0, 0.0], "nor after a missed read");
    }

    #[test]
    fn a_sharp_shake_is_a_shake_for_a_moment() {
        let mut feel = Feel::default();
        let push = |g: f32| Motion { accel: Some([g, 1.0, 0.0]), ..Motion::default() };
        assert!(!feel.read(Some(&push(0.3)), DT).shake);
        assert!(feel.read(Some(&push(2.8)), DT).shake);
        assert!(feel.read(Some(&push(0.0)), DT).shake, "held a moment");
        for _ in 0..12 {
            feel.read(Some(&push(0.0)), DT);
        }
        assert!(!feel.read(Some(&push(0.0)), DT).shake);
    }
}
