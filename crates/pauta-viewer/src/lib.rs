//! A native window that shows a score rendered by pauta, with the practice cursor (milestone M6).
//! A viewer and test bed for the `Score` API, not the practice app.
//!
//! Pages are drawn by pauta-engrave's raster backend into pixel buffers at the window's scale
//! factor ([`tiles`]), cached and redrawn per page by [`viewer::Viewer`], and shown as Slint
//! images in a scroll view ([`app`]). [`headless`] renders the same window off-screen.

pub mod app;
pub mod headless;
pub mod pages;
pub mod tiles;
pub mod viewer;
