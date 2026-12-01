//! The parts of a create form every kind of Sounding shares: the Role
//! choice, the check-words box with its spoken-mode toggle, and the rules
//! behind them (docs/product.md §2.6).

use leptos::prelude::*;
use sounding_protocol_core::{
    Fragment, GENERATED_CODE_WORDS, Role, SUGGESTED_CODE_WORDS, code_from_entropy,
};

use crate::screens::CodeBox;

/// Whether the box's contents, once
/// normalized, could ride a link. The load-bearing check is
/// [`Fragment::encode`]'s own `CodeNotLinkable` rule — the join secret
/// here is a placeholder token; only the code is judged.
pub fn is_code_linkable(raw: &str) -> bool {
    Fragment::encode("x", Some(raw)).is_ok()
}

/// The code-change rule: a self-invented code that
/// cannot ride a link flips the UI to spoken mode rather than silently
/// composing a fragment without it (docs/product.md §2.6).
pub fn code_change_flips_spoken(spoken_mode: bool, value: &str) -> bool {
    !spoken_mode && !is_code_linkable(value)
}

/// One `SAS_WORDS` word per byte of entropy (docs/product.md §2.6):
/// browser entropy on wasm; the native arm is the render
/// tests' deterministic box and never serves a page.
pub fn generate_code(words: usize) -> String {
    let mut entropy = vec![0u8; words];
    fill_entropy(&mut entropy);
    code_from_entropy(&entropy)
}

#[cfg(target_arch = "wasm32")]
fn fill_entropy(buf: &mut [u8]) {
    // The page's one entropy source, `crypto.getRandomValues`.
    window()
        .crypto()
        .expect("a browser page has crypto")
        .get_random_values_with_u8_array(buf)
        .expect("getRandomValues fills the buffer");
}

#[cfg(not(target_arch = "wasm32"))]
fn fill_entropy(_buf: &mut [u8]) {
    // Native builds render, they never create a Sounding: zeroes give
    // the wordlist's first word repeated — visibly a fixture, and the
    // ssr tests want determinism, not entropy.
}

/// The Role radios.
#[component]
pub fn RoleChoice(role: RwSignal<Role>) -> impl IntoView {
    view! {
        <fieldset>
            <legend>{sounding_web_copy::create_form::role_prompt()}</legend>
            <label>
                <input
                    type="radio"
                    name="role"
                    value="ceiling"
                    checked=true
                    prop:checked=move || role.get() == Role::Ceiling
                    on:change=move |_| role.set(Role::Ceiling)
                />
                {sounding_web_copy::create_form::role_ceiling()}
            </label>
            <label>
                <input
                    type="radio"
                    name="role"
                    value="floor"
                    prop:checked=move || role.get() == Role::Floor
                    on:change=move |_| role.set(Role::Floor)
                />
                {sounding_web_copy::create_form::role_floor()}
            </label>
        </fieldset>
    }
}

/// The check-words box, the spoken-mode toggle, the suggestion button and
/// the link-privacy note. Type-erased: nested inline, these elements push
/// the render tests' compilation past rustc's query depth.
#[component]
pub fn WordsOptions(
    code: RwSignal<String>,
    spoken_mode: RwSignal<bool>,
    on_toggle: Callback<bool>,
) -> impl IntoView {
    view! {
        {move || {
            let hint = if spoken_mode.get() {
                sounding_web_copy::create_form::code_hint_spoken().to_string()
            } else {
                sounding_web_copy::create_form::code_hint_linked().to_string()
            };
            view! { <CodeBox value=code hint=hint /> }
        }}
        <label>
            <input
                type="checkbox"
                prop:checked=move || spoken_mode.get()
                on:change=move |ev| on_toggle.run(event_target_checked(&ev))
            />
            {sounding_web_copy::create_form::spoken_toggle()}
        </label>
        {move || {
            spoken_mode.get().then(|| {
                view! {
                    <button
                        type="button"
                        on:click=move |_| code.set(generate_code(SUGGESTED_CODE_WORDS))
                    >
                        {sounding_web_copy::create_form::suggest_words()}
                    </button>
                }
            })
        }}
        <p class="hint private">{sounding_web_copy::create_form::link_privacy()}</p>
    }
    .into_any()
}

/// The check-words form state, generated at render: the box, the mode, and
/// the toggle that keeps them coherent.
#[derive(Clone, Copy)]
pub struct WordsState {
    pub code: RwSignal<String>,
    pub spoken_mode: RwSignal<bool>,
    pub on_toggle: Callback<bool>,
}

/// A fresh [`WordsState`]. Default mode always starts from a fresh
/// generated code; spoken mode starts from an empty box, per the two-mode
/// split in docs/product.md §2.6.
pub fn words_state() -> WordsState {
    let code = RwSignal::new(generate_code(GENERATED_CODE_WORDS));
    let spoken_mode = RwSignal::new(false);
    // The code-change flip: the box writes the signal, this effect
    // judges the contents (the shared CodeBox stays callback-free).
    Effect::new(move |_| {
        let value = code.get();
        if code_change_flips_spoken(spoken_mode.get_untracked(), &value) {
            spoken_mode.set(true);
        }
    });
    let on_toggle = Callback::new(move |next: bool| {
        spoken_mode.set(next);
        code.set(if next {
            String::new()
        } else {
            generate_code(GENERATED_CODE_WORDS)
        });
    });
    WordsState {
        code,
        spoken_mode,
        on_toggle,
    }
}
