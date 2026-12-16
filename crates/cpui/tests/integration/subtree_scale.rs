//! Container scaling shares window coordinates with input, accessibility and overlays.

use crate::common::window;
use cpui::accesskit::Role;
use cpui::{App, Color, CursorIcon, Key, Place, Rect, Ui};
use cpui_test::{Harness, Setup};

struct Node {
    scale: f32,
    hovered: bool,
    clicks: u32,
    value: u32,
}

impl App for Node {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.row().children(|ui| {
            ui.column().scale(self.scale).p(4).gap(6).children(|ui| {
                let button = ui.button("Run").w(100).response();
                self.hovered = button.hovered();
                if self.hovered {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                self.clicks += u32::from(button.clicked());
                ui.slider(&mut self.value, 0..=100).w(100);
            });
            ui.button("Next").w(60);
        });
    }
}

#[test]
fn scaling_moves_siblings_and_hit_targets_and_keeps_focus() {
    let mut h = window(Node {
        scale: 2.0,
        hovered: false,
        clicks: 0,
        value: 0,
    });
    let run = h.get(Role::Button, "Run");
    let r = run.rect();
    assert_eq!((r.x, r.w), (8.0, 200.0));
    assert_eq!(h.get(Role::Button, "Next").rect().x, 216.0);
    let slider = h.only(Role::Slider).rect();
    assert_eq!((slider.y, slider.h), (r.bottom() + 12.0, 32.0));
    let at = (r.right() - 5.0, run.center().1);
    assert_eq!(h.move_to(at).cursor, CursorIcon::Pointer);
    assert!(h.app.hovered);
    h.click_at(at);
    assert_eq!(h.app.clicks, 1);
    h.app.scale = 0.25;
    h.settle();
    assert_eq!(h.get(Role::Button, "Run").rect().w, 25.0);
    assert_eq!(h.get(Role::Button, "Next").rect().x, 27.0);
    assert!(!h.app.hovered);
    assert_eq!(h.focused().unwrap().id, run.id);
    h.key(Key::Space);
    assert_eq!(h.app.clicks, 2);
    h.key(Key::Tab);
    assert_eq!(h.focused().unwrap().id, h.only(Role::Slider).id);
    h.click_at(at);
    assert_eq!(h.app.clicks, 2);
}

#[test]
fn dragging_uses_the_scaled_thumb_and_keeps_capture_outside() {
    let mut h = window(Node {
        scale: 2.0,
        hovered: false,
        clicks: 0,
        value: 0,
    });
    let slider = h.only(Role::Slider);
    let x = slider.rect().x + 16.0;
    let y = slider.center().1;
    h.press_at((x, y));
    h.move_to((x + 42.0, y));
    assert_eq!(h.app.value, 25);
    h.move_to((x + 210.0, y));
    assert_eq!(h.app.value, 100);
    h.release();
    h.move_to((x, y));
    assert_eq!(h.app.value, 100);
}

#[test]
fn nested_scales_compose_and_overlays_start_in_window_units() {
    struct Layers(f32);
    impl App for Layers {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().scale(2.0).offset(5, 3).children(|ui| {
                ui.row().scale(self.0).children(|ui| {
                    ui.button("Inner").w(40);
                    ui.overlay(Place::At(200.0, 20.0)).children(|ui| {
                        assert_eq!(ui.subtree_scale(), 1.0);
                        ui.button("Popup").w(80);
                    });
                });
                assert_eq!(ui.subtree_scale(), 2.0);
            });
            assert_eq!(ui.subtree_scale(), 1.0);
        }
    }
    let mut h = window(Layers(0.75));
    let r = h.get(Role::Button, "Inner").rect();
    assert_eq!((r.x, r.y, r.w), (10.0, 6.0, 60.0));
    let popup = h.get(Role::Button, "Popup").rect();
    assert_eq!((popup.x, popup.y, popup.w), (200.0, 20.0, 80.0));
    for factor in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        h.app.0 = factor;
        h.frame();
        assert_eq!(h.get(Role::Button, "Inner").rect().w, 80.0);
    }
}

