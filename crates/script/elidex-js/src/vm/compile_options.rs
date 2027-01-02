//! What a realm has installed for the code it compiles.
//!
//! The compiler takes a [`CompileOptions`] with every source and cannot make
//! one: the fields are private to this file, which holds every maker.

#[cfg(feature = "engine")]
use super::host::event_handler_attrs::HandlerGate;
use super::VmInner;

/// What the realm that compiles a script has installed for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CompileOptions {
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    legacy_semantics: bool,
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    annex_b: bool,
    /// Keeps the literal private where there is no other field.
    _private: (),
}

impl CompileOptions {
    /// Whether the compiler may emit the instructions of LegacySemantics.
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    pub(crate) fn installs_legacy_semantics(self) -> bool {
        self.legacy_semantics
    }

    /// Whether the parser may read the syntax of AnnexB.
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    pub(crate) fn installs_annex_b(self) -> bool {
        self.annex_b
    }

    /// These options for an event handler's function. LegacySemantics is not
    /// installed, whatever the realm's policy is: the function does not have the
    /// environments of its element yet (VM-defined). AnnexB stays as the realm
    /// has it: ECMA-262 §B.1.1 asks only for the goal symbol.
    #[cfg(feature = "engine")]
    pub(in crate::vm) fn for_event_handler(self, _gate: HandlerGate) -> Self {
        Self {
            #[cfg(feature = "compat-webapi")]
            legacy_semantics: false,
            ..self
        }
    }

    /// The options of module code. No policy applies to it: it is strict
    /// (ECMA-262 §11.2.2) and has no HTML-like comments (§B.1.1).
    pub(crate) fn for_module() -> Self {
        Self {
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            legacy_semantics: false,
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            annex_b: false,
            _private: (),
        }
    }

    /// Options with nothing installed, for tests that compile without a VM.
    #[cfg(test)]
    pub(crate) fn not_installed() -> Self {
        Self::for_module()
    }

    /// Options with LegacySemantics and AnnexB installed, for tests that compile
    /// without a VM.
    #[cfg(all(test, feature = "engine", feature = "compat-webapi"))]
    pub(crate) fn installed() -> Self {
        Self {
            legacy_semantics: true,
            annex_b: true,
            _private: (),
        }
    }
}

impl VmInner {
    /// The options of a script that this VM's realm compiles, from its policy.
    #[cfg_attr(
        not(all(feature = "engine", feature = "compat-webapi")),
        allow(clippy::unused_self)
    )] // Only a build with the compat plugins has a fact to read.
    pub(super) fn compile_options(&self) -> CompileOptions {
        CompileOptions {
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            legacy_semantics: self
                .spec_level_policy
                .installs_es(elidex_plugin::EsSpecLevel::LegacySemantics),
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            annex_b: self
                .spec_level_policy
                .installs_es(elidex_plugin::EsSpecLevel::AnnexB),
            _private: (),
        }
    }
}
