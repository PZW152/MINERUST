//! `GuiCommandBlock`: the command field, the selector hints, the previous
//! output and Done / Cancel.

use crate::gui::Ui;
use crate::lang::Lang;
use crate::menu::widgets::TextField;

pub struct GuiCommandBlock {
    /// The block or minecart being edited.
    pub pos: crate::sim::CmdTarget,
    command: TextField,
    output: TextField,
}

/// What a key or a click asked for.
pub enum CommandBlockAction {
    None,
    /// Done: `MC|AdvCdm` with the command.
    Done(String),
    Cancel,
}

impl GuiCommandBlock {
    /// `initGui`: the command and, when there is one, the last output
    /// without its formatting (`getUnformattedText`); otherwise the
    /// output field also shows the command (`getCustomName` returns it).
    pub fn new(ui: &Ui, pos: crate::sim::CmdTarget, command: &str, output: Option<&str>) -> GuiCommandBlock {
        let x = (ui.w / 2.0).floor() - 150.0;
        let mut c = TextField::new(x, 50.0, 300.0, 20.0);
        c.max_len = 32767;
        c.set_focused(true);
        c.set_text(ui, command);
        let mut o = TextField::new(x, 135.0, 300.0, 20.0);
        o.max_len = 32767;
        o.enabled = false;
        o.set_text(ui, output.unwrap_or(command));
        GuiCommandBlock {
            pos,
            command: c,
            output: o,
        }
    }

    /// `updateScreen`
    pub fn tick(&mut self) {
        self.command.cursor_counter += 1;
    }

    fn place(&mut self, w: f32) {
        let x = (w / 2.0).floor() - 150.0;
        self.command.x = x;
        self.output.x = x;
    }

    fn buttons(w: f32, h: f32) -> [(f32, f32); 2] {
        let (cx, y) = ((w / 2.0).floor(), (h / 4.0).floor() + 120.0 + 12.0);
        [(cx - 4.0 - 150.0, y), (cx + 4.0, y)]
    }

    fn done_enabled(&self) -> bool {
        !self.command.text().trim().is_empty()
    }

    fn done(&self) -> CommandBlockAction {
        if self.done_enabled() {
            CommandBlockAction::Done(self.command.text())
        } else {
            CommandBlockAction::None
        }
    }

    /// `keyTyped`: both fields, then Enter for Done and Escape for Cancel.
    pub fn key(&mut self, ui: &Ui, c: char, code: i32, ctrl: bool, shift: bool, clip: &mut String) -> CommandBlockAction {
        self.place(ui.w);
        self.command.key(ui, c, code, ctrl, shift, clip);
        self.output.key(ui, c, code, ctrl, shift, clip);
        match code {
            28 | 156 => self.done(),
            1 => CommandBlockAction::Cancel,
            _ => CommandBlockAction::None,
        }
    }

    /// `mouseClicked`: the buttons, then the fields. The bool is whether a
    /// button was pressed (for its click).
    pub fn click(&mut self, ui: &Ui, m: (f32, f32), button: u8) -> (bool, CommandBlockAction) {
        self.place(ui.w);
        if button == 0 {
            let [d, c] = Self::buttons(ui.w, ui.h);
            let inside = |b: (f32, f32)| m.0 >= b.0 && m.1 >= b.1 && m.0 < b.0 + 150.0 && m.1 < b.1 + 20.0;
            if inside(d) && self.done_enabled() {
                return (true, self.done());
            }
            if inside(c) {
                return (true, CommandBlockAction::Cancel);
            }
        }
        self.command.click(ui, m, button);
        self.output.click(ui, m, button);
        (false, CommandBlockAction::None)
    }

    /// `drawScreen`
    pub fn draw(&mut self, ui: &mut Ui, lang: &Lang, m: (f32, f32)) {
        self.place(ui.w);
        crate::screens::dim_background(ui);
        let (w, h) = (ui.w, ui.h);
        let cx = (w / 2.0).floor();
        ui.centered(lang.get("advMode.setCommand"), cx, 20.0, 0xFFFFFF);
        ui.text(lang.get("advMode.command"), cx - 150.0, 37.0, 0xA0A0A0, true);
        self.command.draw(ui);
        let mut y = 75.0;
        let mut n = 0.0;
        for k in ["advMode.nearestPlayer", "advMode.randomPlayer", "advMode.allPlayers"] {
            ui.text(lang.get(k), cx - 150.0, y + n * 9.0, 0xA0A0A0, true);
            n += 1.0;
        }
        if !self.output.text().is_empty() {
            y += n * 9.0 + 20.0;
            ui.text(lang.get("advMode.previousOutput"), cx - 150.0, y, 0xA0A0A0, true);
            self.output.draw(ui);
        }
        let [d, c] = Self::buttons(w, h);
        let enabled = self.done_enabled();
        crate::screens::button(ui, d.0, d.1, 150.0, lang.get("gui.done"), enabled, m);
        crate::screens::button(ui, c.0, c.1, 150.0, lang.get("gui.cancel"), true, m);
    }
}
