//! The picture of both hands. Each finger is a button.

use adw::prelude::*;
use gtk::{graphene, gsk};

use crate::fingers::{Finger, Hand, FINGERS};

const HAND_WIDTH: f64 = 175.0;
const GAP: f64 = 45.0;
const HEIGHT: f64 = 196.0;

pub struct Hands {
    pub widget: gtk::Fixed,
    buttons: Vec<(Finger, gtk::Button)>,
}

impl Hands {
    pub fn new(on_click: impl Fn(Finger) + Clone + 'static) -> Self {
        let widget = gtk::Fixed::builder().halign(gtk::Align::Center).build();
        widget.set_size_request((2.0 * HAND_WIDTH + GAP) as i32, HEIGHT as i32);
        let mut buttons = Vec::new();
        for finger in FINGERS {
            let (x, y, width, height) = finger.place();
            let button = gtk::Button::builder()
                .css_classes(["finger"])
                .tooltip_text(finger.label())
                .width_request(width as i32)
                .height_request(height as i32)
                .build();
            let on_click = on_click.clone();
            button.connect_clicked(move |_| on_click(finger));
            let x = across(finger.hand, x, width);
            widget.put(&button, x, y);
            if finger.number == 1 {
                // The thumb points outwards. Turn it around its lower end.
                let angle = if finger.hand == Hand::Right {
                    -35.0
                } else {
                    35.0
                };
                let (middle, bottom) = (width as f32 / 2.0, height as f32);
                let turned = gsk::Transform::new()
                    .translate(&graphene::Point::new(x as f32 + middle, y as f32 + bottom))
                    .rotate(angle)
                    .translate(&graphene::Point::new(-middle, -bottom));
                widget.set_child_transform(&button, Some(&turned));
            }
            buttons.push((finger, button));
        }
        for hand in [Hand::Left, Hand::Right] {
            let palm = gtk::Box::builder().css_classes(["palm"]).build();
            palm.set_can_target(false);
            palm.set_size_request(120, 95);
            widget.put(&palm, across(hand, 54.0, 120.0), 98.0);
        }
        Hands { widget, buttons }
    }

    /// Colours the fingers: added ones, and the one that is being used now.
    pub fn update(&self, added: &[Finger], active: Option<Finger>) {
        for (finger, button) in &self.buttons {
            let is_added = added.contains(finger);
            for (class, on) in [("added", is_added), ("active", active == Some(*finger))] {
                if on {
                    button.add_css_class(class);
                } else {
                    button.remove_css_class(class);
                }
            }
            let what = if is_added { "added" } else { "click to add" };
            let text = format!("{} ({what})", finger.label());
            button.set_tooltip_text(Some(&text));
            button.update_property(&[gtk::accessible::Property::Label(&text)]);
        }
    }
}

/// Moves a place on a right hand to the right part of the picture.
fn across(hand: Hand, x: f64, width: f64) -> f64 {
    match hand {
        Hand::Left => HAND_WIDTH - x - width,
        Hand::Right => HAND_WIDTH + GAP + x,
    }
}
