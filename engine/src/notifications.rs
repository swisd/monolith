use std::collections::VecDeque;

use crate::{Engine, debug};

const MAX_NOTIFICATIONS: usize = 5;
const PANEL_COLOR: (u32, u32, u32) = (8, 12, 16);
const TEXT_COLOR: (u32, u32, u32) = (240, 248, 255);
const MARGIN: i32 = 8;
const PANEL_HEIGHT: i32 = 16;
const ROW_SPACING: i32 = 4;
const ROW_HEIGHT: i32 = PANEL_HEIGHT + ROW_SPACING;
const CHARACTER_WIDTH: i32 = 6;
const TEXT_PADDING: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationLevel {
    Info,
    Debug,
    Warning,
    Error,
}

impl NotificationLevel {
    const fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
            Self::Warning => "WARNING",
            Self::Error => "ERROR",
        }
    }

    const fn color(self) -> (u32, u32, u32) {
        match self {
            Self::Info => (80, 180, 255),
            Self::Debug => (185, 130, 255),
            Self::Warning => (255, 190, 55),
            Self::Error => (255, 75, 75),
        }
    }

    const fn duration_seconds(self) -> f32 {
        match self {
            Self::Info => 4.0,
            Self::Debug => 3.0,
            Self::Warning => 5.0,
            Self::Error => 7.0,
        }
    }
}

#[derive(Clone, Debug)]
struct Notification {
    level: NotificationLevel,
    message: String,
    remaining_seconds: f32,
}

#[derive(Clone, Debug, Default)]
pub struct NotificationCenter {
    notifications: VecDeque<Notification>,
}

