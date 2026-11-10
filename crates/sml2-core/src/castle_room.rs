//! Bank-24 castle room scripts.
//!
//! `$3E00` only switches banks and jumps, so the three room "scripts" are
//! ordinary code: `$4A81` for the coin doors (screens 9-12), `$4512` and
//! `$4028` for the two bell rooms (screens 13/14). They share one helper set
//! (`$60C41` preview, `$60D08` walk, `$60D32` reveal decode, `$60D80` marker,
//! `$60DC7` award, `$60EB5`/`$60EE6`/`$6106D` commit) and a state byte
//! (`sCastleState`) that each frame's bank-15 screen handler dispatches on.
//!
//! The sprite table is the 48 bytes at `$A6B5` read as 3-byte records
//! `(x, y, id)`; the `sMapSpriteNPage/X/Y/Id` names in `ram.asm` describe
//! the hub's 4-byte view, so this module indexes the bytes by address instead.

use crate::castle::CastleScripts;
use crate::room_sprites::RoomSpriteTable;

/// `sMapSprite0Page`: the 16-record, 3-byte-per-record sprite table.
pub const SPRITES_AT: u16 = 0xA6B5;
pub const SPRITE_BYTES: usize = 48;

/// `$4C4D` (inside the `$4A81` blob): `sCurPowerup` -> preview tile.
pub const POWERUP_PREVIEW_AT: usize = 0x4C4D - 0x4A81;
pub const POWERUP_PREVIEW_LEN: usize = 12;

/// `$4C51` (inside the `$4A81` blob): `sCastleItemIndex` -> preview tile.
pub const ITEM_PREVIEW_AT: usize = 0x4C51 - 0x4A81;

/// `$4F5A` table block (`coin_room_tables`).
pub const TABLE_SPRITE3_PHASE: [usize; 4] = [0x00, 0x04, 0x08, 0x0C];
pub const TABLE_ITEM_SFX: usize = 0x10;
pub const TABLE_NODE_ITEM_PTRS: usize = 0x1C;
pub const TABLE_ITEM_COLUMNS: usize = 0x24;
pub const TABLE_WALK_OFFSETS: usize = 0x4E;
pub const TABLE_REVEAL_STEPS: usize = 0x73;

// Sprite-table addresses the `$4A81` script touches.
const SPRITE1_PAGE: u16 = 0xA6B9;
const SPRITE1_X: u16 = 0xA6BA;
const SPRITE2_PAGE: u16 = 0xA6BD;
const SPRITE2_ID: u16 = 0xA6C0;
const SPRITE3_PAGE: u16 = 0xA6C1;
const SPRITE3_X: u16 = 0xA6C2;
const SPRITE3_Y: u16 = 0xA6C3;
const SPRITE3_ID: u16 = 0xA6C4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomKind {
    /// `$4A81`, screens 9-12.
    CoinRooms,
    /// `$4512`, screen 13.
    BellRoomA,
    /// `$4028`, screen 14.
    BellRoomB,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoomInput {
    pub keys_pressed: u8,
    pub keys_held: u8,
    pub frame: u8,
    pub node: u8,
    /// `rDIV` for reads the frame has no queued value for
    /// ([`CastleRoom::div_reads`]).
    pub div: u8,
    /// `$FF97`, which the shuffle adds after `rDIV`.
    pub ff97: u8,
}

/// The bytes the scripts touch outside their own RAM block.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoomRewards {
    pub powerup: u8,
    /// BCD.
    pub lives: u8,
    /// BCD.
    pub coins_low: u8,
    pub coins_high: u8,
    pub save: bool,
    /// The award set `sLives` to BCD 99 (`153` in the ROM's literal), which is
    /// the real 99-up producer. Achievement observation uses this instead of
    /// inferring a 99-up from a life delta.
    pub is_99up: bool,
}

/// One of the five `$0D`-screen slots (`$A7D0` value, `$A7DA` counter,
/// `$A7DF` delay).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoomSlot {
    pub value: u8,
    pub counter: u8,
    pub delay: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastleRoom {
    pub kind: RoomKind,
    /// `sCastleState`.
    pub state: u8,
    /// `sCastleStateTimer`.
    pub timer: u8,
    /// `sCastleWalkScriptIdx`.
    pub walk_idx: u8,
    /// `sCastleRevealProgress`.
    pub reveal_progress: u8,
    /// `sCastleRevealTick`.
    pub reveal_tick: u8,
    /// `sCastleItemIndex`.
    pub item_index: u8,
    /// `sCastleItemPreview`.
    pub item_preview: u8,
    /// `sCastleSavedPowerup`.
    pub saved_powerup: u8,
    /// `sCastleItemReached`.
    pub item_reached: u8,
    /// `sCastleMarkerCol`.
    pub marker_col: u8,
    /// `sCastleShufflePhase`.
    pub shuffle_phase: u8,
    /// Whether `$60EE6` has rewritten the three bulb tiles since the room's
    /// graphics were loaded (until then they keep the loaded art).
    pub bulbs_written: bool,
    /// `sCastleWalkPhase`.
    pub walk_phase: u8,
    /// `sMapSprite1AnimCount`.
    pub anim_count: u8,
    /// `sMapAnimStep`.
    pub anim_step: u8,
    /// `sMapAnimAccum`.
    pub anim_accum: u8,
    /// `sCurPowerup` as the script sees it.
    pub powerup: u8,
    /// The 16 3-byte records at `$A6B5`.
    pub sprites: [u8; SPRITE_BYTES],
    /// The 48-byte patch list at `$A7D0`.
    pub patches: [u8; 48],
    /// `$A7DA`/`$A7DF`: five slots.
    pub slots: [RoomSlot; 5],
    /// `sCastleSlotIndex` (`$A7E9`).
    pub slot_index: u8,
    /// Sprite staging (`$FFC4..$C7`): y, x, sprite id, palette override.
    pub oam: [u8; 4],
    /// `sSfxRequest0`/`1`/`2`.
    pub sfx: [u8; 3],
    /// `sMusicRequest`.
    pub music: u8,
    /// `sGoalBell`.
    pub goal_bell: u8,
    /// The active script blob and its table blocks, copied at room entry.
    script: Vec<u8>,
    /// The `$4A81` blob: the shared `$4C4D`/`$4C51` preview tables live there
    /// for all three rooms.
    shared: Vec<u8>,
    tables: Vec<u8>,
    items: Vec<u8>,
    /// `sCastleScriptPtrLo/Hi` and its loop-back copy (bank-24 address).
    pub script_ptr: u16,
    pub script_ptr_copy: u16,
    /// The `$4A1A`/`$4A2F`/`$4A58` slot tables.
    bell_tables: [Vec<u8>; 3],
    /// `sMapPatchList`/`sMapPatch1Id` for the five `$0D` slots.
    pub patch_state: [u8; 5],
    pub patch_id: [u8; 5],
    /// `sCastleSpriteAnimState`/`Timer` (`$A7B3`/`$A7B4`).
    pub anim_state: u8,
    pub anim_timer: u8,
    /// `sCastleDecorSlotA`/`B` (`$A7B0`/`$A7B1`).
    pub decor_a: u8,
    pub decor_b: u8,
    /// `sMapRandAccum` (`$A7B7`), shared with the map's zone animations; the
    /// map hands its value in and takes it back around each tick.
    pub rand_accum: u8,
    /// This frame's `rDIV` reads in ROM order, when the host knows them; each
    /// shuffle read takes the next one, then falls back to [`RoomInput::div`].
    pub div_reads: std::collections::VecDeque<u8>,
    /// The room's `$9800` tilemap, for `$60290`'s tile scan.
    tilemap: Vec<u8>,
    /// `$6734`/`$6761`: the two bell rooms' sprite lists.
    sprite_lists: [Vec<u8>; 2],
    /// `$51B1`: the metasprite table `$6106D` uses in all six minigame rooms.
    metasprites: RoomSpriteTable,
    /// The same bank-24 block from `$51B1`, read raw for `$610DD`'s patch
    /// shapes (pointer table at `$5213`).
    room_block: Vec<u8>,
    /// `$5297`: `$FFC6` is a sprite id into this table, not a tile number.
    sprite_metas: crate::room_sprites::SpriteMetas,
    /// `$3EBD5`'s bank-16 prize strips, one per coin door.
    panels: Vec<u8>,
    /// The strip row `$3EBD5` drew from on the last frame sync.
    panel_row: u8,
}

impl CastleRoom {
    /// A coin room as `$3F35A` stages it: Mario's OAM entry at `(156, 40)`.
    pub fn coin(scripts: &CastleScripts) -> Self {
        Self {
            kind: RoomKind::CoinRooms,
            state: 0,
            timer: 0,
            walk_idx: 0,
            reveal_progress: 0,
            reveal_tick: 0,
            item_index: 0,
            item_preview: 0,
            saved_powerup: 0,
            item_reached: 0,
            marker_col: 0,
            shuffle_phase: 0,
            bulbs_written: false,
            walk_phase: 0,
            anim_count: 0,
            anim_step: 0,
            anim_accum: 0,
            powerup: 0,
            sprites: [0; SPRITE_BYTES],
            patches: [0; 48],
            slots: [RoomSlot::default(); 5],
            slot_index: 0,
            oam: [156, 40, 0, 0],
            sfx: [0; 3],
            music: 0,
            goal_bell: 0,
            script: scripts.blob("coin_room_script").unwrap_or(&[]).to_vec(),
            shared: scripts.blob("coin_room_script").unwrap_or(&[]).to_vec(),
            tables: scripts.blob("coin_room_tables").unwrap_or(&[]).to_vec(),
            items: scripts.blob("coin_room_items").unwrap_or(&[]).to_vec(),
            script_ptr: 0x4A1A,
            script_ptr_copy: 0x4A1A,
            bell_tables: [
                scripts.blob("bell_slots_0").unwrap_or(&[]).to_vec(),
                scripts.blob("bell_slots_1").unwrap_or(&[]).to_vec(),
                scripts.blob("bell_slots_2").unwrap_or(&[]).to_vec(),
            ],
            patch_state: [0; 5],
            patch_id: [0; 5],
            anim_state: 0,
            anim_timer: 0,
            decor_a: 0,
            decor_b: 0,
            rand_accum: 0,
            div_reads: std::collections::VecDeque::new(),
            tilemap: Vec::new(),
            sprite_lists: [
                scripts.blob("bell_room_a_sprites").unwrap_or(&[]).to_vec(),
                scripts.blob("bell_room_b_sprites").unwrap_or(&[]).to_vec(),
            ],
            metasprites: RoomSpriteTable::new(
                0x51B1,
                scripts.blob("room_metasprites").unwrap_or(&[]),
            ),
            room_block: scripts.blob("room_metasprites").unwrap_or(&[]).to_vec(),
            sprite_metas: crate::room_sprites::SpriteMetas::new(
                scripts.blob("sprite_metasprites").unwrap_or(&[]),
            ),
            panels: scripts.blob("coin_room_panels").unwrap_or(&[]).to_vec(),
            panel_row: 0,
        }
    }

    /// A bell room as `$3F4B1`/`$3F5A4` stage it.
    pub fn bell_a(scripts: &CastleScripts) -> Self {
        let mut room = Self::coin(scripts);
        // `$607AA` -> `$6106D` expands the bell room through `$51B1`.
        // `$62E6` is only used by the zone/initial-list expander `$3E277`.
        room.kind = RoomKind::BellRoomA;
        room.script = scripts.blob("bell_room_a_script").unwrap_or(&[]).to_vec();
        room
    }

    /// The second bell room (`$4028`, screen 14). `tilemap` is the screen's
    /// `$9800` copy (`$3F5A4` loads 576 bytes); `$60290` scans it for `$3C`/
    /// `$3D` tiles.
    pub fn bell_b(scripts: &CastleScripts, tilemap: &[u8]) -> Self {
        let mut room = Self::coin(scripts);
        // `$60461` -> `$6106D` uses the same `$51B1` room table.
        room.kind = RoomKind::BellRoomB;
        room.script = scripts.blob("bell_room_b_script").unwrap_or(&[]).to_vec();
        room.tilemap = tilemap.to_vec();
        room
    }

