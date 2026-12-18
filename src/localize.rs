// SPDX-License-Identifier: GPL-3.0-only

use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use i18n_embed::{DefaultLocalizer, LanguageLoader, Localizer};
use rust_embed::RustEmbed;
use std::sync::OnceLock;

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

pub static LANGUAGE_LOADER: OnceLock<FluentLanguageLoader> = OnceLock::new();

/// WMDE: the gettext domain that translates the layout names of xkeyboard-config.
const XKB_TEXT_DOMAIN: &str = "xkeyboard-config";
/// WMDE: the gettext domain of the prompts and messages of Linux-PAM and its modules.
const PAM_TEXT_DOMAIN: &str = "Linux-PAM";

#[macro_export]
macro_rules! fl {
    ($message_id:literal) => {{
        i18n_embed_fl::fl!($crate::localize::LANGUAGE_LOADER.get().unwrap(), $message_id)
    }};

    ($message_id:literal, $($args:expr),*) => {{
        i18n_embed_fl::fl!($crate::localize::LANGUAGE_LOADER.get().unwrap(), $message_id, $($args), *)
    }};
}

// Get the `Localizer` to be used for localizing this library.
pub fn localizer() -> Box<dyn Localizer> {
    LANGUAGE_LOADER.get_or_init(|| {
        let loader: FluentLanguageLoader = fluent_language_loader!();

        loader
            .load_fallback_language(&Localizations)
            .expect("Error while loading fallback language");

        loader
    });

    Box::from(DefaultLocalizer::new(
        LANGUAGE_LOADER.get().unwrap(),
        &Localizations,
    ))
}

pub fn localize() {
    let localizer = localizer();
    let requested_languages = i18n_embed::DesktopLanguageRequester::requested_languages();

    if let Err(error) = localizer.select(&requested_languages) {
        eprintln!("Error while loading language for App List {}", error);
    }

    bind_catalogs();
}

/// WMDE: the catalogs come out as UTF-8 whatever the character type of the process, so
/// Cyrillic is never transliterated.
fn bind_catalogs() {
    for domain in [XKB_TEXT_DOMAIN, PAM_TEXT_DOMAIN] {
        if let Err(why) = gettextrs::bind_textdomain_codeset(domain, "UTF-8") {
            tracing::warn!("could not set the codeset of {domain}: {why}");
        }
    }
}

/// WMDE: a layout description in the language of the session. xkeyboard-config names layouts
/// in English and ships a gettext catalog for them, the one the keyboard page of Settings
/// reads.
pub fn layout_description(description: &str) -> String {
    translate(XKB_TEXT_DOMAIN, description)
}

/// WMDE: a PAM prompt or message in the language of the session. PAM runs under the C locale,
/// inside greetd for the greeter and in this process for the locker, so its texts arrive as
/// the English msgids of the Linux-PAM catalog. A text the catalog does not hold, a formatted
/// message or one of a module with its own domain, comes back unchanged.
pub fn pam_text(text: &str) -> String {
    translate(PAM_TEXT_DOMAIN, text)
}

/// WMDE: the catalog is read under a locale set for this call only: a process-wide setlocale
/// would also translate glibc's own messages for the log and the PAM prompts of the locker at
/// the source, while the greeter, running PAM inside greetd, would still get them in English.
fn translate(domain: &str, msgid: &str) -> String {
    // gettext answers an empty msgid with the catalog header, and gettextrs panics on a NUL.
    if msgid.is_empty() || msgid.contains('\0') {
        return msgid.to_owned();
    }
    // SAFETY: the locale object is created from the environment, installed for this thread
    // only, and the previous locale is restored before the object is freed.
    unsafe {
        let locale = libc::newlocale(
            libc::LC_MESSAGES_MASK | libc::LC_CTYPE_MASK,
            c"".as_ptr(),
            std::ptr::null_mut(),
        );
        if locale.is_null() {
            return msgid.to_owned();
        }
        let previous = libc::uselocale(locale);
        let translated = gettextrs::dgettext(domain, msgid);
        libc::uselocale(previous);
        libc::freelocale(locale);
        translated
    }
}
