//! Port of src/app/components/Settings.svelte.

use crate::browser;
use crate::game::{Src, Store};
use crate::helpers::apply_settings_dom;
use crate::playtest::jnum;
use crate::ui::modal::Modal;
use brass_engine::commands::{AutoSet, Command};
use brass_engine::decimal::{js_number_to_string, js_round};
use brass_engine::state::{Notation, ReducedMotion};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;

const SCALES: [f64; 5] = [1.0, 1.125, 1.25, 1.375, 1.5];

/// `navigator.clipboard.writeText(text)`; false if there is no clipboard or it refused.
async fn write_clipboard(text: &str) -> bool {
    let nav = browser::window().navigator();
    let Ok(cb) = js_sys::Reflect::get(&nav, &"clipboard".into()) else {
        return false;
    };
    let Ok(f) = js_sys::Reflect::get(&cb, &"writeText".into()) else {
        return false;
    };
    let Some(f) = f.dyn_ref::<js_sys::Function>() else {
        return false;
    };
    let Ok(p) = f.call1(&cb, &text.into()) else {
        return false;
    };
    let Ok(p) = p.dyn_into::<js_sys::Promise>() else {
        return false;
    };
    wasm_bindgen_futures::JsFuture::from(p).await.is_ok()
}

/// Select all of a text field (the element that received the event).
fn select_all(e: &leptos::ev::FocusEvent) {
    let Some(t) = e.target() else { return };
    if let Ok(f) = js_sys::Reflect::get(&t, &"select".into())
        && let Some(f) = f.dyn_ref::<js_sys::Function>()
    {
        let _ = f.call0(&t);
    }
}

/// JavaScript's `Number(text)` for what a number field holds (`""` is 0).
fn js_number(text: &str) -> f64 {
    let t = text.trim();
    if t.is_empty() {
        return 0.0;
    }
    t.parse().unwrap_or(f64::NAN)
}

