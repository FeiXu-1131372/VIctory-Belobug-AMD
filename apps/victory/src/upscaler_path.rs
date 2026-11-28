//! The title's FidelityFX upscaler path for DLSS (`victory_hle::streamline`,
//! `VICTORY_DLSS=1` or `VICTORY_FRAMEGEN=1`): the supported retail image is
//! patched before it is mapped so that it renders through that path, with
//! the scene at the DLSS mode's scale of the output, and DLSS takes its
//! upscale dispatches over (`victory_hle::modules::fidelityfx_sl`).
//!
//! Ported from trustno1-coder/VIctory-NVIDIA as of its 9300875
//! (`apps/victory/src/native_1440p.rs`, `prepare_upscaler`: readmet3xt-lab's
//! d11233a and 9a79132, trustno1-coder's 64d4931), there from DexNom's fork
//! (DexNom/VIctory, `prepare_fsr_4k`, GPL-3.0-or-later). Their 1440p output
//! is left out. Every place patched is checked first against the BLAKE3 hash
//! of its stock bytes (no bytes of the title are in this repository), and
//! another build is refused, not patched. Our `fsr_4k` patches the same
//! renderer choice for `VICTORY_FSR_4K`; the launcher never asks for both.

use anyhow::{Context, Result, ensure};
use victory_hle::streamline::Mode;
use victory_loader::PreparedImage;

/// Whether `bytes` are the stock ones whose BLAKE3 hash (hex) is `hash`.
fn same(bytes: &[u8], hash: &str) -> bool {
    blake3::hash(bytes).to_hex().as_str() == hash
}

/// The supported retail build (the same as `fsr_4k`'s).
const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The renderer the title chooses: its own temporal pass on Series X, the
/// FidelityFX path (7) where its upscaler is there.
const RENDERER_SELECTION: u32 = 0x007e_9421;
const STOCK_RENDERER_SELECTION: &str = "f0633abf37df17124108b1e37be64645bd4b2412b0524c2f89334f22bd948464";
/// The FidelityFX path's render size: the console check's result is noted
/// as the FidelityFX quality mode and picks the native or the scaled
/// branch, whose scale multiplies the output size.
const UPSCALER_SIZING: u32 = 0x028e_f69a;
const STOCK_UPSCALER_SIZING: &str = "2ae2ac102d12ca003cb218413ef018e4dba68fc2003654a30c1743e13a820ffd";
/// The native branch's load of 1.0, and the scaled branch's of the scale.
const NATIVE_LOAD: u32 = 0x028e_f6a8;
const STOCK_NATIVE_LOAD: &str = "2579c24601d173b086a8136edf54ffd82720e6bf186f9139274bb09a45ddadf5";
const SCALED_LOAD: u32 = 0x028e_f6b2;
const STOCK_SCALED_LOAD: &str = "e218882c95d2e16163a409d55b3451519414eb87c4d6220785dc09852d4e14f4";
/// The scale the scaled branch loads (shared with other code: not written).
const UPSCALER_SCALE: u32 = 0x0615_d95c;
/// The scene scale of the title's own temporal pass.
const TEMPORAL_SCALE: u32 = 0x028f_1e7e;

