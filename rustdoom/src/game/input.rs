//! The keys, the mouse and the joystick, and how they become a command:
//! the first part of `G_BuildTiccmd` and the end of `G_Responder`.

use super::{
    Event, KEY_DOWNARROW, KEY_LEFTARROW, KEY_RALT, KEY_RCTRL, KEY_RIGHTARROW, KEY_RSHIFT,
    KEY_UPARROW,
};
use crate::play::player::TicCmd;
use crate::play::user::{BT_ATTACK, BT_CHANGE, BT_USE, BT_WEAPONSHIFT};

const NUMKEYS: usize = 256;

/// Which keys and buttons do what, as the original's config file sets
/// them. The second keys are those the SDL2 port added.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Controls {
    pub key_right: usize,
    pub key_left: usize,
    pub key_up: usize,
    pub key_down: usize,
    pub key_strafeleft: usize,
    pub key_straferight: usize,
    pub key_fire: usize,
    pub key_use: usize,
    pub key_strafe: usize,
    pub key_speed: usize,
    pub key_up2: usize,
    pub key_down2: usize,
    pub key_strafeleft2: usize,
    pub key_straferight2: usize,
    pub key_use2: usize,
    /// Moving the mouse forward and back walks.
    pub mouse_move: bool,
    // Numbers of buttons, or -1 for none.
    pub mousebfire: i32,
    pub mousebstrafe: i32,
    pub mousebforward: i32,
    pub joybfire: i32,
    pub joybstrafe: i32,
    pub joybuse: i32,
    pub joybspeed: i32,
    pub mouse_sensitivity: i32,
}

impl Default for Controls {
    fn default() -> Controls {
        Controls {
            key_right: KEY_RIGHTARROW,
            key_left: KEY_LEFTARROW,
            key_up: KEY_UPARROW,
            key_down: KEY_DOWNARROW,
            key_strafeleft: b',' as usize,
            key_straferight: b'.' as usize,
            key_fire: KEY_RCTRL,
            key_use: b' ' as usize,
            key_strafe: KEY_RALT,
            key_speed: KEY_RSHIFT,
            key_up2: b'w' as usize,
            key_down2: b's' as usize,
            key_strafeleft2: b'a' as usize,
            key_straferight2: b'd' as usize,
            key_use2: b'e' as usize,
            mouse_move: false,
            mousebfire: 0,
            mousebstrafe: 1,
            mousebforward: 2,
            joybfire: 0,
            joybstrafe: 1,
            joybuse: 3,
            joybspeed: 2,
            mouse_sensitivity: 5,
        }
    }
}

const FORWARDMOVE: [i32; 2] = [0x19, 0x32];
const SIDEMOVE: [i32; 2] = [0x18, 0x28];
/// + slow turn
const ANGLETURN: [i32; 3] = [640, 1280, 320];
const MAXPLMOVE: i32 = FORWARDMOVE[1];
const SLOWTURNTICS: i32 = 6;

/// The keys and buttons held, and what is remembered of them from tic
/// to tic.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Input {
    pub controls: Controls,
    gamekeydown: [bool; NUMKEYS],
    /// for accelerative turning
    turnheld: i32,
    mousebuttons: [bool; 3],
    // mouse values are used once
    mousex: i32,
    mousey: i32,
    dclicktime: i32,
    dclickstate: bool,
    dclicks: i32,
    dclicktime2: i32,
    dclickstate2: bool,
    dclicks2: i32,
    // joystick values are repeated
    joyxmove: i32,
    joyymove: i32,
    joybuttons: [bool; 4],
    /// How far the mouse turns the player in the last command that was
    /// made: what of its `angleturn` does not come from a key.
    pub(crate) mouseturn: i16,
}

impl Default for Input {
    fn default() -> Input {
        Input {
            controls: Controls::default(),
            gamekeydown: [false; NUMKEYS],
            turnheld: 0,
            mousebuttons: [false; 3],
            mousex: 0,
            mousey: 0,
            dclicktime: 0,
            dclickstate: false,
            dclicks: 0,
            dclicktime2: 0,
            dclickstate2: false,
            dclicks2: 0,
            joyxmove: 0,
            joyymove: 0,
            joybuttons: [false; 4],
            mouseturn: 0,
        }
    }
}

impl Input {
    /// Whether a key is held.
    pub fn key(&self, key: usize) -> bool {
        self.gamekeydown.get(key).copied().unwrap_or(false)
    }

    /// Whether a button of the mouse is held. -1 is no button: the
    /// original has a place for it in front of its list.
    fn mousebutton(&self, button: i32) -> bool {
        usize::try_from(button)
            .ok()
            .and_then(|button| self.mousebuttons.get(button))
            .is_some_and(|&held| held)
    }

