//! 動きの計画 (design/motion/NN.md) の部品。場面のまとまりごとにファイルを分ける (同時に描けるように)。
//! 部品は各ファイルの PARTS に足すと、build が out/svg に書き出し、reveal/NN/*.toml の [[cut]] の pic で使える
pub mod kit;
pub mod s00_03;
pub mod s05_08;
pub mod s09_11;
pub mod s12_16;
pub mod s17_19;
pub mod gags;
pub mod v02;

use crate::scenes::Scene;

pub fn all() -> impl Iterator<Item = &'static Scene> {
    [s00_03::PARTS, s05_08::PARTS, s09_11::PARTS, s12_16::PARTS, s17_19::PARTS, gags::PARTS, v02::PARTS].into_iter().flatten()
}
