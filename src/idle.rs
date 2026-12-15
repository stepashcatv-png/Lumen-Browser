use super::*;
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Reason {
    Background,
    Minimized,
    Current,
}
impl Browser {
    pub(super) fn memory_target(&self) -> MemoryUsageLevel {
        if self.minimized.is_some() || self.session.delay == 5 {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        }
    }
    pub(super) fn window_state(&mut self) {
        let hidden = self.win.is_minimized();
        if hidden == self.minimized.is_some() {
            return;
        }
        self.minimized = hidden.then(Instant::now);
        let _ = self.bar.set_visible(!hidden);
        let i = self.i();
        self.slots[i].ticket += 1;
        if let Some(v) = &self.slots[i].view {
            let _ = v.set_visible(!hidden && self.menu.is_empty());
            let _ = v.set_memory_usage_level(self.memory_target());
        }
    }
    pub(super) fn check_current(&mut self, reason: Reason) {
        let i = self.i();
        let slot = &mut self.slots[i];
        let Some(v) = &slot.view else { return };
        if reason == Reason::Minimized
            && slot.last_check.is_some_and(|t| t.elapsed().as_secs() < 60)
        {
            return;
        }
        if self.session.tabs[i].keep || slot.busy || native::audio(v) {
            if reason == Reason::Current {
                self.notice("Страница закреплена, загружается или воспроизводит звук")
            }
            return;
        }
        slot.last_check = Some(Instant::now());
        slot.ticket += 1;
        let (id, ticket) = (slot.id, slot.ticket);
        let tx = self.proxy.clone();
        if v.evaluate_script_with_callback(include_str!("can_sleep.js"), move |res| {
            let _ = tx.send_event(Action::Checked(id, ticket, res == "true", reason));
        })
        .is_err()
            && reason == Reason::Current
        {
            self.notice("Не удалось проверить страницу")
        }
    }
}
