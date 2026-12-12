// SPDX-License-Identifier: GPL-3.0-or-later
//! **Console** family: ports of MindMeld Modular by Marc Boulé and Steve Baker
//! (source code GPL-3.0-or-later, Copyright 2019-2023, https://github.com/MarcBoule/MindMeldModular).
//! The MindMeld logo and panel art are not used; panels and names are our own.

use crate::rack::Origin;

pub mod patchmaster;
pub mod eqmaster;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "MindMeldModular", model, license: "GPL-3.0-or-later", copyright: "Copyright 2019-2023 Marc Boulé and Steve Baker" }
}

/// MindMeld `RefreshCounter` (u16; upstream staggers the start randomly, here it starts at 0).
#[derive(Clone, Copy, Default)]
pub(crate) struct Refresh(pub u16);
impl Refresh {
    #[inline]
    #[allow(dead_code)]
    pub fn process_inputs(&self) -> bool {
        (self.0 & 0xF) == 0
    }
    #[inline]
    pub fn process_lights(&mut self) -> bool {
        self.0 += 1;
        if self.0 >= 256 {
            self.0 = 0;
            true
        } else {
            false
        }
    }
}
