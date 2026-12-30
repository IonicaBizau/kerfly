//! Asking for a donation after each successful job. It never comes up while the laser is busy and covers none of its controls.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub const PAYPAL: &str = "https://paypal.me/ionicabizau";
/// What must be typed to switch the question off for good.
pub const PLEDGE: &str = "I use Kerfly without donating";
/// "Not now" has to wait this long.
pub const WAIT: Duration = Duration::from_secs(8);
/// Nobody is asked again right after opening the donation page.
const QUIET_DAYS: u64 = 30;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl App {
    /// A job on a real laser has ended well.
    pub(super) fn job_went_well(&mut self) {
        let d = &mut self.settings.donate;
        d.jobs = d.jobs.saturating_add(1);
        self.thanks_due = !d.off && now() >= d.quiet_until;
    }

    fn open_paypal(&mut self, ctx: &egui::Context, amount: &str) {
        ctx.open_url(egui::OpenUrl::new_tab(format!("{PAYPAL}{amount}")));
        self.settings.donate.quiet_until = now() + QUIET_DAYS * 24 * 3600;
        (self.thanks_due, self.thanks_since) = (false, None);
        self.toast(GOOD, "Thank you! PayPal opens in your browser.");
    }

    pub(super) fn donate_button(&mut self, ui: &mut Ui) {
        let b = Btn { icon: Some(Icon::Heart), text: "Donate", tip: "", size: vec2(92.0, 30.0), fill: Some(HEART), on: false, stacked: false };
        if ui.add(b).on_hover_text("Support Kerfly with PayPal").clicked() {
            let ctx = ui.ctx().clone();
            self.open_paypal(&ctx, "");
        }
    }

    /// The question itself, once the one about the quality is answered.
    pub(super) fn donation_question(&mut self, ctx: &egui::Context) {
        let free = !self.laser.view().busy() && self.ask.is_none() && self.dialog == Dialog::None;
        if !self.thanks_due || !free {
            self.thanks_since = None;
            return;
        }
        let since = *self.thanks_since.get_or_insert_with(Instant::now);
        let left = WAIT.saturating_sub(since.elapsed());
        if !left.is_zero() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let n = self.settings.donate.jobs;
        let (mut pay, mut later) = (None, false);
        let frame = Frame::new().fill(ctx.global_style().visuals.window_fill).stroke(Stroke::new(2.0, HEART)).corner_radius(14).inner_margin(Margin::same(22));
        egui::Area::new(egui::Id::unique("donation")).anchor(Align2::CENTER_CENTER, vec2(-128.0, -10.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(430.0);
                ui.label(RichText::new(if n > 1 { format!("{n} jobs finished with Kerfly") } else { "Your job is finished!".into() }).strong().size(22.0));
                ui.add_space(4.0);
                ui.label("Kerfly is free: no price, no account, no ads. If it just saved you time or material, please give something back so it can keep getting better.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for v in [5, 10, 25] {
                        if ui.add(Btn { icon: None, ..big_btn(Icon::Heart, &format!("${v}"), HEART).size(92.0, 46.0) }).clicked() {
                            pay = Some(format!("/{v}USD"));
                        }
                    }
                    if ui.add(big_btn(Icon::Heart, "Any amount", HEART).size(130.0, 46.0)).clicked() {
                        pay = Some(String::new());
                    }
                });
                small(ui, "Opens paypal.me/ionicabizau in your browser.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let t = if left.is_zero() { "Not now".to_string() } else { format!("Not now ({})", left.as_secs() + 1) };
                    later = ui.add_enabled(left.is_zero(), egui::Button::new(t)).clicked();
                    small(ui, "Can be switched off under Settings.");
                });
            });
        });
        if let Some(a) = pay {
            self.open_paypal(ctx, &a);
        } else if later {
            (self.thanks_due, self.thanks_since) = (false, None);
        }
    }

    /// Part of the settings.
    pub(super) fn donation_settings(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.strong("Support Kerfly");
        self.donate_button(ui);
        if self.settings.donate.off {
            small(ui, "Kerfly no longer asks for a donation after a job.");
            if ui.button("Ask me again").clicked() {
                self.settings.donate.off = false;
            }
            return;
        }
        small(ui, "Kerfly asks for a donation after each finished job. After you open the donation page it stays quiet for 30 days.");
        egui::CollapsingHeader::new("Stop asking").id_salt("stop asking").show(ui, |ui| {
            ui.label(format!("To switch it off, type: {PLEDGE}"));
            name(ui.add(egui::TextEdit::singleline(&mut self.pledge).desired_width(260.0)), "Sentence to switch it off");
            let same = self.pledge.trim().trim_end_matches('.').eq_ignore_ascii_case(PLEDGE);
            if ui.add_enabled(same, egui::Button::new("Switch off")).clicked() {
                self.settings.donate.off = true;
                self.pledge.clear();
                (self.thanks_due, self.thanks_since) = (false, None);
            }
        });
    }
}
