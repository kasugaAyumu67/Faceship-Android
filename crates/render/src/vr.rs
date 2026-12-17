//! VR: the headset's session, the theater room and the screen, and the settings they follow
//! while the game runs (the launcher's VR page and the game's settings menu can change them,
//! and recentre the view).

use crate::renderer::Renderer;
use crate::room::Room;
use sb4_settings::{EyeResolution, VrSettings};
use sb4_xr::{Screen, Session, Xr};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

/// How often the settings file is looked at for changes.
const SETTINGS_CHECK: Duration = Duration::from_secs(1);

/// The game picture's width on the headset's screen is kept within these, in pixels.
const PICTURE_WIDTH: (u32, u32) = (1280, 3840);
/// How wide a headset's view is taken to be, in degrees, to share its pixels out.
const HEADSET_FOV: f32 = 100.0;
/// The picture has this many more pixels than the headset shows it with, for sharpness.
const OVERSAMPLE: f32 = 1.25;

pub(crate) struct Vr {
    xr: Xr,
    pub session: Session,
    pub room: Room,
    pub settings: VrSettings,
    pub screen: Screen,
    /// Each eye's picture, in pixels.
    pub eye_size: (u32, u32),
    settings_file: Option<PathBuf>,
    modified: Option<SystemTime>,
    checked: Instant,
    /// Set by the launcher's Recenter button.
    recenter: Recenter,
}

/// What the launcher's Recenter button sets: a named event on Windows; on Linux a file it makes
/// beside the one the game keeps while it runs in VR (see `sb4_settings::vr_recenter_files`).
struct Recenter {
    #[cfg(windows)]
    event: HANDLE,
    #[cfg(not(windows))]
    files: (PathBuf, PathBuf),
}

impl Recenter {
    #[cfg(windows)]
    fn new() -> Recenter {
        let name: Vec<u16> = sb4_settings::VR_RECENTER_EVENT.encode_utf16().chain(std::iter::once(0)).collect();
        // Auto-reset: each press of the button recentres once.
        Recenter { event: unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) } }
    }

    #[cfg(not(windows))]
    fn new() -> Recenter {
        let files = sb4_settings::vr_recenter_files();
        let _ = std::fs::remove_file(&files.1);
        if let Err(e) = std::fs::write(&files.0, std::process::id().to_string()) {
            eprintln!("VR: the launcher's Recenter button will not reach the game ({}: {e})", files.0.display());
        }
        Recenter { files }
    }

    /// The button was pressed since last asked (each press once).
    #[cfg(windows)]
    fn asked(&self) -> bool {
        !self.event.is_null() && unsafe { WaitForSingleObject(self.event, 0) } == WAIT_OBJECT_0
    }

    #[cfg(not(windows))]
    fn asked(&self) -> bool {
        std::fs::remove_file(&self.files.1).is_ok()
    }
}

impl Drop for Recenter {
    fn drop(&mut self) {
        #[cfg(windows)]
        if !self.event.is_null() {
            unsafe { CloseHandle(self.event) };
        }
        #[cfg(not(windows))]
        {
            let _ = std::fs::remove_file(&self.files.0);
            let _ = std::fs::remove_file(&self.files.1);
        }
    }
}

impl Vr {
    /// Starts the session on the renderer's device (made through `xr`), and the room.
    pub fn start(
        xr: Xr,
        settings: VrSettings,
        renderer: &mut Renderer,
        game_files: PathBuf,
        hd_keys: Option<Arc<HashSet<u64>>>,
        settings_file: Option<PathBuf>,
    ) -> Result<Vr, String> {
        let (instance, physical_device, device, queue_family) = renderer.vulkan_handles();
        let session = xr.session(sb4_xr::Vulkan { instance, physical_device, device, queue_family })?;
        let eye_size = eye_size(&xr, &settings);
        renderer.set_eyes(Some(eye_size))?;
        renderer.set_picture_size(Some(picture_size(&settings, eye_size)));
        renderer.set_vr_screen(true);
        let room = Room::new(game_files, settings.theme, hd_keys, renderer.texture_pack());
        let recenter = Recenter::new();
        let modified = settings_file.as_ref().and_then(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok());
        eprintln!(
            "VR: {} on {}, {}×{} per eye, the {} theme",
            xr.headset_name,
            xr.runtime_name,
            eye_size.0,
            eye_size.1,
            settings.theme.label()
        );
        Ok(Vr {
            screen: screen(&settings),
            xr,
            session,
            room,
            settings,
            eye_size,
            settings_file,
            modified,
            checked: Instant::now(),
            recenter,
        })
    }

