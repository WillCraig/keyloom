use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("keymap is not UTF-8")]
    Utf8,
    #[error("devicetree parser could not be loaded")]
    Grammar,
    #[error("devicetree has a syntax error near {0}")]
    Syntax(String),
    #[error("file has no keymap node")]
    NoKeymap,
    #[error("layer {layer} bindings are not a list of behaviors")]
    BindingShape { layer: String },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EditError {
    #[error("that layer or key is not in the keymap")]
    OutOfRange,
    #[error("a binding must be a behavior or a macro call, with no < > ; or newline")]
    Rejected,
    #[error("the edit did not parse back as the same binding")]
    Unstable,
    #[error("that layer edit is not available")]
    Unavailable,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LayoutError {
    #[error("layout JSON is invalid: {0}")]
    Json(String),
    #[error("layout JSON has no LAYOUT entry")]
    MissingLayout,
}
