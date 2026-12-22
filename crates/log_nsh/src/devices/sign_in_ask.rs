//! The sign-in a Device asks for in the dialog over the window: whose question it is.

/// A Device the user is asked to sign in to (the dialog of `live::ui::sign_in_overlay`), and why.
#[derive(Clone, Debug, PartialEq)]
pub struct SignIn {
    pub device: String,
    pub owner: SignInOwner,
}

/// Who needs the sign-in: the dialog lasts as long as its owner does.
#[derive(Clone, Debug, PartialEq)]
pub enum SignInOwner {
    /// A Live Log Space (its id) that reads a file on the Device: it ends when the space stops reading.
    Space(u64),
    /// A Reload of copies on the Device: it ends the question itself (`devices::when_connected`).
    Reload,
}