    /// `$3F4B1`: stage screen 13. `$4A1A`/`$4A2F`/`$4A58` is picked by the
    /// timer's low nibble, the five slots start at 2/26/50/74/98 and the
    /// `$6734` sprite list fills the table.
    pub fn enter_bell_a(scripts: &CastleScripts, timer_high: u8) -> Self {
        let mut room = Self::bell_a(scripts);
        room.script_ptr = match timer_high & 0x0F {
            0 => 0x4A1A,
            1 => 0x4A2F,
            _ => 0x4A58,
        };
        room.script_ptr_copy = room.script_ptr;
        // `$3F4B1`: `$737F` straight into `$FFC6`.
        room.oam = [124, 240, 0, 0];
        room.refresh_oam_tile(scripts);
        room.sfx[0] = 5;
        for s in 0..5 {
            room.patch_id[s] = 144;
            room.patch_state[s] = 3;
        }
        for (s, delay) in [2u8, 26, 50, 74, 98].into_iter().enumerate() {
            room.slots[s].delay = delay;
        }
        room.slot_index = 0;
        room.music = 21;
        room.goal_bell = 0;
        room.load_sprite_list(0);
        room
    }

    /// `$3F5A4`: stage screen 14 from the `$6761` sprite list.
    pub fn enter_bell_b(scripts: &CastleScripts, tilemap: &[u8]) -> Self {
        let mut room = Self::bell_b(scripts, tilemap);
        room.oam = [124, 240, 0, 0];
        room.refresh_oam_tile(scripts);
        room.sfx[0] = 5;
        room.music = 21;
        room.goal_bell = 0;
        room.load_sprite_list(1);
        room
    }

    /// `$3F3B9`..`$3F45E`: stage a coin room (screens 9-12). `$3F35A` sets
    /// Mario's OAM position to `(x=40, y=156)`; `$3F495` asks for SFX 5 (the door's
    /// music 21 comes from `MapSim`'s door entry).
    pub fn enter_coin(scripts: &CastleScripts, screen: u8) -> Self {
        let mut room = Self::coin(scripts);
        // `$3F307` starts the room in state 4, which walks Mario up from the
        // bottom edge (`$60C7D`) before the idle state 0.
        room.state = 4;
        // `$3F35A`: `$737F` then `add $10`.
        room.oam = [156, 40, 0, 0];
        room.refresh_oam_tile(scripts);
        room.sfx[0] = 5;
        let name = format!("coin_room_{screen}_sprites");
        room.stage_list(scripts.blob(&name).unwrap_or(&[]));
        room
    }

    /// `$3E2A2`: clear the sprite and patch tables, then load the two 3-byte
    /// record runs that follow the list's `$FF` terminator.
    /// The room's sprite records expanded through its metasprite table, for
    /// the renderer's OAM pass (`$6109B`'s output).
    /// The metasprite API returns `(x, y, tile, attr)`; the map renderer wants
    /// hardware OAM order `(y, x, tile, attr)`, and an OAM y of 0 is off-screen.
    ///
    /// The room stages Mario or the `$4C4D`/`$4C51` item preview in
    /// `$FFC4..$C7`; `$5297` expands its sprite id before the room decorations.
    /// `$60464`, `$607BF` and `$60D02` call it whatever the id: id 0 is big
    /// Mario standing.
    /// The first record at `$A6B5` is the expander's blank `$7F` placeholder.
    pub fn oam_cells(&self) -> Vec<(u8, u8, u8, u8)> {
        self.oam_cells_from(&self.metasprites, None)
    }

    /// [`Self::oam_cells`] through another revision's decoration table.
    /// `mappings` replaces `$5297` the way DX does: `$465A` sends Mario and
    /// Luigi through banks `$2C`/`$2D` instead of the bank-1 table.
    pub fn oam_cells_from(
        &self,
        metasprites: &crate::room_sprites::RoomSpriteTable,
        mappings: Option<&[Vec<crate::object::MappingEntry>]>,
    ) -> Vec<(u8, u8, u8, u8)> {
        let mut cells = Vec::new();
        if let Some(mappings) = mappings {
            if let Some(sprite) = mappings.get(usize::from(self.oam[2])) {
                for entry in sprite {
                    cells.push((
                        self.oam[0].wrapping_add(entry.y as u8),
                        self.oam[1].wrapping_add(entry.x as u8),
                        entry.tile,
                        entry.attr,
                    ));
                }
            }
        } else {
            for (x, y, tile, attr) in
                self.sprite_metas
                    .expand(self.oam[2], self.oam[1], self.oam[0])
            {
                cells.push((y, x, tile, attr));
            }
        }
        for index in 1..16 {
            let at = index * 3;
            let (x, y, id) = (self.sprites[at], self.sprites[at + 1], self.sprites[at + 2]);
            if x == 0xFF || id == 0xFF {
                continue;
            }
            cells.extend(
                metasprites
                    .expand(id, x, y)
                    .into_iter()
                    .filter(|&(_, y, _, _)| y != 0)
                    .map(|(x, y, tile, attr)| (y, x, tile, attr)),
            );
        }
        cells
    }

    fn stage_list(&mut self, list: &[u8]) {
        self.sprites = [0xFF; SPRITE_BYTES];
        self.patches = [0xFF; 48];
        let mut at = 0;
        for index in 0..16 {
            let Some(record) = list.get(at..at + 3) else {
                return;
            };
            if record[0] == 0xFF {
                break;
            }
            self.sprites[index * 3..index * 3 + 3].copy_from_slice(record);
            at += 3;
        }
        // The `$FF` separator follows even a full table: bell room B's list
        // has exactly 16 sprite records before its patches.
        if list.get(at) == Some(&0xFF) {
            at += 3;
        }
        for index in 0..16 {
            let Some(record) = list.get(at..at + 3) else {
                return;
            };
            if record[0] == 0xFF {
                break;
            }
            self.patches[index * 3..index * 3 + 3].copy_from_slice(record);
            at += 3;
        }
    }

    /// `$3E2A2`'s sprite list: 3-byte records until an `$FF` record.
    /// `$3E2A2` on a bell room's list: its sprite records and then the patch
    /// records after the `$FF` separator (the nine rung slots, the four start
    /// markers), which [`Self::bg_tile`] draws for the bell's tile scan.
    fn load_sprite_list(&mut self, which: usize) {
        let list = self.sprite_lists[which].clone();
        self.stage_list(&list);
    }

    /// The `$4A1A`/`$4A2F`/`$4A58` byte at a bank-24 address.
    fn table_byte(&self, addr: u16) -> u8 {
        for (index, base) in [0x4A1Au16, 0x4A2F, 0x4A58].into_iter().enumerate() {
            if addr >= base {
                if let Some(byte) = self.bell_tables[index].get((addr - base) as usize) {
                    return *byte;
                }
            }
        }
        0
    }

    /// One frame of the screen's bank-24 handler. `scripts` supplies the
    /// extracted tables (`coin_room_script`/`coin_room_tables`/`coin_room_items`).
    pub fn tick(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        self.powerup = rewards.powerup;
        match self.kind {
            RoomKind::CoinRooms => self.coin_tick(input, rewards),
            RoomKind::BellRoomA => self.bell_a_tick(input, rewards),
            RoomKind::BellRoomB => self.bell_b_tick(input, rewards),
        }
    }

    /// `sMapSpriteN*` as an absolute address in the 48-byte table.
    pub fn sprite(&self, addr: u16) -> u8 {
        self.sprites
            .get(addr.wrapping_sub(SPRITES_AT) as usize)
            .copied()
            .unwrap_or(0)
    }

    pub fn set_sprite(&mut self, addr: u16, value: u8) {
        if let Some(slot) = self.sprites.get_mut(addr.wrapping_sub(SPRITES_AT) as usize) {
            *slot = value;
        }
    }

    fn coin_tick(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if self.script.is_empty() || self.tables.is_empty() || self.items.is_empty() {
            return;
        }
        let script = std::mem::take(&mut self.script);
        let tables = std::mem::take(&mut self.tables);
        let items = std::mem::take(&mut self.items);
        {
            let (script, tables, items) = (&script[..], &tables[..], &items[..]);
            match self.state {
                0 => {
                    // `$4A81`: the room waits with the idle animation until
                    // the intro page counter reaches 7 and A is pressed.
                    if self.sprite(SPRITE2_PAGE) == 7 && input.keys_pressed & 0x01 != 0 {
                        self.state = 5;
                        self.walk_idx = 0;
                        self.sfx[0] = 1;
                        self.coin_state5(input, rewards, script, tables, items);
                    } else {
                        self.coin_idle_anim(input, script, tables);
                    }
                }
                1 => self.coin_state1(input, rewards, script, tables, items),
                2 => self.coin_state2(input, rewards, script, tables),
                4 => self.coin_state4(input, script, tables),
                5 => self.coin_state5(input, rewards, script, tables, items),
                6 => self.coin_state6(input, script, tables),
                _ => self.coin_commit(input, tables),
            }
        }
        self.script = script;
        self.tables = tables;
        self.items = items;
    }

    /// `$60AA7`: the page oscillation, the intro page step and the reveal
    /// countdown shared by states 0/1/5.
    fn coin_idle_anim(&mut self, input: RoomInput, script: &[u8], tables: &[u8]) {
        let mut page = self.sprite(SPRITE1_PAGE);
        self.anim_count = self.anim_count.wrapping_add(1);
        if self.anim_count < 0x28 {
            page = page.wrapping_add(1);
        } else if self.anim_count >= 0x50 {
            self.anim_count = 0;
            page = page.wrapping_add(1);
        } else {
            page = page.wrapping_sub(1);
        }
        self.set_sprite(SPRITE1_PAGE, page);
        if input.frame & 0x07 == 0 && self.sprite(SPRITE2_PAGE) != 7 {
            let p = self.sprite(SPRITE2_PAGE).wrapping_add(1);
            self.set_sprite(SPRITE2_PAGE, p);
        }
        self.reveal_progress = self.reveal_progress.wrapping_sub(2);
        self.reveal_tick = self.reveal_tick.wrapping_add(1);
        self.coin_commit(input, tables);
        let _ = script;
    }

    /// `$60D08`: step Mario's OAM x by the `$4FA8` walk table and set the
    /// preview tile. Returns without moving at the `$80` terminator.
    fn coin_walk_anim(&mut self, script: &[u8], tables: &[u8]) {
        let preview = self.preview_tile(script);
        self.oam[2] = preview;
        // `$4FA8` is in the `$4F5A` table block, not the `$4A81` script.
        let Some(&delta) = tables.get(TABLE_WALK_OFFSETS + self.walk_idx as usize) else {
            return;
        };
        if delta == 0x80 {
            return;
        }
        self.walk_idx = self.walk_idx.wrapping_add(1);
        self.oam[0] = self.oam[0].wrapping_add(delta);
        self.oam[2] = self.preview_tile(script).wrapping_add(8);
    }

    /// `$737F`: `$738B[sCurPowerup]` — the same table `$4C4D` mirrors; the coin
    /// room adds `$10` to it, the bell rooms use it as is.
    pub fn powerup_tile(scripts: &CastleScripts, powerup: u8) -> u8 {
        let script = scripts.blob("coin_room_script").unwrap_or(&[]);
        script
            .get(POWERUP_PREVIEW_AT + powerup as usize)
            .copied()
            .unwrap_or(0)
    }

    /// `$3F35A`/`$3F4B1`: `$FFC6` from `$737F`, plus `$10` in the coin rooms.
    pub fn refresh_oam_tile(&mut self, scripts: &CastleScripts) {
        let tile = Self::powerup_tile(scripts, self.powerup);
        self.oam[2] = if self.kind == RoomKind::CoinRooms {
            tile.wrapping_add(0x10)
        } else {
            tile
        };
    }