    /// The same for the joystick.
    fn joybutton(&self, button: i32) -> bool {
        usize::try_from(button)
            .ok()
            .and_then(|button| self.joybuttons.get(button))
            .is_some_and(|&held| held)
    }

    /// Whether what would turn the player steps sideways.
    fn strafes(&self) -> bool {
        let c = &self.controls;
        self.key(c.key_strafe) || self.mousebutton(c.mousebstrafe) || self.joybutton(c.joybstrafe)
    }

    /// A movement of the mouse, as its speed in the menu makes it.
    fn mouse_move(&self, by: i32) -> i32 {
        by.wrapping_mul(self.controls.mouse_sensitivity + 5) / 10
    }

    /// How far a movement of the mouse, the `x` of its event, turns the
    /// player when a command is made of it.
    pub(crate) fn mouse_turn(&self, x: i32) -> i16 {
        if self.strafes() {
            0
        } else {
            self.mouse_move(x).wrapping_mul(-0x8) as i16
        }
    }

    /// Forgets everything held, as at the start of a level.
    pub(super) fn clear(&mut self) {
        self.gamekeydown = [false; NUMKEYS];
        self.joyxmove = 0;
        self.joyymove = 0;
        self.mousex = 0;
        self.mousey = 0;
        self.mousebuttons = [false; 3];
        self.joybuttons = [false; 4];
    }

    /// The movement and buttons part of `G_BuildTiccmd`: builds a
    /// ticcmd from all of the available inputs. `ticdup` is how many
    /// tics a command stands for, 1 outside of slow network games.
    pub(super) fn build(&mut self, ticdup: i32) -> TicCmd {
        let c = self.controls;
        let mut cmd = TicCmd::default();
        let mut turn: i32 = 0;

        let strafe = self.strafes();
        let speed = (self.key(c.key_speed) || self.joybutton(c.joybspeed)) as usize;

        let mut forward = 0;
        let mut side = 0;

        // use two stage accelerative turning
        // on the keyboard and joystick
        if self.joyxmove < 0 || self.joyxmove > 0 || self.key(c.key_right) || self.key(c.key_left) {
            self.turnheld += ticdup;
        } else {
            self.turnheld = 0;
        }

        let tspeed = if self.turnheld < SLOWTURNTICS {
            // slow turn
            2
        } else {
            speed
        };

        // let movement keys cancel each other out
        if strafe {
            if self.key(c.key_right) {
                side += SIDEMOVE[speed];
            }
            if self.key(c.key_left) {
                side -= SIDEMOVE[speed];
            }
            if self.joyxmove > 0 {
                side += SIDEMOVE[speed];
            }
            if self.joyxmove < 0 {
                side -= SIDEMOVE[speed];
            }
        } else {
            if self.key(c.key_right) {
                turn -= ANGLETURN[tspeed];
            }
            if self.key(c.key_left) {
                turn += ANGLETURN[tspeed];
            }
            if self.joyxmove > 0 {
                turn -= ANGLETURN[tspeed];
            }
            if self.joyxmove < 0 {
                turn += ANGLETURN[tspeed];
            }
        }

        if self.key(c.key_up) || self.key(c.key_up2) {
            forward += FORWARDMOVE[speed];
        }
        if self.key(c.key_down) || self.key(c.key_down2) {
            forward -= FORWARDMOVE[speed];
        }
        if self.joyymove < 0 {
            forward += FORWARDMOVE[speed];
        }
        if self.joyymove > 0 {
            forward -= FORWARDMOVE[speed];
        }
        if self.key(c.key_straferight) || self.key(c.key_straferight2) {
            side += SIDEMOVE[speed];
        }
        if self.key(c.key_strafeleft) || self.key(c.key_strafeleft2) {
            side -= SIDEMOVE[speed];
        }

        // buttons
        // (The letter of a chat message would be taken here.)

        if self.key(c.key_fire) || self.mousebutton(c.mousebfire) || self.joybutton(c.joybfire) {
            cmd.buttons |= BT_ATTACK;
        }

        if self.key(c.key_use) || self.key(c.key_use2) || self.joybutton(c.joybuse) {
            cmd.buttons |= BT_USE;
            // clear double clicks if hit use button
            self.dclicks = 0;
        }

        // chainsaw overrides
        for i in 0..8 {
            if self.key(b'1' as usize + i) {
                cmd.buttons |= BT_CHANGE;
                cmd.buttons |= (i as u8) << BT_WEAPONSHIFT;
                break;
            }
        }

        // mouse
        if self.mousebutton(c.mousebforward) {
            forward += FORWARDMOVE[speed];
        }

        // forward double click
        if self.mousebutton(c.mousebforward) != self.dclickstate && self.dclicktime > 1 {
            self.dclickstate = self.mousebutton(c.mousebforward);
            if self.dclickstate {
                self.dclicks += 1;
            }
            if self.dclicks == 2 {
                cmd.buttons |= BT_USE;
                self.dclicks = 0;
            } else {
                self.dclicktime = 0;
            }
        } else {
            self.dclicktime += ticdup;
            if self.dclicktime > 20 {
                self.dclicks = 0;
                self.dclickstate = false;
            }
        }

        // strafe double click
        let bstrafe = self.mousebutton(c.mousebstrafe) || self.joybutton(c.joybstrafe);
        if bstrafe != self.dclickstate2 && self.dclicktime2 > 1 {
            self.dclickstate2 = bstrafe;
            if self.dclickstate2 {
                self.dclicks2 += 1;
            }
            if self.dclicks2 == 2 {
                cmd.buttons |= BT_USE;
                self.dclicks2 = 0;
            } else {
                self.dclicktime2 = 0;
            }
        } else {
            self.dclicktime2 += ticdup;
            if self.dclicktime2 > 20 {
                self.dclicks2 = 0;
                self.dclickstate2 = false;
            }
        }

        if c.mouse_move {
            forward += self.mousey;
        }
        self.mouseturn = 0;
        if strafe {
            side += self.mousex * 2;
        } else {
            turn -= self.mousex * 0x8;
            self.mouseturn = (-self.mousex * 0x8) as i16;
        }

        self.mousex = 0;
        self.mousey = 0;

        forward = forward.clamp(-MAXPLMOVE, MAXPLMOVE);
        side = side.clamp(-MAXPLMOVE, MAXPLMOVE);

        cmd.forwardmove = cmd.forwardmove.wrapping_add(forward as i8);
        cmd.sidemove = cmd.sidemove.wrapping_add(side as i8);
        cmd.angleturn = turn as i16;
        cmd
    }