/// Makes the title render through its FidelityFX upscaler path (renderer 7)
/// with the scene at `mode`'s scale of the output. The FidelityFX quality
/// mode the title notes is `mode`'s; the temporal scene scale is set to the
/// same scale, as the stock image pairs them (2/3 each). Every place is
/// checked against the stock bytes first; nothing is written if one differs.
pub(super) fn prepare_upscaler(image: &mut PreparedImage, mode: Mode) -> Result<()> {
    ensure!(
        image.original_hash.to_hex().as_str() == RETAIL_BUILD,
        "the upscaler path is only known for the retail build {RETAIL_BUILD}"
    );
    ensure!(same(&field::<8>(image, RENDERER_SELECTION)?[..], STOCK_RENDERER_SELECTION), "unexpected renderer selection");
    ensure!(same(&field::<14>(image, UPSCALER_SIZING)?[..], STOCK_UPSCALER_SIZING), "unexpected upscaler render size selection");
    ensure!(same(&field::<10>(image, NATIVE_LOAD)?[..], STOCK_NATIVE_LOAD), "unexpected upscaler native scale load");
    ensure!(same(&field::<8>(image, SCALED_LOAD)?[..], STOCK_SCALED_LOAD), "unexpected upscaler scaled load");
    ensure!(*field::<4>(image, UPSCALER_SCALE)? == (2.0f32 / 3.0).to_le_bytes(), "unexpected upscaler scale");
    let temporal = f32::from_le_bytes(*field::<4>(image, TEMPORAL_SCALE)?);
    ensure!(temporal == 2.0 / 3.0, "unexpected temporal scene scale {temporal} (stock 2/3)");
    // Ours: `mov eax, 7` and no-ops, renderer 7 every time it is asked (the
    // console check has run).
    *field::<8>(image, RENDERER_SELECTION)? = [0xb8, 7, 0, 0, 0, 0x90, 0x90, 0x90];
    // Ours: `mov eax, mode; mov [r14+0x90], eax; jmp scaled`.
    *field::<14>(image, UPSCALER_SIZING)? = [0xb8, mode.ffx_mode(), 0, 0, 0, 0x41, 0x89, 0x86, 0x90, 0, 0, 0, 0xeb, 0x0a];
    if mode != Mode::Quality {
        // The jump leaves the native branch unreached: its load's operand
        // becomes a literal of ours, which the scaled branch loads.
        let literal = NATIVE_LOAD + 4;
        *field::<4>(image, literal)? = mode.scale().to_le_bytes();
        let displacement = literal as i32 - (SCALED_LOAD as i32 + 8);
        *field::<4>(image, SCALED_LOAD + 4)? = displacement.to_le_bytes();
    }
    *field::<4>(image, TEMPORAL_SCALE)? = mode.scale().to_le_bytes();
    Ok(())
}

fn field<const N: usize>(image: &mut PreparedImage, rva: u32) -> Result<&mut [u8; N]> {
    let offset = image.info.rva_to_file_offset(rva).context("upscaler path field missing")? as usize;
    image
        .bytes
        .get_mut(offset..offset + N)
        .context("incomplete upscaler path field")?
        .try_into()
        .context("invalid upscaler path field length")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the retail executable named by `VICTORY_DISPLAY_PROFILE_TEST_IMAGE`
    /// (outside the repository): the upscaler path at each scale; the scaled
    /// branch then loads the mode's scale and the noted mode is its
    /// FidelityFX mode. Without it, nothing is checked.
    #[test]
    fn patches_the_upscaler_path() {
        let Some(path) = std::env::var_os("VICTORY_DISPLAY_PROFILE_TEST_IMAGE") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        for mode in [Mode::Dlaa, Mode::Quality, Mode::Balanced, Mode::Performance, Mode::UltraPerformance] {
            let mut image = victory_loader::prepare(&bytes).unwrap();
            prepare_upscaler(&mut image, mode).unwrap();
            assert_eq!(*field::<8>(&mut image, RENDERER_SELECTION).unwrap(), [0xb8, 7, 0, 0, 0, 0x90, 0x90, 0x90]);
            let sizing = *field::<14>(&mut image, UPSCALER_SIZING).unwrap();
            assert_eq!(sizing[1], mode.ffx_mode());
            assert_eq!(sizing[12..], [0xeb, 0x0a]);
            // The jump lands on the scaled load.
            assert_eq!(UPSCALER_SIZING + 14 + 0x0a, SCALED_LOAD);
            let disp = i32::from_le_bytes(*field::<4>(&mut image, SCALED_LOAD + 4).unwrap());
            let loaded = (SCALED_LOAD + 8).wrapping_add_signed(disp);
            assert_eq!(f32::from_le_bytes(*field::<4>(&mut image, loaded).unwrap()), mode.scale());
            assert_eq!(f32::from_le_bytes(*field::<4>(&mut image, TEMPORAL_SCALE).unwrap()), mode.scale());
            // The shared constant stays as it was.
            assert_eq!(*field::<4>(&mut image, UPSCALER_SCALE).unwrap(), (2.0f32 / 3.0).to_le_bytes());
            // Patched once, refused.
            assert!(prepare_upscaler(&mut image, mode).is_err());
        }
    }
}