    /// `$3EBD5`'s RAM side, run once per frame sync on screens 9-12: the
    /// panel row is `sCastleRevealProgress` bits 2-6, and a row past 29
    /// clamps the progress byte itself (`and $77`) while drawing row 29.
    pub fn frame_sync(&mut self) {
        if self.kind != RoomKind::CoinRooms {
            return;
        }
        let row = (self.reveal_progress & 0x7C) >> 2;
        self.panel_row = if row >= 0x1E {
            self.reveal_progress &= 0x77;
            29
        } else {
            row
        };
    }

    /// `$3EBD5`'s `$9800` writes as `(tilemap index, tile)`: nine rows of the
    /// door's prize strip at `$988A`, the purse at `$9823-$9825`, the lives
    /// at `$9863-$9864` (digit tiles `$80-$89`) and, while
    /// `sCastleMarkerCol` bit 7 is set, the 2x2 marker at `$988C + 32*col`.
    pub fn bg_writes(&self, node: u8, coins_low: u8, coins_high: u8, lives: u8) -> Vec<(u16, u8)> {
        let mut writes = Vec::new();
        if self.kind != RoomKind::CoinRooms {
            return writes;
        }
        // `$6C75`: $7B40/$7C2A/$7D14/$7DFE, 234 bytes apart from the blob base.
        let strip = node.wrapping_sub(0x6E) as usize * 234 + self.panel_row as usize * 6;
        if let Some(rows) = self.panels.get(strip..strip + 9 * 6) {
            for (row, tiles) in rows.chunks(6).enumerate() {
                for (col, &tile) in tiles.iter().enumerate() {
                    writes.push((0x8A + row as u16 * 32 + col as u16, tile));
                }
            }
        }
        let digit = |nibble: u8| 0x80 + (nibble & 0x0F);
        writes.extend([
            (0x23, digit(coins_high)),
            (0x24, digit(coins_low >> 4)),
            (0x25, digit(coins_low)),
            (0x63, digit(lives >> 4)),
            (0x64, digit(lives)),
        ]);
        if self.marker_col & 0x80 != 0 {
            let at = 0x8C + u16::from(self.marker_col & 0x0F) * 32;
            writes.extend([(at, 212), (at + 1, 213), (at + 32, 216), (at + 33, 217)]);
        }
        writes
    }

    /// `$60EE6`'s VRAM side for a coin room's tile bank (`$8000`-based tile
    /// numbers). `$3F0E` copies bank 25 `$4530` (the lit bulb, loaded at tile
    /// `$D3`) or `$4D50` (the dark bulb, loaded at tile `$155`) into tiles
    /// `$D3`/`$E7`/`$155`; the shuffle phase picks which one is lit.
    pub fn apply_bulb_tiles(&self, vram: &mut [[u8; 64]]) {
        const BULBS: [usize; 3] = [0xD3, 0xE7, 0x155];
        if self.kind != RoomKind::CoinRooms || !self.bulbs_written || vram.len() <= BULBS[2] {
            return;
        }
        let (lit, dark) = (vram[BULBS[0]], vram[BULBS[2]]);
        for (index, &tile) in BULBS.iter().enumerate() {
            vram[tile] = if index == self.shuffle_phase as usize {
                lit
            } else {
                dark
            };
        }
    }

    /// `$60C41`: `$4C4D[sCurPowerup]` — the preview tile for the current form.
    fn preview_tile(&self, script: &[u8]) -> u8 {
        script
            .get(POWERUP_PREVIEW_AT + self.powerup as usize)
            .copied()
            .unwrap_or(0)
    }

    /// `$60D32`: decode the reveal progress into the item table column.
    fn coin_reveal_decode(&mut self, input: RoomInput, tables: &[u8], items: &[u8]) {
        let mut index = (self.reveal_progress & 0x7C) >> 2;
        if index >= 0x1E {
            self.reveal_progress &= 0x77;
            index = 29;
        }
        let column = self.sprite(SPRITE1_PAGE).wrapping_sub(40) >> 3 & 0x0F;
        let column = tables
            .get(TABLE_ITEM_COLUMNS + (column.wrapping_add(index)) as usize)
            .copied()
            .unwrap_or(0);
        let node = input.node.wrapping_sub(110).wrapping_mul(2);
        let row_ptr = tables
            .get(TABLE_NODE_ITEM_PTRS + node as usize)
            .copied()
            .unwrap_or(0) as u16
            | ((tables
                .get(TABLE_NODE_ITEM_PTRS + node as usize + 1)
                .copied()
                .unwrap_or(0) as u16)
                << 8);
        let offset = row_ptr.wrapping_sub(0x4000).wrapping_add(column as u16) as usize;
        self.item_index = items.get(offset).copied().unwrap_or(0);
        if self.item_index != 0 {
            self.music = 22;
        }
    }

    /// `$60D80`: the item marker byte and its pickup sfx.
    fn coin_marker(&mut self) {
        if self.item_index != 0 {
            return;
        }
        self.marker_col = self.sprite(SPRITE1_PAGE).wrapping_sub(48) >> 3 & 0x0F;
        let mut column = self.sprite(SPRITE1_PAGE).wrapping_sub(40) >> 3 & 0x0F;
        column = column.wrapping_add(self.reveal_progress >> 2);
        while column >= 3 {
            column -= 3;
        }
        let delta = 2u8.wrapping_sub(column);
        self.marker_col = (self.marker_col.wrapping_add(delta)) | 0x80;
        self.sfx[0] = 17;
    }

    /// `$60DC7`: apply the item reward, the sfx and the coin-purse clamp.
    fn coin_award(&mut self, rewards: &mut RoomRewards, tables: &[u8]) {
        self.saved_powerup = rewards.powerup;
        self.item_preview = rewards.powerup;
        if self.item_index == 0 {
            return;
        }
        match self.item_index {
            1 => rewards.powerup = 1,
            2 => rewards.powerup = 2,
            3 => rewards.powerup = 3,
            4 => self.add_lives(rewards, 1),
            5 => self.add_lives(rewards, 3),
            6 => self.add_lives(rewards, 5),
            7 => self.add_lives(rewards, 80),
            8 => {
                rewards.lives = 153;
                rewards.is_99up = true;
            }
            9 => rewards.coins_high = bcd_add(rewards.coins_high, 3).0,
            10 => rewards.coins_high = bcd_add(rewards.coins_high, 5).0,
            11 => self.add_lives(rewards, 32),
            _ => return,
        }
        self.item_preview = rewards.powerup;
        let sfx = tables
            .get(TABLE_ITEM_SFX + self.item_index as usize)
            .copied()
            .unwrap_or(0);
        if sfx == 0x14 {
            self.sfx[1] = sfx;
        } else {
            self.sfx[0] = sfx;
        }
        if rewards.coins_high & 0xF0 != 0 {
            rewards.coins_low = 153;
            rewards.coins_high = 9;
        }
        rewards.save = true;
    }

    fn add_lives(&mut self, rewards: &mut RoomRewards, amount: u8) {
        let (value, carry) = bcd_add(rewards.lives, amount);
        if carry {
            rewards.lives = 153;
            rewards.is_99up = true;
        } else {
            rewards.lives = value;
        }
    }

    /// `$60CF9`: the per-frame commit. The VRAM tile copies (`$60EE6`,
    /// `$6106D`) and the bank-1 call (`$3F44`) are render-side; the RAM part is
    /// the sprite-3 frame byte from `$4F5A`.
    fn coin_commit(&mut self, input: RoomInput, tables: &[u8]) {
        // `$60EE6`: with an item decoded, every fourth frame steps the bulb
        // chase; the tile copies themselves are `bulb_tiles`.
        if self.item_index != 0 && input.frame & 0x03 == 0 {
            self.shuffle_phase = (self.shuffle_phase + 1) % 3;
            self.bulbs_written = true;
        }
        let phase = ((self.reveal_tick & 0x0C) >> 2) as usize;
        let base = match input.node {
            0x6E => TABLE_SPRITE3_PHASE[0],
            0x6F => TABLE_SPRITE3_PHASE[1],
            0x70 => TABLE_SPRITE3_PHASE[2],
            _ => TABLE_SPRITE3_PHASE[3],
        };
        self.set_sprite(SPRITE3_ID, tables.get(base + phase).copied().unwrap_or(0));
    }

    /// `$60C59`: state 5 walks Mario in, then advances the intro page.
    fn coin_state5(
        &mut self,
        input: RoomInput,
        rewards: &mut RoomRewards,
        script: &[u8],
        tables: &[u8],
        items: &[u8],
    ) {
        self.coin_walk_anim(script, tables);
        if self.oam[0] >= 0x6C || input.frame & 0x01 != 0 {
            self.coin_idle_anim(input, script, tables);
            return;
        }
        let id = self.sprite(SPRITE2_ID);
        if id >= 0x0A {
            self.state = 1;
            self.timer = 150;
            self.music = 8;
            self.coin_state1(input, rewards, script, tables, items);
        } else {
            self.set_sprite(SPRITE2_ID, id.wrapping_add(1));
            self.coin_commit(input, tables);
        }
    }

    /// `$60AEC`: the state-1 countdown and reveal.
    fn coin_state1(
        &mut self,
        input: RoomInput,
        rewards: &mut RoomRewards,
        script: &[u8],
        tables: &[u8],
        items: &[u8],
    ) {
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 {
            self.state = 2;
            self.timer = 90;
            self.set_sprite(SPRITE1_X, 2);
            self.coin_reveal_decode(input, tables, items);
            self.set_sprite(SPRITE3_X, 56);
            self.coin_state2(input, rewards, script, tables);
            return;
        }
        self.coin_walk_anim(script, tables);
        if self.timer < 0x78 {
            if self.timer & 0x01 != 0 {
                self.anim_step = self.anim_step.wrapping_add(1);
                if self.anim_step < 3 {
                    self.set_sprite(SPRITE1_X, self.anim_step.wrapping_add(2));
                } else {
                    self.anim_step = 3;
                    self.set_sprite(SPRITE1_X, 2);
                }
            }
            let amount = tables
                .get(TABLE_REVEAL_STEPS + self.timer as usize)
                .copied()
                .unwrap_or(0);
            if amount == 0 {
                self.coin_commit(input, tables);
                return;
            }
            self.reveal_progress = self.reveal_progress.wrapping_sub(amount);
            self.reveal_tick = self.reveal_tick.wrapping_add(1);
            self.anim_accum = self.anim_accum.wrapping_add(amount);
            if self.anim_accum < 3 {
                self.coin_commit(input, tables);
                return;
            }
            self.anim_accum -= 3;
            self.anim_step = 0;
            self.set_sprite(SPRITE1_X, 2);
        } else {
            let mut page = self.sprite(SPRITE1_PAGE);
            if page & 0x07 != 5 {
                self.anim_count = self.anim_count.wrapping_add(1);
                if self.anim_count < 0x28 {
                    page = page.wrapping_add(1);
                } else if self.anim_count >= 0x50 {
                    self.anim_count = 0;
                    page = page.wrapping_add(1);
                } else {
                    page = page.wrapping_sub(1);
                }
                self.set_sprite(SPRITE1_PAGE, page);
            }
            self.reveal_progress = self.reveal_progress.wrapping_sub(2);
            self.reveal_tick = self.reveal_tick.wrapping_add(1);
        }
        self.coin_commit(input, tables);
    }

