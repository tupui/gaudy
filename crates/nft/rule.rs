// The render rule: how a token's picture is made from its draw. It is part of
// the manifest, whose hash the contract keeps, so every token can be drawn
// again from the chain. Shared by build.rs (through folder.rs), which writes
// it into the manifest, and src/render.rs, which follows it.

/// Bumped whenever anything below or in src/render.rs changes a pixel.
pub const RENDER: u32 = 1;
/// The picture's side, in pixels: every layer's.
pub const SIZE: u32 = 900;
/// The patch's coordinates are on a frame this wide.
pub const FRAME: u32 = 1000;
/// The patch's cloth, and its thread per tier: plain, cool, legendary.
pub const CLOTH: &str = "#050604";
pub const THREADS: [&str; 3] = ["#c6ff1a", "#d8dde6", "#ffc83d"];
/// The patch's font, Rubik Mono One (OFL), and its SHA-256.
pub const FONT: &str = "fonts/rubik-mono-one.ttf";
