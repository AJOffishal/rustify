//! The snow and the New Year greeting are parts of the original Rustify that only the original may share. The release of this
//! fork goes without them. Everything that asks for snow stays as it is and gets none.

use super::*;

#[derive(Default)]
pub struct State;

#[allow(dead_code)]
pub enum Control {
    Previous,
    Play,
    Next,
    Seek,
    Volume,
}

impl State {
    pub fn open(&self) -> bool {
        false
    }
    pub fn start(&mut self, _: &mut Context, _: Option<bool>) {}
    pub fn shake(&mut self, _: Control) {}
    pub fn paint(&mut self, _: &mut Context, _: Option<bool>) {}
}

impl Desk {
    pub fn winter_prompt(&mut self, _: &mut Context) {}
    pub fn winter_dialog(&mut self, _: &mut Context) {}
}

pub fn ledge(_: &mut Ui, _: Rect, _: f32) {}
pub fn field(_: &mut Ui, _: &Response, _: Rect, _: f32) {}
pub fn button_snow(_: &mut Ui, _: &Response) {}
pub fn icon_snow(_: &mut Ui, _: &Response, _: Icon, _: f32) {}
pub fn rail(_: &mut Ui, _: &Response, _: f32, _: bool, _: f32) {}
pub fn track(_: &mut Ui, _: &Response, _: Rect, _: f32, _: bool) {}
