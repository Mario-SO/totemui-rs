//! What the components are built from. Nothing here is public API.
//!
//! `docs/ARCHITECTURE.md` says when to reach for each module.

// Every module serves several components, some of which are not ported yet.
#![allow(dead_code)]

pub(crate) mod art;
pub(crate) mod control;
pub(crate) mod editor;
pub(crate) mod frame;
pub(crate) mod gesture;
pub(crate) mod keycap;
pub(crate) mod levels;
pub(crate) mod number;
pub(crate) mod paragraph;
pub(crate) mod part;
pub(crate) mod pixels;
pub(crate) mod pointer;
pub(crate) mod position;
pub(crate) mod range;
pub(crate) mod scope;
pub(crate) mod state;
pub(crate) mod text;
pub(crate) mod timeline;
pub(crate) mod trace;
pub(crate) mod wheel;
