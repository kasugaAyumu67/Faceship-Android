//! Whether a game frame that was only drawn blended (between the game's own frames) must be drawn
//! again as the game made it before the next game frame is drawn.
//!
//! A blended drawing leaves framebuffer copies that are not quite the game's own, and the next
//! frame may read them. It need not be drawn again when that cannot happen: every texture the
//! frame copies into is made again by the next frame, before any draw of it reads it (a copy
//! left alone could be read by a frame after that), and the framebuffer it leaves behind is
//! cleared, so how it was drawn leaves nothing for the next frame.

use sb4_gx::frame::{Command, Draw, Frame};
use sb4_gx::hash::FastSet;

/// The lines of the picture a clear at the end of a frame must cover for the framebuffer to count as cleared.
const PICTURE_WIDTH: i32 = 640;
const PICTURE_LINES: i32 = 456;

/// Whether `current`, drawn blended, must be drawn as the game made it before `next` is drawn.
pub fn needed(current: &Frame, next: &Frame) -> bool {
    let copied: FastSet<u64> = current
        .commands
        .iter()
        .filter_map(|c| match c {
            Command::CopyToTexture(copy) => Some(copy.id),
            _ => None,
        })
        .collect();
    if !copied.is_empty() {
        let mut made = FastSet::default();
        for command in &next.commands {
            match command {
                Command::CopyToTexture(copy) => {
                    made.insert(copy.id);
                }
                Command::Draw(draw) => {
                    if used_textures(next, draw).into_iter().flatten().any(|id| copied.contains(&id) && !made.contains(&id)) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        if copied.iter().any(|id| !made.contains(id)) {
            return true;
        }
    }
    !cleared_at_end(current)
}

/// The ids of the textures a draw can sample, as its registers say (all that are bound if they cannot be read).
fn used_textures(frame: &Frame, draw: &Draw) -> [Option<u64>; 8] {
    let bound = draw.textures.map(|t| Some(t.id));
    let at = draw.blocks.bp as usize;
    let Some(bp) = frame.consts.get(at..at + 256) else { return bound };
    let genmode = bp[0];
    let (stages, coords, ind_stages) = (((genmode >> 10) & 15) + 1, genmode & 15, ((genmode >> 16) & 7).min(4));
    let mut used = [false; 8];
    if coords != 0 {
        for s in 0..stages {
            let order = bp[0x28 + (s / 2) as usize] >> (12 * (s & 1)) & 0xFFF;
            if order >> 6 & 1 != 0 {
                used[(order & 7) as usize] = true;
            }
        }
    }
    for i in 0..ind_stages {
        used[(bp[0x27] >> (6 * i) & 7) as usize] = true;
    }
    std::array::from_fn(|i| used[i].then_some(bound[i]).flatten())
}

/// Whether the last thing the frame does to the framebuffer is to clear all of it.
fn cleared_at_end(frame: &Frame) -> bool {
    let Some(last_draw) = frame.commands.iter().rposition(|c| matches!(c, Command::Draw(_) | Command::CopyToTexture(_))) else { return true };
    frame.commands[last_draw + 1..].iter().any(|c| match c {
        Command::Clear(clear) => {
            clear.clear_color && clear.clear_alpha && clear.depth.is_some() && clear.rect.x <= 0 && clear.rect.y <= 0 && clear.rect.width >= PICTURE_WIDTH && clear.rect.height >= PICTURE_LINES
        }
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb4_gx::frame::{Blocks, Clear, Rect, RenderState, TextureBinding, TextureCopy, Topology};

    fn copy(id: u64) -> Command {
        Command::CopyToTexture(TextureCopy {
            id,
            source: Rect::default(),
            format: 0,
            half: false,
            intensity: false,
            depth: false,
            alpha: false,
            width: 8,
            height: 8,
            filter: Default::default(),
            detail: Default::default(),
        })
    }

    fn clear() -> Command {
        Command::Clear(Clear { rect: Rect { x: 0, y: 0, width: 640, height: 528 }, color: [0; 4], clear_color: true, clear_alpha: true, depth: Some(1.0) })
    }

    /// A draw sampling texture `id` on unit 0 with one stage that uses it.
    fn draw(frame: &mut Frame, id: u64) -> Command {
        let at = frame.consts.len() as u32;
        frame.consts.resize(frame.consts.len() + 256, 0);
        frame.consts[at as usize] = 1;
        frame.consts[at as usize + 0x28] = 1 << 6;
        let mut textures = [TextureBinding::default(); 8];
        textures[0].id = id;
        textures[7].id = 99;
        Command::Draw(Draw {
            source: 0,
            topology: Topology::Triangles,
            first_index: 0,
            index_count: 3,
            blocks: Blocks { bp: at, ..Default::default() },
            state: RenderState::default(),
            textures,
            geometry: 0,
            six_bits: false,
        })
    }

    #[test]
    fn a_copy_the_next_frame_makes_before_reading_it_is_not_needed() {
        let mut current = Frame::default();
        current.commands = vec![copy(5), clear()];
        let mut next = Frame::default();
        let (early, late) = (draw(&mut next, 6), draw(&mut next, 5));
        next.commands = vec![early, copy(5), late];
        assert!(!needed(&current, &next));
        // Read first, or left alone: needed.
        let mut next = Frame::default();
        let read = draw(&mut next, 5);
        next.commands = vec![read, copy(5)];
        assert!(needed(&current, &next));
        next.commands = vec![copy(7)];
        assert!(needed(&current, &next));
        // A texture bound but not used by the draw is not read.
        let mut next = Frame::default();
        let unrelated = draw(&mut next, 5);
        next.commands = vec![unrelated, copy(99)];
        let mut unused = Frame::default();
        unused.commands = vec![copy(99), clear()];
        assert!(!needed(&unused, &next));
    }

    #[test]
    fn a_framebuffer_not_cleared_is_needed() {
        let mut current = Frame::default();
        let mut some = Frame::default();
        let d = draw(&mut some, 1);
        current.commands = vec![d];
        assert!(needed(&current, &Frame::default()));
    }
}