#[component]
pub fn Settings(#[prop(into)] open: Signal<bool>, on_close: Callback<()>) -> impl IntoView {
    let g = expect_context::<Store>();
    let forget_msg = RwSignal::new(String::new());
    let exported = RwSignal::new(String::new());
    let import_text = RwSignal::new(String::new());
    let import_msg = RwSignal::new(String::new());
    let confirm_reset = RwSignal::new(false);

    let settings = Memo::new(move |_| g.read(|s| s.settings.clone()));
    let auto = Memo::new(move |_| g.read(|s| s.auto.clone()));
    let notation = move || settings.with(|s| s.notation);
    let motion = move || settings.with(|s| s.reduced_motion);
    let scale = move || settings.with(|s| s.text_scale);

    let apply_dom = move || g.peek(apply_settings_dom);
    // After a setting changed (`set` in the Svelte component): record it, retune the sound, restyle.
    let changed = move |key: &str, value: Value| {
        g.ui("setting", json!({ "key": key, "value": value }));
        if key == "volume" || key == "muted" {
            if !g.peek(|s| s.settings.muted) {
                g.enable_music();
            }
            g.apply_volume();
        }
        apply_dom();
    };
    let auto_set = move |a: AutoSet| {
        g.cmd(Command::Auto(a), Src::Player);
    };

    let do_export = move || {
        let text = g.export_save();
        exported.set(text.clone());
        g.ui("export", json!({}));
        spawn_local(async move {
            import_msg.set(if write_clipboard(&text).await {
                "Copied to the clipboard.".into()
            } else {
                "Select the text below and copy it.".into()
            });
        });
    };
    let do_import = move || {
        let text = import_text.get_untracked();
        match g.import_save(text.trim()) {
            Ok(()) => {
                g.ui("import", json!({}));
                import_msg.set("Save loaded.".into());
                import_text.set(String::new());
                apply_dom();
            }
            Err(e) => import_msg.set(format!(
                "That save could not be read, so nothing was changed. ({e})"
            )),
        }
    };
    let forget = move || {
        spawn_local(async move {
            forget_msg.set(if g.forget().await {
                "Everything sent so far was deleted, and sending is off.".into()
            } else {
                "It could not be deleted right now. Sending is off; try again later.".into()
            });
        });
    };

    let playtest = (!g.sandbox).then(|| {
        view! {
            <hr class="rule" />
            <h3>"Playtest"</h3>
            <p class="small dim">
                "While this is on, how you play (what you buy, how you tune, and copies of your save) is sent to the game’s maker to help tune it."
            </p>
            <label class="row">
                <input
                    type="checkbox"
                    prop:checked=move || g.sending.get()
                    on:change=move |_| g.set_sending(!g.sending.get_untracked())
                />
                " Send my play to the maker"
            </label>
            <label class="row small">
                "Your name for the maker (optional) "
                <input
                    type="text"
                    maxlength="40"
                    style="width:10rem"
                    prop:value=move || g.player_name.get()
                    on:change=move |e| g.set_player_name(&event_target_value(&e))
                />
            </label>
            <div class="row wrap">
                <button on:click=move |_| forget()>"Delete what was sent"</button>
            </div>
            <Show when=move || !forget_msg.with(String::is_empty)>
                <p class="small" role="status">{move || forget_msg.get()}</p>
            </Show>
        }
    });

    view! {
        <Modal open=open on_close=on_close title="Settings">
            <div class="settings-body">
                <div class="grid">
                    <label for="set-notation">"Numbers"</label>
                    <select
                        id="set-notation"
                        autofocus
                        on:change=move |e| {
                            if let Some(n) = Notation::parse(&event_target_value(&e)) {
                                g.act(|s| s.settings.notation = n);
                                changed("notation", n.as_str().into());
                            }
                        }
                    >
                        <option value="scientific" prop:selected=move || notation() == Notation::Scientific>
                            "Scientific (1.50e9)"
                        </option>
                        <option value="engineering" prop:selected=move || notation() == Notation::Engineering>
                            "Engineering (15.0e9)"
                        </option>
                        <option value="named" prop:selected=move || notation() == Notation::Named>
                            "Named (1.50 billion)"
                        </option>
                    </select>

                    <span>"Sound"</span>
                    <div class="row">
                        <label class="row">
                            <input
                                type="checkbox"
                                prop:checked=move || !settings.with(|s| s.muted)
                                on:change=move |_| {
                                    let v = !g.peek(|s| s.settings.muted);
                                    g.act(|s| s.settings.muted = v);
                                    changed("muted", v.into());
                                }
                            />
                            " On"
                        </label>
                        <input
                            type="range"
                            min="0"
                            max="1"
                            step="0.05"
                            prop:value=move || js_number_to_string(settings.with(|s| s.volume))
                            aria-label="Volume"
                            on:input=move |e| {
                                let v = js_number(&event_target_value(&e));
                                g.act(|s| s.settings.volume = v);
                                changed("volume", jnum(v));
                            }
                        />
                    </div>

                    <label for="set-motion">"Motion"</label>
                    <select
                        id="set-motion"
                        on:change=move |e| {
                            if let Some(m) = ReducedMotion::parse(&event_target_value(&e)) {
                                g.act(|s| s.settings.reduced_motion = m);
                                changed("reducedMotion", m.as_str().into());
                            }
                        }
                    >
                        <option value="system" prop:selected=move || motion() == ReducedMotion::System>
                            "Follow my system"
                        </option>
                        <option value="on" prop:selected=move || motion() == ReducedMotion::On>
                            "Reduce motion"
                        </option>
                        <option value="off" prop:selected=move || motion() == ReducedMotion::Off>
                            "Full motion"
                        </option>
                    </select>

                    <label for="set-scale">"Text size"</label>
                    <select
                        id="set-scale"
                        on:change=move |e| {
                            let v = js_number(&event_target_value(&e));
                            g.act(|s| s.settings.text_scale = v);
                            changed("textScale", jnum(v));
                        }
                    >
                        {SCALES
                            .iter()
                            .map(|&v| {
                                view! {
                                    <option value=js_number_to_string(v) prop:selected=move || scale() == v>
                                        {format!("{}%", js_number_to_string(js_round(v * 100.0)))}
                                    </option>
                                }
                            })
                            .collect_view()}
                    </select>

                    <span>"Away"</span>
                    <label class="row">
                        <input
                            type="checkbox"
                            prop:checked=move || settings.with(|s| s.offline)
                            on:change=move |_| {
                                let v = !g.peek(|s| s.settings.offline);
                                g.act(|s| s.settings.offline = v);
                                changed("offline", v.into());
                            }
                        />
                        " Keep running while I am away"
                    </label>

                    <Show when=move || g.read(|s| s.nodes.truthy("a.comet"))>
                        <span>"Comets"</span>
                        <label class="row">
                            <input
                                type="checkbox"
                                prop:checked=move || auto.with(|a| a.comet_catch)
                                on:change=move |_| auto_set(AutoSet::CometCatch(!g.peek(|s| s.auto.comet_catch)))
                            />
                            " Let the Comet-catcher re-engage for comets"
                        </label>
                    </Show>
                    <Show when=move || g.read(|s| s.nodes.truthy("a.dawn"))>
                        <span>"Auto-Dawn"</span>
                        <div>
                            <label class="row">
                                <input
                                    type="checkbox"
                                    prop:checked=move || auto.with(|a| a.dawn)
                                    on:change=move |_| auto_set(AutoSet::Dawn(!g.peek(|s| s.auto.dawn)))
                                />
                                " Take the Dawn on its own"
                            </label>
                            <label class="row small">
                                "when it pays at least "
                                <input
                                    type="number"
                                    min="1"
                                    style="width:6rem"
                                    prop:value=move || js_number_to_string(auto.with(|a| a.dawn_min_starlight))
                                    on:change=move |e| {
                                        let n = js_number(&event_target_value(&e));
                                        // `Math.max(1, Number(value) || 1)`
                                        let n = if n == 0.0 || n.is_nan() { 1.0 } else { n };
                                        auto_set(AutoSet::DawnMinStarlight(n.max(1.0)));
                                    }
                                />
                                " Starlight"
                            </label>
                        </div>
                    </Show>
                </div>

                {playtest}

                <hr class="rule" />
                <h3>"Your save"</h3>
                <p class="small dim">
                    "Saved in this browser every 15 seconds. Export a copy to move it or keep it safe."
                </p>
                <div class="row wrap">
                    <button on:click=move |_| do_export()>"Export save"</button>
                </div>
                <Show when=move || !exported.with(String::is_empty)>
                    <textarea
                        readonly
                        rows="3"
                        aria-label="Exported save"
                        prop:value=move || exported.get()
                        on:focus=move |e| select_all(&e)
                    ></textarea>
                </Show>
                // The spaces Svelte keeps between these inline elements.
                " "
                <label class="small" for="imp">"Paste a save to import it"</label>
                " "
                <textarea
                    id="imp"
                    rows="3"
                    prop:value=move || import_text.get()
                    on:input=move |e| import_text.set(event_target_value(&e))
                ></textarea>
                <div class="row wrap">
                    <button disabled=move || import_text.with(|t| t.trim().is_empty()) on:click=move |_| do_import()>
                        "Import save"
                    </button>
                </div>
                <Show when=move || !import_msg.with(String::is_empty)>
                    <p class="small" role="status">{move || import_msg.get()}</p>
                </Show>

                <hr class="rule" />
                <Show
                    when=move || !confirm_reset.get()
                    fallback=move || view! {
                        <p class="small warn">
                            "This erases the orrery, every star, and every page. Export first if you might want it back."
                        </p>
                        <div class="row wrap">
                            <button
                                class="danger"
                                on:click=move |_| {
                                    g.ui("hard reset", json!({}));
                                    g.hard_reset();
                                    confirm_reset.set(false);
                                    apply_dom();
                                    on_close.run(());
                                }
                            >
                                "Erase and start over"
                            </button>
                            <button on:click=move |_| confirm_reset.set(false)>"Keep my game"</button>
                        </div>
                    }
                >
                    <button class="danger" on:click=move |_| confirm_reset.set(true)>"Start over…"</button>
                </Show>
                <form method="dialog" class="actions">
                    <button>"Close"</button>
                </form>
            </div>
        </Modal>
    }
}