    /// The part of `G_Responder` that notes what is held.
    pub(super) fn event(&mut self, ev: Event) -> bool {
        match ev {
            Event::KeyDown(key) => {
                if key < NUMKEYS {
                    self.gamekeydown[key] = true;
                }
                // eat key down events
                true
            }
            Event::KeyUp(key) => {
                if key < NUMKEYS {
                    self.gamekeydown[key] = false;
                }
                // always let key up events filter down
                false
            }
            Event::Mouse { buttons, x, y } => {
                self.mousebuttons[0] = buttons & 1 != 0;
                self.mousebuttons[1] = buttons & 2 != 0;
                self.mousebuttons[2] = buttons & 4 != 0;
                self.mousex = self.mouse_move(x);
                self.mousey = self.mouse_move(y);
                // eat events
                true
            }
            Event::Joystick { buttons, x, y } => {
                self.joybuttons[0] = buttons & 1 != 0;
                self.joybuttons[1] = buttons & 2 != 0;
                self.joybuttons[2] = buttons & 4 != 0;
                self.joybuttons[3] = buttons & 8 != 0;
                self.joyxmove = x;
                self.joyymove = y;
                // eat events
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_become_a_command() {
        let mut input = Input::default();
        input.event(Event::KeyDown(KEY_UPARROW));
        input.event(Event::KeyDown(KEY_RCTRL));
        let cmd = input.build(1);
        assert_eq!(cmd.forwardmove, 0x19);
        assert_eq!(cmd.buttons, BT_ATTACK);

        // Running, and walking backwards cancels walking forwards.
        input.event(Event::KeyDown(KEY_RSHIFT));
        assert_eq!(input.build(1).forwardmove, 0x32);
        input.event(Event::KeyDown(b's' as usize));
        assert_eq!(input.build(1).forwardmove, 0);

        input.event(Event::KeyUp(KEY_RCTRL));
        input.event(Event::KeyDown(b'3' as usize));
        assert_eq!(input.build(1).buttons, BT_CHANGE | (2 << BT_WEAPONSHIFT));
    }

    #[test]
    fn turning_starts_slowly() {
        let mut input = Input::default();
        input.event(Event::KeyDown(KEY_LEFTARROW));
        for _ in 0..5 {
            assert_eq!(input.build(1).angleturn, 320);
        }
        assert_eq!(input.build(1).angleturn, 640);

        // With the strafe key held the same key steps sideways.
        input.event(Event::KeyDown(KEY_RALT));
        let cmd = input.build(1);
        assert_eq!((cmd.angleturn, cmd.sidemove), (0, -0x18));
    }

    #[test]
    fn the_mouse_turns_once() {
        let mut input = Input::default();
        input.event(Event::Mouse {
            buttons: 1,
            x: 10,
            y: 0,
        });
        let cmd = input.build(1);
        assert_eq!(cmd.angleturn, -80);
        assert_eq!(cmd.buttons, BT_ATTACK);
        // The movement is used up; the button is still held.
        let cmd = input.build(1);
        assert_eq!(cmd.angleturn, 0);
        assert_eq!(cmd.buttons, BT_ATTACK);
    }
}
