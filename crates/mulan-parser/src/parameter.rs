//! See [`ParameterType`].

/// What the caller has to pass for a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterType {
    /// A string for a variable (`{foo}`).
    String,

    /// A function that markup (`{#foo}...{/foo}`) applies to its children.
    Markup,
}

impl ParameterType {
    /// The type name shown in error messages.
    /// It's never translated.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::String => "String",
            Self::Markup => "Markup",
        }
    }
}
