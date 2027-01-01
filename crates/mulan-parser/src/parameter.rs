//! See [`ParameterType`].

/// What the caller has to pass for a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterType {
    /// See [`VariableType`].
    Variable(VariableType),

    /// A function that markup (`{#foo}...{/foo}`) applies to its children.
    Markup,
}

impl ParameterType {
    /// The type name shown in error messages.
    /// It's never translated.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Variable(it) => it.name(),
            Self::Markup => "Markup",
        }
    }
}

/// The type of the value that replaces a variable (`{foo}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariableType {
    String,
}

impl VariableType {
    /// See [`ParameterType::name`].
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::String => "String",
        }
    }
}