impl NotificationCenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn notify(&mut self, level: NotificationLevel, message: impl Into<String>) {
        self.notify_for(level, message, level.duration_seconds());
    }

    pub fn notify_for(
        &mut self,
        level: NotificationLevel,
        message: impl Into<String>,
        duration_seconds: f32,
    ) {
        let message = message.into();
        if message.trim().is_empty() || !duration_seconds.is_finite() || duration_seconds <= 0.0 {
            return;
        }

        if self.notifications.len() == MAX_NOTIFICATIONS {
            self.notifications.pop_front();
        }
        self.notifications.push_back(Notification {
            level,
            message,
            remaining_seconds: duration_seconds,
        });
    }

    pub fn info(&mut self, message: impl Into<String>) {
        self.notify(NotificationLevel::Info, message);
    }

    pub fn debug(&mut self, message: impl Into<String>) {
        self.notify(NotificationLevel::Debug, message);
    }

    pub fn warning(&mut self, message: impl Into<String>) {
        self.notify(NotificationLevel::Warning, message);
    }

    pub fn error(&mut self, message: impl Into<String>) {
        self.notify(NotificationLevel::Error, message);
    }

    pub fn update(&mut self, delta_seconds: f32) {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }

        for notification in &mut self.notifications {
            notification.remaining_seconds -= delta_seconds;
        }
        self.notifications
            .retain(|notification| notification.remaining_seconds > 0.0);
    }

    pub fn is_empty(&self) -> bool {
        self.notifications.is_empty()
    }

    pub fn len(&self) -> usize {
        self.notifications.len()
    }

    pub fn draw(&self, engine: &mut Engine) {
        let width = engine.framebuffer().width() as i32;
        let height = engine.framebuffer().height() as i32;
        let panel_width_limit = width - MARGIN * 2;
        if panel_width_limit <= TEXT_PADDING * 2 || height <= MARGIN * 2 {
            return;
        }

        let visible_rows = ((height - MARGIN * 2) / ROW_HEIGHT).max(0) as usize;
        let maximum_text_chars =
            ((panel_width_limit - TEXT_PADDING * 2) / CHARACTER_WIDTH) as usize;
        if maximum_text_chars == 0 {
            return;
        }
        for (row, notification) in self
            .notifications
            .iter()
            .rev()
            .take(visible_rows)
            .enumerate()
        {
            let label = notification
                .level
                .label()
                .chars()
                .take(maximum_text_chars)
                .collect::<String>();
            let separator_width = if label.len() < maximum_text_chars {
                1
            } else {
                0
            };
            let message_capacity = maximum_text_chars.saturating_sub(label.len() + separator_width);
            let message = notification
                .message
                .chars()
                .take(message_capacity)
                .collect::<String>();
            let text_width =
                (label.len() + separator_width + message.chars().count()) as i32 * CHARACTER_WIDTH;
            let panel_width = (text_width + TEXT_PADDING * 2).min(panel_width_limit);
            let left = MARGIN;
            let top = height - MARGIN - PANEL_HEIGHT - row as i32 * ROW_HEIGHT;
            let right = left + panel_width;
            let bottom = top + PANEL_HEIGHT;

            engine.draw_filled_triangle((left, top), (right, top), (right, bottom), PANEL_COLOR);
            engine.draw_filled_triangle((left, top), (right, bottom), (left, bottom), PANEL_COLOR);
            engine.draw_filled_triangle(
                (left, top),
                (left + 3, top),
                (left + 3, bottom),
                notification.level.color(),
            );
            engine.draw_filled_triangle(
                (left, top),
                (left + 3, bottom),
                (left, bottom),
                notification.level.color(),
            );

            let text_x = left + TEXT_PADDING;
            let text_y = top + 4;
            debug::draw_text(engine, text_x, text_y, &label, notification.level.color());
            debug::draw_text(
                engine,
                text_x + (label.len() as i32 + separator_width as i32) * CHARACTER_WIDTH,
                text_y,
                &message,
                TEXT_COLOR,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_NOTIFICATIONS, NotificationCenter, NotificationLevel};
    use crate::Engine;
    use renderer::rgb_to_rgb332;

    #[test]
    fn notifications_expire_and_ignore_invalid_time_steps() {
        let mut notifications = NotificationCenter::new();
        notifications.notify_for(NotificationLevel::Info, "TEMPORARY", 2.0);

        notifications.update(f32::NAN);
        notifications.update(-1.0);
        assert_eq!(notifications.len(), 1);

        notifications.update(1.0);
        assert_eq!(notifications.len(), 1);
        notifications.update(1.0);
        assert!(notifications.is_empty());
    }

    #[test]
    fn notification_queue_is_bounded_and_drops_the_oldest_message() {
        let mut notifications = NotificationCenter::new();
        for index in 0..=MAX_NOTIFICATIONS {
            notifications.info(format!("MESSAGE {index}"));
        }

        assert_eq!(notifications.len(), MAX_NOTIFICATIONS);
        assert_eq!(
            notifications.notifications.front().unwrap().message,
            "MESSAGE 1"
        );
        assert_eq!(
            notifications.notifications.back().unwrap().message,
            "MESSAGE 5"
        );
    }

    #[test]
    fn notification_draws_its_level_color_and_message_panel() {
        let mut engine = Engine::new(160, 48);
        let mut notifications = NotificationCenter::new();
        notifications.warning("TEST MESSAGE");

        notifications.draw(&mut engine);

        assert_eq!(
            engine.framebuffer().get_pixel(9, 25),
            Some(rgb_to_rgb332(NotificationLevel::Warning.color()))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(14, 25),
            Some(rgb_to_rgb332((8, 12, 16)))
        );
        assert_eq!(
            engine.framebuffer().get_pixel(16, 28),
            Some(rgb_to_rgb332(NotificationLevel::Warning.color()))
        );
    }

    #[test]
    fn each_severity_uses_its_own_color() {
        let mut engine = Engine::new(240, 128);
        let mut notifications = NotificationCenter::new();
        notifications.info("INFO MESSAGE");
        notifications.debug("DEBUG MESSAGE");
        notifications.warning("WARNING MESSAGE");
        notifications.error("ERROR MESSAGE");

        notifications.draw(&mut engine);

        for (row, level) in [
            NotificationLevel::Error,
            NotificationLevel::Warning,
            NotificationLevel::Debug,
            NotificationLevel::Info,
        ]
        .into_iter()
        .enumerate()
        {
            let top = 128 - 8 - 16 - row as i32 * 20;
            assert_eq!(
                engine.framebuffer().get_pixel(9, top as usize + 1),
                Some(rgb_to_rgb332(level.color()))
            );
        }
    }
}
