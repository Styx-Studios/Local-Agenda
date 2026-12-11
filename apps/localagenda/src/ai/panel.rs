//! Drawing the AI: the chat as a side panel (the suite's panel, with the proposal above it) and the
//! connections form (the suite's dialog). The app's "Nothing was changed" line is the panel's note
//! under the answer ([`super::Unchanged`]).

use craft_ai_ui as ai_ui;

use super::{draft_of, presets};
use crate::app::LocalApp;
use crate::{i18n, tl};

/// The chat at the right of the window, when it is open.
pub fn chat_panel(app: &mut LocalApp, ui: &mut egui::Ui) {
    if !app.ai.open {
        return;
    }
    let ctx = ui.ctx().clone();
    app.prepare_ai();
    let model = app.ai.connection().map(|c| c.model.clone()).unwrap_or_default();
    let configured = app.ai.connection().is_some();
    let labels = labels(&model, configured);
    egui::Panel::right("ai-chat").resizable(true).default_size(340.0).min_size(260.0).max_size(520.0).show(ui, |ui| {
        proposal(app, ui);
        match app.ai.panel.show_with(ui, &labels, &texts()) {
            ai_ui::ChatAction::None => {}
            // The panel's "insert" button: a calendar has no place for free text, so it copies.
            ai_ui::ChatAction::Insert => {
                if let Some(answer) = app.ai.panel.last_answer() {
                    ctx.copy_text(answer.to_string());
                }
            }
            ai_ui::ChatAction::Send => app.ai_send(&ctx),
            ai_ui::ChatAction::Retry => {
                if app.ai.panel.retry() {
                    app.ai_send(&ctx);
                }
            }
            ai_ui::ChatAction::Stop => app.ai_stop(),
            ai_ui::ChatAction::Clear => {
                app.ai_stop();
                app.ai.panel.clear();
                app.ai.proposal = None;
            }
            ai_ui::ChatAction::Settings => app.open_ai_settings(),
            ai_ui::ChatAction::Close => app.ai.open = false,
        }
    });
}

/// What the model proposed, with Apply and Discard; or, after applying, the way back.
fn proposal(app: &mut LocalApp, ui: &mut egui::Ui) {
    let (mut apply, mut discard, mut undo) = (false, false, false);
    if let Some(p) = &app.ai.proposal {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong(tl!("Proposed changes"));
            egui::ScrollArea::vertical().id_salt("ai-proposal").max_height(150.0).show(ui, |ui| {
                for planned in &p.planned {
                    ui.label(format!("• {}", planned.summary));
                }
                for problem in &p.problems {
                    ui.colored_label(ui.visuals().error_fg_color, i18n::tr_fmt("Not possible: {reason}", &[("reason", problem.as_str())]));
                }
            });
            if p.planned.is_empty() {
                discard = ui.button(tl!("Dismiss")).clicked();
                return;
            }
            ui.label(egui::RichText::new(tl!("Nothing changes until you apply.")).weak().small());
            ui.horizontal(|ui| {
                apply = ui.button(tl!("Apply")).clicked();
                discard = ui.button(tl!("Discard")).clicked();
            });
        });
    } else if app.ai.applied.is_some() {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(tl!("The AI's last changes are applied.")).weak());
            undo = ui.small_button(tl!("Undo")).clicked();
        });
    }
    if apply {
        app.ai_apply();
    }
    if discard {
        app.ai.proposal = None;
    }
    if undo {
        crate::status::undo_ai(app);
    }
}

fn labels(model: &str, configured: bool) -> ai_ui::ChatLabels<'_> {
    ai_ui::ChatLabels {
        title: tl!("AI"),
        not_configured: if configured { "" } else { tl!("No AI connection yet") },
        configure: tl!("Set up"),
        settings: tl!("AI connections"),
        clear: tl!("Clear conversation"),
        close: tl!("Close"),
        send: tl!("Send"),
        stop: tl!("Stop"),
        insert: tl!("Copy the answer"),
        retry: tl!("Retry"),
        dismiss: tl!("Dismiss"),
        empty: tl!("Ask about your calendar, or ask for a change: nothing changes until you apply it."),
        input_hint: tl!("Message the AI…"),
        chip: &chip,
        model,
        suggestions: &[],
        to_end: tl!("To the end"),
    }
}

/// The panel's sentences for a failed request, in the app's language.
fn texts() -> ai_ui::ChatTexts<'static> {
    ai_ui::ChatTexts {
        key_refused: tl!("The provider refused the API key."),
        not_found: tl!("The provider did not find the model or the address."),
        rate_limited: tl!("The provider's limit was reached. Wait a moment and retry."),
        unavailable: tl!("The provider is unavailable right now. Retry in a moment."),
        timeout: tl!("The provider took too long to answer."),
        network: tl!("Could not reach the provider. Check the address and the network."),
        provider_failed: tl!("The provider answered with an error."),
        details: tl!("Details"),
    }
}

/// The context chip: what actually goes to the model.
fn chip(info: &ai_ui::ContextInfo) -> String {
    i18n::tr_fmt(
        "reading: {label} · {sent} of {total} chars · {turns} of {kept} turns",
        &[
            ("label", &info.label),
            ("sent", &info.sent.to_string()),
            ("total", &info.total.to_string()),
            ("turns", &info.turns.to_string()),
            ("kept", &info.kept.to_string()),
        ],
    )
}

/// The connections form, when it is open.
pub fn settings_dialog(app: &mut LocalApp, ctx: &egui::Context) {
    let ai = &mut app.ai;
    if !ai.settings_open {
        ai.connections.open = false;
        return;
    }
    if !ai.connections.open {
        ai.connections.set_presets(presets());
        ai.connections.open_with(ai.connection.as_ref().map(draft_of));
    }
    let labels = ai_ui::ConnectionsLabels {
        title: tl!("AI connections"),
        provider: tl!("Provider"),
        base_url: tl!("Base URL"),
        model: tl!("Model"),
        api_key: tl!("API key"),
        list_models: tl!("Fetch models"),
        save: tl!("Save"),
        cancel: tl!("Cancel"),
        hint_url: tl!("Empty uses the provider's own address."),
        hint_key: tl!("The key stays in the operating system's keychain. Your calendar leaves this computer only when you ask the model something."),
        close: tl!("Close"),
        needs_key: tl!("Paste the API key first: this provider asks for one."),
        needs_url: tl!("Choose a provider or type its address first."),
        needs_model: tl!("Choose a model first (Fetch models lists them)."),
    };
    match ai.connections.show(ctx, &labels) {
        ai_ui::ConnectionsIntent::None => {}
        ai_ui::ConnectionsIntent::Cancel => {
            ai.connections.open = false;
            ai.settings_open = false;
        }
        ai_ui::ConnectionsIntent::Save(draft, key) => ai.save_connection(draft, key),
        ai_ui::ConnectionsIntent::LoadModels(draft, key) => ai.fetch_models(draft, key),
    }
}