    /// `$60BBF`: the state-2 item slide and the award trigger.
    fn coin_state2(
        &mut self,
        input: RoomInput,
        rewards: &mut RoomRewards,
        script: &[u8],
        tables: &[u8],
    ) {
        if input.frame & 0x01 != 0 {
            self.coin_commit(input, tables);
            return;
        }
        self.set_sprite(SPRITE3_Y, 255);
        if self.timer < 0x3C {
            self.set_sprite(SPRITE3_X, self.sprite(SPRITE3_X).wrapping_add(1));
            if self.sprite(SPRITE3_X) == 0x4E {
                self.coin_marker();
            }
            self.set_sprite(SPRITE3_PAGE, 32);
            self.set_sprite(SPRITE3_Y, self.item_index.wrapping_add(11));
        }
        self.timer = self.timer.wrapping_sub(1);
        if self.timer != 0 {
            self.coin_commit(input, tables);
            return;
        }
        self.timer = 100;
        self.state = 6;
        self.set_sprite(SPRITE3_Y, 255);
        self.coin_award(rewards, tables);
        self.coin_commit(input, tables);
        let _ = script;
    }

    /// `$60C13`: state 4 walks Mario up from the bottom edge, then state 0.
    fn coin_state4(&mut self, input: RoomInput, script: &[u8], tables: &[u8]) {
        self.oam[2] = self.preview_tile(script).wrapping_add(16);
        self.oam[0] = self.oam[0].wrapping_sub(1);
        if self.oam[0] < 0x7D {
            self.state = 0;
            self.oam[2] = self.preview_tile(script);
            // The ROM also writes `$FFBB = 1`, which nothing in the coin rooms
            // reads; `$FFC7` (`oam[3]`) stays 0.
        }
        self.coin_commit(input, tables);
    }

    /// `$60C94`: state 6 flickers the item preview and ends the room.
    fn coin_state6(&mut self, input: RoomInput, script: &[u8], tables: &[u8]) {
        let flicker = input.frame & 0x0C;
        let preview =
            if self.timer >= 0x19 && self.item_index != 0 && self.item_index < 4 && flicker != 0 {
                match flicker {
                    0x04 => 0,
                    0x08 if self.saved_powerup != 0 => self.saved_powerup,
                    0x08 => self.item_preview,
                    _ => 0,
                }
            } else {
                self.item_preview
            };
        self.oam[2] = script
            .get(POWERUP_PREVIEW_AT + preview as usize)
            .copied()
            .unwrap_or(0);
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 {
            self.state = 3;
        }
        self.coin_commit(input, tables);
    }

    // ---- `$4512`: bell room A (screen 13) ---------------------------------

    fn bell_a_tick(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if self.script.is_empty() {
            return;
        }
        match self.state {
            0 => self.bell_a_state0(input, rewards),
            1 => self.bell_a_state1(input, rewards),
            2 => self.bell_a_state2(input, rewards),
            3 => self.bell_a_state3(input, rewards),
            4 => self.bell_a_state4(input, rewards),
            5 => self.bell_a_state5(input, rewards),
            6 => self.bell_a_state6(input, rewards),
            7 => self.bell_a_state7(input, rewards),
            8 => self.bell_a_state8(input, rewards),
            9 => self.bell_a_state9(input, rewards),
            _ => self.bell_a_commit(input, rewards),
        }
    }

    /// `$4539`: walk Mario up to `$20` and stage the preview tile.
    fn bell_a_state0(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        // `$4539`: `and $01 / jp z, $47AA` — even frames only commit. The
        // walk toward `$20` runs on the odd frames, after `$3C13E` has
        // already incremented the counter.
        if input.frame & 0x01 == 0 {
            self.bell_a_commit(input, rewards);
            return;
        }
        if self.oam[1] == 0x20 {
            self.state = 1;
            self.oam[2] = self.bell_preview();
            self.item_reached = 0;
            self.bell_a_state1(input, rewards);
            return;
        }
        self.oam[1] = self.oam[1].wrapping_add(1);
        if input.frame & 0x02 != 0 {
            self.walk_phase += 1;
            if self.walk_phase >= 3 {
                self.walk_phase = 0;
            }
        }
        self.oam[2] = self
            .bell_preview()
            .wrapping_add(self.walk_phase)
            .wrapping_add(1);
        self.bell_a_commit(input, rewards);
    }

    /// `$60582`: A starts the countdown; otherwise `$60800`'s walk cycle.
    fn bell_a_state1(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.keys_pressed & 0x01 != 0 {
            self.state = 2;
            self.timer = 24;
            self.music = 8;
            self.bell_a_state2(input, rewards);
            return;
        }
        self.bell_a_walk_cycle(input.frame);
        self.bell_a_commit(input, rewards);
    }

    /// `$60800`: the shared walk-cycle byte, complemented timer as direction.
    /// `and $03 / ret z` — the cycle steps on the three frames that are not a
    /// multiple of four.
    fn bell_a_walk_cycle(&mut self, frame: u8) {
        if frame & 0x03 == 0 {
            return;
        }
        let mut e = self.sprite(0xA6B8);
        if self.timer & 0x01 != 0 {
            if e < 0x50 {
                self.timer = !self.timer;
            } else {
                e = e.wrapping_sub(1);
            }
        } else if e >= 0x78 {
            self.timer = !self.timer;
        } else {
            e = e.wrapping_add(1);
        }
        for addr in [0xA6B8, 0xA6BB, 0xA6BE, 0xA6C1, 0xA6C4, 0xA6C7] {
            self.set_sprite(addr, e);
        }
    }

    /// `$605A0`: the 24-frame countdown, one sprite-1 id step every four.
    fn bell_a_state2(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x03 != 0 {
            self.bell_a_commit(input, rewards);
            return;
        }
        if self.timer == 0 {
            self.state = 3;
            self.timer = 0;
            self.bell_a_state3(input, rewards);
            return;
        }
        self.timer = self.timer.wrapping_sub(1);
        self.set_sprite(0xA6BC, self.sprite(0xA6BC).wrapping_add(1));
        self.bell_a_commit(input, rewards);
    }

    /// `$605CA`: step sprite 2's page to `$23`.
    fn bell_a_state3(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x03 != 0 {
            self.bell_a_commit(input, rewards);
            return;
        }
        if self.sprite(0xA6BD) >= 0x23 {
            self.state = 4;
            self.timer = 32;
            self.bell_a_state4(input, rewards);
            return;
        }
        self.set_sprite(0xA6BD, self.sprite(0xA6BD).wrapping_add(1));
        self.bell_a_commit(input, rewards);
    }

    /// `$605EE`: count the timer down, step sprite 1's id back and hand over to
    /// state 9 at `$48` if no item was reached.
    fn bell_a_state4(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x03 != 0 {
            self.bell_a_commit(input, rewards);
            return;
        }
        if self.timer == 0 {
            self.state = 5;
            self.bell_a_state5(input, rewards);
            return;
        }
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 && self.item_reached == 1 {
            self.music = 22;
        }
        self.set_sprite(0xA6BC, self.sprite(0xA6BC).wrapping_sub(1));
        if self.sprite(0xA6BC) == 0x48 && self.item_reached != 1 {
            self.state = 9;
            self.sfx[0] = 17;
        }
        self.bell_a_commit(input, rewards);
    }

    /// `$60639`: step sprite 0's id down below `$1D`.
    fn bell_a_state5(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x01 != 0 {
            self.bell_a_commit(input, rewards);
            return;
        }
        if self.sprite(0xA6B8) < 0x1D {
            self.state = 6;
            self.bell_a_state6(input, rewards);
            return;
        }
        self.set_sprite(0xA6B8, self.sprite(0xA6B8).wrapping_sub(1));
        self.set_sprite(0xA6BB, self.sprite(0xA6B8));
        self.bell_a_commit(input, rewards);
    }

    /// `$6065B`: step sprite 2's page down to `$21`.
    fn bell_a_state6(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x03 != 0 {
            self.bell_a_commit(input, rewards);
            return;
        }
        if self.sprite(0xA6BD) == 0x21 {
            self.state = 7;
            self.timer = 25;
            self.bell_a_state7(input, rewards);
            return;
        }
        self.set_sprite(0xA6BD, self.sprite(0xA6BD).wrapping_sub(1));
        self.bell_a_commit(input, rewards);
    }

    /// `$6067F`: a 25-frame hold, then the item reveal.
    fn bell_a_state7(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x03 != 0 {
            self.bell_a_commit(input, rewards);
            return;
        }
        if self.timer != 0 {
            self.timer = self.timer.wrapping_sub(1);
        } else {
            self.state = 9;
        }
        self.bell_a_commit(input, rewards);
    }

    /// `$469C` / `$606AA`: the preview flicker, then the award and the save.
    fn bell_a_state8(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x03 == 0 {
            self.bell_a_preview(input, rewards);
        }
        self.bell_a_commit(input, rewards);
    }

    fn bell_a_preview(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        let flicker = input.frame & 0x0C;
        let preview = if self.item_index < 3 {
            if flicker == 0 {
                self.item_preview
            } else {
                match flicker {
                    0x04 => 0,
                    0x08 if self.saved_powerup != 0 => self.saved_powerup,
                    0x08 => self.item_preview,
                    _ => 0,
                }
            }
        } else {
            // `$60711`: slot 9 (or slot 11 on screen 14) carries the icon.
            let c = if self.item_index == 3 { 29u8 } else { 30u8 };
            if self.kind == RoomKind::BellRoomB {
                self.set_sprite(0xA6E4, c);
                if self.sprite(0xA6E3) >= 0x62 {
                    self.set_sprite(0xA6E3, self.sprite(0xA6E3).wrapping_sub(1));
                    self.set_sprite(0xA6E2, self.oam[1].wrapping_sub(4));
                } else {
                    self.set_sprite(0xA6E4, 255);
                    self.set_sprite(0xA6E2, 176);
                }
            } else {
                self.set_sprite(0xA6DB, c);
                if self.sprite(0xA6DA) >= 0x60 {
                    self.set_sprite(0xA6DA, self.sprite(0xA6DA).wrapping_sub(1));
                } else {
                    self.set_sprite(0xA6DB, 255);
                }
            }
            self.item_preview
        };
        self.oam[2] = self.preview_for(preview);
        self.timer = self.timer.wrapping_sub(1);
        if self.timer != 0 {
            return;
        }
        rewards.powerup = self.item_preview;
        self.powerup = self.item_preview;
        self.oam[2] = self.preview_for(self.item_preview);
        self.state = 9;
        self.timer = 20;
        rewards.save = true;
    }

    /// `$4764` / `$4772`: walk Mario back down to `$E8`.
    fn bell_a_state9(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x01 == 0 {
            self.bell_a_commit(input, rewards);
            return;
        }
        if self.oam[1] == 0xE8 {
            self.state = 10;
            return;
        }
        self.oam[1] = self.oam[1].wrapping_sub(1);
        if input.frame & 0x02 != 0 {
            self.walk_phase += 1;
            if self.walk_phase >= 3 {
                self.walk_phase = 0;
            }
        }
        self.oam[2] = self
            .bell_preview()
            .wrapping_add(self.walk_phase)
            .wrapping_add(5);
        self.bell_a_commit(input, rewards);
    }

    /// `$607AA`: the slot sprites, five slot steps and the OAM build.
    fn bell_a_commit(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        self.bell_a_slot_sprites();
        for _ in 0..5 {
            self.bell_a_slot_step(input, rewards);
        }
    }

    /// `$607C5`: reveal the slot sprites as the walk byte passes each threshold.
    fn bell_a_slot_sprites(&mut self) {
        for addr in [0xA6C0, 0xA6C3, 0xA6C6, 0xA6C9] {
            self.set_sprite(addr, 255);
        }
        let walk = self.sprite(0xA6BC);
        for (threshold, addr) in [
            (0x3Eu8, 0xA6C0u16),
            (0x46, 0xA6C3),
            (0x4E, 0xA6C6),
            (0x56, 0xA6C9),
        ] {
            if walk < threshold {
                return;
            }
            self.set_sprite(addr, 32);
        }
    }

