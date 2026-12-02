//! Provider-scoped ids: `<account>:<id>`, the account name first (an
//! account name has no `:`; the server's id may). Every id the service
//! hands out is scoped: items, covers, queue entries, store rows. An id
//! without a known account in front is unscoped (an old layout section,
//! a config `source`, a client that kept it): `Scope::resolve` gives it the
//! default account.

/// `<account>:<id>`.
pub fn scope(account: &str, id: &str) -> String {
    format!("{account}:{id}")
}

/// The account and the server id, if `id` is scoped by a name that may be
/// an account name (letters, digits, `.`, `_`, `-`).
pub fn split(id: &str) -> Option<(&str, &str)> {
    let (a, rest) = id.split_once(':')?;
    let ok = !a.is_empty()
        && a.len() <= 64
        && a.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    ok.then_some((a, rest))
}

/// The account part of a scoped id ("" when not scoped).
pub fn account_of(id: &str) -> &str {
    split(id).map_or("", |(a, _)| a)
}

/// The configured accounts, for resolving ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    accounts: Vec<String>,
}

impl Scope {
    /// `accounts` in config order; the first is the default.
    pub fn new(accounts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            accounts: accounts.into_iter().map(Into::into).collect(),
        }
    }

    pub fn default_account(&self) -> Option<&str> {
        self.accounts.first().map(String::as_str)
    }

    pub fn knows(&self, account: &str) -> bool {
        self.accounts.iter().any(|a| a == account)
    }

    /// The account and server id of `id`: scoped by a known account, or an
    /// unscoped id (the default account's).
    pub fn resolve<'a>(&'a self, id: &'a str) -> Option<(&'a str, &'a str)> {
        match split(id) {
            Some((a, rest)) if self.knows(a) => Some((a, rest)),
            _ => self.default_account().map(|a| (a, id)),
        }
    }

    /// `id` scoped: unchanged when it is, else the default account's.
    pub fn normalize(&self, id: &str) -> String {
        match self.resolve(id) {
            Some((a, rest)) => scope(a, rest),
            None => id.to_string(),
        }
    }

    /// Whether `id` is already scoped by a known account.
    pub fn is_scoped(&self, id: &str) -> bool {
        split(id).is_some_and(|(a, _)| self.knows(a))
    }
}