    /// The launcher's Recenter button was pressed since last asked.
    pub fn recenter_asked(&self) -> bool {
        self.recenter.asked()
    }

    /// Follows changes to the VR settings made while the game runs: the theme, the screen, and
    /// the eyes' resolution.
    pub fn follow_settings(&mut self, renderer: &mut Renderer) {
        if self.checked.elapsed() < SETTINGS_CHECK {
            return;
        }
        self.checked = Instant::now();
        let Some(file) = &self.settings_file else { return };
        let modified = std::fs::metadata(file).and_then(|m| m.modified()).ok();
        if modified.is_none() || modified == self.modified {
            return;
        }
        self.modified = modified;
        let Ok(new) = sb4_settings::Settings::load_from(file).map(|s| s.vr) else { return };
        self.apply(new, renderer);
    }

    /// Puts `new` in effect now: the theme, the screen, and the eyes' resolution. (Whether VR is
    /// on at all is for the next start.)
    pub fn apply(&mut self, new: VrSettings, renderer: &mut Renderer) {
        if new == self.settings {
            return;
        }
        self.room.set_theme(new.theme);
        self.screen = screen(&new);
        let eyes = eye_size(&self.xr, &new);
        if eyes != self.eye_size {
            match renderer.set_eyes(Some(eyes)) {
                Ok(()) => self.eye_size = eyes,
                Err(e) => eprintln!("VR: {e}"),
            }
        }
        renderer.set_picture_size(Some(picture_size(&new, self.eye_size)));
        self.settings = new;
    }

    /// The settings file was just written with what is in effect: nothing there to follow.
    pub fn saw_settings_file(&mut self) {
        self.modified = self.settings_file.as_ref().and_then(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok());
    }
}

/// The screen the settings describe.
fn screen(settings: &VrSettings) -> Screen {
    Screen {
        width: settings.screen_width,
        height: settings.screen_height(),
        distance: settings.screen_distance,
        radius: settings.curve_radius(),
    }
}

/// Each eye's picture size: the runtime's recommendation, or the fixed size chosen (never
/// more than the headset takes).
fn eye_size(xr: &Xr, settings: &VrSettings) -> (u32, u32) {
    let (max_w, max_h) = xr.max_eye_size();
    let (w, h) = match settings.eye_resolution {
        EyeResolution::Auto => xr.recommended_eye_size(),
        EyeResolution::Fixed { width, height } => (width, height),
    };
    let fit = |v: u32, max: u32| if max > 0 { v.min(max) } else { v };
    (fit(w, max_w).max(64), fit(h, max_h).max(64))
}

/// How many pixels the game's picture has: as many as the headset gives the screen across the
/// part of the view it fills, a little more for sharpness, at 16:9.
fn picture_size(settings: &VrSettings, eye: (u32, u32)) -> (u32, u32) {
    let share = (settings.degrees_wide() / HEADSET_FOV).min(1.0);
    let width = (eye.0 as f32 * share * OVERSAMPLE) as u32;
    let width = width.clamp(PICTURE_WIDTH.0, PICTURE_WIDTH.1).next_multiple_of(16);
    (width, (width * 9).div_ceil(16))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_follows_how_much_of_the_view_the_screen_fills() {
        let mut s = VrSettings::default();
        // 4 m at 3 m, slightly curved: about 68° of a 2064-pixel eye.
        let (w, h) = picture_size(&s, (2064, 2208));
        assert!((1700..=1900).contains(&w), "{w}");
        assert_eq!(h, (w * 9).div_ceil(16));
        s.screen_width = 8.0;
        s.screen_distance = 0.6;
        assert_eq!(picture_size(&s, (2064, 2208)).0, 2592);
        s.screen_width = 1.0;
        s.screen_distance = 6.0;
        assert_eq!(picture_size(&s, (1440, 1600)).0, PICTURE_WIDTH.0);
    }
}