    /// `$6083C`: one of the five `$0D` slots.
    fn bell_a_slot_step(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if self.slot_index >= 5 {
            self.slot_index = 0;
        }
        let s = self.slot_index as usize;
        match self.patch_state[s] {
            0 => {
                if input.frame & 0x01 != 0 {
                    self.bell_a_slot_commit();
                    return;
                }
                self.patch_id[s] = self.patch_id[s].wrapping_sub(1);
                if self.patch_id[s] < 0x32 {
                    self.patch_id[s] = 142;
                    self.patch_state[s] = 3;
                    self.slots[s].delay = 28;
                    self.bell_a_slot_patch(s, input);
                    return;
                }
                if self.state == 3 && self.slots[s].value < 5 {
                    let y = self.sprite(0xA6BB).wrapping_sub(12);
                    if y < self.patch_id[s] && y.wrapping_add(16) >= self.patch_id[s] {
                        self.patch_state[s] = 1;
                        self.item_reached = 1;
                    }
                }
                self.bell_a_slot_commit();
            }
            1 => {
                self.patch_id[s] = self.sprite(0xA6BB).wrapping_sub(4);
                self.slots[s].counter = self.sprite(0xA6BC).wrapping_add(8);
                if self.state == 7 {
                    self.patch_state[s] = 2;
                }
                self.bell_a_slot_commit();
            }
            2 => {
                self.slots[s].counter = self.slots[s].counter.wrapping_add(1);
                if self.slots[s].counter >= 0x68 {
                    self.patch_state[s] = 3;
                    self.slots[s].delay = 255;
                    self.state = 8;
                    self.timer = 20;
                    self.item_index = self.sprite(0xA6CCu16 + 3 * s as u16).wrapping_sub(24);
                    self.bell_a_award_preview(rewards);
                }
                self.bell_a_slot_commit();
            }
            3 => self.bell_a_slot_patch(s, input),
            _ => self.bell_a_slot_commit(),
        }
    }

    /// `$60965`: a slot's patch entry, gated on the `$4A1A`-family table.
    fn bell_a_slot_patch(&mut self, s: usize, input: RoomInput) {
        self.patch_id[s] = 142;
        self.slots[s].counter = 96;
        let mut byte = self.table_byte(self.script_ptr);
        if byte >= 6 {
            self.script_ptr = self.script_ptr_copy;
            byte = self.table_byte(self.script_ptr);
        }
        self.slots[s].value = byte;
        let sprite = 0xA6CCu16 + 3 * s as u16;
        self.set_sprite(sprite, 255);
        if input.frame & 0x01 != 0 {
            self.bell_a_slot_commit();
            return;
        }
        let delay = self.slots[s].delay;
        if delay == 255 {
            self.bell_a_slot_commit();
            return;
        }
        if delay != 0 {
            self.slots[s].delay = delay.wrapping_sub(1);
            self.bell_a_slot_commit();
            return;
        }
        if self.slots[s].value != 5 {
            self.set_sprite(sprite, self.slots[s].value.wrapping_add(24));
        }
        self.patch_state[s] = 0;
        self.script_ptr = self.script_ptr.wrapping_add(1);
        self.bell_a_slot_commit();
    }

    /// `$609E4`: copy the five slot bytes into sprites 5-8 and rotate.
    fn bell_a_slot_commit(&mut self) {
        for (s, addr) in [0xA6CAu16, 0xA6CD, 0xA6D0, 0xA6D3, 0xA6D6]
            .into_iter()
            .enumerate()
        {
            self.set_sprite(addr, self.patch_id[s]);
        }
        for (s, addr) in [0xA6CBu16, 0xA6CE, 0xA6D1, 0xA6D4, 0xA6D7]
            .into_iter()
            .enumerate()
        {
            self.set_sprite(addr, self.slots[s].counter);
        }
        self.slot_index = self.slot_index.wrapping_add(1);
    }

    /// `$60917`: the slot award, before the room's own preview plays.
    fn bell_a_award_preview(&mut self, rewards: &mut RoomRewards) {
        self.saved_powerup = rewards.powerup;
        self.item_preview = rewards.powerup;
        if self.item_index < 3 {
            self.item_preview = self
                .shared
                .get(ITEM_PREVIEW_AT + self.item_index as usize)
                .copied()
                .unwrap_or(0);
            self.sfx[1] = 20;
            return;
        }
        self.sfx[0] = 9;
        let amount = if self.item_index == 3 { 1 } else { 3 };
        let (value, carry) = bcd_add(rewards.lives, amount);
        if carry {
            rewards.lives = 153;
            rewards.is_99up = true;
        } else {
            rewards.lives = value;
        }
    }

    fn bell_preview(&self) -> u8 {
        self.shared
            .get(POWERUP_PREVIEW_AT + self.powerup as usize)
            .copied()
            .unwrap_or(0)
    }

    fn preview_for(&self, index: u8) -> u8 {
        self.shared
            .get(POWERUP_PREVIEW_AT + index as usize)
            .copied()
            .unwrap_or(0)
    }

    // ---- `$4028`: bell room B (screen 14) ---------------------------------

    fn bell_b_tick(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if self.script.is_empty() {
            return;
        }
        match self.state {
            0 => self.bell_b_state0(input, rewards),
            1 => self.bell_b_state1(input, rewards),
            2 => self.bell_b_state2(input, rewards),
            3 => self.bell_b_state3(input, rewards),
            4 => self.bell_b_state4(input, rewards),
            5 => self.bell_b_state5(input, rewards),
            6 => self.bell_b_state6(input, rewards),
            7 => self.bell_b_state7(input, rewards),
            8 => self.bell_b_commit(input, rewards),
            9 => self.bell_b_state9(input, rewards),
            _ => self.bell_b_commit(input, rewards),
        }
    }

    /// `$4037` state 0 / `$404F`: decorate, then walk up to `$28`.
    fn bell_b_state0(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        self.bell_b_decor_walk(input);
        if input.frame & 0x01 == 0 {
            self.bell_b_commit(input, rewards);
            return;
        }
        if self.oam[1] == 0x28 {
            self.state = 1;
            self.oam[2] = self.bell_preview();
            self.bell_b_state1(input, rewards);
            return;
        }
        self.oam[1] = self.oam[1].wrapping_add(1);
        if input.frame & 0x02 != 0 {
            self.walk_phase += 1;
            if self.walk_phase >= 3 {
                self.walk_phase = 0;
            }
        }
        self.oam[2] = self
            .bell_preview()
            .wrapping_add(self.walk_phase)
            .wrapping_add(1);
        self.bell_b_commit(input, rewards);
    }

    /// `$60097`: held A → state 4; held bit 5 → state 2; held bit 4 → state 3.
    fn bell_b_state1(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        self.bell_b_decor_walk(input);
        if input.keys_held & 0x01 != 0 {
            self.state = 4;
            self.timer = 16;
            self.bell_b_state4(input, rewards);
        } else if input.keys_held & 0x20 != 0 {
            self.state = 2;
            self.timer = 32;
            self.bell_b_state2(input, rewards);
        } else if input.keys_held & 0x10 != 0 {
            self.state = 3;
            self.timer = 32;
            self.bell_b_state3(input, rewards);
        } else {
            self.bell_b_commit(input, rewards);
        }
    }

    /// `$600D3`: the upward walk at `$28` (state 2) and the lower one (state 3).
    fn bell_b_walk_state(&mut self, input: RoomInput, rewards: &mut RoomRewards, target: u8) {
        self.bell_b_decor_walk(input);
        if input.frame & 0x03 == 0 {
            self.bell_b_commit(input, rewards);
            return;
        }
        if self.oam[1] == target || self.timer == 0 {
            self.state = 1;
            self.oam[2] = self.bell_preview();
            self.bell_b_commit(input, rewards);
            return;
        }
        self.timer = self.timer.wrapping_sub(1);
        self.oam[1] = self.oam[1].wrapping_add(1);
        if input.frame & 0x02 != 0 {
            self.walk_phase += 1;
            if self.walk_phase >= 3 {
                self.walk_phase = 0;
            }
        }
        self.oam[2] = self
            .bell_preview()
            .wrapping_add(self.walk_phase)
            .wrapping_add(1);
        self.bell_b_commit(input, rewards);
    }

    fn bell_b_state2(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        self.bell_b_walk_state(input, rewards, 0x28);
    }

    fn bell_b_state3(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        self.bell_b_walk_state(input, rewards, 0x88);
    }

    /// `$60182`: the `$421A` slide, the `$601BA` patch hit and the state-5 setup.
    fn bell_b_state4(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        self.bell_b_decor_sprite(input.frame);
        if input.frame & 0x03 == 0 {
            self.bell_b_commit(input, rewards);
            return;
        }
        if self.timer == 0 {
            self.state = 5;
            self.oam[2] = self.bell_preview();
            let a = self.decor_a as usize;
            let b = self.decor_b as usize;
            self.patches[2 + 3 * a] = 0;
            self.patches[2 + 3 * b] = 0;
            self.set_sprite(0xA6DF, self.oam[1].wrapping_sub(4));
            self.set_sprite(0xA6E1, 42);
            self.anim_state = 3;
            self.bell_b_state5(input, rewards);
            return;
        }
        self.timer = self.timer.wrapping_sub(1);
        let slide = self
            .script
            .get(0x421A - 0x4028 + self.timer as usize)
            .copied()
            .unwrap_or(0);
        self.oam[0] = self.oam[0].wrapping_add(slide);
        self.oam[2] = self.bell_preview().wrapping_add(8);
        if self.timer == 0x08 {
            // `$601BA`: the start column's marker is record 9 + column.
            let index = 9 + ((self.oam[1].wrapping_sub(40) & 0x60) >> 5) as usize;
            self.patches[2 + 3 * index] = 1;
            self.music = 8;
        }
        self.bell_b_commit(input, rewards);
    }

    /// `$6022A`: the bell animation state machine.
    fn bell_b_state5(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x01 == 0 {
            self.bell_b_commit(input, rewards);
            return;
        }
        self.sfx[2] = 4;
        if input.frame & 0x02 != 0 {
            let mut page = self.sprite(0xA6E1).wrapping_add(1);
            if page >= 0x2D {
                page = 42;
            }
            self.set_sprite(0xA6E1, page);
        }
        // `$6024B` tests the state three times in a row, so a scan that finds
        // a rung starts the move in the same frame.
        if self.anim_state == 3 {
            self.bell_b_scan();
        }
        if self.anim_state == 1 {
            self.bell_b_anim_up();
        }
        if self.anim_state == 2 {
            self.bell_b_anim_down();
        }
        self.bell_b_decor_sprite(input.frame);
        self.bell_b_commit(input, rewards);
    }

    /// `$60290`: the `$9800` tile scan that starts the bell wobble.
    fn bell_b_scan(&mut self) {
        let id = self.sprite(0xA6E0).wrapping_sub(1);
        self.set_sprite(0xA6E0, id);
        if id & 0x07 == 0 {
            let offset = ((id & 0xF8).wrapping_sub(16) as u16) << 2;
            let row = self.sprite(0xA6DF).wrapping_sub(12) >> 3;
            let at = offset.wrapping_add(row as u16) as usize;
            let first = self.bg_tile(at);
            let second = self.bg_tile(at + 1);
            if second == 0x3D {
                self.anim_state = 1;
                self.anim_timer = 32;
                return;
            }
            if first == 0x3C {
                self.anim_state = 2;
                self.anim_timer = 32;
                return;
            }
        }
        if self.sprite(0xA6E0) < 0x2A {
            self.state = 6;
            self.set_sprite(0xA6E2, self.sprite(0xA6DF).wrapping_sub(4));
            // `$602E9`: `and $60 / swap a / rrca`, one prize per 32px column.
            self.item_index = (self.sprite(0xA6DF).wrapping_sub(36) & 0x60) >> 5;
            self.set_sprite(0xA6E1, 255);
            self.set_sprite(0xA6E4, 39);
        }
    }