#[test]
fn canvas_redraws_at_a_new_scale_even_when_its_bounds_stay_fixed() {
    struct Drawing(f32);
    impl App for Drawing {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().scale(self.0).children(|ui| {
                ui.canvas(80.0 / self.0, 40.0 / self.0).paint(|p| {
                    p.rect(Rect::new(2.0, 2.0, 12.0, 12.0), Color::hex(0xff0000));
                });
            });
        }
    }
    let mut h = Harness::with(Setup::new().size(100, 60).scale(1.5), Drawing(1.0));
    let pixel = |h: &Harness<Drawing>| h.snapshot().pixels[30 * 150 + 30] & 0xffffff;
    assert_ne!(pixel(&h), 0xff0000);
    h.app.0 = 2.0;
    h.frame();
    assert_eq!(pixel(&h), 0xff0000);
    h.app.0 = 1.0;
    h.frame();
    assert_ne!(pixel(&h), 0xff0000);
}

#[test]
fn scaled_scroll_area_clips_hits_and_scrolls_in_window_pixels() {
    struct List(u32);
    impl App for List {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.scroll().scale(2.0).w(100).h(40).children(|ui| {
                ui.column().h(50).children(|_| {});
                self.0 += u32::from(ui.button("Below").w(80).clicked());
            });
        }
    }
    let mut h = window(List(0));
    h.click_at((120.0, 110.0));
    assert_eq!(h.app.0, 0);
    h.scroll_at((100.0, 40.0), 0.0, 100.0);
    h.settle();
    h.click_at((120.0, 60.0));
    assert_eq!(h.app.0, 1);
}

#[test]
fn text_is_measured_wrapped_and_drawn_at_the_scaled_size() {
    struct Label(f32);
    impl App for Label {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().scale(self.0).w(150.0 / self.0).children(|ui| {
                ui.text("One two three four five")
                    .text_size(24.0 / self.0)
                    .letter_spacing(2.0 / self.0);
            });
        }
    }
    let reference = window(Label(1.0));
    let scaled = window(Label(2.0));
    assert_eq!(reference.snapshot().pixels, scaled.snapshot().pixels);
}

#[test]
fn input_places_the_caret_and_composition_in_the_scaled_field() {
    #[derive(Default)]
    struct Editor(String);
    impl App for Editor {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().scale(2.0).p(10).children(|ui| {
                ui.text_input(&mut self.0).w(150);
            });
        }
    }
    let mut h = window(Editor::default());
    let field = h.only(Role::TextInput).rect();
    assert_eq!(field.w, 300.0);
    let at = (field.right() - 30.0, field.y + field.h / 2.0);
    assert_eq!(h.move_to(at).cursor, CursorIcon::Text);
    let start = h.click_at(at).ime_area.unwrap();
    h.type_text("Hello");
    let caret = h.compose("あ").ime_area.unwrap();
    assert!(caret.x > start.x && field.contains(caret.x, caret.y));
    assert_eq!(h.app.0, "Hello");
}

#[test]
fn a_drag_can_leave_the_scaled_subtree() {
    struct Board(bool);
    impl App for Board {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().scale(2.0).children(|ui| {
                let card = ui.button("Card").w(80).response();
                ui.drag_source(&card, || 1_u8);
            });
            let bin = ui.button("Bin").response();
            self.0 |= ui.drop_target::<u8>(&bin).drop() == Some(1);
        }
    }
    let mut h = window(Board(false));
    let card = h.get(Role::Button, "Card").center();
    let bin = h.get(Role::Button, "Bin").center();
    h.press_at((card.0 + 40.0, card.1));
    assert_eq!(h.move_to(bin).cursor, CursorIcon::Grabbing);
    h.release();
    assert!(h.app.0);
}

#[test]
fn a_divider_drag_changes_the_pane_size_in_local_pixels() {
    struct Panes(f32);
    impl App for Panes {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().scale(2.0).fill().children(|ui| {
                ui.resizable(&mut self.0).min(20).first(|_| {}).second(|_| {});
            });
        }
    }
    let mut h = window(Panes(70.0));
    let (x, y) = h.only(Role::Splitter).center();
    h.drag_at((x, y), (x + 40.0, y));
    assert_eq!(h.app.0, 90.0);
}