    /// One `$9800` tile as the scan reads it: the room tilemap with `$610DD`'s
    /// patches drawn over it. Each of the 15 `$A7D0` records is `(x, y, id)`
    /// (`id = $FF` draws nothing); `id` indexes the `$5213` pointer table, whose
    /// shapes are `(dx, dy, tile)` runs ending in `$FF`, wrapping at 32. In bell
    /// room B patch 0 is a bare wire that erases one of the nine rungs.
    fn bg_tile(&self, at: usize) -> u8 {
        let byte = |addr: u16| {
            addr.checked_sub(0x51B1)
                .and_then(|i| self.room_block.get(i as usize).copied())
        };
        let (row, col) = ((at / 32) as u8, (at % 32) as u8);
        let mut tile = self.tilemap.get(at).copied().unwrap_or(0);
        for record in self.patches.chunks(3).take(15) {
            let (x, y, id) = (record[0], record[1], record[2]);
            if id == 0xFF {
                continue;
            }
            let entry = 0x5213 + 2 * u16::from(id);
            let (Some(lo), Some(hi)) = (byte(entry), byte(entry + 1)) else {
                continue;
            };
            let mut addr = u16::from_le_bytes([lo, hi]);
            while let Some(dx) = byte(addr).filter(|&dx| dx != 0xFF) {
                let (Some(dy), Some(value)) = (byte(addr + 1), byte(addr + 2)) else {
                    break;
                };
                if (x.wrapping_add(dx) & 0x1F, y.wrapping_add(dy) & 0x1F) == (col, row) {
                    tile = value;
                }
                addr += 3;
            }
        }
        tile
    }

    /// `$60314`: the bell rises.
    fn bell_b_anim_up(&mut self) {
        self.set_sprite(0xA6DF, self.sprite(0xA6DF).wrapping_add(1));
        self.anim_timer = self.anim_timer.wrapping_sub(1);
        if self.anim_timer == 0 {
            self.anim_state = 3;
        }
    }

    /// `$6032A`: the bell falls.
    fn bell_b_anim_down(&mut self) {
        self.set_sprite(0xA6DF, self.sprite(0xA6DF).wrapping_sub(1));
        self.anim_timer = self.anim_timer.wrapping_sub(1);
        if self.anim_timer == 0 {
            self.anim_state = 3;
        }
    }

    /// `$4340`: the item icon's walk in, or Mario's approach to it.
    fn bell_b_state6(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        self.bell_b_decor_sprite(input.frame);
        let icon = self.sprite(0xA6E4);
        if icon != 0xFF {
            if input.frame & 0x0F != 0 {
                self.bell_b_commit(input, rewards);
                return;
            }
            if icon == 0x27 {
                // `$603F9` erases the tile pair and asks for music 22.
                self.music = 22;
            }
            if icon == 0x29 {
                self.set_sprite(0xA6E4, 255);
            }
            if self.sprite(0xA6E4) != 0xFF {
                self.set_sprite(0xA6E4, self.sprite(0xA6E4).wrapping_add(1));
            }
            self.bell_b_commit(input, rewards);
            return;
        }
        let item = self.item_index as u16;
        let page_at = 0xA6B9u16 + 3 * item;
        let page = self.sprite(page_at).wrapping_add(1);
        self.set_sprite(page_at, page);
        if page >= 0x70 {
            self.state = 7;
            self.set_sprite(0xA6BAu16 + 3 * item, 255);
            self.bell_a_award_preview(rewards);
            self.timer = 20;
            self.set_sprite(0xA6E3, 116);
            self.bell_b_state7(input, rewards);
            return;
        }
        self.oam[2] = self.bell_preview();
        let target = self.sprite(0xA6B8u16 + 3 * item).wrapping_add(8);
        if self.oam[1] == target {
            self.bell_b_commit(input, rewards);
            return;
        }
        let step = if self.oam[1] < target {
            self.oam[1] = self.oam[1].wrapping_add(1);
            1
        } else {
            self.oam[1] = self.oam[1].wrapping_sub(1);
            5
        };
        if input.frame & 0x03 == 0 {
            self.walk_phase += 1;
            if self.walk_phase >= 3 {
                self.walk_phase = 0;
            }
        }
        self.oam[2] = self
            .bell_preview()
            .wrapping_add(self.walk_phase)
            .wrapping_add(step);
        self.bell_b_commit(input, rewards);
    }

    /// `$4433`: the shared preview routine.
    fn bell_b_state7(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x03 == 0 {
            self.bell_a_preview(input, rewards);
        }
        self.bell_b_commit(input, rewards);
    }

    /// `$4444`: a 20-frame hold before state 10.
    fn bell_b_state9(&mut self, input: RoomInput, rewards: &mut RoomRewards) {
        if input.frame & 0x01 != 0 {
            self.timer = self.timer.wrapping_sub(1);
            if self.timer == 0 {
                self.state = 10;
            }
        }
        self.bell_b_commit(input, rewards);
    }

    fn bell_b_commit(&mut self, _input: RoomInput, _rewards: &mut RoomRewards) {}

    /// `$6046A`: every eighth frame, re-pick both decor slots. Slot A is
    /// hidden and redrawn on a fresh pick in `0..9` that is not slot B, then
    /// slot B the same way against the new A. Each try reads `rDIV` again.
    fn bell_b_decor_walk(&mut self, input: RoomInput) {
        if input.frame & 0x07 != 0 {
            let a = 0xA6C6 + 3 * self.decor_a as u16;
            let b = 0xA6C6 + 3 * self.decor_b as u16;
            self.set_sprite(a, 37);
            self.set_sprite(b, 37);
            return;
        }
        self.set_sprite(0xA6C6 + 3 * self.decor_a as u16, 255);
        self.decor_a = self.bell_b_pick(input, self.decor_b);
        self.set_sprite(0xA6C6 + 3 * self.decor_a as u16, 37);
        self.set_sprite(0xA6C6 + 3 * self.decor_b as u16, 255);
        self.decor_b = self.bell_b_pick(input, self.decor_a);
        self.set_sprite(0xA6C6 + 3 * self.decor_b as u16, 37);
    }

    /// `$60481`/`$604C1`: `sMapRandAccum += swap(DIV) + DIV + $FF97` until its
    /// low nibble is below 9 and differs from `other`. The ROM loop has no
    /// bound because `rDIV` ticks every 64 M-cycles and a try costs 36, so an
    /// unqueued read advances the fallback by that much per try.
    fn bell_b_pick(&mut self, input: RoomInput, other: u8) -> u8 {
        for tries in 0u32.. {
            let fallback = input.div.wrapping_add((tries * 36 / 64) as u8);
            let div = self.div_reads.pop_front().unwrap_or(fallback);
            self.rand_accum = self
                .rand_accum
                .wrapping_add(div.rotate_left(4).wrapping_add(div))
                .wrapping_add(input.ff97);
            let pick = self.rand_accum & 0x0F;
            if pick < 9 && pick != other {
                return pick;
            }
        }
        unreachable!("the fallback rDIV advances, so some try lands")
    }

    /// `$60269`: both decor slots flash between frames 37 and 38.
    fn bell_b_decor_sprite(&mut self, frame: u8) {
        let value = if frame & 0x08 != 0 { 38 } else { 37 };
        let a = 0xA6C6 + 3 * self.decor_a as u16;
        let b = 0xA6C6 + 3 * self.decor_b as u16;
        self.set_sprite(a, value);
        self.set_sprite(b, value);
    }
}

/// `add`/`daa`: BCD byte add with the carry the ROM's `daa` produces.
fn bcd_add(value: u8, add: u8) -> (u8, bool) {
    let mut lo = (value & 0x0F) + (add & 0x0F);
    let mut hi = (value >> 4) + (add >> 4);
    if lo > 9 {
        lo -= 10;
        hi += 1;
    }
    if hi > 9 {
        hi -= 10;
        return ((hi << 4) | lo, true);
    }
    ((hi << 4) | lo, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scripts() -> CastleScripts {
        CastleScripts::from_parts(
            include_bytes!("../../../extracted/map/castle_scripts.bin").to_vec(),
            include_str!("../../../extracted/map/castle_scripts.json"),
        )
        .expect("castle scripts asset")
    }

    fn input(frame: u8, keys: u8) -> RoomInput {
        RoomInput {
            keys_pressed: keys,
            keys_held: 0,
            frame,
            node: 0x70,
            div: 0,
            ff97: 0,
        }
    }

    /// `$6046A`: every eighth frame both rungs are re-picked from
    /// `sMapRandAccum += swap(DIV) + DIV + $FF97`, A avoiding B, then B
    /// avoiding the new A; each try takes the next queued `rDIV` read.
    #[test]
    fn bell_b_repicks_both_rungs_from_the_shared_shuffle() {
        let scripts = scripts();
        let mut rewards = RoomRewards::default();
        let mut room = CastleRoom::bell_b(&scripts, &tiled());
        room.state = 1;
        room.decor_a = 0;
        room.decor_b = 5;
        room.div_reads = [0x01, 0x02].into();
        room.tick(input(0, 0), &mut rewards);
        assert_eq!((room.decor_a, room.decor_b), (1, 3), "0x11, then 0x33");
        assert_eq!(room.rand_accum, 0x33);

        // A pick equal to the other rung, or 9 and up, takes another read;
        // `$FF97` is added on every try.
        let mut room = CastleRoom::bell_b(&scripts, &tiled());
        room.state = 1;
        room.decor_b = 1;
        room.div_reads = [0x01, 0x01, 0x00].into();
        let mut held = input(0, 0);
        held.ff97 = 0x10;
        room.tick(held, &mut rewards);
        // 0x01: 0x11 + 0x10 = 0x21 (1 = B, retry); 0x01: 0x21 + 0x11 + 0x10 = 0x42.
        assert_eq!(room.decor_a, 2);
        // B: 0x00 adds only $FF97: 0x52 → 2 = A, retry on the fallback div 0.
        assert_eq!(room.decor_b, 3, "0x62 after the unqueued try");
        assert!(room.div_reads.is_empty());
    }

    /// `$4C4D`: the twelve preview tiles, pinned from the ROM.
    #[test]
    fn the_powerup_preview_table_is_the_rom_bytes() {
        let scripts = scripts();
        let table = &scripts.blob("coin_room_script").unwrap()
            [POWERUP_PREVIEW_AT..POWERUP_PREVIEW_AT + POWERUP_PREVIEW_LEN];
        assert_eq!(
            table,
            &[
                0x20, 0x00, 0x45, 0x70, 0x01, 0x03, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00
            ]
        );
    }

    /// `$4A81`: state 0 needs sprite 2 page 7 and A; the press starts the walk
    /// and applies the walk table's first offset.
    #[test]
    fn state_zero_gates_on_the_intro_page_and_a() {
        let scripts = scripts();
        let mut room = CastleRoom::coin(&scripts);
        let mut rewards = RoomRewards::default();
        room.set_sprite(SPRITE2_PAGE, 7);
        room.tick(input(0, 0x00), &mut rewards);
        assert_eq!(room.state, 0, "no press, no room");

        room.tick(input(0, 0x01), &mut rewards);
        assert_eq!(room.state, 5, "$4A81 sets state 5");
        assert_eq!(room.sfx[0], 1);
        assert_eq!(room.walk_idx, 1);
        assert_ne!(room.oam[0], 156, "Mario stepped toward the item");
    }

    /// `$60BBF`: the state-2 timer expiring awards the item, holds state 6 for
    /// 100 frames and then reports state 3 (`$3F4A0`'s return condition).
    #[test]
    fn the_coin_room_awards_and_returns() {
        let scripts = scripts();
        let mut room = CastleRoom::coin(&scripts);
        let mut rewards = RoomRewards::default();
        room.item_index = 1;
        room.state = 2;
        room.timer = 1;
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(room.state, 6, "$60BF3 -> state 6");
        assert_eq!(room.timer, 100, "the reveal holds for 100 frames");
        assert_eq!(rewards.powerup, 1, "item 1 is the mushroom");
        assert_eq!(room.saved_powerup, 0, "saved before the award");
        assert_eq!(room.item_preview, 1);
        assert!(rewards.save, "$2934 is asked for a save");
        assert_eq!(room.sfx[1], 0x14, "$4F6A[1] is the second-slot sfx");

        let mut guard = 0;
        while room.state != 3 && guard < 200 {
            room.tick(input(guard as u8, 0), &mut rewards);
            guard += 1;
        }
        assert_eq!(room.state, 3);
        assert_eq!(guard, 100);
    }

    /// `$4FCD` is the per-frame reveal amount; index 0 and 89 are both 1, and
    /// `$4FA8` starts with the four `$FC` steps.
    #[test]
    fn the_reveal_and_walk_tables_are_the_rom_bytes() {
        let scripts = scripts();
        let table = scripts.blob("coin_room_tables").unwrap();
        assert_eq!(table[TABLE_REVEAL_STEPS], 1);
        assert_eq!(table[TABLE_REVEAL_STEPS + 89], 1);
        assert_eq!(
            &table[TABLE_WALK_OFFSETS..TABLE_WALK_OFFSETS + 4],
            &[0xFC; 4]
        );
    }

    /// `$4539`: Mario steps toward `$20` on odd frames only.
    #[test]
    fn bell_room_a_walks_in_on_odd_frames() {
        let scripts = scripts();
        let mut room = CastleRoom::enter_bell_a(&scripts, 0);
        let mut rewards = RoomRewards::default();
        let start = room.oam[1];
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(room.oam[1], start, "even frame stays put");
        assert_eq!(room.state, 0);
        room.tick(input(1, 0), &mut rewards);
        assert_eq!(room.oam[1], start.wrapping_add(1), "odd frame steps");
        assert_eq!(room.state, 0);
    }

    /// `$60800`: sprite 1's Y steps on every state-1 frame except multiples of four.
    #[test]
    fn bell_room_a_walk_cycle_steps_unless_the_frame_is_a_multiple_of_four() {
        let scripts = scripts();
        let mut room = CastleRoom::enter_bell_a(&scripts, 3);
        let mut rewards = RoomRewards::default();
        room.state = 1;
        room.timer = 0;
        room.set_sprite(0xA6B8, 0x60);
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(room.sprite(0xA6BB), 0x60, "frame & 3 == 0 returns");
        room.tick(input(1, 0), &mut rewards);
        assert_eq!(room.sprite(0xA6BB), 0x61);
    }

    /// `$60582`: A starts bell room A's countdown.
    #[test]
    fn bell_room_a_starts_its_countdown_on_a() {
        let scripts = scripts();
        let mut room = CastleRoom::bell_a(&scripts);
        let mut rewards = RoomRewards::default();
        room.state = 1;
        room.tick(input(0, 0x01), &mut rewards);
        assert_eq!(room.state, 2);
        assert_eq!(room.timer, 23, "state 2 decrements in the same frame");
        assert_eq!(room.music, 8);
        assert_eq!(room.sfx[0], 0, "no sfx on the start");
    }

    /// `$6065B`: the page walk reaches `$21` and hands over to the 25-frame
    /// hold in state 7.
    #[test]
    fn bell_room_a_page_walk_reaches_state_seven() {
        let scripts = scripts();
        let mut room = CastleRoom::bell_a(&scripts);
        let mut rewards = RoomRewards::default();
        room.state = 6;
        room.set_sprite(0xA6BD, 0x21);
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(room.state, 7);
        assert_eq!(room.timer, 24, "state 7 decrements in the same frame");
    }

    /// `$60965`: a patch slot in state 3 with the delay expired writes the
    /// slot value (`$4A1A[0] = 3`) into sprite 5's id and advances the pointer.
    #[test]
    fn bell_room_a_slot_patch_advances_the_script() {
        let scripts = scripts();
        let mut room = CastleRoom::bell_a(&scripts);
        let mut rewards = RoomRewards::default();
        room.state = 3;
        room.patch_state[0] = 3;
        room.slots[0].delay = 0;
        room.slot_index = 0;
        room.script_ptr = 0x4A1A;
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(room.slots[0].value, 3, "$4A1A[0]");
        assert_eq!(room.sprite(0xA6CC), 3 + 24, "sprite 5 id");
        assert_eq!(room.patch_state[0], 0);
        assert_eq!(room.script_ptr, 0x4A1B);
    }

    /// `$60917`: the slot award maps item 0-2 through `$4C51` and adds BCD
    /// lives for the higher ids.
    #[test]
    fn bell_room_a_awards_preview_and_lives() {
        let scripts = scripts();
        let mut room = CastleRoom::bell_a(&scripts);
        let mut rewards = RoomRewards {
            lives: 0x05,
            ..Default::default()
        };
        room.item_index = 1;
        room.state = 3;
        room.patch_state[0] = 2;
        room.slot_index = 0;
        room.slots[0].counter = 0x67;
        room.set_sprite(0xA6CC, 25); // item index 1
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(room.state, 8);
        assert_eq!(room.timer, 20);
        assert_eq!(room.item_index, 1);
        assert_eq!(room.item_preview, 3, "$4C51[1]");
        assert_eq!(room.sfx[1], 20);

        let mut room = CastleRoom::bell_a(&scripts);
        let mut rewards = RoomRewards {
            lives: 0x05,
            ..Default::default()
        };
        room.item_index = 3;
        room.state = 3;
        room.patch_state[0] = 2;
        room.slot_index = 0;
        room.slots[0].counter = 0x67;
        room.set_sprite(0xA6CC, 27);
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(room.sfx[0], 9);
        assert_eq!(rewards.lives, 0x06, "item 3 is +1 life, BCD");
    }

    fn tiled() -> Vec<u8> {
        vec![0u8; 576]
    }

    /// `$60097`: A picks state 4, the two held-direction bits pick 2 and 3.
    #[test]
    fn bell_room_b_picks_its_state_from_the_buttons() {
        let scripts = scripts();
        let mut room = CastleRoom::bell_b(&scripts, &tiled());
        let mut rewards = RoomRewards::default();
        room.state = 1;
        room.tick(
            RoomInput {
                keys_held: 1,
                ..input(0, 0)
            },
            &mut rewards,
        );
        assert_eq!((room.state, room.timer), (4, 16), "A -> the $60182 slide");

        let mut room = CastleRoom::bell_b(&scripts, &tiled());
        room.state = 1;
        let held5 = RoomInput {
            keys_pressed: 0,
            keys_held: 0x20,
            frame: 0,
            node: 0x70,
            div: 0,
            ff97: 0,
        };
        room.tick(held5, &mut rewards);
        assert_eq!((room.state, room.timer), (2, 32), "held bit 5");

        let mut room = CastleRoom::bell_b(&scripts, &tiled());
        room.state = 1;
        let held4 = RoomInput {
            keys_pressed: 0,
            keys_held: 0x10,
            frame: 0,
            node: 0x70,
            div: 0,
            ff97: 0,
        };
        room.tick(held4, &mut rewards);
        assert_eq!((room.state, room.timer), (3, 32), "held bit 4");
    }

    /// `$60174` returns to idle; `$6009A` tests held A on the following update.
    #[test]
    fn bell_room_b_accepts_a_held_through_the_end_of_a_column_walk() {
        let mut room = CastleRoom::enter_bell_b(&scripts(), &tiled());
        let mut rewards = RoomRewards::default();
        room.state = 3;
        room.timer = 0;
        room.oam = [124, 104, 0, 0];

        // `$60174` returns to state 1 without testing A on this update.
        room.tick(
            RoomInput {
                keys_held: 1,
                ..input(3, 1)
            },
            &mut rewards,
        );
        assert_eq!(
            (room.state, room.timer, room.oam),
            (1, 0, [124, 104, 32, 0])
        );

        // `$6009A` reads `$FF80`, so A still starts the slide without an edge.
        room.tick(
            RoomInput {
                keys_held: 1,
                ..input(4, 0)
            },
            &mut rewards,
        );
        assert_eq!(
            (room.state, room.timer, room.oam),
            (4, 16, [124, 104, 32, 0])
        );

        // A stale pressed byte alone cannot start the held-button branch.
        room.state = 1;
        room.timer = 0;
        room.tick(input(5, 1), &mut rewards);
        assert_eq!(
            (room.state, room.timer, room.oam),
            (1, 0, [124, 104, 32, 0])
        );
    }

    /// `$60290`: a `$3D` tile at the computed `$9800` offset starts the wobble.
    #[test]
    fn bell_room_b_tile_scan_starts_the_wobble() {
        let scripts = scripts();
        let mut map = vec![0u8; 576];
        map[1] = 0x3D;
        let mut room = CastleRoom::bell_b(&scripts, &map);
        room.patches = [0xFF; 48]; // a staged list with no patches
        let mut rewards = RoomRewards::default();
        room.state = 5;
        room.anim_state = 3;
        room.set_sprite(0xA6E0, 0x11); // id-1 = $10: offset 0, row from y
        room.set_sprite(0xA6DF, 12);
        room.tick(input(1, 0), &mut rewards);
        assert_eq!(room.anim_state, 1);
        // `$6024B` runs the rise in the scan's frame.
        assert_eq!((room.anim_timer, room.sprite(0xA6DF)), (31, 13));
        assert_eq!(room.sprite(0xA6E0), 0x10, "the id stepped first");
    }

    /// `$610DD`: patch 0 draws bare wire (`$4C $7F $7F $4D`) over a rung, so the
    /// scan reads the erased row and the bell keeps falling.
    #[test]
    fn bell_room_b_scan_skips_a_rung_its_patch_erased() {
        let scripts = scripts();
        let mut map = vec![0u8; 576];
        map[4..8].copy_from_slice(&[0x3D, 0x42, 0x42, 0x3C]);
        let mut room = CastleRoom::bell_b(&scripts, &map);
        room.patches = [0xFF; 48];
        room.patches[..3].copy_from_slice(&[4, 0, 0]);
        let mut rewards = RoomRewards::default();
        room.state = 5;
        room.anim_state = 3;
        room.set_sprite(0xA6E0, 0x11); // row 0
        room.set_sprite(0xA6DF, 12 + 8 * 3); // column 3: tiles 3 and 4
        room.tick(input(1, 0), &mut rewards);
        assert_eq!(room.anim_state, 3, "the $3D under the bell was erased");
        room.patches[2] = 0xFF;
        room.state = 5;
        room.set_sprite(0xA6E0, 0x11);
        room.tick(input(1, 0), &mut rewards);
        assert_eq!(room.anim_state, 1, "an unpatched rung starts the wobble");
    }

    /// `$4340`: the item icon at `$27` asks for music 22 and advances.
    #[test]
    fn bell_room_b_icon_reaches_the_music_cue() {
        let scripts = scripts();
        let mut room = CastleRoom::bell_b(&scripts, &tiled());
        let mut rewards = RoomRewards::default();
        room.state = 6;
        room.set_sprite(0xA6E4, 0x27);
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(room.music, 22);
        assert_eq!(room.sprite(0xA6E4), 0x28);
    }

    /// `$3F4B1`/`$3F5A4`: the timer nibble picks the slot table, the five
    /// delays are 2/26/50/74/98 and the sprite lists stage both rooms.
    #[test]
    fn bell_room_loaders_stage_the_tables_and_sprites() {
        let scripts = scripts();
        let a = CastleRoom::enter_bell_a(&scripts, 0);
        assert_eq!(a.script_ptr, 0x4A1A);
        assert_eq!(a.script_ptr_copy, 0x4A1A);
        assert_eq!(CastleRoom::enter_bell_a(&scripts, 1).script_ptr, 0x4A2F);
        assert_eq!(CastleRoom::enter_bell_a(&scripts, 2).script_ptr, 0x4A58);
        assert_eq!(
            a.slots.iter().map(|s| s.delay).collect::<Vec<_>>(),
            vec![2, 26, 50, 74, 98]
        );
        assert!(a.patch_id.iter().all(|&v| v == 144));
        assert_eq!(&a.sprites[..3], &[0x20, 0xA0, 0x00], "$6734 record 0");
        assert_eq!(a.music, 21);
        assert_eq!(a.sfx[0], 5);

        let b = CastleRoom::enter_bell_b(&scripts, &tiled());
        assert_eq!(&b.sprites[..3], &[0x20, 0xA0, 0x00], "$6761 record 0");
        assert_eq!(b.music, 21);
        assert_eq!(b.sfx[0], 5);
    }

    /// The four coin doors share `$66D4`'s sprite list; the door node picks the
    /// ten-byte row in the `$4000` item table (`$4F76` -> `$4000/$400A/$4014/
    /// $401E`).
    #[test]
    fn the_coin_room_item_comes_from_the_door_node() {
        let scripts = scripts();
        for (node, expect) in [(0x6E, 2u8), (0x6F, 5), (0x70, 6), (0x71, 7)] {
            let mut room = CastleRoom::enter_coin(&scripts, 10);
            let mut rewards = RoomRewards::default();
            room.state = 1;
            room.timer = 1;
            room.set_sprite(0xA6B9, 40); // reveal column 0
            room.tick(
                RoomInput {
                    keys_pressed: 0,
                    keys_held: 0,
                    frame: 0,
                    node,
                    div: 0,
                    ff97: 0,
                },
                &mut rewards,
            );
            assert_eq!(room.item_index, expect, "node {node:#04X}");
        }
        for screen in 9..=12 {
            let room = CastleRoom::enter_coin(&scripts, screen);
            assert_eq!(&room.sprites[..3], &[0x20, 0xA0, 0x00], "screen {screen}");
            // `$3F35A`: `$737F` ($4C4D[0] = $20) plus `$10`.
            assert_eq!(room.oam, [156, 40, 0x30, 0]);
        }
    }

    /// The award runs once, in state 2: the state-6 hold only counts down.
    #[test]
    fn the_coin_room_awards_once() {
        let scripts = scripts();
        let mut room = CastleRoom::enter_coin(&scripts, 10);
        let mut rewards = RoomRewards {
            lives: 0x05,
            ..Default::default()
        };
        room.item_index = 4;
        room.state = 2;
        room.timer = 1;
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(rewards.lives, 0x06);
        let after = rewards.lives;
        room.tick(input(1, 0), &mut rewards);
        assert_eq!(rewards.lives, after, "no second award in state 6");
    }

    #[test]
    fn the_coin_room_item_8_sets_the_99up_flag() {
        let scripts = scripts();
        let mut room = CastleRoom::enter_coin(&scripts, 10);
        let mut rewards = RoomRewards {
            lives: 0x05,
            ..Default::default()
        };
        room.item_index = 8;
        room.state = 2;
        room.timer = 1;
        room.tick(input(0, 0), &mut rewards);
        assert_eq!(rewards.lives, 0x99, "item 8 writes BCD 99");
        assert!(rewards.is_99up);
    }

    /// `$3F307` starts a coin room in state 4: Mario walks up from y=156 and
    /// stops at y=124 (the ROM's `$FFC4` once the walk-in ends) in state 0.
    #[test]
    fn a_coin_room_opens_with_marios_walk_in() {
        let scripts = scripts();
        let mut room = CastleRoom::enter_coin(&scripts, 12);
        let mut rewards = RoomRewards::default();
        assert_eq!(room.state, 4);
        for frame in 0..64 {
            room.tick(input(frame, 0), &mut rewards);
            if room.state == 0 {
                break;
            }
        }
        assert_eq!((room.state, room.oam[0], room.oam[1]), (0, 124, 40));
    }

    /// `$3EBD5`: nine rows of the door's bank-16 strip at `$988A`, then the
    /// purse and lives digits. The rows are the ROM's `$9800` bytes in the
    /// `$6E` room with the reel on row 5.
    #[test]
    fn a_coin_room_draws_its_prize_panel_and_counters() {
        let scripts = scripts();
        let mut room = CastleRoom::enter_coin(&scripts, 12);
        room.reveal_progress = 5 << 2;
        room.frame_sync();
        let writes = room.bg_writes(0x6E, 0x69, 0x09, 0x05);
        let at = |index: u16| writes.iter().rev().find(|w| w.0 == index).map(|w| w.1);
        let row = |r: u16| {
            (0..6)
                .map(|c| at(0x8A + r * 32 + c).unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(row(0), [0x44, 0x44, 0x32, 0x33, 0x44, 0x44]);
        assert_eq!(row(1), [0xDA, 0x53, 0x53, 0x53, 0x53, 0x54]);
        assert_eq!(row(2), [0x44, 0x44, 0x20, 0x21, 0x44, 0x44]);
        assert_eq!(
            [at(0x23), at(0x24), at(0x25)],
            [Some(0x89), Some(0x86), Some(0x89)]
        );
        assert_eq!([at(0x63), at(0x64)], [Some(0x80), Some(0x85)]);

        // Past row 29 the sync clamps the progress byte and draws row 29.
        room.reveal_progress = 0x7C;
        room.frame_sync();
        assert_eq!(room.reveal_progress, 0x74);
        assert_eq!(room.panel_row, 29);

        // `sCastleMarkerCol` bit 7: the 2x2 marker at `$988C + 32 * col`.
        room.marker_col = 0x82;
        let writes = room.bg_writes(0x6E, 0, 0, 0);
        for (index, tile) in [(0xCC, 212), (0xCD, 213), (0xEC, 216), (0xED, 217)] {
            assert!(writes.contains(&(index, tile)), "marker tile {index:#X}");
        }
    }

    /// `$60EE6`: once an item is decoded, every fourth frame lights the next
    /// of the three bulb tiles (`$D3`, `$E7`, `$155`) with the `$4530` art.
    #[test]
    fn a_won_item_chases_the_bulbs() {
        let scripts = scripts();
        let mut room = CastleRoom::enter_coin(&scripts, 9);
        let mut rewards = RoomRewards::default();
        let mut vram = vec![[0u8; 64]; 384];
        vram[0xD3] = [1; 64];
        vram[0x155] = [2; 64];
        let untouched = vram.clone();
        room.apply_bulb_tiles(&mut vram);
        assert_eq!(vram, untouched, "the loaded art stands until $60EE6 runs");

        room.state = 2;
        room.timer = 50;
        room.item_index = 4;
        for frame in [4u8, 8] {
            room.tick(input(frame, 0), &mut rewards);
        }
        assert_eq!(room.shuffle_phase, 2);
        let mut vram = untouched.clone();
        room.apply_bulb_tiles(&mut vram);
        assert_eq!([vram[0xD3][0], vram[0xE7][0], vram[0x155][0]], [2, 2, 1]);
    }

    /// `$60D32` reads the node's ten-byte row in the `$4000` item table.
    #[test]
    fn the_item_table_rows_are_the_rom_bytes() {
        let scripts = scripts();
        let items = scripts.blob("coin_room_items").unwrap();
        assert_eq!(&items[..10], &[2, 3, 1, 2, 3, 1, 2, 3, 1, 0]);
        assert_eq!(&items[20..30], &[6, 0, 11, 4, 5, 4, 6, 5, 4, 0]);
    }
}

#[cfg(test)]
mod oam_tests {
    use super::*;

    fn scripts() -> CastleScripts {
        let bin = std::fs::read("../../extracted/map/castle_scripts.bin")
            .or_else(|_| std::fs::read("extracted/map/castle_scripts.bin"))
            .expect("castle scripts");
        let json = std::fs::read_to_string("../../extracted/map/castle_scripts.json")
            .or_else(|_| std::fs::read_to_string("extracted/map/castle_scripts.json"))
            .expect("index");
        CastleScripts::from_parts(bin, &json).expect("parse")
    }

    #[test]
    fn the_coin_room_sprites_expand() {
        let mut room = CastleRoom::enter_coin(&scripts(), 9);
        let cells = room.oam_cells();
        assert!(!cells.is_empty(), "the room's records expand to OAM cells");
        // Record 0 is the blank `$7F` placeholder and is skipped.
        assert!(
            cells.iter().all(|&(_, _, tile, _)| tile != 0x7F),
            "no blank placeholder cells"
        );
        // `$3F35A`: y=156, x=40, id=$30. Bank 1's mapping is six
        // `(dy, dx, tile, attr)` records, not one tile numbered $30.
        assert_eq!(cells[0], (152, 32, 0x4C, 0), "the preview draws first");
        assert_eq!(cells[1], (152, 39, 0x4C, 0x20));
        assert_eq!(cells[4], (168, 32, 0x6C, 0));
        assert_eq!(cells[6].2, 0xB0, "record 1 follows the six preview cells");
        room.oam[2] = 0x45;
        assert_eq!(room.oam_cells()[0], (144, 33, 0x75, 0x20));
    }

    /// Room records use x/y order; only the renderer output uses OAM y/x.
    #[test]
    fn room_oam_preserves_the_claw_and_powerup_axes() {
        let mut room = CastleRoom::enter_coin(&scripts(), 9);
        let cells = room.oam_cells();
        assert_eq!(cells[6], (56, 64, 0xB0, 0));
        assert_eq!(cells[7], (56, 72, 0xB0, 0x20));
        assert_eq!(
            &cells[10..16],
            &[
                (76, 150, 0xBE, 0),
                (76, 158, 0xBF, 0),
                (84, 150, 0xC0, 0),
                (84, 158, 0xC1, 0),
                (92, 152, 0xC7, 0),
                (100, 152, 0xC6, 0),
            ]
        );
        room.oam[2] = 0;
        room.sprites = [0xFF; SPRITE_BYTES];
        room.sprites[3..6].copy_from_slice(&[40, 100, 0x0C]);
        // Id 0 is big Mario, drawn like any other id.
        let mario = room.sprite_metas.expand(0, room.oam[1], room.oam[0]).len();
        assert_eq!(mario, 8);
        assert_eq!(
            room.oam_cells()[mario..],
            [
                (100, 40, 0x90, 0),
                (100, 48, 0x91, 0),
                (108, 40, 0x92, 0),
                (108, 48, 0x92, 0x20),
            ]
        );
    }

    #[test]
    fn the_bell_room_sprites_use_the_gameplay_room_table() {
        let mut room = CastleRoom::enter_bell_a(&scripts(), 0);
        let cells = room.oam_cells();
        assert_eq!(
            cells[0],
            (120, 232, 0x41, 0x20),
            "Mario starts off the right edge"
        );
        assert_eq!(cells[6], (52, 96, 0xB8, 0), "$51B1 entry $1F follows Mario");
        room.oam[1] = 40; // `$4539` walks x leftward; y stays at 124.
        assert_eq!(room.oam_cells()[0], (120, 32, 0x41, 0x20));
    }

    #[test]
    fn both_bell_rooms_expand_rewards_to_the_rom_powerup_tiles() {
        let scripts = scripts();
        for mut room in [
            CastleRoom::enter_bell_a(&scripts, 0),
            CastleRoom::enter_bell_b(&scripts, &[]),
        ] {
            room.oam[2] = 0;
            room.sprites = [0xFF; SPRITE_BYTES];
            // `$51B1[$18]` -> `$5459`: mushroom, with BG priority set.
            room.sprites[3..6].copy_from_slice(&[40, 100, 0x18]);
            let mario = room.sprite_metas.expand(0, room.oam[1], room.oam[0]).len();
            assert_eq!(
                room.oam_cells()[mario..],
                [
                    (100, 40, 0x90, 0x80),
                    (100, 48, 0x91, 0x80),
                    (108, 40, 0x92, 0x80),
                    (108, 48, 0x92, 0xA0),
                ]
            );
            // `$51B1[$2D]` -> `$5599`: the other room's mushroom frame.
            room.sprites[5] = 0x2D;
            assert_eq!(
                room.oam_cells()[mario..],
                [
                    (100, 40, 0x90, 0),
                    (100, 48, 0x91, 0),
                    (108, 40, 0x92, 0),
                    (108, 48, 0x92, 0x20),
                ]
            );
        }
    }
}
